//! Grid geometry: how many columns and how large the buttons are for a given space.

use serde::{Deserialize, Serialize};

/// Width divided by height of a `MacroButtons` button.
const ASPECT: f32 = 1.18;
const MAX_WIDTH: f32 = 280.0;

/// User-facing layout choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridSpec {
    /// Buttons per page; `None` puts everything on one page.
    pub per_page: Option<usize>,
    /// Space between buttons; reduced when the window has no room for it.
    pub gap: f32,
    /// Shape of the buttons, from 0 (rectangle) to 1 (circle).
    pub rounding: f32,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self {
            per_page: None,
            gap: 8.0,
            rounding: 0.1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridFit {
    pub columns: usize,
    pub rows: usize,
    pub width: f32,
    pub height: f32,
    /// Space between the buttons.
    pub gap: f32,
}

impl GridSpec {
    /// Number of pages for `count` buttons, at least one.
    #[must_use]
    pub fn pages(&self, count: usize) -> usize {
        self.per_page.map_or(1, |n| count.div_ceil(n.max(1)).max(1))
    }

    /// The button indices on `page`.
    #[must_use]
    pub fn page_range(&self, page: usize, count: usize) -> std::ops::Range<usize> {
        match self.per_page {
            None => 0..count,
            Some(n) => {
                let start = (page * n.max(1)).min(count);
                start..(start + n.max(1)).min(count)
            }
        }
    }

    /// Picks the column count that makes the buttons as large as possible while all of them fit
    /// the given space.
    ///
    /// With several pages, a full one is assumed so that the last page keeps the button size.
    #[must_use]
    pub fn fit(&self, avail_width: f32, avail_height: f32, count: usize) -> GridFit {
        // Round buttons are as wide as they are high.
        let aspect = ASPECT + (1.0 - ASPECT) * self.rounding.clamp(0.0, 1.0).powi(2);
        let slots = self.per_page.map_or(count, |n| n.min(count)).max(1);
        let (avail_width, avail_height) = (avail_width.max(1.0), avail_height.max(1.0));

        let mut best = (0.0_f32, None);
        for columns in 1..=slots {
            let rows = slots.div_ceil(columns);
            // Never more than a third of a button's share, or many buttons would vanish.
            let share = (avail_width / as_f32(columns)).min(avail_height / as_f32(rows));
            let gap = self.gap.clamp(0.0, share / 3.0);
            let width = (avail_width - gap * as_f32(columns - 1)) / as_f32(columns);
            let height = (avail_height - gap * as_f32(rows - 1)) / as_f32(rows);
            let size = width.min(height * aspect);
            if size > best.0 {
                let fit = GridFit {
                    columns,
                    rows,
                    width: width.min(MAX_WIDTH),
                    height: height.min(MAX_WIDTH / aspect),
                    gap,
                };
                best = (size, Some(fit));
            }
        }
        best.1.unwrap_or(GridFit {
            columns: 1,
            rows: slots,
            width: 1.0,
            height: 1.0,
            gap: 0.0,
        })
    }
}

/// Button counts are far below the 2^24 where `f32` stops being exact.
#[allow(clippy::cast_precision_loss)]
fn as_f32(n: usize) -> f32 {
    n as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_the_window_at_any_size() {
        // Regression: small windows used to scroll and cut the last row off.
        for gap in [0.0, 8.0, 40.0] {
            for rounding in [0.0, 1.0] {
                let spec = GridSpec {
                    gap,
                    rounding,
                    ..GridSpec::default()
                };
                for (w, h) in [
                    (1844.0, 1200.0),
                    (880.0, 795.0),
                    (1200.0, 90.0),
                    (300.0, 160.0),
                ] {
                    for count in [1, 3, 20, 80, 153, 500] {
                        let fit = spec.fit(w, h, count);
                        let used = |n: usize, size: f32| as_f32(n) * (size + fit.gap) - fit.gap;
                        assert!(fit.columns * fit.rows >= count);
                        assert!(used(fit.columns, fit.width) <= w + 0.1, "{w}x{h}: {fit:?}");
                        assert!(used(fit.rows, fit.height) <= h + 0.1, "{w}x{h}: {fit:?}");
                        assert!(fit.width > 1.0 && fit.height > 1.0, "{w}x{h}: {fit:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn grows_with_the_window() {
        let spec = GridSpec::default();
        assert!(spec.fit(1800.0, 1200.0, 80).width > spec.fit(1200.0, 900.0, 80).width);
    }

    #[test]
    fn tiny_windows_do_not_break() {
        let fit = GridSpec::default().fit(10.0, 0.0, 5);
        assert!(fit.columns * fit.rows >= 5);
        assert!(fit.width > 0.0 && fit.height > 0.0);
    }

    #[test]
    fn pages_cover_every_button_once() {
        let spec = GridSpec {
            per_page: Some(40),
            ..GridSpec::default()
        };
        assert_eq!(spec.pages(153), 4);
        assert_eq!(spec.pages(0), 1);
        let all: Vec<usize> = (0..4).flat_map(|p| spec.page_range(p, 153)).collect();
        assert_eq!(all, (0..153).collect::<Vec<_>>());
        assert_eq!(
            spec.fit(1000.0, 800.0, 153),
            spec.fit(1000.0, 800.0, 40),
            "the last page must keep the button size"
        );
        assert!(
            spec.fit(1000.0, 800.0, 3).width > spec.fit(1000.0, 800.0, 40).width,
            "few search results must not be tiny"
        );
    }
}
