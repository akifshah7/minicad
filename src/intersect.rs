//! Where lines, arcs and circles meet each other, and whether an outline
//! meets itself.

use crate::drawing::Entity;
use crate::geom::{Bounds, Point, dist_to_arc, dist_to_segment, sweep};

/// How two shapes meet.
#[derive(Debug, Default, PartialEq)]
pub struct Meeting {
    /// Single points they share.
    pub points: Vec<Point>,
    /// They run along each other for some length.
    pub overlap: bool,
}

impl Meeting {
    fn at(points: Vec<Point>) -> Meeting {
        Meeting { points, overlap: false }
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && !self.overlap
    }
}

/// Whether `p` is on `shape`, to within `tol`.
fn on(shape: &Entity, p: Point, tol: f64) -> bool {
    match shape {
        Entity::Line { a, b } => dist_to_segment(p, *a, *b) <= tol,
        Entity::Circle { center, radius } => (center.dist(p) - radius).abs() <= tol,
        Entity::Arc { center, radius, start, end } => dist_to_arc(p, *center, *radius, *start, *end) <= tol,
        Entity::Polyline { .. } => false,
    }
}

/// The circle a circle or arc lies on.
pub fn circle_of(shape: &Entity) -> Option<(Point, f64)> {
    match shape {
        Entity::Circle { center, radius } | Entity::Arc { center, radius, .. } => Some((*center, *radius)),
        _ => None,
    }
}

/// Where the endless lines through a-b and c-d meet, or how the two
/// segments lie when they are in one line.
fn lines(a: Point, b: Point, c: Point, d: Point, tol: f64) -> Meeting {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let (vx, vy) = (d.x - c.x, d.y - c.y);
    let (wx, wy) = (c.x - a.x, c.y - a.y);
    let (lu, lv) = (ux.hypot(uy), vx.hypot(vy));
    if lu == 0.0 {
        return Meeting::at(vec![a]);
    }
    if lv == 0.0 {
        return Meeting::at(vec![c]);
    }
    let cross = ux * vy - uy * vx;
    if cross.abs() > 1e-12 * lu * lv {
        let t = (wx * vy - wy * vx) / cross;
        return Meeting::at(vec![Point::new(a.x + t * ux, a.y + t * uy)]);
    }
    // Parallel: apart, or in one line.
    if (wx * uy - wy * ux).abs() / lu > tol {
        return Meeting::default();
    }
    // How far along a-b the ends of c-d are.
    let sc = (wx * ux + wy * uy) / lu;
    let sd = sc + (vx * ux + vy * uy) / lu;
    let (lo, hi) = (sc.min(sd).max(0.0), sc.max(sd).min(lu));
    if hi - lo > tol {
        return Meeting { points: Vec::new(), overlap: true };
    }
    if hi - lo < -tol {
        return Meeting::default();
    }
    let s = (lo + hi) / 2.0;
    Meeting::at(vec![Point::new(a.x + ux * s / lu, a.y + uy * s / lu)])
}

/// Where the endless line through a-b meets the circle.
fn line_circle(a: Point, b: Point, center: Point, r: f64, tol: f64) -> Vec<Point> {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let lu = ux.hypot(uy);
    if lu == 0.0 {
        return vec![a];
    }
    let (fx, fy) = (a.x - center.x, a.y - center.y);
    // How far along the line its nearest point to the centre is, and how
    // far from the centre that point is.
    let nearest = -(fx * ux + fy * uy) / lu;
    let h = (fx * uy - fy * ux).abs() / lu;
    if h > r + tol {
        return Vec::new();
    }
    let half = ((r - h) * (r + h)).max(0.0).sqrt();
    let at = |s: f64| Point::new(a.x + ux * s / lu, a.y + uy * s / lu);
    // A line that passes the centre at the radius, give or take the
    // rounding of working that out, touches the circle. Solving for two
    // crossings there would give two points a ten-millionth of the radius
    // or more either side of the true one; the touching point is the foot
    // of the centre on the line, which loses nothing.
    let touching = (h - r).abs() <= 1e-14 * (fx.hypot(fy) + r);
    if half <= tol || touching {
        let off = (fy * ux - fx * uy) / lu;
        vec![Point::new(center.x - uy / lu * off, center.y + ux / lu * off)]
    } else {
        vec![at(nearest - half), at(nearest + half)]
    }
}

