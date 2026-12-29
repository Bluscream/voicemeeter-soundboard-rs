//! The window for changing one button.

use eframe::egui::{self, ComboBox, Grid, RichText, TextEdit, Ui};
use macro_deck_core::library::EXTENSIONS;
use macro_deck_core::{Button, ButtonColor, ButtonKind, script};
use macro_deck_ui::fill;

pub(crate) struct Editor {
    pub(crate) index: usize,
    draft: Button,
    error: String,
}

pub(crate) enum Outcome {
    Save(Button),
    Delete,
    /// Move by one place: `true` for later.
    Move(bool),
    Cancel,
}

impl Editor {
    pub(crate) fn new(index: usize, button: Button) -> Self {
        Self {
            index,
            draft: button,
            error: String::new(),
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context) -> Option<Outcome> {
        let mut open = true;
        let mut outcome = None;
        egui::Window::new(format!("Button {}", self.index + 1))
            .id(egui::Id::unique("editor"))
            .open(&mut open)
            .default_width(420.0)
            .show(ctx, |ui| {
                self.form(ui);
                ui.separator();
                outcome = actions(ui).map(|outcome| match outcome {
                    Outcome::Save(_) => Outcome::Save(self.draft.clone()),
                    other => other,
                });
            });
        if open { outcome } else { Some(Outcome::Cancel) }
    }

    fn form(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        Grid::new("button").num_columns(2).show(ui, |ui| {
            ui.label("Name or emoji");
            ui.text_edit_singleline(&mut draft.name);
            ui.end_row();
            ui.label("Second line");
            ui.text_edit_singleline(&mut draft.subname);
            ui.end_row();
            ui.label("Color");
            ComboBox::from_id_salt("color")
                .selected_text(swatch(draft.color))
                .show_ui(ui, |ui| {
                    for color in ButtonColor::ALL {
                        ui.selectable_value(&mut draft.color, color, swatch(color));
                    }
                });
            ui.end_row();
            ui.label("Type");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut draft.kind, ButtonKind::Push, "Push");
                ui.selectable_value(&mut draft.kind, ButtonKind::Toggle, "On / off");
            });
            ui.end_row();
            ui.label("Shortcut");
            ui.add(TextEdit::singleline(&mut draft.hotkey).hint_text("Ctrl+Shift+F1"));
            ui.end_row();
        });

        ui.horizontal(|ui| {
            ui.label("When pressed");
            if ui.button("Play a sound file…").clicked() {
                self.choose_sound();
            }
        });
        let draft = &mut self.draft;
        code(ui, &mut draft.on);
        ui.label("When released or switched off");
        code(ui, &mut draft.off);
        ui.label("When the app starts");
        code(ui, &mut draft.init);
        if !self.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
        }
    }

    fn choose_sound(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Choose a sound file")
            .add_filter("Sounds", EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        match script::play(&path) {
            Some(script) => {
                self.draft.on = script;
                self.error.clear();
                if self.draft.subname.is_empty()
                    && let Some(name) = path.file_stem()
                {
                    self.draft.subname = name.to_string_lossy().into_owned();
                }
            }
            None => self.error = "This file name cannot be used in a script.".into(),
        }
    }
}

fn actions(ui: &mut Ui) -> Option<Outcome> {
    ui.horizontal(|ui| {
        if ui.button("Save").clicked() {
            return Some(Outcome::Save(Button::default()));
        }
        if ui.button("Cancel").clicked() {
            return Some(Outcome::Cancel);
        }
        ui.separator();
        if ui.button("◀ Move").clicked() {
            return Some(Outcome::Move(false));
        }
        if ui.button("Move ▶").clicked() {
            return Some(Outcome::Move(true));
        }
        ui.separator();
        ui.button("Delete").clicked().then_some(Outcome::Delete)
    })
    .inner
}

fn swatch(color: ButtonColor) -> RichText {
    RichText::new(format!(" {} ", color.name()))
        .background_color(fill(color))
        .color(egui::Color32::WHITE)
}

fn code(ui: &mut Ui, text: &mut String) {
    ui.add(
        TextEdit::multiline(text)
            .code_editor()
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
}
