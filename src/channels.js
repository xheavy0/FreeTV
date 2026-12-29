// What stands in a row of cards: the channels of a filter, the best ones first.
import { countryName, tr } from "./words";

/** The categories of the database, with their names. */
export const CATEGORIES = {
  news: "News", sports: "Sports", movies: "Movies", music: "Music", kids: "Kids", entertainment: "Entertainment", documentary: "Documentary",
  series: "Series", animation: "Animation", comedy: "Comedy", culture: "Culture", education: "Education", science: "Science", travel: "Travel",
  outdoor: "Outdoor", cooking: "Cooking", lifestyle: "Lifestyle", family: "Family", women: "Women", auto: "Auto", business: "Business",
  weather: "Weather", classic: "Classic", relax: "Relax", general: "General", public: "Public", legislative: "Legislative", religious: "Religious",
  shop: "Shop", interactive: "Interactive",
};
/** The names of the database that are others here. */
const SAME = { woman: "women" };

/** Known everywhere, for a row of the home page. */
const WORLD = [
  "BBCNews.uk", "EuronewsEnglish.fr", "AlJazeera.qa", "France24.fr", "DW.de", "CNNInternational.us", "SkyNews.ie", "BloombergTV.us", "NHKWorldJapan.jp", "CGTN.cn", "RedBullTV.at", "FashionTVParisLOriginal.fr", "TRTWorld.tr",
];

export const categoryOf = (k) => SAME[k] || k;
export const categoryName = (k) => (CATEGORIES[k] ? tr(CATEGORIES[k]) : k.charAt(0).toUpperCase() + k.slice(1));

const lines = (q) => parseInt(q, 10) || 0;

/** How far in front a channel stands: first what will probably play and look good. */
export function rank(c, country) {
  return (
    (c.country && c.country === country ? 1000 : 0) +
    (c.id.startsWith("own:") ? 500 : 0) +
    (c.logo ? 20 : 0) +
    Math.min(c.sources.length, 5) * 3 +
    (c.sources.some((s) => lines(s.quality) >= 720) ? 6 : 0) +
    (c.categories.length ? 2 : 0) -
    (c.sources.every((s) => s.geo) ? 25 : 0) -
    (c.id.startsWith("title:") ? 30 : 0)
  );
}

/** Puts all in order once; every filter keeps that order. */
export function inOrder(all, country) {
  return all
    .map((c) => [rank(c, country), c])
    .sort((a, b) => b[0] - a[0])
    .map(([, c]) => c);
}

/** Letters alone, so that "Rustavi 2" is found as "rustavi2", and "télé" as "tele". */
export const plain = (text) => text.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f\s._\-]+/g, "");

export function search(all, query) {
  const words = query.trim().split(/\s+/).map(plain).filter(Boolean);
  if (!words.length) return all;
  const whole = words.join("");
  const found = [];
  for (const c of all) {
    const name = plain(c.name);
    // The name first, then its other names, then where and what it is.
    let score = name === whole ? 5 : name.startsWith(whole) ? 4 : name.includes(whole) ? 3 : 0;
    if (!score && c.also?.some((n) => plain(n).includes(whole))) score = 2;
    if (!score) {
      const about = plain([c.name, countryName(c.country), c.country, ...c.categories, ...c.categories.map((k) => categoryName(categoryOf(k)))].join("|"));
      if (words.every((w) => about.includes(w))) score = 1;
    }
    if (score) found.push([score, c]);
  }
  return found.sort((a, b) => b[0] - a[0]).map(([, c]) => c);
}

const known = (byId, ids) => ids.map((id) => byId.get(id)).filter(Boolean);
const within = (k) => (c) => c.categories.some((of) => categoryOf(of) === k);

/** Where the user is: `{ kind: "country", value: "GE" }`, before a category is chosen in it. */
export function inPlace(all, byId, place, { favourites, recent }) {
  switch (place.kind) {
    case "favourites":
      return known(byId, favourites);
    case "recent":
      return known(byId, recent);
    case "country":
      return all.filter((c) => c.country === place.value);
    default:
      return all;
  }
}
export const inCategory = (list, category) => (category ? list.filter(within(category)) : list);

/** The user's own channels, for the pane beside the large picture: the favourites, what was
    watched last, and until there are enough of them some of the country and of the world. */
export function ownChannels(all, byId, prefs, lives, n = 8) {
  const country = all.filter((c) => c.country === prefs.country && lives(c)).slice(0, 3);
  return [...new Set([...known(byId, prefs.favourites), ...known(byId, prefs.recent), ...country, ...known(byId, WORLD)])].filter(lives).slice(0, n);
}

/** The rows of the home page: `[{ place, category, name, list }]`. */
export function homeRows(all, byId, prefs, lives) {
  const rows = [
    { place: { kind: "country", value: prefs.country }, list: all.filter((c) => c.country === prefs.country) },
    { place: { kind: "recent" }, list: known(byId, prefs.recent) },
    { place: { kind: "favourites" }, list: known(byId, prefs.favourites) },
    { place: { kind: "all" }, name: tr("World"), list: known(byId, WORLD) },
    ...["news", "sports", "movies", "music", "kids", "documentary", "entertainment"].map((category) => ({ place: { kind: "all" }, category, list: inCategory(all, category) })),
  ];
  return rows.map((r) => ({ ...r, name: r.name || (r.category ? categoryName(r.category) : placeName(r.place)), list: r.list.filter(lives).slice(0, 24) })).filter((r) => r.list.length);
}

export function placeName(place) {
  switch (place.kind) {
    case "home":
      return tr("Home");
    case "favourites":
      return tr("Favourites");
    case "recent":
      return tr("Recently watched");
    case "country":
      return countryName(place.value);
    default:
      return tr("All channels");
  }
}

/** How many channels each country and category has: `[["GE", 14], …]`. */
export function counted(all, of) {
  const n = new Map();
  for (const c of all) for (const k of of(c)) if (k) n.set(k, (n.get(k) || 0) + 1);
  return [...n];
}

/** "Al Jazeera English" → "AJ", for a card without a logo. */
export function initials(name) {
  const words = name.replace(/[^\p{L}\p{N}\s]/gu, " ").split(/\s+/).filter(Boolean);
  return ((words[0]?.[0] || "") + (words[1]?.[0] || words[0]?.[1] || "")).toUpperCase();
}
