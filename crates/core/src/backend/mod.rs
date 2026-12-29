//! Where button scripts go: Voicemeeter on this PC, Voicemeeter on another PC, or this
//! program's own player.

mod local;
mod vban;
#[cfg(windows)]
mod voicemeeter;
#[cfg(not(windows))]
#[path = "voicemeeter_unsupported.rs"]
mod voicemeeter;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use local::{LocalSettings, output_devices};
pub use vban::VbanSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackendKind {
    /// Voicemeeter's own recorder through its Remote API, exactly like `MacroButtons`.
    Voicemeeter,
    /// Scripts sent over the network to Voicemeeter on another PC.
    Vban,
    /// Plays the files itself, for systems without Voicemeeter.
    Local,
}

impl BackendKind {
    /// The kinds that can work on this system.
    pub const AVAILABLE: &[Self] = if cfg!(windows) {
        &[Self::Voicemeeter, Self::Vban, Self::Local]
    } else {
        &[Self::Vban, Self::Local]
    };

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Voicemeeter => "Voicemeeter",
            Self::Vban => "Voicemeeter on another PC (VBAN)",
            Self::Local => "Built-in player",
        }
    }
}

impl Default for BackendKind {
    fn default() -> Self {
        Self::AVAILABLE[usize::from(!cfg!(windows))]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputSettings {
    pub kind: BackendKind,
    pub vban: VbanSettings,
    pub local: LocalSettings,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BackendError {
    #[error("Voicemeeter is not available: {0}.")]
    VoicemeeterUnavailable(String),
    #[error("Voicemeeter is not running.")]
    VoicemeeterNotRunning,
    #[error("Voicemeeter rejected line {0} of the script.")]
    ScriptRejected(i32),
    #[error("Voicemeeter returned error code {0}.")]
    Voicemeeter(i32),
    #[error("The script could not be sent over the network: {0}.")]
    Network(#[from] std::io::Error),
    #[error("The script is too long to send over the network.")]
    ScriptTooLong,
    #[error("\"{0}\" only works with Voicemeeter.")]
    NeedsVoicemeeter(String),
    #[error("The audio device \"{0}\" was not found.")]
    DeviceNotFound(String),
    #[error("The audio device could not be opened: {0}.")]
    Device(String),
    #[error("{path} could not be played: {reason}.")]
    Playback { path: PathBuf, reason: String },
}

/// All backends, each opened on first use.
///
/// Voicemeeter's API allows only one sign-in per process, so its connection is kept when the
/// user switches to another output and back.
pub(crate) struct Backends {
    settings: OutputSettings,
    voicemeeter: Option<voicemeeter::Voicemeeter>,
    vban: Option<vban::Vban>,
    local: Option<local::Local>,
}

impl Backends {
    pub(crate) fn new(settings: OutputSettings) -> Self {
        Self {
            settings,
            voicemeeter: None,
            vban: None,
            local: None,
        }
    }

    pub(crate) fn configure(&mut self, settings: OutputSettings) {
        if settings.vban != self.settings.vban {
            self.vban = None;
        }
        if settings.kind != BackendKind::Local {
            self.local = None;
        } else if let Some(local) = &mut self.local
            && !local.update(&settings.local)
        {
            self.local = None;
        }
        self.settings = settings;
    }

    /// Opens the selected backend and describes it.
    pub(crate) fn connect(&mut self) -> Result<String, BackendError> {
        self.run("")
    }

    /// Runs a script on the selected backend and describes that backend.
    pub(crate) fn run(&mut self, script: &str) -> Result<String, BackendError> {
        match self.settings.kind {
            BackendKind::Voicemeeter => {
                let backend = match &mut self.voicemeeter {
                    Some(open) => open,
                    empty => empty.insert(voicemeeter::Voicemeeter::connect()?),
                };
                backend.run(script)
            }
            BackendKind::Vban => {
                let backend = match &mut self.vban {
                    Some(open) => open,
                    empty => empty.insert(vban::Vban::connect(self.settings.vban.clone())?),
                };
                backend.run(script)
            }
            BackendKind::Local => {
                let backend = match &mut self.local {
                    Some(open) => open,
                    empty => empty.insert(local::Local::open(self.settings.local.clone())?),
                };
                backend.run(script)
            }
        }
    }
}
