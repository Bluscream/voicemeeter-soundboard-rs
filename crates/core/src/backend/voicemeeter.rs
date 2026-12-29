//! Voicemeeter on this PC, through `VoicemeeterRemote64.dll`.

use voicemeeter::VoicemeeterRemote;
use voicemeeter::types::VoicemeeterApplication;

use super::BackendError;

pub(super) struct Voicemeeter {
    /// Signs in when created and out when dropped.
    remote: VoicemeeterRemote,
}

impl Voicemeeter {
    pub(super) fn connect() -> Result<Self, BackendError> {
        let remote = VoicemeeterRemote::new()
            .map_err(|e| BackendError::VoicemeeterUnavailable(e.to_string()))?;
        Ok(Self { remote })
    }

    pub(super) fn run(&mut self, script: &str) -> Result<String, BackendError> {
        self.remote
            .update_program()
            .map_err(|e| BackendError::VoicemeeterUnavailable(e.to_string()))?;
        if matches!(self.remote.program, VoicemeeterApplication::None) {
            return Err(BackendError::VoicemeeterNotRunning);
        }
        if !script.is_empty() {
            set_parameters(script)?;
        }
        Ok(self.remote.program.to_string())
    }
}

/// Runs a script with full Unicode support.
///
/// `VoicemeeterRemote::set_parameters` uses the ANSI entry point, which mangles umlauts and
/// emoji in file names, so the wide one is called directly.
// The Remote API is a C DLL; this is the only place that calls into it by hand.
#[allow(unsafe_code)]
fn set_parameters(script: &str) -> Result<(), BackendError> {
    let raw = voicemeeter::get_voicemeeter_raw()
        .map_err(|e| BackendError::VoicemeeterUnavailable(e.to_string()))?;
    let mut wide: Vec<u16> = script.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call, which is what
    // the header requires. `raw` is a loaded library that is never unloaded, and the caller
    // holds a signed-in `VoicemeeterRemote`.
    let code = unsafe { raw.VBVMR_SetParametersW(wide.as_mut_ptr()) };
    match code {
        0 => Ok(()),
        -2 => Err(BackendError::VoicemeeterNotRunning),
        line if line > 0 => Err(BackendError::ScriptRejected(line)),
        other => Err(BackendError::Voicemeeter(other)),
    }
}
