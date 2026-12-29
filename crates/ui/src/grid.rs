//! The button grid: always fits the window, optionally in pages, and reports presses.

use std::collections::HashSet;
use std::f64::consts::TAU;
use std::time::Duration;

use eframe::egui::{self, Id, Key, Rect, Role, Sense, Ui, WidgetInfo, vec2};
use macro_deck_core::{Button, ButtonKind, GridSpec};

use crate::outline::Outline;
use crate::paint::{self, Look};

const PAGER_HEIGHT: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridEvent {
    On(usize),
    Off(usize),
    /// Right-clicked.
    Secondary(usize),
    /// Clicked with the middle button.
    Middle(usize),
}

#[derive(Debug, Default)]
pub struct GridState {
    page: usize,
    /// The button held down with the mouse.
    held: Option<usize>,
    /// Buttons that are held or switched on, whatever caused it.
    lit: HashSet<usize>,
    /// Scripts of the buttons that pulse. Not indices, which change with search and tabs.
    pub(crate) pulsing: HashSet<String>,
}

impl GridState {
    /// Forgets pressed buttons, for when the button list changes.
    pub fn clear_pressed(&mut self) {
        self.held = None;
        self.lit.clear();
    }

    /// Also returns to the first page, for when a different list is shown.
    pub fn reset(&mut self) {
        self.clear_pressed();
        self.page = 0;
    }

    /// Presses a button, from the mouse or a shortcut.
    pub fn press(&mut self, index: usize, kind: ButtonKind) -> GridEvent {
        if kind == ButtonKind::Toggle && self.lit.remove(&index) {
            return GridEvent::Off(index);
        }
        self.lit.insert(index);
        GridEvent::On(index)
    }

    /// Releases a button; a toggle button stays as it is.
    pub fn release(&mut self, index: usize, kind: ButtonKind) -> Option<GridEvent> {
        (kind == ButtonKind::Push && self.lit.remove(&index)).then_some(GridEvent::Off(index))
    }

    /// Shows the grid in all of the remaining space.
    pub fn show(&mut self, ui: &mut Ui, spec: &GridSpec, buttons: &[Button]) -> Vec<GridEvent> {
        let mut events = Vec::new();
        let pages = spec.pages(buttons.len());
        self.page = self.page.min(pages - 1);
        let mut space = ui.available_size();
        if pages > 1 {
            space.y -= PAGER_HEIGHT;
        }
        let range = spec.page_range(self.page, buttons.len());
        let fit = spec.fit(space.x, space.y, buttons.len());
        let (_, area) = ui.allocate_space(space);
        let step = vec2(fit.width + fit.gap, fit.height + fit.gap);
        let mut corner = area.min;
        for (place, index) in range.enumerate() {
            if place > 0 {
                corner.x += step.x;
                if place % fit.columns == 0 {
                    corner = egui::pos2(area.left(), corner.y + step.y);
                }
            }
            let cell = Rect::from_min_size(corner, vec2(fit.width, fit.height));
            self.button(
                ui,
                (cell, spec.rounding),
                index,
                &buttons[index],
                &mut events,
            );
        }

        // Checked here rather than per button: the held one may be gone after a change.
        if let Some(index) = self.held
            && !ui.input(|i| i.pointer.primary_down())
        {
            self.held = None;
            if let Some(button) = buttons.get(index) {
                events.extend(self.release(index, button.kind));
            }
        }
        if pages > 1 {
            self.pager(ui, pages);
        }
        events
    }

