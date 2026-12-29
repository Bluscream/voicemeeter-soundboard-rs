//! Drawing a single button in the `MacroButtons` style.

use eframe::egui::{
    Align, Align2, Color32, FontId, Mesh, Painter, Pos2, Shape, Stroke, Ui, pos2, remap_clamp,
    text::LayoutJob, vec2,
};
use macro_deck_core::{Button, ButtonColor};
use unicode_segmentation::UnicodeSegmentation;

use crate::curve::{self, Ring};
use crate::outline::Outline;

/// Upper and lower color of a button, sampled from `MacroButtons`.
fn shades(color: ButtonColor) -> (Color32, Color32) {
    let (top, bottom) = match color {
        ButtonColor::Sky => (0x0021_83af, 0x0000_6c9c),
        ButtonColor::Brown => (0x0050_2e1c, 0x0070_4738),
        ButtonColor::Olive => (0x005a_4d10, 0x007c_722c),
        ButtonColor::Green => (0x0023_4b23, 0x0041_7b48),
        ButtonColor::Teal => (0x0004_5164, 0x0012_819c),
        ButtonColor::Navy => (0x0014_345a, 0x001f_5895),
        ButtonColor::Purple => (0x0026_264d, 0x0034_398a),
        ButtonColor::Magenta => (0x0051_1b36, 0x007b_2f6a),
    };
    (rgb(top), rgb(bottom))
}

fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// The lower shade, for color pickers.
#[must_use]
pub fn fill(color: ButtonColor) -> Color32 {
    shades(color).1
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Look {
    pub(crate) hovered: bool,
    /// Held down or switched on.
    pub(crate) lit: bool,
    /// Glow of a button whose sound plays, from 0 to 1.
    pub(crate) pulse: f32,
    pub(crate) focused: bool,
}

/// Rounding from which the text bends and the emoji moves to the middle.
const ROUND_FACE: f32 = 0.5;

/// Draws the button and returns whether its text had to be cut.
pub(crate) fn button(
    ui: &Ui,
    outline: Outline,
    button: &Button,
    look: Look,
    rounding: f32,
) -> bool {
    let painter = ui.painter_at(outline.rect.expand(1.0));
    // Only the background moves. Text that follows it would need its letters in a new size for
    // every frame, and egui keeps them all in memory.
    let moved = if look.lit {
        outline.shrink(1.5)
    } else {
        outline.shrink(outline.rect.size().min_elem() * 0.03 * look.pulse)
    };
    background(&painter, moved, button.color, look);
    if rounding < ROUND_FACE {
        straight_face(&painter, outline, button)
    } else {
        let bend = ((rounding - ROUND_FACE) / (1.0 - ROUND_FACE)).min(1.0);
        round_face(&painter, outline, button, bend)
    }
}

/// Everything starts in the upper left corner, as in `MacroButtons`.
fn straight_face(painter: &Painter, outline: Outline, button: &Button) -> bool {
    let height = outline.rect.height();
    // 0.29 of the radius is how far a rounded corner reaches into the button.
    let pad = (height * 0.07).clamp(3.0, 12.0) + outline.radius * 0.29;
    let inner = outline.rect.shrink(pad);
    let mut cut = false;
    let mut top = inner.top();

    if !button.name.is_empty() {
        let size = whole((height * 0.25).clamp(13.0_f32.min(height * 0.3), 48.0));
        let galley = painter.layout_job(limited(&button.name, size, inner.width(), 1));
        cut |= galley.elided;
        let used = galley.size().y;
        painter.galley(pos2(inner.left(), top), galley, Color32::WHITE);
        top += used;
    }

    let size = text_size(height);
    let hotkey_space = if button.hotkey.is_empty() { 0.0 } else { size };
    let room = inner.bottom() - hotkey_space - top;
    let fitted = |size: f32| {
        // Line height is about 1.3 times the font size; always draw at least one line.
        let lines = (1..=6_u8)
            .take_while(|&n| n == 1 || f32::from(n) * size * 1.3 <= room)
            .count();
        painter.layout_job(limited(&button.subname, size, inner.width(), lines))
    };
    // A slightly smaller font beats cutting the text.
    let mut galley = fitted(size);
    for scale in [0.88, 0.76] {
        if !galley.elided {
            break;
        }
        galley = fitted(whole(size * scale));
    }
    cut |= galley.elided;
    painter.galley(pos2(inner.left(), top), galley, Color32::WHITE);
    hotkey(
        painter,
        inner.right_bottom(),
        Align2::RIGHT_BOTTOM,
        button,
        size,
    );
    cut
}

/// The emoji or name in the middle, the second line of text around it.
fn round_face(painter: &Painter, outline: Outline, button: &Button, bend: f32) -> bool {
    let center = outline.rect.center();
    let half = outline.rect.size().min_elem() / 2.0;
    let size = text_size(half * 2.0);
    let radius = half - size * 0.95;
    // A straight line may use the width of the shape, a curved one 155 degrees of the circle.
    let straight = 2.0 * outline.half_width_at(center.y - radius) - size;
    let ring = Ring {
        center,
        radius,
        bend,
        length: straight + (radius * 2.7 - straight) * bend,
    };
    let mut cut = curve::text(painter, ring, &button.subname, size);

    let room = ring.radius - size * 0.6;
    let is_icon = button.name.graphemes(true).nth(1).is_none();
    let (name_size, rows) = if is_icon {
        (room * 0.95, 1)
    } else {
        ((room * 0.5).clamp(11.0_f32.min(room * 0.8), 40.0), 2)
    };
    let mut job = limited(&button.name, whole(name_size), room * 1.9, rows);
    job.halign = Align::Center;
    let name = painter.layout_job(job);
    cut |= name.elided;
    let below = center.y + ring.radius * 0.62;
    let top = pos2(center.x, center.y - name.size().y / 2.0);
    painter.galley(top, name, Color32::WHITE);
    hotkey(
        painter,
        pos2(center.x, below),
        Align2::CENTER_CENTER,
        button,
        size * 0.85,
    );
    cut
}

/// Rounds a font size. Without this, resizing the window would fill the memory with the same
/// letters in countless sizes.
pub(crate) fn whole(size: f32) -> f32 {
    size.round().max(1.0)
}

fn text_size(height: f32) -> f32 {
    // A larger share on small buttons keeps the text readable.
    whole((height * 0.13).clamp(11.0_f32.min(height * 0.2), 22.0))
}

fn hotkey(painter: &Painter, pos: Pos2, anchor: Align2, button: &Button, size: f32) {
    if !button.hotkey.is_empty() {
        painter.text(
            pos,
            anchor,
            &button.hotkey,
            FontId::proportional(whole(size * 0.85)),
            Color32::from_white_alpha(150),
        );
    }
}

fn limited(text: &str, size: f32, width: f32, rows: usize) -> LayoutJob {
    let mut job = LayoutJob::simple(
        text.to_owned(),
        FontId::proportional(size),
        Color32::WHITE,
        width,
    );
    job.wrap.max_rows = rows;
    job
}

fn background(painter: &Painter, outline: Outline, color: ButtonColor, look: Look) {
    let (mut top, mut bottom) = shades(color);
    let brighten = if look.lit {
        0.35
    } else if look.hovered {
        0.12
    } else {
        0.0
    };
    let brighten = f32::max(brighten, look.pulse * 0.45);
    if brighten > 0.0 {
        top = top.lerp_to_gamma(Color32::WHITE, brighten);
        bottom = bottom.lerp_to_gamma(Color32::WHITE, brighten);
    }

    // The lower part is lighter, with a short blend in between. Drawn as slices of the outline,
    // because egui's rounded rectangles have a single color.
    let rect = outline.rect;
    let blend = (
        rect.top() + rect.height() * 0.55,
        rect.top() + rect.height() * 0.75,
    );
    let mut mesh = Mesh::default();
    for (index, (left, right)) in (0_u32..).zip(outline.slices(&[blend.0, blend.1])) {
        let shade = top.lerp_to_gamma(bottom, remap_clamp(left.y, blend.0..=blend.1, 0.0..=1.0));
        mesh.colored_vertex(left, shade);
        mesh.colored_vertex(right, shade);
        if index > 0 {
            let first = index * 2 - 2;
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 2, first + 3);
        }
    }
    painter.add(Shape::mesh(mesh));

    // Also smooths the jagged edge of the mesh.
    let edge = bottom.lerp_to_gamma(
        Color32::WHITE,
        if look.focused {
            0.9
        } else {
            0.25 + 0.7 * look.pulse
        },
    );
    painter.add(Shape::closed_line(
        outline.shrink(0.5).points(),
        Stroke::new(1.0 + 1.5 * look.pulse, edge),
    ));
    let shine = rect.shrink2(vec2(outline.radius, 1.5));
    painter.hline(
        shine.x_range(),
        shine.top(),
        Stroke::new(1.0, Color32::from_white_alpha(40)),
    );
}
