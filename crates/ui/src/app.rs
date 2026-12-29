//! Starting an app and keeping its settings file up to date.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow};
use eframe::egui;
use macro_deck_core::store::{self, Override, Pins};
use macro_deck_core::{DeckSettings, settings};
use serde::{Serialize, de::DeserializeOwned};

use crate::args::show_message;

/// Writes the settings after changes.
#[derive(Debug)]
pub struct Saver {
    path: PathBuf,
    /// Settings from the command line, which are not saved.
    pins: Pins,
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
        store::save_with(&self.path, value, &self.pins)
            .map_err(|e| format!("Settings were not saved: {e}."))
    }
}

/// Loads the settings of the app called `id`, changed by `overrides` for this run.
///
/// # Errors
/// Returns an error when the settings are unreadable or an override does not fit.
fn load_settings<C>(id: &str, overrides: &[Override]) -> anyhow::Result<(C, Saver)>
where
    C: Serialize + DeserializeOwned + Default,
{
    let path = settings::file(id).context("no folder for settings was found")?;
    // A broken file stops the app here instead of being replaced with defaults.
    let (config, pins) = store::load_with(&path, overrides)?;
    let saver = Saver {
        path,
        pins,
        dirty: false,
    };
    Ok((config, saver))
}

/// Loads the settings of the app called `id` and runs it until its window closes. `icon` is a
/// PNG image.
///
/// Startup errors are shown in a dialog, because most starts have no terminal.
///
/// # Errors
/// Returns an error when the settings are unreadable or no window can be opened.
pub fn run<C, A>(
    id: &str,
    title: &str,
    icon: &[u8],
    overrides: &[Override],
    create: impl FnOnce(&eframe::CreationContext<'_>, C, Saver) -> A,
) -> anyhow::Result<()>
where
    C: Serialize + DeserializeOwned + Default + AsRef<DeckSettings>,
    A: eframe::App,
{
    let result = start(id, title, icon, overrides, create);
    if let Err(e) = &result {
        show_message(title, &format!("{e:#}"));
    }
    result
}

fn start<C, A>(
    id: &str,
    title: &str,
    icon: &[u8],
    overrides: &[Override],
    create: impl FnOnce(&eframe::CreationContext<'_>, C, Saver) -> A,
) -> anyhow::Result<()>
where
    C: Serialize + DeserializeOwned + Default + AsRef<DeckSettings>,
    A: eframe::App,
{
    let (config, saver): (C, Saver) = load_settings(id, overrides)?;
    // Window size and position, kept by eframe next to the settings.
    let window_state = saver.path.with_extension("window.ron");
    let settings_file = saver.path.clone();
    let gpu = config.as_ref().gpu;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id(id)
            .with_icon(eframe::icon_data::from_png_bytes(icon).context("the app icon is damaged")?)
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([320.0, 240.0]),
        persist_window: true,
        renderer: renderer(config.as_ref()),
        persistence_path: Some(window_state),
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
    .map_err(|e| {
        let hint = if gpu {
            format!(
                "\n\nTo draw without the graphics card, set gpu = false in {}",
                settings_file.display()
            )
        } else {
            String::new()
        };
        anyhow!("the window could not be opened: {e}{hint}")
    })
}

fn renderer(settings: &DeckSettings) -> eframe::Renderer {
    #[cfg(feature = "gpu")]
    if settings.gpu {
        return eframe::Renderer::Glow;
    }
    #[cfg(not(feature = "gpu"))]
    if settings.gpu {
        log::warn!("this build can only draw on the CPU");
    }
    eframe::Renderer::Software
}
