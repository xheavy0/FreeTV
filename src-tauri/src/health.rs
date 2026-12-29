//! Whether a stream is on the air: asks its server for the first bytes, the way
//! a player would. Many free streams come and go, and some only play in one country.

use crate::catalogue::Source;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// So many servers are asked at a time.
const AT_ONCE: usize = 24;
const LIVE_FOR: Duration = Duration::from_secs(30 * 60);
const DOWN_FOR: Duration = Duration::from_secs(5 * 60);
/// As much as is read of a playlist.
const HEAD: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Live,
    Down,
    /// The server refuses this country.
    Geo,
    /// Not a web address, or a server with too much to do: only the player can tell.
    Unknown,
}

pub struct Checks {
    known: Mutex<HashMap<String, (Health, Instant)>>,
    turns: Semaphore,
}

impl Default for Checks {
    fn default() -> Self {
        Self { known: Mutex::default(), turns: Semaphore::new(AT_ONCE) }
    }
}

struct Head {
    status: u16,
    kind: String,
    url: url::Url,
    bytes: Vec<u8>,
}

/// The agent that a stream wants, or the one that libVLC says itself.
pub fn agent(source: &Source) -> &str {
    source.agent.as_deref().unwrap_or("VLC/3.0.24 LibVLC/3.0.24")
}

/// Sends a wish. A server that has had too many of them at once is asked again a
/// little later, so many times: thousands of channels stand behind the same few.
pub async fn send(mut ask: reqwest::RequestBuilder, mut again: u32) -> reqwest::Result<reqwest::Response> {
    loop {
        let next = ask.try_clone();
        let answer = ask.send().await?;
        match next {
            Some(next) if again > 0 && answer.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
                let wait = answer.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(1u64);
                tokio::time::sleep(Duration::from_secs(wait.clamp(1, 3))).await;
                (ask, again) = (next, again - 1);
            }
            _ => return Ok(answer),
        }
    }
}

async fn head(http: &reqwest::Client, url: &str, source: &Source) -> Option<Head> {
    let mut ask = http.get(url).header("User-Agent", agent(source));
    if let Some(from) = &source.referrer {
        ask = ask.header("Referer", from);
    }
    let mut answer = send(ask, 2).await.ok()?;
    let kind = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_ascii_lowercase();
    let (status, url) = (answer.status().as_u16(), answer.url().clone());
    let mut bytes = Vec::new();
    while let Ok(Some(part)) = answer.chunk().await {
        bytes.extend_from_slice(&part);
        // A live stream never ends; its first packet says enough.
        if bytes.len() >= HEAD || !(bytes.starts_with(b"#EXTM3U") || bytes.len() < 188) {
            break;
        }
    }
    Some(Head { status, kind, url, bytes })
}

/// The first quality that a master playlist offers.
fn first_variant(text: &str) -> Option<&str> {
    let mut lines = text.lines().map(str::trim);
    lines.find(|l| l.starts_with("#EXT-X-STREAM-INF"))?;
    lines.find(|l| !l.is_empty() && !l.starts_with('#'))
}

fn judge(head: &Head) -> Health {
    match head.status {
        403 | 451 => Health::Geo,
        429 => Health::Unknown,
        200..=299 => {
            let start = String::from_utf8_lossy(&head.bytes[..head.bytes.len().min(256)]).trim_start_matches('\u{feff}').trim_start().to_ascii_lowercase();
            // A page instead of a stream: "this video is gone", a login, a parked domain.
            let page = start.starts_with("<!doctype html") || start.starts_with("<html") || head.kind.starts_with("text/html") && !start.starts_with("#extm3u");
            if head.bytes.is_empty() || page { Health::Down } else { Health::Live }
        }
        _ => Health::Down,
    }
}

async fn ask(http: &reqwest::Client, source: &Source) -> Health {
    let Some(first) = head(http, &source.url, source).await else { return Health::Down };
    let health = judge(&first);
    if health != Health::Live || !first.bytes.starts_with(b"#EXTM3U") {
        return health;
    }
    // The list of qualities often answers while the streams in it are gone.
    let text = String::from_utf8_lossy(&first.bytes);
    match first_variant(&text).and_then(|v| first.url.join(v).ok()) {
        Some(next) => match head(http, next.as_str(), source).await {
            Some(second) => judge(&second),
            None => Health::Down,
        },
        None => health,
    }
}

pub async fn check(checks: &Checks, http: &reqwest::Client, source: &Source) -> Health {
    if !source.url.starts_with("http") {
        return Health::Unknown;
    }
    let known = || checks.known.lock().unwrap().get(&source.url).filter(|(h, at)| at.elapsed() < if *h == Health::Live { LIVE_FOR } else { DOWN_FOR }).map(|(h, _)| *h);
    if let Some(health) = known() {
        return health;
    }
    let Ok(_turn) = checks.turns.acquire().await else { return Health::Unknown };
    if let Some(health) = known() {
        return health;
    }
    let health = tokio::time::timeout(Duration::from_secs(10), ask(http, source)).await.unwrap_or(Health::Down);
    checks.known.lock().unwrap().insert(source.url.clone(), (health, Instant::now()));
    health
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, kind: &str, bytes: &[u8]) -> Health {
        judge(&Head { status, kind: kind.into(), url: "https://a/b".parse().unwrap(), bytes: bytes.into() })
    }

    #[test]
    fn what_an_answer_means() {
        assert_eq!(answer(200, "application/x-mpegurl", b"#EXTM3U\n"), Health::Live);
        assert_eq!(answer(200, "text/html", b"#EXTM3U\n"), Health::Live);
        assert_eq!(answer(200, "video/mp2t", &[0x47; 188]), Health::Live);
        assert_eq!(answer(200, "", b"<!DOCTYPE html><html>"), Health::Down);
        assert_eq!(answer(200, "video/mp2t", b""), Health::Down);
        assert_eq!(answer(404, "", b"x"), Health::Down);
        assert_eq!(answer(403, "", b"x"), Health::Geo);
        // Too many wishes at once say nothing about the channel.
        assert_eq!(answer(429, "", b"x"), Health::Unknown);
    }

    #[test]
    fn the_first_quality_of_a_master_playlist() {
        assert_eq!(first_variant("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n\n# x\nlow/index.m3u8\n"), Some("low/index.m3u8"));
        assert_eq!(first_variant("#EXTM3U\n#EXTINF:6,\n1.ts\n"), None);
    }
}
