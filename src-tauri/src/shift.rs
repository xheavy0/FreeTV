//! Rewinding live television. The program takes the stream itself, keeps it in
//! files for a while, and libVLC plays it from a small server on this computer,
//! which can begin at any part that was kept. A pause works the same way: the
//! stream goes on into the files while the picture stands.
//!
//! It works where the stream is MPEG-TS, alone or as HLS: such parts can be put
//! one after another. Everything else (sound in a playlist of its own, MP4 parts,
//! encrypted parts, DASH) libVLC opens itself, without rewinding.
//!
//! A channel that is only glanced at, behind the page, costs as little as it can: a
//! smaller picture, and nothing on the disk. Once it is watched it gets the best one.

use crate::catalogue::Source;
use crate::health::{agent, send};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

/// As much as is kept. The oldest goes first.
const LONGEST: u64 = 2 * 3600 * 1000;
const LARGEST: u64 = 4 << 30;
/// As much as stays in the memory of a stream that is not kept on the disk.
const GLANCE: u64 = 30_000;
const GLANCE_BYTES: u64 = 24 << 20;
/// The lines that are enough for a picture behind the page.
const SMALL: u32 = 576;
/// A live stream begins so many parts before its newest, as every player does.
const BEHIND: usize = 3;
/// A stream that brings nothing new for so long is over.
const SILENT: Duration = Duration::from_secs(30);
/// So much earlier than it is played libVLC gets a part, while a better one may still come.
const AHEAD: Duration = Duration::from_secs(4);
const PACKET: usize = 188;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// Its server was asked and has not answered yet.
    Asking,
    /// There is something to play from the files.
    Ready,
    /// libVLC has to open it itself.
    Direct,
    /// It does not answer, or it answers with something else than a stream.
    Dead,
}

/// Times are milliseconds since the recording began.
struct Part {
    start: u64,
    length: u64,
    bytes: u64,
    /// Its number in the playlist, the same in every quality.
    sequence: u64,
    place: Place,
}

#[derive(Clone)]
enum Place {
    File(PathBuf),
    Memory(Arc<Vec<u8>>),
}

struct Kept {
    stage: Stage,
    parts: VecDeque<Part>,
    /// The number of `parts[0]`: older ones are gone.
    first: usize,
    bytes: u64,
    /// The number after the last part that libVLC got.
    given: usize,
}

pub struct Session {
    id: u64,
    /// None: nothing of it is kept, and libVLC opens the stream itself, unless it is only glanced at.
    folder: Option<PathBuf>,
    kept: Mutex<Kept>,
    changed: Notify,
    glance: AtomicBool,
    /// It is watched from now on.
    watched: Notify,
    /// libVLC gets the parts only shortly before it plays them, while better ones may still come.
    paced: AtomicBool,
    /// Its server said something.
    answered: AtomicBool,
    /// Nothing more will come.
    over: AtomicBool,
    task: Mutex<Option<tokio::task::AbortHandle>>,
}

impl Session {
    pub fn stage(&self) -> Stage {
        self.kept.lock().unwrap().stage
    }
    fn set(&self, stage: Stage) {
        self.kept.lock().unwrap().stage = stage;
    }
    pub fn has_answered(&self) -> bool {
        self.answered.load(Ordering::Relaxed)
    }
    pub fn is_over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    pub fn is_glance(&self) -> bool {
        self.glance.load(Ordering::Relaxed)
    }
    /// From the next part on it is kept, and in the best quality.
    pub fn watch(&self) {
        self.glance.store(false, Ordering::Relaxed);
        self.watched.notify_one();
    }
    /// It can be rewound.
    pub fn rewinds(&self) -> bool {
        self.folder.is_some() && !self.is_glance() && self.stage() == Stage::Ready
    }

    /// From when to when it can be played.
    pub fn span(&self) -> (u64, u64) {
        let kept = self.kept.lock().unwrap();
        (kept.parts.front().map_or(0, |p| p.start), kept.parts.back().map_or(0, |p| p.start + p.length))
    }

