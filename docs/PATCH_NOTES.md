<div align="center">

# CastPlay — Development History, Patch Notes & What's Fixed

**🇺🇸 English** &nbsp;&nbsp;·&nbsp;&nbsp; [🇹🇭 ภาษาไทย](PATCH_NOTES.th.md) &nbsp;&nbsp;·&nbsp;&nbsp; [🏠 README](../README.md) &nbsp;&nbsp;·&nbsp;&nbsp; [📋 CHANGELOG](../CHANGELOG.md) &nbsp;&nbsp;·&nbsp;&nbsp; [📦 GitHub Releases](https://github.com/Goichi24/CastPlay/releases)

<sub>Complete chronological engineering log, patch notes, and bug-fix history of <b>CastPlay</b> (originally <b>AirPlayReceiver</b>) from <code>v1.0.0</code> to <code>v1.7.5</code>.</sub>

</div>

---

## Project Evolution Overview

CastPlay evolved across **three major architectural generations** in pursuit of ultra-low latency, native Windows 11 integration, minimal RAM/installer footprint, and true GPU-rendered iOS 26 Liquid Glass visuals:

| Era | Versions | Stack & UI Engine | Installer Footprint | Key Architectural Milestone |
| :--- | :--- | :--- | :---: | :--- |
| **Era 1: Genesis** | `v1.0.0` – `v1.4.1` | C# / .NET 9 / WPF + Win32 Interop | `~142 MB` → `~119 MB` | Original AirPlay receiver shell wrapping external `UxPlay + GStreamer`, evolving into **CastPlay** with PIN, MP4 recording & Now Playing |
| **Era 2: Hybrid Rust** | `v1.5.0` | Rust + Tauri v2 + Tokio + React/TS | `~55.9 MB` | Rewrote backend in Rust with **Windows Job Objects**, adapter-bound `mdns-sd`, Acrylic Liquid Glass, and bilingual TH/EN UI (cut size by >50%) |
| **Era 3: Pure Native Rust** | `v1.6.0` – `v1.7.5` | 100% Native Rust + `wgpu` + `winit` + `rust-glass` + DXGI + DirectComposition | `55.8 MB` All-in-One / `0.83 MB` Web | Eliminated WebView2/Node.js entirely; real-time behind-window DXGI refraction, DirectComposition 28px corners & hardware animations, 144Hz–240Hz Mailbox pacing, independent Mini Slider & Droplet Labs, Zero-UAC Auto-Updater |

---

## Version Index (Quick Jump)

| Version | Release Date | Era | Highlights & Key Fixes | Tag / Release |
| :--- | :---: | :--- | :--- | :---: |
| [**v1.7.5**](#v175--2026-12-29) | 2026-12-29 | Native Rust + wgpu | Cold-boot black window fix, zero-video-latency audio stutter & reconnect silence fix, compact curved Stream Topbar, restored Open/Minimize/Close/Stream animations, clean Disconnect/Exit session teardown, 100% Clear glass polish, Glass & Animations toggles, split Settings categories, Accent Settings Icons, independent Mini Glass Slider & Droplet Labs, Smooth Buffer default + Fast Realtime Mode | [`v1.7.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.5) |
| [**v1.7.0**](#v170--2026-12-28) | 2026-12-28 | Native Rust + wgpu | Liquid Glass Droplet Lab (12 controls + 4 presets), non-modal multi-monitor drag fix, Custom Save Folder, Open Output Folder, Scroll Wheel Volume (±5%), Remember Last Settings Tab | [`v1.7.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.0) |
| [**v1.6.55**](#v1655--2026-12-27) | 2026-12-27 | Native Rust + wgpu | DirectComposition 28px rounded corners, zero-copy UV drag + Mailbox 144–240Hz, spring morph, VM/WARP black-screen fix, Obsidian Studio default | [`v1.6.55`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.55) |
| [**v1.6.5**](#v165--2026-12-25) | 2026-12-25 | Native Rust + wgpu | Real-time drag/resize desktop reflection (`BUG-01`), 8-way Stream resize (`BUG-03`), 100% bilingual tray, `BUG-01`–`BUG-13` fixes, In-App Feedback | [`v1.6.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.5) |
| [**v1.6.3**](#v163--2026-12-25) | 2026-12-25 | Native Rust + wgpu | Zero-flash cold-boot & tray restore, 8-way frameless resize, refined TabBar droplet, `0.83 MB` One-Click Web Installer | [`v1.6.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.3) |
| [**v1.6.2**](#v162--2026-12-25) | 2026-12-25 | Native Rust + wgpu | Seamless silent auto-relaunch (`--relaunch`), forced `%LocalAppData%` migration, temp updater artifact cleanup | [`v1.6.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.2) |
| [**v1.6.1**](#v161--2026-12-25) | 2026-12-25 | Native Rust + wgpu | 0-wakeup event-driven tray & DXGI Condvar park, ping-pong buffer reuse, Named Mutex single-instance, hardened Auto-Updater | [`v1.6.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.1) |
| [**v1.6.0**](#v160--2026-12-25) | 2026-12-25 | Native Rust + wgpu | Full migration from Tauri/WebView2 to Native Rust `rust-glass` + DXGI live refraction, WASAPI2 volume/mute, multi-monitor, Zero-UAC Updater | [`v1.6.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.0) |
| [**v1.5.0**](#v150--2026-12-22) | 2026-12-22 | Rust + Tauri v2 | Complete backend rewrite from .NET 9 to Rust, Windows Job Object supervision, adapter-bound mDNS, bilingual TH/EN UI | [`v1.5.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.5.0) |
| [**v1.4.1**](#v141--2026-12-20) | 2026-12-20 | .NET 9 / WPF | Final WPF snapshot: 4-digit PIN, Zero-CPU MP4 recording, video rotation, smart sleep, Now Playing metadata & cover art | [`v1.4.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.4.1) |
| [**v1.2.0 – v1.4.0**](#v120--v140--2026-12-08-to-2026-12-20) | 2026-12-08 – 12-20 | .NET 9 / WPF | Rebrand from `AirPlayReceiver` → **CastPlay**, packaging trim (`143 MB` → `119 MB`), core v1.4 feature rollout | Archive |
| [**v1.1.3**](#v113--2026-12-08) | 2026-12-08 | .NET 9 / WPF | High-resolution auto-cropped Pause freeze-frame & theme-aware `DisplayWindow` UI | [`v1.1.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.3) |
| [**v1.1.2**](#v112--2026-12-08) | 2026-12-08 | .NET 9 / WPF | Automatic black-bar cropping and high-resolution screenshot capture | [`v1.1.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.2) |
| [**v1.1.1**](#v111--2026-12-08) | 2026-12-08 | .NET 9 / WPF | Fixed Dark Mode card font contrast, added Pause freeze-frame & Screenshot to `Downloads` | [`v1.1.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.1) |
| [**v1.1.0**](#v110--2026-12-07) | 2026-12-07 | .NET 9 / WPF | Single-instance guard, Windows Volume Mixer branding, mDNS reliability, Liquid Glass Tray Flyout, About Me | [`v1.1.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.0) |
| [**v1.0.0**](#v100--2026-12-06) | 2026-12-06 | .NET 9 / WPF | Initial release of **AirPlayReceiver** with embedded D3D11 video host, UxPlay + GStreamer engine, and Inno Setup installer | [`v1.0.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.0.0) |

---

## Detailed Release Log & Patch Notes

---

## [v1.7.5] — 2026-12-29
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.7.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.5) · **Installer:** `CastPlaySetup.exe` (`0.83 MB` Web Installer) · **Engine:** `v1.74`

### 🛠️ What's Fixed
- **Cold Boot Black Window Fix (`crates/rust-glass/src/app.rs`, `crates/rust-glass/src/gpu/mod.rs`):**
  - Applied `apply_pure_popup_style` before `set_visible(true)`, invalidated cached tile damage, presented a visible frame immediately after show with forced `IDCompositionDevice::Commit()`, and scheduled two cold-boot DWM safety commits so fresh PC boots and System Tray restores never stall on a black window.
- **Heavy Audio Stuttering & Reconnect Silence Fix — Zero Video Latency Impact (`src/services/uxplay.rs`, `src/coordinator.rs`):**
  - Fixed ONLY the GStreamer WASAPI2 audio buffer pipeline (`-as` / `-al`) without touching `d3d11videosink` or Fast Realtime `-vsync no` video latency.
  - Removed stalling `min-threshold-time=120000000`, removed `leaky=downstream` audio drops, removed unstable `low-latency=true` / `processing-deadline=0` WASAPI2 flags, and tuned stable `buffer-time` / `latency-time=20000` / `slave-method=skew` / `alignment-threshold` / `drift-tolerance` / `continue-on-error=true`.
  - Removed `-nohold` so an incoming second device (e.g. connecting iPhone while iPad is mirroring) cannot hijack and corrupt an active session, re-applied WASAPI2 controls on every stream start, and added a silent clean `uxplay.exe` pipeline recycle after completed sessions so audio never disappears on reconnect.
- **Compact Curved Stream Top Bar (`src/ui/stream_view.rs`, `crates/rust-glass/src/widgets/button.rs`, `crates/rust-glass/src/widgets/slider.rs`, `src/services/native_window.rs`):**
  - Replaced the full-bleed rectangular Stream Topbar with a sleek `32px` concentric Liquid Glass capsule (`Corner::Capsule`, `42px` total band) that fits cleanly inside the `28px` rounded window corners with zero overflow.
  - Added `.compact()` (`24px`) toolbar buttons and scaled `Slider` height with `.scale(0.68)` so every control aligns dead-center inside the pill.
- **Restored Window Animations (`crates/rust-glass/src/app.rs`, `src/main.rs`, `src/coordinator.rs`):**
  - Added hardware-accelerated DirectComposition scale/glide/opacity animations for **Open / Restore**, **Minimize**, and **Close / Hide**, plus spring `BoundsMorph` expand/shrink animations when entering **Stream Mode** and disconnecting back to **Home**.
- **Complete AirPlay Disconnect & Exit Session Cleanup (`src/coordinator.rs`, `src/services/uxplay.rs`, `src/services/native_window.rs`):**
  - Sends `WM_CLOSE` to GStreamer's D3D11 video window + graceful stop signal + mDNS Goodbye (TTL=0) + 1.05s port cooldown on Disconnect, tears down active sessions when closing from Stream Mode, and prevents new engine spawns during exit so iPhone/iPad never stays stuck in Screen Mirroring.
- **100% Clear ("Ultra-Clear") Glass Polish (`src/main.rs`, `crates/rust-glass/src/ui.rs`):**
  - Refined `0%` opacity ("ใสสุด" / Clear) with crystal-clear luminance ranges, subtle frosted shimmer, thin luminous specular edge highlights matching the Liquid Glass Slider Pill, and translucent card surfaces.

### ✨ What's New
- **Master Glass Effect Toggle (`enable_glass_effect`):** Independently enable or disable all GPU Liquid Glass refraction/blur and live desktop capture (default: ON) for maximum 100% performance when desired.
- **Separated Settings Categories:** Reorganized Settings into **Quality & Performance** and **Appearance & Customization** with remembered section state.
- **Apply Accent Color to All Settings Icons (`accent_settings_icons`):** Optional toggle in Accent Color to tint every Settings row icon with the active Accent Color.
- **Independent Mini Glass Slider & Liquid Droplet Customization:** Decoupled `MiniSliderOptics` (7 controls + 4 presets + live preview + ON/OFF toggle for Sliders, Toggles & Segmented Pills) from `DropletOptics` (12 controls + 4 presets + ON/OFF toggle for the Floating TabBar).
- **Window & App Animations Toggle (`enable_animations`):** Single toggle controlling Open, Minimize, Close, and Window Expand/Morph animations.
- **Smooth Buffer Default + Fast Realtime Mode Toggle:** Made Smooth Buffer the default main mode and introduced the **Fast Realtime Mode** switch (OFF by default, 100% compatible with existing `settings.json`).

---

## [v1.7.0] — 2026-12-28
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.7.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.7.0) · **Installer:** `CastPlaySetup.exe` (`0.83 MB` Web Installer) · **Engine:** `v1.74`

### ✨ What's New
- **Liquid Glass Droplet Lab & Hardware-Calibrated iOS 26 Optics:**
  - Tuned lifted TabBar, Slider, Toggle, and Segmented droplets to real iOS 26 hardware optics (100% crystal-clear center, delicate corner-focused prism dispersion, tight top/bottom meniscus pinch, and 100% fluid jelly liquidity).
  - Added a collapsible **Liquid Glass Droplet Lab** in Settings with **12 fine-grained full-width optical sliders**, **4 Quick Presets** (`iOS 26`, `Crystal`, `Prism`, `Jelly`), live real-time TabBar preview, and one-click Reset.
- **Custom Save Folder for Screenshots & Recordings (Security-Validated):**
  - Added `custom_save_dir` in `AirPlaySettings` (backward-compatible default `""` preserving `Downloads` / `Videos\CastPlay`) with native Windows `IFileOpenDialog` folder picker, strict path validation (rejects relative paths, null bytes, control chars, and device prefixes), write-probe checks, and localized fallback to defaults.
- **One-Click Open Output Folder:**
  - Added safe `open_folder_in_explorer()` (`explorer.exe` with separate path argument, never `cmd /c`) accessible from Settings, a compact Folder icon button with bilingual hover tooltip on the Stream Mode Topbar, and helpful hints after taking a screenshot (`S`) or finishing an MP4 recording.
- **Scroll Wheel Volume Control on Stream Topbar:**
  - Hovering over the Mute / Volume slider cluster and scrolling adjusts `stream_volume` in ±5% steps (`0..=100%`) with instant UI readout, WASAPI2 audio application, System Tray sync, and 400ms debounced persistence.
- **Remember Last Settings Tab:**
  - Persists and restores the last active `GearTabId` (`last_settings_tab`) across closing/reopening Settings and app restarts.

### 🐛 What's Fixed
- **Multi-Monitor & Mixed-DPI Window Drag Glitch Fixed:**
  - Replaced Win32 modal `WM_SYSCOMMAND` window dragging with smooth non-modal `ManualWindowDrag` using fractional cursor anchoring so dragging works reliably across all monitors, negative coordinates, and mixed-DPI displays.
  - Added virtual-desktop seam bridging (`capture_gdi_window_region`), UV overlap guards, and clean `ScaleFactorChanged` swapchain/DirectComposition invalidation to eliminate UV-clamp stripes and DPI sizing glitches when dragging across monitors.

---

## [v1.6.55] — 2026-12-27
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.55`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.55) · **Commits:** `c3d1ad0`..`4345d73` (8 commits) · **Installer:** `CastPlaySetup.exe` (`55.8 MB` All-in-One) · **Engine:** `v1.74`

### ✨ What's New
- **DirectComposition GPU Anti-Aliased 28px Rounded Corners (`19facd1`, `f29876a`):**
  - Migrated the frameless window to pure `WS_POPUP` backed by Windows **DirectComposition** (`CompositionVisual` + `WS_EX_NOREDIRECTIONBITMAP`) with native GPU-composited **28px iOS 26 rounded corners**, smooth anti-aliased Liquid Glass specular rim, and clean 8-direction interactive resizing.
- **Synchronized Spring Expand/Shrink Morph Animation (`18674cc`):**
  - Synchronized the OS window resize trajectory with the internal spring animation when morphing between the compact **Home** view and the expanded **Settings** view, eliminating jarring jumps during transitions.
- **Zero-Copy Full-Monitor UV Drag & Mailbox Presentation (`a674cbf`):**
  - Switched live desktop backdrop refraction to full-monitor UV coordinate offset sampling with `PresentMode::Mailbox`, delivering butter-smooth **144Hz–240Hz** window dragging with zero per-frame CPU cropping overhead.
- **Obsidian Studio as Default Wallpaper Preset (`4345d73`):**
  - Changed fresh-install default wallpaper preset from `Sequoia Aurora` to **`Obsidian Studio`** (`DEFAULT_WALLPAPER_PRESET_INDEX = 3`) while preserving saved presets for existing users.
- **Live Feedback Worker Wiring (`c3d1ad0`):**
  - Connected the in-app **Send Feedback** form directly to the production Cloudflare Worker endpoint (`Goichi24/CastPlay` GitHub Issues pipeline).

### 🛠️ What's Fixed
- **Windows 10 VM / WARP Software-Adapter Black-Screen Fix (`4345d73`):**
  - Added `Gpu::is_software_adapter()` pre-window detection so CPU/WARP adapters (`DeviceType::Cpu`, e.g., VMware Workstation Windows 10 or PCs without DX12/Vulkan hardware drivers) automatically bypass `DirectComposition` (`WS_EX_NOREDIRECTIONBITMAP`) and fall back safely to a standard `HWND` swapchain with GDI `CreateRoundRectRgn` rounded corners and `Quality::Low`, while hardware GPUs keep full DirectComposition 28px anti-aliased glass.
- **Removed Outer Border Stroke & Sharp DWM Corner Triangles (`41bf2da`):**
  - Eliminated dark/sharp Win32 DWM corner triangles bleeding behind the 28px rounded curve and cleaned up the redundant outer window border stroke.
- **Feedback Worker Rate-Limit Accuracy (`2be62ec`):**
  - Fixed `docs/feedback-worker/worker.js` so per-IP rate-limit counters increment **only after** GitHub issue creation succeeds (preventing failed network attempts from consuming user quota).
- **Settings UI & Accent Color Picker Alignment (`4345d73`):**
  - Matched the **Upload PNG/JPG** (`เลือกรูป PNG/JPG`) button width and height identically to the wallpaper preset `ComboBox`.
  - Added `.size(f32)` to `ColorPicker`, enlarged the custom Accent Color picker swatch (`32px`) slightly above recommended preset swatches (`26px`), and added clean `12px` horizontal spacing between them.

### 📁 Key Modules Changed
`crates/rust-glass/src/gpu/mod.rs`, `crates/rust-glass/src/app.rs`, `crates/rust-glass/src/widgets/color_picker.rs`, `src/desktop_capture.rs`, `src/main.rs`, `src/wallpaper.rs`, `src/ui/settings_tab.rs`, `src/services/feedback.rs`, `docs/feedback-worker/worker.js`

---

## [v1.6.5] — 2026-12-25
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.5`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.5) · **Commits:** `8860def`..`5e65756` (3 commits) · **Installer:** `CastPlaySetup.exe` (`55.8 MB` All-in-One)

### ✨ What's New
- **In-App Feedback System (`src/services/feedback.rs`, `src/ui/other_tabs.rs`, `docs/feedback-worker/`):**
  - Added a **Send Feedback** card in the **About** tab with category selector (*Bug Report* / *Feature Request* / *General*), 4-row message editor (`5–2,000` characters with live counter), optional Contact field, privacy-redacted System Info toggle, async submission via Cloudflare Worker → GitHub Issues, automatic clipboard backup, and pre-filled **Report on GitHub** fallback.
- **Single All-in-One `CastPlaySetup.exe` & GitHub Digest Verification (`053ace0`):**
  - Standardized distribution onto a single offline-capable All-in-One `CastPlaySetup.exe` with SHA-256 verification via GitHub release digest.
- **Settings UI Clarifications (`src/ui/settings_tab.rs`):**
  - Renamed `"AirPlay Device Name"` → **`"Set Device Name"`** and `"Zero-CPU Native MP4 Recording"` → **`"Recording"`**.

### 🛠️ What's Fixed (`BUG-01` through `BUG-13`)
- **`BUG-01` — Real-Time Live Desktop Reflection During Drag & Resize:** Triggered immediate redraw & GPU presentation on `HostEvent::Wake`, `WindowEvent::Moved`, and `WindowEvent::Resized` inside Win32's modal move/size loop (which pauses `about_to_wait()`), re-cropping the cached GPU texture against the freshest physical client rect for 1:1 tracking on 60/120/144/240Hz displays.
- **`BUG-02` & `BUG-12` — 100% Bilingual System Tray, Tooltips & Diagnostics:** Retained `item_vol_100` / `item_vol_50` handles on `NativeTray` and localized all 7 tray menu items, all 5 tray tooltip states, coordinator toasts, offline network badges, engine downloader messages, updater errors, and custom wallpaper errors so zero Thai text leaks in English mode.
- **`BUG-03` — 8-Direction Resizable Stream Mode:** Reserved a seamless `6px` logical black resize border inset along the left, right, and bottom edges of the embedded D3D11 video container in Windowed mode (`0px` edge-to-edge in `F11` Full Screen) with instant `VideoHostController::update_layout()` sync inside `window_resized()`.
- **`BUG-04` — Disconnect Modal Closing Animation:** Kept the Disconnect confirmation modal animating through its complete spring close curve before restoring the Direct3D11 video layer on top (`modal_is_visible`).
- **`BUG-05` — Dynamic Settings Bubble Morph & Remembered Window Sizes:** Anchored Settings Bubble Morph to the actual Home Gear button position and preserved user-resized Home and Settings window sizes independently across open/close transitions.
- **`BUG-06` — Independent Per-Tab Scroll Positions:** Assigned distinct `ScrollArea` IDs (`gear_scroll_settings`, `gear_scroll_guide`, `gear_scroll_system`, `gear_scroll_about`, `gear_scroll_licenses`) so switching tabs never inherits stale scroll offsets.
- **`BUG-07` — Click-Safe Settings Cards & Home Drag Threshold:** Stopped empty-area window dragging from hijacking clicks inside Settings cards and added a `5px` movement threshold on Home background drags.
- **`BUG-08` — ColorPicker Hex Format:** Fixed `ColorPicker` showing 8-digit RGBA hex strings instead of standard 6-digit `#RRGGBB`.
- **`BUG-09` — Target Monitor Label Deduplication:** Removed duplicate resolution text in Target Monitor dropdown labels.
- **`BUG-10`, `BUG-11`, `BUG-13` — Responsive Layout, Idle GPU & Debounce:** Improved narrow-window layouts in Stream Topbar and Settings, capped standby Power Orb glow & REC pulse at ~30 FPS to save idle GPU, and debounced `Set Device Name` persistence saves.

---

## [v1.6.3] — 2026-12-25
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.3) · **Commit:** `434b496` · **Assets:** `CastPlaySetup.exe` (`0.83 MB` Web Installer) & `CastPlay-Setup-v1.6.3-Offline.exe` (`55.77 MB`)

### ✨ What's New
- **Native Rust One-Click Web Installer (`crates/castplay-installer` → `CastPlaySetup.exe`, `0.83 MB`):**
  - Built a frameless Windows 11 rounded splash installer (`360×400`, Zero-Wizard / Zero-UAC with embedded `asInvoker` + `PerMonitorV2` manifest, auto Light/Dark theme, live progress bar, cancel & retry).
  - Terminates running instances, downloads SHA-256 verified `CastPlay.exe` and smart-cached `CastPlay-Engine-v1.74.zip` into `%LocalAppData%\Programs\CastPlay`, installs `Update.exe`, creates Desktop & Start Menu shortcuts via COM (`IShellLinkW`), registers clean uninstall under `HKCU\...\Uninstall\CastPlay`, and launches `CastPlay.exe --relaunch`.
- **Full 8-Direction Frameless Resize & Empty-Area Dragging:**
  - Added interactive resizing across all 4 edges and 4 corners (`drag_resize_window` + directional Win32 cursors `EwResize`, `NsResize`, `NwseResize`, `NeswResize`, `min_size` clamping, live DXGI re-crop, persisted `WindowBounds`) plus free dragging from empty side/background areas.
- **Extended `update-manifest.json` Schema (`src/services/updater.rs`):**
  - Added backward-compatible `engine_zip_name`, `engine_sha256`, `web_installer_name`, and `web_installer_sha256` fields for seamless coordination between Fast Binary Swap, Web Installer engine upgrades, and offline fallbacks.

### 🛠️ What's Fixed
- **Zero-Flash Cold-Boot & System Tray Restore (White Window Flash Fix):**
  - Reordered `resumed()` and `HostCommand::Show` so a complete GPU frame is rendered, presented, and flushed at final dimensions **before** `window.set_visible(true)` is ever called, automatically reconfiguring and retrying in-place if DXGI reports `Outdated`/`Lost`.
  - Applied theme-matched `DWMWA_USE_IMMERSIVE_DARK_MODE` and harmonious GPU clear color, moved startup temp cleanup off the UI thread, and replaced the blocking `1200×800` CPU mesh wallpaper render on frame 1 with an instant GPU ambient backdrop + async `480×320` wallpaper loader.
- **Titlebar Maximize Button Removal:**
  - Removed the accidental Maximize button from `draw_standard_titlebar()` (leaving a clean 2-button Minimize `-` / Hide-to-Tray `×` cluster) and disabled Win32 Maximize (`WindowButtons::CLOSE | WindowButtons::MINIMIZE`) while preserving `F11` Full Screen in Stream Mode.
- **Floating TabBar Optical Droplet Proportions (`crates/rust-glass/src/widgets/tab_bar.rs`):**
  - Tightened lifted droplet dimensions from `pill_w + 26 × 82` to `pill_w + 14 × 68`, toned lifted icon/label magnification from `0.16` to `0.10`, and softened press swell while keeping crisp chromatic rim dispersion.

---

## [v1.6.2] — 2026-12-25
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.2) · **Commit:** `c3144b9` · **Installer:** `CastPlay-Setup-v1.6.2.exe` (`55.76 MB`)

### 🛠️ What's Fixed
- **Seamless Silent Installer Auto-Relaunch (`installer/AirPlayReceiver.iss`):**
  - Added a dedicated silent relaunch `[Run]` entry (`--relaunch`, `Flags: nowait runasoriginaluser skipifnotsilent`) alongside the interactive launch (`skipifsilent`), so `/VERYSILENT /NORESTART` updates immediately reopen `CastPlay.exe` with normal non-elevated user privileges without double-launching interactive installs.
- **Forced `%LocalAppData%` Legacy Path Migration (`installer/AirPlayReceiver.iss`):**
  - Set `UsePreviousAppDir=no` and updated `PrepareToInstall` to sweep legacy `{autopf}\CastPlay` and `{autopf}\AirPlay Receiver` directories while preserving `%LocalAppData%\AirPlayReceiver\settings.json`, ensuring every upgraded user receives Zero-UAC Fast Binary Swap going forward.
- **Automatic Temp Update Artifact Cleanup (`src/services/updater.rs`):**
  - Expanded `cleanup_old_binary()` to clean leftover `CastPlay_update_*.exe` and `CastPlay_update_*.tmp` files from both `%TEMP%` and the app directory on startup with non-blocking background retries (verified with 33 passing unit tests).

---

## [v1.6.1] — 2026-12-25
> **Era:** Native Rust + wgpu Liquid Glass · **Tag:** [`v1.6.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.1) · **Commit:** `be2069b` · **Installer:** `CastPlay-Setup-v1.6.1.exe` (`55.76 MB`)

### ⚡ Performance & Stability Improvements
- **Zero-Wakeup Event-Driven System Tray (`src/services/tray.rs`):**
  - Replaced the `50ms` polling thread (`20 wakeups/sec`) with pure push callbacks (`TrayIconEvent::set_event_handler` + `MenuEvent::set_event_handler`), achieving **0 idle CPU wakeups/sec**.
- **Zero-Allocation DXGI Ping-Pong Buffers & Tray Sleep (`src/desktop_capture.rs`, `src/main.rs`):**
  - Added ping-pong RGBA `Vec<u8>` buffer recycling between `DesktopCapture` and `rust-glass` to eliminate per-frame heap allocations during 144Hz–240Hz dragging.
  - Immediately releases `IDXGIOutputDuplication` and parks the capture thread on a `Condvar` (**0 wakeups/sec**) when hidden to the System Tray (`--minimized` or Close button), and skips UI layout while hidden.
- **Windows Named Mutex Single-Instance Guard (`src/main.rs`):**
  - Added `Local\CastPlay_SingleInstance_Mutex_v1` so duplicate launches focus the running window instead of spawning duplicates, while coordinating cleanly with Auto-Updater `--relaunch` handoffs.

### 🛠️ What's Fixed
- **Hardened Zero-UAC Auto-Updater (`src/services/updater.rs`, `src/coordinator.rs`):**
  - Split HTTP timeouts between the GitHub Releases API JSON request and CDN asset downloads (`update-manifest.json` / `SHA256SUMS.txt`), with automatic `SHA256SUMS.txt` fallback and manifest version validation.
  - Enforced a deterministic teardown order: download & verify SHA-256 live → stop `uxplay.exe` & restore sleep state → atomic binary swap (`CastPlay.exe` → `CastPlay.exe.old`) with rollback on failure → drop `DesktopCapture`, destroy `NativeTray`, release Named Mutex → spawn updated binary.
  - Added non-blocking background backoff retries to clean up `CastPlay.exe.old` when Windows briefly holds file locks during handoff.
- **DXGI Recovery After Sleep / DPI / Monitor Changes:**
  - Hardened automatic recovery on `DXGI_ERROR_ACCESS_LOST`, monitor resolution/DPI changes, and Windows Sleep/Hibernate wakeups with progressive backoff, plus fixed first-frame static desktop detection.
- **Zero-Warning Code Hygiene:**
  - Removed all `#[allow(dead_code)]` suppressions, purged dead Tauri/WebView2 helpers and unused `base64` crate, eliminated production `.expect()` panics, and expanded tests to **32 passing unit & lifecycle tests** with **0 clippy warnings**.

---

## [v1.6.0] — 2026-12-25
> **Era:** Native Rust + wgpu Liquid Glass (Major Rewrite #2) · **Tag:** [`v1.6.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.6.0) · **Commits:** `3b077cc`..`65e951c` (8 commits: Phases 1–5 + Native `rust-glass` Migration) · **Installer:** `CastPlay-Setup-v1.6.0.exe` (`55.75 MB`)

### ✨ What's New
- **100% Native Rust + `wgpu` Liquid Glass Engine (`crates/rust-glass`, `271551f`):**
  - Replaced Tauri v2 + WebView2 + React entirely with a custom Native Rust GPU-rendered UI (`wgpu` + `winit` + `cosmic-text`) — zero WebView2 RAM overhead, native 120Hz/144Hz/240Hz pacing, and 0% idle GPU usage.
- **Live Behind-Window Desktop Refraction (`src/desktop_capture.rs`):**
  - Captures and optically refracts the live Windows desktop behind CastPlay in real time via `IDXGIOutputDuplication` + `WDA_EXCLUDEFROMCAPTURE`, with automatic GDI fallback and toggleable Capture-Safe / custom wallpaper mode for screen recording & screen sharing.
- **iOS 26 Spring Morphing UI & Floating Optical TabBar:**
  - GPU-driven spring morphing between Compact Home (`440×540`) and Settings (`820×620`) with a floating bottom-center optical BLOB TabBar and real corner chromatic dispersion.
- **Native Windows System Tray & `--minimized` Silent Auto-Start:**
  - Built-in `tray-icon` + `muda` tray menu, Windows Startup `--minimized` launch, and embedded app icon & Win32 version resources (`winresource`).
- **Phase 1 — Diagnostic Log Ring Buffer & Mirroring-Only Smart Sleep (`3b077cc`):**
  - Bounded Rust ring buffer recording app lifecycle, mDNS, power, audio, updater, and `uxplay.exe` events with automatic PIN & user-path redaction, plus one-click **Copy Diagnostic Report** in **About**.
  - Dedicated Win32 thread calling `SetThreadExecutionState` to block display/system sleep **only while actively mirroring** (standby allows normal Windows sleep).
- **Phase 2 — Stream Mute & Synced WASAPI2 Volume Slider (`0457895`):**
  - Extended Windows WASAPI2 (`ISimpleAudioVolume`) with instant **Mute** (`M` shortcut) and a persistent Volume Slider synced live between Stream Toolbar and System Tray.
- **Phase 3 — Window Bounds Persistence & Multi-Monitor Target Selector (`c9057c2`):**
  - Saves window size & coordinates to `%LocalAppData%\AirPlayReceiver\settings.json` (500ms debounced) with off-screen monitor recovery, and lets users select which Windows monitor opens Mirror / Full Screen sessions.
- **Phase 4 — Live Session / REC Timers, Notifications & Recent Devices (`0c085f3`):**
  - Real-time session duration and `REC mm:ss` badges, optional connection notifications/chime, and persistent Recent Devices history (up to 10 Apple devices).
- **Phase 5 — Discord-Style Zero-UAC Auto-Updater & `%LocalAppData%` Install (`e262530`):**
  - Migrated Inno Setup install root to `%LocalAppData%\Programs\CastPlay` (cleaning up legacy `Program Files\CastPlay` while keeping Firewall rules and `settings.json`).
  - Added non-blocking GitHub Releases update checking with mandatory SHA-256 verification, fast in-place binary swap (`CastPlay.exe` → `CastPlay.exe.old`), silent installer fallback, and manual **Check Updates**.

---

## [v1.5.0] — 2026-12-22
> **Era:** Rust + Tauri v2 + React (Major Rewrite #1) · **Tag:** [`v1.5.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.5.0) · **Commits:** `15f812c`..`e6b573e` · **Installer:** `CastPlay-Setup-v1.5.0.exe` (`53.27 MB` / `~55.9 MB`)

### ✨ What's New
- **Full Backend Rewrite from .NET 9 / WPF to Rust + Tauri v2 + Tokio Async:**
  - Replaced the self-contained .NET runtime with a compiled Rust backend and React + TypeScript frontend, slashing the Windows installer from **`~119 MB`** (`v1.4.1`) / **`~142 MB`** (`v1.0.0`) down to **`~55 MB`** (over **53% reduction**).
- **Windows Job Object Process Supervision:**
  - Bound `uxplay.exe` inside a Win32 Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) guaranteeing zero orphaned background media processes even on unexpected crashes.
- **Unified Morphing Liquid Glass Window:**
  - Introduced real Win32 Acrylic translucency with a continuous 4-level opacity slider and unified morphing layout.
- **Explicit Network Adapter Selection & Rust mDNS (`mdns-sd`):**
  - Added network interface selector (`LAN` / `Wi-Fi` / `VPN`) with adapter-bound Rust mDNS broadcasting to solve multi-adapter and VPN discovery failures.
- **Bilingual Thai / English UI & Built-in How-to-Use Guide:**
  - Full Thai and English localization with automatic Windows locale detection, plus interactive onboarding guide and README showcase (`README.md` / `README.th.md`).
- **Seamless `v1.4.1` Settings Migration:**
  - Preserved and migrated `%LocalAppData%\AirPlayReceiver\settings.json` automatically, carrying forward 4-digit Access PIN, Zero-CPU MP4 recording, and Auto-Crop screenshot support.

---

## [v1.4.1] — 2026-12-20
> **Era:** .NET 9 / WPF (Final Legacy WPF Snapshot) · **Tag:** [`v1.4.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.4.1) · **Commit:** `00bc48a` · **Installer:** `CastPlay-Setup-v1.4.1.exe` (`113.69 MB` / `~119 MB`)

### ✨ What's New
- **4-Digit Access PIN Protection (`Models/AirPlaySettings.cs`, `Services/UxPlayService.cs`):**
  - Added configurable 4-digit AirPlay Access PIN (`0001`–`9999`, disallowing `0000`) with strict validation/normalization and **Remember Trusted Devices** option.
- **Zero-CPU Native MP4 Recording:**
  - Added native H.264/HEVC MP4 stream recording directly via UxPlay/GStreamer pipeline into `Videos\CastPlay` (with `Downloads\CastPlay` fallback).
- **Video Rotation & Smart Screen Sleep (`Services/PowerSleepService.cs`):**
  - Added `0° / 90° / 180° / 270°` video rotation normalization and Win32 power-sleep prevention while mirroring.
- **Now Playing Metadata & Cover Art (`Models/NowPlayingInfo.cs`):**
  - Added AirPlay Audio-Only track metadata and album cover art display without affecting Screen Mirroring pipelines.
- **CastPlay Branding & Upgraded Icons:**
  - Updated icons (`Assets/app.ico`, `Assets/app.png`), Volume Mixer branding to **`CastPlay`**, and finalized the `.NET 9 / WPF` codebase before migrating to Rust.

### 🛠️ What's Fixed
- **Realtime Audio Stutter / Overflow Fix (`Services/UxPlayService.cs`):**
  - Stopped passing `-vsync no` (which forced `wasapi2sink sync=false` and caused audio stutter/overflow), replacing it with a `45ms` pre-buffer queue and WASAPI2 low-latency `0.12s` audio tuning.
- **mDNS TXT Record Collision Fix:**
  - Delegated DNS-SD directly to UxPlay `1.74` when appropriate to avoid duplicate C# mDNS TXT record collisions.
- **Orphaned Snapshot & Metadata Temp Cleanup:**
  - Added `CleanupOrphanedSnapshotDirectories()` and `CleanupOrphanedMetadataDirectories()` on startup/teardown.

---

## [v1.2.0 – v1.4.0] — 2026-12-08 to 2026-12-20
> **Era:** .NET 9 / WPF *(Historical Installer Milestones — intermediate commits consolidated into `v1.4.1`)*

### ✨ Milestones
- **Rebrand: `AirPlayReceiver` → `CastPlay`:** Renamed the product, executables, installer (`CastPlay-Setup-v1.2.0.exe` onward), and UI branding to **CastPlay**.
- **Installer Footprint Optimization:** Trimmed bundled `.NET 9` / engine packaging from **`~143 MB`** (`v1.2.0` / `v1.2.1`) down to **`~119 MB`** (`v1.3.0` – `v1.4.0`).
- **Feature Staging:** Iteratively built and tested PIN protection, MP4 recording, video rotation, PowerSleepService, and Now Playing audio UI leading into the finalized `v1.4.1` snapshot.

---

## [v1.1.3] — 2026-12-08
> **Era:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.3`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.3) · **Commit:** `beb829f`

### ✨ What's New & 🛠️ Fixed
- **High-Resolution Auto-Cropped Pause Frame (`Views/DisplayWindow.xaml.cs`):** Upgraded the Pause freeze-frame overlay to use the same high-resolution auto-cropped capture pipeline as Screenshot, eliminating blurry stretched frames and black bars while paused.
- **Theme-Aware `DisplayWindow` UI (`Views/DisplayWindow.xaml`):** Fixed Light/Dark theme mismatches on the streaming toolbar and display controls so controls stay readable across both Windows themes.

---

## [v1.1.2] — 2026-12-08
> **Era:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.2`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.2) · **Commit:** `59c73e1`

### ✨ What's New & 🛠️ Fixed
- **Auto-Crop Black Bars (`Views/DisplayWindow.xaml.cs`):** Added automatic letterbox/pillarbox black-border detection and cropping when capturing mirrored iPhone/iPad screens.
- **High-Resolution Screenshot Capture:** Improved screenshot capture fidelity so saved images preserve native AirPlay stream sharpness instead of downscaled window pixels.

---

## [v1.1.1] — 2026-12-08
> **Era:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.1`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.1) · **Commit:** `c05156c`

### ✨ What's New
- **Pause Freeze-Frame (`Views/DisplayWindow.xaml`, `Views/DisplayWindow.xaml.cs`):** Added a Pause button & freeze-frame viewer in the mirroring display window to hold any frame on screen.
- **One-Click Screenshot to `Downloads`:** Added a Screenshot button in `DisplayWindow` that saves PNG snapshots directly into the user's `Downloads` folder.

### 🛠️ What's Fixed
- **Dark Mode Card Font Contrast (`MainWindow.xaml`):** Fixed illegible dark-on-dark card text colors when Windows Dark Mode was active.

---

## [v1.1.0] — 2026-12-07
> **Era:** .NET 9 / WPF (`AirPlayReceiver`) · **Tag:** [`v1.1.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.1.0) · **Commit:** `ce812ba`

### ✨ What's New
- **Single-Instance Application Guard (`App.xaml.cs`):** Prevented multiple receiver instances from colliding on AirPlay ports (`7000`–`7100`); re-opening the app brings the active window to the foreground.
- **Windows Volume Mixer Branding (`Services/AudioSessionBrandingService.cs`):** Added Windows Core Audio (`WASAPI`) session branding so the AirPlay audio stream displays the app's name and icon cleanly in the Windows Volume Mixer instead of raw `uxplay.exe`.
- **Liquid Glass Tray Flyout (`Views/TrayFlyoutWindow.xaml`):** Redesigned the System Tray popup flyout with frosted glass aesthetics and quick controls.
- **About Me & Project Info (`MainWindow.xaml`):** Added creator credits and version details inside the main window.

### 🛠️ What's Fixed
- **mDNS Discovery Reliability (`Services/AirPlayMdnsBroadcaster.cs`, `Services/UxPlayService.cs`):** Improved AirPlay mDNS service advertisement stability and recovery across network reconnects.

---

## [v1.0.0] — 2026-12-06
> **Era:** .NET 9 / WPF (`AirPlayReceiver` — Initial Public Release) · **Tag:** [`v1.0.0`](https://github.com/Goichi24/CastPlay/releases/tag/v1.0.0) · **Commit:** `91925e7` · **Installer:** `AirPlayReceiver-Setup.exe` (`~142 MB`)

### ✨ Initial Release Features
- **AirPlay Screen Mirroring & Audio-Only Receiver:** Built the first working Windows AirPlay receiver shell in **C# / .NET 9 / WPF** wrapping the external **UxPlay + GStreamer** media engine (`Services/UxPlayService.cs`).
- **Native Embedded Video Host (`Controls/NativeVideoHost.cs`, `Views/DisplayWindow.xaml`):** Embedded the hardware-accelerated video surface directly inside a dedicated WPF display window supporting Windowed, Full Screen, and Always-on-Top modes.
- **Core Settings & Persistence (`Models/AirPlaySettings.cs`, `Services/SettingsService.cs`):** Supported custom AirPlay device name, resolution (`1920×1080`), 60 FPS, HEVC toggle, Smooth Buffer mode, fixed TCP/UDP ports, Windows Startup toggle, and Light/Dark/System themes saved to `%LocalAppData%\AirPlayReceiver\settings.json`.
- **System Diagnostics, mDNS & Auto-Firewall Setup:** Included `AirPlayMdnsBroadcaster`, `SystemCheckService`, `EngineInstallerService`, `TrayIconService`, and an **Inno Setup** installer (`installer/AirPlayReceiver.iss`) with automatic Windows Firewall configuration.

---

<div align="center">
  <sub>Maintained by <b>By.Goichi24</b> · <a href="../README.md">Back to README</a> · <a href="PATCH_NOTES.th.md">อ่านฉบับภาษาไทย</a></sub>
</div>
