# Third-Party Notices & Open Source Credits

**CastPlay** builds upon the following open-source software and libraries. All trademarks and copyrights belong to their respective owners.

---

## External Media Engine (Bundled in Release Installers, Not Committed to Git)

When distributing prebuilt Windows installers (`CastPlay-Setup-*.exe`), the `engine/` directory bundles binaries from the following projects as **separate external processes/libraries**:

| Component | License | Upstream Source |
| :--- | :--- | :--- |
| **UxPlay** (`uxplay.exe`) | **GNU GPL v3.0 or later** | https://github.com/FDH2/UxPlay |
| **GStreamer** (`libgstreamer-1.0-0.dll` & plugins) | **GNU LGPL v2.1+** *(some plugins may be GPL)* | https://gstreamer.freedesktop.org/ |
| **FFmpeg & Codecs** (`avcodec`, `avformat`, `avfilter`, `libx264`, `libx265`, `xvidcore`, `libfaad`) | **LGPL v2.1+ / GPL v2+ / GPL v3+** *(depending on build configuration)* | https://ffmpeg.org/ |

- **UxPlay** is invoked strictly as an external child process (`engine/uxplay.exe`). No UxPlay source code is compiled into `CastPlay.exe`.
- Source code for UxPlay, GStreamer, and FFmpeg can be obtained from their respective upstream repositories listed above.

---

## Application Shell & Backend (Rust / Tauri v2)

| Component | License | Source |
| :--- | :--- | :--- |
| **Tauri v2** (`tauri`, `tauri-plugin-*`) | MIT / Apache-2.0 | https://v2.tauri.app/ |
| **Tokio** (`tokio`, `tokio-util`) | MIT | https://tokio.rs/ |
| **windows-rs** (`windows`) | MIT / Apache-2.0 | https://github.com/microsoft/windows-rs |
| **mdns-sd** | MIT / Apache-2.0 | https://github.com/keepsimple1/mdns-sd |
| **serde** / **serde_json** | MIT / Apache-2.0 | https://serde.rs/ |
| **reqwest** / **futures-util** | MIT / Apache-2.0 | https://github.com/seanmonstar/reqwest |
| **image** / **zip** / **base64** / **chrono** / **uuid** / **winreg** | MIT / Apache-2.0 | https://crates.io/ |

---

## Frontend UI

| Component | License | Source |
| :--- | :--- | :--- |
| **React** / **React DOM** | MIT | https://react.dev/ |
| **Vite** | MIT | https://vite.dev/ |
| **TypeScript** | Apache-2.0 | https://www.typescriptlang.org/ |
| **Lucide Icons** | ISC | https://lucide.dev/ |

---

## Trademarks

- *AirPlay* is a registered trademark of Apple Inc. CastPlay is an independent open-source portfolio project and is not affiliated with, sponsored by, or endorsed by Apple Inc.
