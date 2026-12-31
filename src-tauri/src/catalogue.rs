//! The channels: iptv-org's open database of the world's public streams, four
//! more open lists of free television, the line-ups of the free services, and
//! playlists that the user adds. Kept on the disk, so the program opens at once
//! and offline.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const API: &str = "https://iptv-org.github.io/api";
/// How old the line-up of a service may be before it is fetched again. It reaches about
/// eight hours ahead.
const LINE_UP: Duration = Duration::from_secs(2 * 3600);
/// Changes when `Channel` does, so an old file is not read as a new one.
const FILE: &str = "catalogue-6.json";
/// Streams from the broadcasters' own sites that none of the lists has.
const MORE: &str = include_str!("../channels.m3u");
/// Open lists that name only what its broadcaster shows for free, with the country
/// of what has none of its own there.
const LISTS: [(&str, &str); 4] = [
    ("https://raw.githubusercontent.com/famelack/famelack-data/main/tv/categories/all.json", ""),
    ("https://raw.githubusercontent.com/Free-TV/IPTV/master/playlist.m3u8", ""),
    ("https://raw.githubusercontent.com/jnk22/kodinerds-iptv/master/iptv/clean/clean_tv.m3u", "DE"),
    ("https://www.tdtchannels.com/lists/tv.m3u8", "ES"),
];
/// Free services with advertisements: Pluto TV, Samsung TV Plus and the Roku Channel.
/// Their line-ups, and what stands before and after the id of a channel in its address.
pub const SERVICES: [(&str, &str, &str); 3] = [
    ("https://i.mjh.nz/PlutoTV/.channels.json.gz", "https://jmp2.uk/plu-", ".m3u8"),
    ("https://i.mjh.nz/SamsungTVPlus/.channels.json.gz", "https://jmp2.uk/stvp-", ""),
    ("https://i.mjh.nz/Roku/.channels.json.gz", "https://jmp2.uk/rok-", ".m3u8"),
];

/// Smaller free services with advertisements, as the playlists of apsattv.com: their country,
/// if they have only one, and whether the names begin with a number. Those with the better
/// names come first. Local Now, LG Channels in America, Vizio, TCL, Xumo, LG Channels in
/// Britain and elsewhere, Free Live Sports, Fire TV, Tablo, Xiaomi and Galxy.
const PLAYLISTS: [(&str, &str, bool); 12] = [
    ("localnow", "US", false),
    ("uslg", "US", true),
    ("vizio", "US", false),
    ("tclplus", "US", false),
    ("xumo", "US", false),
    ("gblg", "UK", true),
    ("lg", "", false),
    ("freelivesports", "", false),
    ("firetv", "US", false),
    ("tablo", "US", false),
    ("xiaomi", "", false),
    ("galxy", "US", false),
];

/// Subscription television. Public collections also hold copies of it that somebody
/// passes on without a right to; those are left out. What such a brand gives away for
/// free comes from its own address or from the services below, and stays.
#[rustfmt::skip]
const PAID: [&str; 110] = [
    "a&e", "acc network", "amc", "amedia", "american heroes channel", "animal planet", "arena sport", "axn", "bbc america", "bein", "big ten network", "boomerang", "canal+", "cartoon network",
    "cinecanal", "cinemax", "comedy central", "cooking channel", "crime + investigation", "crime+investigation", "dazn", "destination america", "digi sport", "directv sports", "discovery", "disney",
    "dsports", "eleven sports", "espn", "eurosport", "filmbox", "food network", "fox crime", "fox life", "fox movies", "fox sports", "fx", "fxx", "golf channel", "hallmark", "hbo", "hgtv", "history",
    "investigation discovery", "jimjam", "lifetime", "mgm+", "minimax", "mlb network", "movistar", "nat geo", "national geographic", "nba tv", "nfl network", "nfl redzone", "nick jr", "nickelodeon",
    "nicktoons", "nova sport", "nova sports", "paramount network", "polsat sport", "sec network", "setanta", "showtime", "sky arts", "sky atlantic", "sky cinema", "sky crime", "sky documentaries",
    "sky history", "sky max", "sky nature", "sky showcase", "sky sport", "sky sports", "sky uno", "sky witness", "sony channel", "sony entertainment television", "sony max", "sony pix", "sony sab",
    "sony sports", "sony ten", "spektrum", "sport klub", "sport tv", "sportklub", "star channel", "star sports", "starz", "supersport", "syfy", "telecine", "tlc", "tnt", "tsn", "tudn", "tv1000",
    "tyc sports", "usa network", "viaplay", "viasat", "warner channel", "warner tv", "willow", "win sports", "win+", "ziggo sport",
];
#[rustfmt::skip]
const OFFICIAL: [&str; 23] = [
    "amagi.tv", "amazonaws.com", "amdvids.com", "cloudfront.net", "enhanced.live", "frequency.stream", "getpublica.com", "i.mjh.nz", "its-newid.net", "jmp2.uk", "nbcuni.com", "ottera.tv", "plex.tv", "pluto.tv",
    "roku.com", "samsung.com", "transmit.live", "tubi.io", "tubi.video", "warnermediacdn.com", "wurl.com", "wurl.tv", "xumo.com",
];
/// Free channels whose name begins like one of those brands.
const FREE: [&str; 1] = ["tsn telesondrio"];
/// Channels that the database has in another country than the one they broadcast from.
const PLACES: [(&str, &str); 1] = [("AbazaTV.ru", "GE")];
/// Short links lead anywhere, so they say nothing about a server.
const SHORT: [&str; 4] = ["bit.ly", "is.gd", "t.ly", "tinyurl.com"];
/// A server that passes on so many of these brands is no broadcaster, and nothing is taken from it.
const RELAY: usize = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// Which edition of the channel: a region or a language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    /// Works only in some countries, says the database.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub geo: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub country: String,
    pub categories: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    pub sources: Vec<Source>,
}

/// The file. The page reads it as it is, and says when it wants a new one.
#[derive(Serialize)]
struct Catalogue {
    /// Seconds since 1970.
    fetched: u64,
    channels: Vec<Channel>,
}

