# Changelog

All notable milestones in the evolution of **CastPlay** (originally **AirPlayReceiver**).

> Looking for the complete **Development History, Patch Notes & What's Fixed** log (with commit breakdowns, bug IDs, and Thai/English versions)?
> See **[docs/PATCH_NOTES.md](docs/PATCH_NOTES.md)** (English) or **[docs/PATCH_NOTES.th.md](docs/PATCH_NOTES.th.md)** (ภาษาไทย).

---

## [v1.7.5] — 2026-12-29
### Bug Fixes (Cold Boot, Audio Stutter, Curved Stream Bar, Animations, Disconnect & 100% Clear Glass) + Customizable Glass/Performance UI
- **Cold Boot Black Window Fix (`crates/rust-glass/src/app.rs`, `crates/rust-glass/src/gpu/mod.rs`):**
  - Applied frameless popup window styling before `set_visible(true)`, added `Renderer::invalidate()`, presented a fresh visible frame with explicit `IDCompositionDevice::Commit()`, and scheduled two cold-boot DWM safety commits so fresh Windows boots and System Tray restores never stall on a black window.
- **Audio Stuttering & Reconnect Silence Fix — Zero Video Latency Impact (`src/services/uxplay.rs`, `src/coordinator.rs`):**
  - Re-tuned ONLY the GStreamer WASAPI2 audio pipeline (`-as` / `-al`) while keeping `d3d11videosink` and Fast Realtime `-vsync no` video latency 100% untouched.
  - Removed stalling `min-threshold-time=120000000`, removed `leaky=downstream` audio drops, removed unstable `low-latency=true` / `processing-deadline=0` WASAPI2 flags, and tuned stable ring-buffer / `slave-method=skew` / `alignment-threshold` / `drift-tolerance` / `continue-on-error=true`.
  - Removed `-nohold` so an incoming second Apple device cannot hijack and crash an active mirroring session, re-applied WASAPI2 audio controls on every stream start, and added a silent clean pipeline refresh after completed sessions so audio never drops out on reconnect or device switches.
- **Compact Curved Stream Top Bar (`src/ui/stream_view.rs`, `crates/rust-glass/src/widgets/button.rs`, `crates/rust-glass/src/widgets/slider.rs`, `src/services/native_window.rs`):**
  - Redesigned the Stream Mode Top Bar as a compact `32px` concentric Liquid Glass capsule (`42px` total band) with `.compact()` (`24px`) controls and scale-matched volume slider height so buttons sit dead-center inside the pill and never overflow the `28px` rounded window corners.
- **Restored Hardware Window Animations (`crates/rust-glass/src/app.rs`, `src/main.rs`, `src/coordinator.rs`):**
  - Added GPU DirectComposition scale/glide/opacity transitions for **Open / Restore**, **Minimize**, and **Close / Hide**, plus spring `BoundsMorph` expand/shrink animations when entering **Stream Mode** and disconnecting back to **Home** (separating `display_gear_open` from the Disconnect modal so Disconnect always animates smoothly back to Home).
- **Complete AirPlay Disconnect & Exit Cleanup (`src/coordinator.rs`, `src/services/uxplay.rs`, `src/services/native_window.rs`, `src/ui/home.rs`, `src/ui/stream_view.rs`):**
  - Sends `WM_CLOSE` to GStreamer's D3D11 video window + graceful stop signal + mDNS Goodbye (TTL=0) + 1.05s port cooldown on Disconnect, disconnects cleanly when closing from Stream Mode, and prevents background tasks from spawning new `uxplay.exe` processes during exit.
- **100% Clear ("Ultra-Clear") Glass Material Refinement (`src/main.rs`, `crates/rust-glass/src/ui.rs`):**
  - Calibrated `0%` transparency ("ใสสุด" / Clear) with crystal-clear luminance ranges, subtle frosted shimmer, thin luminous specular edge highlights matching the Liquid Glass Slider Pill, and translucent card opacity.
