use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};

static IS_PREVENTING_SLEEP: AtomicBool = AtomicBool::new(false);

/// Prevents Windows from turning off the display or entering sleep while active video mirroring runs.
/// Uses Win32 `SetThreadExecutionState` (UxPlay's `-scrsv` is unsupported on Windows).
pub fn set_prevent_sleep(prevent: bool) {
    let previous = IS_PREVENTING_SLEEP.swap(prevent, Ordering::SeqCst);
    if previous == prevent {
        return;
    }
    apply_execution_state(prevent);
}

/// Unconditionally restores default Windows power / screen sleep behavior.
pub fn restore_default() {
    IS_PREVENTING_SLEEP.store(false, Ordering::SeqCst);
    apply_execution_state(false);
}

#[cfg(windows)]
fn apply_execution_state(prevent: bool) {
    unsafe {
        if prevent {
            let _ = SetThreadExecutionState(
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
            );
        } else {
            let _ = SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

#[cfg(not(windows))]
fn apply_execution_state(_prevent: bool) {}
