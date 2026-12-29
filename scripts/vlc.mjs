// Fetches libVLC, the engine of the player, into src-tauri/vlc. It is VideoLAN's
// own NuGet package, pinned by version and checksum. Only the plugins that a TV
// stream can need are taken: no file access, no recording, no scripts.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const VERSION = "3.0.24";
const SHA256 = "3da3f37ee2b2b10e5c788d830a3b513658c36521ea1b0f966ed86eb69f41ef3c";
const PLUGINS = {
  access: "access_mms access_srt http https live555 rtp sdp tcp udp",
  audio_filter: "audio_format gain remap scaletempo simple_channel_mixer speex_resampler trivial_channel_mixer ugly_resampler",
  audio_mixer: "float_mixer integer_mixer",
  audio_output: "adummy directsound mmdevice wasapi",
  codec: "adpcm araw avcodec cc d3d11va dav1d ddummy dvbsub dxva2 flac g711 libass lpcm mpg123 opus rawvideo scte18 scte27 spdif spudec subsdec substx3g textst ttml vorbis vpx webvtt zvbi",
  d3d11: "direct3d11_filters",
  d3d9: "direct3d9_filters",
  demux: "adaptive asf avi es flacsys h26x mkv mp4 mpgv noseek ogg playlist ps ts",
  keystore: "memory_keystore",
  misc: "gnutls xml",
  packetizer:
    "packetizer_av1 packetizer_copy packetizer_dirac packetizer_dts packetizer_flac packetizer_h264 packetizer_hevc packetizer_mlp packetizer_mpeg4audio packetizer_mpeg4video packetizer_mpegaudio packetizer_mpegvideo packetizer_vc1",
  stream_filter: "cache_block cache_read inflate prefetch skiptags",
  text_renderer: "freetype tdummy",
  video_chroma:
    "chain grey_yuv i420_10_p010 i420_nv12 i420_rgb i420_rgb_mmx i420_rgb_sse2 i420_yuy2 i420_yuy2_mmx i420_yuy2_sse2 i422_i420 i422_yuy2 i422_yuy2_mmx i422_yuy2_sse2 rv32 swscale yuvp yuy2_i420 yuy2_i422",
  video_filter: "blend deinterlace scale",
  video_output: "direct3d11 direct3d9 drawable vdummy wingdi winhibit",
};

const root = join(import.meta.dirname, "..");
const out = join(root, "src-tauri", "vlc");
const stamp = join(out, "version.txt");
const wanted = `${VERSION} ${createHash("sha256").update(JSON.stringify(PLUGINS)).digest("hex").slice(0, 12)}`;
if (existsSync(stamp) && readFileSync(stamp, "utf8") === wanted) process.exit(0);

const work = mkdtempSync(join(tmpdir(), "freetv-vlc-"));
try {
  let pack = process.argv[2] && readFileSync(process.argv[2]);
  if (!pack) {
    console.log(`Downloading libVLC ${VERSION} from nuget.org (145 MB)…`);
    const answer = await fetch(`https://api.nuget.org/v3-flatcontainer/videolan.libvlc.windows/${VERSION}/videolan.libvlc.windows.${VERSION}.nupkg`);
    if (!answer.ok) throw new Error(`nuget.org answered ${answer.status}`);
    pack = Buffer.from(await answer.arrayBuffer());
  }
  const sum = createHash("sha256").update(pack).digest("hex");
  if (sum !== SHA256) throw new Error(`The package is not the expected one: ${sum}`);
  writeFileSync(join(work, "vlc.zip"), pack);
  // Windows' own tar reads zip files; one in the PATH of Git Bash may not.
  execFileSync(join(process.env.SystemRoot, "System32", "tar.exe"), ["-xf", "vlc.zip", "build/x64"], { cwd: work });
  const from = join(work, "build", "x64");
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  for (const dll of ["libvlc.dll", "libvlccore.dll"]) cpSync(join(from, dll), join(out, dll));
  for (const [folder, names] of Object.entries(PLUGINS))
    for (const name of names.split(" ")) cpSync(join(from, "plugins", folder, `lib${name}_plugin.dll`), join(out, "plugins", folder, `lib${name}_plugin.dll`));
  writeFileSync(stamp, wanted);
  console.log(`libVLC ${VERSION} is in src-tauri/vlc`);
} finally {
  rmSync(work, { recursive: true, force: true });
}