- **New Features & UI/UX Improvements (`src/models.rs`, `src/ui/settings_tab.rs`, `crates/rust-glass`):**
  - **Master Glass Effect Toggle:** Turn all GPU Liquid Glass refraction/blur & DXGI capture ON or OFF independently (default: ON) for 100% maximum smoothness when desired.
  - **Separated Settings Categories:** Cleanly split Settings into **Quality & Performance (`คุณภาพและประสิทธิภาพ`)** and **Appearance & Customization (`การตกแต่งโปรแกรม`)** with remembered last section.
  - **Apply Accent Color to All Settings Icons:** Dedicated toggle in Accent Color to tint all Settings row icons with your chosen Accent Color or keep default colors.
  - **Independent Mini Glass Slider & Liquid Droplet Customization:** Decoupled `MiniSliderOptics` (7 controls + 4 presets + live interactive preview + toggle for Sliders, Toggles & Segmented Pills) from `DropletOptics` (12 controls + 4 presets + toggle for the Floating TabBar).
  - **Window & App Animations Toggle:** Dedicated switch to enable or disable Open, Minimize, Close, and Window Expand/Morph animations.
  - **Smooth Buffer as Default Main Mode + Fast Realtime Mode Toggle:** Made Smooth Buffer the default main engine and replaced the switch with **Fast Realtime Mode** (OFF by default, backward-compatible with existing `settings.json`).

---

## [v1.7.0] — 2026-12-28
### Liquid Glass Droplet Lab, Seamless Multi-Monitor Drag, Custom Save Folder, Scroll Volume & Tab Memory
- **Liquid Glass Droplet Lab & Hardware-Matched iOS 26 Optics (`src/models.rs`, `src/main.rs`, `src/ui/settings_tab.rs`, `crates/rust-glass`):**
  - Calibrated lifted TabBar / Slider / Toggle / Segmented droplets to real iOS 26 hardware optics (100% crystal-clear center, delicate corner-focused prism dispersion, tight top/bottom meniscus pinch, and fluid 100% liquidity bounce).
  - Added a collapsible **Liquid Glass Droplet Lab** in Settings with **12 fine-grained optical sliders** (Rainbow Prism, Corner Prism Focus, Edge Refraction, Bezel Width, Meniscus Pinch, Icon Rim Warp, Convex Magnify, Droplet Size, Specular Rim Glow, Dark Contact Edge, Inner Frost, Jelly Liquidity), **4 Quick Presets** (`iOS 26`, `Crystal`, `Prism`, `Jelly`), and one-click Reset.
- **Seamless Multi-Monitor & Mixed-DPI Window Dragging (`src/main.rs`, `src/desktop_capture.rs`, `crates/rust-glass/src/app.rs`):**
  - Migrated frameless window dragging (Titlebar, Stream Topbar, and Home background drag) to smooth non-modal `ManualWindowDrag` with fractional cursor anchoring so dragging works reliably across all monitors, negative coordinates, and mixed-DPI displays without Win32 modal `WM_SYSCOMMAND` lockups.
  - Added virtual-desktop seam bridging (`capture_gdi_window_region`), UV overlap guards, and clean `ScaleFactorChanged` swapchain/DirectComposition invalidation to eliminate edge-clamping streaks and glitches when dragging across monitors.
- **Custom Save Folder for Screenshots & Recordings + Security Validation (`src/models.rs`, `src/services/screenshot.rs`, `src/services/uxplay.rs`, `src/coordinator.rs`, `src/ui/mod.rs`, `src/ui/settings_tab.rs`):**
  - Added `custom_save_dir` in `AirPlaySettings` (backward-compatible default `""` preserving `Downloads` for Screenshots and `Videos\CastPlay` for Recordings) with native Windows `IFileOpenDialog` folder picker, path validation (rejects relative paths, null bytes, control chars, and device prefixes), write-probe checks, and safe localized fallback to defaults.