/// Where two circles that are not one and the same meet.
fn circles(c1: Point, r1: f64, c2: Point, r2: f64, tol: f64) -> Vec<Point> {
    let d = c1.dist(c2);
    if d == 0.0 || d > r1 + r2 + tol || d < (r1 - r2).abs() - tol {
        return Vec::new();
    }
    let along = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
    // Circles whose centres are the sum or the difference of their radii
    // apart touch, on the line through the centres, a radius from each.
    let slack = 1e-14 * (d + r1 + r2);
    let touching = (d - (r1 + r2)).abs() <= slack || (d - (r1 - r2).abs()).abs() <= slack;
    let along = if touching { r1.copysign(along) } else { along };
    let half = ((r1 - along) * (r1 + along)).max(0.0).sqrt();
    let (ex, ey) = ((c2.x - c1.x) / d, (c2.y - c1.y) / d);
    let base = Point::new(c1.x + ex * along, c1.y + ey * along);
    if half <= tol {
        vec![base]
    } else {
        vec![Point::new(base.x - ey * half, base.y + ex * half), Point::new(base.x + ey * half, base.y - ex * half)]
    }
}

/// How two shapes on one and the same circle of radius `r` meet.
fn on_one_circle(a: &Entity, b: &Entity, r: f64, tol: f64) -> Meeting {
    let (Entity::Arc { center, start: s1, end: e1, .. }, Entity::Arc { start: s2, end: e2, .. }) = (a, b) else {
        // A whole circle shares all of whatever else is on it.
        return Meeting { points: Vec::new(), overlap: true };
    };
    if r <= 0.0 {
        return Meeting::default();
    }
    let slack = (tol / r).to_degrees();
    let inside = |x: f64, s: f64, e: f64| {
        let off = (x - s).rem_euclid(360.0);
        off > slack && off < sweep(s, e) - slack
    };
    let near = |x: f64, y: f64| {
        let off = (x - y).rem_euclid(360.0);
        off.min(360.0 - off) <= slack
    };
    let overlap = inside(*s2, *s1, *e1)
        || inside(*e2, *s1, *e1)
        || inside(*s1, *s2, *e2)
        || inside(*e1, *s2, *e2)
        || (near(*s1, *s2) && near(*e1, *e2));
    if overlap {
        return Meeting { points: Vec::new(), overlap: true };
    }
    // End to end at most.
    Meeting::at(vec![center.polar(r, *s1), center.polar(r, *e1)])
}

/// Where two lines, arcs or circles meet. Points within `tol` of a shape
/// count as on it, so shapes that only just fail to touch are reported as
/// touching. A polyline meets nothing here; give its sides one at a time.
pub fn meet(a: &Entity, b: &Entity, tol: f64) -> Meeting {
    let mut meeting = match (a, b) {
        (Entity::Line { a: p, b: q }, Entity::Line { a: s, b: t }) => lines(*p, *q, *s, *t, tol),
        (Entity::Line { a: p, b: q }, round) | (round, Entity::Line { a: p, b: q }) => match circle_of(round) {
            Some((center, r)) => Meeting::at(line_circle(*p, *q, center, r, tol)),
            None => Meeting::default(),
        },
        _ => match (circle_of(a), circle_of(b)) {
            (Some((c1, r1)), Some((c2, r2))) => {
                if c1.dist(c2) <= tol && (r1 - r2).abs() <= tol {
                    on_one_circle(a, b, r1, tol)
                } else {
                    Meeting::at(circles(c1, r1, c2, r2, tol))
                }
            }
            _ => Meeting::default(),
        },
    };
    meeting.points.retain(|&p| on(a, p, tol) && on(b, p, tol));
    meeting
}

