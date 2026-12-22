use std::path::PathBuf;

#[cfg(windows)]
use windows::{
    core::{Interface, GUID, PCWSTR},
    Win32::Media::Audio::{
        eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    },
    Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    },
};

/// Resolves the best available icon path for Windows Volume Mixer branding.
/// Uses the central placeholder icon (`icons/icon.ico` or `Assets/app.ico`), falling back to current exe.
pub fn get_app_icon_path() -> String {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let candidates = [
                dir.join("icons").join("icon.ico"),
                dir.join("Assets").join("app.ico"),
                dir.join("icon.ico"),
            ];
            for c in candidates {
                if c.exists() {
                    return c.to_string_lossy().to_string();
                }
            }
            // Dev mode fallback: workspace src-tauri/icons/icon.ico
            let dev_icon = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("icons")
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
        let init_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = init_hr.is_ok();

        let result = apply_branding_inner(process_id, display_name, icon_path);

        if should_uninit {
            CoUninitialize();
        }

        result
    }
}

#[cfg(windows)]
unsafe fn apply_branding_inner(process_id: u32, display_name: &str, icon_path: &str) -> bool {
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

    let mut branded_any = false;
    let target_name_w: Vec<u16> = display_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let target_icon_w: Vec<u16> = icon_path.encode_utf16().chain(std::iter::once(0)).collect();
    let empty_guid = GUID::zeroed();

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

            branded_any = true;
        }
    }

    branded_any
}

#[cfg(not(windows))]
pub fn apply_branding_for_process(_process_id: u32, _display_name: &str, _icon_path: &str) -> bool {
    false
}
