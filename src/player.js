// The player as the page sees it: which channel is on, and what libVLC says.
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, listen } from "./bridge";
import { note } from "./health";

const IDLE = { phase: "idle", source: 0, picture: false, audio: [], subtitles: [], audio_track: -1, subtitle: -1, rewinds: false, oldest: 0, newest: 0, at: 0, live: true };

export function usePlayer() {
  const [channel, setChannel] = useState(null);
  const [status, setStatus] = useState(IDLE);
  const [engine, setEngine] = useState(null);
  const [glance, setGlance] = useState(false);
  const now = useRef({ token: 0, channel: null });

  useEffect(() => {
    invoke("engine").then((e) => e && setEngine(e));
    const off = [
      listen("engine", setEngine),
      listen("player", (s) => {
        // What an earlier channel still says is late.
        if (s.token !== now.current.token) return;
        setStatus(s);
        if (s.phase === "failed") note(now.current.channel.id, "down");
        if (s.phase === "playing") note(now.current.channel.id, "live");
      }),
    ];
    return () => off.forEach((f) => f());
  }, []);

  /** Opens a channel; `first` is the source that is tried first. A `glance` is for behind
      the page: smaller, and nothing of it is kept, until it is watched. */
  const open = useCallback((c, { first = 0, glance = false } = {}) => {
    now.current = { token: now.current.token + 1, channel: c };
    setChannel(c);
    setGlance(glance);
    setStatus({ ...IDLE, phase: "opening", source: first });
    invoke("play", { token: now.current.token, sources: c.sources, first, glance });
  }, []);
  /** Stops the stream while nobody sees it. The channel stays chosen, for `open`. */
  const rest = useCallback(() => {
    now.current.token++;
    setStatus({ ...IDLE, phase: "resting" });
    invoke("stop");
  }, []);
  /** What plays behind the page is watched from now on. */
  const watch = useCallback(() => {
    setGlance(false);
    invoke("watch");
  }, []);
  return { channel, status, engine, glance, open, watch, rest, failed: engine?.Err };
}
