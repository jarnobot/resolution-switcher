//! Try a resolution for a few seconds, then go back unless the user keeps it.
//!
//! The countdown lives here rather than in the web view, so the screen comes
//! back even if the window is unreadable, frozen or closed.

use resolution_core::{restore_saved_mode, set_resolution, DisplayError, Persistence, Resolution};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const PREVIEW_SECONDS: u64 = 10;
const REVERTED_EVENT: &str = "preview-reverted";

type SwitchResult = Result<(), DisplayError>;

/// The mode switches a preview needs. Tests replace it with a fake.
trait Screen: Send + Sync {
    fn set(&self, resolution: &Resolution, hz: u32, persistence: Persistence) -> SwitchResult;
    fn restore(&self) -> SwitchResult;
}

struct PrimaryScreen;

impl Screen for PrimaryScreen {
    fn set(&self, resolution: &Resolution, hz: u32, persistence: Persistence) -> SwitchResult {
        set_resolution(resolution, hz, persistence)
    }

    fn restore(&self) -> SwitchResult {
        restore_saved_mode()
    }
}

struct Pending {
    id: u64,
    resolution: Resolution,
    hz: u32,
}

#[derive(Default)]
struct State {
    last_id: u64,
    pending: Option<Pending>,
    closing: bool,
}

/// The lock is held during the switches themselves, so a revert can never be
/// overtaken by the switch it is meant to undo.
pub struct Preview {
    screen: Box<dyn Screen>,
    state: Mutex<State>,
}

impl Default for Preview {
    fn default() -> Self {
        Self::new(PrimaryScreen)
    }
}

impl Preview {
    fn new(screen: impl Screen + 'static) -> Self {
        Self { screen: Box::new(screen), state: Mutex::default() }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Switches temporarily and returns an id for `expire`, or `None` if the
    /// app is closing. A failure also ends any preview already on screen.
    fn start(&self, resolution: Resolution, hz: u32) -> Result<Option<u64>, DisplayError> {
        let mut state = self.lock();
        if state.closing {
            return Ok(None);
        }
        if let Err(e) = self.screen.set(&resolution, hz, Persistence::Temporary) {
            if state.pending.take().is_some() {
                self.screen.restore()?;
            }
            return Err(e);
        }
        state.last_id += 1;
        state.pending = Some(Pending { id: state.last_id, resolution, hz });
        Ok(Some(state.last_id))
    }

    /// Makes the preview permanent. Returns false if it had already ended.
    fn keep(&self) -> Result<bool, DisplayError> {
        let mut state = self.lock();
        let Some(pending) = state.pending.take() else {
            return Ok(false);
        };
        if let Err(e) = self.screen.set(&pending.resolution, pending.hz, Persistence::Permanent) {
            self.screen.restore()?;
            return Err(e);
        }
        Ok(true)
    }

    fn revert(&self) -> SwitchResult {
        let mut state = self.lock();
        state.pending.take().map_or(Ok(()), |_| self.screen.restore())
    }

    /// Reverts the preview `id` started, or returns `None` if it already ended.
    fn expire(&self, id: u64) -> Option<SwitchResult> {
        let mut state = self.lock();
        state.pending.take_if(|p| p.id == id).map(|_| self.screen.restore())
    }

    /// Reverts any preview and refuses new ones. Waits for a running switch, so
    /// call it off the main thread, which has to answer display change messages.
    pub fn close(&self) -> SwitchResult {
        self.lock().closing = true;
        self.revert()
    }
}

/// Starts a preview and returns its length in seconds.
#[tauri::command(async)]
pub fn start_preview(app: AppHandle, resolution: Resolution, hz: u32) -> Result<u64, String> {
    let started = app.state::<Preview>().start(resolution, hz).map_err(|e| e.to_string())?;
    if let Some(id) = started {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(PREVIEW_SECONDS));
            if let Some(result) = app.state::<Preview>().expire(id) {
                let _ = app.emit(REVERTED_EVENT, result.err().map(|e| e.to_string()));
            }
        });
    }
    Ok(PREVIEW_SECONDS)
}