    /// The part to go to from `now` for the time `to`, with its beginning. A part is
    /// played from its start, so a small step must at least reach the next one.
    pub fn part_at(&self, now: u64, to: u64) -> Option<(usize, u64)> {
        let kept = self.kept.lock().unwrap();
        let near = |p: &Part| p.start.abs_diff(to);
        let mut at = (0..kept.parts.len()).min_by_key(|&i| near(&kept.parts[i]))?;
        let here = kept.parts.iter().rposition(|p| p.start <= now).unwrap_or(0);
        if to > now && at <= here {
            at = (here + 1).min(kept.parts.len() - 1);
        } else if to < now && at >= here {
            // The part that plays may have just begun; then "back" means the one before.
            at = if now.saturating_sub(kept.parts[here].start) > 3000 { here } else { here.saturating_sub(1) };
        }
        Some((kept.first + at, kept.parts[at].start))
    }

    /// The part at which live television is, when the clock says it is at `air`.
    pub fn live(&self, air: u64) -> Option<(usize, u64)> {
        let kept = self.kept.lock().unwrap();
        let last = kept.parts.len().checked_sub(1)?;
        // One whole part stays ahead, or the picture would stop at once.
        let by_clock = kept.parts.iter().rposition(|p| p.start <= air).unwrap_or(0).min(last.saturating_sub(1));
        let at = by_clock.max(last.saturating_sub(BEHIND - 1));
        Some((kept.first + at, kept.parts[at].start))
    }

    fn pace(&self, on: bool) {
        self.paced.store(on, Ordering::Relaxed);
        self.changed.notify_waiters();
    }

    /// Puts a part on the disk, or in the memory when it is only glanced at.
    async fn store(&self, bytes: Vec<u8>) -> std::io::Result<Place> {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        Ok(match &self.folder {
            Some(folder) if !self.is_glance() => {
                let file = folder.join(format!("{}.ts", NUMBER.fetch_add(1, Ordering::Relaxed)));
                tokio::fs::write(&file, &bytes).await?;
                Place::File(file)
            }
            _ => Place::Memory(Arc::new(bytes)),
        })
    }

    async fn add(&self, bytes: Vec<u8>, length: u64, sequence: u64) -> std::io::Result<()> {
        let size = bytes.len() as u64;
        let place = self.store(bytes).await?;
        // The player is some parts behind the newest, so a few more than those stay.
        let (longest, largest, least) = if matches!(place, Place::File(_)) { (LONGEST, LARGEST, BEHIND) } else { (GLANCE, GLANCE_BYTES, BEHIND + 2) };
        let gone = {
            let mut kept = self.kept.lock().unwrap();
            let start = kept.parts.back().map_or(0, |p| p.start + p.length);
            kept.bytes += size;
            kept.parts.push_back(Part { start, length, bytes: size, sequence, place });
            kept.stage = Stage::Ready;
            let mut gone = Vec::new();
            while kept.parts.len() > least && (kept.bytes > largest || start + length - kept.parts[0].start > longest) {
                let old = kept.parts.pop_front().unwrap();
                kept.first += 1;
                kept.bytes -= old.bytes;
                if let Place::File(file) = old.place {
                    gone.push(file);
                }
            }
            gone
        };
        self.changed.notify_waiters();
        for file in gone {
            let _ = tokio::fs::remove_file(file).await;
        }
        Ok(())
    }

    /// Where a part is that libVLC gets now, and its length. For one that is gone, the oldest that is left.
    fn give(&self, number: usize) -> Option<(usize, Place, u64)> {
        let mut kept = self.kept.lock().unwrap();
        let number = number.max(kept.first);
        let found = kept.parts.get(number - kept.first).map(|p| (number, p.place.clone(), p.length))?;
        kept.given = number + 1;
        Some(found)
    }

    /// The parts that libVLC has not got yet, the newest first: number, number in the playlist, length.
    fn waiting(&self) -> Vec<(usize, u64, u64)> {
        let kept = self.kept.lock().unwrap();
        kept.parts.iter().enumerate().map(|(at, p)| (kept.first + at, p.sequence, p.length)).filter(|(n, ..)| *n >= kept.given).rev().collect()
    }

    /// Puts a better one in the place of such a part. False: it is too late for it.
    async fn better(&self, number: usize, bytes: Vec<u8>) -> bool {
        let size = bytes.len() as u64;
        let Ok(place) = self.store(bytes).await else { return false };
        let late = {
            let mut kept = self.kept.lock().unwrap();
            let (first, given) = (kept.first, kept.given);
            match number.checked_sub(first).filter(|_| number >= given).and_then(|at| kept.parts.get_mut(at)) {
                Some(part) => {
                    let before = std::mem::replace(&mut part.bytes, size);
                    part.place = place;
                    kept.bytes = kept.bytes + size - before;
                    None
                }
                None => Some(place),
            }
        };
        if let Some(Place::File(file)) = &late {
            let _ = tokio::fs::remove_file(file).await;
        }
        late.is_none()
    }

