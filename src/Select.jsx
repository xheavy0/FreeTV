import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { CaretDown, Check, MagnifyingGlass } from "@phosphor-icons/react";
import { plain } from "./channels";
import { tr } from "./words";

const ROOM = 12;

/** A list to choose one of, in the look of the pane on the left.
 *  `options`: `[{ value, name, mark }]`; `find` is the hint of its search field. */
export default function Select({ value, options, onChange, label, find }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const button = useRef(null),
    list = useRef(null);
  const now = options.find((o) => o.value === value);
  const shown = query ? options.filter((o) => plain(`${o.name} ${o.mark || ""}`).includes(plain(query))) : options;

  // In the top layer: neither the window's edge nor its scrolling cuts it.
  useLayoutEffect(() => {
    if (!open) return;
    const el = list.current;
    el.showPopover();
    const r = button.current.getBoundingClientRect();
    const below = innerHeight - r.bottom - ROOM * 2,
      above = r.top - ROOM * 2;
    const down = below > 260 || below > above;
    el.style.maxHeight = `${Math.min(400, down ? below : above)}px`;
    el.style.left = `${Math.max(ROOM, r.right - el.offsetWidth)}px`;
    // It stays at its button when the search makes it shorter.
    if (down) el.style.top = `${r.bottom + 8}px`;
    else el.style.bottom = `${innerHeight - r.top + 8}px`;
    el.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "center" });
    el.querySelector("input, [aria-selected=true]")?.focus({ preventScroll: true });
  }, [open]);
  const close = () => {
    setOpen(false);
    setQuery("");
  };
  useEffect(() => {
    if (!open) return;
    const away = (e) => !list.current?.contains(e.target) && !button.current?.contains(e.target) && close();
    document.addEventListener("pointerdown", away, true);
    addEventListener("resize", close);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      removeEventListener("resize", close);
    };
  }, [open]);
  const take = (v) => {
    onChange(v);
    close();
    button.current.focus({ preventScroll: true });
  };
  const keys = (e) => {
    if (e.key === "Escape") {
      // The window behind it stays.
      e.preventDefault();
      e.stopPropagation();
      close();
      return button.current.focus({ preventScroll: true });
    }
    if (e.key === "Enter" && e.target.matches("input") && shown[0]) return e.preventDefault(), take(shown[0].value);
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const all = [...list.current.querySelectorAll("[role=option]")];
    const at = all.indexOf(document.activeElement);
    all[Math.max(0, Math.min(all.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))]?.focus({ focusVisible: true });
  };
  return (
    <>
      <button ref={button} type="button" className="select" aria-label={label} aria-haspopup="listbox" aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}>
        {now?.mark && <i className="mark-code">{now.mark}</i>}
        <span>{now?.name || value}</span>
        <CaretDown size={12} weight="bold" />
      </button>
      {open && (
        <div ref={list} popover="manual" className="glass select-list" onKeyDown={keys}>
          {find && (
            <label className="find">
              <MagnifyingGlass size={16} />
              <input value={query} placeholder={find} spellCheck={false} onChange={(e) => setQuery(e.target.value)} />
            </label>
          )}
          <div role="listbox" aria-label={label}>
            {shown.map((o) => (
              <button key={o.value} type="button" role="option" className="side-row" aria-selected={o.value === value} aria-current={o.value === value || undefined} onClick={() => take(o.value)}>
                {o.mark && <i>{o.mark}</i>}
                <span>{o.name}</span>
                {o.value === value && <Check size={14} weight="bold" />}
              </button>
            ))}
            {!shown.length && <p>{tr("Nothing found")}</p>}
          </div>
        </div>
      )}
    </>
  );
}
