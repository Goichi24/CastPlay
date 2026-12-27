use std::path::{Path, PathBuf};

use image::{DynamicImage, GenericImageView, ImageFormat, RgbaImage};

#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
#[cfg(windows)]
use windows::Win32::System::Com::CoTaskMemFree;
#[cfg(windows)]
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// Decodes a JPEG frame from bytes, auto-crops symmetric black bars, and returns the resulting image.
pub fn decode_and_crop_jpeg(jpeg_bytes: &[u8]) -> Option<DynamicImage> {
    let img = image::load_from_memory(jpeg_bytes).ok()?;
    Some(auto_crop_black_bars(&img))
}

/// Automatically detects and crops symmetric pure-black pillarbox / letterbox bars
/// around the mirrored iPhone / iPad frame so dark-mode edges on one side are never sliced off.
pub fn auto_crop_black_bars(source: &DynamicImage) -> DynamicImage {
    let rgba = source.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width < 64 || height < 64 {
        return source.clone();
    }

    const THRESHOLD: u8 = 8;
    let raw = rgba.as_raw();
    let stride = (width as usize) * 4;

    let is_col_non_black = |x: u32| -> bool {
        let offset = (x as usize) * 4;
        let mut y = 0u32;
        while y < height {
            let idx = (y as usize) * stride + offset;
            if raw[idx] > THRESHOLD || raw[idx + 1] > THRESHOLD || raw[idx + 2] > THRESHOLD {
                return true;
            }
            y += 2;
        }
        false
    };

    let mut left = 0u32;
    while left < width && !is_col_non_black(left) {
        left += 1;
    }
    if left >= width {
        return source.clone();
    }

    let mut right = width - 1;
    while right > left && !is_col_non_black(right) {
        right -= 1;
    }

    let is_row_non_black = |y: u32| -> bool {
        let row_start = (y as usize) * stride;
        let mut x = left;
        while x <= right {
            let idx = row_start + (x as usize) * 4;
            if raw[idx] > THRESHOLD || raw[idx + 1] > THRESHOLD || raw[idx + 2] > THRESHOLD {
                return true;
            }
            x += 2;
        }
        false
    };

    let mut top = 0u32;
    while top < height && !is_row_non_black(top) {
        top += 1;
    }

    let mut bottom = height - 1;
    while bottom > top && !is_row_non_black(bottom) {
        bottom -= 1;
    }

    let right_margin = width - 1 - right;
    let bottom_margin = height - 1 - bottom;
    let sym_x = left.min(right_margin);
    let sym_y = top.min(bottom_margin);

    let crop_w = width.saturating_sub(sym_x * 2);
    let crop_h = height.saturating_sub(sym_y * 2);

    if crop_w < 100 || crop_h < 100 || (sym_x == 0 && sym_y == 0) {
        return source.clone();
    }

    source.crop_imm(sym_x, sym_y, crop_w, crop_h)
}

/// Saves an image to PNG or JPEG based on the file extension.
pub fn save_image_to_path(img: &DynamicImage, path: &Path, is_en: bool) -> Result<(u32, u32), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "png".to_string());

    if ext == "jpg" || ext == "jpeg" {
        let mut out = std::fs::File::create(path).map_err(|e| {
            if is_en {
                format!("Unable to create image file: {e}")
            } else {
                format!("ไม่สามารถสร้างไฟล์ภาพได้: {e}")
            }
        })?;
        let rgb = img.to_rgb8();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
        enc.encode_image(&rgb).map_err(|e| {
            if is_en {
                format!("Unable to save JPEG file: {e}")
            } else {
                format!("ไม่สามารถบันทึกไฟล์ JPEG ได้: {e}")
            }
        })?;
    } else {
        img.save_with_format(path, ImageFormat::Png).map_err(|e| {
            if is_en {
                format!("Unable to save PNG file: {e}")
            } else {
                format!("ไม่สามารถบันทึกไฟล์ PNG ได้: {e}")
            }
        })?;
    }

    Ok(img.dimensions())
}

/// Captures a screen rectangle using Win32 GDI BitBlt (fallback if native snapshot frame hasn't arrived yet).
#[cfg(windows)]
pub fn capture_screen_region(x: i32, y: i32, width: i32, height: i32) -> Option<DynamicImage> {
    if width <= 0 || height <= 0 {
        return None;
    }

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let h_bitmap = CreateCompatibleBitmap(screen_dc, width, height);
        let old_obj = SelectObject(mem_dc, h_bitmap);

        let copied = BitBlt(mem_dc, 0, 0, width, height, screen_dc, x, y, SRCCOPY).is_ok();

        let mut img_opt = None;
        if copied {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                h_bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            if lines > 0 {
                // Convert BGRA -> RGBA
                for chunk in pixels.as_chunks_mut::<4>().0 {
                    chunk.swap(0, 2);
                    chunk[3] = 255;
                }
                if let Some(rgba) = RgbaImage::from_raw(width as u32, height as u32, pixels) {
                    img_opt = Some(DynamicImage::ImageRgba8(rgba));
                }
            }
        }

        let _ = SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(h_bitmap);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        img_opt
    }
}

#[cfg(not(windows))]
pub fn capture_screen_region(_x: i32, _y: i32, _width: i32, _height: i32) -> Option<DynamicImage> {
    None
}

