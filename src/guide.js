// What the channels show now, as the program knows it from the line-ups of the
// free services. Asked again every minute, while the page is there.
import { useEffect, useState } from "react";
import { invoke } from "./bridge";

const MINUTE = 60 * 1000;

/** `{ id: { from, to, title } }`, without the channels of which nothing is known. */
export function useGuide(channels) {
  const [guide, setGuide] = useState({});
  const ids = channels.map((c) => c.id).join("\n");
  useEffect(() => {
    if (!ids) return;
    let there = true;
    const ask = () =>
      invoke("guide", { wishes: channels.map(({ id, name, country, sources }) => ({ id, name, country, urls: sources.map((s) => s.url) })) }).then(
        (now) => there && setGuide(now || {}),
        () => {},
      );
    ask();
    const timer = setInterval(ask, MINUTE);
    return () => {
      there = false;
      clearInterval(timer);
    };
  }, [ids]);
  return guide;
}

/** How much of a programme is over, from 0 to 1, or null where its end is not known. */
export const over = (p, now = Date.now()) => (p.to > p.from ? Math.min(1, Math.max(0, (now / 1000 - p.from) / (p.to - p.from))) : null);
