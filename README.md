<div align="center">

<img src="src/assets/castplay-logo.png" alt="CastPlay Logo" width="112" height="112" style="border-radius: 24px;" />

# CastPlay

### Wireless Screen Mirroring for Windows 11

AirPlay-compatible receiver built with **Rust + Tauri v2 + React** and an external **UxPlay + GStreamer D3D11** media engine.

<p>
  <a href="https://github.com/Goichi24/CastPlay/releases/latest">
    <img src="https://img.shields.io/badge/Release-v1.5.0-0A84FF?style=for-the-badge&logo=github" alt="Release v1.5.0" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2011%20x64-0078D6?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 11" />
  <img src="https://img.shields.io/badge/Backend-Rust%20%2B%20Tauri%20v2-DEA584?style=for-the-badge&logo=rust&logoColor=black" alt="Rust + Tauri v2" />
  <img src="https://img.shields.io/badge/Frontend-React%2018%20%2B%20TS-61DAFB?style=for-the-badge&logo=react&logoColor=black" alt="React 18" />
  <img src="https://img.shields.io/badge/License-GPL--3.0-2EA44F?style=for-the-badge" alt="GPL-3.0 License" />
</p>

<p>
  <a href="#-features">Features</a> •
  <a href="#-download--install">Download</a> •
  <a href="#-how-to-use">How to Use</a> •
  <a href="#-architecture">Architecture</a> •
  <a href="#-evolution-v100--v150">Evolution</a> •
  <a href="#-build-from-source">Build</a>
</p>

</div>

---