    pub fn close(&self) {
        if let Some(task) = self.task.lock().unwrap().take() {
            task.abort();
        }
        self.over.store(true, Ordering::Relaxed);
        self.changed.notify_waiters();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

pub struct Shift {
    http: reqwest::Client,
    runtime: tokio::runtime::Handle,
    /// None: nothing is kept, and there is no rewinding.
    folder: Mutex<Option<PathBuf>>,
    port: u16,
    /// In every address: another program of this computer cannot guess it.
    secret: String,
    now: Arc<Mutex<Option<Arc<Session>>>>,
    count: AtomicU64,
}

impl Shift {
    /// Nothing is kept until `keep` says where.
    pub fn new(http: reqwest::Client, runtime: tokio::runtime::Handle) -> std::io::Result<Self> {
        let secret = {
            use std::hash::{BuildHasher, Hasher};
            // The standard library's own random keys, 128 bits of them.
            let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
            format!("{:016x}{:016x}", part(), part())
        };
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let now: Arc<Mutex<Option<Arc<Session>>>> = Arc::default();
        let (serve_now, serve_secret) = (now.clone(), secret.clone());
        runtime.spawn(async move {
            let Ok(listener) = TcpListener::from_std(listener) else { return };
            loop {
                let Ok((stream, _)) = listener.accept().await else { continue };
                let (now, secret) = (serve_now.clone(), serve_secret.clone());
                tokio::spawn(async move {
                    let _ = serve(stream, &now, &secret).await;
                });
            }
        });
        Ok(Self { http, runtime, folder: Mutex::default(), port, secret, now, count: AtomicU64::new(1) })
    }

    /// From the next stream on it is kept there, or nowhere. What was kept is thrown away,
    /// with the stream that is on. Says whether anything changed.
    pub fn keep(&self, folder: Option<PathBuf>) -> std::io::Result<bool> {
        if *self.folder.lock().unwrap() == folder {
            return Ok(false);
        }
        self.clean();
        // Until it is known that the new one can be written to, nothing is kept.
        *self.folder.lock().unwrap() = None;
        if let Some(new) = &folder {
            empty(new)?;
        }
        *self.folder.lock().unwrap() = folder;
        Ok(true)
    }

    /// Begins to take a stream. What was taken before is thrown away.
    pub fn open(&self, source: &Source, glance: bool) -> Arc<Session> {
        let id = self.count.fetch_add(1, Ordering::Relaxed);
        let session = Arc::new(Session {
            id,
            folder: self.folder.lock().unwrap().as_ref().map(|f| f.join(id.to_string())),
            kept: Mutex::new(Kept { stage: Stage::Asking, parts: VecDeque::new(), first: 0, bytes: 0, given: 0 }),
            changed: Notify::new(),
            glance: AtomicBool::new(glance),
            watched: Notify::new(), paced: AtomicBool::new(false),
            answered: AtomicBool::new(false),
            over: AtomicBool::new(false),
            task: Mutex::default(),
        });
        self.put(Some(session.clone()));
        if !source.url.starts_with("http") || session.folder.as_ref().is_some_and(|f| std::fs::create_dir_all(f).is_err()) {
            session.set(Stage::Direct);
            return session;
        }
        // It holds the session, until it ends or `close` ends it.
        let (http, source, taken) = (self.http.clone(), source.clone(), session.clone());
        let task = self.runtime.spawn(async move {
            let end = take(&http, &source, &taken).await;
            if taken.stage() == Stage::Asking {
                taken.set(end);
            }
            taken.over.store(true, Ordering::Relaxed);
            taken.changed.notify_waiters();
        });
        *session.task.lock().unwrap() = Some(task.abort_handle());
        session
    }

    pub fn close(&self) {
        self.put(None);
    }
    fn put(&self, session: Option<Arc<Session>>) {
        let old = std::mem::replace(&mut *self.now.lock().unwrap(), session);
        if let Some(old) = old {
            old.close();
        }
    }

    pub fn address(&self, session: &Session, part: usize) -> String {
        format!("http://127.0.0.1:{}/{}/{}/{part}.ts", self.port, self.secret, session.id)
    }

    /// Throws away everything that is kept. For the end of the program.
    pub fn clean(&self) {
        self.close();
        if let Some(folder) = &*self.folder.lock().unwrap() {
            let _ = std::fs::remove_dir_all(folder);
            // The folder around it on another disk, which goes only when it is empty.
            let _ = folder.parent().map(std::fs::remove_dir);
        }
    }
}

/// Makes the folder. What an earlier run left there goes, if it was ended the hard way.
fn empty(folder: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder)
}

/// Answers libVLC: from the part that it asks for, on and on, as new ones come.
async fn serve(mut stream: TcpStream, now: &Mutex<Option<Arc<Session>>>, secret: &str) -> std::io::Result<()> {
    let mut head = Vec::new();
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let mut part = [0; 1024];
        let n = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut part)).await??;
        if n == 0 || head.len() > 16 * 1024 {
            return Ok(());
        }
        head.extend_from_slice(&part[..n]);
    }
    let head = String::from_utf8_lossy(&head);
    let mut path = head.strip_prefix("GET /").and_then(|r| r.split(' ').next()).unwrap_or_default().trim_end_matches(".ts").split('/');
    let (word, id, number) = (path.next(), path.next().and_then(|i| i.parse::<u64>().ok()), path.next().and_then(|i| i.parse::<usize>().ok()));
    let session = now.lock().unwrap().clone().filter(|s| word == Some(secret) && Some(s.id) == id);
    let (Some(session), Some(mut number)) = (session, number) else {
        return stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    };
    stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").await?;
    // How much libVLC has got, in time.
    let (began, mut got) = (Instant::now(), Duration::ZERO);
    loop {
        // Before the look at the list, or a part that comes in between would be missed.
        let changed = session.changed.notified();
        let early = got.saturating_sub(AHEAD).saturating_sub(began.elapsed());
        if session.paced.load(Ordering::Relaxed) && !early.is_zero() && !session.is_over() {
            let _ = tokio::time::timeout(early, changed).await;
        } else if let Some((at, place, length)) = session.give(number) {
            got += Duration::from_millis(length);
            match place {
                Place::Memory(bytes) => stream.write_all(&bytes).await?,
                // It can be thrown away just now, after a long pause.
                Place::File(file) => {
                    if let Ok(bytes) = tokio::fs::read(file).await {
                        stream.write_all(&bytes).await?;
                    }
                }
            }
            number = at + 1;
        } else if session.is_over() {
            return Ok(());
        } else {
            let _ = tokio::time::timeout(Duration::from_secs(1), changed).await;
        }
    }
}

