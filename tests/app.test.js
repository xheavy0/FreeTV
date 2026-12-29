// @vitest-environment node
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";

vi.stubGlobal("document", { documentElement: {} });
vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
const { CATEGORIES, homeRows, inCategory, initials, inOrder, inPlace, ownChannels, search } = await import("../src/channels.js");
const { over } = await import("../src/guide.js");
const { look } = await import("../src/logo.js");
const ka = JSON.parse(readFileSync("src/ka.json", "utf8"));

const channel = (id, more = {}) => ({ id, name: id, country: "", categories: [], sources: [{ url: "https://a/" + id }], ...more });
const all = inOrder(
  [
    channel("x", { name: "Télé Sport", country: "FR", categories: ["sports"] }),
    channel("g", { name: "Rustavi 2", country: "GE", categories: ["news"] }),
    channel("w", { name: "Her", categories: ["woman"], also: ["Rustavi Zwei"] }),
  ],
  "GE",
);
const byId = new Map(all.map((c) => [c.id, c]));

describe("the words", () => {
  it("are all there in Georgian, with the same places for values", () => {
    const used = new Set(Object.values(CATEGORIES));
    for (const file of readdirSync("src").filter((f) => /\.jsx?$/.test(f))) for (const [, text] of readFileSync("src/" + file, "utf8").matchAll(/\btr\(\s*"([^"]+)"/g)) used.add(text);
    for (const [, text] of readFileSync("src/prefs.js", "utf8").matchAll(/: \["(\w+)", "#/g)) used.add(text);
    expect([...used].filter((t) => !ka[t])).toEqual([]);
    expect(Object.keys(ka).filter((t) => !used.has(t))).toEqual([]);
    const places = (t) => (t.match(/\{\w+\}/g) || []).sort().join();
    for (const [en, said] of Object.entries(ka)) expect(places(said), en).toBe(places(en));
  });
});

describe("the channels", () => {
  it("of the user's country stand first", () => expect(all[0].id).toBe("g"));
  it("are found by name, without accents and spaces, then by what they are", () => {
    const ids = (q) => search(all, q).map((c) => c.id);
    expect(ids("rustavi2")).toEqual(["g"]);
    expect(ids("rustavi")).toEqual(["g", "w"]);
    expect(ids("tele")).toEqual(["x"]);
    expect(ids("France sports")).toEqual(["x"]);
    expect(ids("nothing")).toEqual([]);
  });
  it("are filtered by place and category together", () => {
    const here = inPlace(all, byId, { kind: "country", value: "GE" }, {});
    expect(inCategory(here, "news").map((c) => c.id)).toEqual(["g"]);
    expect(inCategory(here, "sports")).toEqual([]);
    expect(inCategory(all, "women").map((c) => c.id)).toEqual(["w"]);
  });
  it("fill the rows of the home page, without empty ones and silent ones", () => {
    const rows = homeRows(all, byId, { recent: ["gone", "x"], favourites: [], country: "GE" }, (c) => c.id !== "g");
    expect(rows.map((r) => r.list.map((c) => c.id))).toEqual([["x"], ["x"]]);
  });
  it("of the user stand beside the picture: favourites, then watched, then the country's", () => {
    const ids = (prefs, lives = () => true, n) => ownChannels(all, byId, { recent: [], favourites: [], country: "GE", ...prefs }, lives, n).map((c) => c.id);
    expect(ids({ favourites: ["w"], recent: ["x", "w", "gone"] })).toEqual(["w", "x", "g"]);
    expect(ids({ favourites: ["w"], recent: ["x"] }, (c) => c.id !== "w", 1)).toEqual(["x"]);
  });
  it("show how much of a programme is over", () => {
    expect(over({ from: 100, to: 200 }, 150000)).toBe(0.5);
    expect(over({ from: 100, to: 0 }, 150000)).toBe(null);
  });
  it("have letters where they have no logo", () => {
    expect(initials("Al Jazeera")).toBe("AJ");
    expect(initials("(24)")).toBe("24");
    expect(initials("")).toBe("");
  });
});

describe("the card of a logo", () => {
  const picture = (paint) => {
    const data = new Uint8ClampedArray(10 * 10 * 4);
    for (let i = 0; i < 100; i++) data.set(paint(i % 10, Math.floor(i / 10)), i * 4);
    return look(data, 10, 10);
  };
  const inside = (x, y) => x > 2 && x < 7 && y > 2 && y < 7;
  it("is pale under a black logo and dark under a white one", () => {
    expect(picture((x, y) => (inside(x, y) ? [0, 0, 0, 255] : [0, 0, 0, 0])).pale).toBe(true);
    expect(picture((x, y) => (inside(x, y) ? [255, 255, 255, 255] : [0, 0, 0, 0])).pale).toBe(false);
  });
  it("takes over the ground that a logo brings", () => expect(picture((x, y) => (inside(x, y) ? [255, 255, 255, 255] : [200, 0, 0, 255])).ground).toBe("rgb(200 0 0)"));
  it("is none for an empty picture", () => expect(picture(() => [0, 0, 0, 0])).toBe(null));
});
