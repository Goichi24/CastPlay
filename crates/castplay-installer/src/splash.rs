//! Compact Frameless Windows 11 Splash Window (`360×400`) for CastPlay One-Click Web Installer.
//!
//! Features:
//! - Pure Win32 + software anti-aliased 32-bit DIB + ClearType `Segoe UI` (zero GPU/WebView bloat)
//! - Windows 11 rounded corners (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`)
//! - Automatic Windows Light / Dark theme in CastPlay's botanical green-white glass palette
//! - Embedded CastPlay logo, live status text, determinate/indeterminate emerald progress bar
//! - Interactive Close (`×`) button for safe cancellation + Retry button on error/offline

#[cfg(windows)]
mod win_impl {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWA_WINDOW_CORNER_PREFERENCE,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC,
        DeleteObject, DrawTextW, EndPaint, InvalidateRect, SelectObject, SetBkMode, SetTextColor,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
        DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
        DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_SWISS, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
        SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{
        GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetMessageW, GetWindowLongPtrW, KillTimer, LoadCursorW, LoadIconW, PostMessageW,
        PostQuitMessage, RegisterClassExW, SendMessageW, SetTimer,
        SetWindowLongPtrW, ShowWindow, SystemParametersInfoW, TranslateMessage, CS_HREDRAW,
        CS_VREDRAW, GWLP_USERDATA, HTCAPTION, IDC_ARROW, IDC_HAND, MSG, SPI_GETWORKAREA, SW_SHOW,
        WM_APP, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
        WM_NCLBUTTONDOWN, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_CLIPCHILDREN,
        WS_EX_APPWINDOW, WS_POPUP,
    };

    use crate::install::{run_install, run_uninstall, InstallerCli, ProgressUpdate};

    const LOGICAL_W: i32 = 360;
    const LOGICAL_H: i32 = 400;
    const WM_WORKER_UPDATE: u32 = WM_APP + 1;
    const WM_WORKER_DONE: u32 = WM_APP + 2;
    const TIMER_ANIM_ID: usize = 1;
    const LOGO_PNG: &[u8] = include_bytes!("../../../assets/castplay-logo.png");

    struct LogoBitmap {
        w: u32,
        h: u32,
        rgba: Vec<u8>,
    }

