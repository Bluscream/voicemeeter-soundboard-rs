//! Text that bends along the edge of a round button.

use std::sync::Arc;

use eframe::egui::{Align2, Color32, FontId, Galley, Painter, Pos2, epaint::TextShape, vec2};
use unicode_segmentation::UnicodeSegmentation;

use crate::paint::whole;

const ELLIPSIS: &str = "…";

/// Where the text goes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ring {
    pub(crate) center: Pos2,
    /// Distance from the center to the middle of the letters.
    pub(crate) radius: f32,
    /// 0 for straight lines above and below the center, 1 for lines that follow the circle.
    pub(crate) bend: f32,
    /// Longest line that fits.
    pub(crate) length: f32,
}

/// A character with its accents or emoji modifiers, laid out by itself.
struct Letter {
    galley: Arc<Galley>,
    width: f32,
    space: bool,
}

/// Draws `text` over the top of the ring and, when it is long, continues along the bottom.
/// Returns whether the text had to be cut.
pub(crate) fn text(painter: &Painter, ring: Ring, text: &str, size: f32) -> bool {
    let max = ring.length;
    let mut letters = Vec::new();
    // A slightly smaller font beats cutting the text.
    for scale in [1.0, 0.88, 0.76] {
        letters = lay_out(painter, text.trim(), whole(size * scale));
        let widths = measure(&letters);
        if let Some(split) = split(&widths, max) {
            line(painter, ring, &letters[..split], true);
            line(painter, ring, trim_start(&letters[split..]), false);
            return false;
        }
    }

    let dots = lay_out(painter, ELLIPSIS, whole(size * 0.76));
    let top = last_space_within(&measure(&letters), max);
    let (first, rest) = letters.split_at(top);
    let rest = trim_start(rest);
    let mut room = max - length(&dots);
    let kept = rest
        .iter()
        .take_while(|l| {
            room -= l.width;
            room >= 0.0
        })
        .count();
    let mut second: Vec<Letter> = rest.iter().take(kept).map(Letter::share).collect();
    second.extend(dots);
    // A single long word has no place to continue, so it is cut on the top line.
    if top == 0 {
        line(painter, ring, &second, true);
    } else {
        line(painter, ring, first, true);
        line(painter, ring, &second, false);
    }
    true
}

impl Letter {
    fn share(&self) -> Self {
        Self {
            galley: Arc::clone(&self.galley),
            ..*self
        }
    }
}

fn lay_out(painter: &Painter, text: &str, size: f32) -> Vec<Letter> {
    text.graphemes(true)
        .map(|cluster| {
            let galley = painter.layout_no_wrap(
                cluster.to_owned(),
                FontId::proportional(size),
                Color32::WHITE,
            );
            let space = cluster.chars().all(char::is_whitespace);
            Letter {
                width: if space { size * 0.28 } else { galley.size().x },
                galley,
                space,
            }
        })
        .collect()
}

fn length(letters: &[Letter]) -> f32 {
    letters.iter().map(|l| l.width).sum()
}

fn trim_start(letters: &[Letter]) -> &[Letter] {
    let spaces = letters.iter().take_while(|l| l.space).count();
    &letters[spaces..]
}

/// Width of each letter, and whether it is a space.
fn measure(letters: &[Letter]) -> Vec<(f32, bool)> {
    letters.iter().map(|l| (l.width, l.space)).collect()
}

/// Number of letters for the first line: all of them if they fit, otherwise the most even
/// split at a space. `None` when two lines are not enough.
fn split(letters: &[(f32, bool)], max: f32) -> Option<usize> {
    let total: f32 = letters.iter().map(|l| l.0).sum();
    if total <= max {
        return Some(letters.len());
    }
    let mut before = 0.0;
    let mut best: Option<(f32, usize)> = None;
    for (index, (width, space)) in letters.iter().enumerate() {
        if *space {
            let longer = f32::max(before, total - before - width);
            if longer <= max && best.is_none_or(|(length, _)| longer < length) {
                best = Some((longer, index));
            }
        }
        before += width;
    }
    best.map(|(_, index)| index)
}

/// Index of the last space before `max`, or 0 when the first word is already too long.
fn last_space_within(letters: &[(f32, bool)], max: f32) -> usize {
    let mut before = 0.0;
    let mut last = 0;
    for (index, (width, space)) in letters.iter().enumerate() {
        if before > max {
            break;
        }
        if *space {
            last = index;
        }
        before += width;
    }
    last
}

fn line(painter: &Painter, ring: Ring, letters: &[Letter], top: bool) {
    // The bottom line bends the other way, so that it also reads from left to right.
    let side = if top { -1.0 } else { 1.0 };
    let bend = ring.bend.max(0.01) / ring.radius;
    let mut along = -length(letters) / 2.0;
    for letter in letters {
        let angle = (along + letter.width / 2.0) * bend;
        along += letter.width;
        if letter.space {
            continue;
        }
        let middle = ring.center
            + vec2(
                angle.sin() / bend,
                side * (ring.radius - (1.0 - angle.cos()) / bend),
            );
        let corner = middle - letter.galley.size() / 2.0;
        painter.add(
            TextShape::new(corner, Arc::clone(&letter.galley), Color32::WHITE)
                .with_angle_and_anchor(-side * angle, Align2::CENTER_CENTER),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(text: &str) -> Vec<(f32, bool)> {
        text.chars().map(|c| (1.0, c == ' ')).collect()
    }

    #[test]
    fn short_text_stays_on_one_line() {
        assert_eq!(split(&widths("Vine Boom"), 9.0), Some(9));
    }

    #[test]
    fn long_text_is_split_evenly() {
        assert_eq!(split(&widths("aa bb cc dd"), 6.0), Some(5));
    }

    #[test]
    fn text_that_cannot_fit_is_reported() {
        assert_eq!(split(&widths("Arbeitszeitbetrug"), 9.0), None);
        assert_eq!(split(&widths("aaaa bbbb cccc dddd"), 5.0), None);
        assert_eq!(last_space_within(&widths("aaaa bbbb cccc"), 9.0), 9);
        assert_eq!(last_space_within(&widths("aaaaaaaaaaaa b"), 9.0), 0);
    }
}
