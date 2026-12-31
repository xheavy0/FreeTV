//! What is on now. The line-ups of the free services say it for the hours to come,
//! for their own channels and for those of the same name in the same country.

use crate::catalogue::{SERVICES, bare, fetch_line_up, plain};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

/// The line-ups reach about eight hours ahead.
const FRESH: Duration = Duration::from_secs(2 * 3600);
/// So long until another try when none of them came.
const AGAIN: Duration = Duration::from_secs(5 * 60);
/// The last programme of a line-up has no end. After so long it is surely over.
const LAST: u64 = 3 * 3600;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Programme {
    /// Seconds since 1970. `to` is 0 where the end is not known.
    from: u64,
    to: u64,
    title: String,
}

/// A channel that the page shows.
#[derive(Deserialize)]
pub struct Wish {
    id: String,
    name: String,
    country: String,
    urls: Vec<String>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Default)]
struct Book {
    streams: HashMap<String, Arc<Vec<Programme>>>,
    /// By country and name.
    names: HashMap<(String, String), Arc<Vec<Programme>>>,
}

impl Book {
    /// Takes only what is on in `hours`: a line-up is refreshed long before its end.
    fn add(&mut self, hours: &Range<u64>, address: &str, country: &str, name: &str, starts: Vec<(u64, String)>) {
        let ends: Vec<u64> = starts.iter().skip(1).map(|(at, _)| *at).chain([0]).collect();
        let on = |from: u64, to: u64| from < hours.end && (to == 0 || to > hours.start);
        let all: Vec<Programme> = starts.into_iter().zip(ends).filter(|((from, title), to)| on(*from, *to) && !title.trim().is_empty()).map(|((from, title), to)| Programme { from, to, title }).collect();
        if all.is_empty() {
            return;
        }
        let all = Arc::new(all);
        self.names.entry((country.to_string(), plain(name))).or_insert_with(|| all.clone());
        self.streams.insert(bare(address), all);
    }

    fn at(&self, now: u64, wish: &Wish) -> Option<Programme> {
        let all = wish.urls.iter().find_map(|u| self.streams.get(&bare(u))).or_else(|| self.names.get(&(wish.country.clone(), plain(&wish.name))))?;
        all.iter().find(|p| p.from <= now && now < if p.to == 0 { p.from + LAST } else { p.to }).cloned()
    }
}

#[derive(Default)]
pub struct Guide {
    kept: Mutex<Option<(Instant, Arc<Book>)>>,
}

impl Guide {
    async fn book(&self, http: &reqwest::Client, cache: &Path) -> Arc<Book> {
        // Whoever asks meanwhile waits here for the same answer.
        let mut kept = self.kept.lock().await;
        if let Some((until, book)) = &*kept
            && Instant::now() < *until
        {
            return book.clone();
        }
        let mut book = Book::default();
        let hours = now()..now() + FRESH.as_secs() + LAST;
        // One after another: unpacked, each of them is some megabytes.
        for (url, before, after) in SERVICES {
            for (country, id, item) in fetch_line_up(http, cache, url).await {
                book.add(&hours, &format!("{before}{id}{after}"), &country, &item.name, item.programs);
            }
        }
        let came = !book.streams.is_empty();
        // An old one is better than none: what is over is not shown.
        let book = if came { Arc::new(book) } else { kept.as_ref().map(|(_, old)| old.clone()).unwrap_or_default() };
        *kept = Some((Instant::now() + if came { FRESH } else { AGAIN }, book.clone()));
        book
    }

    /// What is on, by the id of the channel. Those of which nothing is known are missing.
    pub async fn now(&self, http: &reqwest::Client, cache: &Path, wishes: &[Wish]) -> HashMap<String, Programme> {
        let book = self.book(http, cache).await;
        let now = now();
        wishes.iter().filter_map(|w| Some((w.id.clone(), book.at(now, w)?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_on_at_a_time() {
        let mut book = Book::default();
        // What was over before the hours, and what begins after them, is left out.
        book.add(&(100..300), "https://s/1.m3u8", "US", "One HD", vec![(50, "Over".into()), (100, "First".into()), (200, "Second".into()), (400, "Later".into())]);
        assert_eq!(book.streams["s/1.m3u8"].len(), 2);
        // One without an end is over at last.
        book.add(&(100..300), "https://s/2.m3u8", "US", "Two", vec![(100, "Only".into())]);
        let wish = |name: &str, country: &str, url: &str| Wish { id: "x".into(), name: name.into(), country: country.into(), urls: vec!["https://other/".into(), url.into()] };
        let title = |now, wish: Wish| book.at(now, &wish).map(|p| (p.title, p.to));
        // By the address, whatever its name is.
        assert_eq!(title(150, wish("Else", "", "http://s/1.m3u8")), Some(("First".into(), 200)));
        // By the name, only in its own country.
        assert_eq!(title(200, wish("one", "US", "")), Some(("Second".into(), 400)));
        assert_eq!(title(200, wish("one", "CA", "")), None);
        // Before the first, and after the last.
        assert_eq!(title(99, wish("one", "US", "")), None);
        assert_eq!(title(400, wish("one", "US", "")), None);
        assert_eq!(title(99 + LAST, wish("two", "US", "")), Some(("Only".into(), 0)));
        assert_eq!(title(100 + LAST, wish("two", "US", "")), None);
    }
}
