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
      if (got.stale && !renew) load(true);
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
  return { ...base, channels, own, renew: () => load(true), again };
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

  const { open } = player;
  useEffect(() => {
    if (!hero || watching || !prefs.preview || player.channel?.id === hero.id || isDown(hero.id)) return;
    const timer = setTimeout(() => open(hero), DWELL);
    return () => clearTimeout(timer);
  }, [hero, watching, prefs.preview, player.channel, open]);
  // One that does not play makes room for the next, unless the user chose it.
  useEffect(() => {
    if (!watching && !chosen && player.status.phase === "failed" && first && first.id !== player.channel?.id) open(first);
  }, [player.status.phase, watching, chosen, first, player.channel, open]);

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
      if (player.channel?.id !== channel.id || player.status.phase === "failed") open(channel);
      else if (player.status.phase === "paused") invoke("pause", { on: false });
    },
    [player.channel, player.status.phase, open],
  );
  const { phase } = player.status;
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

  const picture = player.status.picture && ["playing", "paused", "waiting"].includes(phase);
  const behind = watching ? player.channel : hero;
  return (
    <div className={`app${watching ? " watching" : ""}${sidebar ? "" : " folded"}`}>
      <Ambient channel={behind} clear={picture && player.channel?.id === behind?.id} />
      {!watching && (
        <>
          <Browse
            countries={anywhere}
            {...{ list, rows, own, here, shown, place, category, query, setQuery, hero, player, prefs, favour, alive }}
            sound={!quiet}
            setCategory={(k) => (place.kind === "home" ? go({ kind: "all" }, k) : (setCategory(k), setChosen(null)))}
            go={go}
            watch={watch}
            choose={(c) => setChosen(c.id)}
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