- **One-Click Open Output Folder (`src/services/screenshot.rs`, `src/ui/settings_tab.rs`, `src/ui/stream_view.rs`):**
  - Added safe `open_folder_in_explorer()` (`explorer.exe` with separate path argument, never `cmd /c`) accessible from Settings, a compact Folder icon button with bilingual hover tooltip on the Stream Mode Topbar, and helpful hints after taking a screenshot (`S`) or finishing a recording.
- **Scroll Wheel Volume Control on Stream Topbar (`src/ui/stream_view.rs`):**
  - Scrolling over the Mute / Volume slider cluster adjusts `stream_volume` in ±5% steps (`0..=100%`) with immediate UI readout, WASAPI2 audio application, System Tray sync, and 400ms debounced persistence.
- **Remember Last Settings Tab (`src/models.rs`, `src/ui/mod.rs`, `src/ui/home.rs`, `src/ui/stream_view.rs`, `src/main.rs`):**
  - Persists and restores the last active `GearTabId` (`last_settings_tab`) across closing/reopening Settings and app restarts, defaulting cleanly to `Settings` if missing or unknown.

---

## [v1.6.55] — 2026-12-27
### DirectComposition 28px Rounded Glass, 144Hz–240Hz UV Drag, Spring Morph & Safe Patch Fixes
- **DirectComposition GPU Anti-Aliased 28px Rounded Corners (`19facd1`, `f29876a`, `41bf2da`):**
  - Migrated the frameless window to pure `WS_POPUP` backed by Windows **DirectComposition** (`CompositionVisual` + `WS_EX_NOREDIRECTIONBITMAP`) with deeply rounded `28px` iOS 26 corners, anti-aliased Liquid Glass rim, smooth 8-way resize, and removed redundant outer border strokes / sharp DWM corner triangles.
- **Zero-Copy Full-Monitor UV Drag & Mailbox Present (`a674cbf`):**
  - Switched live desktop glass refraction during dragging to zero-copy full-monitor UV sampling with `PresentMode::Mailbox` for smooth **144Hz–240Hz** window movement.
- **Synchronized Spring Expand/Shrink Morph (`18674cc`):**
  - Synchronized OS window expand/shrink resizing with the internal spring morph animation between Home and Settings.
- **Feedback Worker Production Wiring & Rate-Limit Fix (`c3d1ad0`, `2be62ec`):**
  - Wired the live Cloudflare Worker endpoint for in-app feedback and fixed `docs/feedback-worker/worker.js` to count rate limits only after GitHub issue creation succeeds.
- **Windows 10 VM / WARP Software-Adapter Black-Screen Fix (`crates/rust-glass/src/gpu/mod.rs`, `crates/rust-glass/src/app.rs`):**
  - Added `Gpu::is_software_adapter()` pre-window check so CPU/WARP adapters (e.g. VMware Workstation Windows 10 or PCs without DX12/Vulkan drivers) automatically bypass `DirectComposition` (`CompositionVisual` + `WS_EX_NOREDIRECTIONBITMAP`) and fall back to a standard `HWND` swapchain with GDI `CreateRoundRectRgn` rounded corners and `Quality::Low`, while hardware GPUs keep full anti-aliased `DirectComposition` 28px rounded corners.
- **Default Wallpaper Preset (`src/wallpaper.rs`, `src/models.rs`, `src/ui/mod.rs`):**
  - Changed the default first-run built-in wallpaper preset from `Sequoia Aurora` to **`Obsidian Studio`** (`DEFAULT_WALLPAPER_PRESET_INDEX = 3`), preserving saved indices for existing users.
