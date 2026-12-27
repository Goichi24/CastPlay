//! Window host: event loop, surface, clipboard, input method and the bridge
//! to screen readers. Draws only when something changes; an idle window uses
//! no CPU or GPU time.

use std::collections::VecDeque;
use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WKey, NamedKey};
use winit::window::Theme as WinitTheme;
use winit::window::{CursorIcon, ResizeDirection, Window, WindowButtons, WindowId};

use crate::color::Color;
use crate::context::{Context, Cursor, HostCommand, ResizeEdge, Waker};
use crate::geometry::{Rect, vec2};
pub use crate::gpu::{FrameStats, Quality};
use crate::gpu::{Gpu, Renderer};
use crate::input::{Event, Key, Modifiers};

/// Timings of recent frames, passed to [`App::update`].
///
/// `ui_ms`, `encode_ms`, `interval_ms` and `gpu.gpu_ms` are smoothed over
/// many frames, which suits a readout. To find a hitch, look at [`Self::last`]
/// and [`Self::peak`], or set the environment variable `RUST_GLASS_TRACE` to a
/// file name to have every frame written there.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInfo {
    /// Time spent in UI code and building the draw list, in milliseconds.
    pub ui_ms: f32,
    /// Time spent sending the frame to the GPU, in milliseconds.
    pub encode_ms: f32,
    /// What the renderer did.
    pub gpu: FrameStats,
    /// Time between frames while animating, in milliseconds.
    pub interval_ms: f32,
    /// Native refresh rate of the monitor currently showing the window, in Hz.
    pub refresh_rate_hz: f32,
    /// The last frame, not smoothed.
    pub last: FrameTimes,
    /// The slowest values of the frames in the last two seconds.
    pub peak: FrameTimes,
}

/// Timings of one frame, or the largest of several. See [`FrameInfo`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameTimes {
    /// Time in UI code and building the draw list, in milliseconds.
    pub ui_ms: f32,
    /// Time sending the frame to the GPU, in milliseconds.
    pub encode_ms: f32,
    /// GPU time in milliseconds, where the GPU can measure it. The GPU
    /// reports it a frame or two late.
    pub gpu_ms: Option<f32>,
    /// Time since the frame before, in milliseconds. 0 after an idle gap.
    pub interval_ms: f32,
}

impl FrameTimes {
    fn max(self, o: FrameTimes) -> FrameTimes {
        FrameTimes {
            ui_ms: self.ui_ms.max(o.ui_ms),
            encode_ms: self.encode_ms.max(o.encode_ms),
            gpu_ms: match (self.gpu_ms, o.gpu_ms) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            },
            interval_ms: self.interval_ms.max(o.interval_ms),
        }
    }
}

/// The largest timings of the last two seconds.
#[derive(Default)]
pub(crate) struct Peaks(VecDeque<(f64, FrameTimes)>);

impl Peaks {
    pub(crate) fn add(&mut self, time: f64, t: FrameTimes) -> FrameTimes {
        self.0.push_back((time, t));
        while self.0.front().is_some_and(|(at, _)| time - at > 2.0) {
            self.0.pop_front();
        }
        self.0.iter().fold(FrameTimes::default(), |m, (_, t)| m.max(*t))
    }
}

/// Your application. [`run`] calls it to draw each frame.
pub trait App {
    /// Called once, before the first frame. Load images here.
    fn setup(&mut self, _ctx: &mut Context) {}
    /// Describes the whole interface for this frame. Runs only when something
    /// changed or an animation is running.
    fn update(&mut self, ctx: &mut Context, info: &FrameInfo);
    /// Called when a file is dropped on the window.
    fn file_dropped(&mut self, _ctx: &mut Context, _path: &std::path::Path) {}
    /// Called when the user closes the window. Return `false` to keep the
    /// app running, for example after hiding the window with
    /// [`Context::hide_window`] to keep it in the tray.
    fn close_requested(&mut self, _ctx: &mut Context) -> bool {
        true
    }
    /// Called once with the window, after it is created and before it is
    /// shown. It gives the platform handle for calls rust-glass does not make
    /// itself, through `winit::raw_window_handle::HasWindowHandle`.
    fn window_created(&mut self, _window: &winit::window::Window) {}
    /// Called whenever the window moves on screen (physical outer coordinates).
    fn window_moved(&mut self, _pos: (i32, i32)) {}
    /// Called whenever the window is resized (physical inner size).
    fn window_resized(&mut self, _size: (u32, u32)) {}
    /// Called at the start of each frame before `inner_size()` is queried, allowing smooth
    /// programmatic window expand/shrink animations to apply `SetWindowPos` and present the
    /// exact matching swapchain dimensions in a single frame with zero flash or double-render.
    /// Return `true` while the animation is still moving to keep pacing frames at monitor Hz.
    fn animate_window(&mut self, _dt: f32) -> bool {
        false
    }
}

/// An image for the window and the task bar, in RGBA order with 8 bits per
/// channel.
#[derive(Clone, Debug)]
pub struct WindowIcon {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels, row by row.
    pub rgba: Vec<u8>,
}