/// Where two sides of an outline that join end to end at `joint` meet
/// again. The second meeting point is worked out from the first, which is
/// known, so a side that leaves the other smoothly (a tangent arc) is not
/// mistaken for one that crosses it.
fn meet_again(a: &Entity, b: &Entity, joint: Point, tol: f64) -> Meeting {
    match (a, b) {
        (Entity::Line { a: p, b: q }, Entity::Line { a: s, b: t }) => {
            // Two straight sides from one point meet again only by running
            // back along each other.
            let far = |x: Point, y: Point| if x.dist(joint) >= y.dist(joint) { x } else { y };
            let (u, v) = (far(*p, *q), far(*s, *t));
            let (ux, uy, vx, vy) = (u.x - joint.x, u.y - joint.y, v.x - joint.x, v.y - joint.y);
            let lengths = ux.hypot(uy) * vx.hypot(vy);
            let back = lengths > 0.0 && ux * vx + uy * vy > 0.0 && (ux * vy - uy * vx).abs() <= 1e-9 * lengths;
            Meeting { points: Vec::new(), overlap: back }
        }
        (Entity::Line { a: p, b: q }, round) | (round, Entity::Line { a: p, b: q }) => {
            let Some((center, _)) = circle_of(round) else { return Meeting::default() };
            let (ux, uy) = (q.x - p.x, q.y - p.y);
            let len2 = ux * ux + uy * uy;
            if len2 == 0.0 {
                return Meeting::default();
            }
            // The chord of the circle along the line, starting at the joint.
            let t = -2.0 * ((joint.x - center.x) * ux + (joint.y - center.y) * uy) / len2;
            Meeting::at(vec![Point::new(joint.x + t * ux, joint.y + t * uy)])
        }
        _ => {
            let (Some((c1, r1)), Some((c2, r2))) = (circle_of(a), circle_of(b)) else { return Meeting::default() };
            let d = c1.dist(c2);
            if d <= tol && (r1 - r2).abs() <= tol {
                return on_one_circle(a, b, r1, tol);
            }
            // Two circles meet at a point and at its mirror image in the
            // line through their centres.
            let (ex, ey) = ((c2.x - c1.x) / d, (c2.y - c1.y) / d);
            let (wx, wy) = (joint.x - c1.x, joint.y - c1.y);
            let along = wx * ex + wy * ey;
            Meeting::at(vec![Point::new(c1.x + 2.0 * along * ex - wx, c1.y + 2.0 * along * ey - wy)])
        }
    }
}

fn grown(b: Bounds, by: f64) -> Bounds {
    Bounds { min: Point::new(b.min.x - by, b.min.y - by), max: Point::new(b.max.x + by, b.max.y + by) }
}

fn apart(a: &Bounds, b: &Bounds) -> bool {
    a.max.x < b.min.x || b.max.x < a.min.x || a.max.y < b.min.y || b.max.y < a.min.y
}

