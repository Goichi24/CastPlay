# Changelog

All notable milestones in the evolution of **CastPlay** (originally **AirPlayReceiver**).

---

## [v1.6.0] — 2026-12-25
### Native Rust + Liquid Glass Engine (wgpu + DXGI Live Refraction), Multi-Monitor, Audio & Zero-UAC Auto-Updater
- **100% Native Rust + wgpu Liquid Glass Engine (`rust-glass`):** Replaced Tauri v2 + WebView2 + React with a pure Native Rust GPU-rendered UI (`wgpu` + `winit` + `cosmic-text`) featuring zero WebView2 RAM overhead, native 120Hz/144Hz/240Hz frame pacing, and 0% idle GPU usage.
- **Live Behind-Window Desktop Refraction (DXGI Desktop Duplication):** Captures and refracts the real Windows desktop behind CastPlay in real time via `IDXGIOutputDuplication` + `WDA_EXCLUDEFROMCAPTURE` (with automatic GDI fallback and toggleable Capture-Safe / custom wallpaper mode for OBS & Discord).
- **iOS 26 Spring Morphing UI & Floating TabBar:** Fluid GPU-driven spring morph from Compact Home (`440×540`) to Settings (`820×620`) with floating bottom-center optical BLOB TabBar, real optical corner chromatic dispersion, and native Win32 rounded corners.
- **Native Windows System Tray & `--minimized` Auto-Start:** Built-in `tray-icon` + `muda` System Tray menu with zero-GPU background event bridge, Windows Startup `--minimized` silent tray launch, and embedded Windows icon/version resources (`winresource`).
- **Diagnostic Logs:** Added a bounded Rust ring buffer capturing app lifecycle, network/mDNS, power, audio, updater, and `uxplay.exe` events with automatic PIN & user-path redaction, plus a one-click **Copy Diagnostic Report** button and collapsible viewer in **About**.
- **Mirroring-Only Smart Screen Sleep:** Dedicated Win32 OS thread calling `SetThreadExecutionState` to prevent display/system sleep **only while an Apple device is actively mirroring** (idle standby lets Windows sleep normally).
- **Stream Mute & Synced Volume Slider:** Extended Windows WASAPI2 (`ISimpleAudioVolume`) to provide instant **Mute** (shortcut `M`) and a persistent **Volume Slider** synced in real time between the Stream Toolbar and System Tray.
- **Window Bounds Persistence & Multi-Monitor Target Selector:** Saves last window size/position to `%LocalAppData%\AirPlayReceiver\settings.json` (500ms debounced) with off-screen monitor recovery, and lets you pick which connected Windows monitor opens Mirror / Full Screen sessions.
- **Live Status (`REC mm:ss` & Session Duration) & Recent Devices:** Real-time connection duration and recording timer badges, optional connection notifications/sound, and persistent Recent Devices history (up to 10 Apple devices).
- **Discord-Style Auto-Updater & `%LocalAppData%` Migration:**
  - Migrated Inno Setup install path to `%LocalAppData%\Programs\CastPlay` (cleaning up legacy `Program Files\CastPlay` while keeping Windows Firewall rules and `settings.json`) so future in-app updates require **zero UAC**.
  - Non-blocking startup update check against GitHub Releases with **mandatory SHA-256 checksum verification**, fast binary swap (`CastPlay.exe` -> `CastPlay.exe.old`) + automatic relaunch, silent installer fallback, and manual **Check Updates** in **About**.

---

## [v1.5.0] — 2026-12-22
### Major Rewrite: Rust + Tauri v2 + React
- Rewrote the entire backend from **.NET 9 / WPF** to **Rust + Tauri v2 + Tokio Async**.
- Added **Windows Job Object** supervision so `uxplay.exe` never lingers in the background.
- Built a **Unified Morphing Liquid Glass Window** with real Win32 Acrylic translucency and a continuous 4-level opacity slider.
- Added explicit **Network Interface selection** (`LAN` / `Wi-Fi` / `VPN`) with adapter-bound Rust mDNS (`mdns-sd`).
- Added **bilingual Thai / English UI** with automatic Windows locale detection and built-in How-to-Use guide.
- Added automatic migration of `settings.json` from `v1.4.1`, keeping 4-digit Access PIN, Zero-CPU MP4 recording, and Auto-Crop screenshot features.
- Reduced Windows installer size from **~119 MB** (`v1.4.1`) / **~142 MB** (`v1.0.0`) down to **~55 MB**.

---

## [v1.4.1] — 2026-12-20
### Final .NET 9 / WPF Snapshot (`legacy/v1.4.1-wpf`)
- Final release of the original C# / .NET 9 / WPF architecture before migrating to Tauri v2.
- Upgraded branding, settings persistence (`%LocalAppData%\AirPlayReceiver\settings.json`), and Windows packaging (`CastPlay-Setup-v1.4.1.exe`, ~119 MB).

---

## [v1.2.0 – v1.4.0] — 2026-12-08 to 2026-12-20 *(Installer Archive Only)*
> Separate source commits were not saved for these intermediate builds; their installers are archived locally (`CastPlay-Setup-v1.2.0.exe` through `CastPlay-Setup-v1.4.0.exe`).
- Rebranded application from **AirPlayReceiver** to **CastPlay**.
- Iteratively reduced installer footprint from **~143 MB** (`v1.2.1`) to **~119 MB** (`v1.3.0`–`v1.4.0`).

---

## [v1.1.3] — 2026-12-08
- High-resolution auto-cropped Pause frame and theme-aware `DisplayWindow` UI.

## [v1.1.2] — 2026-12-08
- Auto-crop black bars and high-resolution screenshot capture.

## [v1.1.1] — 2026-12-08
- Fixed Dark Mode card font contrast.
- Added Pause freeze-frame and Screenshot saving to `Downloads`.

## [v1.1.0] — 2026-12-07
- Added single-instance protection, Windows Volume Mixer branding, improved mDNS reliability, Liquid Glass Tray Flyout, and About section.

## [v1.0.0] — 2026-12-06
- Initial release of **AirPlayReceiver** built with **.NET 9 / WPF** and external **UxPlay + GStreamer** media engine (`AirPlayReceiver-Setup.exe`, ~142 MB).
