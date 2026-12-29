// What the user chose, kept by the window from one start to the next.
import { useCallback, useState } from "react";
import { suggested } from "./words";

const KEY = "freetv.prefs";
const first = () => ({
  language: suggested(),
  country: Intl.DateTimeFormat().resolvedOptions().timeZone === "Asia/Tbilisi" || suggested() === "ka" ? "GE" : navigator.language.split("-")[1]?.toUpperCase() || "US",
  hover: "gray",
  preview: true,
  hide: true,
  volume: 80,
  shape: "fit",
  // The letter of a disk, "off", or "" for the usual one (src-tauri/src/disks.rs).
  rewind: "",
  favourites: [],
  recent: [],
  playlists: [],
});

export function read() {
  try {
    return { ...first(), ...JSON.parse(localStorage.getItem(KEY)) };
  } catch {
    return first();
  }
}

export function usePrefs() {
  const [prefs, set] = useState(read);
  /** Takes some new values, or a function that makes them of the old ones. */
  const change = useCallback((next) => {
    set((old) => {
      const now = { ...old, ...(typeof next === "function" ? next(old) : next) };
      localStorage.setItem(KEY, JSON.stringify(now));
      return now;
    });
  }, []);
  return [prefs, change];
}

/** Threadbot's hover colours; gray is the usual one. */
export const HOVERS = { gray: ["Gray", "#969696"], blue: ["Blue", "#529bfa"], violet: ["Violet", "#a979f7"], mint: ["Mint", "#18b292"], coral: ["Coral", "#f98463"], rose: ["Rose", "#eb5e92"] };