/// Settings of the window opened by [`run`].
#[derive(Clone, Debug)]
pub struct Options {
    /// Window title.
    pub title: String,
    /// Initial size in points. The window is made smaller if the screen is.
    pub size: (f32, f32),
    /// Smallest size in points.
    pub min_size: (f32, f32),
    /// Wait for the display refresh before showing a frame.
    pub vsync: bool,
    /// Prefer the integrated GPU on machines with two.
    pub low_power: bool,
    /// Show the window once the first frame is ready. With `false` the app
    /// starts hidden and shows it with [`Context::show_window`].
    pub visible: bool,
    /// Icon of the window and the task bar. Windows and X11 only.
    pub icon: Option<WindowIcon>,
    /// The title bar follows [`Theme::dark`](crate::Theme::dark): a dark
    /// title bar on a dark theme.
    pub title_bar_follows_theme: bool,
    /// Title bar background for the light and the dark theme. Windows 11
    /// only; elsewhere the system draws the title bar.
    pub title_bar_colors: Option<[Color; 2]>,
    /// Show native window borders and title bar. Set `false` for a frameless window.
    pub decorations: bool,
    /// Allow the window's OS Maximize button. Set `false` to disable accidental maximize
    /// while still permitting explicit fullscreen transitions.
    pub maximizable: bool,
    /// Rounded window corner radius in logical points for frameless windows (`decorations: false`).
    /// On Windows 10/11 this uses hardware-accelerated DirectComposition (`IDCompositionRectangleClip`)
    /// with `WS_EX_NOREDIRECTIONBITMAP` for smooth GPU anti-aliased corners and zero DWM corner artifacts.
    pub corner_radius: f32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            title: "rust-glass".into(),
            size: (1180.0, 780.0),
            min_size: (480.0, 360.0),
            vsync: true,
            low_power: true,
            visible: true,
            icon: None,
            title_bar_follows_theme: true,
            title_bar_colors: None,
            decorations: true,
            maximizable: true,
            corner_radius: 0.0,
        }
    }
}

/// Events sent to the event loop from other threads.
#[derive(Debug)]
pub(crate) enum HostEvent {
    Access(accesskit_winit::Event),
    Wake,
}

impl From<accesskit_winit::Event> for HostEvent {
    fn from(e: accesskit_winit::Event) -> Self {
        HostEvent::Access(e)
    }
}

/// Writes frames to the file named by `RUST_GLASS_TRACE`.
struct Trace {
    out: std::io::BufWriter<std::fs::File>,
    /// First input since the last frame, and what it was.
    input: Option<(Instant, &'static str)>,
}

impl Trace {
    fn open() -> Option<Self> {
        let path = std::env::var_os("RUST_GLASS_TRACE")?;
        match std::fs::File::create(&path) {
            Ok(f) => Some(Trace { out: std::io::BufWriter::new(f), input: None }),
            Err(e) => {
                log::warn!("cannot write the trace to {}: {e}", path.to_string_lossy());
                None
            }
        }
    }
}

/// Runs one frame of UI code, again when sizes were guessed.
pub(crate) fn run_ui(
    ctx: &mut Context,
    app: &mut dyn App,
    info: &FrameInfo,
    size: crate::geometry::Vec2,
    ppp: f32,
    time: f64,
    events: &[Event],
) {
    ctx.begin_frame(size, ppp, time, events);
    app.update(ctx, info);
    ctx.end_frame();
    let mut tries = 0;
    while ctx.wants_relayout() && tries < 3 {
        tries += 1;
        ctx.begin_frame(size, ppp, time, &[]);
        app.update(ctx, info);
        ctx.end_frame();
    }
    if ctx.wants_relayout() {
        ctx.request_repaint();
    }
}

#[cfg(windows)]
fn apply_pure_popup_style(window: &Window, clear_rgn: bool) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{HRGN, SetWindowRgn};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, WS_BORDER, WS_CAPTION,
        WS_DLGFRAME, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE,
        WS_POPUP, WS_THICKFRAME,
    };

    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    unsafe {
        // Strip WS_CAPTION / WS_THICKFRAME / WS_BORDER / WS_DLGFRAME and replace with pure
        // WS_POPUP so Windows 11 DWM never allocates a rectangular shadow/frame plate or
        // uxtheme window region behind our DirectComposition 28px rounded clip!
        let old_style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let strip_style = WS_CAPTION.0 | WS_BORDER.0 | WS_DLGFRAME.0 | WS_THICKFRAME.0;
        let new_style = (old_style & !strip_style) | WS_POPUP.0;
        if new_style != old_style {
            let _ = SetWindowLongW(hwnd, GWL_STYLE, new_style as i32);
        }

        let old_ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let strip_ex =
            WS_EX_WINDOWEDGE.0 | WS_EX_DLGMODALFRAME.0 | WS_EX_CLIENTEDGE.0 | WS_EX_STATICEDGE.0;
        let new_ex = old_ex & !strip_ex;
        if new_ex != old_ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, new_ex as i32);
        }

        if clear_rgn {
            let _ = SetWindowRgn(hwnd, HRGN::default(), false);
        }
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Applies a GDI rounded-rectangle window region when DirectComposition is unavailable
/// (e.g. software/WARP rendering inside a VM).
#[cfg(windows)]
fn apply_gdi_round_region(window: &Window, width: u32, height: u32, radius_px: f32) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, HRGN, SetWindowRgn};

    if width == 0 || height == 0 {
        return;
    }
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    let max_d = width.min(height) as i32;
    let d = ((radius_px * 2.0).round() as i32).clamp(0, max_d);
    unsafe {
        let rgn = if d > 0 {
            CreateRoundRectRgn(0, 0, width as i32 + 1, height as i32 + 1, d, d)
        } else {
            HRGN::default()
        };
        if SetWindowRgn(hwnd, rgn, true) == 0 && !rgn.is_invalid() {
            let _ = DeleteObject(rgn);
        }
    }
}

#[cfg(windows)]
struct DCompClip {
    device: windows::Win32::Graphics::DirectComposition::IDCompositionDevice,
    _target: windows::Win32::Graphics::DirectComposition::IDCompositionTarget,
    visual: windows::Win32::Graphics::DirectComposition::IDCompositionVisual,
    clip: windows::Win32::Graphics::DirectComposition::IDCompositionRectangleClip,
    last_key: Option<(u32, u32, u32)>,
}

#[cfg(windows)]
impl DCompClip {
    fn new(window: &Window) -> Option<Self> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::DirectComposition::{
            DCOMPOSITION_BORDER_MODE_SOFT, DCompositionCreateDevice, IDCompositionDevice,
        };
        use windows::Win32::Graphics::Dxgi::IDXGIDevice;

