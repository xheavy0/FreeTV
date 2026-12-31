import React, { useEffect, useRef, useState } from "react";
import { ArrowsClockwise, ClockCounterClockwise, EyeSlash, FilmStrip, GearSix, HandPointing, ListPlus, MapPin, MonitorPlay, Playlist, Translate, X } from "@phosphor-icons/react";
import { invoke } from "./bridge";
import { HOVERS } from "./prefs";
import Select from "./Select.jsx";
import { count, LANGUAGES, tr } from "./words";

const Row = ({ icon: Icon, name, about, children }) => (
  <div className="pref">
    <Icon size={20} />
    <div>
      <span>{name}</span>
      {about && <small>{about}</small>}
    </div>
    {children}
  </div>
);
const Switch = ({ on, set, name }) => (
  <button type="button" role="switch" className="switch" aria-checked={on} aria-label={name} onClick={() => set(!on)}>
    <i />
  </button>
);

export default function Settings({ prefs, change, list, countries, engine, unkept, close }) {
  const ref = useRef(null);
  const [url, setUrl] = useState("");
  const [disks, setDisks] = useState([]);
  useEffect(() => ref.current.showModal(), []);
  useEffect(() => void invoke("disks").then((d) => setDisks(d || [])), []);
  const add = (e) => {
    e.preventDefault();
    const at = url.trim();
    if (!/^https?:\/\/\S+$/.test(at) || prefs.playlists.includes(at)) return;
    change((p) => ({ playlists: [...p.playlists, at] }));
    setUrl("");
  };
  const about = (at) => {
    const l = list.own[at];
    return { loading: tr("Loads…"), failed: tr("This list did not load."), empty: tr("There are no channels in this list."), ready: tr("{n} channels", { n: count(l?.channels.length || 0) }) }[l?.state || "loading"];
  };
  return (
    <dialog ref={ref} className="glass" onClose={close} onPointerDown={(e) => e.target === ref.current && ref.current.close()}>
      <div className="window">
        <header>
          <GearSix size={20} />
          <h2>{tr("Settings")}</h2>
          <button type="button" className="icon-button" aria-label={tr("Close")} onClick={() => ref.current.close()}>
            <X size={15} />
          </button>
        </header>
        <div className="window-body">
          <Row icon={Translate} name={tr("Language")}>
            <div className="seg">
              {Object.entries(LANGUAGES).map(([code, name]) => (
                <button key={code} type="button" aria-pressed={prefs.language === code} onClick={() => change({ language: code })}>
                  {name}
                </button>
              ))}
            </div>
          </Row>
          <Row icon={MapPin} name={tr("Your country")} about={tr("Its channels stand first.")}>
            <Select value={prefs.country} options={countries} label={tr("Your country")} find={tr("Find a country")} onChange={(country) => change({ country })} />
          </Row>
          <Row icon={HandPointing} name={tr("Hover colour")}>
            <div className="hovers">
              {Object.entries(HOVERS).map(([key, [name, colour]]) => (
                <button key={key} type="button" aria-pressed={prefs.hover === key} aria-label={tr(name)} style={{ "--dot": colour }} onClick={() => change({ hover: key })} />
              ))}
            </div>
          </Row>
          <Row icon={MonitorPlay} name={tr("Live picture on the home page")} about={tr("The chosen channel plays behind the cards without sound.")}>
            <Switch on={prefs.preview} set={(preview) => change({ preview })} name={tr("Live picture on the home page")} />
          </Row>
          <Row icon={EyeSlash} name={tr("Hide channels that do not answer")} about={tr("They are asked again after a day.")}>
            <Switch on={prefs.hide} set={(hide) => change({ hide })} name={tr("Hide channels that do not answer")} />
          </Row>
          <Row icon={ClockCounterClockwise} name={tr("Rewinding")} about={unkept ? tr("This disk cannot be written to, so nothing is kept.") : prefs.rewind === "off" ? tr("Live TV plays without a timeline, and nothing is written to a disk.") : tr("The channel that plays is kept there, up to 4 GB, and deleted when you leave it.")}>
            <Select
              value={prefs.rewind || disks.find((d) => d.own)?.letter || ""}
              options={[...disks.map((d) => ({ value: d.letter, name: tr("{disk}: · {n} GB free", { disk: d.letter, n: count(Math.floor(d.free / 2 ** 30)) }) })), { value: "off", name: tr("Off") }]}
              label={tr("Rewinding")}
              onChange={(rewind) => change({ rewind })}
            />
          </Row>
          <h3>{tr("Your playlists")}</h3>
          {prefs.playlists.map((at) => (
            <Row key={at} icon={Playlist} name={at} about={about(at)}>
              {list.own[at]?.state === "failed" && (
                <button type="button" className="second" onClick={() => list.again(at)}>
                  {tr("Try again")}
                </button>
              )}
              <button type="button" className="second" onClick={() => change((p) => ({ playlists: p.playlists.filter((x) => x !== at) }))}>
                {tr("Remove")}
              </button>
            </Row>
          ))}
          <form className="pref add" onSubmit={add}>
            <ListPlus size={20} />
            <input value={url} placeholder={tr("Address of an M3U playlist")} aria-label={tr("Address of an M3U playlist")} spellCheck={false} onChange={(e) => setUrl(e.target.value)} />
            <button type="submit" className="second">
              {tr("Add")}
            </button>
          </form>
          <Row icon={ArrowsClockwise} name={tr("List of channels")} about={list.fetched ? tr("From {date}: iptv-org, Free-TV, Famelack, Kodinerds, TDTChannels, Pluto TV, Samsung TV Plus, Roku, LG Channels, Local Now, Xumo and others", { date: new Date(list.fetched * 1000).toLocaleString("en-GB", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" }) }) : null}>
            <button type="button" className="second" disabled={list.busy} onClick={list.renew}>
              {list.busy ? tr("Loads…") : tr("Renew")}
            </button>
          </Row>
          <Row icon={FilmStrip} name={tr("Player")} about={engine ? (engine.Ok ? `libVLC ${engine.Ok}` : engine.Err) : tr("Loads…")} />
        </div>
      </div>
    </dialog>
  );
}