#[derive(Deserialize)]
struct ApiChannel {
    id: String,
    name: String,
    #[serde(default)]
    alt_names: Vec<String>,
    country: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    is_nsfw: bool,
}
#[derive(Deserialize)]
struct ApiStream {
    channel: Option<String>,
    feed: Option<String>,
    title: Option<String>,
    url: String,
    quality: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    user_agent: Option<String>,
    referrer: Option<String>,
}
#[derive(Deserialize)]
struct ApiLogo {
    channel: String,
    feed: Option<String>,
    #[serde(default)]
    in_use: bool,
    #[serde(default)]
    width: f64,
    url: String,
}
#[derive(Deserialize)]
struct ApiBlocked {
    channel: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Only what is a stream on the network. A list must not make the player open
/// a file or a device of this computer.
pub fn is_stream(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "rtmp" | "rtmps" | "rtsp" | "rtp" | "udp" | "srt" | "mms" | "mmsh") && u.has_host())
}

/// The lines of a quality ("1080p"): the better source is tried first.
fn lines(quality: Option<&str>) -> u32 {
    quality.map_or(0, |q| q.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0))
}

fn host(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_lowercase)).unwrap_or_default()
}

/// The brand of subscription television that this is, from somebody else than its owner.
fn copied(name: &str, url: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    if FREE.iter().any(|f| name.starts_with(f)) {
        return None;
    }
    let brand = PAID.into_iter().find(|b| name.strip_prefix(b).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric)))?;
    let host = host(url);
    let official = OFFICIAL.iter().any(|o| host.strip_suffix(o).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')));
    // "tlctv.com.tr" is TLC's own. Two letters can stand in any name.
    let word: String = brand.chars().filter(|c| c.is_alphanumeric()).collect();
    let labels: Vec<&str> = host.split('.').collect();
    let own = word.len() > 2 && labels[labels.len().saturating_sub(3)..].join(".").replace('-', "").contains(&word);
    (!official && !own).then_some(brand)
}

/// The servers that pass on television which is not theirs.
fn relays<'a>(streams: impl Iterator<Item = (&'a str, &'a str)>) -> HashSet<String> {
    let mut brands: HashMap<String, HashSet<&str>> = HashMap::new();
    for (name, url) in streams {
        if let Some(brand) = copied(name, url) {
            brands.entry(host(url)).or_default().insert(brand);
        }
    }
    brands.into_iter().filter(|(h, b)| b.len() >= RELAY && !SHORT.contains(&h.as_str())).map(|(h, _)| h).collect()
}

/// An address to compare by: with or without TLS it is the same stream.
pub fn bare(url: &str) -> String {
    url.split_once("://").map_or(url, |(_, rest)| rest).trim_end_matches('/').to_string()
}

/// A name to compare by: without signs, spaces and the quality at its end.
pub fn plain(name: &str) -> String {
    let words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !matches!(*w, "hd" | "sd" | "uhd" | "fhd" | "4k")).map(Into::into).collect();
    words.concat()
}

fn key(prefix: &str, text: &str) -> String {
    let hash = Sha256::digest(text.as_bytes());
    format!("{prefix}:{}", hash[..8].iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn merge(channels: Vec<ApiChannel>, streams: Vec<ApiStream>, logos: Vec<ApiLogo>, blocked: Vec<ApiBlocked>, lists: Vec<(Vec<Entry>, &str)>) -> Vec<Channel> {
    let hidden: HashSet<String> = blocked.into_iter().map(|b| b.channel).chain(channels.iter().filter(|c| c.is_nsfw || c.categories.iter().any(|k| k == "xxx")).map(|c| c.id.clone())).collect();
    let mut known: HashMap<String, ApiChannel> = channels.into_iter().map(|c| (c.id.clone(), c)).collect();
    for (id, country) in PLACES {
        if let Some(channel) = known.get_mut(id) {
            channel.country = Some(country.into());
        }
    }
    // The logo in use, of the channel itself and not of one edition, and not a tiny one.
    let mut best: HashMap<String, (u8, String)> = HashMap::new();
    for logo in logos {
        let rank = u8::from(logo.in_use) * 4 + u8::from(logo.feed.is_none()) * 2 + u8::from(logo.width >= 120.0);
        if logo.url.starts_with("http") && best.get(&logo.channel).is_none_or(|(r, _)| rank > *r) {
            best.insert(logo.channel, (rank, logo.url));
        }
    }
    let made = |c: &ApiChannel| Channel {
        id: c.id.clone(),
        name: c.name.clone(),
        country: c.country.clone().unwrap_or_default(),
        categories: c.categories.clone(),
        also: c.alt_names.clone(),
        logo: best.get(&c.id).map(|(_, url)| url.clone()),
        sources: Vec::new(),
    };
    let named = |s: &ApiStream| s.channel.as_ref().and_then(|id| known.get(id)).map(|c| c.name.clone()).or(s.title.clone()).unwrap_or_default();
    let names: Vec<(String, &str)> = streams.iter().map(|s| (named(s), s.url.as_str())).collect();
    let others = lists.iter().flat_map(|(entries, _)| entries).map(|e| (e.name.as_str(), e.source.url.as_str()));
    let relays = relays(names.iter().map(|(n, u)| (n.as_str(), *u)).chain(others));
    let left_out = |name: &str, url: &str| copied(name, url).is_some() || relays.contains(&host(url));
    let mut found: HashMap<String, Channel> = HashMap::new();
    for stream in streams {
        if !is_stream(&stream.url) {
            continue;
        }
        let source = Source {
            url: stream.url,
            quality: stream.quality,
            feed: stream.feed,
            agent: stream.user_agent,
            referrer: stream.referrer,
            geo: stream.labels.iter().any(|l| l == "Geo-blocked"),
        };
        let channel = match stream.channel.as_deref().and_then(|id| known.get(id)) {
            Some(c) if hidden.contains(&c.id) => continue,
            Some(c) if left_out(&c.name, &source.url) => continue,
            Some(c) => found.entry(c.id.clone()).or_insert_with(|| made(c)),
            // A stream that nobody has matched to a channel has only its title.
            None => {
                if stream.channel.as_ref().is_some_and(|id| hidden.contains(id)) {
                    continue;
                }
                let Some(title) = stream.title.filter(|t| !t.trim().is_empty() && !left_out(t, &source.url)) else { continue };
                let id = key("title", &title);
                found.entry(id.clone()).or_insert_with(|| Channel { id, name: title, country: String::new(), categories: Vec::new(), also: Vec::new(), logo: None, sources: Vec::new() })
            }
        };
        if channel.sources.iter().all(|s| s.url != source.url) {
            channel.sources.push(source);
        }
    }
    // The lists write the same channel in their own way: by its id in the database,
    // or by a name that it has in its country.
    let mut names: HashMap<(String, String), String> = HashMap::new();
    for c in known.values().filter(|c| !hidden.contains(&c.id)) {
        for name in std::iter::once(&c.name).chain(&c.alt_names) {
            let place = (c.country.clone().unwrap_or_default(), plain(name));
            // Of two with one name, the one that has streams already.
            if !names.contains_key(&place) || found.contains_key(&c.id) {
                names.insert(place, c.id.clone());
            }
        }
    }
    // What the lists have under one more name is no channel of its own.
    let mut shown: HashMap<String, String> = found.values().flat_map(|c| c.sources.iter().map(|s| (bare(&s.url), c.id.clone()))).collect();
    for (entries, home) in lists {
        for entry in entries {
            // Pages of video sites are no streams, and addresses with blanks to fill in do not work.
            if ["youtube.com", "youtu.be", "twitch.tv", "dailymotion.com", "["].iter().any(|t| entry.source.url.contains(t)) {
                continue;
            }
            let tvg = entry.tvg.as_deref().map(|t| t.split('@').next().unwrap_or(t));
            // Letters in circles are notes: a lower quality, only in its country.
            let geo = entry.source.geo || entry.name.contains('Ⓖ');
            let (name, country) = place(&entry, home);
            if name.is_empty() || left_out(&name, &entry.source.url) || tvg.is_some_and(|t| hidden.contains(t)) {
                continue;
            }
            let listed = tvg.filter(|t| known.contains_key(*t)).map(Into::into).or_else(|| names.get(&(country.clone(), plain(&name))).cloned());
            let id = listed.clone().unwrap_or_else(|| key("list", &format!("{country} {}", plain(&name))));
            let same = bare(&entry.source.url);
            if !found.contains_key(&id)
                && let Some(channel) = shown.get(&same).and_then(|other| found.get_mut(other))
            {
                if channel.country.is_empty() {
                    channel.country = country;
                }
                if channel.logo.is_none() {
                    channel.logo = entry.logo;
                }
                // The search finds it by this name too.
                if std::iter::once(&channel.name).chain(&channel.also).all(|n| plain(n) != plain(&name)) {
                    channel.also.push(name);
                }
                continue;
            }
            let channel = found.entry(id.clone()).or_insert_with(|| match listed.and_then(|id| known.get(&id)) {
                Some(c) => made(c),
                None => {
                    let categories = entry.groups.iter().filter_map(|g| category(g)).map(Into::into).collect();
                    Channel { id: id.clone(), name, country, categories, also: Vec::new(), logo: None, sources: Vec::new() }
                }
            });
            shown.entry(same).or_insert(id);
            if channel.logo.is_none() {
                channel.logo = entry.logo;
            }
            if channel.sources.iter().all(|s| s.url != entry.source.url) {
                channel.sources.push(Source { geo, ..entry.source });
            }
        }
    }
    let mut all: Vec<Channel> = found.into_values().collect();
    for channel in &mut all {
        channel.sources.sort_by_key(|s| (s.geo, std::cmp::Reverse(lines(s.quality.as_deref()))));
    }
    all.sort_by_cached_key(|c| (c.name.to_lowercase(), c.id.clone()));
    all
}

/// The free services have a few of these too, and do not mark them.
fn for_adults(entry: &Entry) -> bool {
    entry.groups.iter().any(|g| g == "sinnliche fantasien") || entry.name.to_lowercase().contains("erotic")
}

/// The sign of an American station, "KGTV" of "KGTV ABC10 News San Diego". Every service
/// writes the rest in its own way.
fn station<'a>(name: &'a str, country: &str) -> Option<&'a str> {
    let sign = name.split([' ', '-']).next()?;
    (country == "US" && sign.len() == 4 && sign.starts_with(['K', 'W']) && sign.chars().all(|c| c.is_ascii_uppercase())).then_some(sign)
}

