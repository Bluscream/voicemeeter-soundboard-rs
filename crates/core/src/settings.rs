//! Settings that the programs share, and where they are kept.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::backend::OutputSettings;
use crate::layout::GridSpec;

/// Name of the soundboard's settings file, which its window and its command line share.
pub const SOUNDBOARD: &str = "voicemeeter-soundboard-rs";

/// Overrides the settings folder, for portable installs and tests.
const CONFIG_DIR_VARIABLE: &str = "MACRO_DECK_CONFIG_DIR";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckSettings {
    pub always_on_top: bool,
    /// Draw with OpenGL instead of on the CPU, from the next start on. Ignored by builds without
    /// the `gpu` feature.
    pub gpu: bool,
    pub layout: GridSpec,
    pub output: OutputSettings,
}

/// The settings file called `name`. `None` when the user has no folder for settings.
#[must_use]
pub fn file(name: &str) -> Option<PathBuf> {
    let folder = std::env::var_os(CONFIG_DIR_VARIABLE)
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("", "", "macro-deck")
                .map(|dirs| dirs.config_dir().to_path_buf())
        })?;
    Some(folder.join(format!("{name}.toml")))
}