/// Whether a polyline crosses itself, touches itself or runs back along
/// itself anywhere other than where one side joins the next. Only then is
/// "the area inside" a closed one a single plain number.
pub fn meets_itself(outline: &Entity) -> bool {
    let Entity::Polyline { verts, closed } = outline else { return false };
    let sides = outline.sides();
    let n = sides.len();
    // Closer than this counts as touching: a few thousand times the
    // rounding of the arithmetic, which grows with the size of the
    // coordinates and, for a nearly flat arc, with its radius. It has to
    // stay far below the size of the outline, which may be a small thing a
    // long way from the origin.
    let size = verts.iter().fold(0.0f64, |m, v| m.max(v.p.x.abs()).max(v.p.y.abs()));
    let radius = sides.iter().filter_map(circle_of).fold(0.0f64, |m, (_, r)| m.max(r));
    let tol = 1e-12 * (size + radius);
    let lengths: Vec<f64> = sides.iter().map(Entity::length).collect();
    let boxes: Vec<Bounds> = sides.iter().map(|s| grown(s.bounds(), tol)).collect();
    for i in 0..n {
        for j in i + 1..n {
            if apart(&boxes[i], &boxes[j]) {
                continue;
            }
            // Side i runs from vertex i to vertex i + 1.
            let mut joints = Vec::new();
            if j == i + 1 {
                joints.push(verts[j].p);
            }
            if *closed && i == 0 && j == n - 1 {
                joints.push(verts[0].p);
            }
            let mut meeting = match joints.first() {
                None => meet(&sides[i], &sides[j], tol),
                Some(&joint) => meet_again(&sides[i], &sides[j], joint, tol),
            };
            // Two sides that meet again within a millionth of their length
            // of where they join are a smooth join whose ends were rounded,
            // not a crossing; nothing worth the name lies between them.
            let clear = tol.max(1e-6 * lengths[i].min(lengths[j]));
            meeting.points.retain(|&p| {
                joints.iter().all(|joint| joint.dist(p) > clear) && on(&sides[i], p, tol) && on(&sides[j], p, tol)
            });
            if !meeting.is_empty() {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Vertex;

    const TOL: f64 = 1e-9;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: p(x0, y0), b: p(x1, y1) }
    }

    fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Entity {
        Entity::Arc { center: p(x, y), radius, start, end }
    }

    fn circle(x: f64, y: f64, radius: f64) -> Entity {
        Entity::Circle { center: p(x, y), radius }
    }

    /// The meeting points, rounded and in order, so tests can list them.
    fn points(a: &Entity, b: &Entity) -> Vec<(f64, f64)> {
        let both = (meet(a, b, TOL), meet(b, a, TOL));
        let round = |m: &Meeting| {
            let mut pts: Vec<(f64, f64)> =
                m.points.iter().map(|p| ((p.x * 1e6).round() / 1e6 + 0.0, (p.y * 1e6).round() / 1e6 + 0.0)).collect();
            pts.sort_by(|a, b| a.partial_cmp(b).unwrap());
            pts
        };
        assert_eq!(round(&both.0), round(&both.1), "the order of the two shapes must not matter");
        assert_eq!(both.0.overlap, both.1.overlap);
        assert!(!both.0.overlap, "unexpected overlap");
        round(&both.0)
    }

    fn overlap(a: &Entity, b: &Entity) -> bool {
        let (m, n) = (meet(a, b, TOL), meet(b, a, TOL));
        assert_eq!(m.overlap, n.overlap);
        m.overlap
    }

    #[test]
    fn lines_cross_touch_or_miss() {
        assert_eq!(points(&line(0.0, 0.0, 10.0, 10.0), &line(0.0, 10.0, 10.0, 0.0)), [(5.0, 5.0)]);
        // the crossing has to be on both segments, ends included
        assert_eq!(points(&line(0.0, 0.0, 4.0, 4.0), &line(0.0, 10.0, 10.0, 0.0)), []);
        assert_eq!(points(&line(0.0, 0.0, 5.0, 5.0), &line(0.0, 10.0, 10.0, 0.0)), [(5.0, 5.0)]);
        assert_eq!(points(&line(0.0, 0.0, 10.0, 0.0), &line(10.0, 0.0, 10.0, 7.0)), [(10.0, 0.0)]);
        // parallel and apart
        assert_eq!(points(&line(0.0, 0.0, 10.0, 0.0), &line(0.0, 1.0, 10.0, 1.0)), []);
        // in one line: apart, end to end, overlapping
        assert_eq!(points(&line(0.0, 0.0, 10.0, 0.0), &line(11.0, 0.0, 20.0, 0.0)), []);
        assert_eq!(points(&line(0.0, 0.0, 10.0, 0.0), &line(20.0, 0.0, 10.0, 0.0)), [(10.0, 0.0)]);
        assert!(overlap(&line(0.0, 0.0, 10.0, 0.0), &line(15.0, 0.0, 5.0, 0.0)));
        assert!(overlap(&line(0.0, 0.0, 10.0, 10.0), &line(2.0, 2.0, 3.0, 3.0)));
    }

    #[test]
    fn lines_meet_circles_and_arcs() {
        let c = circle(0.0, 0.0, 5.0);
        assert_eq!(points(&line(-10.0, 3.0, 10.0, 3.0), &c), [(-4.0, 3.0), (4.0, 3.0)]);
        assert_eq!(points(&line(0.0, 3.0, 10.0, 3.0), &c), [(4.0, 3.0)]);
        assert_eq!(points(&line(-10.0, 5.0, 10.0, 5.0), &c), [(0.0, 5.0)], "a tangent touches once");
        assert_eq!(points(&line(-10.0, 5.1, 10.0, 5.1), &c), []);
        assert_eq!(points(&line(-1.0, 0.0, 1.0, 0.0), &c), [], "wholly inside");
        // only the part of the circle the arc covers counts
        let top = arc(0.0, 0.0, 5.0, 0.0, 180.0);
        assert_eq!(points(&line(-10.0, 3.0, 10.0, 3.0), &top), [(-4.0, 3.0), (4.0, 3.0)]);
        assert_eq!(points(&line(-10.0, -3.0, 10.0, -3.0), &top), []);
        assert_eq!(points(&line(3.0, -10.0, 3.0, 10.0), &top), [(3.0, 4.0)]);
        // an arc's end counts as on it
        assert_eq!(points(&line(5.0, -10.0, 5.0, 10.0), &top), [(5.0, 0.0)]);
    }

    #[test]
    fn a_line_that_touches_a_circle_meets_it_once_straight_above_the_centre() {
        // sizes that do not divide out: two crossings worked out here would be a millionth apart
        let (cx, cy, r) = (1e3 + 0.7, -2e3, 12.3);
        let top = cy + r;
        let m = meet(&line(900.0, top, 1100.0, top), &circle(cx, cy, r), 1e-9);
        assert_eq!(m.points.len(), 1, "{m:?}");
        assert_eq!(m.points[0].x, cx);
        assert!((m.points[0].y - top).abs() < 1e-12);
        // and two circles that touch meet a radius from each centre
        let m = meet(&circle(0.1, 0.0, 0.7), &circle(1.3, 0.0, 0.5), 1e-9);
        assert_eq!(m.points.len(), 1, "{m:?}");
        assert!((m.points[0].x - 0.8).abs() < 1e-15 && m.points[0].y == 0.0, "{m:?}");
    }

    #[test]
    fn circles_and_arcs_meet_each_other() {
        let a = circle(0.0, 0.0, 5.0);
        assert_eq!(points(&a, &circle(6.0, 0.0, 5.0)), [(3.0, -4.0), (3.0, 4.0)]);
        assert_eq!(points(&a, &circle(10.0, 0.0, 5.0)), [(5.0, 0.0)], "touching from outside");
        assert_eq!(points(&a, &circle(2.0, 0.0, 3.0)), [(5.0, 0.0)], "touching from inside");
        assert_eq!(points(&a, &circle(11.0, 0.0, 5.0)), []);
        assert_eq!(points(&a, &circle(1.0, 0.0, 2.0)), [], "one inside the other");
        assert_eq!(points(&a, &circle(0.0, 0.0, 2.0)), [], "same centre");
        assert_eq!(points(&a, &arc(6.0, 0.0, 5.0, 90.0, 180.0)), [(3.0, 4.0)]);
        assert_eq!(points(&arc(0.0, 0.0, 5.0, 270.0, 0.0), &arc(6.0, 0.0, 5.0, 90.0, 180.0)), []);
        // on one and the same circle
        assert!(overlap(&a, &circle(0.0, 0.0, 5.0)));
        assert!(overlap(&a, &arc(0.0, 0.0, 5.0, 10.0, 20.0)));
        assert!(overlap(&arc(0.0, 0.0, 5.0, 0.0, 90.0), &arc(0.0, 0.0, 5.0, 45.0, 180.0)));
        assert!(overlap(&arc(0.0, 0.0, 5.0, 0.0, 90.0), &arc(0.0, 0.0, 5.0, 0.0, 180.0)));
        assert!(overlap(&arc(0.0, 0.0, 5.0, 0.0, 90.0), &arc(0.0, 0.0, 5.0, 0.0, 90.0)));
        assert!(overlap(&arc(0.0, 0.0, 5.0, 350.0, 20.0), &arc(0.0, 0.0, 5.0, 10.0, 40.0)));
        assert_eq!(points(&arc(0.0, 0.0, 5.0, 0.0, 90.0), &arc(0.0, 0.0, 5.0, 100.0, 180.0)), []);
        assert_eq!(points(&arc(0.0, 0.0, 5.0, 0.0, 90.0), &arc(0.0, 0.0, 5.0, 90.0, 180.0)), [(0.0, 5.0)]);
        // two half circles: end to end at both ends
        assert_eq!(
            points(&arc(0.0, 0.0, 5.0, 0.0, 180.0), &arc(0.0, 0.0, 5.0, 180.0, 0.0)),
            [(-5.0, 0.0), (5.0, 0.0)]
        );
        // polylines are not looked into
        let square = Entity::straight(vec![p(-9.0, -9.0), p(9.0, -9.0), p(9.0, 9.0)], true);
        assert!(meet(&square, &line(0.0, -20.0, 0.0, 20.0), TOL).is_empty());
    }

    fn outline(verts: &[(f64, f64, f64)], closed: bool) -> Entity {
        Entity::Polyline { verts: verts.iter().map(|&(x, y, bulge)| Vertex { p: p(x, y), bulge }).collect(), closed }
    }

    #[test]
    fn plain_outlines_do_not_meet_themselves() {
        // rectangle, the plate's slot, a circle as two half circles
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 5.0, 0.0), (0.0, 5.0, 0.0)], true)));
        assert!(!meets_itself(&outline(&[(90.0, 17.0, 0.0), (150.0, 17.0, 1.0), (150.0, 33.0, 0.0), (90.0, 33.0, 1.0)], true)));
        assert!(!meets_itself(&outline(&[(-5.0, 0.0, 1.0), (5.0, 0.0, 1.0)], true)));
        // a D: a chord and an arc back; a lens: two arcs
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.5)], true)));
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 0.3), (10.0, 0.0, 0.6)], true)));
        // a rounded rectangle: every arc leaves its neighbours smoothly
        let rounded = outline(
            &[
                (2.0, 0.0, 0.0),
                (8.0, 0.0, 0.41421356237309503),
                (10.0, 2.0, 0.0),
                (10.0, 4.0, 0.41421356237309503),
                (8.0, 6.0, 0.0),
                (2.0, 6.0, 0.41421356237309503),
                (0.0, 4.0, 0.0),
                (0.0, 2.0, 0.41421356237309503),
            ],
            true,
        );
        assert!(!meets_itself(&rounded));
        // the same far from the origin and very large, where rounding is coarser
        for (shift, grow) in [(1e6, 1.0), (0.0, 1e5), (-3e5, 1e-3)] {
            let Entity::Polyline { verts, .. } = &rounded else { unreachable!() };
            let moved: Vec<(f64, f64, f64)> =
                verts.iter().map(|v| (v.p.x * grow + shift, v.p.y * grow - shift, v.bulge)).collect();
            assert!(!meets_itself(&outline(&moved, true)), "shift {shift} grow {grow}");
        }
        // an S of two arcs that follow on from each other, and a nearly flat arc after a line
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 1.0), (10.0, 0.0, -1.0), (20.0, 0.0, 0.0)], false)));
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 1e-7), (20.0, 0.0, 0.0), (10.0, 30.0, 0.0)], true)));
        // other things are not outlines
        assert!(!meets_itself(&circle(0.0, 0.0, 5.0)));
    }

    #[test]
    fn outlines_that_cross_touch_or_double_back_are_found() {
        // a bow tie
        assert!(meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 10.0, 0.0), (10.0, 0.0, 0.0), (0.0, 10.0, 0.0)], true)));
        // the same four points in order round are fine
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0), (0.0, 10.0, 0.0)], true)));
        // open, crossing its own first side
        assert!(meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 5.0, 0.0), (5.0, -5.0, 0.0)], false)));
        // back along the side just drawn
        assert!(meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (5.0, 0.0, 0.0), (5.0, 5.0, 0.0)], true)));
        // a corner touching the middle of another side
        assert!(meets_itself(&outline(
            &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0), (5.0, 0.0, 0.0), (0.0, 10.0, 0.0)],
            true
        )));
        // two loops through one point
        assert!(meets_itself(&outline(
            &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0), (0.0, 0.0, 0.0), (-10.0, 0.0, 0.0), (-10.0, -10.0, 0.0)],
            true
        )));
        // an arc that curls round and cuts the side it started from
        assert!(meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, -3.0), (5.0, 2.0, 0.0), (2.0, 1.0, 0.0)], true)));
        // the same arc turning the other way stays clear of it
        assert!(!meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 3.0), (5.0, 2.0, 0.0), (2.0, 1.0, 0.0)], true)));
        // an arc that sags across the straight side opposite
        assert!(meets_itself(&outline(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 2.0, -1.0), (0.0, 2.0, 0.0)], true)));
        // a half circle, then an arc that cuts back through it lower down
        assert!(meets_itself(&outline(&[(0.0, 0.0, 1.0), (10.0, 0.0, 0.1), (5.0, -8.0, 0.0), (-5.0, -8.0, 0.0)], true)));
        // the same arc there and back
        assert!(meets_itself(&outline(&[(0.0, 0.0, 0.5), (10.0, 0.0, -0.5)], true)));
    }

    /// Numbers from 0 up to 1, the same every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    #[test]
    fn rounded_rectangles_of_any_size_and_place_are_plain() {
        let mut dice = Dice(7);
        let quarter = 2f64.sqrt() - 1.0;
        for round in 0..3000 {
            // sizes from thousandths to millions, anywhere within a million of the origin
            let size = 10f64.powf(dice.roll() * 9.0 - 3.0);
            let (w, h) = (size * (0.2 + dice.roll()), size * (0.2 + dice.roll()));
            let r = w.min(h) * (0.01 + 0.48 * dice.roll());
            let (x, y) = ((dice.roll() - 0.5) * 2e6, (dice.roll() - 0.5) * 2e6);
            let mut verts = vec![
                (x + r, y, 0.0),
                (x + w - r, y, quarter),
                (x + w, y + r, 0.0),
                (x + w, y + h - r, quarter),
                (x + w - r, y + h, 0.0),
                (x + r, y + h, quarter),
                (x, y + h - r, 0.0),
                (x, y + r, quarter),
            ];
            // half the time drawn the other way round
            if round % 2 == 1 {
                verts.reverse();
                let n = verts.len();
                let bulges: Vec<f64> = (0..n).map(|i| -verts[(i + 1) % n].2).collect();
                for (v, b) in verts.iter_mut().zip(bulges) {
                    v.2 = b;
                }
            }
            assert!(!meets_itself(&outline(&verts, true)), "round {round}: {verts:?}");
        }
    }

    #[test]
    fn points_in_order_round_a_circle_are_plain_and_out_of_order_cross() {
        let mut dice = Dice(11);
        for round in 0..3000 {
            let n = 3 + (dice.roll() * 8.0) as usize;
            let size = 10f64.powf(dice.roll() * 6.0 - 2.0);
            let (cx, cy) = ((dice.roll() - 0.5) * 1e4, (dice.roll() - 0.5) * 1e4);
            // one point in each equal slice of the circle, clear of the slice's edges
            let at = |i: usize, jitter: f64| {
                let a = (i as f64 + 0.2 + 0.6 * jitter) / n as f64 * 360.0;
                p(cx, cy).polar(size, a)
            };
            // sides bowed a little either way: outwards, or inwards by less than would reach the next side
            let mut verts: Vec<(f64, f64, f64)> = (0..n)
                .map(|i| {
                    let q = at(i, dice.roll());
                    (q.x, q.y, if dice.roll() < 0.3 { 0.0 } else { dice.roll() * 0.4 - 0.05 })
                })
                .collect();
            assert!(!meets_itself(&outline(&verts, true)), "round {round}: {verts:?}");
            // swapping two neighbours makes two sides cross (with four points or more)
            if n >= 4 {
                let i = (dice.roll() * (n - 1) as f64) as usize;
                verts.swap(i, i + 1);
                for v in verts.iter_mut() {
                    v.2 = 0.0;
                }
                assert!(meets_itself(&outline(&verts, true)), "round {round}: {verts:?}");
            }
        }
    }
}