        let hwnd_raw = match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => h.hwnd.get(),
            _ => return None,
        };
        unsafe {
            let device: IDCompositionDevice =
                DCompositionCreateDevice(None::<&IDXGIDevice>).ok()?;
            // topmost = false keeps our glass UI visual behind embedded child HWNDs (e.g. D3D11 video).
            let target = device.CreateTargetForHwnd(HWND(hwnd_raw as *mut _), false).ok()?;
            let visual = device.CreateVisual().ok()?;
            let _ = visual.SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT);
            let clip = device.CreateRectangleClip().ok()?;
            visual.SetClip(&clip).ok()?;
            target.SetRoot(&visual).ok()?;
            Some(Self {
                device,
                _target: target,
                visual,
                clip,
                last_key: None,
            })
        }
    }

    fn visual_ptr(&self) -> *mut core::ffi::c_void {
        use windows::core::Interface;
        self.visual.as_raw()
    }

    fn sync(&mut self, width: u32, height: u32, radius_px: f32, force_commit: bool) {
        if width == 0 || height == 0 {
            return;
        }
        let max_r = (width.min(height) as f32 * 0.5).max(0.0);
        let r = radius_px.clamp(0.0, max_r);
        let key = (width, height, (r * 100.0).round() as u32);
        if !force_commit && self.last_key == Some(key) {
            return;
        }
        self.last_key = Some(key);
        unsafe {
            let _ = self.clip.SetLeft2(0.0);
            let _ = self.clip.SetTop2(0.0);
            let _ = self.clip.SetRight2(width as f32);
            let _ = self.clip.SetBottom2(height as f32);
            let _ = self.clip.SetTopLeftRadiusX2(r);
            let _ = self.clip.SetTopLeftRadiusY2(r);
            let _ = self.clip.SetTopRightRadiusX2(r);
            let _ = self.clip.SetTopRightRadiusY2(r);
            let _ = self.clip.SetBottomLeftRadiusX2(r);
            let _ = self.clip.SetBottomLeftRadiusY2(r);
            let _ = self.clip.SetBottomRightRadiusX2(r);
            let _ = self.clip.SetBottomRightRadiusY2(r);
            let _ = self.device.Commit();
        }
    }
}

struct Live {
    window: Arc<Window>,
    gpu: Gpu,
    surface: wgpu::Surface<'static>,
    #[cfg(windows)]
    dcomp: Option<DCompClip>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    cursor: Cursor,
    access: accesskit_winit::Adapter,
    /// Caret rectangle given to the input method, `None` while no field has focus.
    ime: Option<Rect>,
    /// Native refresh rate of the current monitor, in Hz.
    refresh_hz: f32,
}

struct Host<A: App> {
    app: A,
    ctx: Context,
    options: Options,
    live: Option<Live>,
    proxy: EventLoopProxy<HostEvent>,
    events: Vec<Event>,
    start: Instant,
    last: Instant,
    info: FrameInfo,
    clipboard: Option<arboard::Clipboard>,
    redraw: bool,
    was_animating: bool,
    error: Option<String>,
    /// When the app asked for a frame with `request_repaint_after`.
    wake_at: Option<Instant>,
    peaks: Peaks,
    trace: Option<Trace>,
    window_dark: Option<bool>,
    presented_frame: bool,
    last_frame_at: Instant,
    last_refresh_check: Instant,
    suppress_resize_frame: bool,
}

