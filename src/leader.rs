//! Where the arrow of a leader is on the shape it points at, and where it
//! goes when the shape changes.
//!
//! A leader is a line with an arrowhead on a shape, one or two bends, and
//! a note at its other end (`dimension::leader_layout` draws it). The
//! arrow point is kept as a place on the outline of the shape: on which
//! side of it, and how far along that side (`Spot`). When the shape has
//! been moved, scaled, stretched or cut, `went` says where that place is
//! now, and the whole leader goes along by as much.

use crate::drawing::Entity;
use crate::geom::{Point, angle_in_sweep, sweep};

/// A place on the outline of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Which side of the shape, as `Entity::sides` counts them: 0 for a
    /// line, an arc or a circle.
    pub side: usize,
    /// How far along the side: of a line the part of the way from its
    /// first end to its second; of an arc the part of the way round from
    /// its start, counterclockwise; of a circle the part of a full turn
    /// from +X.
    pub part: f64,
}

/// What became of the arrow point of a leader when its shape changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Went {
    /// It is where it was.
    Stays,
    /// The shape was moved as a whole, by this much, and the point with it.
    By(Point),
    /// It is here now.
    To(Point),
}

/// How near to a shape a point is taken to be on it: a rounding or two of
/// the numbers the shape is made of.
pub fn near(shape: &Entity) -> f64 {
    let b = shape.bounds();
    1e-9 * (1.0 + b.min.x.abs().max(b.max.x.abs()) + b.min.y.abs().max(b.max.y.abs()))
}

fn along(a: Point, b: Point, part: f64) -> Point {
    if part <= 0.0 {
        a
    } else if part >= 1.0 {
        b
    } else {
        Point::new(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part)
    }
}

/// The point of a line, an arc or a circle nearest to `p`, and how far
/// along it that is.
fn on_side(side: &Entity, p: Point) -> Option<(Point, f64)> {
    match side {
        Entity::Line { a, b } => {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let long = dx * dx + dy * dy;
            if long == 0.0 {
                return Some((*a, 0.0));
            }
            let part = (((p.x - a.x) * dx + (p.y - a.y) * dy) / long).clamp(0.0, 1.0);
            Some((along(*a, *b, part), part))
        }
        Entity::Circle { center, radius } => {
            let angle = if p == *center { 0.0 } else { center.angle_to(p) };
            Some((center.polar(*radius, angle), angle / 360.0))
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            if p != *center {
                let angle = center.angle_to(p);
                if angle_in_sweep(angle, *start, *end) {
                    return Some((center.polar(*radius, angle), (sweep(*start, angle) % 360.0) / sweep(*start, *end)));
                }
            }
            Some(if p.dist(*from) <= p.dist(*to) { (*from, 0.0) } else { (*to, 1.0) })
        }
        _ => None,
    }
}

/// The point of the outline of `shape` nearest to `p`, and where on the
/// outline that is. A `p` that is on the outline already, to within a
/// rounding, is that point itself: a snapped or a typed point is kept to
/// the bit. Nothing for what has no outline to point at: a dimension, a
/// text, a hatch, another leader.
pub fn nearest(shape: &Entity, p: Point) -> Option<(Point, Spot)> {
    if shape.annotates() {
        return None;
    }
    let mut best: Option<(Point, Spot, f64)> = None;
    for (side, outline) in shape.sides().iter().enumerate() {
        let Some((on, part)) = on_side(outline, p) else { continue };
        let far = on.dist(p);
        if best.is_none_or(|(.., least)| far < least) {
            best = Some((on, Spot { side, part }, far));
        }
    }
    let (on, spot, far) = best?;
    Some((if far <= near(shape) { p } else { on }, spot))
}

/// The point of the outline of `shape` at `spot`, if it has that side.
pub fn at(shape: &Entity, spot: Spot) -> Option<Point> {
    match shape.sides().get(spot.side)? {
        Entity::Line { a, b } => Some(along(*a, *b, spot.part)),
        Entity::Circle { center, radius } => Some(center.polar(*radius, spot.part * 360.0)),
        Entity::Arc { center, radius, start, end, from, to } => Some(if spot.part <= 0.0 {
            *from
        } else if spot.part >= 1.0 {
            *to
        } else {
            center.polar(*radius, start + sweep(*start, *end) * spot.part)
        }),
        _ => None,
    }
}

/// Of several numbers that are one number but for a rounding, the one
/// that is written shortest: the 10 a shape was moved by, and not the
/// 10.000000000000002 that two of its coordinates happen to differ by.
fn plainest(found: &[f64]) -> f64 {
    let written = |v: &f64| format!("{v}").len();
    found.iter().copied().min_by_key(|v| written(v)).unwrap_or(0.0)
}

