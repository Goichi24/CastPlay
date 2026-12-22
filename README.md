# CastPlay

**Wireless Screen Mirroring for Windows 11** — AirPlay-compatible receiver powered by **Rust + Tauri v2 + React** and an external **UxPlay + GStreamer D3D11** media engine.

> Created by **By.Goichi24** as a portfolio project demonstrating desktop systems engineering, native Win32/DWM integration, mDNS networking, and cross-framework migration (from **.NET 9 / WPF** to **Rust / Tauri v2**).

---

## Highlights (v1.5.0)

- **Rust + Tauri v2 + Tokio Async Backend** — Non-blocking architecture using `Mutex`, debounce, `CancellationToken`, and **Windows Job Objects** to guarantee zero lingering `uxplay.exe` processes.
- **Unified Morphing Liquid Glass Window** — Real Windows 11 Acrylic translucency with a continuous 4-level opacity slider, native rounded corners, and clear `ON / OFF` status badge.
- **Adapter-Bound Rust mDNS** — Explicitly select your network interface (`LAN` / `Wi-Fi` / `VPN` such as Radmin VPN) so AirPlay discovery binds to the right adapter.
- **GPU-Accelerated Media Engine** — External **UxPlay + GStreamer D3D11** pipeline supporting hardware H.264 / H.265 decoding, **Zero-CPU MP4 recording**, and **Auto-Crop screenshot capture**.
- **System Tray Quick Control & Volume Mixer Branding** — Compact Liquid Glass tray flyout and native Windows audio session branding.
- **Bilingual UI (ไทย / English)** — Automatic Windows locale detection, 4-digit Access PIN, built-in How-to-Use guide, and seamless `settings.json` migration from `v1.4.1`.
- **Dramatic Size Reduction** — Installer size dropped from **~142 MB** (`.NET 9 / WPF`) to **~55 MB** (`Rust + Tauri v2`).

---

## Evolution & Version History

See [CHANGELOG.md](CHANGELOG.md) for the full timeline from `v1.0.0` to `v1.5.0`.

| Version | Stack | Installer Size | Git Tag |
| :--- | :--- | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | `v1.0.0` |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF | ~142 MB | `v1.1.0` – `v1.1.3` |
| **v1.2.0 – v1.2.1** | .NET 9 / WPF (rebranded to **CastPlay**) | ~142–143 MB | Binary archive |
| **v1.3.0 – v1.4.0** | .NET 9 / WPF | ~119 MB | Binary archive |
| **v1.4.1** | .NET 9 / WPF (final legacy snapshot) | ~119 MB | `v1.4.1` |
| **v1.5.0** | **Rust + Tauri v2 + React + TypeScript** | **~55 MB** | `v1.5.0` |

---

## Tech Stack

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell & Backend** | Rust, Tauri v2, Tokio, `windows-rs` (Win32 / DWM / Job Objects / WASAPI2), `mdns-sd`, `serde`, `reqwest`, `image` |
| **Frontend UI** | React 18, TypeScript, Vite, Lucide Icons, Custom Liquid Glass CSS |
| **Media Engine (External)** | [UxPlay](https://github.com/FDH2/UxPlay) + [GStreamer](https://gstreamer.freedesktop.org/) (Direct3D 11 & WASAPI2) |
| **Packaging** | Inno Setup (`installer/AirPlayReceiver.iss`) |

---

## Architecture Overview

```text
CastPlay.exe (Tauri v2 / Rust / React)
 ├── UI Windows (index.html, tray.html)     ── React 18 + Liquid Glass
 ├── Coordinator & Async Commands           ── Tokio + CancellationToken
 ├── Rust mDNS Broadcaster (mdns-sd)        ── Adapter-selectable (LAN/Wi-Fi/VPN)
 ├── Win32 Integration (windows-rs)         ── DWM Acrylic, Job Objects, Audio Branding
 └── External Engine Process (engine/)      ── uxplay.exe + GStreamer D3D11
```

Running `uxplay.exe` as an external child process managed by a Windows Job Object cleanly separates the **CastPlay** shell from the **GPL-3.0** media engine and ensures automatic cleanup when the app exits.

---

## Download & SmartScreen Note

Prebuilt Windows installers (`CastPlay-Setup-v1.5.0.exe`) can be uploaded to **GitHub Releases**.

> **Note about Windows SmartScreen:** Because this is a student portfolio project and the installer is **not yet signed with a paid Code Signing Certificate**, Windows Defender SmartScreen may display *"Windows protected your PC"*. To run it:
> 1. Click **More info**
> 2. Click **Run anyway**

---

## Building from Source

### Prerequisites
- Node.js (LTS) & npm
- Rust toolchain (`rustup`, MSVC build tools)
- WebView2 Runtime (preinstalled on Windows 11)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (optional, for building the installer)
- External media engine placed in `publish/win-x64/engine/` (`uxplay.exe` + GStreamer DLLs) — **not committed to git** due to binary size.

### Commands
```bash
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Build production executable
npm run tauri build
```

---

## License & Open Source Credits

- This repository is distributed under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE).
- Full attribution and licenses for third-party projects (**UxPlay**, **GStreamer**, **FFmpeg**, **Tauri v2**, **React**, and Rust crates) are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- *AirPlay is a trademark of Apple Inc. CastPlay is an independent, non-commercial portfolio project and is not affiliated with or endorsed by Apple Inc.*
