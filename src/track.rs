//! Aids for placing a point with the mouse that do not depend on what is
//! drawn: grid snap, ortho and polar tracking. Each turns the point under
//! the mouse into a point with exact coordinates or an exact direction.

use crate::geom::{Point, sin_cos_deg};
use crate::snap::Mode;
use crate::view::grid_value;

/// How the point a click would give was arrived at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    /// It is the point under the mouse.
    Mouse,
    /// An object snap of this kind.
    Object(Mode),
    /// The nearest point of the snap grid.
    Grid,
    /// Ortho: level with or upright from the last point, in this direction
    /// (0, 90, 180 or 270 degrees).
    Ortho(f64),
    /// Polar tracking: on the guide from the last point at this angle.
    Polar(f64),
}

/// The point a click would give, and how it was arrived at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub point: Point,
    pub by: By,
}

/// A step as typed, such as 5, 2.5 or 0.1, kept as a whole number over a
/// power of ten so that its multiples are exact decimals: three steps of
/// 0.1 are 0.3, not 0.30000000000000004.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    units: f64,
    per: f64,
}

impl Step {
    /// `None` unless `size` is more than zero and a decimal of at most 9
    /// places.
    pub fn new(size: f64) -> Option<Step> {
        if !(size > 0.0 && size < 1e12) {
            return None;
        }
        (0..=9).map(|places| 10f64.powi(places)).find_map(|per| {
            let units = (size * per).round();
            (units / per == size).then_some(Step { units, per })
        })
    }

    /// A step of a whole number of units.
    pub const fn whole(units: u32) -> Step {
        Step { units: units as f64, per: 1.0 }
    }

    pub fn size(self) -> f64 {
        self.units / self.per
    }

    /// The `k`th multiple of the step.
    pub fn times(self, k: f64) -> f64 {
        k * self.units / self.per + 0.0
    }

    /// The multiple of the step nearest `v`.
    pub fn nearest(self, v: f64) -> f64 {
        self.times((v * self.per / self.units).round())
    }
}

/// The point of the snap grid nearest `p`. With no `step` set the grid is
/// the one shown: lines every `10^shown_exp` units.
pub fn grid_point(p: Point, step: Option<Step>, shown_exp: i32) -> Point {
    match step {
        Some(step) => Point::new(step.nearest(p.x), step.nearest(p.y)),
        None => {
            let size = grid_value(1, shown_exp);
            let line = |v: f64| grid_value((v / size).round().clamp(-9e18, 9e18) as i64, shown_exp) + 0.0;
            Point::new(line(p.x), line(p.y))
        }
    }
}

/// Ortho: the point level with `from` or upright from it, whichever way the
/// mouse is further off, and the direction that is (0, 90, 180 or 270
/// degrees). `placed` is the mouse position after any grid snap; it gives
/// the coordinate that stays free, while `from` gives the other exactly.
pub fn ortho(from: Point, mouse: Point, placed: Point) -> (Point, f64) {
    let (dx, dy) = (mouse.x - from.x, mouse.y - from.y);
    if dx.abs() >= dy.abs() {
        (Point::new(placed.x, from.y), if dx >= 0.0 { 0.0 } else { 180.0 })
    } else {
        (Point::new(from.x, placed.y), if dy >= 0.0 { 90.0 } else { 270.0 })
    }
}

/// The guide angle nearest the direction `deg` (0 up to 360): guides leave
/// at 0 degrees and every `step` after it, short of the full turn.
pub fn guide_angle(deg: f64, step: Step) -> f64 {
    let below = (deg / step.size()).floor();
    let (lo, hi) = (step.times(below), step.times(below + 1.0).min(360.0));
    let nearest = if deg - lo <= hi - deg { lo } else { hi };
    if nearest >= 360.0 { 0.0 } else { nearest }
}

