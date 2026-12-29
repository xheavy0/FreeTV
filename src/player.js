// The player as the page sees it: which channel is on, and what libVLC says.
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, listen } from "./bridge";
import { note } from "./health";

const IDLE = { phase: "idle", source: 0, picture: false, audio: [], subtitles: [], audio_track: -1, subtitle: -1, rewinds: false, oldest: 0, newest: 0, at: 0, live: true };

export function usePlayer() {
  const [channel, setChannel] = useState(null);
  const [status, setStatus] = useState(IDLE);
  const [engine, setEngine] = useState(null);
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

  /** Opens a channel; `first` is the source that is tried first. */
  const open = useCallback((c, first = 0) => {
    now.current = { token: now.current.token + 1, channel: c };
    setChannel(c);
    setStatus({ ...IDLE, phase: "opening", source: first });
    invoke("play", { token: now.current.token, sources: c.sources, first });
  }, []);
  const stop = useCallback(() => {
    now.current = { token: now.current.token + 1, channel: null };
    setChannel(null);
    setStatus(IDLE);
    invoke("stop");
  }, []);
  return { channel, status, engine, open, stop, failed: engine?.Err };
}
