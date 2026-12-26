<div align="center">

<a href="https://github.com/Goichi24/CastPlay/releases/latest/download/CastPlaySetup.exe">
  <img src="docs/hero-glass.svg" alt="CastPlay v1.6.3 — iOS 26 Liquid Glass Engine" width="100%" />
</a>

<br/><br/>

<b>🇺🇸 English</b> &nbsp;&nbsp;·&nbsp;&nbsp; <a href="README.th.md">🇹🇭 ภาษาไทย</a>

<br/><br/>

<a href="https://github.com/Goichi24/CastPlay/releases/latest/download/CastPlaySetup.exe">
  <img src="https://img.shields.io/badge/Download-CastPlay-059669?style=for-the-badge&logo=windows11&logoColor=white" alt="Download CastPlay" />
</a>
&nbsp;
<a href="#architecture">
  <img src="https://img.shields.io/badge/Engine-Native%20Rust%20%2B%20wgpu-15803d?style=for-the-badge&logo=rust&logoColor=white" alt="Native Rust + wgpu" />
</a>
&nbsp;
<a href="LICENSE">
  <img src="https://img.shields.io/badge/License-GPL--3.0-10b981?style=for-the-badge&logo=gnu&logoColor=white" alt="GPL-3.0 License" />
</a>

<br/><br/>

<a href="#highlights">Highlights</a> &nbsp;·&nbsp;
<a href="#preview">Preview</a> &nbsp;·&nbsp;
<a href="#quick-start">Quick Start</a> &nbsp;·&nbsp;
<a href="#architecture">Architecture</a> &nbsp;·&nbsp;
<a href="#evolution">Evolution</a> &nbsp;·&nbsp;
<a href="#build">Build</a>

</div>

<br/>

