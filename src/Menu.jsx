import React, { useEffect, useRef, useState } from "react";
import { Check } from "@phosphor-icons/react";

/** A button of the player that opens a list to choose from, upwards.
 *  `groups`: `[{ name, items: [{ key, name, on, act }] }]`. */
export default function Menu({ icon, name, groups, onOpen }) {
  const [open, setOpen] = useState(false);
  const ref = useRef(null);
  useEffect(() => {
    onOpen?.(open);
    if (!open) return;
    const close = (e) => (e.type === "keydown" ? e.key === "Escape" : !ref.current?.contains(e.target)) && setOpen(false);
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);
  return (
    <div className="menu-root" ref={ref}>
      <button type="button" className="round" aria-label={name} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        {icon}
      </button>
      {open && (
        <div className="glass menu" role="menu">
          {groups.map((g) => (
            <React.Fragment key={g.name}>
              <h3>
                {g.icon}
                {g.name}
              </h3>
              {g.items.map((i) => (
                <button key={i.key} type="button" role="menuitemradio" className="side-row" aria-checked={i.on} aria-current={i.on || undefined} onClick={() => (i.act(), setOpen(false))}>
                  <span>{i.name}</span>
                  {i.on && <Check size={14} weight="bold" />}
                </button>
              ))}
            </React.Fragment>
          ))}
        </div>
      )}
    </div>
  );
}
