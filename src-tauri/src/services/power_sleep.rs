use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, OnceLock};

use crate::models::ReceiverState;

#[cfg(windows)]
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};

static IS_PREVENTING_SLEEP: AtomicBool = AtomicBool::new(false);
static WORKER_TX: OnceLock<mpsc::Sender<bool>> = OnceLock::new();

/// Pure policy helper: prevents display/system sleep ONLY when an Apple device is actively
/// mirroring (`ReceiverState::Connected`) AND the user has enabled `prevent_screen_sleep`.
/// Standby (`WaitingForDevice`), `Starting`, `Stopped`, and `Error` always allow Windows to sleep.
pub fn should_prevent_sleep(state: ReceiverState, setting_enabled: bool) -> bool {
    setting_enabled && state == ReceiverState::Connected
}

/// Returns whether sleep prevention is currently active.
pub fn is_preventing_sleep() -> bool {
    IS_PREVENTING_SLEEP.load(Ordering::SeqCst)
}

/// Prevents Windows from turning off the display or entering sleep while active video mirroring runs.
/// Dispatches all Win32 `SetThreadExecutionState` calls onto a dedicated single OS thread because
/// `ES_CONTINUOUS` is thread-local in Windows (calling from different Tokio worker threads would
/// leak the sleep lock on the original worker thread).
///
/// Returns `true` if the effective prevention state changed.
pub fn set_prevent_sleep(prevent: bool) -> bool {
    let previous = IS_PREVENTING_SLEEP.swap(prevent, Ordering::SeqCst);
    if previous == prevent {
        return false;
    }
    dispatch_to_worker(prevent);
    true
}

/// Unconditionally restores default Windows power / screen sleep behavior.
pub fn restore_default() {
    let was_preventing = IS_PREVENTING_SLEEP.swap(false, Ordering::SeqCst);
    if was_preventing {
        dispatch_to_worker(false);
    }
}

fn dispatch_to_worker(prevent: bool) {
    let tx = WORKER_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<bool>();
        let _ = std::thread::Builder::new()
            .name("castplay-power-sleep".to_string())
            .spawn(move || {
                while let Ok(enable) = rx.recv() {
                    apply_execution_state(enable);
                }
                apply_execution_state(false);
            });
        tx
    });
    let _ = tx.send(prevent);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prevents_sleep_only_when_connected_and_enabled() {
        assert!(should_prevent_sleep(ReceiverState::Connected, true));
        assert!(!should_prevent_sleep(ReceiverState::Connected, false));
        assert!(!should_prevent_sleep(ReceiverState::WaitingForDevice, true));
        assert!(!should_prevent_sleep(ReceiverState::Starting, true));
        assert!(!should_prevent_sleep(ReceiverState::Stopped, true));
        assert!(!should_prevent_sleep(ReceiverState::Error, true));
    }
}
