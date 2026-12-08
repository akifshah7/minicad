//! The mapping between world units and pixels of the drawing area.
//!
//! World Y points up, pixel Y points down. Pixel coordinates are continuous:
//! pixel `i` covers `[i, i + 1)` and its centre is `i + 0.5`.

use crate::geom::{Bounds, Point};

pub const MIN_SCALE: f64 = 1e-6;
pub const MAX_SCALE: f64 = 1e6;

/// Closest spacing of grid lines, in pixels, before the grid moves up a decade.
pub const MIN_GRID_PX: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// World point shown at the middle of the drawing area.
    pub center: Point,
    /// Pixels per world unit.
    pub scale: f64,
    /// Size of the drawing area in pixels.
    pub w: f64,
    pub h: f64,
}

impl View {
    /// The view a new drawing opens with: 4 pixels per unit, origin towards
    /// the lower left so the positive quadrant fills the window.
    pub fn initial(w: f64, h: f64) -> View {
        let scale = 4.0;
        View { center: Point::new(0.35 * w / scale, 0.3 * h / scale), scale, w, h }
    }

    pub fn to_screen(&self, p: Point) -> (f64, f64) {
        (
            self.w / 2.0 + (p.x - self.center.x) * self.scale,
            self.h / 2.0 - (p.y - self.center.y) * self.scale,
        )
    }

    pub fn to_world(&self, sx: f64, sy: f64) -> Point {
        Point::new(
            self.center.x + (sx - self.w / 2.0) / self.scale,
            self.center.y - (sy - self.h / 2.0) / self.scale,
        )
    }

    /// Resizes the drawing area, keeping the same world point in the middle.
    pub fn resize(&mut self, w: f64, h: f64) {
        self.w = w;
        self.h = h;
    }

    /// Scales by `factor`, keeping the world point under pixel `(sx, sy)` where it is.
    pub fn zoom_at(&mut self, sx: f64, sy: f64, factor: f64) {
        let anchor = self.to_world(sx, sy);
        self.scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        self.center = Point::new(
            anchor.x - (sx - self.w / 2.0) / self.scale,
            anchor.y + (sy - self.h / 2.0) / self.scale,
        );
    }

    /// Moves the drawing by a number of pixels (right and down are positive).
    pub fn pan_px(&mut self, dx: f64, dy: f64) {
        self.center.x -= dx / self.scale;
        self.center.y += dy / self.scale;
    }

    /// Shows all of `b`, leaving `margin` (0.05 = 5%) of the area free on each side.
    pub fn fit(&mut self, b: Bounds, margin: f64) {
        let room = 1.0 - 2.0 * margin;
        let sx = if b.width() > 0.0 { self.w * room / b.width() } else { f64::INFINITY };
        let sy = if b.height() > 0.0 { self.h * room / b.height() } else { f64::INFINITY };
        let scale = sx.min(sy);
        if scale.is_finite() {
            self.scale = scale.clamp(MIN_SCALE, MAX_SCALE);
        }
        self.center = b.center();
    }

    /// The grid spacing is `10^grid_exp()` world units: the smallest power of
    /// ten whose lines are at least `MIN_GRID_PX` apart.
    pub fn grid_exp(&self) -> i32 {
        (MIN_GRID_PX / self.scale).log10().ceil() as i32
    }
}

