//! Starting an app and keeping its settings file up to date.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow};
use eframe::egui;
use macro_deck_core::store;
use serde::{Serialize, de::DeserializeOwned};

/// Overrides the settings folder, for portable installs and tests.
const CONFIG_DIR_VARIABLE: &str = "MACRO_DECK_CONFIG_DIR";

/// Writes the settings after changes.
#[derive(Debug)]
pub struct Saver {
    path: PathBuf,
    dirty: bool,
}

impl Saver {
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Saves pending changes, but not while a slider is being dragged.
    ///
    /// # Errors
    /// Returns the message to show when the file cannot be written.
    pub fn autosave<T: Serialize>(&mut self, ctx: &egui::Context, value: &T) -> Result<(), String> {
        if self.dirty && !ctx.input(|i| i.pointer.any_down()) {
            return self.save(value);
        }
        Ok(())
    }

    /// Saves pending changes now.
    ///
    /// # Errors
    /// Returns the message to show when the file cannot be written.
    pub fn save<T: Serialize>(&mut self, value: &T) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        // Cleared even on failure, so a read-only disk does not cause an error every frame.
        self.dirty = false;
        store::save(&self.path, value).map_err(|e| format!("Settings were not saved: {e}."))
    }
}

/// Loads the settings of the app called `id` and runs it until its window closes.
///
/// Startup errors are shown in a dialog, because release builds have no console.
///
/// # Errors
/// Returns an error when the settings are unreadable or no window can be opened.
pub fn run<C, A>(
    id: &str,
    title: &str,
    create: impl FnOnce(&eframe::CreationContext<'_>, C, Saver) -> A,
) -> anyhow::Result<()>
where
    C: DeserializeOwned + Default,
    A: eframe::App,
{
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let result = start(id, title, create);
    if let Err(e) = &result {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(title)
            .set_description(format!("{e:#}"))
            .show();
    }
    result
}

fn start<C, A>(
    id: &str,
    title: &str,
    create: impl FnOnce(&eframe::CreationContext<'_>, C, Saver) -> A,
) -> anyhow::Result<()>
where
    C: DeserializeOwned + Default,
    A: eframe::App,
{
    let path = config_dir()
        .context("no folder for settings was found")?
        .join(format!("{id}.toml"));
    // A broken file stops the app here instead of being replaced with defaults.
    let config: C = store::load(&path)?;
    let saver = Saver { path, dirty: false };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id(id)
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([320.0, 240.0]),
        ..Default::default()
    };
    eframe::run_native(
        id,
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            Ok(Box::new(create(cc, config, saver)))
        }),
    )
    .map_err(|e| anyhow!("the window could not be opened: {e}"))
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os(CONFIG_DIR_VARIABLE)
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("", "", "macro-deck")
                .map(|dirs| dirs.config_dir().to_path_buf())
        })
}