/// Adds what only the free services have. The same channel stands in the line-ups of
/// many countries: it becomes one card, and the other countries are more sources of it.
fn join(mut all: Vec<Channel>, services: Vec<Entry>) -> Vec<Channel> {
    let names: HashSet<String> = all.iter().flat_map(|c| std::iter::once(&c.name).chain(&c.also)).map(|n| plain(n)).collect();
    let streams: HashSet<String> = all.iter().flat_map(|c| &c.sources).map(|s| bare(&s.url)).collect();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (at, channel) in all.iter().enumerate() {
        if let Some(sign) = station(&channel.name, &channel.country) {
            places.entry(sign.into()).or_insert(at);
        }
    }
    for entry in services {
        let name = plain(&entry.name);
        if name.is_empty() || names.contains(&name) || streams.contains(&bare(&entry.source.url)) || for_adults(&entry) {
            continue;
        }
        let place = station(&entry.name, &entry.country).map_or_else(|| name.clone(), Into::into);
        let at = *places.entry(place).or_insert_with(|| {
            let categories = entry.groups.iter().find_map(|g| genre(g)).map(Into::into).into_iter().collect();
            all.push(Channel { id: key("service", &name), name: entry.name, country: entry.country, categories, also: Vec::new(), logo: entry.logo, sources: Vec::new() });
            all.len() - 1
        });
        if all[at].sources.iter().all(|s| s.url != entry.source.url) {
            all[at].sources.push(entry.source);
        }
    }
    all.sort_by_cached_key(|c| (c.name.to_lowercase(), c.id.clone()));
    all
}

async fn table<T: serde::de::DeserializeOwned>(http: &reqwest::Client, name: &str) -> Result<Vec<T>, String> {
    let answer = http.get(format!("{API}/{name}.json")).timeout(Duration::from_secs(90)).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    let bytes = answer.bytes().await.map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{name}.json: {e}"))
}

/// Countries as the Spanish list writes them after a channel of theirs.
const SPANISH: [(&str, &str); 39] = [
    ("Albania", "AL"), ("Alemania", "DE"), ("Andorra", "AD"), ("Argentina", "AR"), ("Australia", "AU"), ("Brasil", "BR"), ("Camboya", "KH"), ("Catar", "QA"), ("China", "CN"), ("Colombia", "CO"),
    ("Corea del Sur", "KR"), ("Costa Rica", "CR"), ("Croacia", "HR"), ("Cuba", "CU"), ("Ecuador", "EC"), ("Emiratos Árabes Unidos", "AE"), ("Francia", "FR"), ("Guinea Ecuatorial", "GQ"), ("Honduras", "HN"), ("India", "IN"),
    ("Irán", "IR"), ("Islandia", "IS"), ("Italia", "IT"), ("Japón", "JP"), ("Marruecos", "MA"), ("Montenegro", "ME"), ("México", "MX"), ("Nicaragua", "NI"), ("Perú", "PE"), ("Puerto Rico", "PR"),
    ("Reino Unido", "UK"), ("Rumanía", "RO"), ("Singapur", "SG"), ("Turquía", "TR"), ("USA", "US"), ("Ucrania", "UA"), ("Venezuela", "VE"), ("Macau", "MO"), ("San Marino RTV", "SM"),
];

