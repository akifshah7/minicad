//! Points, bounding boxes and the number formatting used wherever a
//! coordinate is shown.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ORIGIN: Point = Point { x: 0.0, y: 0.0 };

    pub fn new(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    pub fn dist(self, other: Point) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    /// Direction from `self` to `other` in degrees, counterclockwise from +X,
    /// in [0, 360). Directions along the axes and diagonals are exact.
    pub fn angle_to(self, other: Point) -> f64 {
        let (dx, dy) = (other.x - self.x, other.y - self.y);
        if dy == 0.0 {
            return if dx >= 0.0 { 0.0 } else { 180.0 };
        }
        if dx == 0.0 {
            return if dy > 0.0 { 90.0 } else { 270.0 };
        }
        if dx.abs() == dy.abs() {
            return match (dx > 0.0, dy > 0.0) {
                (true, true) => 45.0,
                (false, true) => 135.0,
                (false, false) => 225.0,
                (true, false) => 315.0,
            };
        }
        let a = dy.atan2(dx).to_degrees().rem_euclid(360.0);
        if a >= 360.0 { 0.0 } else { a }
    }

    /// The point `r` away in the direction `deg` degrees.
    pub fn polar(self, r: f64, deg: f64) -> Point {
        let (sin, cos) = sin_cos_deg(deg);
        Point::new(self.x + r * cos, self.y + r * sin)
    }
}

/// How far an arc turns going counterclockwise from angle `start` to `end`,
/// in degrees: more than 0, at most 360.
pub fn sweep(start: f64, end: f64) -> f64 {
    let s = (end - start).rem_euclid(360.0);
    if s == 0.0 { 360.0 } else { s }
}

/// Whether direction `a` lies on the arc going counterclockwise from `start` to `end`.
pub fn angle_in_sweep(a: f64, start: f64, end: f64) -> bool {
    (a - start).rem_euclid(360.0) <= sweep(start, end)
}

/// Distance from `p` to the nearest point of the segment from `a` to `b`.
pub fn dist_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    p.dist(Point::new(a.x + t * dx, a.y + t * dy))
}

/// Distance from `p` to the nearest point of the arc of radius `r` about
/// `center` running counterclockwise from `start` to `end` degrees.
pub fn dist_to_arc(p: Point, center: Point, r: f64, start: f64, end: f64) -> f64 {
    if p != center && angle_in_sweep(center.angle_to(p), start, end) {
        return (center.dist(p) - r).abs();
    }
    p.dist(center.polar(r, start)).min(p.dist(center.polar(r, end)))
}

