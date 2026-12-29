//! CastPlay v1.6.0 Native Rust UI — shared helpers, branding assets, date/duration formatters,
//! and UI state for Home (`440×540`), Settings (`820×620`, 5 horizontal tabs / 8 cards),
//! and Embedded Direct3D11 Stream Mode (`44px` top toolbar).

pub mod home;
pub mod other_tabs;
pub mod settings_tab;
pub mod stream_view;

use chrono::{Datelike, Local, TimeZone, Timelike};
use rust_glass::prelude::*;

pub const COMPACT_SIZE: (f32, f32) = (440.0, 540.0);
pub const EXPANDED_SIZE: (f32, f32) = (820.0, 620.0);
/// Outer logical pixel thickness for interactive edge window resizing.
pub const RESIZE_BORDER_PX: f32 = 7.0;
/// Corner logical pixel hit-zone for diagonal interactive window resizing (sized generously
/// to remain effortless to grab around the deeply rounded 28px window corners).
pub const RESIZE_CORNER_PX: f32 = 22.0;

/// Detects whether `pointer` lies in any of the 4 outer edges or 4 corners of `screen`
/// for frameless interactive window resizing.
pub fn detect_resize_edge(pointer: Vec2, screen: Rect) -> Option<ResizeEdge> {
    if !screen.contains(pointer) || screen.width() < 64.0 || screen.height() < 64.0 {
        return None;
    }
    let left_dist = pointer.x - screen.min.x;
    let right_dist = screen.max.x - pointer.x;
    let top_dist = pointer.y - screen.min.y;
    let bottom_dist = screen.max.y - pointer.y;

    let near_left = left_dist <= RESIZE_BORDER_PX;
    let near_right = right_dist <= RESIZE_BORDER_PX;
    let near_top = top_dist <= RESIZE_BORDER_PX;
    let near_bottom = bottom_dist <= RESIZE_BORDER_PX;

    if !(near_left || near_right || near_top || near_bottom) {
        return None;
    }

    let corner_left = left_dist <= RESIZE_CORNER_PX;
    let corner_right = right_dist <= RESIZE_CORNER_PX;
    let corner_top = top_dist <= RESIZE_CORNER_PX;
    let corner_bottom = bottom_dist <= RESIZE_CORNER_PX;

    if corner_top && corner_left {
        Some(ResizeEdge::NorthWest)
    } else if corner_top && corner_right {
        Some(ResizeEdge::NorthEast)
    } else if corner_bottom && corner_left {
        Some(ResizeEdge::SouthWest)
    } else if corner_bottom && corner_right {
        Some(ResizeEdge::SouthEast)
    } else if near_top {
        Some(ResizeEdge::North)
    } else if near_bottom {
        Some(ResizeEdge::South)
    } else if near_left {
        Some(ResizeEdge::West)
    } else if near_right {
        Some(ResizeEdge::East)
    } else {
        None
    }
}

/// Maps a [`ResizeEdge`] to the corresponding directional resize cursor.
pub fn cursor_for_resize_edge(edge: ResizeEdge) -> rust_glass::context::Cursor {
    use rust_glass::context::Cursor;
    match edge {
        ResizeEdge::West | ResizeEdge::East => Cursor::ResizeHorizontal,
        ResizeEdge::North | ResizeEdge::South => Cursor::ResizeVertical,
        ResizeEdge::NorthWest | ResizeEdge::SouthEast => Cursor::ResizeNwSe,
        ResizeEdge::NorthEast | ResizeEdge::SouthWest => Cursor::ResizeNeSw,
    }
}

pub const ACCENT_PRESETS: &[(&str, &str, &str)] = &[
    ("#38BDF8", "ฟ้าสกาย", "Sky Blue"),
    ("#6366F1", "คราม", "Indigo"),
    ("#A855F7", "ม่วง", "Violet"),
    ("#EC4899", "ชมพูโรส", "Rose"),
    ("#EF4444", "แดงทับทิม", "Crimson"),
    ("#F59E0B", "อำพัน", "Amber"),
    ("#10B981", "มรกต", "Emerald"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GearTabId {
    Settings = 0,
    Guide = 1,
    System = 2,
    About = 3,
    Licenses = 4,
}

impl GearTabId {
    pub const ALL: [GearTabId; 5] = [
        GearTabId::Settings,
        GearTabId::Guide,
        GearTabId::System,
        GearTabId::About,
        GearTabId::Licenses,
    ];

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(GearTabId::Settings)
    }

    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "guide" => GearTabId::Guide,
            "system" => GearTabId::System,
            "about" => GearTabId::About,
            "licenses" => GearTabId::Licenses,
            _ => GearTabId::Settings,
        }
    }

    pub fn as_name(self) -> &'static str {
        match self {
            GearTabId::Settings => "settings",
            GearTabId::Guide => "guide",
            GearTabId::System => "system",
            GearTabId::About => "about",
            GearTabId::Licenses => "licenses",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsSection {
    Performance = 0,
    Appearance = 1,
}

impl SettingsSection {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => SettingsSection::Appearance,
            _ => SettingsSection::Performance,
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "appearance" => SettingsSection::Appearance,
            _ => SettingsSection::Performance,
        }
    }

    pub fn as_name(self) -> &'static str {
        match self {
            SettingsSection::Performance => "performance",
            SettingsSection::Appearance => "appearance",
        }
    }
}