/// The name of a channel of an open list, and its country. Every list says it in its own way.
fn place(entry: &Entry, home: &str) -> (String, String) {
    // Letters in circles are notes. So are "(1080p)" and "[Geo-blocked]" at the end.
    let mut name = entry.name.trim_end_matches(|c: char| c.is_whitespace() || ('Ⓐ'..='ⓩ').contains(&c));
    while let Some((before, _)) = name.strip_suffix([')', ']']).and_then(|n| n.rsplit_once([ '(', '['])).filter(|(b, note)| !b.trim().is_empty() && (note.ends_with('p') || note.starts_with("Geo") || note.starts_with("Not "))) {
        name = before.trim_end();
    }
    let group = entry.groups.first().map(String::as_str).unwrap_or_default();
    let mut country = entry.country.clone();
    if country.is_empty() {
        if let Some(code) = group.strip_prefix("iptv-") {
            country = code.to_uppercase();
        } else if group == "vod italy" {
            country = "IT".into();
        } else if group.starts_with("int. ") {
            // "NDR Niedersachsen Alemania DE": the country, and then its language.
            let short = name.rsplit_once(' ').filter(|(_, last)| matches!(*last, "AR" | "DE" | "EN" | "FR" | "IT" | "PT" | "RO")).map_or(name, |(before, _)| before);
            match SPANISH.iter().find(|(word, _)| short.ends_with(word)) {
                Some((word, code)) => {
                    country = code.to_string();
                    let before = short[..short.len() - word.len()].trim_end();
                    // "Ecuador TV" and "ATV Andorra" are names; one that is only the country stays whole.
                    name = if before.is_empty() || *code == "SM" || *code == "MO" { short } else { before };
                }
                None => name = short,
            }
        } else {
            country = home.into();
        }
    }
    (name.to_string(), if country == "GB" { "UK".into() } else { country })
}

/// What a group of the open lists is.
fn category(group: &str) -> Option<&'static str> {
    Some(match group.split(" (").next().unwrap_or(group) {
        "news" => "news",
        "business" => "business",
        "weather" => "weather",
        "music" => "music",
        "documentaries" => "documentary",
        "vod movies" => "movies",
        "generalistas" => "general",
        "informativos" => "news",
        "deportivos" | "deportivos int." => "sports",
        "infantiles" => "kids",
        "musicales" => "music",
        "religiosos" => "religious",
        _ => return None,
    })
}

/// What a genre of the free services is. Each country writes them in its own language.
fn genre(group: &str) -> Option<&'static str> {
    #[rustfmt::skip]
    const WORDS: [(&str, &[&str]); 16] = [
        ("sports", &["sport", "deporte", "football", "soccer", "golf", "hockey", "baseball", "basketball", "rugby", "boxing", "wrestling", "surfing", "fishing"]),
        ("weather", &["weather"]),
        ("news", &["news", "nachrichten", "noticias", "notícias", "actualité", "politics", "시사"]),
        ("animation", &["anime", "animat", "animaz", "animés"]),
        ("kids", &["kids", "kinder", "infantil", "niños", "bambini", "jeunesse", "barn", "børn", "nickelodeon"]),
        ("music", &["music", "musik", "musique", "música", "muziek", "concert"]),
        ("documentary", &["documenta", "dokument", "doku", "다큐", "curiosi", "history", "historie", "geschichte", "science +", "nature", "animals"]),
        ("comedy", &["comed", "comédie", "komed", "komöd", "sitcom"]),
        ("cooking", &["cooking", "food"]),
        ("travel", &["travel"]),
        ("shop", &["shopping", "쇼핑", "auction"]),
        ("movies", &["movie", "film", "cine", "cinéma", "película"]),
        ("series", &["series", "séries", "serie", "drama", "novela", "soap", "krimi", "crime", "crimen", "policia"]),
        ("lifestyle", &["lifestyle", "livsstil", "estilo de vida", "home improvement"]),
        ("science", &["science"]),
        ("entertainment", &["entertain", "entreten", "divertissement", "intratten", "underhold", "underhåll", "viihde", "variety", "reality", "réalité", "talk", "game show", "action", "adventure", "romance", "horror", "fantasy", "western", "sci-fi"]),
    ];
    WORDS.into_iter().find(|(_, words)| words.iter().any(|w| group.contains(w))).map(|(k, _)| k)
}

/// One of the open lists. The channels do not wait in vain for one that is not there.
async fn listed(http: &reqwest::Client, url: &str) -> Vec<Entry> {
    let get = async { http.get(url).timeout(Duration::from_secs(30)).send().await?.error_for_status()?.text().await };
    match get.await {
        Ok(text) if url.ends_with(".json") => famelack(&text),
        Ok(text) => entries(&text),
        Err(e) => {
            eprintln!("A list of channels did not load: {e}");
            Vec::new()
        }
    }
}

/// The services that have only a playlist, one after another: they stand on one small server.
async fn playlists(http: &reqwest::Client) -> Vec<Entry> {
    let mut all = Vec::new();
    for (name, home, numbered) in PLAYLISTS {
        all.extend(listed(http, &format!("https://www.apsattv.com/{name}.m3u")).await.into_iter().filter_map(|e| tidy(e, home, numbered)));
    }
    all
}

/// An address without the parts that a television set would fill in, "&ifa=[IFA]", and without
/// the network address and the browser of whoever wrote it down.
fn filled(url: &str) -> String {
    const BLANKS: [&str; 6] = ["[", "{", "%5b", "%7b", "replace_me", "mozilla"];
    let Some((page, query)) = url.split_once('?') else { return url.into() };
    // Local Now has eighty of them and needs three.
    let local = host(url).ends_with(".amdvids.com");
    let needed = |part: &str| {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        let person = value.parse::<std::net::IpAddr>().is_ok();
        if local { matches!(name, "ads.cdnhost" | "ads.playbackid" | "ads.v3") } else { !person && !BLANKS.iter().any(|b| part.to_ascii_lowercase().contains(b)) }
    };
    let kept: Vec<&str> = query.split('&').filter(|p| needed(p)).collect();
    if kept.is_empty() { page.into() } else { format!("{page}?{}", kept.join("&")) }
}