- **Settings UI Alignment & Accent Color Polish (`src/ui/settings_tab.rs`, `crates/rust-glass/src/widgets/color_picker.rs`):**
  - Matched the **Upload PNG/JPG** (`เลือกรูป PNG/JPG`) button's exact width and Regular height to the wallpaper preset selector (`ComboBox`).
  - Added `.size(f32)` to `ColorPicker`, enlarged the custom Accent Color picker swatch (`32px`) slightly above the recommended preset swatches (`26px`), and added clean horizontal separation (`12px` extra gap) from the recommended presets.

---

## [v1.6.5] — 2026-12-25
### Real-Time Drag/Resize Desktop Refraction, 8-Direction Stream Mode Resize, 100% Bilingual Tray & In-App Feedback System
- **Real-Time Live Windows Desktop Reflection During Drag & Resize (`crates/rust-glass/src/app.rs`, `src/desktop_capture.rs`, `src/main.rs` — BUG-01):**
  - Triggered immediate redraw & GPU frame presentation on `HostEvent::Wake`, `WindowEvent::Moved`, and `WindowEvent::Resized` even while inside Win32's modal move/size loop (which blocks `about_to_wait()`), and re-cropped the cached GPU desktop texture against the freshest physical client rect with reduced poll latency so behind-window glass tracks 1:1 on 60/120/144/240Hz displays.
- **100% Bilingual System Tray, Tooltips, Toasts & Diagnostics (`src/services/tray.rs`, `src/coordinator.rs`, `src/models.rs`, `src/services/engine_installer.rs`, `src/ui/mod.rs` — BUG-02 & BUG-12):**
  - Retained `item_vol_100` and `item_vol_50` on `NativeTray` and translated all 7 menu items (`Volume: 100%` / `Volume: 50%` in EN; `ระดับเสียง: 100%` / `ระดับเสียง: 50%` in TH) plus all 5 System Tray tooltip states immediately from `setup()`.
  - Localized all coordinator toasts, errors, offline network labels, engine download progress, updater errors, and custom wallpaper errors so zero Thai text leaks in English mode.
- **8-Direction Resizable Stream Mode (`src/services/native_window.rs`, `src/main.rs`, `src/ui/stream_view.rs` — BUG-03):**
  - Reserved a seamless `6px` logical black resize border inset along left, right, and bottom edges of the embedded Direct3D11 video container in Windowed mode (`0px` edge-to-edge in `F11` Full Screen) so all 8 resize directions work natively with directional cursors, and synced `VideoHostController::update_layout()` immediately inside `window_resized()`.
- **UI, Animation, Layout & Performance Polish (BUG-04 through BUG-13):**
  - Kept the Disconnect confirmation modal animating through its full spring close transition before restoring the Direct3D11 video layer on top (`modal_is_visible`).
  - Anchored Settings Bubble Morph dynamically from the actual Home Gear button position and preserved user-resized Home and Settings window dimensions across open/close transitions.
  - Separated Settings tab `ScrollArea` IDs (`gear_scroll_settings`, `gear_scroll_guide`, `gear_scroll_system`, `gear_scroll_about`, `gear_scroll_licenses`) so switching tabs never inherits stale scroll offsets.
  - Prevented free background dragging from hijacking clicks inside Settings cards and added a `5px` drag threshold on Home empty-area drags.
  - Fixed `ColorPicker` displaying 8-digit RGBA hex to 6-digit `#RRGGBB`, removed duplicate resolution text in Target Monitor labels, debounced `Set Device Name` saves, capped standby Power Orb glow & REC pulse at ~30 FPS, and improved narrow-window responsive layouts across Stream Topbar and Settings.
- **Settings UI Renaming (`src/ui/settings_tab.rs`):**
  - Renamed `"AirPlay Device Name"` to **`"Set Device Name"`** and `"Zero-CPU Native MP4 Recording"` to **`"Recording"`**.
