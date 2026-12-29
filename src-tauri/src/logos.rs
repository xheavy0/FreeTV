//! The logos of the channels, kept on the disk. The page gets them from its own
//! program: then they show at once, and it may read their colours for the cards.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::http::{Response, StatusCode, header};

const LARGEST: usize = 6 * 1024 * 1024;

/// What a file is by its first bytes. Servers often say something else.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', ..] => Some("image/avif"),
        _ if start.contains("<svg") => Some("image/svg+xml"),
        _ => None,
    }
}

fn place(folder: &Path, url: &str) -> PathBuf {
    let name: String = Sha256::digest(url.as_bytes())[..16].iter().map(|b| format!("{b:02x}")).collect();
    folder.join("logos").join(name)
}

async fn load(http: &reqwest::Client, folder: &Path, url: &str) -> Option<Vec<u8>> {
    let file = place(folder, url);
    if let Ok(bytes) = tokio::fs::read(&file).await {
        return Some(bytes);
    }
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    // Few at a time: Wikimedia, where most of them are, refuses a crowd.
    static TURNS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(6);
    let _turn = TURNS.acquire().await.ok()?;
    let ask = || http.get(url).header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) FreeTV/0.1").timeout(Duration::from_secs(15)).send();
    let mut answer = ask().await.ok()?;
    for pause in [1, 3] {
        if answer.status() != StatusCode::TOO_MANY_REQUESTS {
            break;
        }
        tokio::time::sleep(Duration::from_secs(pause)).await;
        answer = ask().await.ok()?;
    }
    let answer = answer.error_for_status().ok()?;
    if answer.content_length().is_some_and(|n| n > LARGEST as u64) {
        return None;
    }
    let bytes = answer.bytes().await.ok()?.to_vec();
    if bytes.len() > LARGEST || kind(&bytes).is_none() {
        return None;
    }
    if tokio::fs::create_dir_all(file.parent()?).await.is_ok() {
        // Aside first: the same logo can be asked for twice at once.
        static TURN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let aside = file.with_extension(TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string());
        if tokio::fs::write(&aside, &bytes).await.is_ok() && tokio::fs::rename(&aside, &file).await.is_err() {
            let _ = tokio::fs::remove_file(&aside).await;
        }
    }
    Some(bytes)
}

pub async fn answer(http: &reqwest::Client, folder: &Path, url: &str) -> Response<Vec<u8>> {
    let none = |status| Response::builder().status(status).header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*").body(Vec::new()).unwrap_or_default();
    let Some(bytes) = load(http, folder, url).await else { return none(StatusCode::NOT_FOUND) };
    let Some(kind) = kind(&bytes) else { return none(StatusCode::UNSUPPORTED_MEDIA_TYPE) };
    Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(header::CACHE_CONTROL, "max-age=604800")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'")
        .body(bytes)
        .unwrap_or_else(|_| none(StatusCode::INTERNAL_SERVER_ERROR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_known_by_its_bytes() {
        assert_eq!(kind(b"\x89PNG\r\n\x1a\n"), Some("image/png"));
        assert_eq!(kind(b"<?xml version=\"1.0\"?>\n<SVG xmlns=\"\">"), Some("image/svg+xml"));
        assert_eq!(kind(b"<!doctype html><p>gone"), None);
        assert_eq!(kind(b""), None);
    }
}
