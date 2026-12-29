//! Everything the macro-deck apps share that is not user interface: buttons, `MacroButtons`
//! maps, sound folders, grid geometry, and the engine that runs button scripts.

pub mod backend;
pub mod board;
pub mod engine;
pub mod folder;
pub mod layout;
pub mod macrobuttons;
pub mod script;
pub mod store;

pub use backend::{BackendKind, LocalSettings, OutputSettings, VbanSettings};
pub use board::{Button, ButtonColor, ButtonKind};
pub use engine::{Engine, Status};
pub use layout::{GridFit, GridSpec};
