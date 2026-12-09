//! Break: a line or an arc cut in two at a point, or a piece taken out of
//! a line, an arc or a circle between two points.
//!
//! A point given for a break that is on the object, to within the rounding
//! of numbers its size, becomes the new end as it stands: an end broken at
//! 40,0, or at a point an `int` snap gave, is that very point. A point off
//! the object stands for the point of the object nearest it. The pieces
//! keep everything else the object had: the far end of a line, the centre
//! and radius of an arc.
//!
//! Nothing here changes the drawing. `split` says what the object would
//! become, or why it cannot be broken there.

use crate::drawing::Entity;
use crate::geom::{Point, fmt_point_exact, sweep};
use crate::intersect::extent;

/// A point given for a break and the point of the object it stands for,
/// which is the same point when that is on the object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub given: Point,
    pub on: Point,
}

/// What a break makes of an object.
#[derive(Debug, PartialEq)]
pub struct Change {
    /// What the object becomes: the piece that has its start, or what is
    /// left of a circle.
    pub kept: Entity,
    /// The piece beyond the break, when there are two pieces.
    pub far: Option<Entity>,
    /// The piece taken out, when the break is between two points.
    pub gone: Option<Entity>,
    /// Where it is broken, in the order the points were given: one place,
    /// or the two ends of the piece taken out.
    pub at: Vec<Spot>,
}

/// Why an object cannot be broken as asked.
#[derive(Debug, PartialEq)]
pub enum Why {
    /// It is a polyline.
    Outline,
    /// A circle and one point.
    Whole,
    /// The point given is the centre of the arc or circle.
    Center(Point),
    /// The one place to break at is an end of the object.
    AtEnd(Spot),
    /// The two points take in the object from end to end.
    All,
    /// A circle and two points that stand for one point of it.
    Same(Point),
}

impl Why {
    /// The message, for the object numbered `number` of kind `kind`.
    pub fn text(&self, number: usize, kind: &str) -> String {
        let it = format!("object {number} ({kind})");
        let text = match self {
            Why::Outline => {
                format!("Object {number} ({kind}) cannot be broken: break cuts lines, arcs and circles. Explode it first, then break the side.")
            }
            Why::Whole => format!(
                "Object {number} ({kind}) cannot be broken at one point: it would still be the whole circle. Give a second point, and the piece counterclockwise from the first to the second is taken out."
            ),
            Why::Center(p) => format!("{} is the center of {it}, as near one point of it as another; give a point on it.", fmt_point_exact(*p)),
            Why::AtEnd(spot) if spot.given == spot.on => {
                format!("{} is an end of {it}, and a break there cuts nothing off.", fmt_point_exact(spot.on))
            }
            Why::AtEnd(spot) => format!(
                "The point of {it} nearest {} is its end at {}, and a break there cuts nothing off.",
                fmt_point_exact(spot.given),
                fmt_point_exact(spot.on)
            ),
            Why::All => format!("Those two points take in the whole of {it}, from end to end; delete takes an object out whole."),
            Why::Same(on) => format!(
                "Both points are at {} on {it}; the piece of a circle that is taken out lies between two different points.",
                fmt_point_exact(*on)
            ),
        };
        text + " Nothing changed."
    }
}

/// How near a point has to be to an object to count as on it: a few steps
/// of numbers as large as the object has.
fn rounding(shape: &Entity) -> f64 {
    16.0 * f64::EPSILON * extent(shape)
}

/// A place on a line or an arc: the point, and how far along it is, from 0
/// at the start to 1 at the end.
#[derive(Clone, Copy)]
struct Place {
    spot: Spot,
    along: f64,
}