> **Student Portfolio Project by [By.Goichi24](https://github.com/Goichi24)** — Demonstrating desktop systems engineering, native Win32/DWM Acrylic integration, adapter-bound mDNS networking, Windows Job Objects, and a full migration from **.NET 9 / WPF** to **Rust / Tauri v2**.

---

## ✨ Features

| Feature | Description |
| :--- | :--- |
| ⚡ **Rust + Tauri v2 Backend** | Non-blocking **Tokio Async** architecture with `Mutex`, debounce, `CancellationToken`, and **Windows Job Objects** (zero lingering `uxplay.exe` processes). |
| 🪟 **Unified Liquid Glass UI** | Real **Windows 11 Acrylic** translucency, native rounded corners, continuous **4-level opacity slider**, and clear `ON / OFF` status badge. |
| 📡 **Adapter-Bound mDNS** | Explicitly choose your network adapter (`LAN` / `Wi-Fi` / `VPN` such as Radmin VPN) so discovery broadcasts on the right interface. |
| 🎬 **GPU-Accelerated Mirroring** | External **UxPlay + GStreamer D3D11** pipeline with hardware H.264/H.265 decoding, **Zero-CPU MP4 recording**, and **Auto-Crop screenshots**. |
| 🔐 **4-Digit Access PIN** | Protect your receiver on shared networks with an optional PIN prompt. |
| 🇹🇭 / 🇬🇧 **Bilingual UI** | Thai & English with automatic Windows locale detection and a built-in How-to-Use guide. |
| 🔊 **System Tray & Audio Branding** | Compact Liquid Glass tray flyout and native Windows Volume Mixer branding. |
| 🪶 **61% Smaller Installer** | Shrunk from **~142 MB** (`v1.0.0`, .NET 9 WPF) down to **~55 MB** (`v1.5.0`, Rust + Tauri v2). |

---

## 📸 Screenshots

> _Tip: Add your app screenshots to a `docs/` folder (e.g. `docs/main-window.png`, `docs/tray-flyout.png`) and replace the note below to showcase the Liquid Glass UI right here._

<!--
<div align="center">
  <img src="docs/main-window.png" alt="CastPlay Main Window" width="360" />
  &nbsp;&nbsp;
  <img src="docs/tray-flyout.png" alt="CastPlay Tray Flyout" width="260" />
</div>
-->

---

## 📥 Download & Install

1. Go to the **[Latest Release (v1.5.0)](https://github.com/Goichi24/CastPlay/releases/latest)**.
2. Download **`CastPlay-Setup-v1.5.0.exe`** (~55 MB).
3. Run the installer (it automatically configures Windows Firewall rules for AirPlay discovery/streaming).

> **⚠️ Windows SmartScreen Note**  
> CastPlay is an independent student portfolio project and is **not yet signed with a paid Code Signing Certificate**. If Windows displays *"Windows protected your PC"*:
> 1. Click **More info** (*ข้อมูลเพิ่มเติม*)
> 2. Click **Run anyway** (*เรียกใช้ต่อไป*)
>
> *(A false-positive / reputation review request has been submitted to Microsoft Security Intelligence.)*

---

## 📖 How to Use

### English
1. Make sure your **iPhone / iPad / Mac** and **Windows PC** are on the **same Wi-Fi / LAN** network.
2. Launch **CastPlay** and select your network adapter if needed (`Wi-Fi`, `LAN`, or `VPN`).
3. Toggle the receiver **ON** (or click **Start AirPlay** from the System Tray flyout).
4. On your Apple device, open **Control Center → Screen Mirroring** and select your PC's CastPlay name.
5. *(Optional)* Enter the **4-digit PIN** shown in CastPlay if PIN protection is enabled.

### ภาษาไทย
1. เชื่อมต่อ **iPhone / iPad / Mac** และ **PC Windows** ให้อยู่ในวง **Wi-Fi / LAN เดียวกัน**
2. เปิดโปรแกรม **CastPlay** (และเลือกการ์ดเครือข่ายให้ตรงหากใช้ LAN / Radmin VPN)
3. กดเปิดรับสัญญาณให้สถานะเป็น **ON** (หรือเปิดจากไอคอนมุมขวาล่าง **System Tray**)
4. บนอุปกรณ์ Apple เปิด **Control Center → Screen Mirroring (การสะท้อนหน้าจอ)** แล้วเลือกชื่อ CastPlay ของเครื่องคุณ
5. *(ถ้าตั้งค่าไว้)* กรอกรหัส **PIN 4 หลัก** ที่แสดงบนหน้าจอเพื่อเริ่มสะท้อนหน้าจอ

---

## 🏗️ Architecture

```mermaid
flowchart TB
    subgraph UI["Frontend UI (WebView2)"]
        Main["Main Window<br/>index.html (React 18 + Liquid Glass)"]
        Tray["Tray Flyout<br/>tray.html (Quick Control)"]
    end

    subgraph Core["CastPlay Core (Rust + Tauri v2)"]
        Coord["Coordinator & Commands<br/>(Tokio Async + CancellationToken)"]
        MDNS["mDNS Broadcaster<br/>(mdns-sd, adapter-bound)"]
        Win32["Win32 Integration<br/>(DWM Acrylic • Job Objects • WASAPI2)"]
    end

    subgraph Engine["External Media Engine (engine/)"]
        UxPlay["uxplay.exe (GPL-3.0)"]
        GSt["GStreamer D3D11 + WASAPI2"]
    end

    UI <-->|"Tauri IPC"| Coord
    Coord --> MDNS
    Coord --> Win32
    Coord -->|"Supervised Child Process"| UxPlay
    UxPlay --> GSt
```

Running `uxplay.exe` as a **separate child process** supervised by a **Windows Job Object** keeps the CastPlay shell cleanly decoupled from the GPL-3.0 media engine and guarantees automatic cleanup on exit.

---

## 📈 Evolution (`v1.0.0` → `v1.5.0`)

See the full release timeline in **[CHANGELOG.md](CHANGELOG.md)**.

| Version | Stack | Installer Size | Git Tag |
| :--- | :--- | :---: | :---: |
| **v1.0.0** | .NET 9 / WPF (`AirPlayReceiver`) | ~142 MB | [`v1.0.0`](https://github.com/Goichi24/CastPlay/tree/v1.0.0) |
| **v1.1.0 – v1.1.3** | .NET 9 / WPF | ~142 MB | [`v1.1.0`](https://github.com/Goichi24/CastPlay/tree/v1.1.0) – [`v1.1.3`](https://github.com/Goichi24/CastPlay/tree/v1.1.3) |
| **v1.2.0 – v1.2.1** | .NET 9 / WPF (rebranded to **CastPlay**) | ~142–143 MB | Binary archive |
| **v1.3.0 – v1.4.0** | .NET 9 / WPF | ~119 MB | Binary archive |
| **v1.4.1** | .NET 9 / WPF (final legacy snapshot) | ~119 MB | [`v1.4.1`](https://github.com/Goichi24/CastPlay/tree/v1.4.1) |
| **v1.5.0** | **Rust + Tauri v2 + React + TypeScript** | **~55 MB** | [`v1.5.0`](https://github.com/Goichi24/CastPlay/tree/v1.5.0) |

---

## 🛠️ Build from Source

<details>
<summary><b>Click to expand prerequisites & build commands</b></summary>

### Prerequisites
- **Node.js** (LTS) & `npm`
- **Rust toolchain** (`rustup`, MSVC build tools)
- **WebView2 Runtime** (preinstalled on Windows 11)
- **[Inno Setup 6](https://jrsoftware.org/isinfo.php)** *(optional, for building the installer)*
- External media engine placed in `publish/win-x64/engine/` (`uxplay.exe` + GStreamer DLLs) — excluded from git via `.gitignore` due to binary size.

### Commands
```bash
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Build production executable
npm run tauri build
```

</details>

---

## ⚖️ License & Open Source Credits

- Licensed under the **[GNU General Public License v3.0 (GPL-3.0)](LICENSE)**.
- Full third-party notices and upstream links (**UxPlay**, **GStreamer**, **FFmpeg**, **Tauri v2**, **React**, and Rust crates) are available in **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**.
- *AirPlay is a registered trademark of Apple Inc. CastPlay is an independent, non-commercial student portfolio project and is not affiliated with or endorsed by Apple Inc.*

---

<div align="center">
  <sub>Made with ❤️ by <b>By.Goichi24</b></sub>
</div>