/// By how much `was` has been moved to make `now`, if `now` is `was` moved
/// as a whole and nothing else.
pub fn shift(was: &Entity, now: &Entity) -> Option<Point> {
    let pairs: Vec<(Point, Point)> = match (was, now) {
        (Entity::Line { a, b }, Entity::Line { a: a1, b: b1 }) => vec![(*a, *a1), (*b, *b1)],
        (Entity::Circle { center, radius }, Entity::Circle { center: c1, radius: r1 }) if radius == r1 => vec![(*center, *c1)],
        (Entity::Arc { center, radius, start, end, from, to }, Entity::Arc { center: c1, radius: r1, start: s1, end: e1, from: f1, to: t1 })
            if radius == r1 && start == s1 && end == e1 =>
        {
            vec![(*center, *c1), (*from, *f1), (*to, *t1)]
        }
        (Entity::Polyline { verts, closed }, Entity::Polyline { verts: v1, closed: c1 })
            if closed == c1 && verts.len() == v1.len() && verts.iter().zip(v1).all(|(v, w)| v.bulge == w.bulge) =>
        {
            verts.iter().zip(v1).map(|(v, w)| (v.p, w.p)).collect()
        }
        _ => return None,
    };
    let (xs, ys): (Vec<f64>, Vec<f64>) = pairs.iter().map(|(p, q)| (q.x - p.x, q.y - p.y)).unzip();
    let by = Point::new(plainest(&xs), plainest(&ys));
    let slack = near(was).max(near(now));
    pairs.iter().all(|(p, q)| (q.x - p.x - by.x).abs() <= slack && (q.y - p.y - by.y).abs() <= slack).then_some(by)
}

/// Whether `after` is `before` cut short or carried on: on the same line
/// or the same circle, with one of its ends where it was.
fn cut(before: &Entity, after: &Entity) -> bool {
    match (before, after) {
        (Entity::Line { a, b }, Entity::Line { a: a1, b: b1 }) => {
            let whole = Entity::Line { a: *a, b: *b };
            let slack = near(&whole).max(near(after));
            // How far a point is from the line carried on both ways.
            let off = |p: Point| {
                let long = a.dist(*b);
                if long == 0.0 { p.dist(*a) } else { (((p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)) / long).abs() }
            };
            (a == a1 && off(*b1) <= slack) || (b == b1 && off(*a1) <= slack)
        }
        (Entity::Arc { center, radius, from, to, .. }, Entity::Arc { center: c1, radius: r1, from: f1, to: t1, .. }) => {
            center == c1 && radius == r1 && (from == f1 || to == t1)
        }
        _ => false,
    }
}

/// Where the arrow point `tip`, which was at `spot` on the shape `was`,
/// is now that the shape is `now`.
///
/// - A shape moved as a whole takes it along by as much.
/// - A side that is as it was, or that was cut short or carried on and
///   still has the point, leaves it where it is; cut away from under the
///   point, it leaves it on the new end.
/// - Otherwise the point is as far along its side as it was: a circle
///   made larger has it as far round, a line with one end pulled away as
///   far along in proportion.
/// - A shape made over into another (a corner of a polyline rounded, a
///   circle cut to an arc) keeps the point where it is if that is still
///   on it, and otherwise has it on the nearest point of what it is now.
pub fn went(was: &Entity, now: &Entity, spot: Spot, tip: Point) -> Went {
    if was == now {
        return Went::Stays;
    }
    if let Some(by) = shift(was, now) {
        return Went::By(by);
    }
    let (old, new) = (was.sides(), now.sides());
    if std::mem::discriminant(was) == std::mem::discriminant(now) && old.len() == new.len() {
        if let (Some(before), Some(after)) = (old.get(spot.side), new.get(spot.side)) {
            if before == after {
                return Went::Stays;
            }
            if cut(before, after) {
                return match on_side(after, tip) {
                    Some((on, _)) if on.dist(tip) > near(after) => Went::To(on),
                    _ => Went::Stays,
                };
            }
            if let Some(p) = at(now, spot) {
                return Went::To(p);
            }
        }
    }
    match nearest(now, tip) {
        Some((on, _)) if on != tip => Went::To(on),
        _ => Went::Stays,
    }
}