- **In-App Feedback System (`src/services/feedback.rs`, `src/ui/other_tabs.rs`, `docs/feedback-worker/`):**
  - Added a **Send Feedback** card in the About tab with category selection (Bug Report / Feature Request / General), 4-row message editor (5–2,000 chars with live counter), optional Contact field, privacy-redacted System Info toggle, async submission via Cloudflare Worker → GitHub Issues (`Goichi24/CastPlay`), automatic clipboard preservation + **Report on GitHub** pre-filled fallback, and ready-to-deploy `docs/feedback-worker/worker.js` + `README.md`.

---

## [v1.6.3] — 2026-12-25
### Cold-Boot White Window Fix, Frameless Edge Resize/Drag, Compact TabBar & One-Click Web Installer (`CastPlaySetup.exe`)
- **Zero-Flash Cold-Boot & System Tray Restore (`crates/rust-glass/src/app.rs`, `src/main.rs`, `src/desktop_capture.rs`):**
  - Reordered window startup (`resumed()`) and tray restore (`HostCommand::Show`) so a complete GPU frame is rendered, presented, and flushed at the window's final dimensions **before** `window.set_visible(true)` is ever called, automatically reconfiguring and retrying in-place if the DXGI swapchain reports `Outdated`/`Lost` on cold boot.
  - Set theme-matched DWM window chrome (`DWMWA_USE_IMMERSIVE_DARK_MODE`) and harmonious initial GPU clear color, moved startup temp-file cleanup off the UI thread, and replaced the synchronous `1200×800` CPU mesh wallpaper render on frame 1 with an instant GPU ambient backdrop + asynchronous background wallpaper loading (`480×320`).
- **Streamlined Window Controls, 8-Direction Resize & Free Side Dragging (`src/ui/home.rs`, `src/ui/mod.rs`, `src/main.rs`, `crates/rust-glass`):**
  - Removed the accidental Maximize button from `draw_standard_titlebar()` (balanced 2-button Minimize `-` and Hide-to-Tray `×` cluster) and disabled the Win32/winit Maximize button (`WindowButtons::CLOSE | WindowButtons::MINIMIZE`) while preserving `F11` Full Screen mode during AirPlay streaming.
  - Added full 8-direction frameless interactive resizing across all 4 edges and 4 corners (`drag_resize_window` + directional resize cursors `EwResize`, `NsResize`, `NwseResize`, `NeswResize`, `min_size` enforcement, live `DesktopCapture` re-crop, and persisted `WindowBounds`), plus free window dragging from empty side/background areas on both Home and Settings.
- **Refined Floating TabBar Optical Droplet (`crates/rust-glass/src/widgets/tab_bar.rs`):**
  - Tightened the lifted optical glass droplet from `pill_w + 26 × 82` to `pill_w + 14 × 68`, toned lifted icon/label magnification from `0.16` to `0.10`, and softened bar press swell while retaining crisp iOS 26 refraction and chromatic rim dispersion.
- **Native Rust One-Click Web Installer (`crates/castplay-installer` → `CastPlaySetup.exe`, `0.83 MB`):**
  - Built a lightweight, zero-dependency-bloat native Win32 installer (**Zero-Wizard / Zero-UAC** with embedded `asInvoker` + `PerMonitorV2` manifest, Windows 11 rounded splash UI, automatic Light/Dark theme, live progress bar, cancel & retry handling).
  - Automatically terminates running instances, fetches the latest GitHub Release + `update-manifest.json` (with `SHA256SUMS.txt` fallback), strictly verifies SHA-256 before installing `CastPlay.exe` and smart-cached `CastPlay-Engine-v1.74.zip` into `%LocalAppData%\Programs\CastPlay`, copies itself to `Update.exe`, creates Desktop & Start Menu shortcuts via COM (`IShellLinkW`), registers `HKCU\...\Uninstall\CastPlay` for Windows Installed Apps (`Update.exe --uninstall`, preserving `settings.json` unless `--purge-data`), and launches `CastPlay.exe --relaunch`.