/// Opens a window and runs `app` until the window closes.
///
/// # Errors
///
/// Returns an error when the window or the GPU cannot be set up.
pub fn run(options: Options, app: impl App + 'static) -> Result<(), String> {
    let start = Instant::now();
    let el = EventLoop::<HostEvent>::with_user_event().build().map_err(|e| e.to_string())?;
    let initial_corner_radius = options.corner_radius;
    let mut ctx = Context::new();
    ctx.window_corner_radius = initial_corner_radius;
    let mut host = Host {
        app,
        ctx,
        options,
        live: None,
        proxy: el.create_proxy(),
        events: Vec::new(),
        start,
        last: Instant::now(),
        info: FrameInfo::default(),
        clipboard: None,
        redraw: true,
        was_animating: false,
        error: None,
        wake_at: None,
        peaks: Peaks::default(),
        trace: Trace::open(),
        window_dark: None,
        presented_frame: false,
        last_frame_at: Instant::now() - Duration::from_secs(1),
        last_refresh_check: Instant::now(),
        suppress_resize_frame: false,
    };
    el.run_app(&mut host).map_err(|e| e.to_string())?;
    match host.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

impl<A: App> Host<A> {
    fn create(&mut self, el: &ActiveEventLoop) -> Result<Live, String> {
        let o = &self.options;
        let buttons = if o.maximizable {
            WindowButtons::all()
        } else {
            WindowButtons::CLOSE | WindowButtons::MINIMIZE
        };
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes()
            .with_title(&o.title)
            .with_inner_size(LogicalSize::new(o.size.0, o.size.1))
            .with_min_inner_size(LogicalSize::new(o.min_size.0, o.min_size.1))
            .with_decorations(o.decorations)
            .with_enabled_buttons(buttons)
            // Shown after the first frame, so there is no flash.
            .with_visible(false);
        let instance = Gpu::instance();
        #[cfg(windows)]
        let is_custom_rounded = !o.decorations && o.corner_radius > 0.0;
        #[cfg(windows)]
        let use_dcomp_clip = is_custom_rounded && !Gpu::is_software_adapter(&instance, o.low_power);
        #[cfg(windows)]
        if is_custom_rounded {
            use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
            // Disable the Win32 GDI redirection surface & DWM shadow when DirectComposition's
            // hardware anti-aliased rounded clip is active; on software/WARP adapters (VMs),
            // keep the standard HWND redirection surface so frames composite without a black screen.
            attrs = attrs
                .with_undecorated_shadow(false)
                .with_corner_preference(CornerPreference::DoNotRound);
            if use_dcomp_clip {
                attrs = attrs.with_no_redirection_bitmap(true);
            }
        }
        let attrs = match &o.icon {
            Some(i) => match winit::window::Icon::from_rgba(i.rgba.clone(), i.width, i.height) {
                Ok(icon) => attrs.with_window_icon(Some(icon)),
                Err(e) => {
                    log::warn!("window icon: {e}");
                    attrs
                }
            },
            None => attrs,
        };
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        #[cfg(windows)]
        if is_custom_rounded {
            apply_pure_popup_style(&window, use_dcomp_clip);
        }
        let proxy = self.proxy.clone();
        self.ctx.set_waker(Waker(Arc::new(move || {
            let _ = proxy.send_event(HostEvent::Wake);
        })));
        // Must exist before the window is shown.
        let access = accesskit_winit::Adapter::with_event_loop_proxy(el, &window, self.proxy.clone());
        fit_on_screen(&window);
        #[cfg(windows)]
        let (mut dcomp, surface) = if use_dcomp_clip {
            if let Some(dc) = DCompClip::new(&window) {
                match unsafe {
                    instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(
                        dc.visual_ptr(),
                    ))
                } {
                    Ok(s) => (Some(dc), s),
                    Err(e) => {
                        log::warn!("DirectComposition surface fallback: {e}");
                        (None, instance.create_surface(window.clone()).map_err(|e| e.to_string())?)
                    }
                }
            } else {
                (None, instance.create_surface(window.clone()).map_err(|e| e.to_string())?)
            }
        } else {
            (None, instance.create_surface(window.clone()).map_err(|e| e.to_string())?)
        };
        #[cfg(not(windows))]
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let gpu = Gpu::new(instance, Some(&surface), o.low_power)?;
        if gpu.adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            self.ctx.quality = Quality::Low;
        }
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm))
            .unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("the surface is not supported by the adapter")?;
        config.format = format;
        #[cfg(windows)]
        if dcomp.is_some() && caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        }
        // Prefer Mailbox (triple-buffered, tear-free, non-blocking present) over Fifo when
        // available so Win32 modal window dragging NEVER stalls waiting on VBlank!
        config.present_mode = if o.vsync {
            if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::AutoVsync
            }
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        // Latency 2 lets CPU/GPU overlap cleanly on 120Hz/144Hz/240Hz displays without
        // stalling behind single-frame swapchain serialization.
        config.desired_maximum_frame_latency = 2;
        surface.configure(&gpu.device, &config);
        #[cfg(windows)]
        {
            let ppp = window.scale_factor() as f32;
            if let Some(dc) = &mut dcomp {
                dc.sync(config.width, config.height, self.ctx.window_corner_radius * ppp, true);
            } else if is_custom_rounded {
                apply_gdi_round_region(&window, config.width, config.height, self.ctx.window_corner_radius * ppp);
            }
        }
        let renderer = Renderer::new(&gpu, format);
        let refresh_hz = monitor_refresh_hz(&window);
        log::info!(
            "rendering on {} @ {:.1} Hz (mode={:?})",
            gpu.describe(),
            refresh_hz,
            config.present_mode,
        );
        Ok(Live {
            window,
            gpu,
            surface,
            #[cfg(windows)]
            dcomp,
            config,
            renderer,
            cursor: Cursor::Default,
            access,
            ime: None,
            refresh_hz,
        })
    }

    /// Ensures at least one complete GPU frame is rendered, presented, and flushed at the
    /// window's final size before calling `window.set_visible(true)` — eliminating any
    /// cold-boot or tray-restore Win32 white flash.
    fn ensure_rendered_frame(&mut self) -> bool {
        for _ in 0..3 {
            if self.frame() {
                if let Some(live) = &self.live {
                    let _ = live.gpu.device.poll(wgpu::PollType::Wait {
                        submission_index: None,
                        timeout: Some(Duration::from_millis(250)),
                    });
                }
                return true;
            }
        }
        false
    }

    fn frame(&mut self) -> bool {
        let now = Instant::now();
        let refresh_hz = self.live.as_ref().map_or(60.0, |l| l.refresh_hz);
        let anim_dt = if self.was_animating {
            (now - self.last).as_secs_f32().clamp(0.001, 0.05)
        } else {
            (1.0 / refresh_hz.max(60.0)).min(0.016)
        };
        // Step any programmatic window size animation BEFORE querying `inner_size()` so
        // SetWindowPos + swapchain reconfigure + GPU render/present happen in one crisp pass!
        self.suppress_resize_frame = true;
        let window_animating = self.app.animate_window(anim_dt);
        self.suppress_resize_frame = false;

        let Some(live) = &mut self.live else { return false };
        let PhysicalSize { width, height } = live.window.inner_size();
        if width == 0 || height == 0 {
            return false;
        }
        #[cfg(windows)]
        let mut dcomp_needs_commit = false;
        if (width, height) != (live.config.width, live.config.height) {
            live.config.width = width;
            live.config.height = height;
            live.surface.configure(&live.gpu.device, &live.config);
            #[cfg(windows)]
            {
                dcomp_needs_commit = true;
            }
        }
        let mut interval = 0.0;
        if self.was_animating {
            interval = (now - self.last).as_secs_f32() * 1000.0;
            self.info.interval_ms = if self.info.interval_ms == 0.0 {
                interval
            } else {
                self.info.interval_ms * 0.9 + interval * 0.1
            };
        }
        self.last = now;
        self.wake_at = None;

        let stats = live.renderer.poll_stats();
        self.ctx.apply_stats(stats);
        self.ctx.refresh_rate_hz = live.refresh_hz;
        self.info.refresh_rate_hz = live.refresh_hz;
        let ppp = live.window.scale_factor() as f32;
        let size = vec2(width as f32, height as f32) / ppp;
        let events = std::mem::take(&mut self.events);
        let time = (now - self.start).as_secs_f64();
        run_ui(&mut self.ctx, &mut self.app, &self.info, size, ppp, time, &events);
        if self.ctx.accessibility() {
            let (ctx, title) = (&self.ctx, &self.options.title);
            live.access.update_if_active(|| ctx.access_update(title));
        }
        if live.ime != self.ctx.ime_area {
            match self.ctx.ime_area {
                Some(r) => {
                    if live.ime.is_none() {
                        live.window.set_ime_allowed(true);
                    }
                    live.window.set_ime_cursor_area(
                        LogicalPosition::new(r.min.x, r.min.y),
                        LogicalSize::new(r.width().max(1.0), r.height().max(1.0)),
                    );
                }
                None => live.window.set_ime_allowed(false),
            }
            live.ime = self.ctx.ime_area;
        }
        let ui_done = Instant::now();
        let smooth = |old: f32, new: f32| if old == 0.0 { new } else { old * 0.9 + new * 0.1 };
        let ui_ms = (ui_done - now).as_secs_f32() * 1000.0;
        self.info.ui_ms = smooth(self.info.ui_ms, ui_ms);

        for u in self.ctx.uploads.drain(..) {
            let id = live.renderer.add_image(u.w, u.h, &u.rgba);
            debug_assert_eq!(id, u.id);
        }
        for u in self.ctx.image_updates.drain(..) {
            live.renderer.update_image(u.id, u.w, u.h, &u.rgba);
            self.ctx.recycled_image_buffer = Some(u.rgba);
        }
        for id in self.ctx.removed_images.drain(..) {
            live.renderer.remove_image(id);
        }
        live.renderer.upload_atlas(&mut self.ctx.text);

        use wgpu::CurrentSurfaceTexture as C;
        let mut target_w = width;
        let mut target_h = height;
        let frame = match live.surface.get_current_texture() {
            C::Success(t) => t,
            C::Suboptimal(t) => {
                // Use it now, reconfigure on the next frame.
                live.config.width = 0;
                t
            }
            C::Outdated | C::Lost => {
                let cur = live.window.inner_size();
                if cur.width == 0 || cur.height == 0 {
                    self.redraw = true;
                    return false;
                }
                target_w = cur.width;
                target_h = cur.height;
                live.config.width = target_w;
                live.config.height = target_h;
                live.surface.configure(&live.gpu.device, &live.config);
                #[cfg(windows)]
                {
                    dcomp_needs_commit = true;
                }
                match live.surface.get_current_texture() {
                    C::Success(t) | C::Suboptimal(t) => t,
                    _ => {
                        self.redraw = true;
                        return false;
                    }
                }
            }
            _ => {
                self.redraw = !live.window.is_minimized().unwrap_or(false);
                return false;
            }
        };
        let enc = Instant::now();
        let view = frame.texture.create_view(&Default::default());
        live.renderer.render(&self.ctx.paint.data, &view, target_w, target_h);
        live.window.pre_present_notify();
        live.gpu.queue.present(frame);
        #[cfg(windows)]
        {
            let radius_px = self.ctx.window_corner_radius * ppp;
            if let Some(dcomp) = &mut live.dcomp {
                dcomp.sync(target_w, target_h, radius_px, dcomp_needs_commit);
            } else if dcomp_needs_commit && !self.options.decorations && self.options.corner_radius > 0.0 {
                apply_gdi_round_region(&live.window, target_w, target_h, radius_px);
            }
        }
        self.presented_frame = true;
        self.last_frame_at = Instant::now();
        let encode_ms = enc.elapsed().as_secs_f32() * 1000.0;
        self.info.encode_ms = smooth(self.info.encode_ms, encode_ms);
        self.info.gpu = live.renderer.frame_stats;
        let last = FrameTimes { ui_ms, encode_ms, gpu_ms: self.info.gpu.gpu_ms_last, interval_ms: interval };
        self.info.last = last;
        self.info.peak = self.peaks.add(time, last);
        if let Some(t) = &mut self.trace {
            let g = &self.info.gpu;
            let gpu = g.gpu_ms_last.map_or("-".into(), |ms| format!("{ms:.2}"));
            let _ = write!(
                t.out,
                "t={time:.3} frame ui {ui_ms:.2} encode {encode_ms:.2} gpu {gpu} interval {interval:.1} ms, \
                 {} passes, {} kpx redrawn, {} kpx captured",
                g.passes,
                g.redrawn_px / 1000,
                g.captured_px / 1000,
            );
            if let Some((at, what)) = t.input.take() {
                let _ = write!(t.out, ", {what} to present {:.1} ms", at.elapsed().as_secs_f32() * 1000.0);
            }
            let _ = writeln!(t.out);
            let _ = t.out.flush();
        }

        if live.cursor != self.ctx.cursor {
            live.cursor = self.ctx.cursor;
            live.window.set_cursor(match live.cursor {
                Cursor::Default => CursorIcon::Default,
                Cursor::Pointer => CursorIcon::Pointer,
                Cursor::Text => CursorIcon::Text,
                Cursor::Grab => CursorIcon::Default,
                Cursor::ResizeHorizontal => CursorIcon::EwResize,
                Cursor::ResizeVertical => CursorIcon::NsResize,
                Cursor::ResizeNwSe => CursorIcon::NwseResize,
                Cursor::ResizeNeSw => CursorIcon::NeswResize,
                Cursor::NotAllowed => CursorIcon::NotAllowed,
            });
        }
        self.was_animating = self.ctx.wants_repaint() || window_animating;
        self.redraw |= self.was_animating;
        self.wake_at =
            self.ctx.repaint_deadline().map(|at| self.start + Duration::from_secs_f64(at.max(0.0)));
        self.sync_window_theme();
        true
    }

    /// A dark title bar on a dark theme, and the title bar colors of the
    /// options.
    fn sync_window_theme(&mut self) {
        let Some(live) = &self.live else { return };
        let dark = self.ctx.theme.dark;
        if !self.options.title_bar_follows_theme || self.window_dark == Some(dark) {
            return;
        }
        self.window_dark = Some(dark);
        live.window.set_theme(Some(if dark { WinitTheme::Dark } else { WinitTheme::Light }));
        #[cfg(target_os = "windows")]
        if let Some(colors) = self.options.title_bar_colors {
            use winit::platform::windows::{Color as WinColor, WindowExtWindows};
            let c = colors[dark as usize].to_array();
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let background = WinColor::from_rgb(byte(c[0]), byte(c[1]), byte(c[2]));
            live.window.set_title_background_color(Some(background));
            let text = if dark { WinColor::from_rgb(255, 255, 255) } else { WinColor::from_rgb(0, 0, 0) };
            live.window.set_title_text_color(text);
        }
    }

    fn run_commands(&mut self, el: &ActiveEventLoop) {
        for c in std::mem::take(&mut self.ctx.host_commands) {
            match c {
                HostCommand::Copy(s) => {
                    if self.clipboard.is_none() {
                        self.clipboard = arboard::Clipboard::new().ok();
                    }
                    if let Some(cb) = &mut self.clipboard {
                        let _ = cb.set_text(s);
                    }
                }
                HostCommand::OpenUrl(u) => open_url(&u),
                HostCommand::Close => el.exit(),
                HostCommand::Hide => {
                    self.presented_frame = false;
                    if let Some(l) = &self.live {
                        l.window.set_visible(false);
                    }
                }
                HostCommand::Show => {
                    let (was_visible, need_pre_render) = if let Some(l) = &self.live {
                        let vis = l.window.is_visible().unwrap_or(false);
                        if l.window.is_minimized().unwrap_or(false) {
                            l.window.set_minimized(false);
                        }
                        (vis, !vis && !self.presented_frame)
                    } else {
                        (true, false)
                    };
                    if need_pre_render {
                        self.ensure_rendered_frame();
                    } else if !was_visible
                        && let Some(l) = &self.live
                    {
                        let _ = l.gpu.device.poll(wgpu::PollType::Wait {
                            submission_index: None,
                            timeout: Some(Duration::from_millis(250)),
                        });
                    }
                    self.sync_window_theme();
                    if let Some(l) = &self.live {
                        l.window.set_visible(true);
                        #[cfg(windows)]
                        if l.dcomp.is_some() || (!self.options.decorations && self.options.corner_radius > 0.0) {
                            apply_pure_popup_style(&l.window, l.dcomp.is_some());
                        }
                        l.window.set_minimized(false);
                        l.window.focus_window();
                        self.redraw = true;
                    }
                }
                HostCommand::Resize(w, h) => {
                    if let Some(l) = &self.live {
                        let _ = l.window.request_inner_size(LogicalSize::new(w, h));
                        self.redraw = true;
                    }
                }
                HostCommand::DragWindow => {
                    if let Some(l) = &self.live {
                        let _ = l.window.drag_window();
                        // Windows' modal drag loop consumes WM_LBUTTONUP; release pointer state cleanly.
                        self.events.push(Event::PointerUp);
                        self.redraw = true;
                    }
                }
                HostCommand::DragResizeWindow(edge) => {
                    if let Some(l) = &self.live {
                        let dir = match edge {
                            ResizeEdge::North => ResizeDirection::North,
                            ResizeEdge::South => ResizeDirection::South,
                            ResizeEdge::West => ResizeDirection::West,
                            ResizeEdge::East => ResizeDirection::East,
                            ResizeEdge::NorthWest => ResizeDirection::NorthWest,
                            ResizeEdge::NorthEast => ResizeDirection::NorthEast,
                            ResizeEdge::SouthWest => ResizeDirection::SouthWest,
                            ResizeEdge::SouthEast => ResizeDirection::SouthEast,
                        };
                        let _ = l.window.drag_resize_window(dir);
                        // Windows' modal resize loop consumes WM_LBUTTONUP; release pointer state cleanly.
                        self.events.push(Event::PointerUp);
                        self.redraw = true;
                    }
                }
                HostCommand::SetAlwaysOnTop(on) => {
                    if let Some(l) = &self.live {
                        l.window.set_window_level(if on {
                            winit::window::WindowLevel::AlwaysOnTop
                        } else {
                            winit::window::WindowLevel::Normal
                        });
                    }
                }
                HostCommand::SetFullscreen(on) => {
                    if let Some(l) = &self.live {
                        l.window.set_fullscreen(if on {
                            Some(winit::window::Fullscreen::Borderless(None))
                        } else {
                            None
                        });
                        self.redraw = true;
                    }
                }
                HostCommand::Minimize => {
                    if let Some(l) = &self.live {
                        l.window.set_minimized(true);
                    }
                }
            }
        }
    }

    fn key(&mut self, k: &WKey) -> Option<Key> {
        Some(match k {
            WKey::Named(n) => match n {
                NamedKey::Enter => Key::Enter,
                NamedKey::Escape => Key::Escape,
                NamedKey::Tab => Key::Tab,
                NamedKey::Space => Key::Space,
                NamedKey::Backspace => Key::Backspace,
                NamedKey::Delete => Key::Delete,
                NamedKey::ArrowLeft => Key::Left,
                NamedKey::ArrowRight => Key::Right,
                NamedKey::ArrowUp => Key::Up,
                NamedKey::ArrowDown => Key::Down,
                NamedKey::Home => Key::Home,
                NamedKey::End => Key::End,
                NamedKey::PageUp => Key::PageUp,
                NamedKey::PageDown => Key::PageDown,
                NamedKey::F11 => Key::F11,
                _ => return None,
            },
            WKey::Character(s) => Key::Char(s.chars().next()?.to_ascii_lowercase()),
            _ => return None,
        })
    }
}

