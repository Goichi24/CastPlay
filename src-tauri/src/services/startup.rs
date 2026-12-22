#[cfg(windows)]
use winreg::{
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
    RegKey,
};

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE_NAME: &str = "CastPlay";
const LEGACY_APP_VALUE_NAME: &str = "AirPlayReceiver";

#[cfg(windows)]
pub fn is_startup_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) else {
        return false;
    };
    let val: Result<String, _> = key
        .get_value(APP_VALUE_NAME)
        .or_else(|_| key.get_value(LEGACY_APP_VALUE_NAME));
    val.map(|s| !s.trim().is_empty()).unwrap_or(false)
}

#[cfg(not(windows))]
pub fn is_startup_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_startup_enabled(enable: bool) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = match hkcu.open_subkey_with_flags(RUN_KEY_PATH, KEY_WRITE) {
        Ok(k) => k,
        Err(_) => match hkcu.create_subkey(RUN_KEY_PATH) {
            Ok((k, _)) => k,
            Err(_) => return false,
        },
    };

    // Always clean up legacy v1.1.x startup entry to prevent duplicates
    let _ = key.delete_value(LEGACY_APP_VALUE_NAME);

    if enable {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let cmd = format!("\"{}\" --minimized", exe.display());
        key.set_value(APP_VALUE_NAME, &cmd).is_ok()
    } else {
        let _ = key.delete_value(APP_VALUE_NAME);
        true
    }
}

#[cfg(not(windows))]
pub fn set_startup_enabled(_enable: bool) -> bool {
    false
}
