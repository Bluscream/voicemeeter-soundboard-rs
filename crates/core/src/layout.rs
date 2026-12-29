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
    /// Buttons never get narrower than this; the page scrolls instead.
    pub min_width: f32,
    pub gap: f32,
    /// Shape of the buttons, from 0 (rectangle) to 1 (circle).
    pub rounding: f32,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self {
            per_page: None,
            min_width: 96.0,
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
    /// The rows do not fit the available height.
    pub scrolls: bool,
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

    /// Picks the column count that makes the buttons as large as possible in the given space.
    ///
    /// With pages, a full page is assumed so that the last page keeps the same button size.
    #[must_use]
    pub fn fit(&self, avail_width: f32, avail_height: f32, count: usize) -> GridFit {
        // Round buttons are as wide as they are high.
        let aspect = ASPECT + (1.0 - ASPECT) * self.rounding.clamp(0.0, 1.0).powi(2);
        let slots = self.per_page.unwrap_or(count).max(1);
        let cell = |space: f32, n: usize| (space - self.gap * (as_f32(n) - 1.0)) / as_f32(n);

        let mut best = (0.0_f32, 1);
        for columns in 1..=slots {
            let width = cell(avail_width, columns);
            if width < self.min_width {
                break;
            }
            let height = cell(avail_height, slots.div_ceil(columns));
            let size = width.min(height * aspect);
            if size > best.0 {
                best = (size, columns);
            }
        }
        let (size, columns) = best;
        if size >= self.min_width {
            let rows = slots.div_ceil(columns);
            return GridFit {
                columns,
                rows,
                width: cell(avail_width, columns).min(MAX_WIDTH),
                height: cell(avail_height, rows).min(MAX_WIDTH / aspect),
                scrolls: false,
            };
        }
        let mut columns = 1;
        while columns < slots && cell(avail_width, columns + 1) >= self.min_width {
            columns += 1;
        }
        let width = cell(avail_width, columns).clamp(1.0, MAX_WIDTH);
        GridFit {
            columns,
            rows: slots.div_ceil(columns),
            width,
            height: width / aspect,
            scrolls: true,
        }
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

    fn used(fit: &GridFit, gap: f32) -> (f32, f32) {
        (
            as_f32(fit.columns) * (fit.width + gap) - gap,
            as_f32(fit.rows) * (fit.height + gap) - gap,
        )
    }

    #[test]
    fn fits_the_window_at_any_size() {
        let spec = GridSpec::default();
        for (w, h) in [(1844.0, 1200.0), (900.0, 1000.0), (1200.0, 400.0)] {
            for count in [1, 3, 20, 80] {
                let fit = spec.fit(w, h, count);
                assert!(fit.columns * fit.rows >= count);
                let (uw, uh) = used(&fit, spec.gap);
                assert!(uw <= w + 0.1, "{w}x{h} {count}: {fit:?}");
                assert!(fit.scrolls || uh <= h + 0.1, "{w}x{h} {count}: {fit:?}");
                assert!(fit.width >= spec.min_width);
            }
        }
    }

    #[test]
    fn grows_with_the_window() {
        let spec = GridSpec::default();
        assert!(spec.fit(1800.0, 1200.0, 80).width > spec.fit(1200.0, 900.0, 80).width);
    }

    #[test]
    fn scrolls_instead_of_shrinking_too_far() {
        let fit = GridSpec::default().fit(500.0, 300.0, 153);
        assert!(fit.scrolls);
        assert_eq!(fit.columns, 4);
    }

    #[test]
    fn tiny_windows_do_not_break() {
        let fit = GridSpec::default().fit(10.0, 0.0, 5);
        assert_eq!(fit.columns, 1);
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
            spec.fit(1000.0, 800.0, 33),
            "the last page must keep the button size"
        );
    }
}