- **Upgraded Seamless Auto-Updater & Extended `update-manifest.json` (`src/services/updater.rs`):**
  - Added optional backward-compatible `engine_zip_name`, `engine_sha256`, `web_installer_name`, and `web_installer_sha256` fields to `UpdateManifest`, and upgraded `select_update_plan()` + `prepare_staged_update()` to seamlessly coordinate Fast Binary Swap, Zero-UAC Web Installer engine upgrades, and offline installer fallbacks.

---

## [v1.6.2] — 2026-12-25
### Seamless Silent Installer Auto-Relaunch, Forced `%LocalAppData%` Migration & Temp Cleanup
- **Inno Setup Silent Auto-Relaunch & Legacy Migration (`installer/AirPlayReceiver.iss`):**
  - Added `UsePreviousAppDir=no` so upgrading from legacy `C:\Program Files\AirPlay Receiver` or `C:\Program Files\CastPlay` installs always migrates cleanly to `%LocalAppData%\Programs\CastPlay` (unlocking Zero-UAC Fast Binary Swap updates from `v1.6.2` onward).
  - Updated `PrepareToInstall` to sweep away both `{autopf}\CastPlay` and `{autopf}\AirPlay Receiver` while keeping `%LocalAppData%\AirPlayReceiver\settings.json` intact.
  - Added a dedicated `[Run]` silent relaunch entry (`--relaunch`, `Flags: nowait runasoriginaluser skipifnotsilent`) alongside the interactive post-install launch (`Flags: nowait postinstall runasoriginaluser skipifsilent`), ensuring `/VERYSILENT /NORESTART` auto-updates immediately reopen `CastPlay.exe` with normal non-elevated user privileges without double-launching interactive installs.
- **Automatic Temp Update Artifact Cleanup (`src/services/updater.rs`):**
  - Upgraded `cleanup_old_binary()` to sweep leftover `CastPlay_update_*.exe` and `CastPlay_update_*.tmp` files from both `%TEMP%` and the `CastPlay.exe` directory on startup (best-effort, non-blocking background retry if a closing installer briefly holds a file lock).
  - Added unit test coverage verifying deletion of stale updater artifacts while preserving unrelated files and directories.

---

## [v1.6.1] — 2026-12-25
### Native Rust Backend Stability, Zero-Wakeup Idle Optimization & Hardened Zero-UAC Auto-Updater
- **Hardened Zero-UAC Auto-Updater (`src/services/updater.rs`, `src/coordinator.rs`):**
  - Split HTTP timeouts between the GitHub Releases API JSON request and the `update-manifest.json` / `SHA256SUMS.txt` asset fetches (preventing CDN redirects from starving startup checks), with automatic `SHA256SUMS.txt` fallback and manifest version validation.
  - Refactored update application into a deterministic teardown sequence: downloads & verifies SHA-256 while live, cleanly terminates `uxplay.exe` and restores power-sleep state, performs atomic binary swap (`CastPlay.exe` → `CastPlay.exe.old`) with automatic rollback on error, then drops `DesktopCapture`, removes the `NativeTray` icon, and releases the single-instance Named Mutex **before** spawning the new binary.
  - Upgraded startup `CastPlay.exe.old` cleanup with non-blocking background backoff retries so the previous binary is deleted automatically even if Windows briefly holds a file lock during process handoff.
- **Event-Driven System Tray (`src/services/tray.rs`):**
  - Replaced the `50ms` background polling thread (`20 wakeups/sec`) with pure push callbacks (`TrayIconEvent::set_event_handler` + `MenuEvent::set_event_handler`), achieving **0 idle CPU wakeups** while keeping instant left-click, right-click, menu, and double-click response.
