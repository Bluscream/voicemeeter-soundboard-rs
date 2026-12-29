//! The button grid: scales with the window, pages or scrolls, and reports presses.

use std::collections::HashSet;

use eframe::egui::{self, Id, Key, Role, ScrollArea, Sense, Ui, WidgetInfo, vec2};
use macro_deck_core::{Button, ButtonKind, GridFit, GridSpec};

use crate::outline::Outline;
use crate::paint::{self, Look};

const PAGER_HEIGHT: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridEvent {
    On(usize),
    Off(usize),
    /// Right-clicked.
    Secondary(usize),
}

#[derive(Debug, Default)]
pub struct GridState {
    page: usize,
    /// The button held down with the mouse.
    held: Option<usize>,
    /// Buttons that are held or switched on, whatever caused it.
    lit: HashSet<usize>,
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
        let mut fit = spec.fit(space.x, space.y, buttons.len());

        ui.spacing_mut().item_spacing = vec2(spec.gap, spec.gap);
        if fit.scrolls {
            let bar = ui.spacing().scroll.allocated_width();
            fit = spec.fit(space.x - bar, space.y, buttons.len());
            ScrollArea::vertical()
                .id_salt(("deck-grid", self.page))
                .auto_shrink(false)
                .max_height(space.y)
                .show_rows(
                    ui,
                    fit.height,
                    range.len().div_ceil(fit.columns),
                    |ui, rows| {
                        self.rows(ui, (&fit, spec.rounding), rows, range, buttons, &mut events);
                    },
                );
        } else {
            ui.allocate_ui(space, |ui| {
                ui.set_min_size(space);
                let rows = 0..range.len().div_ceil(fit.columns);
                self.rows(ui, (&fit, spec.rounding), rows, range, buttons, &mut events);
            });
        }

        // Checked here rather than per button: the held one may have scrolled out of view.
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

    fn rows(
        &mut self,
        ui: &mut Ui,
        (fit, rounding): (&GridFit, f32),
        rows: std::ops::Range<usize>,
        range: std::ops::Range<usize>,
        buttons: &[Button],
        events: &mut Vec<GridEvent>,
    ) {
        for row in rows {
            let start = range.start + row * fit.columns;
            let end = (start + fit.columns).min(range.end);
            ui.horizontal(|ui| {
                for (index, button) in buttons.iter().enumerate().take(end).skip(start) {
                    self.button(ui, (fit, rounding), index, button, events);
                }
            });
        }
    }

    fn button(
        &mut self,
        ui: &mut Ui,
        (fit, rounding): (&GridFit, f32),
        index: usize,
        button: &Button,
        events: &mut Vec<GridEvent>,
    ) {
        let (_, rect) = ui.allocate_space(vec2(fit.width, fit.height));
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

        let look = Look {
            hovered: response.hovered() && over,
            lit: self.lit.contains(&index),
            focused: response.has_focus(),
        };
        let cut = paint::button(ui, outline, button, look, rounding);
        let label = || {
            format!("{} {}", button.subname, button.name)
                .trim()
                .to_owned()
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label()));
        if cut {
            response.on_hover_text(label());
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
}