/// A channel of such a playlist, without what stands around its name: the number that it has
/// there, a country, and notes.
fn tidy(mut entry: Entry, home: &str, numbered: bool) -> Option<Entry> {
    let mut name = entry.name.trim();
    if numbered && let Some((number, rest)) = name.split_once(' ') && number.len() > 2 && number.chars().all(|c| c.is_ascii_digit()) {
        name = rest;
    }
    entry.country = home.into();
    loop {
        name = name.trim_end();
        if let Some(rest) = name.strip_suffix(" Geo") {
            (name, entry.source.geo) = (rest, true);
        } else if let Some(rest) = [" alt", " Alt", " fix", " check"].iter().find_map(|n| name.strip_suffix(n)) {
            name = rest;
        } else if let Some((before, note)) = name.strip_suffix(')').and_then(|n| n.rsplit_once('(')).filter(|(b, _)| !b.trim().is_empty()) {
            match note {
                "GB" => entry.country = "UK".into(),
                "EU" | "Asia" | "Worldwide" | "North America" => entry.country = String::new(),
                _ if note.len() == 2 && note.chars().all(|c| c.is_ascii_uppercase()) => entry.country = note.into(),
                _ if note.starts_with("Geo") || note.starts_with("GEO") => entry.source.geo = true,
                _ => break,
            }
            name = before;
        } else {
            break;
        }
    }
    // What nobody has recognized yet, tests, and the weather of every single town.
    if name.starts_with(['?', '#']) || name.contains(" to id") || name.contains(" to i.d") || name.ends_with(" TEST") || name.starts_with("LocalNow - ") {
        return None;
    }
    let (name, url) = (name.to_string(), filled(&entry.source.url));
    if copied(&name, &url).is_some() {
        return None;
    }
    // Most of them have no groups. The names often say it.
    let local = station(&name, &entry.country).map(|_| "news".to_string());
    entry.groups = local.into_iter().chain(entry.groups).chain([name.to_lowercase()]).collect();
    entry.name = name;
    entry.source.url = url;
    Some(entry)
}

/// The line-up of a free service, in the same way: country, id and channel.
pub async fn fetch_line_up(http: &reqwest::Client, folder: &Path, url: &str) -> Vec<(String, String, Item)> {
    let file = folder.join("line-ups").join(key("", url).trim_start_matches(':'));
    let age = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
    if age.is_some_and(|a| a < LINE_UP)
        && let Ok(packed) = tokio::fs::read(&file).await
    {
        let all = line_up(&packed);
        if !all.is_empty() {
            return all;
        }
    }
    let get = async { http.get(url).timeout(Duration::from_secs(45)).send().await?.error_for_status()?.bytes().await };
    match get.await {
        Ok(packed) => {
            // Without it the next start asks again, and no more.
            let _ = std::fs::create_dir_all(folder.join("line-ups")).and_then(|()| std::fs::write(&file, &packed));
            line_up(&packed)
        }
        Err(e) => {
            eprintln!("A line-up of channels did not load: {e}");
            Vec::new()
        }
    }
}

/// The list of the last time, as JSON.
pub fn kept(folder: &Path) -> Option<String> {
    std::fs::read_to_string(folder.join(FILE)).ok().filter(|t| t.ends_with('}'))
}

pub async fn fetch(http: &reqwest::Client, folder: &Path) -> Result<String, String> {
    let (channels, streams, logos, blocked) = tokio::try_join!(table(http, "channels"), table(http, "streams"), table(http, "logos"), table(http, "blocklist"))?;
    let (a, b, c, d) = tokio::join!(listed(http, LISTS[0].0), listed(http, LISTS[1].0), listed(http, LISTS[2].0), listed(http, LISTS[3].0));
    let (pluto, samsung, roku, more) = tokio::join!(fetch_line_up(http, folder, SERVICES[0].0), fetch_line_up(http, folder, SERVICES[1].0), fetch_line_up(http, folder, SERVICES[2].0), playlists(http));
    let services = [pluto, samsung, roku].into_iter().zip(SERVICES).flat_map(|(all, (_, before, after))| service(all, before, after)).chain(more).collect();
    let mut lists: Vec<_> = [a, b, c, d].into_iter().zip(LISTS).map(|(entries, (_, home))| (entries, home)).collect();
    lists.push((entries(MORE), ""));
    let made = Catalogue { fetched: now(), channels: join(merge(channels, streams, logos, blocked, lists), services) };
    if made.channels.is_empty() {
        return Err("The list of channels is empty".into());
    }
    let text = serde_json::to_string(&made).map_err(|e| e.to_string())?;
    // Written aside first: a program that is closed meanwhile keeps the old list.
    let keep = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let aside = folder.join(format!("{FILE}.new"));
        std::fs::write(&aside, &text)?;
        std::fs::rename(aside, folder.join(FILE))?;
        // Those of earlier versions are of no use any more.
        for old in std::fs::read_dir(folder)?.flatten() {
            if old.file_name().to_str().is_some_and(|n| n.starts_with("catalogue-") && n != FILE) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        Ok(())
    };
    if let Err(e) = keep() {
        eprintln!("The list of channels was not saved: {e}");
    }
    Ok(text)
}

/// One value of an `#EXTINF` line: `tvg-logo="…"`.
fn attribute<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let from = line.find(&format!("{name}=\""))? + name.len() + 2;
    let value = &line[from..];
    Some(value[..value.find('"')?].trim()).filter(|v| !v.is_empty())
}

/// The name stands after the last comma that is not inside of quotes.
fn title(line: &str) -> &str {
    let mut quoted = false;
    let at = line.char_indices().filter(|(_, c)| { if *c == '"' { quoted = !quoted } *c == ',' && !quoted }).last();
    at.map_or("", |(i, _)| line[i + 1..].trim())
}

/// One stream of an M3U playlist, with what is written about it.
struct Entry {
    name: String,
    tvg: Option<String>,
    country: String,
    groups: Vec<String>,
    logo: Option<String>,
    source: Source,
}

