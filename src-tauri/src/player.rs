//! Plays a channel: tries its sources one after another, connects again when a
//! stream breaks, and tells the page what is on the screen.
//!
//! libVLC lives on a thread of its own, because stopping a stream can take a
//! second and the window must not wait for it.

use crate::catalogue::{Source, is_stream};
use crate::shift::{Session, Shift, Stage};
use crate::vlc::{State, Track, Vlc};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// So long a source may take until its first picture.
const PATIENCE: Duration = Duration::from_secs(14);
/// For a server that says nothing at all, while there is another source to try.
const SILENCE: Duration = Duration::from_secs(7);
/// For the last source there is: nothing better comes after it.
const LAST: Duration = Duration::from_secs(28);
/// A picture that stands still so long is "loading", and after so long the source is given up.
const STILL: Duration = Duration::from_secs(3);
const STUCK: Duration = Duration::from_secs(15);
const BLINK: Duration = Duration::from_millis(1200);
/// A source that played so long and broke gets another try before the next one.
const GOOD: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// All of the picture, with black beside it.
    #[default]
    Fit,
    /// The whole window, cutting what does not fit.
    Fill,
    /// The whole window, out of shape.
    Stretch,
}

pub enum Order {
    /// `glance`: only behind the page, until `Watch`.
    Play { token: u64, sources: Vec<Source>, first: usize, glance: bool },
    Watch,
    /// The window is on the screen, or it is minimized.
    Seen(bool),
    Stop,
    Pause(bool),
    Volume(i32),
    Mute(bool),
    Shape(Shape),
    Window(u32, u32),
    Audio(i32),
    Subtitle(i32),
    /// To this second of what is kept.
    Seek(u64),
    /// To what is on the air now.
    Live,
    /// Opens the same source once more: it is kept somewhere else from now on.
    Again,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Idle,
    Opening,
    Playing,
    Paused,
    /// The picture stands still and waits for the stream.
    Waiting,
    /// None of the sources plays.
    Failed,
}

/// What the page shows. Sent whenever something of it changes.
#[derive(Clone, PartialEq, Eq, Debug, Default, serde::Serialize)]
pub struct Status {
    pub token: u64,
    pub phase: Phase,
    /// The place of the source in the list that came with `Play`.
    pub source: usize,
    pub picture: bool,
    pub width: u32,
    pub height: u32,
    pub audio: Vec<Track>,
    pub audio_track: i32,
    pub subtitles: Vec<Track>,
    pub subtitle: i32,
    /// It can be rewound: from `oldest` to `newest`, and it is at `at` now. Seconds.
    pub rewinds: bool,
    pub oldest: u64,
    pub newest: u64,
    pub at: u64,
    pub live: bool,
}

struct Playing {
    sources: Vec<Source>,
    session: Arc<Session>,
    /// libVLC has the stream: from the files, or by itself.
    given: bool,
    /// The time at which what libVLC plays now begins.
    from: u64,
    /// When it was live, and where it was then.
    air: Option<(Instant, u64)>,
    /// On the way to another time. The page keeps its picture meanwhile.
    seeks: bool,
    /// How many more sources may be tried before it is given up.
    left: usize,
    since: Instant,
    /// When the clock of the stream last moved, and where it stood.
    moved: Instant,
    time: i64,
    /// When it began to play, if it did.
    began: Option<Instant>,
    /// When there was last a picture.
    pictured: Option<Instant>,
}

struct Player {
    vlc: Vlc,
    shift: Arc<Shift>,
    now: Option<Playing>,
    status: Status,
    volume: i32,
    muted: bool,
    shape: Shape,
    window: (u32, u32),
    glance: bool,
    seen: bool,
    /// The track of the picture that is off, because nobody sees it.
    unseen: Option<i32>,
}

fn options(source: &Source) -> Vec<String> {
    let mut all = Vec::new();
    if let Some(agent) = &source.agent {
        all.push(format!(":http-user-agent={agent}"));
    }
    if let Some(from) = &source.referrer {
        all.push(format!(":http-referrer={from}"));
    }
    all
}

