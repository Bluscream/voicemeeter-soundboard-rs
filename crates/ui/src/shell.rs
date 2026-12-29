//! What every macro-deck window has: the engine, the grid, the settings window, a status line.

use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::{self, Color32, ViewportCommand, WindowLevel};
use macro_deck_core::{Button, Engine, Status, backend, script};

use crate::grid::{GridEvent, GridState};
use crate::settings::{self, DeckSettings};

pub struct Deck {
    pub grid: GridState,
    engine: Engine,
    status: Arc<Mutex<Option<Status>>>,
    /// The settings the engine and window currently use.
    applied: DeckSettings,
    settings_open: bool,
    devices: Vec<String>,
}

impl Deck {
    #[must_use]
    pub fn new(ctx: &egui::Context, settings: &DeckSettings) -> Self {
        let status = Arc::new(Mutex::new(None));
        let engine = Engine::start(settings.output.clone(), {
            let (ctx, status) = (ctx.clone(), Arc::clone(&status));
            move |new| {
                *status.lock().unwrap_or_else(PoisonError::into_inner) = Some(new);
                ctx.request_repaint();
            }
        });
        set_level(ctx, settings.always_on_top);
        Self {
            grid: GridState::default(),
            engine,
            status,
            applied: settings.clone(),
            settings_open: false,
            devices: Vec::new(),
        }
    }

    pub fn run(&self, script: &str) {
        self.engine.run(script);
    }

    pub fn stop(&self) {
        self.engine.run(script::STOP);
    }

    /// Runs the script that belongs to a press or release.
    pub fn handle(&self, event: GridEvent, buttons: &[Button]) {
        let script = match event {
            GridEvent::On(i) => buttons.get(i).map(|b| &b.on),
            GridEvent::Off(i) => buttons.get(i).map(|b| &b.off),
            GridEvent::Secondary(_) => None,
        };
        if let Some(script) = script {
            self.engine.run(script);
        }
    }

    /// Shows the grid, runs what was pressed, and returns a right-clicked button.
    pub fn show_grid(
        &mut self,
        ui: &mut egui::Ui,
        settings: &DeckSettings,
        buttons: &[Button],
    ) -> Option<usize> {
        let mut secondary = None;
        for event in self.grid.show(ui, &settings.layout, buttons) {
            if let GridEvent::Secondary(index) = event {
                secondary = Some(index);
            }
            self.handle(event, buttons);
        }
        secondary
    }

    /// The toolbar button for the settings window.
    pub fn settings_button(&mut self, ui: &mut egui::Ui) {
        if ui.button("⚙ Settings").clicked() {
            self.settings_open = !self.settings_open;
            if self.settings_open {
                self.devices = backend::output_devices();
            }
        }
    }

    /// Shows the settings window if it is open and applies changes. `true` when they changed.
    pub fn show_settings(&mut self, ui: &mut egui::Ui, settings: &mut DeckSettings) -> bool {
        egui::Window::new("Settings")
            .open(&mut self.settings_open)
            .resizable(false)
            .show(ui.ctx(), |ui| settings::form(ui, settings, &self.devices));
        // Wait for the end of a drag or text entry, so devices are not reopened every frame.
        let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
        if busy || *settings == self.applied {
            return false;
        }
        if settings.output != self.applied.output {
            self.engine.configure(settings.output.clone());
        }
        if settings.always_on_top != self.applied.always_on_top {
            set_level(ui.ctx(), settings.always_on_top);
        }
        self.applied = settings.clone();
        true
    }

    /// One line with the state of the output, then `extra` in the same line.
    pub fn status_line(&self, ui: &mut egui::Ui, extra: &str) {
        ui.horizontal(|ui| {
            match &*self.status.lock().unwrap_or_else(PoisonError::into_inner) {
                None => ui.weak("Connecting…"),
                Some(Status::Ready(text)) => ui.weak(text),
                Some(Status::Failed(text)) => ui.colored_label(Color32::LIGHT_RED, text),
            };
            if !extra.is_empty() {
                ui.separator();
                ui.weak(extra);
            }
        });
    }
}

fn set_level(ctx: &egui::Context, on_top: bool) {
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }));
}
