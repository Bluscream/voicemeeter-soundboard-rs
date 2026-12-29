//! Shared egui parts of the macro-deck apps: the button grid, settings, shortcuts, and startup.

mod app;
mod curve;
mod grid;
mod hotkeys;
mod outline;
mod paint;
mod settings;
mod shell;

pub use app::{Saver, run};
pub use grid::{GridEvent, GridState};
pub use hotkeys::Hotkeys;
pub use paint::fill;
pub use settings::DeckSettings;
pub use shell::Deck;