impl<A: App> ApplicationHandler<HostEvent> for Host<A> {
    fn user_event(&mut self, _el: &ActiveEventLoop, ev: HostEvent) {
        use accesskit_winit::WindowEvent as W;
        let ev = match ev {
            HostEvent::Access(ev) => ev,
            HostEvent::Wake => {
                self.redraw = true;
                if let Some(l) = &self.live
                    && l.window.is_visible().unwrap_or(false)
                {
                    l.window.request_redraw();
                }
                return;
            }
        };
        match ev.window_event {
            W::InitialTreeRequested => self.ctx.set_accessibility(true),
            W::ActionRequested(req) => {
                if let Some((id, a)) = crate::accessibility::from_accesskit(&req) {
                    self.events.push(Event::Access(id, a));
                }
            }
            W::AccessibilityDeactivated => self.ctx.set_accessibility(false),
        }
        self.redraw = true;
        if let Some(l) = &self.live
            && l.window.is_visible().unwrap_or(false)
        {
            l.window.request_redraw();
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_some() {
            return;
        }
        match self.create(el) {
            Ok(l) => {
                self.app.window_created(&l.window);
                self.live = Some(l);
                self.app.setup(&mut self.ctx);
                if self.options.visible {
                    // Render & flush a complete GPU frame at the window's final size BEFORE
                    // calling set_visible(true) so cold-boot never reveals a white Win32 surface.
                    self.sync_window_theme();
                    self.ensure_rendered_frame();
                    if let Some(l) = &self.live {
                        l.window.set_visible(true);
                        #[cfg(windows)]
                        if l.dcomp.is_some() || (!self.options.decorations && self.options.corner_radius > 0.0) {
                            apply_pure_popup_style(&l.window, l.dcomp.is_some());
                        }
                    }
                }
                self.redraw = true;
                self.run_commands(el);
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        if let Some(l) = &mut self.live {
            l.access.process_event(&l.window, &ev);
        }
        let ppp = self.live.as_ref().map_or(1.0, |l| l.window.scale_factor());
        let mut dirty = true;
        let label = match &ev {
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => "press",
            WindowEvent::MouseInput { .. } => "release",
            WindowEvent::KeyboardInput { .. } => "key",
            WindowEvent::MouseWheel { .. } => "scroll",
            WindowEvent::CursorMoved { .. } => "move",
            _ => "input",
        };
        match ev {
            WindowEvent::CloseRequested => {
                if self.app.close_requested(&mut self.ctx) {
                    el.exit();
                    return;
                }
            }
            WindowEvent::RedrawRequested => {
                self.redraw = false;
                self.frame();
                dirty = false;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f32>(ppp);
                self.events.push(Event::PointerMoved(vec2(p.x, p.y)));
            }
            WindowEvent::CursorLeft { .. } => self.events.push(Event::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => match (state, button) {
                (ElementState::Pressed, MouseButton::Left) => self.events.push(Event::PointerDown),
                (ElementState::Released, MouseButton::Left) => self.events.push(Event::PointerUp),
                (ElementState::Pressed, MouseButton::Right) => self.events.push(Event::SecondaryDown),
                _ => dirty = false,
            },
            WindowEvent::Touch(t) => {
                let p = t.location.to_logical::<f32>(ppp);
                self.events.push(Event::PointerMoved(vec2(p.x, p.y)));
                match t.phase {
                    winit::event::TouchPhase::Started => self.events.push(Event::PointerDown),
                    winit::event::TouchPhase::Moved => {}
                    _ => {
                        self.events.push(Event::PointerUp);
                        self.events.push(Event::PointerLeft);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(x, y) => vec2(x, y) * 56.0,
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f32>(ppp);
                        vec2(p.x, p.y)
                    }
                };
                self.events.push(Event::Scroll(d));
            }
            WindowEvent::ModifiersChanged(m) => {
                let s = m.state();
                self.events.push(Event::Modifiers(Modifiers {
                    shift: s.shift_key(),
                    ctrl: s.control_key(),
                    alt: s.alt_key(),
                    command: if cfg!(target_os = "macos") { s.super_key() } else { s.control_key() },
                }));
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let m = self.ctx.input.modifiers;
                if let Some(k) = self.key(&event.logical_key) {
                    if k == Key::Char('v') && m.command {
                        if self.clipboard.is_none() {
                            self.clipboard = arboard::Clipboard::new().ok();
                        }
                        if let Some(t) = self.clipboard.as_mut().and_then(|c| c.get_text().ok()) {
                            self.events.push(Event::Paste(t));
                        }
                    } else {
                        self.events.push(Event::Key(k));
                    }
                }
                if !m.command
                    && let Some(t) = &event.text
                    && !t.chars().all(char::is_control)
                {
                    self.events.push(Event::Text(t.to_string()));
                }
            }
            WindowEvent::Ime(Ime::Commit(t)) => {
                self.events.push(Event::Preedit(String::new(), None));
                self.events.push(Event::Text(t));
            }
            WindowEvent::Ime(Ime::Preedit(t, c)) => self.events.push(Event::Preedit(t, c)),
            WindowEvent::Ime(Ime::Disabled) => self.events.push(Event::Preedit(String::new(), None)),
            WindowEvent::Focused(f) => self.events.push(Event::Focus(f)),
            WindowEvent::DroppedFile(p) => self.app.file_dropped(&mut self.ctx, &p),
            WindowEvent::Moved(pos) => {
                // Avoid calling Win32 EnumDisplaySettingsW on every pixel of a drag; check at most 2x/sec.
                let now = Instant::now();
                let mut refresh_hz = 60.0f32;
                let mut visible = false;
                if let Some(l) = &mut self.live {
                    if now.saturating_duration_since(self.last_refresh_check) >= Duration::from_millis(500) {
                        self.last_refresh_check = now;
                        l.refresh_hz = monitor_refresh_hz(&l.window);
                    }
                    refresh_hz = l.refresh_hz;
                    visible = l.window.is_visible().unwrap_or(false);
                }
                self.app.window_moved((pos.x, pos.y));
                if visible {
                    // Pace direct UV-shifted presentation cleanly to the monitor's refresh rate
                    // during Win32's modal drag loop (never double-presenting, never starving WM_MOVE),
                    // while queueing a final WM_PAINT redraw so resting position is always exact.
                    let min_interval = Duration::from_secs_f32(0.85 / refresh_hz.max(60.0));
                    if now.saturating_duration_since(self.last_frame_at) >= min_interval {
                        self.redraw = false;
                        self.frame();
                        dirty = false;
                    } else if let Some(l) = &self.live {
                        l.window.request_redraw();
                    }
                }
            }
            WindowEvent::Resized(size) => {
                self.last_refresh_check = Instant::now();
                if let Some(l) = &mut self.live {
                    l.refresh_hz = monitor_refresh_hz(&l.window);
                }
                self.app.window_resized((size.width, size.height));
                let visible = self
                    .live
                    .as_ref()
                    .is_some_and(|l| l.window.is_visible().unwrap_or(false));
                if !self.suppress_resize_frame && visible && size.width > 0 && size.height > 0 {
                    // Present immediately at the new swapchain dimensions during modal resize
                    // so glass refraction and borders never freeze or lag behind the cursor.
                    self.redraw = false;
                    self.frame();
                    dirty = false;
                } else if !self.suppress_resize_frame
                    && visible
                    && let Some(l) = &self.live
                {
                    l.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(l) = &mut self.live {
                    l.refresh_hz = monitor_refresh_hz(&l.window);
                    // Invalidate cached swapchain size so the following Resized / RedrawRequested
                    // cleanly reconfigures the surface and commits DirectComposition at the new DPI
                    // without re-entering frame() mid-WM_DPICHANGED.
                    l.config.width = 0;
                }
            }
            WindowEvent::Occluded(false) | WindowEvent::ThemeChanged(_) => {}
            _ => dirty = false,
        }
        self.redraw |= dirty;
        if dirty
            && let Some(t) = &mut self.trace
            && t.input.is_none()
        {
            t.input = Some((Instant::now(), label));
        }
        self.run_commands(el);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.run_commands(el);
        let Some(live) = &mut self.live else { return };
        let now = Instant::now();
        if self.wake_at.is_some_and(|at| at <= now) {
            self.wake_at = None;
            self.redraw = true;
        }
        if self.redraw {
            if !live.window.is_visible().unwrap_or(true) {
                // Hidden windows on Windows do not receive WM_PAINT from request_redraw().
                // Process pending tray / coordinator commands directly on Wake so Show/Exit
                // works while minimized to System Tray, then return to 0% CPU/GPU Wait.
                self.redraw = false;
                self.frame();
                self.run_commands(el);
                if let Some(l) = &self.live {
                    if l.window.is_visible().unwrap_or(false) {
                        l.window.request_redraw();
                    } else {
                        self.redraw = false;
                    }
                }
                el.set_control_flow(ControlFlow::Wait);
                return;
            }
            // With non-blocking Mailbox present, pace continuous animation frames cleanly to
            // the monitor's native refresh rate so animations stay silky without spinning CPU/GPU.
            if live.config.present_mode == wgpu::PresentMode::Mailbox && self.was_animating {
                let frame_period = Duration::from_secs_f32(1.0 / live.refresh_hz.max(60.0));
                let next_at = self.last_frame_at + frame_period;
                if now < next_at {
                    el.set_control_flow(ControlFlow::WaitUntil(next_at));
                    return;
                }
            }
            live.window.request_redraw();
            el.set_control_flow(ControlFlow::Wait);
            return;
        }
        // Nothing to draw, but measurements may still be on their way.
        let mut until = self.wake_at;
        if live.renderer.stats_pending() {
            let stats = live.renderer.poll_stats();
            if self.ctx.apply_stats(stats) {
                live.window.request_redraw();
            }
            let soon = now + Duration::from_millis(8);
            until = Some(until.map_or(soon, |at| at.min(soon)));
        }
        el.set_control_flow(match until {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

/// Reads the current monitor's native refresh rate in Hz (e.g. 60, 120, 144, 165, 240).
fn monitor_refresh_hz(window: &Window) -> f32 {
    window
        .current_monitor()
        .or_else(|| window.primary_monitor())
        .and_then(|m| m.refresh_rate_millihertz())
        .map(|mhz| (mhz as f32 / 1000.0).clamp(30.0, 500.0))
        .unwrap_or(60.0)
}

/// Center the window on its monitor, smaller if it would not fit.
fn fit_on_screen(window: &Window) {
    let Some(m) = window.current_monitor().or_else(|| window.primary_monitor()) else { return };
    let (area, at) = (m.size(), m.position());
    // Room for a taskbar or dock and the title bar.
    let reserve = (96.0 * m.scale_factor()) as u32;
    let size = window.inner_size();
    let w = size.width.min(area.width.saturating_sub(reserve / 4));
    let h = size.height.min(area.height.saturating_sub(reserve));
    if (w, h) != (size.width, size.height) {
        let _ = window.request_inner_size(PhysicalSize::new(w, h));
    }
    let x = at.x + (area.width.saturating_sub(w) / 2) as i32;
    let y = at.y + (area.height.saturating_sub(h + reserve / 2) / 3) as i32;
    window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
}

fn open_url(u: &str) {
    if !(u.starts_with("https://") || u.starts_with("http://")) {
        return;
    }
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("explorer").arg(u).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(u).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(u).spawn();
    if let Err(e) = r {
        log::warn!("could not open {u}: {e}");
    }
}