async fn ask(http: &reqwest::Client, url: &str, source: &Source) -> Result<reqwest::Response, Stage> {
    let mut ask = http.get(url).header("User-Agent", agent(source));
    if let Some(from) = &source.referrer {
        ask = ask.header("Referer", from);
    }
    // Longer than the player waits when it has another source to go to.
    match tokio::time::timeout(Duration::from_secs(20), send(ask, 5)).await {
        Ok(Ok(answer)) if answer.status().is_success() => Ok(answer),
        _ => Err(Stage::Dead),
    }
}

/// All of a small answer: a playlist, or one part.
async fn whole(http: &reqwest::Client, url: &str, source: &Source, patience: Duration) -> Option<(Vec<u8>, url::Url)> {
    let get = async {
        let answer = ask(http, url, source).await.ok()?;
        let at = answer.url().clone();
        Some((answer.bytes().await.ok()?.to_vec(), at))
    };
    tokio::time::timeout(patience, get).await.ok().flatten()
}

fn is_ts(bytes: &[u8]) -> bool {
    bytes.first() == Some(&0x47) && bytes.get(PACKET).is_none_or(|b| *b == 0x47)
}

/// Takes the stream until it ends. What it returns counts only if nothing was kept.
async fn take(http: &reqwest::Client, source: &Source, session: &Session) -> Stage {
    let mut answer = match ask(http, &source.url, source).await {
        Ok(answer) => answer,
        Err(stage) => return stage,
    };
    session.answered.store(true, Ordering::Relaxed);
    let at = answer.url().clone();
    let mut start = Vec::new();
    while start.len() < PACKET * 2 {
        match tokio::time::timeout(Duration::from_secs(12), answer.chunk()).await {
            Ok(Ok(Some(part))) => start.extend_from_slice(&part),
            _ => break,
        }
    }
    let takes = session.folder.is_some() || session.is_glance();
    if is_ts(&start) && start.len() > PACKET && takes {
        return raw(answer, start, session).await;
    }
    if !start.starts_with(b"#EXTM3U") {
        let page = String::from_utf8_lossy(&start).trim_start().to_ascii_lowercase();
        return if start.is_empty() || page.starts_with("<!doctype html") || page.starts_with("<html") { Stage::Dead } else { Stage::Direct };
    }
    if !takes {
        return Stage::Direct;
    }
    while let Ok(Ok(Some(part))) = tokio::time::timeout(Duration::from_secs(12), answer.chunk()).await {
        start.extend_from_slice(&part);
        if start.len() > 4 << 20 {
            return Stage::Direct;
        }
    }
    hls(http, source, session, &String::from_utf8_lossy(&start), at).await
}

