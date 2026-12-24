use std::path::PathBuf;

#[cfg(windows)]
use windows::{
    core::{Interface, GUID, PCWSTR},
    Win32::Foundation::BOOL,
    Win32::Media::Audio::{
        eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    },
    Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    },
};

/// Converts a 0..=100 UI percentage to a clamped 0.0..=1.0 WASAPI master volume scalar.
pub fn volume_percent_to_scalar(percent: u8) -> f32 {
    (percent.min(100) as f32) / 100.0
}

/// Converts a WASAPI 0.0..=1.0 scalar back to a 0..=100 percentage.
#[cfg(test)]
pub fn scalar_to_volume_percent(scalar: f32) -> u8 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Resolves the best available icon path for Windows Volume Mixer branding.
/// Uses the central placeholder icon (`icons/icon.ico` or `Assets/app.ico`), falling back to current exe.
pub fn get_app_icon_path() -> String {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let candidates = [
                dir.join("icons").join("icon.ico"),
                dir.join("assets").join("icon.ico"),
                dir.join("Assets").join("app.ico"),
                dir.join("icon.ico"),
            ];
            for c in candidates {
                if c.exists() {
                    return c.to_string_lossy().to_string();
                }
            }
            // Dev mode fallback: workspace assets/icon.ico
            let dev_icon = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join("icon.ico");
            if dev_icon.exists() {
                return dev_icon.to_string_lossy().to_string();
            }
            return exe_path.to_string_lossy().to_string();
        }
    }
    String::new()
}

/// Finds active Windows Core Audio render sessions owned by `process_id`
/// and brands their DisplayName ("CastPlay") and IconPath in Windows 11 Volume Mixer.
#[cfg(windows)]
pub fn apply_branding_for_process(process_id: u32, display_name: &str, icon_path: &str) -> bool {
    if process_id == 0 {
        return false;
    }

    unsafe {
        with_com_mt(|| apply_branding_inner(process_id, display_name, icon_path))
    }
}

/// Applies both master volume (0..=100) and mute state to all active WASAPI render sessions
/// owned by `process_id` (`uxplay.exe`).
#[cfg(windows)]
pub fn apply_audio_controls_for_process(process_id: u32, volume_percent: u8, muted: bool) -> bool {
    if process_id == 0 {
        return false;
    }
    let scalar = volume_percent_to_scalar(volume_percent);
    unsafe {
        with_com_mt(|| apply_audio_controls_inner(process_id, Some(scalar), Some(muted)))
    }
}

/// Sets the master volume (0..=100) on all active WASAPI render sessions owned by `process_id`.
#[cfg(windows)]
pub fn set_process_audio_volume(process_id: u32, volume_percent: u8) -> bool {
    if process_id == 0 {
        return false;
    }
    let scalar = volume_percent_to_scalar(volume_percent);
    unsafe { with_com_mt(|| apply_audio_controls_inner(process_id, Some(scalar), None)) }
}

/// Sets the mute state on all active WASAPI render sessions owned by `process_id`.
#[cfg(windows)]
pub fn set_process_audio_mute(process_id: u32, muted: bool) -> bool {
    if process_id == 0 {
        return false;
    }
    unsafe { with_com_mt(|| apply_audio_controls_inner(process_id, None, Some(muted))) }
}

#[cfg(windows)]
unsafe fn with_com_mt<T>(f: impl FnOnce() -> T) -> T {
    let init_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
    let should_uninit = init_hr.is_ok();
    let res = f();
    if should_uninit {
        CoUninitialize();
    }
    res
}

#[cfg(windows)]
unsafe fn for_each_process_session(
    process_id: u32,
    mut cb: impl FnMut(&IAudioSessionControl2),
) -> bool {
    let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    else {
        return false;
    };

    let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
        return false;
    };

    let Ok(device_count) = collection.GetCount() else {
        return false;
    };

    let mut matched_any = false;

    for d in 0..device_count {
        let Ok(device) = collection.Item(d) else {
            continue;
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            continue;
        };
        let Ok(session_enum) = mgr.GetSessionEnumerator() else {
            continue;
        };
        let Ok(session_count) = session_enum.GetCount() else {
            continue;
        };

        for i in 0..session_count {
            let Ok(ctl) = session_enum.GetSession(i) else {
                continue;
            };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(pid) = ctl2.GetProcessId() else {
                continue;
            };
            if pid != process_id {
                continue;
            }
            cb(&ctl2);
            matched_any = true;
        }
    }

    matched_any
}

#[cfg(windows)]
unsafe fn apply_branding_inner(process_id: u32, display_name: &str, icon_path: &str) -> bool {
    let target_name_w: Vec<u16> = display_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let target_icon_w: Vec<u16> = icon_path.encode_utf16().chain(std::iter::once(0)).collect();
    let empty_guid = GUID::zeroed();

    for_each_process_session(process_id, |ctl2| {
        let current_name = ctl2
            .GetDisplayName()
            .ok()
            .map(|pw| {
                let s = pw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pw.0 as *const _));
                s
            })
            .unwrap_or_default();

        if current_name != display_name {
            let _ = ctl2.SetDisplayName(PCWSTR(target_name_w.as_ptr()), &empty_guid);
        }

        if !icon_path.is_empty() {
            let current_icon = ctl2
                .GetIconPath()
                .ok()
                .map(|pw| {
                    let s = pw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    s
                })
                .unwrap_or_default();

            if !current_icon.eq_ignore_ascii_case(icon_path) {
                let _ = ctl2.SetIconPath(PCWSTR(target_icon_w.as_ptr()), &empty_guid);
            }
        }
    })
}

#[cfg(windows)]
unsafe fn apply_audio_controls_inner(
    process_id: u32,
    volume_scalar: Option<f32>,
    muted: Option<bool>,
) -> bool {
    let empty_guid = GUID::zeroed();
    for_each_process_session(process_id, |ctl2| {
        if let Ok(simple_vol) = ctl2.cast::<ISimpleAudioVolume>() {
            if let Some(v) = volume_scalar {
                let _ = simple_vol.SetMasterVolume(v.clamp(0.0, 1.0), &empty_guid);
            }
            if let Some(m) = muted {
                let _ = simple_vol.SetMute(BOOL(if m { 1 } else { 0 }), &empty_guid);
            }
        }
    })
}

#[cfg(not(windows))]
pub fn apply_branding_for_process(_process_id: u32, _display_name: &str, _icon_path: &str) -> bool {
    false
}

#[cfg(not(windows))]
pub fn apply_audio_controls_for_process(
    _process_id: u32,
    _volume_percent: u8,
    _muted: bool,
) -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_process_audio_volume(_process_id: u32, _volume_percent: u8) -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_process_audio_mute(_process_id: u32, _muted: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_percent_and_scalar_conversion_clamps_properly() {
        assert!((volume_percent_to_scalar(0) - 0.0).abs() < 1e-6);
        assert!((volume_percent_to_scalar(50) - 0.5).abs() < 1e-6);
        assert!((volume_percent_to_scalar(100) - 1.0).abs() < 1e-6);
        assert!((volume_percent_to_scalar(150) - 1.0).abs() < 1e-6);

        assert_eq!(scalar_to_volume_percent(-0.2), 0);
        assert_eq!(scalar_to_volume_percent(0.0), 0);
        assert_eq!(scalar_to_volume_percent(0.75), 75);
        assert_eq!(scalar_to_volume_percent(1.0), 100);
        assert_eq!(scalar_to_volume_percent(1.4), 100);
    }
}