/// Centre and radius of the circle through three points, or `None` when they
/// are in a line (or two of them are the same point).
pub fn circle_through(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let (bx, by) = (b.x - a.x, b.y - a.y);
    let (cx, cy) = (c.x - a.x, c.y - a.y);
    let cross = bx * cy - by * cx;
    // The sine of the angle at `a`; below this the centre would be millions
    // of times further away than the points are apart. Written as "not
    // greater" so that a NaN also counts as no circle.
    if !(cross.abs() > 1e-9 * bx.hypot(by) * cx.hypot(cy)) {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let ux = (cy * b2 - by * c2) / (2.0 * cross);
    let uy = (bx * c2 - cx * b2) / (2.0 * cross);
    let (center, radius) = (Point::new(a.x + ux, a.y + uy), ux.hypot(uy));
    (radius.is_finite() && center.x.is_finite() && center.y.is_finite()).then_some((center, radius))
}

/// The arc from `a` through `b` to `c` as (centre, radius, start, end), with
/// the angles ordered so that the arc runs counterclockwise from start to end.
pub fn arc_through(a: Point, b: Point, c: Point) -> Option<(Point, f64, f64, f64)> {
    let (center, radius) = circle_through(a, b, c)?;
    let (from, to) = (center.angle_to(a), center.angle_to(c));
    let turns_left = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0.0;
    let (start, end) = if turns_left { (from, to) } else { (to, from) };
    (start != end).then_some((center, radius, start, end))
}

/// The arc of the given radius from `start` to `end` as (centre, radius,
/// start angle, end angle), or `None` when the radius cannot reach between
/// the points (less than half the distance between them) or they coincide.
/// It runs counterclockwise from `start` to `end`: the short way round for a
/// positive radius, the long way round for a negative one.
pub fn arc_by_radius(start: Point, end: Point, radius: f64) -> Option<(Point, f64, f64, f64)> {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let half = dx.hypot(dy) / 2.0;
    let r = radius.abs();
    if !(half > 0.0 && r >= half && r.is_finite()) {
        return None;
    }
    // From the middle of the chord the centre is `rise` to the left of the
    // direction of travel for the short arc, to the right for the long one.
    let rise = ((r - half) * (r + half)).sqrt() * radius.signum();
    let center = Point::new(
        (start.x + end.x) / 2.0 - dy / (2.0 * half) * rise,
        (start.y + end.y) / 2.0 + dx / (2.0 * half) * rise,
    );
    Some((center, r, center.angle_to(start), center.angle_to(end)))
}

// A side of a polyline that is an arc is described by its two ends and a
// "bulge", as in DXF: the tangent of a quarter of the angle the arc turns
// through, positive when it turns counterclockwise going from the first end
// to the second. 0 is a straight side, 1 a half circle. The functions below
// use no trigonometry, so half and quarter circles between round points
// come out exact.

/// Bulge of the arc that leaves `from` heading in direction `heading` and
/// arrives at `to`. `Some(0.0)` when `to` is straight ahead; `None` when it
/// is the same point or straight behind, where no arc can reach it.
pub fn tangent_bulge(heading: Point, from: Point, to: Point) -> Option<f64> {
    let (cx, cy) = (to.x - from.x, to.y - from.y);
    let lengths = ((heading.x * heading.x + heading.y * heading.y) * (cx * cx + cy * cy)).sqrt();
    let ahead = lengths + heading.x * cx + heading.y * cy;
    if !(lengths > 0.0 && ahead > 1e-9 * lengths) {
        return None;
    }
    let bulge = (heading.x * cy - heading.y * cx) / ahead;
    bulge.is_finite().then_some(bulge)
}

/// Bulge of the arc from `from` to `to` that passes through `on`, or `None`
/// when the three are in a line.
pub fn through_bulge(from: Point, on: Point, to: Point) -> Option<f64> {
    let (ux, uy) = (from.x - on.x, from.y - on.y);
    let (vx, vy) = (to.x - on.x, to.y - on.y);
    let lengths = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
    let cross = ux * vy - uy * vx;
    if !(cross.abs() > 1e-9 * lengths) {
        return None;
    }
    let bulge = -(lengths + ux * vx + uy * vy) / cross;
    (bulge.is_finite() && bulge != 0.0).then_some(bulge)
}

/// The direction of travel at `b` after following the side from `a` to `b`
/// with the given bulge, as a vector as long as the chord.
pub fn heading_at_end(a: Point, b: Point, bulge: f64) -> Point {
    let (cx, cy) = (b.x - a.x, b.y - a.y);
    // The chord turned by half the arc's angle: cosine and sine of 2 atan(bulge).
    let (cos, sin) = ((1.0 - bulge * bulge) / (1.0 + bulge * bulge), 2.0 * bulge / (1.0 + bulge * bulge));
    Point::new(cx * cos - cy * sin, cx * sin + cy * cos)
}

/// The arc side from `a` to `b` with a non-zero bulge, as (centre, radius,
/// start angle, end angle) running counterclockwise from start to end.
pub fn bulge_arc(a: Point, b: Point, bulge: f64) -> (Point, f64, f64, f64) {
    let (cx, cy) = (b.x - a.x, b.y - a.y);
    let offset = (1.0 - bulge * bulge) / (4.0 * bulge);
    let center = Point::new((a.x + b.x) / 2.0 - cy * offset, (a.y + b.y) / 2.0 + cx * offset);
    let radius = cx.hypot(cy) * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
    let (from, to) = (center.angle_to(a), center.angle_to(b));
    if bulge > 0.0 { (center, radius, from, to) } else { (center, radius, to, from) }
}

/// The box around the arc of radius `r` about `center` running
/// counterclockwise from `start` to `end` degrees.
pub fn arc_bounds(center: Point, r: f64, start: f64, end: f64) -> Bounds {
    let mut b = Bounds::of(center.polar(r, start), center.polar(r, end));
    // The arc reaches furthest where it crosses an axis direction.
    for quarter in [0.0, 90.0, 180.0, 270.0] {
        if angle_in_sweep(quarter, start, end) {
            let p = center.polar(r, quarter);
            b = b.union(Bounds::of(p, p));
        }
    }
    b
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub fn of(a: Point, b: Point) -> Bounds {
        Bounds {
            min: Point::new(a.x.min(b.x), a.y.min(b.y)),
            max: Point::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    pub fn union(self, other: Bounds) -> Bounds {
        Bounds {
            min: Point::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Point::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    pub fn width(self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(self) -> Point {
        Point::new((self.min.x + self.max.x) / 2.0, (self.min.y + self.max.y) / 2.0)
    }
}

/// Sine and cosine of an angle in degrees.
///
/// Multiples of 30 and 90 degrees give exact halves, zeros and ones, so
/// `@50<90` lands on x = 0 and `@50<30` rises by exactly 25. Every angle is
/// first folded into 0..45 degrees, so mirror images match to the last bit:
/// the sine of 60, of 120 and the cosine of 30 are one and the same number,
/// and holes placed at 40<60 and 40<300 are exactly level with each other.
pub fn sin_cos_deg(deg: f64) -> (f64, f64) {
    let a = deg.rem_euclid(360.0);
    // rem_euclid can round a tiny negative angle up to 360 itself
    let quarter = ((a / 90.0).floor() as i32).clamp(0, 3);
    let within = a - 90.0 * quarter as f64;
    // Sine and cosine of an angle from 0 to 45 degrees.
    let low = |d: f64| -> (f64, f64) {
        if d == 0.0 {
            (0.0, 1.0)
        } else if d == 30.0 {
            (0.5, d.to_radians().cos())
        } else if d == 45.0 {
            (std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2)
        } else {
            d.to_radians().sin_cos()
        }
    };
    let (s, c) = if within <= 45.0 {
        low(within)
    } else {
        let (s, c) = low(90.0 - within);
        (c, s)
    };
    let (sin, cos) = match quarter {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    // + 0.0 turns a negative zero into plain zero
    (sin + 0.0, cos + 0.0)
}

/// A number with at most `decimals` places and no trailing zeros: 25, 12.5, -0.125.
pub fn fmt_num(v: f64, decimals: usize) -> String {
    let mut s = format!("{:.*}", decimals, v);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".to_string();
    }
    s
}

/// A number of any size to `digits` significant digits: 4, 0.001235, 12350.
pub fn fmt_sig(v: f64, digits: i32) -> String {
    if v == 0.0 || !v.is_finite() {
        return fmt_num(v, 0);
    }
    let magnitude = v.abs().log10().floor() as i32;
    fmt_num(v, (digits - 1 - magnitude).max(0) as usize)
}

/// A stored number in full: the shortest text that reads back as exactly
/// the same value, so nothing is hidden by rounding.
pub fn fmt_exact(v: f64) -> String {
    if v == 0.0 { "0".to_string() } else { format!("{v}") }
}

/// A stored point in full, as `x,y`.
pub fn fmt_point_exact(p: Point) -> String {
    format!("{},{}", fmt_exact(p.x), fmt_exact(p.y))
}

pub fn fmt_point(p: Point) -> String {
    format!("{},{}", fmt_num(p.x, 6), fmt_num(p.y, 6))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_trig_at_round_angles() {
        assert_eq!(sin_cos_deg(0.0), (0.0, 1.0));
        assert_eq!(sin_cos_deg(90.0), (1.0, 0.0));
        assert_eq!(sin_cos_deg(180.0), (0.0, -1.0));
        assert_eq!(sin_cos_deg(270.0), (-1.0, 0.0));
        assert_eq!(sin_cos_deg(-90.0), (-1.0, 0.0));
        assert_eq!(sin_cos_deg(450.0), (1.0, 0.0));
        assert_eq!(sin_cos_deg(30.0).0, 0.5);
        assert_eq!(sin_cos_deg(150.0).0, 0.5);
        assert_eq!(sin_cos_deg(210.0).0, -0.5);
        assert_eq!(sin_cos_deg(60.0).1, 0.5);
        assert_eq!(sin_cos_deg(120.0).1, -0.5);
        assert_eq!(sin_cos_deg(240.0).1, -0.5);
        assert_eq!(sin_cos_deg(300.0).1, 0.5);
    }

    #[test]
    fn mirror_image_angles_match_to_the_last_bit() {
        let mut a = 0.0;
        while a <= 90.0 {
            let (s, c) = sin_cos_deg(a);
            assert_eq!(sin_cos_deg(180.0 - a), (s, -c), "{a}");
            assert_eq!(sin_cos_deg(180.0 + a), (-s, -c), "{a}");
            assert_eq!(sin_cos_deg(360.0 - a), (-s, c), "{a}");
            assert_eq!(sin_cos_deg(-a), (-s, c), "{a}");
            assert_eq!(sin_cos_deg(90.0 - a), (c, s), "{a}");
            assert_eq!(sin_cos_deg(90.0 + a), (c, -s), "{a}");
            assert_eq!(sin_cos_deg(a + 720.0), (s, c), "{a}");
            assert!((s * s + c * c - 1.0).abs() < 1e-15);
            a += 0.25;
        }
        assert_eq!(sin_cos_deg(45.0).0, sin_cos_deg(45.0).1);
        // no negative zeros to print as -0
        for a in [0.0, 90.0, 180.0, 270.0, 360.0, -1e-30] {
            let (s, c) = sin_cos_deg(a);
            assert!(!(s == 0.0 && s.is_sign_negative()) && !(c == 0.0 && c.is_sign_negative()), "{a}");
        }
    }

    #[test]
    fn trig_elsewhere_matches_the_library() {
        for deg in [1.0f64, 17.5, 45.0, 100.0, 200.0, 359.0, -12.25] {
            let (s, c) = sin_cos_deg(deg);
            assert!((s - deg.to_radians().sin()).abs() < 1e-15, "{deg}");
            assert!((c - deg.to_radians().cos()).abs() < 1e-15, "{deg}");
        }
    }

    #[test]
    fn numbers_print_without_padding() {
        assert_eq!(fmt_num(25.0, 4), "25");
        assert_eq!(fmt_num(12.5, 4), "12.5");
        assert_eq!(fmt_num(-0.125, 4), "-0.125");
        assert_eq!(fmt_num(1.0 / 3.0, 4), "0.3333");
        assert_eq!(fmt_num(-0.00001, 4), "0");
        assert_eq!(fmt_num(100.0, 0), "100");
        assert_eq!(fmt_point(Point::new(10.0, -2.5)), "10,-2.5");
        assert_eq!(fmt_sig(4.0, 4), "4");
        assert_eq!(fmt_sig(0.00123456, 4), "0.001235");
        assert_eq!(fmt_sig(12345.6, 4), "12346");
        assert_eq!(fmt_sig(2.44140625, 4), "2.441");
        assert_eq!(fmt_sig(0.0, 4), "0");
    }

    #[test]
    fn angle_and_distance() {
        let o = Point::ORIGIN;
        assert_eq!(o.dist(Point::new(3.0, 4.0)), 5.0);
        assert_eq!(o.angle_to(Point::new(0.0, 2.0)), 90.0);
        assert_eq!(o.angle_to(Point::new(0.0, -2.0)), 270.0);
        assert_eq!(o.angle_to(Point::new(-1.0, 0.0)), 180.0);
    }

    #[test]
    fn angles_along_axes_and_diagonals_are_exact() {
        let o = Point::new(3.0, -2.0);
        for (dx, dy, want) in [
            (5.0, 0.0, 0.0),
            (7.5, 7.5, 45.0),
            (0.0, 0.1, 90.0),
            (-3.0, 3.0, 135.0),
            (-1e-9, 0.0, 180.0),
            (-2.0, -2.0, 225.0),
            (0.0, -40.0, 270.0),
            (0.3, -0.3, 315.0),
        ] {
            assert_eq!(o.angle_to(Point::new(o.x + dx, o.y + dy)), want);
        }
        let a = Point::ORIGIN.angle_to(Point::new(1.0, -1e-300));
        assert!((0.0..360.0).contains(&a), "{a}");
        assert_eq!(Point::new(10.0, 20.0).polar(50.0, 90.0), Point::new(10.0, 70.0));
        assert_eq!(Point::new(10.0, 20.0).polar(50.0, 210.0).y, -5.0);
    }

    #[test]
    fn sweeps_run_counterclockwise() {
        assert_eq!(sweep(0.0, 90.0), 90.0);
        assert_eq!(sweep(270.0, 90.0), 180.0);
        assert_eq!(sweep(90.0, 0.0), 270.0);
        assert_eq!(sweep(10.0, 10.0), 360.0);
        assert!(angle_in_sweep(0.0, 270.0, 90.0));
        assert!(angle_in_sweep(270.0, 270.0, 90.0));
        assert!(angle_in_sweep(90.0, 270.0, 90.0));
        assert!(!angle_in_sweep(180.0, 270.0, 90.0));
        assert!(angle_in_sweep(180.0, 90.0, 270.0));
        assert!(!angle_in_sweep(0.0, 90.0, 270.0));
        assert!(angle_in_sweep(359.0, 350.0, 10.0) && angle_in_sweep(5.0, 350.0, 10.0));
        assert!(!angle_in_sweep(20.0, 350.0, 10.0));
    }

    #[test]
    fn circle_through_three_points() {
        let (c, r) = circle_through(Point::new(10.0, 0.0), Point::new(0.0, 10.0), Point::new(-10.0, 0.0)).unwrap();
        assert_eq!((c, r), (Point::ORIGIN, 10.0));
        // 3-4-5 triangle: the hypotenuse is a diameter
        let (c, r) = circle_through(Point::new(1.0, 1.0), Point::new(4.0, 1.0), Point::new(1.0, 5.0)).unwrap();
        assert_eq!((c, r), (Point::new(2.5, 3.0), 2.5));
        // every point is at the radius, in any order
        let pts = [Point::new(-3.0, 7.0), Point::new(12.5, 0.25), Point::new(40.0, 33.0)];
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0], [2, 1, 0]] {
            let (c, r) = circle_through(pts[order[0]], pts[order[1]], pts[order[2]]).unwrap();
            for p in pts {
                assert!((c.dist(p) - r).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn no_circle_through_points_in_a_line() {
        let p = Point::new;
        for (a, b, c) in [
            (p(0.0, 0.0), p(5.0, 5.0), p(10.0, 10.0)),
            (p(0.0, 0.0), p(10.0, 0.0), p(5.0, 0.0)),
            (p(0.1, 0.1), p(0.2, 0.2), p(0.3, 0.3)),
            (p(1.0, 2.0), p(1.0, 2.0), p(5.0, 9.0)),
            (p(1.0, 2.0), p(5.0, 9.0), p(1.0, 2.0)),
            (p(1.0, 2.0), p(5.0, 9.0), p(5.0, 9.0)),
            (p(3.0, 3.0), p(3.0, 3.0), p(3.0, 3.0)),
            (p(0.0, 0.0), p(1e6, 1e-6), p(2e6, 2e-6)),
            (p(0.0, 0.0), p(1.0, 0.0), p(f64::NAN, 1.0)),
        ] {
            assert_eq!(circle_through(a, b, c), None, "{a:?} {b:?} {c:?}");
            assert_eq!(arc_through(a, b, c), None);
        }
        // a shallow but real bend is still a circle
        assert!(circle_through(p(0.0, 0.0), p(50.0, 0.001), p(100.0, 0.0)).is_some());
    }

    #[test]
    fn arc_through_three_points_goes_through_the_middle_one() {
        let p = Point::new;
        // over the top, given left to right and right to left: the same arc
        let over = arc_through(p(10.0, 0.0), p(0.0, 10.0), p(-10.0, 0.0)).unwrap();
        assert_eq!(over, (Point::ORIGIN, 10.0, 0.0, 180.0));
        assert_eq!(arc_through(p(-10.0, 0.0), p(0.0, 10.0), p(10.0, 0.0)).unwrap(), over);
        // under the bottom
        let under = arc_through(p(10.0, 0.0), p(0.0, -10.0), p(-10.0, 0.0)).unwrap();
        assert_eq!(under, (Point::ORIGIN, 10.0, 180.0, 0.0));
        // the long way round: three quarters of a circle
        let (c, r, start, end) = arc_through(p(10.0, 0.0), p(-10.0, 0.0), p(0.0, -10.0)).unwrap();
        assert_eq!((c, r, start, end), (Point::ORIGIN, 10.0, 0.0, 270.0));
        assert!(angle_in_sweep(180.0, start, end));
    }

    #[test]
    fn arc_from_start_end_and_radius() {
        let p = Point::new;
        // a quarter circle about the origin
        let (c, r, start, end) = arc_by_radius(p(10.0, 0.0), p(0.0, 10.0), 10.0).unwrap();
        assert!(c.dist(Point::ORIGIN) < 1e-12 && r == 10.0);
        assert!((start - 0.0).abs() < 1e-9 || (start - 360.0).abs() < 1e-9);
        assert!((end - 90.0).abs() < 1e-9);
        // the same ends the long way round: three quarters about 10,10
        let (c, r, start, end) = arc_by_radius(p(10.0, 0.0), p(0.0, 10.0), -10.0).unwrap();
        assert!(c.dist(p(10.0, 10.0)) < 1e-12 && r == 10.0);
        assert!((start - 270.0).abs() < 1e-9 && (end - 180.0).abs() < 1e-9);
        assert!((sweep(start, end) - 270.0).abs() < 1e-9);
        // a radius of exactly half the distance is a half circle about the middle
        assert_eq!(arc_by_radius(p(0.0, 0.0), p(30.0, 0.0), 15.0), Some((p(15.0, 0.0), 15.0, 180.0, 0.0)));
        assert_eq!(arc_by_radius(p(150.0, 17.0), p(150.0, 33.0), 8.0), Some((p(150.0, 25.0), 8.0, 270.0, 90.0)));
        // 3-4-5: ends 8 apart, radius 5, centre 3 to the left of the way from start to end
        assert_eq!(arc_by_radius(p(0.0, 0.0), p(8.0, 0.0), 5.0).unwrap().0, p(4.0, 3.0));
        assert_eq!(arc_by_radius(p(0.0, 0.0), p(8.0, 0.0), -5.0).unwrap().0, p(4.0, -3.0));
        // both ends are on the arc whatever the numbers
        for radius in [26.0, -26.0, 400.0, -1e6] {
            let (a, b) = (p(-3.0, 7.0), p(40.0, 33.0));
            let (c, r, start, end) = arc_by_radius(a, b, radius).unwrap();
            assert!(c.polar(r, start).dist(a) < 1e-6 * r && c.polar(r, end).dist(b) < 1e-6 * r, "{radius}");
            assert_eq!(sweep(start, end) < 180.0, radius > 0.0, "{radius}");
        }
    }

    #[test]
    fn a_radius_that_cannot_reach_gives_no_arc() {
        let p = Point::new;
        for radius in [14.999, 5.0, 0.0, -5.0, -14.999, f64::NAN, f64::INFINITY] {
            assert_eq!(arc_by_radius(p(0.0, 0.0), p(30.0, 0.0), radius), None, "{radius}");
        }
        assert_eq!(arc_by_radius(p(4.0, 4.0), p(4.0, 4.0), 10.0), None);
    }

    #[test]
    fn bulges_of_half_and_quarter_circles_are_exact() {
        let p = Point::new;
        // heading right, then an arc to a point 16 straight up: half a circle to the left
        assert_eq!(tangent_bulge(p(60.0, 0.0), p(150.0, 17.0), p(150.0, 33.0)), Some(1.0));
        assert_eq!(tangent_bulge(p(-60.0, 0.0), p(90.0, 33.0), p(90.0, 17.0)), Some(1.0));
        assert_eq!(tangent_bulge(p(1.0, 0.0), p(0.0, 0.0), p(0.0, -5.0)), Some(-1.0));
        // straight ahead is a straight side; straight behind and the same point are nothing
        assert_eq!(tangent_bulge(p(1.0, 0.0), p(0.0, 0.0), p(7.0, 0.0)), Some(0.0));
        assert_eq!(tangent_bulge(p(1.0, 0.0), p(0.0, 0.0), p(-7.0, 0.0)), None);
        assert_eq!(tangent_bulge(p(1.0, 0.0), p(2.0, 2.0), p(2.0, 2.0)), None);
        assert_eq!(tangent_bulge(p(0.0, 0.0), p(0.0, 0.0), p(1.0, 1.0)), None);
        // a quarter turn has bulge tan(22.5 degrees)
        let quarter = tangent_bulge(p(1.0, 0.0), p(0.0, 0.0), p(10.0, 10.0)).unwrap();
        assert!((quarter - 22.5f64.to_radians().tan()).abs() < 1e-15);

        assert_eq!(through_bulge(p(0.0, 0.0), p(5.0, 5.0), p(10.0, 0.0)), Some(-1.0));
        assert_eq!(through_bulge(p(0.0, 0.0), p(5.0, -5.0), p(10.0, 0.0)), Some(1.0));
        assert_eq!(through_bulge(p(0.0, 0.0), p(5.0, 0.0), p(10.0, 0.0)), None);
        assert_eq!(through_bulge(p(0.0, 0.0), p(0.0, 0.0), p(10.0, 0.0)), None);
        assert_eq!(through_bulge(p(0.0, 0.0), p(20.0, 0.0), p(10.0, 0.0)), None);
    }

    #[test]
    fn a_bulge_and_the_arc_it_stands_for_agree() {
        let p = Point::new;
        assert_eq!(bulge_arc(p(150.0, 17.0), p(150.0, 33.0), 1.0), (p(150.0, 25.0), 8.0, 270.0, 90.0));
        assert_eq!(bulge_arc(p(90.0, 33.0), p(90.0, 17.0), 1.0), (p(90.0, 25.0), 8.0, 90.0, 270.0));
        // the same two points with the arc on the other side: clockwise, so the ends swap
        assert_eq!(bulge_arc(p(150.0, 17.0), p(150.0, 33.0), -1.0), (p(150.0, 25.0), 8.0, 90.0, 270.0));
        // through three points: the bulge gives back the circle through them
        let (a, on, b) = (p(-3.0, 7.0), p(12.5, 0.25), p(40.0, 33.0));
        for (a, b) in [(a, b), (b, a)] {
            let bulge = through_bulge(a, on, b).unwrap();
            let (center, radius, start, end) = bulge_arc(a, b, bulge);
            let (c3, r3, s3, e3) = arc_through(a, on, b).unwrap();
            assert!(center.dist(c3) < 1e-9 && (radius - r3).abs() < 1e-9);
            assert!((start - s3).abs() < 1e-9 && (end - e3).abs() < 1e-9);
            assert!(angle_in_sweep(center.angle_to(on), start, end));
        }
        // an arc that leaves along a heading really is tangent to it: the
        // radius at the start is square to the heading
        let (from, heading, to) = (p(2.0, 1.0), p(3.0, 1.0), p(9.0, 8.0));
        let bulge = tangent_bulge(heading, from, to).unwrap();
        let (center, radius, ..) = bulge_arc(from, to, bulge);
        assert!(((from.x - center.x) * heading.x + (from.y - center.y) * heading.y).abs() < 1e-9 * radius);
        assert!((center.dist(to) - radius).abs() < 1e-9);
    }

    #[test]
    fn heading_after_a_side() {
        let p = Point::new;
        // straight on
        assert_eq!(heading_at_end(p(0.0, 0.0), p(5.0, 0.0), 0.0), p(5.0, 0.0));
        // after half a circle to the left the heading is reversed
        assert_eq!(heading_at_end(p(150.0, 17.0), p(150.0, 33.0), 1.0), p(-16.0, 0.0));
        assert_eq!(heading_at_end(p(0.0, 0.0), p(10.0, 0.0), -1.0), p(0.0, -10.0));
        // after a quarter circle from heading right to the point up and right: heading up
        let quarter = tangent_bulge(p(1.0, 0.0), p(0.0, 0.0), p(10.0, 10.0)).unwrap();
        let h = heading_at_end(p(0.0, 0.0), p(10.0, 10.0), quarter);
        assert!(h.x.abs() < 1e-12 && h.y > 0.0);
    }

    #[test]
    fn arc_bounds_reach_the_axis_crossings_inside_the_arc() {
        let c = Point::new(100.0, 50.0);
        let b = arc_bounds(c, 10.0, 0.0, 90.0);
        assert_eq!((b.min, b.max), (Point::new(100.0, 50.0), Point::new(110.0, 60.0)));
        let b = arc_bounds(c, 10.0, 270.0, 90.0);
        assert_eq!((b.min, b.max), (Point::new(100.0, 40.0), Point::new(110.0, 60.0)));
        let b = arc_bounds(c, 10.0, 45.0, 135.0);
        assert_eq!(b.max.y, 60.0);
        assert!((b.min.y - (50.0 + 50f64.sqrt())).abs() < 1e-12 && (b.width() - 2.0 * 50f64.sqrt()).abs() < 1e-12);
        let b = arc_bounds(c, 10.0, 100.0, 80.0);
        assert_eq!((b.min.x, b.min.y, b.max.x), (90.0, 40.0, 110.0));
        assert!(b.max.y < 60.0);
    }

    #[test]
    fn bounds_grow_to_cover_both() {
        let a = Bounds::of(Point::new(5.0, 1.0), Point::new(-1.0, 3.0));
        assert_eq!(a.min, Point::new(-1.0, 1.0));
        assert_eq!(a.max, Point::new(5.0, 3.0));
        let b = a.union(Bounds::of(Point::new(10.0, -4.0), Point::new(10.0, -4.0)));
        assert_eq!((b.width(), b.height()), (11.0, 7.0));
        assert_eq!(b.center(), Point::new(4.5, -0.5));
    }
}