/// One endless answer. Its time is that of the clock on the wall.
async fn raw(mut answer: reqwest::Response, mut bytes: Vec<u8>, session: &Session) -> Stage {
    let mut since = Instant::now();
    let mut first = true;
    while let Ok(Ok(Some(part))) = tokio::time::timeout(SILENT, answer.chunk()).await {
        bytes.extend_from_slice(&part);
        let age = since.elapsed();
        if age > Duration::from_secs(2) || (first && age > Duration::from_millis(600)) {
            // Whole packets only, so that every part can be the first one.
            let rest = bytes.split_off(bytes.len() / PACKET * PACKET);
            let whole = std::mem::replace(&mut bytes, rest);
            if session.add(whole, age.as_millis() as u64, 0).await.is_err() {
                break;
            }
            since = Instant::now();
            first = false;
        }
    }
    Stage::Dead
}

#[derive(Debug, PartialEq)]
struct Variant {
    url: String,
    bandwidth: u64,
    height: u32,
}

#[derive(Debug, PartialEq)]
struct Item {
    url: String,
    length: u64,
}

#[derive(Debug, Default, PartialEq)]
struct Media {
    /// The number of the first item.
    sequence: u64,
    /// Seconds between two looks at the list.
    target: u64,
    items: Vec<Item>,
    /// Something in it cannot be put one after another.
    direct: bool,
}

/// A value of a line such as `#EXT-X-MEDIA:TYPE=AUDIO,URI="a,b.m3u8"`.
fn value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = line.split_once(':')?.1;
    loop {
        let (key, after) = rest.split_once('=')?;
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') { quoted.split_once('"')? } else { after.split_at(after.find(',').unwrap_or(after.len())) };
        if key.trim() == name {
            return Some(value);
        }
        rest = next.trim_start_matches(',');
    }
}

/// The qualities whose sound is in the same parts, the best first.
fn variants(text: &str) -> Vec<Variant> {
    let apart: Vec<&str> = text.lines().filter(|l| l.starts_with("#EXT-X-MEDIA:") && value(l, "TYPE") == Some("AUDIO") && value(l, "URI").is_some()).filter_map(|l| value(l, "GROUP-ID")).collect();
    let mut all = Vec::new();
    let mut lines = text.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if !line.starts_with("#EXT-X-STREAM-INF:") {
            continue;
        }
        let Some(url) = lines.by_ref().find(|l| !l.is_empty() && !l.starts_with('#')) else { break };
        if value(line, "AUDIO").is_some_and(|group| apart.contains(&group)) {
            continue;
        }
        let height = value(line, "RESOLUTION").and_then(|r| r.split_once('x')?.1.parse().ok()).unwrap_or(0);
        all.push(Variant { url: url.into(), bandwidth: value(line, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0), height });
    }
    all.sort_by_key(|v| std::cmp::Reverse(v.bandwidth));
    // More than full HD costs much and shows little in a window.
    if all.iter().any(|v| v.height <= 1080) {
        all.retain(|v| v.height <= 1080);
    }
    all
}

/// The best of them for a picture behind the page. One without lines can be sound alone.
fn small(all: &[Variant]) -> usize {
    let lines = all.iter().any(|v| v.height > 0);
    let fits = |v: &Variant| if lines { (1..=SMALL).contains(&v.height) } else { v.bandwidth <= 2_500_000 };
    all.iter().position(fits).or_else(|| all.iter().rposition(|v| v.height > 0)).unwrap_or(all.len().saturating_sub(1))
}