/// So far behind the air it still counts as live.
const NEAR: u64 = 4_000;

impl Playing {
    fn position(&self) -> u64 {
        self.from + self.time.max(0) as u64
    }
    /// Where the picture would be, had nobody rewound or paused it. The newest that is
    /// kept is always some parts ahead of that, and comes in jumps; the clock does not.
    fn air(&self) -> u64 {
        let newest = self.session.span().1;
        self.air.map_or(newest, |(at, position)| (position + at.elapsed().as_millis() as u64).min(newest))
    }
}

impl Player {
    fn start(&mut self, at: usize) {
        let Some(now) = &mut self.now else { return };
        now.session = self.shift.open(&now.sources[at], self.glance);
        self.begin(at);
    }

    /// Waits for the stream that was opened.
    fn begin(&mut self, at: usize) {
        let Some(now) = &mut self.now else { return };
        self.unseen = None;
        now.given = false;
        now.from = 0;
        now.air = None;
        now.seeks = false;
        now.since = Instant::now();
        now.moved = now.since;
        now.time = 0;
        now.began = None;
        now.pictured = None;
        self.vlc.stop();
        self.status = Status { token: self.status.token, phase: Phase::Opening, source: at, audio_track: -1, subtitle: -1, ..Status::default() };
    }

    /// Gives libVLC the stream, as soon as it is known what it is.
    fn give(&mut self) {
        let Some(now) = &mut self.now else { return };
        let source = &now.sources[self.status.source];
        // Before the stream: a channel that is only looked at must not speak first.
        self.vlc.mute(self.muted);
        now.given = match now.session.stage() {
            Stage::Asking => return,
            Stage::Ready => self.vlc.play(&self.shift.address(&now.session, 0), &[":no-http-reconnect".into()]),
            Stage::Direct => is_stream(&source.url) && self.vlc.play(&source.url, &options(source)),
            Stage::Dead => false,
        };
        if now.given { self.apply_shape() } else { self.next() }
    }

    /// Plays on from a part of what is kept.
    fn jump(&mut self, to: Option<(usize, u64)>) {
        let (Some(now), Some((part, start))) = (&mut self.now, to) else { return };
        self.vlc.play(&self.shift.address(&now.session, part), &[":no-http-reconnect".into()]);
        now.from = start;
        now.time = 0;
        now.seeks = true;
        now.since = Instant::now();
        now.moved = now.since;
        now.began = None;
        self.status.phase = Phase::Waiting;
        self.apply_shape();
    }

    /// The next source, or the end of the list.
    fn next(&mut self) {
        let Some(now) = &mut self.now else { return };
        if now.left == 0 {
            self.vlc.stop();
            self.shift.close();
            self.now = None;
            self.status = Status { token: self.status.token, phase: Phase::Failed, source: self.status.source, ..Status::default() };
            return;
        }
        now.left -= 1;
        let at = (self.status.source + 1) % now.sources.len();
        self.start(at);
    }

