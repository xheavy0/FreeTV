import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke, win } from "./bridge";
import { counted, homeRows, inCategory, inOrder, inPlace, ownChannels, search } from "./channels";
import { isDown, useHealth } from "./health";
import { usePlayer } from "./player";
import { HOVERS, usePrefs } from "./prefs";
import { countryName, speak, tr } from "./words";
import Ambient from "./Ambient.jsx";
import Browse from "./Browse.jsx";
import Settings from "./Settings.jsx";
import Sidebar from "./Sidebar.jsx";
import TopBar from "./TopBar.jsx";
import Watch from "./Watch.jsx";

/** So long a channel is looked at before it begins to play behind the page. */
const DWELL = 550;
/** The list of channels is a day old at most. */
const FRESH = 24 * 3600;

/** The channels of the database and of the user's own playlists. */
function useChannels(playlists) {
  const [base, setBase] = useState({ state: "loading", channels: [] });
  const [own, setOwn] = useState({});
  const load = useCallback(async (renew) => {
    setBase((b) => ({ ...b, busy: true, state: b.channels.length ? b.state : "loading" }));
    try {
      const got = await invoke("channels", { renew });
      setBase({ state: "ready", channels: got.channels, fetched: got.fetched });
      // Shows the old list at once and takes the new one when it is there.
      if (!renew && Date.now() / 1000 - got.fetched > FRESH) load(true);
    } catch (e) {
      setBase((b) => ({ ...b, busy: false, state: b.channels.length ? "ready" : "failed", error: String(e) }));
    }
  }, []);
  useEffect(() => void load(false), [load]);
  useEffect(() => {
    for (const url of playlists)
      if (!own[url]) {
        setOwn((o) => ({ ...o, [url]: { state: "loading", channels: [] } }));
        invoke("playlist", { url }).then(
          (channels) => setOwn((o) => ({ ...o, [url]: { state: channels.length ? "ready" : "empty", channels } })),
          () => setOwn((o) => ({ ...o, [url]: { state: "failed", channels: [] } })),
        );
      }
  }, [playlists, own]);
  const again = useCallback((url) => setOwn(({ [url]: _, ...rest }) => rest), []);
  const channels = useMemo(() => [...playlists.flatMap((url) => own[url]?.channels || []), ...base.channels], [base.channels, playlists, own]);
  return useMemo(() => ({ ...base, channels, own, renew: () => load(true), again }), [base, channels, own, load, again]);
}

/** Whether somebody is here: the window is on the screen, and it was used within `ms`. */
function useWatched(ms) {
  const [there, setThere] = useState(true);
  useEffect(() => {
    let timer,
      last = 0;
    const away = () => setThere(false);
    const back = () => {
      if (document.hidden) return clearTimeout(timer), away();
      // The mouse says it a hundred times in a second.
      if (Date.now() - last < 1000) return;
      last = Date.now();
      clearTimeout(timer);
      timer = setTimeout(away, ms);
      setThere(true);
    };
    const seen = () => ((last = 0), back());
    const acts = ["pointermove", "pointerdown", "keydown", "wheel"];
    for (const act of acts) addEventListener(act, back, { passive: true });
    document.addEventListener("visibilitychange", seen);
    seen();
    return () => {
      clearTimeout(timer);
      for (const act of acts) removeEventListener(act, back);
      document.removeEventListener("visibilitychange", seen);
    };
  }, [ms]);
  return there;
}