    fn button(
        &mut self,
        ui: &mut Ui,
        (rect, rounding): (Rect, f32),
        index: usize,
        button: &Button,
        events: &mut Vec<GridEvent>,
    ) {
        let response = ui.interact(rect, Id::unique(("deck-button", index)), Sense::click());
        let outline = Outline::new(rect, rounding);
        // Outside a round shape, a press in the corner of the cell must do nothing.
        let over = response.contains_pointer()
            && ui
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|pos| outline.contains(pos));
        let (pressed, released) =
            ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released()));

        if pressed && over {
            self.held = Some(index);
            events.push(self.press(index, button.kind));
        } else if response.clicked() && !released {
            // Keyboard or screen reader.
            events.push(self.press(index, button.kind));
            events.extend(self.release(index, button.kind));
        }
        if response.secondary_clicked() && over {
            events.push(GridEvent::Secondary(index));
        }
        if response.middle_clicked() && over {
            events.push(GridEvent::Middle(index));
        }

        let pulse = if self.pulsing.contains(&button.on) {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            pulse_at(ui.input(|i| i.time))
        } else {
            0.0
        };
        let look = Look {
            pulse,
            hovered: response.hovered() && over,
            lit: self.lit.contains(&index),
            focused: response.has_focus(),
        };
        let cut = paint::button(ui, outline, button, look, rounding);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), button.label()));
        if cut {
            response.on_hover_text(button.label());
        }
    }

    fn pager(&mut self, ui: &mut Ui, pages: usize) {
        // Not while typing in a search box or script.
        if !ui.ctx().egui_wants_keyboard_input() {
            let (back, forward) =
                ui.input(|i| (i.key_pressed(Key::PageUp), i.key_pressed(Key::PageDown)));
            if back {
                self.page = self.page.saturating_sub(1);
            }
            if forward {
                self.page = (self.page + 1).min(pages - 1);
            }
        }
        ui.horizontal(|ui| {
            let back = egui::Button::new("◀ Previous");
            if ui.add_enabled(self.page > 0, back).clicked() {
                self.page -= 1;
            }
            ui.label(format!("Page {} of {pages}", self.page + 1));
            let next = egui::Button::new("Next ▶");
            if ui.add_enabled(self.page + 1 < pages, next).clicked() {
                self.page += 1;
            }
        });
    }
}

/// Brightness of a pulsing button at `time` in seconds, from 0 to 1.
#[allow(clippy::cast_possible_truncation)] // A value from 0 to 1 needs no more precision.
fn pulse_at(time: f64) -> f32 {
    (0.5 - 0.5 * (time * 1.2 * TAU).cos()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_buttons_release_and_toggles_stay() {
        let mut grid = GridState::default();
        assert_eq!(grid.press(0, ButtonKind::Push), GridEvent::On(0));
        assert_eq!(grid.release(0, ButtonKind::Push), Some(GridEvent::Off(0)));
        assert_eq!(grid.release(0, ButtonKind::Push), None);

        assert_eq!(grid.press(1, ButtonKind::Toggle), GridEvent::On(1));
        assert_eq!(grid.release(1, ButtonKind::Toggle), None);
        assert_eq!(grid.press(1, ButtonKind::Toggle), GridEvent::Off(1));
    }

    /// Moves the pointer to `pos` and clicks there, over several frames as a person would.
    fn click(grid: &mut GridState, pos: egui::Pos2, button: egui::PointerButton) -> Vec<GridEvent> {
        let ctx = egui::Context::default();
        let spec = GridSpec {
            rounding: 1.0,
            ..GridSpec::default()
        };
        let buttons = [Button {
            on: "x=1".into(),
            ..Button::default()
        }];
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let frames = [
            vec![],
            vec![egui::Event::PointerMoved(pos)],
            vec![press(true)],
            vec![press(false)],
            vec![],
        ];
        let mut events = Vec::new();
        for frame in frames {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(200.0, 200.0))),
                events: frame,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| events.extend(grid.show(ui, &spec, &buttons)));
            // Nothing is drawn, and egui insists on this being said.
            output.textures_delta.clear();
        }
        events
    }

    #[test]
    fn clicks_reach_round_buttons_but_not_their_corners() {
        let center = egui::pos2(100.0, 100.0);
        let corner = egui::pos2(12.0, 12.0);
        let mut grid = GridState::default();
        assert_eq!(
            click(&mut grid, center, egui::PointerButton::Secondary),
            [GridEvent::Secondary(0)]
        );
        assert_eq!(
            click(&mut grid, center, egui::PointerButton::Middle),
            [GridEvent::Middle(0)]
        );
        assert_eq!(
            click(&mut grid, center, egui::PointerButton::Primary),
            [GridEvent::On(0), GridEvent::Off(0)]
        );
        // The same while the button pulses, which is how a click ends a loop.
        grid.pulsing.insert("x=1".into());
        assert_eq!(
            click(&mut grid, center, egui::PointerButton::Primary),
            [GridEvent::On(0), GridEvent::Off(0)]
        );
        for button in [
            egui::PointerButton::Primary,
            egui::PointerButton::Secondary,
            egui::PointerButton::Middle,
        ] {
            assert_eq!(click(&mut grid, corner, button), []);
        }
    }

    #[test]
    fn the_pulse_goes_up_and_down() {
        assert!(pulse_at(0.0) < 0.01);
        assert!(pulse_at(0.5 / 1.2) > 0.99);
        assert!(pulse_at(1.0 / 1.2) < 0.01);
    }
}