/// Why `points` cannot be the points of a leader, if they cannot: it
/// takes an arrow point and at least one more, each off the one before.
pub fn fault(points: &[Point]) -> Option<&'static str> {
    if points.len() < 2 {
        return Some("A leader needs a second point: the arrow point alone gives no line to draw and no place for the note.");
    }
    points.windows(2).any(|pair| pair[0] == pair[1]).then_some("Two points of a leader that follow each other are one point: there is no line between them.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Vertex;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn close(a: Point, b: Point) -> bool {
        a.dist(b) < 1e-9
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::straight(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], true)
    }

    #[test]
    fn the_arrow_lands_on_the_nearest_point_of_the_outline() {
        // a line: the foot of the point, or the end past which it lies
        let line = Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) };
        assert_eq!(nearest(&line, p(25.0, 7.0)), Some((p(25.0, 0.0), Spot { side: 0, part: 0.25 })));
        assert_eq!(nearest(&line, p(120.0, 7.0)), Some((p(100.0, 0.0), Spot { side: 0, part: 1.0 })));
        // a circle: where the way from the centre to the point meets it
        let circle = Entity::Circle { center: p(46.0, 0.0), radius: 4.0 };
        let (on, spot) = nearest(&circle, p(46.0, 9.0)).unwrap();
        assert_eq!((on, spot), (p(46.0, 4.0), Spot { side: 0, part: 0.25 }));
        let (on, _) = nearest(&circle, p(50.0, 4.0)).unwrap();
        assert!(close(on, p(46.0 + 8f64.sqrt(), 8f64.sqrt())), "{on:?}");
        // an arc: on it where the point is within its sweep, else its nearer end
        let arc = Entity::arc(p(0.0, 0.0), 10.0, 0.0, 90.0);
        assert_eq!(nearest(&arc, p(0.0, 30.0)).unwrap().1, Spot { side: 0, part: 1.0 });
        let (on, spot) = nearest(&arc, p(20.0, 20.0)).unwrap();
        assert!(close(on, p(50f64.sqrt(), 50f64.sqrt())) && (spot.part - 0.5).abs() < 1e-12, "{on:?} {spot:?}");
        assert_eq!(nearest(&arc, p(5.0, -20.0)).unwrap(), (p(10.0, 0.0), Spot { side: 0, part: 0.0 }));
        // a polyline: the nearest of its sides, counted from 0
        let plate = rect(0.0, 0.0, 60.0, 40.0);
        assert_eq!(nearest(&plate, p(63.0, 10.0)), Some((p(60.0, 10.0), Spot { side: 1, part: 0.25 })));
        // a point that is on the outline is that point, to the bit
        let slant = Entity::Line { a: p(0.0, 0.0), b: p(3.0, 1.0) };
        assert_eq!(nearest(&slant, p(0.3, 0.1)).unwrap().0, p(0.3, 0.1));
        // every spot gives its point back
        for (shape, from) in [(&line, p(25.0, 7.0)), (&circle, p(50.0, 4.0)), (&arc, p(20.0, 20.0)), (&plate, p(63.0, 10.0))] {
            let (on, spot) = nearest(shape, from).unwrap();
            assert!(close(at(shape, spot).unwrap(), on), "{shape:?}");
        }
        // what is written or measured has no outline for an arrow
        let text = Entity::Text { at: p(0.0, 0.0), height: 3.5, angle: 0.0, justify: crate::text::Justify::Left, lines: vec!["A".to_string()] };
        assert_eq!(nearest(&text, p(1.0, 1.0)), None);
    }

    #[test]
    fn a_shape_moved_as_a_whole_takes_the_arrow_along_by_as_much() {
        let circle = Entity::Circle { center: p(46.0, 0.0), radius: 4.0 };
        let (tip, spot) = nearest(&circle, p(50.0, 4.0)).unwrap();
        let moved = Entity::Circle { center: p(36.0, 0.0), radius: 4.0 };
        // by 10 to the left and not at all upwards, to the bit
        assert_eq!(went(&circle, &moved, spot, tip), Went::By(p(-10.0, 0.0)));
        // a polyline whose corners are no round numbers still went by a round one
        let odd = Entity::straight(vec![p(0.1, 0.2), p(48.82842712474619, 0.7), p(3.3, 9.9)], true);
        let Entity::Polyline { verts, .. } = &odd else { panic!() };
        let there = Entity::Polyline { verts: verts.iter().map(|v| Vertex { p: p(v.p.x - 10.0, v.p.y + 0.3), bulge: 0.0 }).collect(), closed: true };
        assert_eq!(shift(&odd, &there), Some(p(-10.0, 0.3)));
        // a circle made larger where it is has not been moved
        assert_eq!(shift(&circle, &Entity::Circle { center: p(46.0, 0.0), radius: 5.0 }), None);
        assert_eq!(went(&circle, &circle, spot, tip), Went::Stays);
    }

    #[test]
    fn a_shape_that_changes_size_keeps_the_arrow_as_far_along_it() {
        // a hole scaled about its centre: as far round, on the larger circle
        let circle = Entity::Circle { center: p(46.0, 0.0), radius: 4.0 };
        let (tip, spot) = nearest(&circle, p(46.0, 9.0)).unwrap();
        assert_eq!(went(&circle, &Entity::Circle { center: p(46.0, 0.0), radius: 5.0 }, spot, tip), Went::To(p(46.0, 5.0)));
        // a line with one end pulled away: as far along in proportion
        let line = Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) };
        let (tip, spot) = nearest(&line, p(25.0, 0.0)).unwrap();
        assert_eq!(went(&line, &Entity::Line { a: p(0.0, 0.0), b: p(100.0, 40.0) }, spot, tip), Went::To(p(25.0, 10.0)));
        // a plate stretched by its right side: the arrow on that side goes with it
        let plate = rect(0.0, 0.0, 60.0, 40.0);
        let (tip, spot) = nearest(&plate, p(60.0, 10.0)).unwrap();
        assert_eq!(went(&plate, &rect(0.0, 0.0, 72.0, 40.0), spot, tip), Went::To(p(72.0, 10.0)));
        // and one on the left side, which is as it was, stays to the bit
        let (tip, spot) = nearest(&plate, p(0.0, 13.7)).unwrap();
        assert_eq!(went(&plate, &rect(0.0, 0.0, 72.0, 40.0), spot, tip), Went::Stays);
    }

    #[test]
    fn a_line_cut_short_or_carried_on_leaves_the_arrow_unless_it_is_cut_away() {
        let line = Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) };
        let (tip, spot) = nearest(&line, p(40.0, 0.0)).unwrap();
        // trimmed beyond the arrow, and extended: it stays where it is
        assert_eq!(went(&line, &Entity::Line { a: p(0.0, 0.0), b: p(60.0, 0.0) }, spot, tip), Went::Stays);
        assert_eq!(went(&line, &Entity::Line { a: p(0.0, 0.0), b: p(130.0, 0.0) }, spot, tip), Went::Stays);
        // trimmed from under it: the arrow is on the new end
        assert_eq!(went(&line, &Entity::Line { a: p(0.0, 0.0), b: p(30.0, 0.0) }, spot, tip), Went::To(p(30.0, 0.0)));
        // an arc trimmed likewise
        let arc = Entity::arc(p(0.0, 0.0), 10.0, 0.0, 180.0);
        let (tip, spot) = nearest(&arc, p(0.0, 20.0)).unwrap();
        let Entity::Arc { from, .. } = arc else { panic!() };
        let shorter = Entity::Arc { center: p(0.0, 0.0), radius: 10.0, start: 0.0, end: 120.0, from, to: p(0.0, 0.0).polar(10.0, 120.0) };
        assert_eq!(went(&arc, &shorter, spot, tip), Went::Stays);
        let cut_off = Entity::Arc { center: p(0.0, 0.0), radius: 10.0, start: 0.0, end: 60.0, from, to: p(0.0, 0.0).polar(10.0, 60.0) };
        assert_eq!(went(&arc, &cut_off, spot, tip), Went::To(p(0.0, 0.0).polar(10.0, 60.0)));
    }

    #[test]
    fn a_shape_made_over_keeps_the_arrow_where_it_is_or_on_the_nearest_point() {
        // a corner of the plate cut off: the plate has five corners now
        let plate = rect(0.0, 0.0, 60.0, 40.0);
        let cornered = Entity::straight(vec![p(0.0, 0.0), p(50.0, 0.0), p(60.0, 10.0), p(60.0, 40.0), p(0.0, 40.0)], true);
        // an arrow on the bottom side, clear of the corner, stays
        let (tip, spot) = nearest(&plate, p(20.0, 0.0)).unwrap();
        assert_eq!(went(&plate, &cornered, spot, tip), Went::Stays);
        // one on the corner that is gone lands on the cut
        let (tip, spot) = nearest(&plate, p(60.0, 0.0)).unwrap();
        assert_eq!(went(&plate, &cornered, spot, tip), Went::To(p(55.0, 5.0)));
        // a circle cut to an arc that still has the spot
        let circle = Entity::Circle { center: p(0.0, 0.0), radius: 10.0 };
        let (tip, spot) = nearest(&circle, p(0.0, 20.0)).unwrap();
        assert_eq!(went(&circle, &Entity::arc(p(0.0, 0.0), 10.0, 0.0, 180.0), spot, tip), Went::Stays);
    }

    #[test]
    fn a_leader_takes_two_points_that_are_apart() {
        assert!(fault(&[p(0.0, 0.0)]).unwrap().starts_with("A leader needs a second point"));
        assert!(fault(&[p(0.0, 0.0), p(5.0, 5.0), p(5.0, 5.0)]).is_some());
        assert_eq!(fault(&[p(0.0, 0.0), p(5.0, 5.0), p(9.0, 5.0)]), None);
    }
}
