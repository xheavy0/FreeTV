import React, { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { CaretLeft, CaretRight, CircleNotch, MagnifyingGlass, Play, Plus, SpeakerHigh, Check, X } from "@phosphor-icons/react";
import Card, { Logo, useWidth } from "./Card.jsx";
import { CATEGORIES, categoryName, categoryOf, counted, placeName } from "./channels";
import { useGuide } from "./guide";
import { health, want } from "./health";
import { useLogo } from "./logo";
import { useNear } from "./near";
import Now, { Over } from "./Now.jsx";
import Select from "./Select.jsx";
import { count, countryName, tr } from "./words";

const GAP = 16;
/** The least width of a card, and what stands under its picture. */
const CARD = 188;
const UNDER = 62;

/** The large picture's words and buttons, low on the left. */
function Hero({ channel, programme, player, sound, favourite, watch, favour }) {
  const logo = useLogo(channel);
  const on = player.channel?.id === channel.id;
  const { phase, height } = player.status;
  const state = on && phase === "failed" ? "down" : health(channel.id);
  const playing = on && ["playing", "waiting", "paused"].includes(phase);
  const quality = playing && height ? `${height}p` : channel.sources[0]?.quality;
  return (
    <section className="hero" key={channel.id}>
      <span className={`pill${playing ? " live" : ""}`}>
        {on && phase === "opening" ? <CircleNotch className="turn" size={12} weight="bold" /> : playing ? <em /> : null}
        {state === "geo" ? tr("Not available in your country") : state === "down" ? tr("Not on the air") : on && phase === "opening" ? tr("Connecting…") : tr("Live")}
      </span>
      <div className="hero-title">
        {logo.src && (
          <div className={`hero-logo${logo.pale ? " pale" : ""}`} style={{ "--ground": logo.ground }}>
            <Logo logo={logo} name={channel.name} />
          </div>
        )}
        <h1>{channel.name}</h1>
      </div>
      <p>{[...channel.categories.map((k) => categoryName(categoryOf(k))), channel.country && countryName(channel.country)].filter(Boolean).join(" · ")}</p>
      {programme && (
        <p className="hero-now">
          <span>{programme.title}</span>
          <Over programme={programme} />
        </p>
      )}
      <p className="hero-facts">
        {quality && <span className="badge fill">{parseInt(quality, 10) >= 2160 ? "4K" : parseInt(quality, 10) >= 720 ? "HD" : "SD"}</span>}
        {quality && <span className="badge">{quality}</span>}
        <span>{channel.sources.length > 1 ? tr("{n} sources", { n: channel.sources.length }) : tr("1 source")}</span>
        {playing && sound && <SpeakerHigh size={15} />}
      </p>
      <div className="hero-buttons">
        <button type="button" className="main" onClick={() => watch(channel)}>
          <Play size={16} weight="fill" /> {tr("Watch")}
        </button>
        <button type="button" className="round big" aria-pressed={favourite} aria-label={favourite ? tr("Remove from favourites") : tr("Add to favourites")} onClick={() => favour(channel.id)}>
          {favourite ? <Check size={19} weight="bold" /> : <Plus size={19} weight="bold" />}
        </button>
      </div>
    </section>
  );
}

/** What goes on to the side, with a button at each end that has more. `n`: how much is in it. */
function Rail({ name, n, children }) {
  const ref = useRef(null);
  const [ends, setEnds] = useState([true, true]);
  const measure = () => {
    const el = ref.current;
    const next = [el.scrollLeft < 8, el.scrollLeft + el.clientWidth > el.scrollWidth - 8];
    setEnds((old) => (old[0] === next[0] && old[1] === next[1] ? old : next));
  };
  /** The one that is chosen stays in sight, clear of the buttons, when others come before it. */
  const show = () => {
    const el = ref.current;
    const on = el.querySelector(':scope > [aria-pressed="true"]');
    if (on) el.scrollLeft = Math.max(on.offsetLeft + on.offsetWidth + 72 - el.clientWidth, Math.min(el.scrollLeft, on.offsetLeft - 72));
    measure();
  };
  useLayoutEffect(show, [n]);
  useEffect(() => {
    const watch = new ResizeObserver(show);
    watch.observe(ref.current);
    return () => watch.disconnect();
  }, []);
  const roll = (by) => ref.current.scrollBy({ left: by * Math.max(CARD, ref.current.clientWidth - CARD), behavior: "smooth" });
  return (
    <div className={`${name}-frame${ends[0] ? "" : " more-left"}${ends[1] ? "" : " more-right"}`}>
      <div className={`${name}-line`} ref={ref} onScroll={measure}>
        {children}
      </div>
      {!ends[0] && (
        <button type="button" className="round roll left" aria-label={tr("Left")} onClick={() => roll(-1)}>
          <CaretLeft size={16} weight="bold" />
        </button>
      )}
      {!ends[1] && (
        <button type="button" className="round roll right" aria-label={tr("Right")} onClick={() => roll(1)}>
          <CaretRight size={16} weight="bold" />
        </button>
      )}
    </div>
  );
}

/** One row of cards. They come when the row is near the window. */
function Row({ row, card, all, seen }) {
  const [ref, near] = useNear();
  useEffect(() => void (near && seen(row)), [near, row]);
  return (
    <section className="row" ref={ref}>
      <h2>
        <button type="button" onClick={all}>
          {row.name} <CaretRight size={14} weight="bold" />
        </button>
      </h2>
      <Rail name="row" n={near && row.list.length}>
        {near && row.list.map((c) => card(c, row.list))}
      </Rail>
    </section>
  );
}

/** All cards of a list. Only those near the window are drawn: a list can have ten thousand. */
function Grid({ list, card, page, top }) {
  const [ref, width] = useWidth();
  const columns = Math.max(1, Math.floor((width + GAP) / (CARD + GAP)));
  const high = ((width - GAP * (columns - 1)) / columns) * (9 / 16) + UNDER;
  const lines = Math.ceil(list.length / columns);
  const offset = ref.current?.offsetTop || 0;
  const from = Math.max(0, Math.floor((top - offset) / high) - 1);
  const to = Math.min(lines, Math.ceil((top - offset + (page.current?.clientHeight || 900)) / high) + 1);
  const seen = width ? list.slice(from * columns, to * columns) : [];
  useEffect(() => {
    const timer = setTimeout(() => want(seen), 160);
    return () => clearTimeout(timer);
  }, [list, from, to, columns]);
  return (
    <div className="grid" ref={ref} data-columns={columns} style={{ height: width ? lines * high : undefined }}>
      <div style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`, gridAutoRows: high, transform: `translateY(${from * high}px)` }}>{seen.map((c) => card(c, list))}</div>
    </div>
  );
}

/** The arrows go from card to card, by where they stand on the screen. */
function arrows(e) {
  const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
  if (!way || e.target.matches("input") || !(e.target.closest(".page") || e.target === document.body)) return;
  const at = e.target.closest?.("[data-card]")?.getBoundingClientRect();
  const all = [...document.querySelectorAll(".page [data-card]")];
  let best = null,
    least = Infinity;
  if (!at) best = all[0];
  else
    for (const el of all) {
      const r = el.getBoundingClientRect();
      const x = r.left + r.width / 2 - at.left - at.width / 2,
        y = r.top + r.height / 2 - at.top - at.height / 2;
      const along = x * way[0] + y * way[1],
        aside = Math.abs(way[0] ? y : x);
      if (along < 8 || (way[0] && aside > r.height / 2)) continue;
      const far = along + aside * 2;
      if (far < least) [least, best] = [far, el];
    }
  if (!best) return;
  e.preventDefault();
  best.focus({ preventScroll: true, focusVisible: true });
  best.scrollIntoView({ block: "center", inline: "nearest", behavior: "smooth" });
}

export default memo(function Browse({ list, countries, rows, own, here, shown, place, category, setCategory, query, setQuery, hero, player, prefs, sound, favour, alive, go, watch, choose, setCovered }) {
  const page = useRef(null);
  const field = useRef(null);
  const [top, setTop] = useState(0);
  const searching = place.kind === "search";
  // A new list starts at its beginning.
  useLayoutEffect(() => {
    page.current.scrollTop = 0;
    setTop(0);
  }, [place, category]);
  // Under the cards there is nothing to see of the picture.
  useEffect(() => setCovered(top > 320), [top > 320]);
  useEffect(() => void (searching && field.current?.focus()), [searching, place]);
  useEffect(() => {
    addEventListener("keydown", arrows);
    return () => removeEventListener("keydown", arrows);
  }, []);
  // Only what somebody sees is asked whether it is on the air.
  const near = useRef(new Set());
  const ask = () => rows && want([...own, ...rows.filter((r) => near.current.has(r.name)).flatMap((r) => r.list.slice(0, 9))]);
  useEffect(() => void ask(), [rows, own]);
  const seen = (row) => (near.current.add(row.name), ask());
  const guide = useGuide(useMemo(() => [...new Set([hero, ...own])].filter(Boolean), [hero, own]));

  // The categories that there are here, in the order of the list in channels.js.
  const chips = useMemo(() => {
    const n = new Map(counted(here, (c) => new Set(c.categories.map(categoryOf))));
    return Object.keys(CATEGORIES).filter((k) => n.get(k) || k === category);
  }, [here, category]);

  const favourites = useMemo(() => new Set(prefs.favourites), [prefs.favourites]);
  const card = (c, of) => <Card key={c.id} channel={c} state={health(c.id)} on={hero?.id === c.id} favourite={favourites.has(c.id)} watch={(x) => watch(x, of)} favour={favour} focus={choose} />;
  const empty = !shown.length && !rows?.length;
  return (
    <main className={`page${searching ? " plain" : ""}`} ref={page} onScroll={(e) => setTop(e.target.scrollTop)} style={{ "--down": Math.min(1, top / 320) }}>
      {searching ? (
        <label className="search">
          <MagnifyingGlass size={20} />
          <input ref={field} value={query} placeholder={tr("Name, country or category")} spellCheck={false} onChange={(e) => setQuery(e.target.value)} />
          {query && (
            <button type="button" className="icon-button" aria-label={tr("Clear")} onClick={() => (setQuery(""), field.current.focus())}>
              <X size={14} weight="bold" />
            </button>
          )}
        </label>
      ) : (
        hero && (
          <div className={rows ? "home-top" : undefined}>
            <Hero {...{ player, sound, favour }} channel={hero} programme={guide[hero.id]} favourite={favourites.has(hero.id)} watch={(c) => watch(c, rows ? [own, ...rows.map((r) => r.list)].find((l) => l.includes(c)) : shown)} />
            {rows && own.length > 0 && <Now list={own} guide={guide} hero={hero} watch={watch} />}
          </div>
        )
      )}
      <div className="under">
        {list.state === "ready" && chips.length > 0 && (
          <div className="chips">
            {["home", "all", "country"].includes(place.kind) && (
              // The country and the category filter together.
              <Select
                value={place.kind === "country" ? place.value : ""}
                options={countries}
                label={tr("Country")}
                find={tr("Find a country")}
                onChange={(code) => go(code ? { kind: "country", value: code } : { kind: "all" }, category)}
              />
            )}
            <Rail name="chips" n={chips.join() + prefs.language + !rows}>
              {!rows && (
                <button type="button" className="chip" aria-pressed={!category} onClick={() => setCategory(null)}>
                  {tr("All")}
                </button>
              )}
              {chips.map((k) => (
                <button key={k} type="button" className="chip" aria-pressed={category === k} onClick={() => setCategory(category === k ? null : k)}>
                  {categoryName(k)}
                </button>
              ))}
            </Rail>
          </div>
        )}
        {rows ? (
          rows.map((r) => <Row key={`${r.place.kind}${r.place.value || ""}${r.category || ""}${r.name}`} row={r} card={card} seen={seen} all={() => go(r.place, r.category)} />)
        ) : (
          <section className="row">
            <h2>
              {category ? categoryName(category) : searching ? tr("Found") : placeName(place)}
              {category && place.kind === "country" ? ` · ${placeName(place)}` : ""} <small>{count(shown.length)}</small>
            </h2>
            <Grid list={shown} card={card} page={page} top={top} />
          </section>
        )}
        {empty && (
          <div className="empty">
            {list.state === "loading" ? (
              <>
                <CircleNotch className="turn" size={22} /> {tr("Loading the channels…")}
              </>
            ) : list.state === "failed" ? (
              <>
                {tr("The channels did not load.")} <small>{list.error}</small>
                <button type="button" className="main" onClick={list.renew}>
                  {tr("Try again")}
                </button>
              </>
            ) : place.kind === "favourites" && !category ? (
              tr("Press the star of a channel and it stays here.")
            ) : place.kind === "recent" && !category ? (
              tr("What you watch will stand here.")
            ) : (
              tr("Nothing found")
            )}
          </div>
        )}
      </div>
    </main>
  );
});
