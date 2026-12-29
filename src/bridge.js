// The way to the program behind the page. In a browser (`npm run dev`) there is
// none, and a small made-up one answers instead, to work on the look.
import { invoke as call, convertFileSrc } from "@tauri-apps/api/core";
import { listen as hear } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

export const inApp = "__TAURI_INTERNALS__" in window;
const demo = inApp ? null : import.meta.env.DEV ? import("./demo.js") : null;

export const invoke = async (name, args) => (inApp ? call(name, args) : (await demo)?.invoke(name, args));

/** Hears an event until the function that it returns is called. */
export function listen(name, then) {
  const off = inApp ? hear(name, (e) => then(e.payload)) : demo?.then((d) => d.listen(name, then));
  return () => void off?.then((f) => f());
}

/** The window: "minimize", "toggleMaximize", "close". */
export const win = (action, ...args) => (inApp ? getCurrentWindow()[action](...args) : Promise.resolve());

export const logoAddress = (url) => (inApp ? convertFileSrc(url, "logo") : url);
