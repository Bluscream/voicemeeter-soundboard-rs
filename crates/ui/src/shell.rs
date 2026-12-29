//! What every macro-deck window has: the engine, the grid, the settings window, a status line.

use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use eframe::egui::{self, Color32, ViewportCommand, WindowLevel};
use macro_deck_core::{
    BackendKind, Button, DeckSettings, Engine, Event, OutputSettings, ScriptId, Status, backend,
    script,
};

use crate::grid::{GridEvent, GridState};
use crate::settings;

pub struct Deck {
    pub grid: GridState,
    engine: Engine,
    events: Receiver<Event>,
    /// For what happens outside of the engine.
    reports: Sender<Event>,
    status: Option<Status>,
    playing: Vec<Playing>,
    /// The settings the engine and window currently use.
    applied: DeckSettings,
    settings_open: bool,
    devices: Vec<String>,
}

/// A sound that was started from a button.
struct Playing {
    id: ScriptId,
    button: Button,
    end: End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The engine has not reported the length yet.
    Unknown,
    At(Instant),
    /// Repeats until stopped.
    Never,
}

impl Deck {
    #[must_use]
    pub fn new(ctx: &egui::Context, settings: &DeckSettings) -> Self {
        let (tx, events) = mpsc::channel();
        let reports = tx.clone();
        let engine = Engine::start(settings.output.clone(), {
            let ctx = ctx.clone();
            move |event| {
                // Fails only while the app is closing.
                let _ = tx.send(event);
                ctx.request_repaint();
            }
        });
        set_level(ctx, settings.always_on_top);
        Self {
            grid: GridState::default(),
            engine,
            events,
            reports,
            status: None,
            playing: Vec::new(),
            applied: settings.clone(),
            settings_open: false,
            devices: Vec::new(),
        }
    }

    /// Takes in what the engine reported. Call once per frame, before showing anything.
    pub fn update(&mut self) {
        let now = Instant::now();
        while let Ok(event) = self.events.try_recv() {
            let failed = matches!(event.status, Status::Failed(_));
            self.playing.retain_mut(|sound| {
                if Some(sound.id) != event.id {
                    return true;
                }
                if sound.end == End::Unknown {
                    // Without a length there is nothing to wait for.
                    sound.end = End::At(event.length.map_or(now, |length| now + length));
                }
                !failed
            });
            self.status = Some(event.status);
        }
        self.playing
            .retain(|sound| !matches!(sound.end, End::At(end) if end <= now));
        self.grid.pulsing = self.playing.iter().map(|s| s.button.on.clone()).collect();
    }

    pub fn run(&mut self, script: &str) {
        self.engine.run(script);
    }

    pub fn stop(&mut self) {
        self.engine.run(script::STOP);
        if self.looping().is_some() {
            self.engine.run(script::LOOP_OFF);
        }
        self.playing.clear();
    }

    /// The button whose sound repeats.
    fn looping(&self) -> Option<&Button> {
        self.playing
            .iter()
            .find(|sound| sound.end == End::Never)
            .map(|sound| &sound.button)
    }

    /// Repeats the sound of `button` until it is stopped, or stops it when it already repeats.
    pub fn toggle_loop(&mut self, button: &Button) {
        let looping = self.looping().map(|b| b.on == button.on);
        if looping == Some(true) {
            self.stop();
            return;
        }
        if looping.is_some() && !self.replaces_sounds() {
            // Only one loop at a time; the old one would play on.
            self.stop();
        }
        self.start(script::LOOP_ON, button, End::Never);
    }

    fn start(&mut self, prefix: &str, button: &Button, end: End) {
        let Some(id) = self.engine.run(&format!("{prefix}{}", button.on)) else {
            return;
        };
        if !script::plays(&button.on) {
            return;
        }
        if self.replaces_sounds() {
            self.playing.clear();
        }
        self.playing.push(Playing {
            id,
            button: button.clone(),
            end,
        });
    }