/// Famelack's own form. What it has only on YouTube libVLC cannot play.
fn famelack(text: &str) -> Vec<Entry> {
    #[derive(Deserialize)]
    struct Item {
        name: String,
        #[serde(default)]
        country: String,
        #[serde(default)]
        sources: Sources,
        #[serde(default, rename = "isGeoBlocked")]
        geo: bool,
    }
    #[derive(Deserialize, Default)]
    struct Sources {
        #[serde(default)]
        streams: Vec<String>,
    }
    let items: Vec<Item> = serde_json::from_str(text).unwrap_or_default();
    let entry = |item: &Item, url: String| Entry {
        name: item.name.clone(),
        tvg: None,
        country: item.country.to_uppercase(),
        groups: Vec::new(),
        logo: None,
        source: Source { url, quality: None, feed: None, agent: None, referrer: None, geo: item.geo },
    };
    items.iter().flat_map(|i| i.sources.streams.iter().filter(|u| is_stream(u)).map(|u| entry(i, u.clone()))).collect()
}

/// A channel of a free service.
#[derive(Deserialize)]
pub struct Item {
    pub name: String,
    logo: Option<String>,
    group: Option<String>,
    #[serde(default)]
    groups: Vec<String>,
    license_url: Option<String>,
    /// When each programme begins, in seconds since 1970, and its title.
    #[serde(default)]
    pub programs: Vec<(u64, String)>,
}

/// The form of the free services: what each country has, by the id of the channel. Those
/// that need a licence to be decrypted are left out, libVLC cannot play them.
fn line_up(packed: &[u8]) -> Vec<(String, String, Item)> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct LineUp {
        regions: BTreeMap<String, LineUp>,
        channels: BTreeMap<String, Item>,
    }
    // Far more than any of them has, so that a broken one cannot fill the memory.
    let mut text = Vec::new();
    if let Err(e) = flate2::read::GzDecoder::new(packed).take(256 << 20).read_to_end(&mut text) {
        eprintln!("A line-up of channels cannot be unpacked: {e}");
        return Vec::new();
    }
    let all: LineUp = serde_json::from_slice(&text).unwrap_or_else(|e| {
        eprintln!("A line-up of channels cannot be read: {e}");
        LineUp::default()
    });
    // Roku has one country. A channel of many is of the first of these.
    let mut regions: Vec<(String, LineUp)> = all.regions.into_iter().collect();
    regions.push(("us".into(), LineUp { regions: BTreeMap::new(), channels: all.channels }));
    regions.sort_by_key(|(code, _)| match code.as_str() {
        "us" => 0,
        "gb" => 1,
        _ => 2,
    });
    let mut found = Vec::new();
    for (code, region) in regions {
        let country = if code == "gb" { "UK".into() } else { code.to_uppercase() };
        found.extend(region.channels.into_iter().filter(|(_, i)| i.license_url.is_none()).map(|(id, item)| (country.clone(), id, item)));
    }
    found
}

fn service(all: Vec<(String, String, Item)>, before: &str, after: &str) -> Vec<Entry> {
    let entry = |(country, id, item): (String, String, Item)| Entry {
        name: item.name.trim().to_string(),
        tvg: None,
        country,
        groups: item.group.into_iter().chain(item.groups).map(|g| g.trim().to_lowercase()).collect(),
        logo: item.logo.filter(|l| l.starts_with("http")),
        source: Source { url: format!("{before}{id}{after}"), quality: None, feed: None, agent: None, referrer: None, geo: false },
    };
    all.into_iter().map(entry).collect()
}

fn entries(text: &str) -> Vec<Entry> {
    let mut all = Vec::new();
    let (mut info, mut agent, mut referrer) = (None::<&str>, None::<String>, None::<String>);
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with("#EXTINF") {
            info = Some(line);
        } else if let Some(option) = line.strip_prefix("#EXTVLCOPT:") {
            // Only these two. Others could make libVLC write files.
            match option.split_once('=') {
                Some(("http-user-agent", v)) => agent = Some(v.to_string()),
                Some(("http-referrer", v)) => referrer = Some(v.to_string()),
                _ => {}
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            let (info, agent, referrer) = (info.take().unwrap_or(""), agent.take(), referrer.take());
            if !is_stream(line) {
                continue;
            }
            all.push(Entry {
                name: Some(title(info)).filter(|t| !t.is_empty()).or_else(|| attribute(info, "tvg-name")).unwrap_or(line).to_string(),
                tvg: attribute(info, "tvg-id").map(Into::into),
                country: attribute(info, "tvg-country").filter(|c| c.len() == 2).unwrap_or_default().to_uppercase(),
                groups: attribute(info, "group-title").map(|g| g.split(';').map(|k| k.trim().to_lowercase()).collect()).unwrap_or_default(),
                logo: attribute(info, "tvg-logo").filter(|l| l.starts_with("http")).map(Into::into),
                source: Source {
                    url: line.to_string(),
                    quality: None,
                    feed: None,
                    agent: agent.or_else(|| attribute(info, "http-user-agent").map(Into::into)),
                    referrer: referrer.or_else(|| attribute(info, "http-referrer").map(Into::into)),
                    geo: false,
                },
            });
        }
    }
    all
}