pub struct UiState {
    pub gear_open: bool,
    pub gear_morph: Spring,
    pub active_tab: GearTabId,
    pub settings_section: SettingsSection,
    pub mini_slider_preview_val: f32,
    pub mini_slider_preview_seg: usize,
    pub is_expanded_size: bool,
    pub disconnect_confirm_open: bool,
    pub disconnect_modal_animating: bool,
    pub update_banner_dismissed: bool,
    pub show_about_logs: bool,
    pub expanded_device_idx: Option<usize>,

    // Remembered user-resized logical window dimensions for Home & Settings (BUG-05)
    pub home_logical_size: (f32, f32),
    pub settings_logical_size: (f32, f32),
    pub last_gear_offset_from_center: Option<Vec2>,

    // Live drafts for text fields & sliders so editing is smooth without re-sync jitter
    pub device_name_draft: String,
    pub last_synced_device_name: String,
    pub device_name_dirty: bool,
    pub device_name_last_edit: Option<std::time::Instant>,
    pub device_name_was_focused: bool,
    pub pin_draft: String,
    pub last_synced_pin: String,
    pub hex_draft: String,
    pub last_synced_accent: String,
    pub custom_picker_color: Color,

    // About Tab Feedback form state
    pub feedback_category_idx: usize,
    pub feedback_message: String,
    pub feedback_contact: String,
    pub feedback_include_sysinfo: bool,
    pub feedback_last_cleared_seq: u64,

    // Wallpaper preset index when user disables Live Desktop (Capture-Safe mode)
    pub wallpaper_idx: usize,

    // Debounced persist deadline for scroll-wheel volume adjustments on Stream Topbar
    pub volume_scroll_persist_at: Option<std::time::Instant>,

    // Cached GPU textures
    pub logo_image: Option<ImageId>,
    pub paused_image: Option<ImageId>,
    pub paused_image_loaded: bool,
}

impl UiState {
    pub fn new() -> Self {
        Self {
            gear_open: false,
            gear_morph: Spring::new(0.0),
            active_tab: GearTabId::Settings,
            settings_section: SettingsSection::Performance,
            mini_slider_preview_val: 55.0,
            mini_slider_preview_seg: 1,
            is_expanded_size: false,
            disconnect_confirm_open: false,
            disconnect_modal_animating: false,
            update_banner_dismissed: false,
            show_about_logs: false,
            expanded_device_idx: None,
            home_logical_size: COMPACT_SIZE,
            settings_logical_size: EXPANDED_SIZE,
            last_gear_offset_from_center: None,
            device_name_draft: String::new(),
            last_synced_device_name: String::new(),
            device_name_dirty: false,
            device_name_last_edit: None,
            device_name_was_focused: false,
            pin_draft: String::new(),
            last_synced_pin: String::new(),
            hex_draft: "#38BDF8".to_string(),
            last_synced_accent: String::new(),
            custom_picker_color: parse_hex_color("#38BDF8"),
            feedback_category_idx: 0,
            feedback_message: String::new(),
            feedback_contact: String::new(),
            feedback_include_sysinfo: true,
            feedback_last_cleared_seq: 0,
            wallpaper_idx: crate::wallpaper::DEFAULT_WALLPAPER_PRESET_INDEX,
            volume_scroll_persist_at: None,
            logo_image: None,
            paused_image: None,
            paused_image_loaded: false,
        }
    }
}