    /// Whether starting a sound ends the ones that are playing.
    fn replaces_sounds(&self) -> bool {
        let output = &self.applied.output;
        output.stop_others || matches!(output.kind, BackendKind::Voicemeeter | BackendKind::Vban)
    }

    /// Settings that were changed but not applied yet, such as a text field still being edited.
    #[must_use]
    pub fn has_unapplied(&self, settings: &DeckSettings) -> bool {
        *settings != self.applied
    }

    /// Runs the script that belongs to a press or release.
    pub fn handle(&mut self, event: GridEvent, buttons: &[Button]) {
        match event {
            GridEvent::On(i) => {
                if let Some(button) = buttons.get(i) {
                    let looping = self.looping().is_some();
                    let prefix = if looping { script::LOOP_OFF } else { "" };
                    self.start(prefix, button, End::Unknown);
                }
            }
            GridEvent::Off(i) => {
                if let Some(button) = buttons.get(i) {
                    self.engine.run(&button.off);
                }
            }
            GridEvent::Secondary(_) | GridEvent::Middle(_) => {}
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
            match event {
                GridEvent::Secondary(index) => secondary = Some(index),
                GridEvent::Middle(index) => {
                    if let Some(path) = buttons.get(index).and_then(|b| script::sound_file(&b.on)) {
                        // Copied first, so that it is there even if the file browser fails.
                        ui.ctx().copy_text(path.display().to_string());
                        self.show_in_file_browser(ui.ctx(), path);
                    }
                }
                GridEvent::On(_) | GridEvent::Off(_) => {}
            }
            self.handle(event, buttons);
        }
        secondary
    }

    /// Opens the folder of `path` in the system's file browser with the file selected.
    fn show_in_file_browser(&self, ctx: &egui::Context, path: std::path::PathBuf) {
        let (reports, ctx) = (self.reports.clone(), ctx.clone());
        // In the background, because a slow drive would freeze the window.
        std::thread::spawn(move || {
            if let Err(e) = opener::reveal(&path) {
                log::warn!("showing {}: {e:?}", path.display());
                // Fails only while the app is closing.
                let _ = reports.send(Event {
                    id: None,
                    status: Status::Failed(not_shown(&path)),
                    length: None,
                });
                ctx.request_repaint();
            }
        });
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
            if !self.playing.is_empty() && !keeps_playing(&self.applied.output, &settings.output) {
                // Also ends it where it would go on: Voicemeeter keeps playing by itself.
                self.stop();
            }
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
            match &self.status {
                None => ui.weak("Connecting…"),
                Some(Status::Ready(text)) => ui.weak(text),
                Some(Status::Failed(text)) => ui.colored_label(Color32::LIGHT_RED, text),
            };
            if let Some(button) = self.looping() {
                ui.separator();
                ui.strong(format!("🔁 Looping: {}", button.label()));
            }
            if !extra.is_empty() {
                ui.separator();
                ui.weak(extra);
            }
        });
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        // Voicemeeter keeps playing after this program ends, and a loop would never end.
        if self.looping().is_some() {
            self.stop();
        }
    }
}

fn not_shown(path: &Path) -> String {
    if path.is_file() {
        let folder = path.parent().unwrap_or(path);
        format!("The file browser cannot open {}.", folder.display())
    } else {
        format!("{} does not exist.", path.display())
    }
}

/// Whether sounds go on when the output changes from `old` to `new`, as with a new volume.
fn keeps_playing(old: &OutputSettings, new: &OutputSettings) -> bool {
    old.kind == new.kind
        && old.vban == new.vban
        && old.local.send_device == new.local.send_device
        && old.local.listen_device == new.local.listen_device
}

