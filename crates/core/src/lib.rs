//! Everything the programs share that is not user interface: settings and arguments, sound
//! folders, buttons, `MacroButtons` maps, grid geometry, and playback.

#[cfg(not(windows))]
compile_error!("These programs are for Voicemeeter, which only exists on Windows.");

pub mod args;
pub mod backend;
pub mod board;
pub mod engine;
pub mod folder;
pub mod layout;
pub mod library;
pub mod macrobuttons;
pub mod script;
pub mod settings;
pub mod store;

pub use backend::{BackendKind, LocalSettings, OutputSettings, VbanSettings};
pub use board::{Button, ButtonColor, ButtonKind};
pub use engine::{Engine, Event, ScriptId, Status};
pub use layout::{GridFit, GridSpec};
pub use settings::DeckSettings;