/// Polar tracking: if the mouse is within `reach` of the guide from `from`
/// that is nearest its direction, the point on that guide level with the
/// mouse (the foot of the mouse on it) and the guide's angle in degrees.
pub fn polar(from: Point, mouse: Point, step: Step, reach: f64) -> Option<(Point, f64)> {
    let (dx, dy) = (mouse.x - from.x, mouse.y - from.y);
    if (dx == 0.0 && dy == 0.0) || !(dx.is_finite() && dy.is_finite()) {
        return None;
    }
    let guide = guide_angle(from.angle_to(mouse), step);
    let (sin, cos) = sin_cos_deg(guide);
    let along = dx * cos + dy * sin;
    let off = (dy * cos - dx * sin).abs();
    (along > 0.0 && off <= reach).then(|| (from.polar(along, guide), guide))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn step(size: f64) -> Step {
        Step::new(size).unwrap()
    }

    #[test]
    fn steps_are_decimals_and_their_multiples_exact() {
        assert_eq!(step(5.0).size(), 5.0);
        assert_eq!(step(2.5).size(), 2.5);
        assert_eq!(step(0.1).size(), 0.1);
        // 3 * 0.1 in floating point is 0.30000000000000004
        assert_eq!(step(0.1).times(3.0), 0.3);
        assert_eq!(step(0.1).nearest(0.32), 0.3);
        assert_eq!(step(0.1).nearest(-0.68), -0.7);
        assert_eq!(step(22.5).times(7.0), 157.5);
        assert_eq!(step(5.0).nearest(12.4), 10.0);
        assert_eq!(step(5.0).nearest(12.6), 15.0);
        assert_eq!(step(5.0).nearest(-2.4), 0.0);
        assert!(step(5.0).nearest(-2.4).is_sign_positive(), "no negative zero");
        assert_eq!(step(0.125).nearest(1.0), 1.0);
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY, 1.0 / 3.0, 1e-12, 1e13] {
            assert_eq!(Step::new(bad), None, "{bad}");
        }
    }

    #[test]
    fn grid_points_are_whole_steps_from_the_origin() {
        assert_eq!(grid_point(p(12.4, -7.6), Some(step(5.0)), 1), p(10.0, -10.0));
        assert_eq!(grid_point(p(12.6, -7.4), Some(step(5.0)), 1), p(15.0, -5.0));
        assert_eq!(grid_point(p(0.26, 0.34), Some(step(0.1)), 1), p(0.3, 0.3));
        // with no step set, the grid as shown: every 10, every 0.01
        assert_eq!(grid_point(p(12.4, -7.6), None, 1), p(10.0, -10.0));
        assert_eq!(grid_point(p(16.0, 4.9), None, 1), p(20.0, 0.0));
        assert_eq!(grid_point(p(0.026, 0.034), None, -2), p(0.03, 0.03));
        assert_eq!(grid_point(p(123.4, 987.6), None, 0), p(123.0, 988.0));
    }

    #[test]
    fn ortho_keeps_the_last_points_x_or_y_exactly() {
        let from = p(0.1 + 0.2, 1.0 / 3.0);
        // further across than up: level, to the right or the left
        assert_eq!(ortho(from, p(40.0, 9.0), p(40.0, 9.0)), (p(40.0, 1.0 / 3.0), 0.0));
        assert_eq!(ortho(from, p(-40.0, 9.0), p(-40.0, 9.0)), (p(-40.0, 1.0 / 3.0), 180.0));
        // further up than across: upright
        assert_eq!(ortho(from, p(9.0, 40.0), p(9.0, 40.0)), (p(0.1 + 0.2, 40.0), 90.0));
        assert_eq!(ortho(from, p(9.0, -40.0), p(9.0, -40.0)), (p(0.1 + 0.2, -40.0), 270.0));
        // on the diagonal: level
        assert_eq!(ortho(p(0.0, 0.0), p(5.0, 5.0), p(5.0, 5.0)).1, 0.0);
        // with the grid snapping too, the free coordinate is the grid's and the way is the mouse's
        assert_eq!(ortho(p(3.0, 3.0), p(17.0, 9.0), p(20.0, 10.0)), (p(20.0, 3.0), 0.0));
        assert_eq!(ortho(p(3.0, 3.0), p(4.0, 17.0), p(0.0, 20.0)), (p(3.0, 20.0), 90.0));
    }

    #[test]
    fn guide_angles_are_whole_steps_and_stop_short_of_the_full_turn() {
        assert_eq!(guide_angle(44.0, step(15.0)), 45.0);
        assert_eq!(guide_angle(37.4, step(15.0)), 30.0);
        assert_eq!(guide_angle(37.6, step(15.0)), 45.0);
        assert_eq!(guide_angle(359.0, step(15.0)), 0.0);
        assert_eq!(guide_angle(0.0, step(45.0)), 0.0);
        assert_eq!(guide_angle(200.0, step(45.0)), 180.0);
        assert_eq!(guide_angle(100.0, step(22.5)), 90.0);
        assert_eq!(guide_angle(102.0, step(22.5)), 112.5);
        // a step that does not divide the turn: guides at 0, 50, ... 350, and 356 is nearer 0 than 350
        assert_eq!(guide_angle(340.0, step(50.0)), 350.0);
        assert_eq!(guide_angle(356.0, step(50.0)), 0.0);
        assert_eq!(guide_angle(354.0, step(50.0)), 350.0);
        assert_eq!(guide_angle(0.2, step(0.1)), 0.2);
        assert_eq!(guide_angle(0.31, step(0.1)), 0.3);
    }

    #[test]
    fn polar_puts_the_point_on_the_guide_when_the_mouse_is_near_it() {
        let from = p(10.0, 20.0);
        // 30 right and 31 up is nearly 45 degrees; the foot of the mouse on that guide is 30.5 both ways
        let (point, deg) = polar(from, p(40.0, 51.0), step(15.0), 2.5).unwrap();
        assert_eq!(deg, 45.0);
        assert!((point.x - 40.5).abs() < 1e-12 && (point.y - 50.5).abs() < 1e-12, "{point:?}");
        assert_eq!(point.x - from.x, point.y - from.y, "exactly on the diagonal");
        // level and upright guides keep the last point's Y and X to the last bit
        assert_eq!(polar(from, p(47.3, 21.9), step(15.0), 2.5), Some((p(47.3, 20.0), 0.0)));
        assert_eq!(polar(from, p(8.4, -30.0), step(45.0), 2.5), Some((p(10.0, -30.0), 270.0)));
        assert_eq!(polar(from, p(-30.0, 18.0), step(90.0), 2.5), Some((p(-30.0, 20.0), 180.0)));
        // between guides, further off than the reach: no guide
        assert_eq!(polar(from, p(40.0, 35.0), step(45.0), 2.5), None);
        assert!(polar(from, p(40.0, 35.0), step(45.0), 12.0).is_some(), "the reach decides");
        // with 15 degree steps a guide is never far near the last point
        assert_eq!(polar(from, p(12.0, 21.0), step(15.0), 2.5).map(|(_, deg)| deg), Some(30.0));
        // on the last point itself there is no direction
        assert_eq!(polar(from, from, step(15.0), 2.5), None);
    }
}