/// The place on the line from `a` to `b` that `p` stands for.
fn on_line(a: Point, b: Point, p: Point, tol: f64) -> Place {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let uu = ux * ux + uy * uy;
    let dot = (p.x - a.x) * ux + (p.y - a.y) * uy;
    let along = dot / uu;
    let on = if along <= 0.0 {
        a
    } else if along >= 1.0 {
        b
    } else if (ux * (p.y - a.y) - uy * (p.x - a.x)).abs() / uu.sqrt() <= tol {
        p
    } else if uy == 0.0 {
        Point::new(p.x, a.y)
    } else if ux == 0.0 {
        Point::new(a.x, p.y)
    } else {
        // Multiplied before the one division, so that a point square to a
        // round place on the line comes to that place.
        Point::new(a.x + ux * dot / uu, a.y + uy * dot / uu)
    };
    let (on, along) = if on.dist(a) <= tol {
        (a, 0.0)
    } else if on.dist(b) <= tol {
        (b, 1.0)
    } else {
        (on, along)
    };
    Place { spot: Spot { given: p, on }, along }
}

/// The point of the circle that `p` stands for: itself if it is on the
/// circle, or else the point straight out or in from it. `None` for the
/// centre.
fn on_circle(center: Point, radius: f64, p: Point, tol: f64) -> Option<Point> {
    let (dx, dy) = (p.x - center.x, p.y - center.y);
    let d = dx.hypot(dy);
    if d == 0.0 {
        return None;
    }
    if (d - radius).abs() <= tol {
        return Some(p);
    }
    // Level with the centre or straight above it, the point is the radius
    // away to the last bit.
    let out = |along: f64, across: f64| if across == 0.0 { radius * along.signum() } else { along * radius / d };
    Some(Point::new(center.x + out(dx, dy), center.y + out(dy, dx)))
}

/// The arc about `center` counterclockwise from `from` to `to`, at the
/// angles `start` and `end`.
fn arc(center: Point, radius: f64, (start, from): (f64, Point), (end, to): (f64, Point)) -> Entity {
    Entity::Arc { center, radius, start, end, from, to }
}

/// Whether a piece is one: a line of some length, an arc of some turn.
fn real(piece: &Entity) -> bool {
    match piece {
        Entity::Line { a, b } => a != b,
        Entity::Arc { start, end, from, to, .. } => start != end && from != to,
        _ => true,
    }
}

