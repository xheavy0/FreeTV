// Stands in for the program while the page is worked on in a browser (`npm run
// dev`): no video, but every state of the player. The channels are those of
// `dev/channels.json`, when that file is there. It is not a part of the build.
const heard = {};
let token = 0,
  timer;
const say = (s) => heard.player?.({ token, source: 0, picture: false, width: 0, height: 0, audio: [], audio_track: -1, subtitles: [], subtitle: -1, ...s });
const tracks = { rewinds: true, oldest: 0, newest: 754, at: 512, live: false, audio: [{ id: 1, name: "ქართული" }, { id: 2, name: "English" }], audio_track: 1, subtitles: [{ id: 5, name: "English" }], subtitle: -1 };

export const listen = async (name, then) => ((heard[name] = then), () => delete heard[name]);
export async function invoke(name, args) {
  switch (name) {
    case "engine":
      return { Ok: "3.0 (demo)" };
    case "channels":
      return { stale: false, fetched: Date.now() / 1000, channels: await fetch("/dev/channels.json").then((r) => (r.ok ? r.json() : [])) };
    case "check":
      await new Promise((f) => setTimeout(f, 300 + Math.random() * 900));
      return args.source.url.length % 5 ? "live" : "down";
    case "guide": {
      const now = Math.floor(Date.now() / 1000);
      return Object.fromEntries(args.wishes.filter((w, i) => i % 3 !== 1).map((w, i) => [w.id, { from: now - 600 * (i + 1), to: now + 2400, title: "A programme with a name" }]));
    }
    case "disks":
      return [{ letter: "C", free: 70e9, own: true }, { letter: "D", free: 812e9, own: false }];
    case "playlist":
      throw new Error("no program");
    case "play":
      token = args.token;
      clearTimeout(timer);
      say({ phase: "opening" });
      timer = setTimeout(() => say({ phase: "playing", width: 1920, height: 1080, ...tracks }), 1200);
      return;
    case "pause":
      return say({ phase: args.on ? "paused" : "playing", width: 1920, height: 1080, ...tracks });
  }
}
