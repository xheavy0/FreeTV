// The logo of a channel, and the colours of the card that it stands on. Logos
// are drawn for white paper as often as for a black screen; the card follows.
import { useEffect, useState } from "react";
import { logoAddress } from "./bridge";

const SIZE = 44;
/** The longest side of a logo on the page. Some come with eight thousand dots. */
const MOST = Math.round(320 * Math.min(2, globalThis.devicePixelRatio || 1));
const looks = new Map();

const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
const css = (c) => `rgb(${c.join(" ")})`;
const light = ([r, g, b]) => (0.299 * r + 0.587 * g + 0.114 * b) / 255;
const strong = (c) => Math.max(...c) - Math.min(...c);
const mean = (list) => (list.length ? [0, 1, 2].map((i) => Math.round(list.reduce((s, c) => s + c[i], 0) / list.length)) : null);

/** The card of a picture by its pixels (RGBA, `w` × `h`). */
export function look(data, w, h) {
  const seen = [],
    edge = [];
  let edges = 0;
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      const c = [data[i], data[i + 1], data[i + 2]];
      const rim = x === 0 || y === 0 || x === w - 1 || y === h - 1;
      if (rim) edges++;
      if (data[i + 3] < 200) continue;
      seen.push(c);
      if (rim) edge.push(c);
    }
  if (!seen.length) return null;
  // The colour that says most: the strong ones count, white and black hardly.
  const vivid = seen.filter((c) => strong(c) > 60);
  const tint = vivid.length > seen.length * 0.04 ? mean(vivid) : null;
  if (edge.length > edges * 0.92) {
    // It brings its own ground: the card takes it over, edge to edge.
    const ground = mean(edge);
    const calm = edge.filter((c) => Math.abs(light(c) - light(ground)) < 0.12).length > edge.length * 0.85;
    return { ground: css(ground), tint: css(tint || ground), pale: light(ground) > 0.6, full: !calm };
  }
  const dark = seen.filter((c) => light(c) < 0.3).length / seen.length;
  if (dark > 0.35) {
    const paper = mix([244, 244, 245], tint || [244, 244, 245], 0.08);
    return { ground: `linear-gradient(160deg, ${css(paper)}, ${css(mix(paper, [0, 0, 0], 0.12))})`, tint: css(tint || [120, 122, 128]), pale: true };
  }
  const base = tint || [92, 95, 102];
  return { ground: `linear-gradient(160deg, ${css(mix(base, [20, 21, 23], 0.62))}, ${css(mix(base, [14, 14, 15], 0.86))})`, tint: css(base), pale: false };
}

/** A colour of its own for a name without a picture. */
export function ownLook(name) {
  let hash = 7;
  for (const c of name) hash = (hash * 31 + c.codePointAt(0)) >>> 0;
  const hue = hash % 360;
  return { ground: `linear-gradient(160deg, hsl(${hue} 26% 27%), hsl(${hue} 24% 13%))`, tint: `hsl(${hue} 34% 42%)`, pale: false };
}

/** The picture on a canvas, no longer than `most`. */
function drawn(img, most) {
  const [w, h] = [img.naturalWidth || img.width || SIZE, img.naturalHeight || img.height || SIZE];
  const scale = most / Math.max(w, h);
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(w * scale));
  canvas.height = Math.max(1, Math.round(h * scale));
  // In plain memory: hundreds of these would stay on the graphics card for a while.
  const to = canvas.getContext("2d", { willReadFrequently: true });
  to.imageSmoothingQuality = "high";
  to.drawImage(img, 0, 0, canvas.width, canvas.height);
  return canvas;
}

async function made(url) {
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.src = logoAddress(url);
  try {
    // Beside the page's own work, which does not wait for it.
    await img.decode();
  } catch {
    return null;
  }
  try {
    // The large ones are let go: only a small copy stays in the memory.
    const large = Math.max(img.naturalWidth, img.naturalHeight) > MOST;
    const from = large ? drawn(img, MOST) : img;
    const small = drawn(from, SIZE);
    const colours = look(small.getContext("2d").getImageData(0, 0, small.width, small.height).data, small.width, small.height) || {};
    const copy = large && (await new Promise((done) => from.toBlob(done, "image/webp", 0.92)));
    if (large) from.width = 0;
    return { src: copy ? URL.createObjectURL(copy) : img.src, ...colours };
  } catch {
    return { src: img.src };
  }
}

function load(url) {
  if (!looks.has(url)) looks.set(url, made(url));
  return looks.get(url);
}

/** `{ src, ground, tint, pale, full }`; without `src` the card shows letters. It is
    fetched when it is `near` the window. */
export function useLogo(channel, near = true) {
  const [got, set] = useState(null);
  const url = channel?.logo;
  useEffect(() => {
    if (!url || !near) return;
    let on = true;
    load(url).then((l) => on && set({ url, l }));
    return () => (on = false);
  }, [url, near]);
  const l = got?.url === url ? got?.l : null;
  return { ...ownLook(channel?.name || ""), ...l, waits: Boolean(url) && got?.url !== url };
}