fn media(text: &str) -> Media {
    let mut media = Media { target: 6, ..Media::default() };
    let mut length = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            length = rest.split(',').next().and_then(|n| n.trim().parse::<f64>().ok()).filter(|n| n.is_finite() && *n >= 0.0);
        } else if let Some(n) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            media.sequence = n.trim().parse().unwrap_or(0);
        } else if let Some(n) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            media.target = n.trim().parse::<f64>().map_or(6, |n| n.clamp(1.0, 30.0) as u64);
        } else if line.starts_with("#EXT-X-KEY:") {
            media.direct |= value(line, "METHOD") != Some("NONE");
        } else if ["#EXT-X-MAP", "#EXT-X-BYTERANGE", "#EXT-X-ENDLIST"].iter().any(|t| line.starts_with(t)) {
            media.direct = true;
        } else if !line.starts_with('#') {
            let length = (length.take().unwrap_or(media.target as f64) * 1000.0) as u64;
            media.items.push(Item { url: line.into(), length });
        }
    }
    media
}

/// What libVLC has not got yet comes once more, now in the best quality. The newest first:
/// so the picture gets better once, and never goes back.
async fn sharpen(http: &reqwest::Client, source: &Source, session: &Session, list: &Media, base: &url::Url) {
    for (number, sequence, length) in session.waiting() {
        let item = sequence.checked_sub(list.sequence).and_then(|at| list.items.get(at as usize)).filter(|i| i.length.abs_diff(length) < 1500);
        let Some(url) = item.and_then(|i| base.join(&i.url).ok()) else { return };
        let began = Instant::now();
        let Some((bytes, _)) = whole(http, url.as_str(), source, Duration::from_millis(length)).await else { return };
        // On a slow line the next new part is more important.
        if !is_ts(&bytes) || !session.better(number, bytes).await || began.elapsed().as_millis() as u64 > length / 3 {
            return;
        }
    }
}

async fn hls(http: &reqwest::Client, source: &Source, session: &Session, text: &str, at: url::Url) -> Stage {
    let is_master = text.contains("#EXT-X-STREAM-INF");
    let mut choices = if is_master { variants(text) } else { vec![Variant { url: at.to_string(), bandwidth: 0, height: 0 }] };
    if choices.is_empty() {
        return Stage::Direct;
    }
    // The next item to take, and since when there was none.
    let (mut next, mut news) = (None::<u64>, Instant::now());
    let mut slow = 0;
    // The parts so far are of a lower quality, only for a glance.
    let mut coarse = false;
    loop {
        let looked = Instant::now();
        // The same parts have the same numbers in every quality, so it can change on the way.
        let glance = session.is_glance();
        let choice = if glance { small(&choices) } else { 0 };
        if choice > 0 && !coarse {
            coarse = true;
            session.pace(true);
        }
        let list = if !is_master && next.is_none() {
            Some((text.as_bytes().to_vec(), at.clone()))
        } else if let Ok(url) = at.join(&choices[choice].url) {
            whole(http, url.as_str(), source, Duration::from_secs(12)).await
        } else {
            None
        };
        let mut wait = Duration::from_secs(1);
        if let Some((bytes, base)) = list.filter(|(b, _)| b.starts_with(b"#EXTM3U")) {
            let list = media(&String::from_utf8_lossy(&bytes));
            if list.direct && next.is_none() {
                return Stage::Direct;
            }
            if coarse && !glance {
                sharpen(http, source, session, &list, &base).await;
                coarse = false;
                session.pace(false);
            }
            let end = list.sequence + list.items.len() as u64;
            // At the start a little before the newest; and again so when the server
            // has begun to count anew.
            let from = match next {
                Some(n) if n <= end && n + 1000 > list.sequence => n.max(list.sequence),
                _ => end.saturating_sub(BEHIND as u64).max(list.sequence),
            };
            let (mut taken, mut done) = (false, end);
            for (number, item) in (from..).zip(&list.items[(from - list.sequence) as usize..]) {
                let Ok(url) = base.join(&item.url) else { continue };
                let began = Instant::now();
                let patience = Duration::from_secs(20);
                let mut part = whole(http, url.as_str(), source, patience).await;
                if part.is_none() {
                    part = whole(http, url.as_str(), source, patience).await;
                }
                // One that is missing leaves a gap, and the rest goes on.
                let Some((bytes, _)) = part else { continue };
                if !is_ts(&bytes) {
                    if next.is_none() {
                        return Stage::Direct;
                    }
                    continue;
                }
                if session.add(bytes, item.length, number).await.is_err() {
                    return Stage::Direct;
                }
                next.get_or_insert(from);
                taken = true;
                // A line that is too slow for this quality gets the next lower one.
                slow = if began.elapsed().as_millis() as u64 > item.length * 9 / 10 { slow + 1 } else { 0 };
                if slow >= 2 && choices.len() > 1 {
                    choices.remove(choice);
                    slow = 0;
                }
                // It is watched now: the rest of these come in the better quality.
                if glance && !session.is_glance() && choice > 0 {
                    done = number + 1;
                    break;
                }
            }
            if taken {
                news = Instant::now();
            }
            next = next.map(|_| done);
            // As the standard says: the length of a part, and half of it after no news.
            wait = Duration::from_millis(list.items.last().map_or(list.target * 1000, |i| i.length).clamp(1000, list.target * 1000) / if taken { 1 } else { 2 });
        }
        if news.elapsed() > SILENT || (next.is_none() && news.elapsed() > Duration::from_secs(20)) {
            return Stage::Dead;
        }
        // Whoever begins to watch does not wait for the next look.
        let _ = tokio::time::timeout(wait.saturating_sub(looked.elapsed()).max(Duration::from_millis(300)), session.watched.notified()).await;
    }
}