    fn apply_shape(&self) {
        let (w, h) = self.window;
        let window = (w > 0 && h > 0).then(|| format!("{w}:{h}"));
        self.vlc.crop(window.as_deref().filter(|_| self.shape == Shape::Fill));
        self.vlc.aspect(window.as_deref().filter(|_| self.shape == Shape::Stretch));
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Play { token, sources, first, glance } => {
                self.status = Status { token, ..Status::default() };
                self.glance = glance;
                if sources.is_empty() {
                    self.now = None;
                    self.vlc.stop();
                    self.shift.close();
                    self.status.phase = Phase::Failed;
                    return;
                }
                let first = first.min(sources.len() - 1);
                let at = Instant::now();
                let session = self.shift.open(&sources[first], glance);
                self.now = Some(Playing { left: sources.len() - 1, sources, session, given: false, from: 0, air: None, seeks: false, since: at, moved: at, time: 0, began: None, pictured: None });
                self.begin(first);
            }
            Order::Watch => {
                self.glance = false;
                if let Some(now) = &self.now {
                    now.session.watch();
                }
            }
            Order::Seen(on) => {
                self.seen = on;
                if let Some(track) = self.unseen.take_if(|_| on) {
                    self.vlc.set_video_track(track);
                    self.apply_shape();
                }
            }
            Order::Stop => {
                self.now = None;
                self.vlc.stop();
                self.shift.close();
                self.status = Status { token: self.status.token, ..Status::default() };
            }
            Order::Pause(on) => self.vlc.pause(on),
            Order::Volume(percent) => {
                self.volume = percent;
                self.vlc.volume(percent);
            }
            Order::Mute(on) => {
                self.muted = on;
                self.vlc.mute(on);
            }
            Order::Shape(shape) => {
                self.shape = shape;
                self.apply_shape();
            }
            Order::Window(w, h) => {
                if self.window != (w, h) {
                    self.window = (w, h);
                    if self.shape != Shape::Fit {
                        self.apply_shape();
                    }
                }
            }
            Order::Audio(id) => self.vlc.set_audio_track(id),
            Order::Subtitle(id) => self.vlc.set_subtitle(id),
            Order::Seek(second) if self.status.rewinds => {
                let Some(now) = &self.now else { return };
                let to = second * 1000;
                if to + 1000 >= now.air() {
                    return self.obey(Order::Live);
                }
                let part = now.session.part_at(now.position(), to);
                self.jump(part);
            }
            Order::Live if self.status.rewinds => {
                let Some(now) = &mut self.now else { return };
                let part = now.session.live(now.air());
                now.air = None;
                self.jump(part);
            }
            Order::Again => {
                let Some(now) = &mut self.now else { return };
                now.left = now.sources.len() - 1;
                let at = self.status.source;
                self.start(at);
            }
            Order::Seek(_) | Order::Live => {}
        }
    }

    /// Looks at libVLC and moves on where it has to.
    fn look(&mut self) {
        let Some(now) = &mut self.now else { return };
        let patience = if now.left == 0 {
            LAST
        } else if !now.given && !now.session.has_answered() {
            SILENCE
        } else {
            PATIENCE
        };
        if !now.given {
            return if now.since.elapsed() > patience { self.next() } else { self.give() };
        }
        let state = self.vlc.state();
        let time = self.vlc.time();
        if time != now.time {
            now.time = time;
            now.moved = Instant::now();
        }
        if state == State::Paused {
            now.moved = Instant::now();
        }
        let picture = self.vlc.has_picture();
        // Radio has a clock and no picture.
        let runs = state == State::Playing && (picture || time > 1500);
        match (now.began, state) {
            (Some(began), State::Over) if began.elapsed() > GOOD => {
                now.left = now.sources.len() - 1;
                let at = self.status.source;
                return self.start(at);
            }
            (_, State::Over) => return self.next(),
            (None, _) if now.since.elapsed() > patience => return self.next(),
            (Some(_), State::Playing) if now.moved.elapsed() > STUCK => return self.next(),
            _ => {}
        }
        if runs && now.began.is_none() {
            now.began = Some(Instant::now());
            now.moved = Instant::now();
            now.seeks = false;
            if now.air.is_none() {
                now.air = Some((now.moved, now.position()));
            }
        }
        // The sound opens some time after the picture, with a volume of its own.
        if now.began.is_none_or(|b| b.elapsed() < Duration::from_secs(3)) {
            self.vlc.volume(self.volume);
            self.vlc.mute(self.muted);
        }
        let status = &mut self.status;
        status.phase = match state {
            State::Paused => Phase::Paused,
            _ if now.seeks => Phase::Waiting,
            _ if now.began.is_none() => Phase::Opening,
            _ if now.moved.elapsed() > STILL => Phase::Waiting,
            _ => Phase::Playing,
        };
        // Another quality makes the picture anew, in a quarter of a second. The page keeps it meanwhile.
        if picture {
            now.pictured = Some(Instant::now());
        }
        if !now.seeks && (picture || now.pictured.is_none_or(|at| at.elapsed() > BLINK)) {
            status.picture = picture;
            (status.width, status.height) = if picture { self.vlc.size() } else { (0, 0) };
        }
        status.rewinds = now.session.rewinds();
        if status.rewinds {
            let (oldest, air) = (now.session.span().0, now.air());
            let at = now.position().clamp(oldest, air.max(oldest));
            (status.oldest, status.newest, status.at) = (oldest / 1000, air / 1000, at / 1000);
            status.live = now.air.is_none() || air.saturating_sub(at) < NEAR;
        }
        if now.began.is_some() {
            // Minimized, only the sound is of use. One without sound needs its picture to go on.
            if !self.seen && self.unseen.is_none() && picture && !status.audio.is_empty() {
                let track = self.vlc.video_track();
                if track >= 0 {
                    self.vlc.set_video_track(-1);
                    self.unseen = Some(track);
                }
            }
            status.audio = self.vlc.audio_tracks();
            status.audio_track = self.vlc.audio_track();
            status.subtitles = self.vlc.subtitles();
            status.subtitle = self.vlc.subtitle();
        }
    }
}