/// Decodes the embedded CastPlay logo PNG into `(w, h, rgba)` for `ctx.add_image`.
pub fn load_castplay_logo_rgba() -> Option<(u32, u32, Vec<u8>)> {
    let bytes = include_bytes!("../../assets/castplay-logo.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

/// Loads any user-selected PNG or JPEG wallpaper from disk, downscaling smoothly if larger
/// than 1920×1200 to stay super light on GPU VRAM while preserving crisp quality.
pub fn load_custom_wallpaper_rgba(path: &str, is_en: bool) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| {
        if is_en {
            format!("Unable to open image file: {e}")
        } else {
            format!("ไม่สามารถเปิดไฟล์รูปภาพได้: {e}")
        }
    })?;
    let (w, h) = (img.width(), img.height());
    let resized = if w > 1920 || h > 1200 {
        img.resize(1920, 1200, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (rw, rh) = rgba.dimensions();
    Ok((rw, rh, rgba.into_raw()))
}

/// Computes CSS `object-fit: cover` UV coordinates so any portrait or landscape PNG/JPEG
/// fills the window cleanly without stretching or distortion.
pub fn compute_cover_uv(img_w: u32, img_h: u32, box_w: f32, box_h: f32) -> Rect {
    if img_w == 0 || img_h == 0 || box_w <= 1.0 || box_h <= 1.0 {
        return rect(0.0, 0.0, 1.0, 1.0);
    }
    let img_ar = img_w as f32 / img_h as f32;
    let box_ar = box_w / box_h;
    if img_ar > box_ar {
        // Image is wider than window: crop left & right evenly
        let visible_u = (box_ar / img_ar).clamp(0.01, 1.0);
        let pad_u = (1.0 - visible_u) * 0.5;
        rect(pad_u, 0.0, visible_u, 1.0)
    } else {
        // Image is taller than window: crop top & bottom evenly
        let visible_v = (img_ar / box_ar).clamp(0.01, 1.0);
        let pad_v = (1.0 - visible_v) * 0.5;
        rect(0.0, pad_v, 1.0, visible_v)
    }
}

/// Opens the native Windows File Explorer dialog filtered to PNG / JPEG images.
/// Call from a background thread so the GPU UI remains 100% responsive.
#[cfg(windows)]
pub fn pick_wallpaper_image_dialog(is_en: bool) -> Option<String> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct OpenFileNameW {
        lStructSize: u32,
        hwndOwner: isize,
        hInstance: isize,
        lpstrFilter: *const u16,
        lpstrCustomFilter: *mut u16,
        nMaxCustFilter: u32,
        nFilterIndex: u32,
        lpstrFile: *mut u16,
        nMaxFile: u32,
        lpstrFileTitle: *mut u16,
        nMaxFileTitle: u32,
        lpstrInitialDir: *const u16,
        lpstrTitle: *const u16,
        Flags: u32,
        nFileOffset: u16,
        nFileExtension: u16,
        lpstrDefExt: *const u16,
        lCustData: isize,
        lpfnHook: isize,
        lpTemplateName: *const u16,
        pvReserved: *mut core::ffi::c_void,
        dwReserved: u32,
        FlagsEx: u32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

    let filter: Vec<u16> = "Image Files (*.png;*.jpg;*.jpeg)\0*.png;*.jpg;*.jpeg\0PNG Images (*.png)\0*.png\0JPEG Images (*.jpg;*.jpeg)\0*.jpg;*.jpeg\0\0"
        .encode_utf16()
        .collect();
    let title_str = if is_en {
        "Change background wallpaper (PNG / JPEG)\0"
    } else {
        "เลือกภาพพื้นหลัง (PNG / JPEG)\0"
    };
    let title: Vec<u16> = title_str.encode_utf16().collect();
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OpenFileNameW {
        lStructSize: std::mem::size_of::<OpenFileNameW>() as u32,
        hwndOwner: 0,
        hInstance: 0,
        lpstrFilter: filter.as_ptr(),
        lpstrCustomFilter: std::ptr::null_mut(),
        nMaxCustFilter: 0,
        nFilterIndex: 1,
        lpstrFile: file_buf.as_mut_ptr(),
        nMaxFile: file_buf.len() as u32,
        lpstrFileTitle: std::ptr::null_mut(),
        nMaxFileTitle: 0,
        lpstrInitialDir: std::ptr::null(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        nFileOffset: 0,
        nFileExtension: 0,
        lpstrDefExt: std::ptr::null(),
        lCustData: 0,
        lpfnHook: 0,
        lpTemplateName: std::ptr::null(),
        pvReserved: std::ptr::null_mut(),
        dwReserved: 0,
        FlagsEx: 0,
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..len]);
    if path.trim().is_empty() {
        None
    } else {
        Some(path)
    }
}

#[cfg(not(windows))]
pub fn pick_wallpaper_image_dialog(_is_en: bool) -> Option<String> {
    None
}

/// Opens the native Windows Folder Picker (`IFileOpenDialog` with `FOS_PICKFOLDERS`).
/// Call from a background thread so the GPU UI remains 100% responsive.
#[cfg(windows)]
pub fn pick_folder_dialog(is_en: bool) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
        SIGDN_FILESYSPATH,
    };

    unsafe {
        let com_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> Option<String> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let opts = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)
                .ok()?;
            let title_str = if is_en {
                "Choose Output Folder for Screenshots & Recordings\0"
            } else {
                "เลือกโฟลเดอร์สำหรับบันทึกภาพหน้าจอและวิดีโอ\0"
            };
            let title: Vec<u16> = title_str.encode_utf16().collect();
            let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));
            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok()?;
            CoTaskMemFree(Some(pwstr.0 as *const _));
            let trimmed = path.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        })();
        if com_init {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn pick_folder_dialog(_is_en: bool) -> Option<String> {
    None
}

/// Parses `"#RRGGBB"` (or `"#RGB"`) into a `rust_glass::Color`.
pub fn parse_hex_color(hex: &str) -> Color {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color::rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        }
    }
    Color::rgb(0x38 as f32 / 255.0, 0xBD as f32 / 255.0, 0xF8 as f32 / 255.0)
}