/// The folder for what is kept, inside of the program's cache.
pub fn folder(cache: &Path) -> PathBuf {
    cache.join("live")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_of_a_line() {
        let line = r#"#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="a",NAME="x, y=z",URI="b,c.m3u8""#;
        assert_eq!(value(line, "TYPE"), Some("AUDIO"));
        assert_eq!(value(line, "GROUP-ID"), Some("a"));
        assert_eq!(value(line, "URI"), Some("b,c.m3u8"));
        assert_eq!(value(line, "LANGUAGE"), None);
    }

    #[test]
    fn the_best_quality_with_its_sound_inside() {
        let text = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"apart\",URI=\"a.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"inside\",NAME=\"x\"\n\
            #EXT-X-STREAM-INF:BANDWIDTH=9000,RESOLUTION=1920x1080,AUDIO=\"apart\"\napart.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1000,RESOLUTION=640x360\nlow.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=5000,RESOLUTION=1280x720,AUDIO=\"inside\"\n\n# note\nhigh.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=20000,RESOLUTION=3840x2160\nhuge.m3u8\n";
        assert_eq!(variants(text).iter().map(|v| v.url.as_str()).collect::<Vec<_>>(), ["high.m3u8", "low.m3u8"]);
    }

    #[test]
    fn a_small_picture_for_a_glance() {
        let all = |list: &[(u32, u64)]| list.iter().map(|&(height, bandwidth)| Variant { url: String::new(), bandwidth, height }).collect::<Vec<_>>();
        assert_eq!(small(&all(&[(1080, 7_000), (720, 4_000), (540, 2_000), (360, 1_000), (0, 64)])), 2);
        // None that small: the smallest with a picture, and not the sound alone.
        assert_eq!(small(&all(&[(1080, 7_000), (720, 4_000), (0, 64)])), 1);
        // Nothing is said of the lines.
        assert_eq!(small(&all(&[(0, 5_000_000), (0, 2_000_000), (0, 900_000)])), 1);
        assert_eq!(small(&all(&[(0, 5_000_000)])), 0);
    }

    #[tokio::test]
    async fn a_glance_stays_in_the_memory_until_it_is_watched() {
        let folder = std::env::temp_dir().join(format!("freetv-glance-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut session = kept(0);
        (session.folder, session.glance) = (Some(folder.clone()), AtomicBool::new(true));
        let files = || std::fs::read_dir(&folder).unwrap().count();
        let parts = |s: &Session| s.kept.lock().unwrap().parts.len();
        for n in 0..12 {
            session.add(vec![0x47; PACKET], 6000, 100 + n).await.unwrap();
        }
        // Half a minute of it, and no timeline.
        assert_eq!((parts(&session), files(), session.rewinds()), (5, 0, false));
        assert_eq!(session.span(), (42_000, 72_000));
        session.watch();
        session.add(vec![0x47; PACKET], 6000, 112).await.unwrap();
        assert_eq!((parts(&session), files(), session.rewinds()), (6, 1, true));
        assert!(matches!(session.give(22), Some((22, Place::File(_), 6000))));
        // Two parts wait for libVLC when it has got 17 to 20. They can still get better, and those that it has cannot.
        assert!(matches!(session.give(0), Some((17, Place::Memory(_), 6000))) && session.give(20).is_some());
        assert_eq!(session.waiting(), [(22, 112, 6000), (21, 111, 6000)]);
        assert!(session.better(21, vec![0x47; 3 * PACKET]).await && !session.better(20, vec![0x47; 3 * PACKET]).await);
        assert_eq!((files(), session.kept.lock().unwrap().bytes), (2, 8 * PACKET as u64));
        assert!(matches!(session.give(21), Some((21, Place::File(_), 6000))));
        drop(session);
        assert!(!folder.exists());
    }

    #[test]
    fn the_parts_of_a_playlist() {
        let list = media("#EXTM3U\n#EXT-X-TARGETDURATION:8\n#EXT-X-MEDIA-SEQUENCE:41\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:7.5,\na.ts\n#EXT-X-DISCONTINUITY\n#EXTINF:4,x\nb.ts?q=1\n");
        assert_eq!((list.sequence, list.target, list.direct), (41, 8, false));
        assert_eq!(list.items, [Item { url: "a.ts".into(), length: 7500 }, Item { url: "b.ts?q=1".into(), length: 4000 }]);
        for line in ["#EXT-X-MAP:URI=\"i.mp4\"", "#EXT-X-KEY:METHOD=AES-128,URI=\"k\"", "#EXT-X-ENDLIST"] {
            assert!(media(&format!("#EXTM3U\n{line}\n#EXTINF:1,\na.ts\n")).direct, "{line}");
        }
    }

    fn kept(parts: usize) -> Session {
        let part = |i| Part { start: i as u64 * 6000, length: 6000, bytes: 1, sequence: i as u64, place: Place::File(PathBuf::new()) };
        // The first ten are gone already.
        let kept = Kept { stage: Stage::Ready, parts: (10..10 + parts).map(part).collect(), first: 10, bytes: parts as u64, given: 0 };
        Session { id: 1, folder: None, kept: Mutex::new(kept), changed: Notify::new(), glance: AtomicBool::new(false), watched: Notify::new(), paced: AtomicBool::new(false), answered: AtomicBool::new(false), over: AtomicBool::new(false), task: Mutex::default() }
    }

    #[tokio::test]
    async fn moves_to_another_folder() {
        let base = std::env::temp_dir().join(format!("freetv-keep-{}", std::process::id()));
        let shift = Shift::new(crate::http().unwrap(), tokio::runtime::Handle::current()).unwrap();
        let (one, two) = (base.join("one").join("live"), base.join("two").join("live"));
        // What an earlier run left there goes.
        std::fs::create_dir_all(one.join("1")).unwrap();
        assert!(shift.keep(Some(one.clone())).unwrap());
        assert!(one.exists() && !one.join("1").exists());
        assert!(!shift.keep(Some(one.clone())).unwrap());
        assert!(shift.keep(Some(two.clone())).unwrap());
        assert!(two.exists() && !base.join("one").exists());
        // Another file in the folder around it is not the program's.
        std::fs::write(base.join("two").join("mine.txt"), "x").unwrap();
        assert!(shift.keep(None).unwrap());
        assert!(!two.exists() && base.join("two").join("mine.txt").exists());
        // Where a file stands in the way, nothing is kept.
        assert!(shift.keep(Some(base.join("two").join("mine.txt").join("live"))).is_err());
        assert!(shift.folder.lock().unwrap().is_none());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn where_a_step_goes() {
        let session = kept(10);
        assert_eq!(session.span(), (60_000, 120_000));
        assert_eq!(session.live(0), Some((17, 102_000)));
        assert_eq!(session.live(109_000), Some((18, 108_000)));
        assert_eq!(session.live(119_000), Some((18, 108_000)));
        // To a time, before everything, and after everything.
        assert_eq!(session.part_at(110_000, 73_000), Some((12, 72_000)));
        assert_eq!(session.part_at(110_000, 0), Some((10, 60_000)));
        assert_eq!(session.part_at(70_000, 999_000), Some((19, 114_000)));
        // A step that is shorter than a part still moves on, or back.
        assert_eq!(session.part_at(72_500, 73_000), Some((13, 78_000)));
        assert_eq!(session.part_at(77_000, 76_000), Some((12, 72_000)));
        assert_eq!(session.part_at(73_000, 72_500), Some((11, 66_000)));
    }
}
