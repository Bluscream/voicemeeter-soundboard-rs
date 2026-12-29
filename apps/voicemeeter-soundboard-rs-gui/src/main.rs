//! A soundboard that builds itself from a folder of sound files.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use anyhow::Context as _;
use clap::Parser;
use clap::builder::{OsStringValueParser, TypedValueParser as _};
use eframe::egui::{self, CentralPanel, Panel, TextEdit};
use macro_deck_core::args::DeckArgs;
use macro_deck_core::folder::{FolderError, FolderWatch, Group};
use macro_deck_core::settings::SOUNDBOARD;
use macro_deck_core::store::Override;
use macro_deck_core::{Button, DeckSettings};
use macro_deck_ui::{Deck, Saver, parse_arguments};
use serde::{Deserialize, Serialize};

const ICON: &[u8] = include_bytes!("../assets/icon.png");

const TITLE: &str = "Voicemeeter Soundboard";

/// A soundboard that builds itself from a folder of sound files.
#[derive(Debug, Parser)]
#[command(
    version,
    after_help = "To play a file without a window, use voicemeeter-soundboard-rs-cli."
)]
struct Cli {
    /// Folder with sounds to open, for this run.
    #[arg(value_name = "FOLDER", value_parser = OsStringValueParser::new().map(unquoted))]
    path: Option<PathBuf>,
    /// The same as a named option.
    #[arg(long, value_parser = OsStringValueParser::new().map(unquoted), conflicts_with = "path")]
    folder: Option<PathBuf>,
    /// Tab to open; empty for all sounds.
    #[arg(long, value_name = "NAME")]
    tab: Option<String>,
    #[command(flatten)]
    deck: DeckArgs,
}

impl Cli {
    fn overrides(&self) -> anyhow::Result<Vec<Override>> {
        let mut all = self.deck.overrides();
        if let Some(folder) = self.folder.as_ref().or(self.path.as_ref()) {
            let text = folder.to_str().context("the path is not valid Unicode")?;
            all.push(Override::set("folder", text.into()));
        }
        if let Some(tab) = &self.tab {
            let tab = Some(tab.clone()).filter(|t| !t.is_empty());
            all.push(Override::new("tab", tab.map(Into::into)));
        }
        Ok(all)
    }
}

fn main() -> anyhow::Result<()> {
    let cli: Cli = parse_arguments(TITLE);
    macro_deck_ui::run(SOUNDBOARD, TITLE, ICON, &cli.overrides()?, Soundboard::new)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    folder: Option<PathBuf>,
    /// Name of the open tab; `None` shows every sound.
    tab: Option<String>,
    deck: DeckSettings,
}

impl AsRef<DeckSettings> for Config {
    fn as_ref(&self) -> &DeckSettings {
        &self.deck
    }
}

type Scan = Result<Vec<Group>, FolderError>;

struct Soundboard {
    config: Config,
    saver: Saver,
    deck: Deck,
    /// The watcher and the scans it delivers.
    source: Option<(FolderWatch, Receiver<Scan>)>,
    groups: Vec<Group>,
    search: String,
    /// Folder path being typed on the empty page.
    typed_folder: String,
    /// The buttons of the open tab that match the search.
    shown: Vec<Button>,
    error: String,
    /// Why changes to the folder are not followed, if they are not.
    notice: String,
}

impl Soundboard {
    fn new(cc: &eframe::CreationContext<'_>, config: Config, saver: Saver) -> Self {
        let mut app = Self {
            deck: Deck::new(&cc.egui_ctx, &config.deck),
            config,
            saver,
            source: None,
            groups: Vec::new(),
            search: String::new(),
            typed_folder: String::new(),
            shown: Vec::new(),
            error: String::new(),
            notice: String::new(),
        };
        match &app.config.folder {
            Some(folder) if !folder.is_dir() => {
                app.error = format!("The folder {} was not found.", folder.display());
            }
            _ => app.open_folder(&cc.egui_ctx),
        }
        app
    }

    /// Starts following the configured folder.
    fn open_folder(&mut self, ctx: &egui::Context) {
        self.source = None;
        self.groups.clear();
        self.error.clear();
        self.notice.clear();
        self.filter();
        let Some(folder) = self.config.folder.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let (watch, problem) = FolderWatch::start(folder, move |scan| {
            // Fails only when another folder was opened meanwhile.
            let _ = tx.send(scan);
            ctx.request_repaint();
        });
        self.source = Some((watch, rx));
        self.notice = problem.map(|e| format!(" {e}.")).unwrap_or_default();
    }

    fn choose_folder(&mut self, ctx: &egui::Context, folder: PathBuf) {
        self.config.folder = Some(folder);
        self.config.tab = None;
        self.saver.mark_dirty();
        self.deck.grid.reset();
        self.open_folder(ctx);
    }

    fn receive_scans(&mut self) {
        let Some(scan) = self
            .source
            .as_ref()
            .and_then(|(_, scans)| scans.try_iter().last())
        else {
            return;
        };
        match scan {
            Ok(groups) => {
                self.groups = groups;
                self.error.clear();
                self.deck.grid.clear_pressed();
                self.filter();
            }
            Err(e) => self.error = format!("{e}."),
        }
    }

