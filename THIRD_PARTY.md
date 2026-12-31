# Third-party parts

| Part | Licence | Where from |
| --- | --- | --- |
| libVLC 3.0.24 and its plugins (`vlc/`) | LGPL-2.1-or-later (`licenses/LGPL-2.1.txt`) | [VideoLAN.LibVLC.Windows](https://www.nuget.org/packages/VideoLAN.LibVLC.Windows/3.0.24), source at [code.videolan.org](https://code.videolan.org/videolan/vlc) |
| Noto Sans Georgian | SIL Open Font License 1.1 (`licenses/OFL-1.1.txt`) | [notofonts/georgian](https://github.com/notofonts/georgian) |
| Phosphor Icons | MIT | [phosphoricons.com](https://phosphoricons.com) |
| Tauri, React, reqwest, tokio and other libraries | MIT or Apache-2.0 | `package.json`, `src-tauri/Cargo.toml` |

libVLC is not changed. The program loads it from the folder `vlc` beside it, so it can be replaced by another build of the same version. "VLC" is a trademark of the VideoLAN organisation; this program is not made or endorsed by it.

The channel lists are loaded when the program runs and are not part of it: iptv-org (public domain), Free-TV/IPTV, Famelack (MIT), kodinerds-iptv, TDTChannels, the line-ups of Pluto TV, Samsung TV Plus and the Roku Channel from i.mjh.nz, and the playlists of smaller free services from apsattv.com. The names and logos of the channels belong to their broadcasters.
