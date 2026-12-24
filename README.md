<div align="center">

<img src="docs/hero-glass.svg" alt="CastPlay — Liquid Glass Edition" width="100%" />

<br/><br/>

<b>🇺🇸 English</b> &nbsp;&nbsp;·&nbsp;&nbsp; <a href="README.th.md">🇹🇭 ภาษาไทย</a>

<br/>

<a href="https://github.com/Goichi24/CastPlay/releases/latest"><b>Download v1.6.0</b></a> &nbsp;•&nbsp;
<a href="#preview">Preview</a> &nbsp;•&nbsp;
<a href="#how-to-use">How to Use</a> &nbsp;•&nbsp;
<a href="#architecture">Architecture</a> &nbsp;•&nbsp;
<a href="#evolution">Evolution</a> &nbsp;•&nbsp;
<a href="#build">Build</a>

</div>

---

> Built by **[By.Goichi24](https://github.com/Goichi24)** as a student portfolio project — evolving from **.NET 9 / WPF** (`v1.0–v1.4`) to **Tauri v2** (`v1.5`) and now **100% Native Rust + wgpu Liquid Glass Engine (`v1.6.0`)** with real behind-window **DXGI Desktop Duplication** optical refraction, adapter-bound **Rust mDNS**, and **Windows Job Objects**.

<br/>

## Preview

<div align="center">
  <img src="docs/screenshots/home-on-clear.jpg" alt="CastPlay Clear Glass ON" width="260" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-on-dark.jpg" alt="CastPlay Dark Glass ON" width="260" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/home-off-th.jpg" alt="CastPlay Thai UI OFF" width="260" />
</div>

<p align="center">
  <sub>Real screenshots of CastPlay v1.5.0 on Windows 11 — <b>Clear Glass (ON)</b> · <b>Dark Glass (ON)</b> · <b>Thai Locale (OFF)</b></sub>
</p>

<br/>

<div align="center">
  <img src="docs/screenshots/settings.jpg" alt="CastPlay Settings Tab" width="420" />
  &nbsp;&nbsp;
  <img src="docs/screenshots/about.jpg" alt="CastPlay About Tab" width="420" />
</div>

<p align="center">
  <sub><b>Settings</b> (4-level opacity, theme, accent picker, language, adapter selector) · <b>About</b> (Tech Stack & Release Notes)</sub>
</p>

<details>
<summary><b>View Open Source Licenses screen</b></summary>
<br/>
<div align="center">
  <img src="docs/screenshots/licenses.jpg" alt="CastPlay Open Source Credits & Licenses" width="680" />
</div>
</details>

<br/>

| | What makes it different |
| :--- | :--- |
| **Native Liquid Glass** | 100% Native Rust **wgpu** GPU-rendered optical Liquid Glass with live behind-window **DXGI Desktop Duplication** refraction, iOS 26 spring morphing, and **0% idle GPU** (zero WebView2 overhead). |
| **Rust Core** | Non-blocking **Tokio Async** backend with `CancellationToken`, debounce, and **Windows Job Objects** (zero lingering `uxplay.exe`). |
| **Adapter-Bound mDNS** | Bind AirPlay discovery directly to `Wi-Fi`, `LAN`, or `VPN` (e.g. Radmin VPN). |
| **GPU Media Engine** | External **UxPlay + GStreamer D3D11** pipeline with H.264/H.265 decoding, **Zero-CPU MP4 recording**, and **Auto-Crop screenshots**. |
| **Audio & Multi-Monitor** | Synced **WASAPI2 Mute & Volume Slider** (in-app & Native System Tray), **Target Monitor selector**, and **Window Bounds persistence** with off-screen recovery. |
| **Live Status & Alerts** | Real-time **session & `REC mm:ss` timers**, **connection notifications + sound**, **Recent Devices history**, and one-click **Diagnostic Report**. |
| **Auto-Updater (No UAC)** | Discord-style startup check with **SHA-256 verification**, fast binary self-swap in `%LocalAppData%\Programs\CastPlay`, `--minimized` silent tray startup, and **Mirroring-Only Smart Sleep**. |
| **Security & Locale** | Optional **4-digit Access PIN** + bilingual **Thai / English** UI with automatic Windows locale detection. |

<br/>

## Download & SmartScreen

1. Download **`CastPlay-Setup-v1.6.0.exe`** (~55 MB) from **[Releases](https://github.com/Goichi24/CastPlay/releases/latest)**.
2. Run the installer — it configures Windows Firewall rules automatically.

> **SmartScreen note:** Because this is a student portfolio project without a paid Code Signing Certificate, Windows may show *"Windows protected your PC"*. Click **More info → Run anyway** to install. *(A review submission has also been sent to Microsoft Security Intelligence.)*

<br/>

## How to Use

1. Connect your **iPhone / iPad / Mac** and **Windows PC** to the **same Wi-Fi / LAN** network.
2. Open **CastPlay** and choose your network adapter if needed (`Wi-Fi`, `LAN`, or `VPN`).
3. Toggle the crystal **Power Orb** to **ON** (or click **Start AirPlay** from the System Tray).
4. On your Apple device: **Control Center → Screen Mirroring** → select your CastPlay PC name.
5. *(Optional)* Enter the **4-digit PIN** if enabled.

<br/>

## Architecture

<div align="center">
  <img src="docs/architecture-glass.svg" alt="CastPlay Architecture" width="100%" />
</div>

Running `uxplay.exe` as a **supervised child process** cleanly decouples the **CastPlay** shell from the **GPL-3.0** media engine and guarantees automatic cleanup on exit.

<br/>

## Evolution

<div align="center">
  <img src="docs/size-evolution.svg" alt="Installer Size Evolution" width="100%" />
</div>

<br/>

| Version | Stack | Installer | Tag |
| :--- | :--- | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | [`v1.0.0`](https://github.com/Goichi24/CastPlay/tree/v1.0.0) |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF | ~142 MB | [`v1.1.0`](https://github.com/Goichi24/CastPlay/tree/v1.1.0) – [`v1.1.3`](https://github.com/Goichi24/CastPlay/tree/v1.1.3) |
| **v1.2.0 – v1.2.1** | .NET 9 / WPF (rebranded to **CastPlay**) | ~142–143 MB | Binary archive |
| **v1.3.0 – v1.4.0** | .NET 9 / WPF | ~119 MB | Binary archive |
| **v1.4.1** | .NET 9 / WPF (final legacy snapshot) | ~119 MB | [`v1.4.1`](https://github.com/Goichi24/CastPlay/tree/v1.4.1) |
| **v1.5.0** | Rust + Tauri v2 + React | ~55 MB | [`v1.5.0`](https://github.com/Goichi24/CastPlay/tree/v1.5.0) |
| **v1.6.0** | **100% Native Rust + wgpu Liquid Glass (`rust-glass` + DXGI)** | **~55 MB** | [`v1.6.0`](https://github.com/Goichi24/CastPlay/tree/v1.6.0) |

Full notes in **[CHANGELOG.md](CHANGELOG.md)**.

<br/>

## Build

<details>
<summary><b>Show prerequisites & commands</b></summary>

- **Rust toolchain** (`rustup` 1.90+, MSVC build tools) — zero Node.js or WebView2 required
- **[Inno Setup 6](https://jrsoftware.org/isinfo.php)** *(optional, for installer packaging)*
- External engine placed in `publish/win-x64/engine/` (`uxplay.exe` + GStreamer DLLs) — excluded from git.

```bash
cargo run               # Development
cargo test              # Run unit & lifecycle tests
cargo build --release   # Production (target/release/CastPlay.exe)
```

</details>

<br/>

## License

- **[GNU GPL v3.0](LICENSE)** · Third-party credits (**UxPlay**, **GStreamer**, **FFmpeg**, **rust-glass**, **wgpu**, **winit**, **tray-icon**, Rust crates) in **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**.
- *AirPlay is a registered trademark of Apple Inc. CastPlay is an independent student portfolio project.*

<div align="center">
  <sub>Designed as a Liquid Glass showcase · <b>By.Goichi24</b></sub>
</div>