#[tauri::command(async)]
pub fn revert_preview(app: AppHandle) -> Result<(), String> {
    app.state::<Preview>().revert().map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn keep_preview(app: AppHandle) -> Result<bool, String> {
    app.state::<Preview>().keep().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const RES: Resolution = Resolution { w: 1280, h: 960 };

    /// Records calls. A refresh rate of 0 is refused, and so is any permanent
    /// switch to 1Hz.
    #[derive(Clone, Default)]
    struct FakeScreen(Arc<Mutex<Vec<String>>>);

    impl FakeScreen {
        fn calls(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }
    }

    impl Screen for FakeScreen {
        fn set(&self, _: &Resolution, hz: u32, persistence: Persistence) -> SwitchResult {
            self.0.lock().unwrap().push(format!("{persistence:?} {hz}"));
            if hz == 0 || (hz == 1 && persistence == Persistence::Permanent) {
                return Err(DisplayError::ChangeFailed(-1));
            }
            // Long enough for a competing thread to show up.
            std::thread::sleep(Duration::from_millis(20));
            self.0.lock().unwrap().push("switched".into());
            Ok(())
        }

        fn restore(&self) -> SwitchResult {
            self.0.lock().unwrap().push("restore".into());
            Ok(())
        }
    }

    fn setup() -> (FakeScreen, Preview) {
        let screen = FakeScreen::default();
        (screen.clone(), Preview::new(screen))
    }

    #[test]
    fn expires_only_its_own_preview() {
        let (screen, preview) = setup();
        let first = preview.start(RES, 60).unwrap().unwrap();
        let second = preview.start(RES, 120).unwrap().unwrap();
        assert!(preview.expire(first).is_none());
        assert!(!screen.calls().contains(&"restore".to_string()));
        assert!(preview.expire(second).is_some());
        assert_eq!(screen.calls().last().unwrap(), "restore");
    }

    #[test]
    fn a_kept_preview_does_not_expire() {
        let (screen, preview) = setup();
        let id = preview.start(RES, 60).unwrap().unwrap();
        assert!(preview.keep().unwrap());
        assert!(preview.expire(id).is_none());
        assert_eq!(screen.calls(), ["Temporary 60", "switched", "Permanent 60", "switched"]);
    }

    #[test]
    fn keeping_an_ended_preview_changes_nothing() {
        let (screen, preview) = setup();
        assert!(!preview.keep().unwrap());
        assert!(screen.calls().is_empty());
    }

    #[test]
    fn a_failed_keep_reverts() {
        let (screen, preview) = setup();
        preview.start(RES, 1).unwrap();
        assert!(preview.keep().is_err());
        assert_eq!(screen.calls().last().unwrap(), "restore");
    }

    #[test]
    fn a_failed_start_ends_the_earlier_preview() {
        let (screen, preview) = setup();
        let id = preview.start(RES, 60).unwrap().unwrap();
        assert!(preview.start(RES, 0).is_err());
        assert_eq!(screen.calls().last().unwrap(), "restore");
        assert!(preview.expire(id).is_none());
    }

    #[test]
    fn closing_during_a_switch_still_reverts() {
        let (screen, preview) = setup();
        std::thread::scope(|scope| {
            scope.spawn(|| preview.start(RES, 60));
            while screen.calls().is_empty() {
                std::thread::yield_now();
            }
            preview.close().unwrap();
        });
        assert_eq!(screen.calls(), ["Temporary 60", "switched", "restore"]);
    }

    #[test]
    fn nothing_starts_once_closing() {
        let (screen, preview) = setup();
        preview.close().unwrap();
        assert!(preview.start(RES, 60).unwrap().is_none());
        assert!(screen.calls().is_empty());
    }
}