fn set_level(ctx: &egui::Context, on_top: bool) {
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use macro_deck_core::VbanSettings;
    use std::net::UdpSocket;
    use std::time::Duration;

    fn sound(path: &str) -> Button {
        Button {
            on: format!("Recorder.load=\"{path}\";Recorder.play=1"),
            ..Button::default()
        }
    }

    /// What Voicemeeter would be told, received by a plain local socket instead.
    #[test]
    fn loops_always_end() -> std::io::Result<()> {
        let receiver = UdpSocket::bind("127.0.0.1:0")?;
        receiver.set_read_timeout(Some(Duration::from_secs(5)))?;
        let next = || -> std::io::Result<String> {
            let mut buffer = [0; 1500];
            let n = receiver.recv(&mut buffer)?;
            Ok(String::from_utf8_lossy(&buffer[28..n]).into_owned())
        };
        let settings = silent(receiver.local_addr()?.port());
        let mut deck = Deck::new(&egui::Context::default(), &settings);
        let sounds = [sound("/a"), sound("/b")];
        let looped = "Recorder.mode.Loop=1;Recorder.load=\"/a\";Recorder.play=1";

        deck.toggle_loop(&sounds[0]);
        assert_eq!(next()?, looped);
        assert_eq!(deck.looping(), Some(&sounds[0]));

        // A normal press must not inherit the loop.
        deck.handle(GridEvent::On(1), &sounds);
        assert_eq!(
            next()?,
            "Recorder.mode.Loop=0;Recorder.load=\"/b\";Recorder.play=1"
        );
        assert_eq!(deck.looping(), None);

        // The second right-click stops.
        deck.toggle_loop(&sounds[0]);
        assert_eq!(next()?, looped);
        deck.toggle_loop(&sounds[0]);
        assert_eq!(next()?, "Recorder.stop=1;Command.Eject=1");
        assert_eq!(next()?, "Recorder.mode.Loop=0");
        assert_eq!(deck.looping(), None);
        assert!(deck.playing.is_empty());
        Ok(())
    }

    #[test]
    fn buttons_pulse_exactly_while_their_sound_plays() {
        let (tx, events) = mpsc::channel();
        let mut deck = Deck::new(&egui::Context::default(), &silent(9));
        // Events by hand instead of from the engine, so that the timing is exact.
        deck.events = events;
        let sounds = [sound("/a"), sound("/b")];
        let report = |deck: &Deck, status: Status, length| {
            let id = deck.playing.last().map(|s| s.id);
            let _ = tx.send(Event { id, status, length });
        };
        let ready = || Status::Ready(String::new());

        deck.handle(GridEvent::On(0), &sounds);
        deck.update();
        assert!(deck.grid.pulsing.contains(&sounds[0].on), "starts at once");
        report(&deck, ready(), Some(Duration::from_millis(60)));
        deck.update();
        assert!(deck.grid.pulsing.contains(&sounds[0].on));
        std::thread::sleep(Duration::from_millis(80));
        deck.update();
        assert!(deck.grid.pulsing.is_empty(), "the sound is over");

        // A new sound takes over, because this output plays one at a time.
        deck.handle(GridEvent::On(0), &sounds);
        deck.handle(GridEvent::On(1), &sounds);
        deck.update();
        assert_eq!(deck.grid.pulsing.len(), 1);
        assert!(deck.grid.pulsing.contains(&sounds[1].on));

        report(&deck, Status::Failed("no".into()), None);
        deck.update();
        assert!(deck.grid.pulsing.is_empty(), "it never started");

        // A loop outlasts the length of its file.
        deck.toggle_loop(&sounds[0]);
        report(&deck, ready(), Some(Duration::ZERO));
        deck.update();
        assert_eq!(deck.looping(), Some(&sounds[0]));

        // Clicking the looping button itself plays it one last time.
        deck.handle(GridEvent::On(0), &sounds);
        assert_eq!(deck.looping(), None);
        report(&deck, ready(), Some(Duration::ZERO));
        deck.update();
        assert!(deck.grid.pulsing.is_empty());
    }

    fn silent(port: u16) -> DeckSettings {
        DeckSettings {
            output: OutputSettings {
                kind: BackendKind::Vban,
                vban: VbanSettings {
                    port,
                    ..VbanSettings::default()
                },
                ..OutputSettings::default()
            },
            ..DeckSettings::default()
        }
    }
}
