//! Voicemeeter's Remote API only exists on Windows.

use super::BackendError;

pub(super) struct Voicemeeter;

impl Voicemeeter {
    pub(super) fn connect() -> Result<Self, BackendError> {
        Err(BackendError::VoicemeeterUnavailable(
            "it only runs on Windows".into(),
        ))
    }

    // Matches the Windows version, so the caller needs no platform checks.
    #[allow(clippy::unused_self)]
    pub(super) fn run(&self, _script: &str) -> Result<String, BackendError> {
        Err(BackendError::VoicemeeterNotRunning)
    }
}