/// The orders that wait. Of several channels in a row only the last is opened:
/// somebody who runs along the cards does not want each of them.
fn waiting(first: Order, orders: &Receiver<Order>) -> Vec<Order> {
    let mut all = vec![first];
    all.extend(orders.try_iter());
    if let Some(last) = all.iter().rposition(|o| matches!(o, Order::Play { .. } | Order::Stop)) {
        let mut at = 0;
        all.retain(|o| {
            at += 1;
            at > last || !matches!(o, Order::Play { .. } | Order::Stop | Order::Pause(_) | Order::Audio(_) | Order::Subtitle(_) | Order::Seek(_) | Order::Live)
        });
    }
    all
}

/// Starts libVLC. `say` gets every new status, `ready` its version or why it did not start.
pub fn start(folder: PathBuf, hwnd: isize, shift: Arc<Shift>, say: impl Fn(&Status) + Send + 'static, ready: impl FnOnce(Result<String, String>) + Send + 'static) -> Sender<Order> {
    let (send, orders) = channel();
    std::thread::spawn(move || {
        let vlc = match Vlc::open(&folder, hwnd) {
            Ok(vlc) => vlc,
            Err(e) => return ready(Err(e)),
        };
        ready(Ok(vlc.version()));
        let mut player = Player { vlc, shift, now: None, status: Status::default(), volume: 80, muted: false, shape: Shape::Fit, window: (0, 0), glance: false, seen: true, unseen: None };
        let mut said = Status::default();
        loop {
            // Without a channel there is nothing to look at, and little when it simply plays.
            let steady = player.now.as_ref().and_then(|n| n.began).is_some_and(|b| b.elapsed() > GOOD);
            let order = if player.now.is_some() { orders.recv_timeout(Duration::from_millis(if steady { 300 } else { 120 })) } else { orders.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match order {
                Ok(order) => waiting(order, &orders).into_iter().for_each(|o| player.obey(o)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            player.look();
            if player.status != said {
                said = player.status.clone();
                say(&said);
            }
        }
    });
    send
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(url: &str) -> Source {
        Source { url: url.into(), quality: None, feed: None, agent: None, referrer: None, geo: false }
    }

    #[test]
    fn only_the_last_of_several_channels_is_opened() {
        let (send, orders) = channel();
        for order in [Order::Pause(true), Order::Volume(30), Order::Play { token: 2, sources: vec![], first: 0, glance: false }, Order::Mute(true)] {
            send.send(order).unwrap();
        }
        let all = waiting(Order::Play { token: 1, sources: vec![], first: 0, glance: true }, &orders);
        assert!(matches!(all[..], [Order::Volume(30), Order::Play { token: 2, .. }, Order::Mute(true)]));
    }

    /// Plays a real channel, without a window on the screen, and rewinds it. It needs
    /// the network: `cargo test -- --ignored`. `FREETV_TEST` can name an address of its own.
    #[test]
    #[ignore]
    fn a_dead_source_is_left_and_a_live_one_rewinds() {
        let live = std::env::var("FREETV_TEST").unwrap_or("https://tv.cdn.xsg.ge/gpb-1tv/index.m3u8".into());
        let (said, heard) = channel();
        let (ready, version) = channel();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vlc");
        // Under the window for messages: nothing of it ever shows. Its thread has to
        // answer, because libVLC makes its own window inside of it.
        let (made, hwnd) = channel();
        std::thread::spawn(move || {
            use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, HWND_MESSAGE};
            made.send(crate::surface::create(HWND_MESSAGE as isize, 640, 360)).unwrap();
            // SAFETY: an ordinary message loop.
            unsafe {
                let mut message = std::mem::zeroed();
                while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&message);
                }
            }
        });
        let hwnd = hwnd.recv().unwrap();
        assert_ne!(hwnd, 0);
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let keep = std::env::temp_dir().join(format!("freetv-test-{}", std::process::id()));
        let shift = Arc::new(Shift::new(crate::http().unwrap(), runtime.handle().clone()).unwrap());
        shift.keep(Some(keep.clone())).unwrap();
        let orders = start(folder, hwnd, shift.clone(), move |s| said.send(s.clone()).unwrap_or_default(), move |v| ready.send(v).unwrap());
        assert!(version.recv_timeout(Duration::from_secs(30)).unwrap().unwrap().starts_with("3.0"));
        let began = Instant::now();
        let until = |what: &str, is: &dyn Fn(&Status) -> bool| {
            let end = Instant::now() + Duration::from_secs(40);
            loop {
                let status = heard.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("never {what}"));
                assert_ne!(status.phase, Phase::Failed);
                if is(&status) {
                    println!("{:>6} ms: {what}: {status:?}", began.elapsed().as_millis());
                    return status;
                }
            }
        };
        orders.send(Order::Mute(true)).unwrap();
        orders.send(Order::Play { token: 7, sources: vec![source("https://127.0.0.1:9/none.m3u8"), source(&live)], first: 0, glance: true }).unwrap();
        let first = until("plays", &|s| s.phase == Phase::Playing && s.width > 0);
        assert_eq!((first.token, first.source), (7, 1));
        // Behind the page it is not kept. Then somebody watches it.
        assert!(!first.rewinds);
        let files = || std::fs::read_dir(&keep).unwrap().flat_map(|d| std::fs::read_dir(d.unwrap().path())).flatten().count();
        assert_eq!(files(), 0);
        orders.send(Order::Watch).unwrap();
        until("can be rewound", &|s| s.rewinds);
        until("went on", &|s| s.at >= 9 && s.phase == Phase::Playing);
        orders.send(Order::Seek(0)).unwrap();
        assert!(!until("rewound", &|s| s.at <= 3 && s.phase == Phase::Playing).live);
        until("goes on from there", &|s| s.at == 5 && s.phase == Phase::Playing);
        orders.send(Order::Pause(true)).unwrap();
        let paused = until("paused", &|s| s.phase == Phase::Paused);
        let later = until("kept more while it stood", &|s| s.newest > paused.newest);
        assert!(later.at <= paused.at + 1);
        orders.send(Order::Pause(false)).unwrap();
        until("goes on after the pause", &|s| s.phase == Phase::Playing && s.at > paused.at);
        orders.send(Order::Live).unwrap();
        until("is live again", &|s| s.phase == Phase::Playing && s.live && s.at > later.at + 3);
        assert!(files() > 0);
        // Minimized, it goes on without the picture.
        orders.send(Order::Seen(false)).unwrap();
        let unseen = until("plays without a picture", &|s| s.phase == Phase::Playing && !s.picture);
        until("goes on unseen", &|s| s.phase == Phase::Playing && s.at > unseen.at + 3);
        orders.send(Order::Seen(true)).unwrap();
        until("has its picture again", &|s| s.phase == Phase::Playing && s.picture);
        shift.clean();
        assert!(!keep.exists());
    }
}
