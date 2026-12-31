import React, { memo, useEffect, useRef, useState } from "react";
import { Play, Star } from "@phosphor-icons/react";
import { initials } from "./channels";
import { useLogo } from "./logo";
import { useNear } from "./near";
import { countryName, tr } from "./words";

/** The logo of a channel, or its letters. */
export function Logo({ logo, name }) {
  if (logo.src) return <img src={logo.src} alt="" draggable={false} />;
  return <b>{logo.waits ? "" : initials(name)}</b>;
}

/** One channel. `state`: what is known of it (health.js). */
export default memo(function Card({ channel, state, on, favourite, watch, favour, focus }) {
  const [ref, near] = useNear();
  const logo = useLogo(channel, near);
  const down = state === "down" || state === "geo";
  return (
    <div ref={ref} className={`card${logo.pale ? " pale" : ""}${logo.full ? " full" : ""}${down ? " down" : ""}${on ? " on" : ""}`} style={{ "--ground": logo.ground }}>
      <button type="button" className="card-face" aria-label={channel.name} data-card onClick={() => watch(channel)} onFocus={(e) => e.target.matches(":focus-visible") && focus?.(channel)}>
        <Logo logo={logo} name={channel.name} />
        <span className="card-play">
          <Play size={18} weight="fill" />
        </span>
      </button>
      <button type="button" className="card-star" aria-pressed={favourite} aria-label={favourite ? tr("Remove from favourites") : tr("Add to favourites")} onClick={() => favour(channel.id)}>
        <Star size={14} weight={favourite ? "fill" : "bold"} />
      </button>
      <div className="card-name">
        <span>{channel.name}</span>
        <small>
          {state === "live" && <em />}
          {down ? (state === "geo" ? tr("Not available in your country") : tr("Not on the air")) : channel.country ? countryName(channel.country) : ""}
        </small>
      </div>
    </div>
  );
});

/** The width of an element, for as long as it is there. */
export function useWidth() {
  const ref = useRef(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    if (!ref.current) return;
    const watch = new ResizeObserver(([e]) => setWidth(e.contentRect.width));
    watch.observe(ref.current);
    return () => watch.disconnect();
  }, []);
  return [ref, width];
}