/// The channels of an M3U playlist of the user.
pub fn playlist(text: &str) -> Vec<Channel> {
    let mut all: Vec<Channel> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for entry in entries(text) {
        let id = key("own", &entry.name);
        if let Some(&at) = places.get(&id) {
            all[at].sources.push(entry.source);
            continue;
        }
        places.insert(id.clone(), all.len());
        all.push(Channel { id, name: entry.name, country: entry.country, categories: entry.groups, also: Vec::new(), logo: entry.logo, sources: vec![entry.source] });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<T: serde::de::DeserializeOwned>(json: &str) -> Vec<T> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn channels_streams_and_logos_become_one_list() {
        let all = merge(
            read(r#"[{"id":"A.ge","name":"Beta","country":"GE","categories":["news"]},{"id":"X.us","name":"X","country":"US","is_nsfw":true},{"id":"B.us","name":"B","country":"US"}]"#),
            read(
                r#"[{"channel":"A.ge","url":"https://a/1.m3u8","quality":"480p"},{"channel":"A.ge","url":"https://a/2.m3u8","quality":"1080p"},
                    {"channel":"A.ge","url":"https://a/3.m3u8","quality":"2160p","labels":["Geo-blocked"]},{"channel":"A.ge","url":"https://a/1.m3u8"},
                    {"channel":"X.us","url":"https://x/1.m3u8"},{"channel":"B.us","url":"https://b/1.m3u8"},
                    {"channel":null,"title":"Alpha","url":"http://c/1.ts"},{"channel":null,"title":"File","url":"file:///C:/x.mkv"}]"#,
            ),
            read(r#"[{"channel":"A.ge","in_use":false,"width":500,"url":"https://old.png"},{"channel":"A.ge","in_use":true,"width":500,"url":"https://new.png"}]"#),
            read(r#"[{"channel":"B.us"}]"#),
            vec![],
        );
        assert_eq!(all.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Alpha", "Beta"]);
        assert_eq!(all[1].logo.as_deref(), Some("https://new.png"));
        // The best one first, and what works only in some countries last.
        assert_eq!(all[1].sources.iter().map(|s| s.url.as_str()).collect::<Vec<_>>(), ["https://a/2.m3u8", "https://a/1.m3u8", "https://a/3.m3u8"]);
    }

    #[test]
    fn other_lists_join_the_channels_that_are_there() {
        let list = "#EXTM3U\n#EXTINF:-1 tvg-id=\"One.de@HD\",First Ⓖ\nhttps://l/1.m3u8\n#EXTINF:-1 tvg-id=\"x\" group-title=\"Informativos\",La Dos HD\nhttps://l/2.m3u8\n\
            #EXTINF:-1 group-title=\"Informativos\",New Ⓢ\nhttps://l/3.m3u8\n#EXTINF:-1,Video\nhttps://www.youtube.com/watch?v=1\n#EXTINF:-1 tvg-id=\"Gone.es\",Gone\nhttps://l/4.m3u8\n#EXTINF:-1,New\nhttps://l/3.m3u8\n";
        let all = merge(
            read(r#"[{"id":"One.de","name":"Eins","country":"DE"},{"id":"Two.es","name":"La 2","country":"ES","alt_names":["La Dos"]},{"id":"Gone.es","name":"Gone","country":"ES"}]"#),
            read(r#"[{"channel":"Two.es","url":"https://a/2.m3u8"}]"#),
            vec![],
            read(r#"[{"channel":"Gone.es"}]"#),
            vec![(entries(list), "ES")],
        );
        let seen: Vec<_> = all.iter().map(|c| (c.name.as_str(), c.country.as_str(), c.sources.len())).collect();
        assert_eq!(seen, [("Eins", "DE", 1), ("La 2", "ES", 2), ("New", "ES", 1)]);
        assert!(all[0].sources[0].geo);
        assert_eq!(all[2].categories, ["news"]);
    }

    #[test]
    fn one_stream_is_one_channel() {
        let list = "#EXTINF:-1 tvg-country=\"US\",Fox 29\nhttp://f/1.m3u8\n#EXTINF:-1 tvg-country=\"US\",Ocean\nhttps://o/1.m3u8\n#EXTINF:-1 tvg-country=\"US\",Late\nhttps://o/2.m3u8\n#EXTINF:-1 tvg-country=\"CA\",Late too\nhttps://o/2.m3u8/\n";
        let all = merge(
            read(r#"[{"id":"Fox.us","name":"Fox","country":"US"}]"#),
            read(r#"[{"channel":"Fox.us","url":"https://f/1.m3u8"},{"channel":null,"title":"Ocean","url":"https://o/1.m3u8"}]"#),
            vec![],
            vec![],
            vec![(entries(list), "")],
        );
        let seen: Vec<_> = all.iter().map(|c| (c.name.as_str(), c.country.as_str(), c.sources.len(), c.also.join(","))).collect();
        assert_eq!(seen, [("Fox", "US", 1, "Fox 29".into()), ("Late", "US", 1, "Late too".into()), ("Ocean", "US", 1, String::new())]);
    }

    #[test]
    fn where_a_channel_of_a_list_is_from() {
        let at = |info: &str| place(&entries(&format!("#EXTINF:-1 {info}\nhttps://l/1.m3u8"))[0], "ES");
        let is = |name: &str, country: &str| (name.to_string(), country.to_string());
        assert_eq!(at("group-title=\"Int. Europa\",NDR Niedersachsen Alemania DE"), is("NDR Niedersachsen", "DE"));
        assert_eq!(at("group-title=\"Int. América\",Quiero TV México"), is("Quiero TV", "MX"));
        assert_eq!(at("group-title=\"Int. Otros\",Fashion TV"), is("Fashion TV", ""));
        assert_eq!(at("group-title=\"IPTV-UK\",GB News"), is("GB News", "UK"));
        assert_eq!(at("tvg-country=\"GB\" group-title=\"UK\",BBC One (1080p) Ⓖ"), is("BBC One", "UK"));
        assert_eq!(at("group-title=\"Canarias\",Radio (Televisión)"), is("Radio (Televisión)", "ES"));
    }

    #[test]
    fn subscription_television_only_from_its_owner() {
        assert!(copied("HBO", "http://88.212.15.50/1.m3u8").is_some());
        assert!(copied("Setanta Sports 3", "http://85.117.61.84/setanta3/index.m3u8").is_some());
        assert!(copied("beIN SPORTS XTRA", "https://bein-xtra-bein.amagi.tv/playlist.m3u8").is_none());
        assert!(copied("beIN SPORTS XTRA", "https://not-amagi.tv/playlist.m3u8").is_some());
        // A name that only begins alike is another channel.
        assert!(copied("Tnta TV", "http://1.2.3.4/x.m3u8").is_none());
        assert!(copied("1TV", "https://tv.cdn.xsg.ge/gpb-1tv/index.m3u8").is_none());
        assert!(copied("TSN TeleSondrio News", "https://a/1.m3u8").is_none());
        assert!(copied("TLC", "https://live.tlctv.com.tr/index.m3u8").is_none());
        // Whoever passes on several of them is no source for anything.
        let all = [("HBO", "http://1.2.3.4/a"), ("History", "http://1.2.3.4/b"), ("TLC 2", "http://1.2.3.4/c"), ("HBO", "http://5.6.7.8/a"), ("HBO 2", "http://5.6.7.8/b"), ("HBO 3", "http://5.6.7.8/c")];
        assert_eq!(relays(all.into_iter()), HashSet::from(["1.2.3.4".to_string()]));
    }

    #[test]
    fn famelack_gives_channels() {
        let all = famelack(r#"[{"name":"One","country":"gb","isGeoBlocked":true,"sources":{"streams":["https://a/1.m3u8","file:///c"],"youtube":["https://y"]}},{"name":"Two","sources":{"youtube":["https://y"]}}]"#);
        assert_eq!(all.len(), 1);
        assert!(all[0].source.geo);
        assert_eq!(place(&all[0], ""), ("One".to_string(), "UK".to_string()));
        assert!(entries(MORE).iter().all(|e| e.source.url.starts_with("https://") && e.country.len() == 2));
    }

    #[test]
    fn a_free_service_adds_what_is_not_there() {
        let pack = |text: &str| {
            let mut gz = flate2::read::GzEncoder::new(text.as_bytes(), flate2::Compression::fast());
            let mut all = Vec::new();
            gz.read_to_end(&mut all).unwrap();
            all
        };
        let text = r#"{"regions":{"at":{"name":"Austria","channels":{"a1":{"name":"Fresh","group":"Komödien"},"a2":{"name":"There HD","group":"News"}}},
            "gb":{"channels":{"g1":{"name":"FRESH","logo":"https://l/1.png","group":"Comedy","programs":[[1,"x"]]},"g2":{"name":"Locked","license_url":"https://k"},"g3":{"name":"Some Erotica","group":"Movies"}}}},"headers":{}}"#;
        let there = merge(vec![], read(r#"[{"channel":null,"title":"There","url":"https://a/1.m3u8"}]"#), vec![], vec![], vec![]);
        let all = join(there, service(line_up(&pack(text)), "https://s/", ".m3u8"));
        assert_eq!(all.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["FRESH", "There"]);
        assert_eq!((all[0].country.as_str(), all[0].categories.join(","), all[0].logo.as_deref()), ("UK", "comedy".into(), Some("https://l/1.png")));
        assert_eq!(all[0].sources.iter().map(|s| s.url.as_str()).collect::<Vec<_>>(), ["https://s/g1.m3u8", "https://s/a1.m3u8"]);
        assert_eq!(all[1].sources.len(), 1);
        // One country, and more than one genre.
        let roku = service(line_up(&pack(r#"{"channels":{"r":{"name":"One","groups":["Other","Golf"]}}}"#)), "https://r/", "");
        assert_eq!((roku[0].country.as_str(), roku[0].groups.iter().find_map(|g| genre(g))), ("US", Some("sports")));
        assert!(line_up(b"no archive").is_empty());
    }

    #[test]
    fn a_playlist_of_a_service_has_plain_names() {
        let at = |name: &str, home: &str, numbered: bool| tidy(entries(&format!("#EXTINF:-1,{name}\nhttps://a.amagi.tv/1.m3u8?a=1&did=[DID]&b=%7bB%7d")).remove(0), home, numbered).map(|e| (e.name, e.country, e.source.geo));
        let is = |name: &str, country: &str, geo: bool| Some((name.to_string(), country.to_string(), geo));
        assert_eq!(at("1105 Sony One | Action HITS", "UK", true), is("Sony One | Action HITS", "UK", false));
        assert_eq!(at("123 Go! English (AU) Geo", "", false), is("123 Go! English", "AU", true));
        assert_eq!(at("5 Minute Crafts Spanish (CL) Alt", "", false), is("5 Minute Crafts Spanish", "CL", false));
        assert_eq!(at("Zee News (Asia)", "", false), is("Zee News", "", false));
        assert_eq!(at("WFXB Myrtle Beach SC (FOX)", "US", false), is("WFXB Myrtle Beach SC (FOX)", "US", false));
        assert_eq!(at("K-Star Golf", "", false), is("K-Star Golf", "", false));
        assert_eq!(at("LocalNow - Reno", "US", false), None);
        assert_eq!(at("?? (AU) spanish to i.d", "", false), None);
        assert_eq!(filled("https://a/1.m3u8?a=1&did=[DID]&b=%7bB%7d&c=2"), "https://a/1.m3u8?a=1&c=2");
        assert_eq!(filled("https://a/1.m3u8?did=[DID]&ip=192.0.2.1&ua=Mozilla%2F5.0"), "https://a/1.m3u8");
        assert_eq!(filled("https://s1.localnow.api.cms.amdvids.com/1.m3u8?height=1080&ads.cdnhost=s1&ads.playbackid=A&ads.v3=A&ads.v4=x"), "https://s1.localnow.api.cms.amdvids.com/1.m3u8?ads.cdnhost=s1&ads.playbackid=A&ads.v3=A");
    }

    #[test]
    fn a_station_is_one_channel_under_every_name() {
        let from = |name: &str, url: &str| tidy(entries(&format!("#EXTINF:-1,{name}\n{url}")).remove(0), "US", false).unwrap();
        let there = merge(read(r#"[{"id":"WSOC.us","name":"WSOC-DT1","country":"US"}]"#), read(r#"[{"channel":"WSOC.us","url":"https://a/1.m3u8"}]"#), vec![], vec![], vec![]);
        let all = join(there, vec![from("KGTV ABC10 News San Diego", "https://a/2"), from("KGTV", "https://a/3"), from("WSOC (ABC) News 9", "https://a/4"), from("Kids TV", "https://a/5"), from("Kids Flix", "https://a/6")]);
        let seen: Vec<_> = all.iter().map(|c| (c.name.as_str(), c.sources.len())).collect();
        assert_eq!(seen, [("KGTV ABC10 News San Diego", 2), ("Kids Flix", 1), ("Kids TV", 1), ("WSOC-DT1", 2)]);
        assert_eq!(all[0].categories, ["news"]);
    }

    #[test]
    fn a_playlist_gives_channels() {
        let all = playlist(
            "\u{feff}#EXTM3U\r\n#EXTINF:-1 tvg-logo=\"https://l/1.png\" group-title=\"News;Sports\",One, the first\r\n#EXTVLCOPT:http-user-agent=Me\r\n#EXTVLCOPT:sout=#file{dst=x}\r\nhttps://a/1.m3u8\r\n\r\n#EXTINF:-1,Two\nfile:///C:/secret.txt\n#EXTINF:-1 tvg-name=\"a, b\",One, the first\nhttps://a/2.m3u8\n",
        );
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "the first");
        assert_eq!(all[0].categories, ["news", "sports"]);
        assert_eq!(all[0].sources.len(), 2);
        assert_eq!(all[0].sources[0].agent.as_deref(), Some("Me"));
        assert_eq!(all[0].sources[1].agent, None);
    }

    #[test]
    fn only_streams_of_the_network() {
        for url in ["https://a/b", "rtmp://a/b", "udp://239.0.0.1:1234"] {
            assert!(is_stream(url), "{url}");
        }
        for url in ["file:///C:/a", "C:\\a.mkv", "dshow://", "screen://", "", "/etc/passwd"] {
            assert!(!is_stream(url), "{url}");
        }
    }
}
