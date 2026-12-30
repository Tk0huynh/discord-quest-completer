//! Virtual Xbox 360 controller emitted while dummy game processes are running.
//!
//! Some Discord "play on PC" quests only track time while the game actually
//! receives controller/gameplay input. Whenever at least one dummy process is
//! running and the user has not disabled the feature, we plug in a virtual
//! Xbox 360 controller through ViGEmBus and feed it a repeating 4-second input
//! script (tapping A and sweeping the left stick).

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn last_error_slot() -> &'static Mutex<Option<String>> {
    LAST_ERROR.get_or_init(|| Mutex::new(None))
}

fn set_last_error(message: Option<String>) {
    if let Ok(mut guard) = last_error_slot().lock() {
        *guard = message;
    }
}

fn current_error() -> Option<String> {
    last_error_slot()
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct VirtualGamepadStatus {
    /// False on platforms without ViGEmBus support (everything except Windows).
    pub supported: bool,
    /// Whether the feature is enabled in the saved configuration.
    pub enabled: bool,
    /// Whether a virtual controller is currently plugged in.
    pub active: bool,
    /// Last connection/update error, if any.
    pub error: Option<String>,
}

/// Reconciles the virtual controller with the current config and dummy process count.
pub fn reconcile(app: &AppHandle) {
    let enabled = crate::executable::load_app_config(app)
        .map(|config| config.virtual_gamepad)
        .unwrap_or(true);
    let should_run = cfg!(windows) && enabled && crate::process::running_count() > 0;
    platform::reconcile_with(should_run);
}

/// Same as [`reconcile`] but waits briefly until the controller is connected or
/// fully disconnected, so callers and the UI see a settled state.
pub fn reconcile_and_wait(app: &AppHandle) {
    reconcile(app);
    platform::wait_until_settled();
}

fn current_status(app: &AppHandle) -> VirtualGamepadStatus {
    let enabled = crate::executable::load_app_config(app)
        .map(|config| config.virtual_gamepad)
        .unwrap_or(true);
    VirtualGamepadStatus {
        supported: cfg!(windows),
        enabled,
        active: cfg!(windows) && is_active(),
        error: if cfg!(windows) { current_error() } else { None },
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_virtual_gamepad_status(handle: AppHandle) -> VirtualGamepadStatus {
    current_status(&handle)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_virtual_gamepad_enabled(
    handle: AppHandle,
    enabled: bool,
) -> Result<VirtualGamepadStatus, String> {
    let mut config = crate::executable::load_app_config(&handle)?;
    config.virtual_gamepad = enabled;
    crate::executable::save_app_config(&handle, &config)?;
    reconcile_and_wait(&handle);
    Ok(current_status(&handle))
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};
    use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

    /// Length of one full input script cycle.
    const SCRIPT_DURATION_MS: u64 = 4_000;
    /// Delay between gamepad reports.
    const TICK_MS: u64 = 50;

    struct Emulator {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    static EMULATOR: OnceLock<Mutex<Option<Emulator>>> = OnceLock::new();

    fn emulator() -> &'static Mutex<Option<Emulator>> {
        EMULATOR.get_or_init(|| Mutex::new(None))
    }

    pub(super) fn connect_error_message(error: &vigem_client::Error) -> String {
        match error {
            vigem_client::Error::BusNotFound => {
                "ViGEmBus driver is not installed. Install ViGEmBus to enable the virtual Xbox 360 controller."
                    .to_string()
            }
            vigem_client::Error::BusAccessFailed(code) => {
                format!("ViGEmBus access failed (error {}). Try running as administrator.", code)
            }
            vigem_client::Error::BusVersionMismatch => {
                "ViGEmBus version mismatch. Update the ViGEmBus driver.".to_string()
            }
            other => format!("ViGEmBus error: {}", other),
        }
    }

    /// Pure input script: taps A for 500 ms of every second and sweeps the left
    /// stick between full left and full right over a 4-second looping cycle.
    pub(super) fn scripted_gamepad(elapsed_ms: u64) -> XGamepad {
        let t = elapsed_ms % SCRIPT_DURATION_MS;
        let mut pad = XGamepad::default();
        if t % 1_000 < 500 {
            pad.buttons = XButtons(XButtons::A);
        }
        let phase = (t % 2_000) as f32 / 2_000.0;
        pad.thumb_lx = ((phase * 2.0 - 1.0) * 32767.0) as i16;
        pad
    }

    fn run_emulator(stop: Arc<AtomicBool>) {
        let setup = (|| -> Result<Xbox360Wired<Client>, String> {
            let client = Client::connect().map_err(|error| connect_error_message(&error))?;
            let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
            target.plugin().map_err(|error| connect_error_message(&error))?;
            target.wait_ready().map_err(|error| connect_error_message(&error))?;
            Ok(target)
        })();

        let mut target = match setup {
            Ok(target) => target,
            Err(message) => {
                set_last_error(Some(message));
                ACTIVE.store(false, Ordering::SeqCst);
                return;
            }
        };

        ACTIVE.store(true, Ordering::SeqCst);
        let started = Instant::now();
        while !stop.load(Ordering::SeqCst) {
            let report = scripted_gamepad(started.elapsed().as_millis() as u64);
            if let Err(error) = target.update(&report) {
                set_last_error(Some(connect_error_message(&error)));
                break;
            }
            thread::sleep(Duration::from_millis(TICK_MS));
        }
        // Release every input, then drop the target so ViGEmBus unplugs it.
        let _ = target.update(&XGamepad::default());
        ACTIVE.store(false, Ordering::SeqCst);
    }

    pub(super) fn reconcile_with(should_run: bool) {
        let mut guard = match emulator().lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if should_run {
            if let Some(existing) = guard.as_ref() {
                if existing
                    .thread
                    .as_ref()
                    .map(|thread| !thread.is_finished())
                    .unwrap_or(false)
                {
                    return;
                }
            }
            if let Some(mut finished) = guard.take() {
                if let Some(thread) = finished.thread.take() {
                    let _ = thread.join();
                }
            }
            set_last_error(None);
            let stop = Arc::new(AtomicBool::new(false));
            let thread_stop = Arc::clone(&stop);
            let spawned = thread::Builder::new()
                .name("virtual-gamepad".to_string())
                .spawn(move || run_emulator(thread_stop));
            match spawned {
                Ok(thread) => {
                    *guard = Some(Emulator {
                        stop,
                        thread: Some(thread),
                    });
                }
                Err(error) => {
                    set_last_error(Some(format!(
                        "Failed to start the virtual gamepad thread: {}",
                        error
                    )));
                }
            }
        } else {
            if let Some(mut existing) = guard.take() {
                existing.stop.store(true, Ordering::SeqCst);
                if let Some(thread) = existing.thread.take() {
                    let _ = thread.join();
                }
            }
            ACTIVE.store(false, Ordering::SeqCst);
        }
    }

    pub(super) fn wait_until_settled() {
        let deadline = Instant::now() + Duration::from_millis(3_000);
        while Instant::now() < deadline {
            let worker_finished = {
                let guard = match emulator().lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                match guard.as_ref() {
                    Some(existing) => existing
                        .thread
                        .as_ref()
                        .map(|thread| thread.is_finished())
                        .unwrap_or(true),
                    None => true,
                }
            };
            if ACTIVE.load(Ordering::SeqCst) || worker_finished {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub(super) fn reconcile_with(_should_run: bool) {}
    pub(super) fn wait_until_settled() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_serializes_with_expected_fields() {
        let status = VirtualGamepadStatus {
            supported: true,
            enabled: true,
            active: false,
            error: None,
        };
        let json = serde_json::to_value(&status).unwrap();
        assert_eq!(json["supported"], true);
        assert_eq!(json["enabled"], true);
        assert_eq!(json["active"], false);
        assert!(json["error"].is_null());
    }

    #[cfg(windows)]
    #[test]
    fn scripted_gamepad_presses_a_and_sweeps_stick() {
        let pressed = platform::scripted_gamepad(0);
        assert_eq!(
            pressed.buttons.raw & vigem_client::XButtons::A,
            vigem_client::XButtons::A
        );
        assert!(pressed.thumb_lx < 0);

        let released = platform::scripted_gamepad(600);
        assert_eq!(released.buttons.raw & vigem_client::XButtons::A, 0);

        let shifted = platform::scripted_gamepad(1_500);
        assert!(shifted.thumb_lx > 0);

        assert_eq!(platform::scripted_gamepad(4_000), pressed);
    }

    #[cfg(windows)]
    #[test]
    fn connect_errors_have_actionable_messages() {
        let missing =
            platform::connect_error_message(&vigem_client::Error::BusNotFound).to_lowercase();
        assert!(missing.contains("vigembus"));
        let version = platform::connect_error_message(&vigem_client::Error::BusVersionMismatch)
            .to_lowercase();
        assert!(version.contains("version"));
    }
}
