//! A pad of programmable buttons that can take over Voicemeeter `MacroButtons` maps.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;

use std::path::{Path, PathBuf};

use eframe::egui::{self, CentralPanel, Panel};
use macro_deck_core::args::DeckArgs;
use macro_deck_core::{Button, DeckSettings, macrobuttons};
use macro_deck_ui::{Deck, Hotkeys, Saver, parse_arguments};
use serde::{Deserialize, Serialize};

use editor::{Editor, Outcome};

const ICON: &[u8] = include_bytes!("../assets/icon.png");

const TITLE: &str = "Voicemeeter Macro Deck";

/// A pad of programmable buttons for Voicemeeter.
#[derive(Debug, clap::Parser)]
#[command(version)]
struct Cli {
    #[command(flatten)]
    deck: DeckArgs,
}

fn main() -> anyhow::Result<()> {
    let cli: Cli = parse_arguments(TITLE);
    macro_deck_ui::run(
        "voicemeeter-macro-deck-rs",
        TITLE,
        ICON,
        &cli.deck.overrides(),
        MacroButtons::new,
    )
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    deck: DeckSettings,
    buttons: Vec<Button>,
}

impl AsRef<DeckSettings> for Config {
    fn as_ref(&self) -> &DeckSettings {
        &self.deck
    }
}

struct MacroButtons {
    config: Config,
    saver: Saver,
    deck: Deck,
    /// `None` where the system has no global shortcuts.
    hotkeys: Option<Hotkeys>,
    editor: Option<Editor>,
    /// The map of the original `MacroButtons`, if it is installed.
    official_map: Option<PathBuf>,
    message: String,
}

impl MacroButtons {
    fn new(cc: &eframe::CreationContext<'_>, config: Config, saver: Saver) -> Self {
        let hotkeys = Hotkeys::new(&cc.egui_ctx)
            .inspect_err(|e| log::warn!("shortcuts are not available: {e}"))
            .ok();
        let mut app = Self {
            deck: Deck::new(&cc.egui_ctx, &config.deck),
            config,
            saver,
            hotkeys,
            editor: None,
            official_map: official_map(),
            message: String::new(),
        };
        app.buttons_loaded();
        app
    }

    /// Runs the start scripts and registers the shortcuts of a freshly loaded map.
    fn buttons_loaded(&mut self) {
        for button in &self.config.buttons {
            self.deck.run(&button.init);
        }
        self.assign_hotkeys();
    }

    fn assign_hotkeys(&mut self) {
        let problems = match &mut self.hotkeys {
            Some(hotkeys) => hotkeys.assign(&self.config.buttons),
            None if self.config.buttons.iter().any(|b| !b.hotkey.is_empty()) => {
                vec!["Shortcuts are not available on this system.".into()]
            }
            None => Vec::new(),
        };
        self.message = problems.join(" ");
    }

    fn buttons_changed(&mut self) {
        self.deck.grid.clear_pressed();
        self.saver.mark_dirty();
        self.assign_hotkeys();
    }

    fn import(&mut self, path: &Path) {
        let import = match macrobuttons::load(path) {
            Ok(import) => import,
            Err(e) => {
                self.message = format!("Nothing was imported: {e}.");
                return;
            }
        };
        if !self.config.buttons.is_empty() {
            let question = format!(
                "Replace your {} buttons with the {} from this file?",
                self.config.buttons.len(),
                import.buttons.len()
            );
            let answer = rfd::MessageDialog::new()
                .set_title("Import a button map")
                .set_description(question)
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if answer != rfd::MessageDialogResult::Yes {
                return;
            }
        }
        self.config.buttons = import.buttons;
        self.editor = None;
        self.deck.grid.reset();
        self.saver.mark_dirty();
        self.buttons_loaded();
        for warning in &import.warnings {
            log::warn!("{warning}");
        }
        if !import.warnings.is_empty() {
            self.message = format!("{} {}", self.message, import.warnings.join(" "));
        }
    }

    fn choose_import(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Import a MacroButtons map")
            .add_filter("MacroButtons map", &["xml"]);
        if let Some(folder) = self.official_map.as_deref().and_then(Path::parent) {
            dialog = dialog.set_directory(folder);
        }
        if let Some(path) = dialog.pick_file() {
            self.import(&path);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("➕ Add button").clicked() {
                self.config.buttons.push(Button {
                    subname: "New button".into(),
                    ..Button::default()
                });
                self.edit(self.config.buttons.len() - 1);
                self.saver.mark_dirty();
            }
            if ui.button("📂 Import map…").clicked() {
                self.choose_import();
            }
            if ui.button("⏹ Stop").clicked() {
                self.deck.stop();
            }
            self.deck.settings_button(ui);
            ui.weak("Right-click a button to change it, middle-click to show its sound file and copy the path.");
        });
    }

    fn edit(&mut self, index: usize) {
        self.editor = self
            .config
            .buttons
            .get(index)
            .map(|button| Editor::new(index, button.clone()));
    }

    fn show_editor(&mut self, ctx: &egui::Context) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let index = editor.index;
        let Some(outcome) = editor.show(ctx) else {
            return;
        };
        let buttons = &mut self.config.buttons;
        match outcome {
            Outcome::Cancel => self.editor = None,
            Outcome::Save(button) => {
                buttons[index] = button;
                self.editor = None;
                self.buttons_changed();
            }
            Outcome::Delete => {
                buttons.remove(index);
                self.editor = None;
                self.buttons_changed();
            }
            Outcome::Move(later) => {
                let target = if later {
                    index + 1
                } else {
                    index.wrapping_sub(1)
                };
                if target < buttons.len() {
                    buttons.swap(index, target);
                    editor.index = target;
                    self.buttons_changed();
                }
            }
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.35);
            ui.heading("No buttons yet");
            if let Some(map) = self.official_map.clone() {
                if ui.button("Import my MacroButtons map").clicked() {
                    self.import(&map);
                }
                ui.weak("Your original map is only read, never changed.");
            }
        });
    }
}

impl eframe::App for MacroButtons {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.deck.update();
        let events = self.hotkeys.as_ref().map(Hotkeys::poll).unwrap_or_default();
        for (index, pressed) in events {
            let Some(kind) = self.config.buttons.get(index).map(|b| b.kind) else {
                continue;
            };
            let event = if pressed {
                Some(self.deck.grid.press(index, kind))
            } else {
                self.deck.grid.release(index, kind)
            };
            if let Some(event) = event {
                self.deck.handle(event, &self.config.buttons);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        Panel::bottom("status").show(ui, |ui| self.deck.status_line(ui, &self.message));
        CentralPanel::default().show(ui, |ui| {
            if self.config.buttons.is_empty() {
                self.welcome(ui);
            } else if let Some(index) =
                self.deck
                    .show_grid(ui, &self.config.deck, &self.config.buttons)
            {
                self.edit(index);
            }
        });
        self.show_editor(ui.ctx());
        if self.deck.show_settings(ui, &mut self.config.deck) {
            self.saver.mark_dirty();
        }
        if let Err(e) = self.saver.autosave(ui.ctx(), &self.config) {
            self.message = e;
        }
    }
}

impl Drop for MacroButtons {
    fn drop(&mut self) {
        if self.deck.has_unapplied(&self.config.deck) {
            self.saver.mark_dirty();
        }
        if let Err(e) = self.saver.save(&self.config) {
            log::error!("{e}");
        }
    }
}

fn official_map() -> Option<PathBuf> {
    let map = directories::UserDirs::new()?
        .document_dir()?
        .join("Voicemeeter")
        .join("MacroButtonConfig.xml");
    map.is_file().then_some(map)
}