    fn filter(&mut self) {
        let tab = self
            .config
            .tab
            .as_ref()
            .filter(|tab| self.groups.iter().any(|g| g.name == **tab));
        self.shown = matching(&self.groups, tab.map(String::as_str), &self.search);
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("📂 Folder…").clicked() {
                let mut dialog = rfd::FileDialog::new().set_title("Choose the sound folder");
                if let Some(folder) = &self.config.folder {
                    dialog = dialog.set_directory(folder);
                }
                if let Some(folder) = dialog.pick_folder() {
                    self.choose_folder(ui.ctx(), folder);
                }
            }
            if ui.button("⏹ Stop").clicked() {
                self.deck.stop();
            }
            self.deck.settings_button(ui);
            let search = TextEdit::singleline(&mut self.search)
                .hint_text("Search")
                .desired_width(180.0);
            if ui.add(search).changed() {
                self.deck.grid.reset();
                self.filter();
            }
        });
        if self.groups.len() > 1 {
            self.tabs(ui);
        }
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        let mut tab = self.config.tab.clone();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut tab, None, "All");
            for group in &self.groups {
                let text = format!("{} ({})", group.name, group.buttons.len());
                ui.selectable_value(&mut tab, Some(group.name.clone()), text);
            }
        });
        if tab != self.config.tab {
            self.config.tab = tab;
            self.saver.mark_dirty();
            self.deck.grid.reset();
            self.filter();
        }
    }

    /// Also takes a typed path: the system's folder dialog refuses folders on drives that
    /// Windows cannot list, even when the folder itself is readable.
    fn empty_page(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.4);
            ui.label(self.empty_text());
            if !self.search.is_empty() {
                return;
            }
            let input = TextEdit::singleline(&mut self.typed_folder)
                .hint_text("Or paste a folder path here and press Enter")
                .desired_width(360.0);
            let entered =
                ui.add(input).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let path = PathBuf::from(self.typed_folder.trim().trim_matches('"'));
            if entered && path.is_dir() {
                self.choose_folder(ui.ctx(), path);
            } else if entered {
                self.error = "This folder cannot be opened.".into();
            }
        });
    }

    /// Shown instead of the grid when there is nothing to show.
    fn empty_text(&self) -> &str {
        if !self.error.is_empty() {
            &self.error
        } else if self.config.folder.is_none() {
            "Choose a folder with sound files, or drop one here."
        } else if self.search.is_empty() {
            "This folder has no sound files."
        } else {
            "No sound matches the search."
        }
    }
}

impl eframe::App for Soundboard {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive_scans();
        self.deck.update();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dropped = ui.input(|i| {
            let mut paths = i.raw.dropped_files.iter().map(|f| f.path().to_path_buf());
            paths.find(|p| p.is_dir())
        });
        if let Some(folder) = dropped {
            self.choose_folder(ui.ctx(), folder);
        }

        Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        Panel::bottom("status").show(ui, |ui| {
            let extra = if self.error.is_empty() {
                format!(
                    "{} sounds. Right-click: loop. Middle-click: show the file and copy its path.{}",
                    self.shown.len(),
                    self.notice
                )
            } else {
                self.error.clone()
            };
            self.deck.status_line(ui, &extra);
        });
        CentralPanel::default().show(ui, |ui| {
            if self.shown.is_empty() {
                self.empty_page(ui);
            } else if let Some(index) = self.deck.show_grid(ui, &self.config.deck, &self.shown) {
                self.deck.toggle_loop(&self.shown[index]);
            }
        });

        if self.deck.show_settings(ui, &mut self.config.deck) {
            self.saver.mark_dirty();
        }
        if let Err(e) = self.saver.autosave(ui.ctx(), &self.config) {
            self.error = e;
        }
    }
}

impl Drop for Soundboard {
    fn drop(&mut self) {
        if self.deck.has_unapplied(&self.config.deck) {
            self.saver.mark_dirty();
        }
        if let Err(e) = self.saver.save(&self.config) {
            log::error!("{e}");
        }
    }
}

/// Windows reads the end of `"D:\Sounds\"` as an escaped quote and passes `D:\Sounds"`. A quote
/// is not allowed in Windows paths, so it can only come from that.
fn unquoted(folder: OsString) -> PathBuf {
    match folder.to_str() {
        Some(text) => text.trim_end_matches('"').into(),
        None => folder.into(),
    }
}

/// The buttons of `tab` (all tabs for `None`) whose text contains every word of `search`.
fn matching(groups: &[Group], tab: Option<&str>, search: &str) -> Vec<Button> {
    let search = search.to_lowercase();
    groups
        .iter()
        .filter(|g| tab.is_none_or(|tab| g.name == tab))
        .flat_map(|g| &g.buttons)
        .filter(|b| {
            let text = format!("{} {}", b.subname, b.name).to_lowercase();
            search.split_whitespace().all(|word| text.contains(word))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines() -> Result<(), clap::Error> {
        let parse = |args: &[&str]| Cli::try_parse_from([&["app"], args].concat());
        let folder = Some(PathBuf::from("D:/My Sounds"));
        assert_eq!(parse(&["--folder", "D:/My Sounds"])?.folder, folder);
        assert_eq!(parse(&["--folder=D:/My Sounds"])?.folder, folder);
        // Regression: --folder "D:\Audio\" in a shortcut arrived with a quote at the end.
        assert_eq!(parse(&["--folder", "D:/My Sounds\""])?.folder, folder);

        assert!(parse(&["--folder"]).is_err());
        Ok(())
    }

    #[test]
    fn tabs_and_search_combine() {
        let group = |name: &str, sounds: &[&str]| Group {
            name: name.into(),
            buttons: sounds
                .iter()
                .map(|s| Button {
                    subname: (*s).into(),
                    ..Button::default()
                })
                .collect(),
        };
        let groups = [
            group("A", &["Vine Boom", "Ärger"]),
            group("B", &["Big boom vine"]),
        ];
        assert_eq!(matching(&groups, None, "").len(), 3);
        assert_eq!(matching(&groups, None, "boom VINE").len(), 2);
        assert_eq!(matching(&groups, Some("A"), "boom").len(), 1);
        assert_eq!(matching(&groups, None, "ärg").len(), 1);
    }
}