/// Formats a `rust_glass::Color` as uppercase `"#RRGGBB"`.
pub fn color_to_hex(c: Color) -> String {
    let a = c.to_array();
    let r = (a[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (a[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (a[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Bilingual inline selector helper (`th` when Thai, `en` when English).
#[inline]
pub fn tr<'a>(is_en: bool, th: &'a str, en: &'a str) -> &'a str {
    if is_en { en } else { th }
}

const THAI_MONTHS: [&str; 12] = [
    "ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.",
    "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค.",
];

const EN_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun",
    "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Formats timestamp ms strictly matching CastPlay v1.6.0 regional rules:
/// - Thai (`!is_en`): `23 ธ.ค. 2569` (Buddhist Era +543)
/// - English (`is_en`): `23 Dec 2026` (AD)
pub fn format_date_full(ms: i64, is_en: bool) -> String {
    let Some(dt) = Local.timestamp_millis_opt(ms).single() else {
        return "-".into();
    };
    let m_idx = (dt.month().saturating_sub(1) as usize).min(11);
    if is_en {
        format!("{} {} {}", dt.day(), EN_MONTHS[m_idx], dt.year())
    } else {
        format!("{} {} {}", dt.day(), THAI_MONTHS[m_idx], dt.year() + 543)
    }
}

/// Formats clock time strictly matching CastPlay v1.6.0 regional rules:
/// - Thai (`!is_en`): 24-hour (`18:00:08` or `18:00`)
/// - English (`is_en`): 12-hour AM/PM (`06:00:08 PM` or `06:00 PM`)
pub fn format_time_full(ms: i64, is_en: bool, include_seconds: bool) -> String {
    let Some(dt) = Local.timestamp_millis_opt(ms).single() else {
        return "-".into();
    };
    let h = dt.hour();
    let m = dt.minute();
    let s = dt.second();
    if !is_en {
        if include_seconds {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{h:02}:{m:02}")
        }
    } else {
        let ampm = if h >= 12 { "PM" } else { "AM" };
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        if include_seconds {
            format!("{h12:02}:{m:02}:{s:02} {ampm}")
        } else {
            format!("{h12:02}:{m:02} {ampm}")
        }
    }
}

pub fn format_last_connected(ms: i64, is_en: bool) -> String {
    format!(
        "{} {}",
        format_date_full(ms, is_en),
        format_time_full(ms, is_en, false)
    )
}

pub fn format_duration(total_sec: u64, is_en: bool) -> String {
    if total_sec == 0 {
        return "-".into();
    }
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    if is_en {
        if h > 0 {
            format!("{h}h {m}m {s}s")
        } else if m > 0 {
            format!("{m}m {s}s")
        } else {
            format!("{s}s")
        }
    } else if h > 0 {
        format!("{h} ชม. {m} นาที {s} วิ")
    } else if m > 0 {
        format!("{m} นาที {s} วิ")
    } else {
        format!("{s} วิ")
    }
}

pub fn format_elapsed_clock(started_ms: i64) -> String {
    let now_ms = chrono::Utc::now().timestamp_millis();
    let sec = ((now_ms - started_ms).max(0) / 1000) as u64;
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}
