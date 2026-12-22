# Changelog

All notable milestones in the evolution of **CastPlay** (originally **AirPlayReceiver**).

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
