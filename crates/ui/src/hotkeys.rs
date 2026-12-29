//! System-wide keyboard shortcuts for buttons.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use macro_deck_core::Button;

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    events: Receiver<GlobalHotKeyEvent>,
    registered: HashMap<u32, (HotKey, usize)>,
}

impl Hotkeys {
    /// Must be called on the main thread.
    ///
    /// # Errors
    /// Returns an error when the system has no support, such as Linux without X11.
    pub fn new(ctx: &egui::Context) -> Result<Self, global_hotkey::Error> {
        let manager = GlobalHotKeyManager::new()?;
        let (tx, events) = mpsc::channel();
        let ctx = ctx.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            // Fails only while the app is closing.
            let _ = tx.send(event);
            ctx.request_repaint();
        }));
        Ok(Self {
            manager,
            events,
            registered: HashMap::new(),
        })
    }

    /// Replaces all shortcuts with those of `buttons` and returns the ones that failed.
    pub fn assign(&mut self, buttons: &[Button]) -> Vec<String> {
        for (_, (hotkey, _)) in self.registered.drain() {
            if let Err(e) = self.manager.unregister(hotkey) {
                log::warn!("releasing a shortcut: {e}");
            }
        }
        let mut problems = Vec::new();
        for (index, button) in buttons.iter().enumerate() {
            if button.hotkey.is_empty() {
                continue;
            }
            let result = button
                .hotkey
                .parse::<HotKey>()
                .map_err(|e| e.to_string())
                .and_then(|key| {
                    self.manager.register(key).map_err(|e| e.to_string())?;
                    Ok(key)
                });
            match result {
                Ok(key) => {
                    self.registered.insert(key.id(), (key, index));
                }
                Err(e) => problems.push(format!("Shortcut {}: {e}.", button.hotkey)),
            }
        }
        problems
    }

    /// Button indices pressed (`true`) or released (`false`) since the last call.
    #[must_use]
    pub fn poll(&self) -> Vec<(usize, bool)> {
        self.events
            .try_iter()
            .filter_map(|event| {
                let (_, index) = self.registered.get(&event.id())?;
                Some((*index, event.state() == HotKeyState::Pressed))
            })
            .collect()
    }
}