/// `k * 10^exp`, dividing for negative exponents so that 3 steps of 0.01 give
/// 0.03 and not 0.030000000000000002.
pub fn grid_value(k: i64, exp: i32) -> f64 {
    if exp >= 0 { k as f64 * 10f64.powi(exp) } else { k as f64 / 10f64.powi(-exp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    #[test]
    fn world_and_screen_round_trip_with_y_up() {
        let v = View { center: Point::new(10.0, 20.0), scale: 4.0, w: 800.0, h: 600.0 };
        assert_eq!(v.to_screen(Point::new(10.0, 20.0)), (400.0, 300.0));
        assert_eq!(v.to_screen(Point::new(11.0, 21.0)), (404.0, 296.0));
        assert_eq!(v.to_world(404.0, 296.0), Point::new(11.0, 21.0));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_mouse() {
        let mut v = View { center: Point::new(3.0, -7.0), scale: 2.5, w: 800.0, h: 600.0 };
        let (mx, my) = (123.5, 456.5);
        let before = v.to_world(mx, my);
        for factor in [1.25, 1.25, 0.8, 3.0, 0.01, 250.0] {
            let scale = v.scale;
            v.zoom_at(mx, my, factor);
            assert!((v.scale - scale * factor).abs() < 1e-12);
            assert!(close(v.to_screen(before), (mx, my)), "factor {factor}");
        }
        // a point elsewhere does move
        let other = v.to_screen(Point::new(0.0, 0.0));
        v.zoom_at(mx, my, 2.0);
        assert!(!close(v.to_screen(Point::new(0.0, 0.0)), other));
    }

    #[test]
    fn zoom_stops_at_the_limits() {
        let mut v = View::initial(800.0, 600.0);
        for _ in 0..200 {
            v.zoom_at(10.0, 10.0, 2.0);
        }
        assert_eq!(v.scale, MAX_SCALE);
        for _ in 0..200 {
            v.zoom_at(10.0, 10.0, 0.5);
        }
        assert_eq!(v.scale, MIN_SCALE);
    }

    #[test]
    fn pan_moves_the_drawing_with_the_mouse() {
        let mut v = View { center: Point::new(0.0, 0.0), scale: 2.0, w: 800.0, h: 600.0 };
        let p = Point::new(5.0, 5.0);
        let before = v.to_screen(p);
        v.pan_px(30.0, -12.0);
        assert!(close(v.to_screen(p), (before.0 + 30.0, before.1 - 12.0)));
    }

    #[test]
    fn fit_shows_the_whole_box_centred() {
        let mut v = View::initial(800.0, 600.0);
        let b = Bounds::of(Point::new(-100.0, 0.0), Point::new(300.0, 100.0));
        v.fit(b, 0.05);
        assert!((v.scale - 800.0 * 0.9 / 400.0).abs() < 1e-12);
        assert!(close(v.to_screen(b.center()), (400.0, 300.0)));
        let (x0, y0) = v.to_screen(Point::new(-100.0, 100.0));
        let (x1, y1) = v.to_screen(Point::new(300.0, 0.0));
        assert!(x0 >= 39.9 && x1 <= 760.1 && y0 >= 0.0 && y1 <= 600.0);
        // a tall box is limited by height
        v.fit(Bounds::of(Point::new(0.0, 0.0), Point::new(1.0, 100.0)), 0.0);
        assert!((v.scale - 6.0).abs() < 1e-12);
        // a single point keeps the scale and centres on it
        v.fit(Bounds::of(Point::new(7.0, 7.0), Point::new(7.0, 7.0)), 0.05);
        assert!((v.scale - 6.0).abs() < 1e-12);
        assert_eq!(v.center, Point::new(7.0, 7.0));
    }

    #[test]
    fn grid_spacing_follows_the_zoom_by_decades() {
        let mut v = View::initial(800.0, 600.0);
        for (scale, exp) in [
            (4.0, 1),
            (1.0, 1),
            (0.99, 2),
            (10.0, 0),
            (10.01, 0),
            (99.0, 0),
            (100.0, -1),
            (0.004, 4),
            (5000.0, -2),
        ] {
            v.scale = scale;
            assert_eq!(v.grid_exp(), exp, "scale {scale}");
            let px = grid_value(1, v.grid_exp()) * scale;
            assert!((MIN_GRID_PX..MIN_GRID_PX * 10.0 + 1e-9).contains(&px), "scale {scale}: {px}");
        }
    }

    #[test]
    fn grid_values_are_exact_decimals() {
        assert_eq!(grid_value(3, -2), 0.03);
        assert_eq!(grid_value(7, -1), 0.7);
        assert_eq!(grid_value(-12, 1), -120.0);
        assert_eq!(grid_value(5, 0), 5.0);
    }
}