- **DXGI Desktop Capture & UI Loop (`src/desktop_capture.rs`, `src/main.rs`, `crates/rust-glass`):**
  - Added ping-pong RGBA `Vec<u8>` buffer recycling between `DesktopCapture` and `rust-glass` to eliminate per-frame heap allocations during 144Hz–240Hz window drags.
  - Immediately releases `IDXGIOutputDuplication` and parks the capture thread on a `Condvar` (**0 wakeups/sec**) when hidden to the System Tray (`--minimized` or Close button), and skips UI layout while hidden.
  - Improved automatic DXGI recovery on `DXGI_ERROR_ACCESS_LOST`, monitor resolution/DPI changes, and Windows Sleep/Hibernate wakeups with progressive backoff, and fixed first-frame static desktop detection.
- **Single-Instance Guard & Zero-Warning Code Hygiene (`src/main.rs`, `src/services/*`):**
  - Added a Windows Named Mutex single-instance guard (`Local\CastPlay_SingleInstance_Mutex_v1`) that focuses the running window on duplicate launches while supporting clean `--relaunch` handoff from the Auto-Updater.
  - Removed all `#[allow(dead_code)]` suppressions, purged dead legacy Tauri/WebView2 helpers (and unused `base64` dependency), eliminated production `.expect()` panics, and expanded unit test coverage to **32 passing tests** with **0 errors / 0 clippy warnings**.

---

## [v1.6.0] — 2026-12-25
### Native Rust + Liquid Glass Engine (wgpu + DXGI Live Refraction), Multi-Monitor, Audio & Zero-UAC Auto-Updater
- **100% Native Rust + wgpu Liquid Glass Engine (`rust-glass`):** Replaced Tauri v2 + WebView2 + React with a pure Native Rust GPU-rendered UI (`wgpu` + `winit` + `cosmic-text`) featuring zero WebView2 RAM overhead, native 120Hz/144Hz/240Hz frame pacing, and 0% idle GPU usage.
- **Live Behind-Window Desktop Refraction (DXGI Desktop Duplication):** Captures and refracts the real Windows desktop behind CastPlay in real time via `IDXGIOutputDuplication` + `WDA_EXCLUDEFROMCAPTURE` (with automatic GDI fallback and toggleable Capture-Safe / custom wallpaper mode for screen recording & screen-sharing apps).
- **iOS 26 Spring Morphing UI & Floating TabBar:** Fluid GPU-driven spring morph from Compact Home (`440×540`) to Settings (`820×620`) with floating bottom-center optical BLOB TabBar, real optical corner chromatic dispersion, and native Win32 rounded corners.
- **Native Windows System Tray & `--minimized` Auto-Start:** Built-in `tray-icon` + `muda` System Tray menu with zero-GPU background event bridge, Windows Startup `--minimized` silent tray launch, and embedded Windows icon/version resources (`winresource`).
- **Diagnostic Logs:** Added a bounded Rust ring buffer capturing app lifecycle, network/mDNS, power, audio, updater, and `uxplay.exe` events with automatic PIN & user-path redaction, plus a one-click **Copy Diagnostic Report** button and collapsible viewer in **About**.
- **Mirroring-Only Smart Screen Sleep:** Dedicated Win32 OS thread calling `SetThreadExecutionState` to prevent display/system sleep **only while an Apple device is actively mirroring** (idle standby lets Windows sleep normally).
- **Stream Mute & Synced Volume Slider:** Extended Windows WASAPI2 (`ISimpleAudioVolume`) to provide instant **Mute** (shortcut `M`) and a persistent **Volume Slider** synced in real time between the Stream Toolbar and System Tray.
- **Window Bounds Persistence & Multi-Monitor Target Selector:** Saves last window size/position to `%LocalAppData%\AirPlayReceiver\settings.json` (500ms debounced) with off-screen monitor recovery, and lets you pick which connected Windows monitor opens Mirror / Full Screen sessions.
- **Live Status (`REC mm:ss` & Session Duration) & Recent Devices:** Real-time connection duration and recording timer badges, optional connection notifications/sound, and persistent Recent Devices history (up to 10 Apple devices).
- **Seamless Auto-Updater & `%LocalAppData%` Migration:**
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
