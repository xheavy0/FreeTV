import React, { useEffect, useState } from "react";
import { win } from "./bridge";
import { clock, tr } from "./words";

/** The strip that moves the window, with the time and Windows' three buttons. */
export default function TopBar({ full }) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 5000);
    return () => clearInterval(timer);
  }, []);
  return (
    <header className="topbar" data-tauri-drag-region>
      <time>{clock(now)}</time>
      {!full && (
        <div className="window-controls">
          <button type="button" aria-label={tr("Minimize")} onClick={() => win("minimize")}>
            <svg viewBox="0 0 10 10"><path d="M0 5.5h10" /></svg>
          </button>
          <button type="button" aria-label={tr("Maximize")} onClick={() => win("toggleMaximize")}>
            <svg viewBox="0 0 10 10"><path d="M.5.5h9v9h-9z" /></svg>
          </button>
          <button type="button" className="close" aria-label={tr("Close")} onClick={() => win("close")}>
            <svg viewBox="0 0 10 10"><path d="m0 0 10 10M10 0 0 10" /></svg>
          </button>
        </div>
      )}
    </header>
  );
}
