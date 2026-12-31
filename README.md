<div align="center">

<img src="docs/icon.svg" width="104" alt="Free TV logo" />

# Free TV

**The world's free television channels in one Windows app**<br />
Built with Rust and Tauri, played by the engine of VLC

[![Download](https://img.shields.io/badge/Download-Windows%20x64-ffffff?style=flat-square&labelColor=16181d)](https://github.com/xheavy0/FreeTV/releases/latest) ![Channels](https://img.shields.io/badge/Channels-15%2C000%2B-f4f5f7?style=flat-square&labelColor=16181d) ![Countries](https://img.shields.io/badge/Countries-180%2B-f4f5f7?style=flat-square&labelColor=16181d) ![Rust 2024](https://img.shields.io/badge/Rust-2024-f4f5f7?style=flat-square&labelColor=16181d) ![Tauri v2](https://img.shields.io/badge/Tauri-v2-f4f5f7?style=flat-square&labelColor=16181d) ![libVLC](https://img.shields.io/badge/libVLC-3.0.24-f4f5f7?style=flat-square&labelColor=16181d)

![A tour of Free TV](docs/demo.webp)

</div>

---

## What is Free TV?

Open the app, pick a channel, watch. There is no account, no subscription and nothing to set up: the channels come from open, community-kept lists of public streams, and Free TV puts them in one place with a picture behind every page.

## Features

- **15,000+ channels from 180+ countries.** Five open lists and the line-ups of the free services, from Pluto TV, Samsung TV Plus and the Roku Channel to LG Channels, Local Now and Xumo, are merged into one and refreshed every day. A channel that is in several of them is one card with several sources.
- **Pause and rewind live TV.** Go back to the moment you switched the channel on, up to two hours, and jump back to live with one click.
- **Filters that work together.** Choose a country, a category, or both: *Germany + Sports*, *Japan + News*. Press `/` to search.
- **Moves on by itself.** When a source does not answer, the next one is tried. Channels that stay silent are hidden for a day.
- **On now.** Your favourites and what you watched last stand beside the picture, with the programme that is on, where the free services tell it.
- **Live preview.** The chosen channel plays silently behind the page before you open it.
- **Light.** The preview takes a small picture and writes nothing to the disk. It rests when you scroll away, minimize the window or leave the computer.
- **Favourites and recently watched**, sound tracks, subtitles, picture shape and full screen.
- **Your own lists.** Add the address of any M3U playlist in the settings.
- **English and Georgian**, and six hover colours.

## Screenshots

| Watch, pause and rewind | Country and category together |
| :---: | :---: |
| ![Watching a channel, some seconds behind live](docs/watch.png) | ![Sports channels with the list of countries open](docs/filters.png) |
| **Home** | **Settings** |
| ![The home page](docs/home.png) | ![The settings window](docs/settings.png) |

## Install

1. Download `Free.TV_0.1.2_x64-setup.exe` from the [latest release](https://github.com/xheavy0/FreeTV/releases/latest).
2. Run it. It installs for your user only and needs no administrator rights.

The installer is not signed, so Windows SmartScreen may show a warning: choose **More info**, then **Run anyway**. Its SHA-256 is in the release notes, if you want to compare. Windows 10 or 11, 64-bit.

## Keyboard

| Key | Does | Key | Does |
| :---: | --- | :---: | --- |
| `←` `→` | 10 seconds back or on | `Space` | Pause |
| `↑` `↓` | Previous or next channel | `M` | Mute |
| `+` `−` | Volume | `F` | Full screen |
| `/` | Search | `S` | Favourite |
| `Esc` | Back | | |

## Good to know

- **Not every channel plays.** The streams belong to their broadcasters. Some are off the air, and some only work in their own country.
- **Not every station is here.** The iptv-org database knows about 30,000 stations, and only about a third of them has a public stream. If you know the official stream of a missing one, [open an issue](https://github.com/xheavy0/FreeTV/issues) or add it to [`channels.m3u`](src-tauri/channels.m3u).
- **Not every channel can be rewound.** It needs a stream with picture and sound together, which is about five of six. The others play live, without the timeline.
- **Paid television is left out.** Public lists also hold copies of subscription channels that somebody passes on without a right to. Free TV filters them, together with the servers that spread them.
- **Rewinding uses a disk**, up to 4 GB on the one that the app is installed on. It is deleted when you change the channel or close the app. *Settings › Rewinding* takes another disk, or turns it off.

## How it works

```mermaid
flowchart LR
  L[Open channel lists] --> C[Catalogue<br/>merge, filter, cache]
  C --> U[Interface<br/>React in WebView2]
  U -->|play, seek, pause| P[Player]
  S((Live stream)) --> R[Recorder<br/>up to 2 hours]
  R -->|local server| P
  P --> V[libVLC]
  V --> W[Picture under the page]
```

The Rust side takes the live stream itself, keeps it in small files and hands it to libVLC from a server that only this computer can reach. Seeking simply starts from another file. The picture is a native window under a see-through page, so the controls lie right on the video.

## Build it yourself

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 20.11 or later and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for Windows.

```powershell
npm install
npm run desktop   # run it
npm run package   # make the installer, in src-tauri/target/release/bundle/nsis
npm test
```

libVLC is fetched from VideoLAN's official NuGet package on the first run and checked against a pinned SHA-256.

## Thanks to

- The channel lists: [iptv-org](https://github.com/iptv-org/iptv), [Free-TV](https://github.com/Free-TV/IPTV), [Famelack](https://github.com/famelack/famelack-data), [Kodinerds](https://github.com/jnk22/kodinerds-iptv), [TDTChannels](https://www.tdtchannels.com), the line-ups of Pluto TV, Samsung TV Plus and the Roku Channel from [i.mjh.nz](https://github.com/matthuisman/i.mjh.nz), and the playlists of the smaller free services from [apsattv.com](https://www.apsattv.com)
- [VideoLAN](https://www.videolan.org) for libVLC, [Tauri](https://tauri.app), [Phosphor Icons](https://phosphoricons.com) and [Noto Sans Georgian](https://github.com/notofonts/georgian)

## A word on content

Free TV hosts no video. It loads public lists when it runs and plays what the broadcasters put online. Names and logos belong to their owners. If a stream should not be listed, please ask the list it comes from to remove it; Free TV follows within a day. Free TV is not made or endorsed by VideoLAN or by any broadcaster.

## Licence

The code of Free TV is under the [MIT licence](LICENSE). libVLC comes with it under the LGPL; that and everything else is listed in [THIRD_PARTY.md](THIRD_PARTY.md).