/// Resolves the user's Downloads folder via Windows Known Folder API (`FOLDERID_Downloads`).
#[cfg(windows)]
pub fn get_downloads_folder_path() -> PathBuf {
    unsafe {
        if let Ok(pwstr) = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            let path_str = pwstr.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            let p = PathBuf::from(path_str);
            if p.exists() {
                return p;
            }
        }
    }
    std::env::var_os("USERPROFILE")
        .map(|u| PathBuf::from(u).join("Downloads"))
        .unwrap_or_else(std::env::temp_dir)
}

#[cfg(not(windows))]
pub fn get_downloads_folder_path() -> PathBuf {
    std::env::temp_dir()
}

/// Result of resolving an output directory against `custom_save_dir` with fallback safety.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedOutputDir {
    pub path: PathBuf,
    pub fell_back: bool,
}

/// Verifies that `dir` exists (creating it if missing) and is writable by creating and
/// immediately removing a tiny PID-scoped probe file.
fn ensure_writable_dir(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() || !dir.is_dir() {
        return false;
    }
    let probe = dir.join(format!(".castplay_write_probe_{}", std::process::id()));
    let created = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&probe)
        .is_ok();
    if created {
        let _ = std::fs::remove_file(&probe);
    }
    created
}

/// Resolves the output directory for Screenshots or Recordings:
/// - Empty `custom_save_dir` -> returns `default_dir` (`fell_back = false`).
/// - Valid absolute writable `custom_save_dir` -> creates if needed and returns it (`fell_back = false`).
/// - Invalid, relative, null-byte, or unwritable `custom_save_dir` -> falls back safely to `default_dir` (`fell_back = true`).
pub fn resolve_output_dir(custom_save_dir: &str, default_dir: PathBuf) -> ResolvedOutputDir {
    let trimmed = custom_save_dir.trim();
    if trimmed.is_empty() {
        let _ = std::fs::create_dir_all(&default_dir);
        return ResolvedOutputDir {
            path: default_dir,
            fell_back: false,
        };
    }

    if let Ok(Some(custom_path)) = crate::models::AirPlaySettings::validate_custom_save_dir(trimmed)
    {
        if ensure_writable_dir(&custom_path) {
            return ResolvedOutputDir {
                path: custom_path,
                fell_back: false,
            };
        }
    }

    let _ = std::fs::create_dir_all(&default_dir);
    ResolvedOutputDir {
        path: default_dir,
        fell_back: true,
    }
}

/// Safely opens `dir` in Windows Explorer by passing the path as a separate argument to
/// `explorer.exe` (never via `cmd /c` or shell interpolation).
pub fn open_folder_in_explorer(dir: &Path) -> Result<(), String> {
    let text = dir.to_string_lossy();
    if text.trim().is_empty() || text.chars().any(|c| c == '\0' || c.is_control()) {
        return Err("Invalid directory path".to_string());
    }
    let _ = std::fs::create_dir_all(dir);
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn auto_crop_removes_symmetric_pillarbox_bars() {
        // 400x200 frame with 100px black bars on left and right, bright 200x200 center
        let mut rgba = RgbaImage::from_pixel(400, 200, Rgba([0, 0, 0, 255]));
        for y in 0..200 {
            for x in 100..300 {
                rgba.put_pixel(x, y, Rgba([180, 200, 255, 255]));
            }
        }
        let cropped = auto_crop_black_bars(&DynamicImage::ImageRgba8(rgba));
        assert_eq!(cropped.dimensions(), (200, 200));
    }

    #[test]
    fn auto_crop_preserves_asymmetric_dark_mode_content() {
        // 400x200 frame: 50px black on left, 120px black on right (e.g. dark UI on right edge)
        // Symmetric crop must only trim min(50, 120) = 50px from each side -> 300x200
        let mut rgba = RgbaImage::from_pixel(400, 200, Rgba([0, 0, 0, 255]));
        for y in 0..200 {
            for x in 50..280 {
                rgba.put_pixel(x, y, Rgba([220, 220, 220, 255]));
            }
        }
        let cropped = auto_crop_black_bars(&DynamicImage::ImageRgba8(rgba));
        assert_eq!(cropped.dimensions(), (300, 200));
    }

    #[test]
    fn resolve_output_dir_validates_and_falls_back_safely() {
        let fallback = std::env::temp_dir().join(format!(
            "castplay_test_fallback_{}",
            std::process::id()
        ));
        let custom = std::env::temp_dir().join(format!(
            "castplay_test_custom_{}",
            std::process::id()
        ));

        // 1) Empty custom_save_dir -> default without fallback flag
        let r_empty = resolve_output_dir("", fallback.clone());
        assert_eq!(r_empty.path, fallback);
        assert!(!r_empty.fell_back);

        // 2) Relative path -> rejected, falls back with fell_back = true
        let r_rel = resolve_output_dir("relative\\folder", fallback.clone());
        assert_eq!(r_rel.path, fallback);
        assert!(r_rel.fell_back);

        // 3) Null byte -> rejected, falls back with fell_back = true
        let r_null = resolve_output_dir("C:\\Temp\0bad", fallback.clone());
        assert_eq!(r_null.path, fallback);
        assert!(r_null.fell_back);

        // 4) Valid absolute writable dir -> created and used
        let r_ok = resolve_output_dir(&custom.to_string_lossy(), fallback.clone());
        assert_eq!(r_ok.path, custom);
        assert!(!r_ok.fell_back);
        assert!(custom.is_dir());

        let _ = std::fs::remove_dir_all(&fallback);
        let _ = std::fs::remove_dir_all(&custom);
    }
}