> Built by **[By.Goichi24](https://github.com/Goichi24)** as a student portfolio project — evolving from **.NET 9 / WPF** (`v1.0–v1.4`) to **Tauri v2** (`v1.5`) and now **100% Native Rust + wgpu Liquid Glass (`v1.6.3`)** with real behind-window **DXGI Desktop Duplication** optical refraction, **iOS 26 spring morphing**, a **0.83 MB One-Click Web Installer** (`Zero-Wizard` / `Zero-UAC`), adapter-bound **Rust mDNS**, and **Windows Job Objects**.

<br/>

## Highlights

<div align="center">
  <img src="docs/features-glass-en.svg" alt="CastPlay v1.6.3 Liquid Glass Highlights" width="100%" />
</div>

<br/>

## Preview

<div align="center">
  <img src="docs/screenshots/home-on-clear.jpg" alt="CastPlay Clear Glass ON" width="265" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-on-dark.jpg" alt="CastPlay Dark Glass ON" width="265" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-off-th.jpg" alt="CastPlay Thai Locale OFF" width="265" />
</div>

<p align="center">
  <sub><b>Clear Glass (ON)</b> &nbsp;·&nbsp; <b>Dark Glass (ON)</b> &nbsp;·&nbsp; <b>Thai Locale (OFF)</b></sub>
</p>

<br/>

<div align="center">
  <img src="docs/screenshots/settings.jpg" alt="CastPlay Settings" width="420" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/about.jpg" alt="CastPlay About" width="420" />
</div>

<p align="center">
  <sub><b>Settings</b> (Glass opacity, tint, theme, accent picker, language, adapter selector) &nbsp;·&nbsp; <b>About</b> (Auto-Updater, Diagnostics &amp; Release Notes)</sub>
</p>

<details>
<summary><b>Open Source Credits &amp; Licenses Preview</b></summary>
<br/>
<div align="center">
  <img src="docs/screenshots/licenses.jpg" alt="CastPlay Open Source Licenses" width="680" />
</div>
</details>

<br/>

## Quick Start

1. Download **`CastPlaySetup.exe`** (~55.8 MB — **All-in-One Installer**) from **[Direct Download](https://github.com/Goichi24/CastPlay/releases/latest/download/CastPlaySetup.exe)** *(includes the app and media engine in a single file, works offline, installs into `%LocalAppData%\Programs\CastPlay`, and supports automatic in-app updates).*
2. Connect your **iPhone / iPad / Mac** and **Windows PC** to the **same Wi-Fi / LAN** network.
3. Open **CastPlay**, pick your network adapter if needed (`Wi-Fi`, `LAN`, or `VPN`), and press the crystal **Power Orb** to **ON**.
4. On your Apple device, open **Control Center → Screen Mirroring** and choose your CastPlay PC name.
5. *(Optional)* Enter the **4-digit Access PIN** if enabled.

> [!NOTE]
> **Windows SmartScreen:** Because CastPlay is an independent student portfolio project without a paid Code Signing Certificate, Windows may display *"Windows protected your PC"*. Click **More info → Run anyway** to install.

<br/>

## Architecture

<div align="center">
  <img src="docs/architecture-glass.svg" alt="CastPlay v1.6.3 Native Rust Architecture" width="100%" />
</div>

<p align="center">
  <sub>Running <code>uxplay.exe</code> as a supervised child process inside a <b>Windows Job Object</b> cleanly decouples the <b>CastPlay</b> shell from the GPL-3.0 media engine and guarantees zero lingering background processes on exit.</sub>
</p>

<br/>

## Evolution

<div align="center">
  <img src="docs/size-evolution.svg" alt="CastPlay Architecture and Installer Size Evolution" width="100%" />
</div>

<br/>

| Version | Architecture | Installer | Tag |
| :--- | :--- | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | [`v1.0.0`](https://github.com/Goichi24/CastPlay/tree/v1.0.0) |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF | ~142 MB | [`v1.1.0`](https://github.com/Goichi24/CastPlay/tree/v1.1.0) – [`v1.1.3`](https://github.com/Goichi24/CastPlay/tree/v1.1.3) |
| **v1.2.0 – v1.4.0** | .NET 9 / WPF (rebranded to **CastPlay**) | ~119–143 MB | Binary archive |
| **v1.4.1** | .NET 9 / WPF (final legacy snapshot) | ~119 MB | [`v1.4.1`](https://github.com/Goichi24/CastPlay/tree/v1.4.1) |
| **v1.5.0** | Rust + Tauri v2 + React | ~55.9 MB | [`v1.5.0`](https://github.com/Goichi24/CastPlay/tree/v1.5.0) |
| **v1.6.0** | 100% Native Rust + wgpu Liquid Glass (`rust-glass` + DXGI) | 55.8 MB | [`v1.6.0`](https://github.com/Goichi24/CastPlay/tree/v1.6.0) |
| **v1.6.1** | Native Rust + wgpu (Zero-Wakeup Tray, DXGI Buffer Reuse & Hardened Auto-Updater) | 55.8 MB | [`v1.6.1`](https://github.com/Goichi24/CastPlay/tree/v1.6.1) |
| **v1.6.2** | Native Rust + wgpu (Seamless Silent Auto-Relaunch, Forced `%LocalAppData%` Migration & Temp Cleanup) | 55.8 MB | [`v1.6.2`](https://github.com/Goichi24/CastPlay/tree/v1.6.2) |
| **v1.6.3** | Native Rust + wgpu (One-Click Web Installer `CastPlaySetup.exe`, Zero-Flash Cold-Boot, 8-Way Resize & Refined TabBar) | 55.8 MB | [`v1.6.3`](https://github.com/Goichi24/CastPlay/tree/v1.6.3) |
| **v1.6.5** | Native Rust + wgpu (Real-Time Drag/Resize Desktop Refraction, 8-Way Stream Resize, 100% Bilingual Tray & In-App Feedback) | 55.8 MB | [`v1.6.5`](https://github.com/Goichi24/CastPlay/tree/v1.6.5) |
| **v1.6.55** | **Safe Patch Update (VM/WARP Black-Screen Fix, Obsidian Studio Default, Settings UI & Accent Picker Polish)** | **55.8 MB** | [`v1.6.55`](https://github.com/Goichi24/CastPlay/tree/v1.6.55) |

Full release history in **[CHANGELOG.md](CHANGELOG.md)**.

<br/>

## Build

<details>
<summary><b>Show prerequisites &amp; Rust build commands</b></summary>

- **Rust toolchain** (`rustup` 1.90+, MSVC build tools) — zero Node.js or WebView2 required
- **[Inno Setup 6](https://jrsoftware.org/isinfo.php)** *(optional, for building `CastPlay-Setup-*.exe`)*
- External media engine placed in `publish/win-x64/engine/` (`uxplay.exe` + GStreamer DLLs) — excluded from git

```bash
cargo run               # Development
cargo test              # Run unit & lifecycle tests
cargo build --release   # Production (target/release/CastPlay.exe)
```

</details>

<br/>

## License

- **[GNU GPL v3.0](LICENSE)** · Full third-party credits (**UxPlay**, **GStreamer**, **FFmpeg**, **rust-glass**, **wgpu**, **winit**, **tray-icon**, Rust crates) in **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**.
- *AirPlay is a registered trademark of Apple Inc. CastPlay is an independent student portfolio project.*

<br/>

<div align="center">
  <sub>Crafted in <b>iOS 26 Liquid Glass</b> style · 100% Native Rust · <b>By.Goichi24</b></sub>
</div>
