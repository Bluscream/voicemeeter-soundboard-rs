//! Drawing a single button in the `MacroButtons` style.

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Mesh, Painter, Rect, Shape, Stroke, StrokeKind, Ui,
    pos2, text::LayoutJob, vec2,
};
use macro_deck_core::{Button, ButtonColor};

const RADIUS: u8 = 5;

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
    pub(crate) focused: bool,
}

/// Draws the button and returns whether its text had to be cut.
pub(crate) fn button(ui: &Ui, rect: Rect, button: &Button, look: Look) -> bool {
    let painter = ui.painter_at(rect.expand(1.0));
    let rect = if look.lit { rect.shrink(1.5) } else { rect };
    background(&painter, rect, button.color, look);

    let height = rect.height();
    let pad = (height * 0.07).clamp(4.0, 12.0);
    let inner = rect.shrink(pad);
    let mut cut = false;
    let mut top = inner.top();

    if !button.name.is_empty() {
        let size = (height * 0.25).clamp(13.0, 48.0);
        let galley = ui
            .ctx()
            .fonts_mut(|f| f.layout_job(limited(&button.name, size, inner.width(), 1)));
        cut |= galley.elided;
        let used = galley.size().y;
        painter.galley(pos2(inner.left(), top), galley, Color32::WHITE);
        top += used;
    }

    let size = (height * 0.13).clamp(11.0, 22.0);
    let hotkey_space = if button.hotkey.is_empty() { 0.0 } else { size };
    let room = inner.bottom() - hotkey_space - top;
    // Line height is about 1.3 times the font size; always draw at least one line.
    let lines = (1..=6_u8)
        .take_while(|&n| n == 1 || f32::from(n) * size * 1.3 <= room)
        .count();
    let galley = ui
        .ctx()
        .fonts_mut(|f| f.layout_job(limited(&button.subname, size, inner.width(), lines)));
    cut |= galley.elided;
    painter.galley(pos2(inner.left(), top), galley, Color32::WHITE);

    if !button.hotkey.is_empty() {
        painter.text(
            inner.right_bottom(),
            Align2::RIGHT_BOTTOM,
            &button.hotkey,
            FontId::proportional(size * 0.85),
            Color32::from_white_alpha(150),
        );
    }
    cut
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

fn background(painter: &Painter, rect: Rect, color: ButtonColor, look: Look) {
    let (mut top, mut bottom) = shades(color);
    let brighten = if look.lit {
        0.35
    } else if look.hovered {
        0.12
    } else {
        0.0
    };
    if brighten > 0.0 {
        top = top.lerp_to_gamma(Color32::WHITE, brighten);
        bottom = bottom.lerp_to_gamma(Color32::WHITE, brighten);
    }
    painter.rect_filled(rect, CornerRadius::same(RADIUS), top);

    // The lower part is lighter, with a short blend in between.
    let blend_top = rect.top() + rect.height() * 0.55;
    let blend_bottom = rect.top() + rect.height() * 0.75;
    painter.rect_filled(
        Rect::from_min_max(pos2(rect.left(), blend_bottom), rect.max),
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: RADIUS,
            se: RADIUS,
        },
        bottom,
    );
    let mut mesh = Mesh::default();
    mesh.colored_vertex(pos2(rect.left(), blend_top), top);
    mesh.colored_vertex(pos2(rect.right(), blend_top), top);
    mesh.colored_vertex(pos2(rect.left(), blend_bottom), bottom);
    mesh.colored_vertex(pos2(rect.right(), blend_bottom), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(Shape::mesh(mesh));

    let edge = bottom.lerp_to_gamma(Color32::WHITE, if look.focused { 0.9 } else { 0.25 });
    painter.rect_stroke(
        rect,
        CornerRadius::same(RADIUS),
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let shine = rect.shrink2(vec2(f32::from(RADIUS), 1.5));
    painter.hline(
        shine.x_range(),
        shine.top(),
        Stroke::new(1.0, Color32::from_white_alpha(40)),
    );
}