export default function App() {
  const [prefs, change] = usePrefs();
  const list = useChannels(prefs.playlists);
  const player = usePlayer();
  const alive = useHealth();
  const [place, setPlace] = useState({ kind: "home" });
  const [category, setCategory] = useState(null);
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState(null);
  const [watching, setWatching] = useState(false);
  const [settings, setSettings] = useState(false);
  const [sidebar, setSidebar] = useState(true);
  const [muted, setMuted] = useState(false);
  const [full, setFull] = useState(false);
  // The channel that the user really watched keeps its sound on the home page.
  const [aloud, setAloud] = useState(null);

  speak(prefs.language);
  useEffect(() => document.documentElement.style.setProperty("--interaction", (HOVERS[prefs.hover] || HOVERS.gray)[1]), [prefs.hover]);

  // Before anything plays: until then the program keeps nothing.
  const [unkept, setUnkept] = useState(false);
  useEffect(
    () =>
      void invoke("keep", { place: prefs.rewind }).then(
        () => setUnkept(false),
        () => setUnkept(true),
      ),
    [prefs.rewind],
  );

  const all = useMemo(() => inOrder(list.channels, prefs.country), [list.channels, prefs.country]);
  const byId = useMemo(() => new Map(all.map((c) => [c.id, c])), [all]);

  // What was silent when the page opened is left out. What falls silent while
  // it is looked at only turns pale: nothing may move away under the mouse.
  const silent = useMemo(() => new Set(prefs.hide ? all.filter((c) => isDown(c.id)).map((c) => c.id) : []), [all, place, category, query, prefs.hide]);
  const lives = useCallback((c) => !silent.has(c.id), [silent]);

  const here = useMemo(() => {
    const at = place.kind === "search" ? search(all, query) : inPlace(all, byId, place, prefs);
    // Favourites stay in sight, whether they answer or not.
    return place.kind === "favourites" || place.kind === "recent" ? at : at.filter(lives);
  }, [all, byId, place, query, prefs.favourites, prefs.recent, lives]);
  const shown = useMemo(() => inCategory(here, category), [here, category]);
  const rows = useMemo(() => (place.kind === "home" ? homeRows(all, byId, prefs, lives) : null), [all, byId, place, prefs.recent, prefs.favourites, prefs.country, prefs.language, lives]);

  const own = useMemo(() => (place.kind === "home" ? ownChannels(all, byId, prefs, lives) : []), [all, byId, place, prefs.recent, prefs.favourites, prefs.country, lives]);

  // The channel in the large picture: the one chosen, or the one that plays if it is
  // among these, or the first that may play. While somebody types it does not change.
  const these = useMemo(() => (rows ? [...own, ...rows.flatMap((r) => r.list)] : shown), [rows, own, shown]);
  const first = these.find((c) => !isDown(c.id)) || (rows ? undefined : shown[0]);
  const on = player.channel;
  const stays = on && (place.kind === "search" || !first || these.some((c) => c.id === on.id));
  const hero = (chosen && byId.get(chosen)) || (stays ? on : first) || null;

  const countries = useMemo(() => {
    const named = counted(all, (c) => [c.country]).map(([code, n]) => ({ value: code, name: countryName(code), mark: code, n }));
    const first = (o) => o.value === prefs.country;
    return named.sort((a, b) => first(b) - first(a) || a.name.localeCompare(b.name, prefs.language));
  }, [all, prefs.country, prefs.language]);
  const anywhere = useMemo(() => [{ value: "", name: tr("All countries") }, ...countries], [countries]);

  const { open, rest } = player;
  const { phase } = player.status;
  // The picture behind the page is only for the eyes. Without sound it stops when it is
  // covered, when the window is minimized, and when nobody has been here for a while.
  const [covered, setCovered] = useState(false);
  const alone = !useWatched(5 * 60 * 1000);
  const loud = aloud && aloud === player.channel?.id && !muted && prefs.volume > 0;
  const rests = !watching && !loud && (alone || covered || place.kind === "search");
  useEffect(() => {
    if (!hero || watching || rests || !prefs.preview || (player.channel?.id === hero.id && phase !== "resting") || isDown(hero.id)) return;
    const timer = setTimeout(() => open(hero, { glance: true }), phase === "resting" && player.channel?.id === hero.id ? 0 : DWELL);
    return () => clearTimeout(timer);
  }, [hero, watching, rests, prefs.preview, player.channel, phase, open]);
  useEffect(() => {
    if (!player.channel || !(rests || (!prefs.preview && !watching && !loud)) || ["resting", "idle", "failed"].includes(phase)) return;
    // Whoever only scrolls past comes back to the same picture.
    const timer = setTimeout(rest, alone || !prefs.preview ? 0 : 4000);
    return () => clearTimeout(timer);
  }, [rests, alone, prefs.preview, watching, loud, player.channel, phase, rest]);
  // One that does not play makes room for the next, unless the user chose it.
  useEffect(() => {
    if (!watching && !rests && !chosen && phase === "failed" && first && first.id !== player.channel?.id) open(first, { glance: true });
  }, [phase, watching, rests, chosen, first, player.channel, open]);

  const quiet = muted || !(watching || aloud === player.channel?.id);
  useEffect(() => void invoke("mute", { on: quiet }), [quiet]);
  useEffect(() => void invoke("volume", { percent: prefs.volume }), [prefs.volume]);
  // Behind the page the picture fills the window; to watch, it is as the user wants it.
  useEffect(() => void invoke("shape", { shape: watching ? prefs.shape : "fill" }), [watching, prefs.shape]);

  // The channels that the arrows go through while watching.
  const line = useRef([]);
  const watch = useCallback(
    (channel, of) => {
      if (of) line.current = of;
      setChosen(channel.id);
      setAloud(channel.id);
      setWatching(true);
      if (player.channel?.id !== channel.id || phase === "failed" || phase === "resting") return open(channel);
      player.watch();
      if (phase === "paused") invoke("pause", { on: false });
    },
    [player.channel, player.watch, phase, open],
  );
  useEffect(() => {
    const id = player.channel?.id;
    if (watching && phase === "playing" && prefs.recent[0] !== id) change((p) => ({ recent: [id, ...p.recent.filter((r) => r !== id)].slice(0, 24) }));
  }, [watching, phase, player.channel]);

  const zap = useCallback(
    (by) => {
      const of = line.current.length > 1 ? line.current : shown;
      const at = of.findIndex((c) => c.id === player.channel?.id);
      for (let i = 1; i <= of.length; i++) {
        const next = of[(at + by * i + of.length * i) % of.length];
        if (next && !isDown(next.id)) return watch(next);
      }
    },
    [shown, player.channel, watch],
  );
  const { rewinds, at } = player.status;
  /** So many seconds on, or back, in what is kept of the stream. */
  const step = useCallback((by) => rewinds && invoke("seek", { second: Math.max(0, at + by) }), [rewinds, at]);
  const louder = useCallback((by) => (setMuted(false), change((p) => ({ volume: Math.max(0, Math.min(100, p.volume + by)) }))), [change]);
  const favour = useCallback((id) => change((p) => ({ favourites: p.favourites.includes(id) ? p.favourites.filter((f) => f !== id) : [id, ...p.favourites] })), [change]);
  const wide = useCallback(
    (on) => {
      setFull(on);
      win("setFullscreen", on);
    },
    [setFull],
  );
  const leave = useCallback(() => {
    if (full) wide(false);
    setWatching(false);
  }, [full, wide]);
  const go = useCallback((to, kind = null) => {
    setPlace(to);
    setCategory(kind);
    // The picture follows: a new page shows its own first channel.
    setChosen(null);
    if (to.kind !== "search") setQuery("");
  }, []);

  useEffect(() => {
    const key = (e) => {
      if (e.key === "F11") return e.preventDefault(), wide(!full);
      if (settings || e.ctrlKey || e.altKey || e.metaKey) return;
      if (!watching) {
        const typing = e.target.matches("input");
        if (e.key === "/" && !typing) return e.preventDefault(), go({ kind: "search" });
        if (e.key === "Escape" && place.kind !== "home") return go({ kind: "home" });
        return;
      }
      const act = {
        Escape: () => (full ? wide(false) : leave()),
        Backspace: leave,
        ArrowUp: () => zap(-1),
        ArrowDown: () => zap(1),
        PageUp: () => zap(-1),
        PageDown: () => zap(1),
        ArrowLeft: () => step(-10),
        ArrowRight: () => step(10),
        "-": () => louder(-5),
        "+": () => louder(5),
        "=": () => louder(5),
        " ": () => invoke("pause", { on: phase !== "paused" }),
        m: () => setMuted((on) => !on),
        f: () => wide(!full),
        s: () => favour(player.channel.id),
      }[e.key.length === 1 ? { KeyM: "m", KeyF: "f", KeyS: "s" }[e.code] || e.key : e.key];
      // An open menu closes first.
      if (!act || (e.key === "Escape" && document.querySelector(".menu")) || (e.target.closest(".menu") && e.key.startsWith("Arrow"))) return;
      e.preventDefault();
      act();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [settings, watching, full, phase, place, player.channel, wide, leave, zap, go, step, louder, favour]);

  // What the page beneath needs of the player. It does not change with every second.
  const { picture: has } = player.status;
  // Behind the page it is smaller than the channel is.
  const height = player.glance ? 0 : player.status.height;
  const calm = useMemo(() => ({ channel: player.channel, status: { phase, height } }), [player.channel, phase, height]);
  const pick = useCallback((k) => (place.kind === "home" ? go({ kind: "all" }, k) : (setCategory(k), setChosen(null))), [place, go]);
  const choose = useCallback((c) => setChosen(c.id), []);

  const picture = has && ["playing", "paused", "waiting"].includes(phase);
  const behind = watching ? player.channel : hero;
  return (
    <div className={`app${watching ? " watching" : ""}${sidebar ? "" : " folded"}`}>
      <Ambient channel={behind} clear={picture && player.channel?.id === behind?.id} />
      {!watching && (
        <>
          <Browse
            countries={anywhere}
            {...{ list, rows, own, here, shown, place, category, query, setQuery, hero, prefs, favour, alive, go, watch, choose, setCovered }}
            player={calm}
            sound={!quiet}
            setCategory={pick}
          />
          <Sidebar {...{ countries, place, go, sidebar, setSidebar }} settings={() => setSettings(true)} />
        </>
      )}
      {watching && player.channel && (
        <Watch {...{ player, prefs, change, muted, setMuted, full, wide, leave, zap, step, louder, favour }} />
      )}
      <TopBar full={full} />
      {player.failed && (
        <div className="glass notice" role="alert">
          {tr("The player did not start.")} <small>{player.failed}</small>
        </div>
      )}
      {settings && <Settings {...{ unkept, prefs, change, list, countries }} engine={player.engine} close={() => setSettings(false)} />}
    </div>
  );
}
