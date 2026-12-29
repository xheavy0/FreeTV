// Which channels are on the air. The cards on the screen are asked for, the
// newest wish first: whoever scrolls on does not wait for what is gone.
import { useSyncExternalStore } from "react";
import { invoke } from "./bridge";

const KEY = "freetv.down";
const DAY = 24 * 3600 * 1000;
const AT_ONCE = 14;

const known = new Map();
const heard = new Set();
let version = 0,
  wanted = [],
  busy = new Set(),
  timer;

/** Those that did not answer are kept for a day, so they do not come back at every start. */
try {
  for (const [id, state, at] of JSON.parse(localStorage.getItem(KEY)) || []) if (Date.now() - at < DAY) known.set(id, { state, at });
} catch {
  /* nothing kept */
}

function tell() {
  version++;
  clearTimeout(timer);
  // Many answers come together: the page draws them at once.
  timer = setTimeout(() => {
    for (const f of heard) f();
    localStorage.setItem(KEY, JSON.stringify([...known].filter(([, k]) => k.state === "down" || k.state === "geo").map(([id, k]) => [id, k.state, k.at])));
  }, 120);
}

export const health = (id) => known.get(id)?.state;
export const isDown = (id) => ["down", "geo"].includes(health(id));

export function note(id, state) {
  if (health(id) === state) return;
  known.set(id, { state, at: Date.now() });
  tell();
}

async function ask(channel) {
  let worst = "down";
  for (const source of channel.sources.slice(0, 4)) {
    const state = await invoke("check", { source }).catch(() => "unknown");
    if (state === "live" || state === "unknown") return note(channel.id, state);
    if (state === "geo") worst = "geo";
  }
  note(channel.id, worst);
}

function next() {
  while (busy.size < AT_ONCE && wanted.length) {
    const channel = wanted.shift();
    if (known.has(channel.id) || busy.has(channel.id)) continue;
    busy.add(channel.id);
    ask(channel).finally(() => {
      busy.delete(channel.id);
      next();
    });
  }
}

/** Asks for these channels, and no longer for those that were wanted before. */
export function want(channels) {
  wanted = channels.filter((c) => !known.has(c.id) && !busy.has(c.id));
  next();
}

export function forget() {
  known.clear();
  tell();
}

export const useHealth = () =>
  useSyncExternalStore(
    (f) => (heard.add(f), () => heard.delete(f)),
    () => version,
  );
