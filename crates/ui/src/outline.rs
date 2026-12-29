//! The outline of a button, from a plain rectangle to a circle.

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{Pos2, Rect, Vec2, pos2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub(crate) rect: Rect,
    pub(crate) radius: f32,
}

impl Outline {
    /// The shape for a grid cell. `rounding` is 0 for a rectangle that fills the cell and 1 for
    /// a circle in its center.
    pub(crate) fn new(cell: Rect, rounding: f32) -> Self {
        let rounding = rounding.clamp(0.0, 1.0);
        let short = cell.size().min_elem();
        // Squared, so that slightly rounded buttons still fill their cell.
        let size = cell.size() + (Vec2::splat(short) - cell.size()) * rounding * rounding;
        Self {
            rect: Rect::from_center_size(cell.center(), size),
            radius: rounding * short / 2.0,
        }
    }

    pub(crate) fn shrink(self, by: f32) -> Self {
        Self {
            rect: self.rect.shrink(by),
            radius: (self.radius - by).max(0.0),
        }
    }

    pub(crate) fn contains(&self, pos: Pos2) -> bool {
        self.rect.contains(pos) && (pos.x - self.rect.center().x).abs() <= self.half_width_at(pos.y)
    }

    /// Half the width of the shape at height `y`.
    pub(crate) fn half_width_at(&self, y: f32) -> f32 {
        let edge = (y - self.rect.top()).min(self.rect.bottom() - y);
        let into_corner = (self.radius - edge).clamp(0.0, self.radius);
        let cut = self.radius - (self.radius * self.radius - into_corner * into_corner).sqrt();
        self.rect.width() / 2.0 - cut
    }

    /// The outline as a clockwise polygon without repeated points, which would make its border
    /// spike.
    pub(crate) fn points(&self) -> Vec<Pos2> {
        let straight = self.rect.shrink(self.radius);
        let corners = [
            (straight.left_top(), 2.0),
            (straight.right_top(), 3.0),
            (straight.right_bottom(), 0.0),
            (straight.left_bottom(), 1.0),
        ];
        let steps = self.steps();
        let mut points: Vec<Pos2> = corners
            .into_iter()
            .flat_map(|(center, quarter)| {
                (0..=steps).map(move |i| {
                    let angle = (quarter + f32::from(i) / f32::from(steps)) * FRAC_PI_2;
                    center + Vec2::angled(angle) * self.radius
                })
            })
            .collect();
        points.dedup_by(|a, b| a.distance(*b) < 0.01);
        if points
            .first()
            .zip(points.last())
            .is_some_and(|(a, b)| a.distance(*b) < 0.01)
        {
            points.pop();
        }
        points
    }

    /// Segments per corner, more for larger ones.
    fn steps(&self) -> u8 {
        match self.radius {
            r if r < 0.5 => 1,
            r if r < 12.0 => 5,
            r if r < 40.0 => 10,
            _ => 18,
        }
    }

    /// The left and right edge at every height where the polygon has a corner, and at `extra`
    /// heights, from top to bottom.
    pub(crate) fn slices(&self, extra: &[f32]) -> Vec<(Pos2, Pos2)> {
        let mut heights: Vec<f32> = self.points().iter().map(|p| p.y).collect();
        heights.extend_from_slice(extra);
        heights.sort_by(f32::total_cmp);
        heights.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let x = self.rect.center().x;
        heights
            .into_iter()
            .map(|y| {
                let half = self.half_width_at(y);
                (pos2(x - half, y), pos2(x + half, y))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: Rect = Rect {
        min: Pos2 { x: 10.0, y: 20.0 },
        max: Pos2 { x: 130.0, y: 120.0 },
    };

    #[test]
    fn no_rounding_fills_the_cell() {
        let shape = Outline::new(CELL, 0.0);
        assert_eq!(shape.rect, CELL);
        assert!(shape.contains(pos2(10.5, 20.5)));
    }

    #[test]
    fn full_rounding_is_a_circle() {
        let shape = Outline::new(CELL, 1.0);
        for p in shape.points() {
            assert!((p.distance(CELL.center()) - 50.0).abs() < 0.01, "{p:?}");
        }
        assert!(shape.contains(CELL.center()));
        assert!(!shape.contains(shape.rect.left_top() + Vec2::splat(5.0)));
        assert!(!shape.contains(pos2(11.0, 70.0)), "beside the circle");
    }

    #[test]
    fn the_outline_has_no_repeated_points() {
        // Regression: they drew slivers beside round buttons.
        for rounding in [0.0, 0.5, 1.0] {
            let points = Outline::new(CELL, rounding).points();
            let next = points.iter().cycle().skip(1);
            assert!(points.iter().zip(next).all(|(a, b)| a.distance(*b) > 0.1));
        }
    }

    #[test]
    fn slices_stay_on_the_outline() {
        for rounding in [0.0, 0.1, 0.6, 1.0] {
            let shape = Outline::new(CELL, rounding);
            for (left, right) in shape.slices(&[60.0]) {
                assert!(left.x.is_finite() && left.x <= right.x + 0.01);
            }
        }
    }

    #[test]
    fn settings_out_of_range_are_harmless() {
        assert_eq!(Outline::new(CELL, 7.0), Outline::new(CELL, 1.0));
        assert_eq!(Outline::new(CELL, -1.0), Outline::new(CELL, 0.0));
    }
}
