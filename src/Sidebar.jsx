import React, { useState } from "react";
import { CaretDown, ClockCounterClockwise, GearSix, House, MagnifyingGlass, SidebarSimple, Star, Television } from "@phosphor-icons/react";
import Mark from "./Mark.jsx";
import { count, tr } from "./words";

/** The pane on the left: the places of the app, and every country. */
export default function Sidebar({ countries, place, go, sidebar, setSidebar, settings }) {
  const [open, setOpen] = useState(true);
  if (!sidebar)
    return (
      <button type="button" className="round unfold" aria-label={tr("Show the sidebar")} onClick={() => setSidebar(true)}>
        <SidebarSimple size={18} />
      </button>
    );
  const row = (kind, Icon, name) => (
    <button type="button" className="side-row" aria-current={place.kind === kind || undefined} onClick={() => go({ kind })}>
      <Icon size={20} weight={place.kind === kind ? "fill" : "regular"} />
      <span>{name}</span>
    </button>
  );
  return (
    <nav className="glass sidebar">
      <div className="side-top" data-tauri-drag-region>
        <Mark />
        <strong>Free TV</strong>
        <button type="button" className="icon-button" aria-label={tr("Hide the sidebar")} onClick={() => setSidebar(false)}>
          <SidebarSimple size={18} />
        </button>
      </div>
      <div className="side-list">
        {row("search", MagnifyingGlass, tr("Search"))}
        {row("home", House, tr("Home"))}
        {row("all", Television, tr("All channels"))}
        {row("favourites", Star, tr("Favourites"))}
        {row("recent", ClockCounterClockwise, tr("Recently watched"))}
        {countries.length > 0 && (
          <button type="button" className="side-head" aria-expanded={open} data-open={open || undefined} onClick={() => setOpen(!open)}>
            <span>{tr("Countries")}</span>
            <CaretDown size={13} weight="bold" />
          </button>
        )}
        {open &&
          countries.map(({ value: code, name, n }) => (
            <button key={code} type="button" className="side-row" aria-current={(place.kind === "country" && place.value === code) || undefined} onClick={() => go({ kind: "country", value: code })}>
              <i>{code}</i>
              <span>{name}</span>
              <small>{count(n)}</small>
            </button>
          ))}
      </div>
      <div className="side-foot">
        <button type="button" className="side-row" onClick={settings}>
          <GearSix size={20} />
          <span>{tr("Settings")}</span>
        </button>
      </div>
    </nav>
  );
}
