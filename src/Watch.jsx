import React, { useEffect, useRef, useState } from "react";
import { Broadcast, CaretLeft, CircleNotch, CornersIn, CornersOut, FastForward, FrameCorners, GearSix, Pause, Play, Rewind, SkipBack, SkipForward, SpeakerHigh, SpeakerSlash, Star, Subtitles, Waveform } from "@phosphor-icons/react";
import { invoke } from "./bridge";
import { Logo } from "./Card.jsx";
import { categoryName, categoryOf } from "./channels";
import { useLogo } from "./logo";
import Menu from "./Menu.jsx";
import { countryName, tr } from "./words";

/** So long the controls stay after the mouse has stopped. */
const REST = 2600;

const two = (n) => String(n).padStart(2, "0");
/** 3725 → "1:02:05" */
const time = (s) => (s >= 3600 ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}` : Math.floor(s / 60)) + ":" + two(Math.floor(s % 60));

/** What is kept of the stream, and where in it the picture is. */
function Timeline({ status }) {
  // Where the hand holds the knob, and where it let it go, until the picture is there.
  const [held, setHeld] = useState(null);
  const { oldest, newest, live, phase } = status;
  const at = held ?? (live ? newest : status.at);
  useEffect(() => {
    if (held !== null && phase === "playing") setHeld(null);
  }, [status.at, phase]);
  const go = () => held !== null && invoke("seek", { second: Math.round(held) });
  return (
    <div className="timeline">
      <span>{live && held === null ? time(newest - oldest) : `−${time(newest - at)}`}</span>
      <input
        type="range"
        min={oldest}
        max={Math.max(newest, oldest + 1)}
        value={at}
        style={{ "--at": `${((at - oldest) / Math.max(1, newest - oldest)) * 100}%` }}
        aria-label={tr("Time")}
        onChange={(e) => setHeld(+e.target.value)}
        onPointerUp={go}
        // The arrows are those of the whole window (App.jsx).
        onKeyDown={(e) => e.preventDefault()}
      />
      <button type="button" className={`pill${live ? " live" : ""}`} disabled={live} onClick={() => invoke("live")}>
        <em />
        {live ? tr("Live") : tr("Back to live")}
      </button>
    </div>
  );
}

/** The picture alone, with controls that come with the mouse. */
export default function Watch({ player, prefs, change, muted, setMuted, full, wide, leave, zap, step, louder, favour }) {
  const { channel, status } = player;
  const logo = useLogo(channel);
  const [awake, setAwake] = useState(true);
  const [menu, setMenu] = useState(false);
  const timer = useRef();
  const wake = () => {
    setAwake(true);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setAwake(false), REST);
  };
  useEffect(() => {
    wake();
    addEventListener("keydown", wake);
    return () => {
      clearTimeout(timer.current);
      removeEventListener("keydown", wake);
    };
  }, [channel.id]);

  const { phase } = status;
  const failed = phase === "failed",
    loads = phase === "opening" || phase === "waiting",
    paused = phase === "paused";
  const show = awake || menu || paused || failed;
  const star = prefs.favourites.includes(channel.id);
  const source = channel.sources[status.source];
  const facts = [
    ...channel.categories.map((k) => categoryName(categoryOf(k))),
    channel.country && countryName(channel.country),
    status.height ? `${status.width} × ${status.height}` : source?.quality,
  ].filter(Boolean);
  const looks = [["fit", tr("Fit")], ["fill", tr("Fill")], ["stretch", tr("Stretch")]];
  const settings = [
    channel.sources.length > 1 && {
      name: tr("Source"),
      icon: <Broadcast size={16} />,
      items: channel.sources.map((s, i) => ({ key: s.url, name: [tr("Source {n}", { n: i + 1 }), /^(SD|HD|UHD)$/.test(s.feed) ? null : s.feed, s.quality].filter(Boolean).join(" · "), on: i === status.source, act: () => player.open(channel, { first: i }) })),
    },
    status.audio.length > 1 && { name: tr("Sound track"), icon: <Waveform size={16} />, items: status.audio.map((t) => ({ key: t.id, name: t.name, on: t.id === status.audio_track, act: () => invoke("audio_track", { id: t.id }) })) },
    { name: tr("Picture"), icon: <FrameCorners size={16} />, items: looks.map(([key, name]) => ({ key, name, on: prefs.shape === key, act: () => change({ shape: key }) })) },
  ].filter(Boolean);
  const off = { key: -1, name: tr("Off"), on: status.subtitle < 0, act: () => invoke("subtitle", { id: -1 }) };
  return (
    <div className={`watch${show ? "" : " asleep"}`} onPointerMove={wake} onDoubleClick={(e) => e.target.closest("button, input, .menu") || wide(!full)} onWheel={(e) => e.target.closest(".menu") || (wake(), louder(e.deltaY < 0 ? 5 : -5))}>
      <button type="button" className="round big back" aria-label={tr("Back")} onClick={leave}>
        <CaretLeft size={20} weight="bold" />
      </button>
      {loads && <CircleNotch className="turn watch-loads" size={42} />}
      {failed && (
        <div className="watch-failed">
          <strong>{tr("The channel does not play.")}</strong>
          <span>{channel.sources.length > 1 ? tr("Tried {n} sources.", { n: channel.sources.length }) : tr("Its only source does not answer.")}</span>
          <div>
            <button type="button" className="main" onClick={() => zap(1)}>
              <SkipForward size={16} weight="fill" /> {tr("Next channel")}
            </button>
            <button type="button" className="second" onClick={() => player.open(channel)}>
              {tr("Try again")}
            </button>
          </div>
        </div>
      )}
      <footer className="controls">
        <div className="controls-about">
          {logo.src && (
            <div className={`hero-logo${logo.pale ? " pale" : ""}`} style={{ "--ground": logo.ground }}>
              <Logo logo={logo} name={channel.name} />
            </div>
          )}
          <div>
            <h1>{channel.name}</h1>
            <p>
              {(failed || loads || !status.rewinds) && (
                <span className="pill">
                  {!loads && !failed && <em />}
                  {failed ? tr("Not on the air") : loads ? tr("Connecting…") : tr("Live")}
                </span>
              )}
              {facts.join(" · ")}
            </p>
          </div>
        </div>
        {status.rewinds && <Timeline status={status} />}
        <div className="controls-buttons">
          <button type="button" className="round" aria-label={tr("Previous channel")} onClick={() => zap(-1)}>
            <SkipBack size={18} weight="fill" />
          </button>
          {status.rewinds && (
            <button type="button" className="round" aria-label={tr("10 seconds back")} disabled={status.at <= status.oldest} onClick={() => step(-10)}>
              <Rewind size={18} weight="fill" />
            </button>
          )}
          <button type="button" className="round big solid" aria-label={paused ? tr("Play") : tr("Pause")} disabled={failed} onClick={() => invoke("pause", { on: !paused })}>
            {paused ? <Play size={20} weight="fill" /> : <Pause size={20} weight="fill" />}
          </button>
          {status.rewinds && (
            <button type="button" className="round" aria-label={tr("10 seconds on")} disabled={status.live} onClick={() => step(10)}>
              <FastForward size={18} weight="fill" />
            </button>
          )}
          <button type="button" className="round" aria-label={tr("Next channel")} onClick={() => zap(1)}>
            <SkipForward size={18} weight="fill" />
          </button>
          <div className="volume">
            <button type="button" className="round" aria-label={muted ? tr("Unmute") : tr("Mute")} onClick={() => setMuted(!muted)}>
              {muted || !prefs.volume ? <SpeakerSlash size={18} weight="fill" /> : <SpeakerHigh size={18} weight="fill" />}
            </button>
            <input
              type="range"
              min="0"
              max="100"
              value={muted ? 0 : prefs.volume}
              style={{ "--at": `${muted ? 0 : prefs.volume}%` }}
              aria-label={tr("Volume")}
              onChange={(e) => (setMuted(false), change({ volume: +e.target.value }))}
              // The arrows change channels and volume everywhere alike.
              onKeyDown={(e) => e.preventDefault()}
            />
          </div>
          <span className="gap" />
          <button type="button" className="round" aria-pressed={star} aria-label={star ? tr("Remove from favourites") : tr("Add to favourites")} onClick={() => favour(channel.id)}>
            <Star size={18} weight={star ? "fill" : "regular"} />
          </button>
          {status.subtitles.length > 0 && (
            <Menu
              icon={<Subtitles size={19} />}
              name={tr("Subtitles")}
              onOpen={setMenu}
              groups={[{ name: tr("Subtitles"), icon: <Subtitles size={16} />, items: [off, ...status.subtitles.map((t) => ({ key: t.id, name: t.name, on: t.id === status.subtitle, act: () => invoke("subtitle", { id: t.id }) }))] }]}
            />
          )}
          <Menu icon={<GearSix size={19} />} name={tr("Settings")} groups={settings} onOpen={setMenu} />
          <button type="button" className="round" aria-label={full ? tr("Leave full screen") : tr("Full screen")} onClick={() => wide(!full)}>
            {full ? <CornersIn size={19} /> : <CornersOut size={19} />}
          </button>
        </div>
      </footer>
    </div>
  );
}
