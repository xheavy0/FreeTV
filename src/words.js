// The words of the interface. The code is written in English and its texts are
// the keys of `ka.json`. `npm test` names every text that lacks Georgian.
import ka from "./ka.json";
import places from "./countries.json";

const tables = { en: null, ka };
export const LANGUAGES = { en: "English", ka: "ქართული" };
let lang = "en";

/** What the computer suggests: Georgian where it is set to it or stands in Georgia. */
export function suggested() {
  const here = Intl.DateTimeFormat().resolvedOptions().timeZone === "Asia/Tbilisi";
  return here || navigator.languages.some((l) => l.startsWith("ka")) ? "ka" : "en";
}

export function speak(code) {
  lang = code in tables ? code : "en";
  document.documentElement.lang = lang;
}

export function tr(text, values) {
  const said = tables[lang]?.[text] ?? text;
  return values ? said.replace(/\{(\w+)\}/g, (_, name) => values[name]) : said;
}

/** 12 408: with a thin space in both languages. */
export const count = (n) => String(n).replace(/\B(?=(\d{3})+$)/g, "\u202f");

export const countryName = (code) => places[code]?.[lang === "ka" ? 1 : 0] || code;

export const clock = (now) => now.toLocaleTimeString(lang === "ka" ? "en-GB" : "en-US", { hour: "numeric", minute: "2-digit" });