    fn decode_embedded_logo() -> Option<LogoBitmap> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(LOGO_PNG));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let buf_size = reader.output_buffer_size()?;
        let mut buf = vec![0u8; buf_size];
        let info = reader.next_frame(&mut buf).ok()?;
        let raw = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                for px in raw.as_chunks::<3>().0 {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
                out
            }
            _ => return None,
        };
        Some(LogoBitmap {
            w: info.width,
            h: info.height,
            rgba,
        })
    }

    fn detect_windows_dark_mode() -> bool {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        ) {
            if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
                return val == 0;
            }
        }
        false
    }

    #[derive(Clone)]
    struct SharedUiState {
        status: String,
        detail: String,
        progress: Option<f32>,
        error: Option<String>,
        finished: bool,
        running: bool,
    }

    struct SplashApp {
        cli: InstallerCli,
        dark: bool,
        logo: Option<LogoBitmap>,
        shared: Arc<Mutex<SharedUiState>>,
        cancel: Arc<AtomicBool>,
        hwnd: isize,
        tick: f32,
        hover_close: bool,
        hover_retry: bool,
        pressed_close: bool,
        pressed_retry: bool,
    }

    impl SplashApp {
        fn close_btn_rect(scale: f32) -> (f32, f32, f32, f32) {
            let s = |v: f32| v * scale;
            (s(318.0), s(14.0), s(346.0), s(42.0))
        }

        fn retry_btn_rect(scale: f32) -> (f32, f32, f32, f32) {
            let s = |v: f32| v * scale;
            (s(110.0), s(316.0), s(250.0), s(352.0))
        }

        fn hit(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
            x >= r.0 && x <= r.2 && y >= r.1 && y <= r.3
        }

        fn start_worker(&mut self) {
            {
                let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                if g.running {
                    return;
                }
                g.running = true;
                g.error = None;
                g.finished = false;
                g.status = if self.cli.uninstall {
                    "Uninstalling CastPlay...".to_string()
                } else {
                    "Checking for updates...".to_string()
                };
                g.detail = if self.cli.uninstall {
                    "Preparing removal...".to_string()
                } else {
                    "Connecting to GitHub Releases...".to_string()
                };
                g.progress = None;
            }
            self.cancel.store(false, Ordering::SeqCst);

            let shared = self.shared.clone();
            let cancel = self.cancel.clone();
            let hwnd_raw = self.hwnd;
            let cli = self.cli;

            let _ = std::thread::Builder::new()
                .name("castplay-installer-worker".into())
                .spawn(move || {
                    let post_update = |u: ProgressUpdate| {
                        {
                            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                            g.status = u.status;
                            g.detail = u.detail;
                            g.progress = u.progress;
                        }
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_WORKER_UPDATE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    };

                    let result = if cli.uninstall {
                        run_uninstall(cli.purge_data, post_update)
                    } else {
                        run_install(&cancel, post_update)
                    };

                    {
                        let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                        g.running = false;
                        match result {
                            Ok(()) => {
                                g.finished = true;
                                g.error = None;
                            }
                            Err(err) => {
                                g.error = Some(err);
                                g.progress = Some(0.0);
                            }
                        }
                    }

                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            WM_WORKER_DONE,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                });
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    // ---- Lightweight Anti-Aliased Software Canvas (BGRA premultiplied-ready 32-bit DIB) ----

    #[inline]
    fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    struct Canvas<'a> {
        buf: &'a mut [u8],
        w: usize,
        h: usize,
    }

    #[derive(Clone, Copy)]
    struct BoxF {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    }

    impl Canvas<'_> {
        #[inline]
        fn blend_pixel(&mut self, idx: usize, r: u8, g: u8, b: u8, a: f32) {
            let alpha = a.clamp(0.0, 1.0);
            if alpha <= 0.001 {
                return;
            }
            let inv = 1.0 - alpha;
            let db = self.buf[idx] as f32;
            let dg = self.buf[idx + 1] as f32;
            let dr = self.buf[idx + 2] as f32;
            self.buf[idx] = (b as f32 * alpha + db * inv).round().clamp(0.0, 255.0) as u8;
            self.buf[idx + 1] = (g as f32 * alpha + dg * inv).round().clamp(0.0, 255.0) as u8;
            self.buf[idx + 2] = (r as f32 * alpha + dr * inv).round().clamp(0.0, 255.0) as u8;
            self.buf[idx + 3] = 255;
        }

        fn fill_rounded_rect(&mut self, b: BoxF, radius: f32, color: (u8, u8, u8, f32)) {
            let cx = (b.x0 + b.x1) * 0.5;
            let cy = (b.y0 + b.y1) * 0.5;
            let hx = ((b.x1 - b.x0) * 0.5).max(0.5);
            let hy = ((b.y1 - b.y0) * 0.5).max(0.5);
            let r = radius.min(hx).min(hy);
            let min_x = (b.x0.floor() as i32 - 2).clamp(0, self.w as i32) as usize;
            let max_x = (b.x1.ceil() as i32 + 2).clamp(0, self.w as i32) as usize;
            let min_y = (b.y0.floor() as i32 - 2).clamp(0, self.h as i32) as usize;
            let max_y = (b.y1.ceil() as i32 + 2).clamp(0, self.h as i32) as usize;

            for py in min_y..max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..max_x {
                    let fx = px as f32 + 0.5;
                    let d = sd_rounded_rect(fx, fy, cx, cy, hx, hy, r);
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.001 {
                        let idx = (py * self.w + px) * 4;
                        self.blend_pixel(idx, color.0, color.1, color.2, color.3 * cov);
                    }
                }
            }
        }

        fn stroke_rounded_rect(
            &mut self,
            b: BoxF,
            radius: f32,
            thickness: f32,
            color: (u8, u8, u8, f32),
        ) {
            let cx = (b.x0 + b.x1) * 0.5;
            let cy = (b.y0 + b.y1) * 0.5;
            let hx = ((b.x1 - b.x0) * 0.5).max(0.5);
            let hy = ((b.y1 - b.y0) * 0.5).max(0.5);
            let r = radius.min(hx).min(hy);
            let half_t = thickness * 0.5;
            let min_x = (b.x0.floor() as i32 - 3).clamp(0, self.w as i32) as usize;
            let max_x = (b.x1.ceil() as i32 + 3).clamp(0, self.w as i32) as usize;
            let min_y = (b.y0.floor() as i32 - 3).clamp(0, self.h as i32) as usize;
            let max_y = (b.y1.ceil() as i32 + 3).clamp(0, self.h as i32) as usize;

            for py in min_y..max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..max_x {
                    let fx = px as f32 + 0.5;
                    let d = sd_rounded_rect(fx, fy, cx, cy, hx, hy, r).abs() - half_t;
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.001 {
                        let idx = (py * self.w + px) * 4;
                        self.blend_pixel(idx, color.0, color.1, color.2, color.3 * cov);
                    }
                }
            }
        }

        fn draw_rounded_logo(&mut self, logo: &LogoBitmap, b: BoxF, radius: f32) {
            let size = (b.x1 - b.x0).max(1.0);
            let cx = (b.x0 + b.x1) * 0.5;
            let cy = (b.y0 + b.y1) * 0.5;
            let half = size * 0.5;
            let min_x = (b.x0.floor() as i32 - 1).clamp(0, self.w as i32) as usize;
            let max_x = (b.x1.ceil() as i32 + 1).clamp(0, self.w as i32) as usize;
            let min_y = (b.y0.floor() as i32 - 1).clamp(0, self.h as i32) as usize;
            let max_y = (b.y1.ceil() as i32 + 1).clamp(0, self.h as i32) as usize;

            for py in min_y..max_y {
                let fy = py as f32 + 0.5;
                let v = ((fy - b.y0) / size).clamp(0.0, 0.9999) * (logo.h - 1) as f32;
                let sy0 = v.floor() as u32;
                let sy1 = (sy0 + 1).min(logo.h - 1);
                let tv = v - sy0 as f32;
                for px in min_x..max_x {
                    let fx = px as f32 + 0.5;
                    let d = sd_rounded_rect(fx, fy, cx, cy, half, half, radius);
                    let mask = (0.5 - d).clamp(0.0, 1.0);
                    if mask <= 0.001 {
                        continue;
                    }
                    let u = ((fx - b.x0) / size).clamp(0.0, 0.9999) * (logo.w - 1) as f32;
                    let sx0 = u.floor() as u32;
                    let sx1 = (sx0 + 1).min(logo.w - 1);
                    let tu = u - sx0 as f32;

                    let sample = |sx: u32, sy: u32| -> [f32; 4] {
                        let i = ((sy * logo.w + sx) * 4) as usize;
                        [
                            logo.rgba[i] as f32,
                            logo.rgba[i + 1] as f32,
                            logo.rgba[i + 2] as f32,
                            logo.rgba[i + 3] as f32 / 255.0,
                        ]
                    };
                    let c00 = sample(sx0, sy0);
                    let c10 = sample(sx1, sy0);
                    let c01 = sample(sx0, sy1);
                    let c11 = sample(sx1, sy1);
                    let r = lerp_f(lerp_f(c00[0], c10[0], tu), lerp_f(c01[0], c11[0], tu), tv);
                    let g = lerp_f(lerp_f(c00[1], c10[1], tu), lerp_f(c01[1], c11[1], tu), tv);
                    let bl = lerp_f(lerp_f(c00[2], c10[2], tu), lerp_f(c01[2], c11[2], tu), tv);
                    let a = lerp_f(lerp_f(c00[3], c10[3], tu), lerp_f(c01[3], c11[3], tu), tv);

                    let idx = (py * self.w + px) * 4;
                    self.blend_pixel(idx, r as u8, g as u8, bl as u8, a * mask);
                }
            }
        }

        fn draw_close_x(
            &mut self,
            center: (f32, f32),
            arm: f32,
            thickness: f32,
            color: (u8, u8, u8, f32),
        ) {
            let (cx, cy) = center;
            let min_x = ((cx - arm - 3.0).floor() as i32).clamp(0, self.w as i32) as usize;
            let max_x = ((cx + arm + 3.0).ceil() as i32).clamp(0, self.w as i32) as usize;
            let min_y = ((cy - arm - 3.0).floor() as i32).clamp(0, self.h as i32) as usize;
            let max_y = ((cy + arm + 3.0).ceil() as i32).clamp(0, self.h as i32) as usize;
            let half_t = thickness * 0.5;

            let seg_dist = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
                let pax = px - ax;
                let pay = py - ay;
                let bax = bx - ax;
                let bay = by - ay;
                let h_proj =
                    ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
                (pax - bax * h_proj).hypot(pay - bay * h_proj)
            };

            for py in min_y..max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..max_x {
                    let fx = px as f32 + 0.5;
                    let d1 = seg_dist(fx, fy, cx - arm, cy - arm, cx + arm, cy + arm);
                    let d2 = seg_dist(fx, fy, cx + arm, cy - arm, cx - arm, cy + arm);
                    let d = d1.min(d2) - half_t;
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 0.001 {
                        let idx = (py * self.w + px) * 4;
                        self.blend_pixel(idx, color.0, color.1, color.2, color.3 * cov);
                    }
                }
            }
        }
    }

    fn sd_rounded_rect(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
        let qx = (px - cx).abs() - hx + r;
        let qy = (py - cy).abs() - hy + r;
        let out = qx.max(0.0).hypot(qy.max(0.0));
        let inside = qx.max(qy).min(0.0);
        out + inside - r
    }

    fn render_background(buf: &mut [u8], w: usize, h: usize, dark: bool) {
        let inv_w = 1.0 / w.max(1) as f32;
        let inv_h = 1.0 / h.max(1) as f32;

        for py in 0..h {
            let ny = py as f32 * inv_h;
            for px in 0..w {
                let nx = px as f32 * inv_w;
                let diag = (nx * 0.55 + ny * 0.45).clamp(0.0, 1.0);

                let (mut r, mut g, mut b) = if dark {
                    // Deep Emerald Obsidian Glass backdrop
                    (
                        lerp_f(11.0, 17.0, diag),
                        lerp_f(22.0, 32.0, diag),
                        lerp_f(20.0, 29.0, diag),
                    )
                } else {
                    // Sunlit Botanical Green & Pearl White backdrop
                    (
                        lerp_f(232.0, 246.0, diag),
                        lerp_f(248.0, 253.0, diag),
                        lerp_f(239.0, 249.0, diag),
                    )
                };

                // Top-left soft emerald aura
                let d1 = ((nx - 0.16).powi(2) + (ny - 0.14).powi(2)) / 0.28;
                let glow1 = (-d1 * 2.2).exp() * if dark { 0.28 } else { 0.24 };
                r = lerp_f(r, 16.0, glow1);
                g = lerp_f(g, 185.0, glow1);
                b = lerp_f(b, 129.0, glow1);

                // Bottom-right forest emerald mist
                let d2 = ((nx - 0.86).powi(2) + (ny - 0.84).powi(2)) / 0.30;
                let glow2 = (-d2 * 2.1).exp() * if dark { 0.22 } else { 0.18 };
                r = lerp_f(r, 5.0, glow2);
                g = lerp_f(g, 150.0, glow2);
                b = lerp_f(b, 105.0, glow2);

                let idx = (py * w + px) * 4;
                buf[idx] = b.clamp(0.0, 255.0) as u8;
                buf[idx + 1] = g.clamp(0.0, 255.0) as u8;
                buf[idx + 2] = r.clamp(0.0, 255.0) as u8;
                buf[idx + 3] = 255;
            }
        }
    }

    unsafe fn paint_splash(hwnd: HWND, app: &SplashApp) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1) as usize;
        let h = (rc.bottom - rc.top).max(1) as usize;
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let s = |v: f32| v * scale;

        let mem_dc = CreateCompatibleDC(hdc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0);
        if let Ok(bmp) = dib {
            let old_bmp = SelectObject(mem_dc, bmp);
            if !bits_ptr.is_null() {
                let buf = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, w * h * 4);
                render_background(buf, w, h, app.dark);
                let mut canvas = Canvas { buf, w, h };

                // Inner frosted Liquid Glass card surface
                let card_fill = if app.dark {
                    (24, 38, 35, 0.72)
                } else {
                    (255, 255, 255, 0.76)
                };
                let card_rim = if app.dark {
                    (167, 243, 208, 0.22)
                } else {
                    (255, 255, 255, 0.94)
                };
                let card_box = BoxF {
                    x0: s(14.0),
                    y0: s(14.0),
                    x1: w as f32 - s(14.0),
                    y1: h as f32 - s(14.0),
                };
                canvas.fill_rounded_rect(card_box, s(22.0), card_fill);
                canvas.stroke_rounded_rect(card_box, s(22.0), s(1.3), card_rim);

                // Subtle outer Emerald border
                canvas.stroke_rounded_rect(
                    BoxF {
                        x0: s(1.0),
                        y0: s(1.0),
                        x1: w as f32 - s(1.0),
                        y1: h as f32 - s(1.0),
                    },
                    s(12.0),
                    s(1.2),
                    if app.dark {
                        (16, 185, 129, 0.30)
                    } else {
                        (5, 150, 105, 0.24)
                    },
                );

                // Logo squircle halo + CastPlay Logo
                let logo_sz = s(82.0);
                let lx = (w as f32 - logo_sz) * 0.5;
                let ly = s(52.0);
                let halo_box = BoxF {
                    x0: lx - s(5.0),
                    y0: ly - s(5.0),
                    x1: lx + logo_sz + s(5.0),
                    y1: ly + logo_sz + s(5.0),
                };
                canvas.fill_rounded_rect(
                    halo_box,
                    s(24.0),
                    if app.dark {
                        (16, 185, 129, 0.16)
                    } else {
                        (255, 255, 255, 0.86)
                    },
                );
                if let Some(logo) = &app.logo {
                    canvas.draw_rounded_logo(
                        logo,
                        BoxF {
                            x0: lx,
                            y0: ly,
                            x1: lx + logo_sz,
                            y1: ly + logo_sz,
                        },
                        s(20.0),
                    );
                }
                canvas.stroke_rounded_rect(
                    halo_box,
                    s(24.0),
                    s(1.2),
                    if app.dark {
                        (167, 243, 208, 0.32)
                    } else {
                        (16, 185, 129, 0.35)
                    },
                );

                // Close (X) button top-right
                let cr = SplashApp::close_btn_rect(scale);
                let close_bg = if app.pressed_close {
                    (239, 68, 68, 0.85)
                } else if app.hover_close {
                    (239, 68, 68, 0.72)
                } else if app.dark {
                    (255, 255, 255, 0.08)
                } else {
                    (6, 78, 59, 0.07)
                };
                canvas.fill_rounded_rect(
                    BoxF {
                        x0: cr.0,
                        y0: cr.1,
                        x1: cr.2,
                        y1: cr.3,
                    },
                    s(14.0),
                    close_bg,
                );
                let x_col = if app.hover_close || app.pressed_close {
                    (255, 255, 255, 0.96)
                } else if app.dark {
                    (226, 242, 236, 0.86)
                } else {
                    (6, 78, 59, 0.80)
                };
                canvas.draw_close_x(
                    ((cr.0 + cr.2) * 0.5, (cr.1 + cr.3) * 0.5),
                    s(4.6),
                    s(1.6),
                    x_col,
                );

                let state = app.shared.lock().unwrap_or_else(|e| e.into_inner()).clone();

                // Progress bar track
                let bar_x0 = s(42.0);
                let bar_x1 = w as f32 - s(42.0);
                let bar_y0 = s(270.0);
                let bar_y1 = s(280.0);
                let bar_w = (bar_x1 - bar_x0).max(1.0);
                let track_col = if app.dark {
                    (255, 255, 255, 0.12)
                } else {
                    (5, 150, 105, 0.14)
                };
                let bar_box = BoxF {
                    x0: bar_x0,
                    y0: bar_y0,
                    x1: bar_x1,
                    y1: bar_y1,
                };
                canvas.fill_rounded_rect(bar_box, s(5.0), track_col);

                if state.error.is_none() {
                    match state.progress {
                        Some(p) => {
                            let fill_w = (bar_w * p.clamp(0.0, 1.0))
                                .max(if p > 0.0 { s(10.0) } else { 0.0 });
                            if fill_w > 0.5 {
                                canvas.fill_rounded_rect(
                                    BoxF {
                                        x0: bar_x0,
                                        y0: bar_y0,
                                        x1: bar_x0 + fill_w,
                                        y1: bar_y1,
                                    },
                                    s(5.0),
                                    (16, 185, 129, 0.95),
                                );
                            }
                        }
                        None => {
                            // Smooth indeterminate capsule gliding across track
                            let seg_w = bar_w * 0.34;
                            let travel = bar_w + seg_w;
                            let pos = (app.tick * 1.45).fract() * travel - seg_w;
                            let sx0 = (bar_x0 + pos).max(bar_x0);
                            let sx1 = (bar_x0 + pos + seg_w).min(bar_x1);
                            if sx1 - sx0 > s(4.0) {
                                canvas.fill_rounded_rect(
                                    BoxF {
                                        x0: sx0,
                                        y0: bar_y0,
                                        x1: sx1,
                                        y1: bar_y1,
                                    },
                                    s(5.0),
                                    (16, 185, 129, 0.92),
                                );
                            }
                        }
                    }
                } else {
                    // Error state bar accent + Retry button
                    canvas.fill_rounded_rect(bar_box, s(5.0), (239, 68, 68, 0.35));
                    let rr = SplashApp::retry_btn_rect(scale);
                    let btn_col = if app.pressed_retry {
                        (4, 120, 87, 1.0)
                    } else if app.hover_retry {
                        (5, 150, 105, 1.0)
                    } else {
                        (16, 185, 129, 0.96)
                    };
                    canvas.fill_rounded_rect(
                        BoxF {
                            x0: rr.0,
                            y0: rr.1,
                            x1: rr.2,
                            y1: rr.3,
                        },
                        s(18.0),
                        btn_col,
                    );
                }

                // ClearType typography directly onto DIB DC
                let _ = SetBkMode(mem_dc, TRANSPARENT);
                let make_font = |pt: f32, weight: i32| {
                    let face = to_wide_null("Segoe UI");
                    let mut name = [0u16; 32];
                    for (i, ch) in face.iter().take(31).enumerate() {
                        name[i] = *ch;
                    }
                    CreateFontW(
                        -(pt * scale).round() as i32,
                        0,
                        0,
                        0,
                        weight,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET.0 as u32,
                        OUT_DEFAULT_PRECIS.0 as u32,
                        CLIP_DEFAULT_PRECIS.0 as u32,
                        CLEARTYPE_QUALITY.0 as u32,
                        (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                        PCWSTR(name.as_ptr()),
                    )
                };

                let col_primary = if app.dark {
                    COLORREF(0x00F4_FDF9)
                } else {
                    COLORREF(0x0016_2E05)
                };
                let col_accent = if app.dark {
                    COLORREF(0x0099_D334)
                } else {
                    COLORREF(0x0057_7804)
                };
                let col_muted = if app.dark {
                    COLORREF(0x00B8_C8C0)
                } else {
                    COLORREF(0x0046_6516)
                };
                let col_error = if app.dark {
                    COLORREF(0x0071_71F8)
                } else {
                    COLORREF(0x0026_26DC)
                };

                let draw_text = |text: &str,
                                 font,
                                 color: COLORREF,
                                 mut rect: RECT,
                                 flags| {
                    let old_f = SelectObject(mem_dc, font);
                    let _ = SetTextColor(mem_dc, color);
                    let mut wide: Vec<u16> = text.encode_utf16().collect();
                    let _ = DrawTextW(mem_dc, &mut wide, &mut rect, flags);
                    SelectObject(mem_dc, old_f);
                };

                let f_title = make_font(26.0, 700);
                let f_sub = make_font(13.0, 600);
                let f_status = make_font(15.0, 600);
                let f_detail = make_font(12.5, 400);
                let f_btn = make_font(14.0, 600);
                let f_footer = make_font(11.0, 400);

                draw_text(
                    "CastPlay",
                    f_title,
                    col_primary,
                    RECT {
                        left: s(20.0) as i32,
                        top: s(148.0) as i32,
                        right: w as i32 - s(20.0) as i32,
                        bottom: s(184.0) as i32,
                    },
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );

                let subtitle = if app.cli.uninstall {
                    "CastPlay Uninstaller"
                } else {
                    "One-Click Web Installer"
                };
                draw_text(
                    subtitle,
                    f_sub,
                    col_accent,
                    RECT {
                        left: s(20.0) as i32,
                        top: s(184.0) as i32,
                        right: w as i32 - s(20.0) as i32,
                        bottom: s(206.0) as i32,
                    },
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );

                if let Some(err) = &state.error {
                    draw_text(
                        "Installation could not complete",
                        f_status,
                        col_error,
                        RECT {
                            left: s(28.0) as i32,
                            top: s(222.0) as i32,
                            right: w as i32 - s(28.0) as i32,
                            bottom: s(246.0) as i32,
                        },
                        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                    );
                    draw_text(
                        err,
                        f_detail,
                        col_muted,
                        RECT {
                            left: s(32.0) as i32,
                            top: s(284.0) as i32,
                            right: w as i32 - s(32.0) as i32,
                            bottom: s(314.0) as i32,
                        },
                        DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
                    );
                    let rr = SplashApp::retry_btn_rect(scale);
                    draw_text(
                        "Retry",
                        f_btn,
                        COLORREF(0x00FF_FFFF),
                        RECT {
                            left: rr.0 as i32,
                            top: rr.1 as i32,
                            right: rr.2 as i32,
                            bottom: rr.3 as i32,
                        },
                        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                    );
                } else {
                    draw_text(
                        &state.status,
                        f_status,
                        col_primary,
                        RECT {
                            left: s(28.0) as i32,
                            top: s(232.0) as i32,
                            right: w as i32 - s(28.0) as i32,
                            bottom: s(260.0) as i32,
                        },
                        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    draw_text(
                        &state.detail,
                        f_detail,
                        col_muted,
                        RECT {
                            left: s(28.0) as i32,
                            top: s(290.0) as i32,
                            right: w as i32 - s(28.0) as i32,
                            bottom: s(316.0) as i32,
                        },
                        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }

                draw_text(
                    "By.Goichi24  •  Zero-UAC Installer",
                    f_footer,
                    col_muted,
                    RECT {
                        left: s(20.0) as i32,
                        top: h as i32 - s(38.0) as i32,
                        right: w as i32 - s(20.0) as i32,
                        bottom: h as i32 - s(18.0) as i32,
                    },
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );

                let _ = DeleteObject(f_title);
                let _ = DeleteObject(f_sub);
                let _ = DeleteObject(f_status);
                let _ = DeleteObject(f_detail);
                let _ = DeleteObject(f_btn);
                let _ = DeleteObject(f_footer);
            }

            let _ = BitBlt(hdc, 0, 0, w as i32, h as i32, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            let _ = DeleteObject(bmp);
        }
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SplashApp;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let app = &mut *ptr;
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };

        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                paint_splash(hwnd, app);
                LRESULT(0)
            }
            WM_TIMER => {
                app.tick += 0.033;
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_WORKER_UPDATE => {
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_WORKER_DONE => {
                let finished = app
                    .shared
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .finished;
                let _ = InvalidateRect(hwnd, None, false);
                if finished {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let has_err = app
                    .shared
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .error
                    .is_some();
                let next_close = SplashApp::hit(SplashApp::close_btn_rect(scale), x, y);
                let next_retry =
                    has_err && SplashApp::hit(SplashApp::retry_btn_rect(scale), x, y);
                if next_close != app.hover_close || next_retry != app.hover_retry {
                    app.hover_close = next_close;
                    app.hover_retry = next_retry;
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let cur = if app.hover_close || app.hover_retry {
                    LoadCursorW(None, IDC_HAND)
                } else {
                    LoadCursorW(None, IDC_ARROW)
                };
                if let Ok(c) = cur {
                    windows::Win32::UI::WindowsAndMessaging::SetCursor(c);
                }
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let has_err = app
                    .shared
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .error
                    .is_some();
                if SplashApp::hit(SplashApp::close_btn_rect(scale), x, y) {
                    app.pressed_close = true;
                    let _ = InvalidateRect(hwnd, None, false);
                } else if has_err && SplashApp::hit(SplashApp::retry_btn_rect(scale), x, y) {
                    app.pressed_retry = true;
                    let _ = InvalidateRect(hwnd, None, false);
                } else {
                    // Allow effortless dragging of the frameless splash window
                    let _ = ReleaseCapture();
                    let _ = SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        WPARAM(HTCAPTION as usize),
                        LPARAM(0),
                    );
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let was_close = app.pressed_close;
                let was_retry = app.pressed_retry;
                app.pressed_close = false;
                app.pressed_retry = false;

                if was_close && SplashApp::hit(SplashApp::close_btn_rect(scale), x, y) {
                    app.cancel.store(true, Ordering::SeqCst);
                    let _ = DestroyWindow(hwnd);
                } else if was_retry && SplashApp::hit(SplashApp::retry_btn_rect(scale), x, y) {
                    app.start_worker();
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                app.cancel.store(true, Ordering::SeqCst);
                let _ = KillTimer(hwnd, TIMER_ANIM_ID);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn run_splash_ui(cli: InstallerCli) -> Result<(), String> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let hinstance = GetModuleHandleW(None)
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let class_name = to_wide_null("CastPlayInstallerSplashClass");
            let icon = LoadIconW(hinstance, PCWSTR(std::ptr::without_provenance::<u16>(1)))
                .unwrap_or_default();

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                hIcon: icon,
                hIconSm: icon,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let dark = detect_windows_dark_mode();
            let mut work = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            };
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut work as *mut _ as *mut _),
                windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );

            // Create hidden first so we can query exact monitor DPI, apply rounded corners,
            // and center precisely before revealing with zero white flash.
            let title_w = to_wide_null("CastPlay Installer");
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                LOGICAL_W,
                LOGICAL_H,
                None,
                None,
                hinstance,
                None,
            )
            .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
            let win_w = (LOGICAL_W as f32 * scale).round() as i32;
            let win_h = (LOGICAL_H as f32 * scale).round() as i32;
            let pos_x = work.left + ((work.right - work.left) - win_w) / 2;
            let pos_y = work.top + ((work.bottom - work.top) - win_h) / 2;

            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                hwnd,
                None,
                pos_x,
                pos_y,
                win_w,
                win_h,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
            );

            let corner_pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );
            let dark_attr = windows::Win32::Foundation::BOOL(if dark { 1 } else { 0 });
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_attr as *const _ as *const _,
                std::mem::size_of_val(&dark_attr) as u32,
            );

            let mut app = Box::new(SplashApp {
                cli,
                dark,
                logo: decode_embedded_logo(),
                shared: Arc::new(Mutex::new(SharedUiState {
                    status: if cli.uninstall {
                        "Uninstalling CastPlay...".to_string()
                    } else {
                        "Checking for updates...".to_string()
                    },
                    detail: String::new(),
                    progress: None,
                    error: None,
                    finished: false,
                    running: false,
                })),
                cancel: Arc::new(AtomicBool::new(false)),
                hwnd: hwnd.0 as isize,
                tick: 0.0,
                hover_close: false,
                hover_retry: false,
                pressed_close: false,
                pressed_retry: false,
            });

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *app as *mut SplashApp) as isize);
            app.start_worker();
            let _ = SetTimer(hwnd, TIMER_ANIM_ID, 33, None);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _unused = POINT::default();
            Ok(())
        }
    }
}

#[cfg(windows)]
pub use win_impl::run_splash_ui;

#[cfg(not(windows))]
pub fn run_splash_ui(_cli: crate::install::InstallerCli) -> Result<(), String> {
    Err("Splash UI is only supported on Windows.".to_string())
}