/// `entity` broken at the point `first` stands for, or with `second` with
/// the piece between the two points taken out. A second point that stands
/// for the same place as the first breaks at that one place. Of a circle,
/// the piece counterclockwise from the first point to the second is taken
/// out.
pub fn split(entity: &Entity, first: Point, second: Option<Point>) -> Result<Change, Why> {
    let tol = rounding(entity);
    match *entity {
        // A dimension or a text is refused by the command before it asks here.
        Entity::Polyline { .. } | Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => Err(Why::Outline),
        Entity::Circle { center, radius } => {
            let one = on_circle(center, radius, first, tol).ok_or(Why::Center(first))?;
            let Some(second) = second else { return Err(Why::Whole) };
            let two = on_circle(center, radius, second, tol).ok_or(Why::Center(second))?;
            let (opens, closes) = ((center.angle_to(one), one), (center.angle_to(two), two));
            if one.dist(two) <= tol || opens.0 == closes.0 {
                return Err(Why::Same(one));
            }
            Ok(Change {
                kept: arc(center, radius, closes, opens),
                far: None,
                gone: Some(arc(center, radius, opens, closes)),
                at: vec![Spot { given: first, on: one }, Spot { given: second, on: two }],
            })
        }
        Entity::Line { a, b } => {
            let one = on_line(a, b, first, tol);
            let two = second.map(|second| on_line(a, b, second, tol)).filter(|two| two.spot.on.dist(one.spot.on) > tol);
            let line = |a: Point, b: Point| Entity::Line { a, b };
            let Some(two) = two else {
                if one.along <= 0.0 || one.along >= 1.0 {
                    return Err(Why::AtEnd(one.spot));
                }
                let at = one.spot.on;
                return Ok(Change { kept: line(a, at), far: Some(line(at, b)), gone: None, at: vec![one.spot] });
            };
            let (lo, hi) = if one.along <= two.along { (one, two) } else { (two, one) };
            let (from, to) = (lo.spot.on, hi.spot.on);
            let (kept, far) = match (lo.along <= 0.0, hi.along >= 1.0) {
                (true, true) => return Err(Why::All),
                (true, false) => (line(to, b), None),
                (false, true) => (line(a, from), None),
                (false, false) => (line(a, from), Some(line(to, b))),
            };
            Ok(Change { kept, far, gone: Some(line(from, to)), at: vec![one.spot, two.spot] })
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            let turn = sweep(start, end);
            // A place on the arc with the angle it is at: an end of the
            // arc for a point that is off the end.
            let place = |p: Point| -> Result<(Place, f64), Why> {
                let on = on_circle(center, radius, p, tol).ok_or(Why::Center(p))?;
                let deg = center.angle_to(on);
                let off = (deg - start).rem_euclid(360.0);
                let past = off >= turn;
                let (on, deg, along) = if on.dist(from) <= tol || (past && on.dist(from) <= on.dist(to)) {
                    (from, start, 0.0)
                } else if on.dist(to) <= tol || past {
                    (to, end, 1.0)
                } else {
                    (on, deg, off / turn)
                };
                Ok((Place { spot: Spot { given: p, on }, along }, deg))
            };
            let one = place(first)?;
            let two = match second {
                Some(second) => Some(place(second)?).filter(|two| two.0.spot.on.dist(one.0.spot.on) > tol),
                None => None,
            };
            let (first_end, last_end) = ((start, from), (end, to));
            let end_at = |(place, deg): (Place, f64)| (deg, place.spot.on);
            let change = match two {
                None => {
                    if one.0.along <= 0.0 || one.0.along >= 1.0 {
                        return Err(Why::AtEnd(one.0.spot));
                    }
                    Change {
                        kept: arc(center, radius, first_end, end_at(one)),
                        far: Some(arc(center, radius, end_at(one), last_end)),
                        gone: None,
                        at: vec![one.0.spot],
                    }
                }
                Some(two) => {
                    let (lo, hi) = if one.0.along <= two.0.along { (one, two) } else { (two, one) };
                    let (kept, far) = match (lo.0.along <= 0.0, hi.0.along >= 1.0) {
                        (true, true) => return Err(Why::All),
                        (true, false) => (arc(center, radius, end_at(hi), last_end), None),
                        (false, true) => (arc(center, radius, first_end, end_at(lo)), None),
                        (false, false) => (arc(center, radius, first_end, end_at(lo)), Some(arc(center, radius, end_at(hi), last_end))),
                    };
                    Change { kept, far, gone: Some(arc(center, radius, end_at(lo), end_at(hi))), at: vec![one.0.spot, two.0.spot] }
                }
            };
            // So near an end that the angle there is the end's own.
            let pieces = [Some(&change.kept), change.far.as_ref(), change.gone.as_ref()];
            if pieces.into_iter().flatten().all(real) { Ok(change) } else { Err(Why::AtEnd(one.0.spot)) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: p(x0, y0), b: p(x1, y1) }
    }

    /// The arc about a centre from one point of it counterclockwise to another.
    fn arc(cx: f64, cy: f64, from: (f64, f64), to: (f64, f64)) -> Entity {
        let (center, from, to) = (p(cx, cy), p(from.0, from.1), p(to.0, to.1));
        Entity::Arc { center, radius: center.dist(from), start: center.angle_to(from), end: center.angle_to(to), from, to }
    }

    fn at(x: f64, y: f64) -> Spot {
        Spot { given: p(x, y), on: p(x, y) }
    }

    #[test]
    fn a_line_broken_at_a_point_on_it_is_two_lines_that_share_that_very_point() {
        let made = split(&line(0.0, 0.0, 100.0, 0.0), p(40.0, 0.0), None).unwrap();
        assert_eq!(made, Change { kept: line(0.0, 0.0, 40.0, 0.0), far: Some(line(40.0, 0.0, 100.0, 0.0)), gone: None, at: vec![at(40.0, 0.0)] });
        // on a slope, a point that is on the line is kept as it was given
        let made = split(&line(0.0, 0.0, 30.0, 40.0), p(15.0, 20.0), None).unwrap();
        assert_eq!((made.kept, made.far), (line(0.0, 0.0, 15.0, 20.0), Some(line(15.0, 20.0, 30.0, 40.0))));
        // and so is one that is on it but for the rounding of the numbers
        let made = split(&line(0.0, 0.0, 0.3, 0.6), p(0.1, 0.2), None).unwrap();
        assert_eq!(made.at, [at(0.1, 0.2)]);
        // a second point on the same place breaks at that one place
        let made = split(&line(0.0, 0.0, 100.0, 0.0), p(40.0, 0.0), Some(p(40.0, 7.0))).unwrap();
        assert_eq!((made.kept, made.far, made.gone), (line(0.0, 0.0, 40.0, 0.0), Some(line(40.0, 0.0, 100.0, 0.0)), None));
    }

    #[test]
    fn a_point_off_the_line_stands_for_the_point_of_the_line_nearest_it() {
        // level and upright lines keep the coordinate they have and take the other as given
        let made = split(&line(0.0, 7.5, 100.0, 7.5), p(40.1, 30.0), None).unwrap();
        assert_eq!(made.at, [Spot { given: p(40.1, 30.0), on: p(40.1, 7.5) }]);
        assert_eq!(made.kept, line(0.0, 7.5, 40.1, 7.5));
        let made = split(&line(-3.0, 50.0, -3.0, -50.0), p(9.0, 0.7), None).unwrap();
        assert_eq!(made.far, Some(line(-3.0, 0.7, -3.0, -50.0)));
        // on a 3-4-5 slope, 15,20.5 is square to 15.24,20.32
        let made = split(&line(0.0, 0.0, 30.0, 40.0), p(15.0, 20.5), None).unwrap();
        assert_eq!(made.at, [Spot { given: p(15.0, 20.5), on: p(15.24, 20.32) }]);
        assert_eq!((made.kept, made.far), (line(0.0, 0.0, 15.24, 20.32), Some(line(15.24, 20.32, 30.0, 40.0))));
    }

    #[test]
    fn two_points_take_out_the_piece_of_a_line_between_them() {
        let whole = line(0.0, 0.0, 100.0, 0.0);
        let made = split(&whole, p(40.0, 0.0), Some(p(60.0, 0.0))).unwrap();
        assert_eq!(made.kept, line(0.0, 0.0, 40.0, 0.0));
        assert_eq!(made.far, Some(line(60.0, 0.0, 100.0, 0.0)));
        assert_eq!(made.gone, Some(line(40.0, 0.0, 60.0, 0.0)));
        assert_eq!(made.at, [at(40.0, 0.0), at(60.0, 0.0)]);
        // given the other way round, the pieces are the same and the points are as given
        let back = split(&whole, p(60.0, 0.0), Some(p(40.0, 0.0))).unwrap();
        assert_eq!((&back.kept, &back.far, &back.gone), (&made.kept, &made.far, &made.gone));
        assert_eq!(back.at, [at(60.0, 0.0), at(40.0, 0.0)]);
        // a second point at or past an end takes the piece out up to that end, and one piece is left
        let made = split(&whole, p(40.0, 0.0), Some(p(130.0, 5.0))).unwrap();
        assert_eq!((made.kept, made.far, made.gone), (line(0.0, 0.0, 40.0, 0.0), None, Some(line(40.0, 0.0, 100.0, 0.0))));
        assert_eq!(made.at[1], Spot { given: p(130.0, 5.0), on: p(100.0, 0.0) });
        let made = split(&whole, p(0.0, 0.0), Some(p(25.0, 0.0))).unwrap();
        assert_eq!((made.kept, made.far, made.gone), (line(25.0, 0.0, 100.0, 0.0), None, Some(line(0.0, 0.0, 25.0, 0.0))));
    }

    #[test]
    fn a_break_that_would_cut_nothing_off_or_leave_nothing_is_refused() {
        let whole = line(0.0, 0.0, 100.0, 0.0);
        assert_eq!(split(&whole, p(100.0, 0.0), None), Err(Why::AtEnd(at(100.0, 0.0))));
        assert_eq!(split(&whole, p(-20.0, 3.0), None), Err(Why::AtEnd(Spot { given: p(-20.0, 3.0), on: p(0.0, 0.0) })));
        // both points off the same end are that end
        assert_eq!(split(&whole, p(120.0, 0.0), Some(p(150.0, 0.0))), Err(Why::AtEnd(Spot { given: p(120.0, 0.0), on: p(100.0, 0.0) })));
        assert_eq!(split(&whole, p(0.0, 0.0), Some(p(100.0, 0.0))), Err(Why::All));
        assert_eq!(split(&whole, p(130.0, 0.0), Some(p(-5.0, 0.0))), Err(Why::All));
        let quarter = arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0));
        assert_eq!(split(&quarter, p(50.0, 0.0), None), Err(Why::AtEnd(at(50.0, 0.0))));
        // off the end of an arc, the nearest point of it is the end it is off
        assert_eq!(split(&quarter, p(-30.0, 40.0), None), Err(Why::AtEnd(Spot { given: p(-30.0, 40.0), on: p(0.0, 50.0) })));
        assert_eq!(split(&quarter, p(40.0, -30.0), Some(p(-30.0, 40.0))), Err(Why::All));
        assert_eq!(split(&quarter, p(0.0, 0.0), None), Err(Why::Center(p(0.0, 0.0))));
        let outline = Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], false);
        assert_eq!(split(&outline, p(5.0, 0.0), None), Err(Why::Outline));
        // a point within a rounding of an end is that end: no piece too short to be one is made
        assert_eq!(split(&whole, p(1e-300, 0.0), None), Err(Why::AtEnd(Spot { given: p(1e-300, 0.0), on: p(0.0, 0.0) })));
    }

    #[test]
    fn an_arc_broken_at_a_point_keeps_its_centre_and_radius_and_ends_on_that_point() {
        // a quarter circle of radius 50 about 0,100; 40,130 is on it (30-40-50)
        let quarter = arc(0.0, 100.0, (50.0, 100.0), (0.0, 150.0));
        let made = split(&quarter, p(40.0, 130.0), None).unwrap();
        let slope = p(0.0, 100.0).angle_to(p(40.0, 130.0));
        assert_eq!(made.kept, Entity::Arc { center: p(0.0, 100.0), radius: 50.0, start: 0.0, end: slope, from: p(50.0, 100.0), to: p(40.0, 130.0) });
        assert_eq!(
            made.far,
            Some(Entity::Arc { center: p(0.0, 100.0), radius: 50.0, start: slope, end: 90.0, from: p(40.0, 130.0), to: p(0.0, 150.0) })
        );
        assert_eq!((made.gone, made.at), (None, vec![at(40.0, 130.0)]));
        // a point off the circle stands for the point straight out or in from it: 80,160 for 40,130
        let made = split(&quarter, p(80.0, 160.0), None).unwrap();
        assert_eq!(made.at, [Spot { given: p(80.0, 160.0), on: p(40.0, 130.0) }]);
        // two points take out the piece between, whichever is given first
        let made = split(&quarter, p(30.0, 140.0), Some(p(40.0, 130.0))).unwrap();
        assert_eq!(made.kept, arc(0.0, 100.0, (50.0, 100.0), (40.0, 130.0)));
        assert_eq!(made.far, Some(arc(0.0, 100.0, (30.0, 140.0), (0.0, 150.0))));
        assert_eq!(made.gone, Some(arc(0.0, 100.0, (40.0, 130.0), (30.0, 140.0))));
        // a second point off the end takes the piece out up to that end
        let made = split(&quarter, p(30.0, 140.0), Some(p(-40.0, 130.0))).unwrap();
        assert_eq!((made.kept, made.far), (arc(0.0, 100.0, (50.0, 100.0), (30.0, 140.0)), None));
        assert_eq!(made.gone, Some(arc(0.0, 100.0, (30.0, 140.0), (0.0, 150.0))));
        // an arc that runs through 0 degrees is measured from its start, not from 0
        let through = arc(0.0, 0.0, (0.0, -50.0), (0.0, 50.0));
        let made = split(&through, p(40.0, 30.0), Some(p(40.0, -30.0))).unwrap();
        assert_eq!(made.kept, arc(0.0, 0.0, (0.0, -50.0), (40.0, -30.0)));
        assert_eq!(made.far, Some(arc(0.0, 0.0, (40.0, 30.0), (0.0, 50.0))));
    }

    #[test]
    fn a_circle_loses_the_piece_counterclockwise_from_the_first_point_to_the_second() {
        let round = Entity::Circle { center: p(200.0, 0.0), radius: 50.0 };
        let made = split(&round, p(250.0, 0.0), Some(p(200.0, 50.0))).unwrap();
        assert_eq!(made.kept, Entity::Arc { center: p(200.0, 0.0), radius: 50.0, start: 90.0, end: 0.0, from: p(200.0, 50.0), to: p(250.0, 0.0) });
        assert_eq!(made.gone, Some(arc(200.0, 0.0, (250.0, 0.0), (200.0, 50.0))));
        assert_eq!(made.far, None);
        // the other way round it is the other piece
        let made = split(&round, p(200.0, 50.0), Some(p(250.0, 0.0))).unwrap();
        assert_eq!(made.kept, arc(200.0, 0.0, (250.0, 0.0), (200.0, 50.0)));
        // points off the circle stand for the points straight out or in from them, to the last
        // bit where they are level with the centre or on a 3-4-5 slope from it
        let made = split(&round, p(300.0, 0.0), Some(p(215.0, 20.0))).unwrap();
        assert_eq!(made.at, [Spot { given: p(300.0, 0.0), on: p(250.0, 0.0) }, Spot { given: p(215.0, 20.0), on: p(230.0, 40.0) }]);
        assert_eq!(split(&round, p(250.0, 0.0), None), Err(Why::Whole));
        assert_eq!(split(&round, p(250.0, 0.0), Some(p(290.0, 0.0))), Err(Why::Same(p(250.0, 0.0))));
        assert_eq!(split(&round, p(250.0, 0.0), Some(p(200.0, 0.0))), Err(Why::Center(p(200.0, 0.0))));
    }

    #[test]
    fn a_refusal_names_the_object_and_says_why() {
        let said = |entity: &Entity, first: (f64, f64), second: Option<(f64, f64)>| {
            split(entity, p(first.0, first.1), second.map(|(x, y)| p(x, y))).unwrap_err().text(3, crate::select::kind(entity))
        };
        let whole = line(0.0, 0.0, 100.0, 0.0);
        assert_eq!(said(&whole, (100.0, 0.0), None), "100,0 is an end of object 3 (line), and a break there cuts nothing off. Nothing changed.");
        assert_eq!(
            said(&whole, (120.0, 4.0), None),
            "The point of object 3 (line) nearest 120,4 is its end at 100,0, and a break there cuts nothing off. Nothing changed."
        );
        assert_eq!(
            said(&whole, (0.0, 0.0), Some((100.0, 0.0))),
            "Those two points take in the whole of object 3 (line), from end to end; delete takes an object out whole. Nothing changed."
        );
        let round = Entity::Circle { center: p(200.0, 0.0), radius: 50.0 };
        assert_eq!(
            said(&round, (250.0, 0.0), None),
            "Object 3 (circle) cannot be broken at one point: it would still be the whole circle. Give a second point, and the piece counterclockwise from the first to the second is taken out. Nothing changed."
        );
        assert_eq!(
            said(&round, (250.0, 0.0), Some((260.0, 0.0))),
            "Both points are at 250,0 on object 3 (circle); the piece of a circle that is taken out lies between two different points. Nothing changed."
        );
        assert_eq!(
            said(&round, (200.0, 0.0), None),
            "200,0 is the center of object 3 (circle), as near one point of it as another; give a point on it. Nothing changed."
        );
        let outline = Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], false);
        assert_eq!(
            said(&outline, (5.0, 0.0), None),
            "Object 3 (polyline) cannot be broken: break cuts lines, arcs and circles. Explode it first, then break the side. Nothing changed."
        );
    }
}
