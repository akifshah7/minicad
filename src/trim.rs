//! Trim and extend: a line, an arc or a circle cut back to where boundaries
//! cross it, or an end of a line or arc carried on to the first boundary it
//! meets.
//!
//! A new end is put on the meeting point `intersect.rs` works out, the
//! point an `int` snap gives. Lines and arcs both store their ends as
//! points, so the new end is that point to the last bit; an arc's angle
//! there is the direction of the point from its centre.
//!
//! Nothing here changes the drawing. `trim` and `extend` say what the
//! object would become, or why it cannot be done.

use crate::drawing::{Drawing, Entity};
use crate::geom::{Point, fmt_point_exact, sweep};
use crate::intersect::{carried_on, crossings, slack};

/// What a trim or an extend makes of an object.
#[derive(Debug, PartialEq)]
pub struct Change {
    /// What the object becomes.
    pub kept: Entity,
    /// The piece on the other side of the gap, when the middle of the
    /// object was cut out.
    pub far: Option<Entity>,
    /// What is cut off, or what is added.
    pub piece: Entity,
    /// The meeting points with the boundaries that the new ends are put
    /// on: one, or two for a piece cut out between them.
    pub at: Vec<Point>,
}

/// Why an object cannot be trimmed or extended as asked.
#[derive(Debug, PartialEq)]
pub enum Why {
    /// Trim was pointed at a polyline.
    NotCut,
    /// Extend was pointed at a polyline.
    NotCarried,
    /// Extend was pointed at a circle.
    NoEnd,
    /// No boundary crosses the object (between its ends, if it has ends).
    NoCrossing { ends: bool },
    /// The boundaries meet a circle at this one point, and a piece of a
    /// circle lies between two.
    OneCrossing(Point),
    /// The point given is this crossing itself, so it names no piece.
    OnCrossing(Point),
    /// Carried on from this end, the object meets no boundary.
    NoMeeting { from: Point, round: bool },
}

impl Why {
    /// The message, for an object described by `what` (`Object 3 (line)`).
    pub fn text(&self, what: &str) -> String {
        match self {
            Why::NotCut => format!("{what} cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed."),
            Why::NotCarried => format!("{what} cannot be extended: extend carries on lines and arcs. Nothing changed."),
            Why::NoEnd => format!("{what} has no end to carry on. Nothing changed."),
            Why::NoCrossing { ends } => format!(
                "{what} is not crossed by a boundary{}, so there is no piece to cut off. Nothing changed.",
                if *ends { " between its ends" } else { "" }
            ),
            Why::OneCrossing(at) => format!(
                "{what} meets the boundaries at one point only, {}; a piece of a circle lies between two. Nothing changed.",
                fmt_point_exact(*at)
            ),
            Why::OnCrossing(at) => format!(
                "{what} crosses a boundary at that very point, {}; point at the piece to cut off, to one side of it. Nothing changed.",
                fmt_point_exact(*at)
            ),
            Why::NoMeeting { from, round: false } => {
                format!("{what} carried on from its end at {} never meets a boundary. Nothing changed.", fmt_point_exact(*from))
            }
            Why::NoMeeting { from, round: true } => format!(
                "{what} carried on round from its end at {} meets no boundary before it is back at its other end. Nothing changed.",
                fmt_point_exact(*from)
            ),
        }
    }
}

/// Where the object at `index` meets the objects at `boundaries`, in the
/// order of the boundaries, each point with how near counts as the same
/// place there. With `carried` the object is taken as carried on past its
/// ends. The object is no boundary of itself.
fn meetings(drawing: &Drawing, index: usize, boundaries: &[usize], carried: bool) -> Vec<(Point, f64)> {
    let object = &drawing.entities[index];
    let mut found: Vec<(Point, f64)> = Vec::new();
    for &place in boundaries {
        let Some(boundary) = drawing.entities.get(place).filter(|_| place != index) else { continue };
        for side in boundary.sides() {
            let tol = slack(object, &side);
            // The one drawn first is named first, as for an `int` snap, so
            // that the snap and the trimmed end are one and the same point.
            let points = if carried {
                carried_on(object, &side)
            } else if place < index {
                crossings(&side, object)
            } else {
                crossings(object, &side)
            };
            found.extend(points.into_iter().filter(|p| p.x.is_finite() && p.y.is_finite()).map(|p| (p, tol)));
        }
    }
    found
}

/// An end of an arc: the point, and the angle it is at.
#[derive(Clone, Copy)]
struct End {
    deg: f64,
    at: Point,
}

/// The circle an arc lies on.
#[derive(Clone, Copy)]
struct Round {
    center: Point,
    radius: f64,
}

impl Round {
    /// An end at `at`, a meeting point on the circle: the point as it is,
    /// with the angle that is its direction from the centre.
    fn end_at(self, at: Point) -> End {
        End { deg: self.center.angle_to(at), at }
    }

    /// The arc counterclockwise from one end to another.
    fn between(self, start: End, end: End) -> Entity {
        Entity::Arc { center: self.center, radius: self.radius, start: start.deg, end: end.deg, from: start.at, to: end.at }
    }
}

/// A place where a boundary cuts the object.
struct Cut {
    at: Point,
    /// How far along the object that is, measured along it.
    pos: f64,
    /// Nearer than this is the same place.
    tol: f64,
}

/// The cuts in order along the object, a place where several boundaries
/// cross it counted once: as the boundary named first gave it.
fn in_order(cuts: Vec<Cut>) -> Vec<Cut> {
    let mut found: Vec<(usize, Cut)> = cuts.into_iter().enumerate().collect();
    found.sort_by(|a, b| a.1.pos.total_cmp(&b.1.pos));
    let mut kept: Vec<(usize, Cut)> = Vec::new();
    for (order, cut) in found {
        match kept.last_mut() {
            Some(last) if last.1.at.dist(cut.at) <= last.1.tol.max(cut.tol) => {
                if order < last.0 {
                    *last = (order, cut);
                }
            }
            _ => kept.push((order, cut)),
        }
    }
    kept.into_iter().map(|(_, cut)| cut).collect()
}

/// The cuts next to `pos` on either side of it.
fn beside(cuts: &[Cut], pos: f64) -> Result<(Option<&Cut>, Option<&Cut>), Why> {
    if let Some(on) = cuts.iter().find(|c| (c.pos - pos).abs() <= c.tol) {
        return Err(Why::OnCrossing(on.at));
    }
    let before = cuts.iter().filter(|c| c.pos < pos).max_by(|a, b| a.pos.total_cmp(&b.pos));
    let after = cuts.iter().filter(|c| c.pos > pos).min_by(|a, b| a.pos.total_cmp(&b.pos));
    Ok((before, after))
}

/// A change whose every part is a real shape, or the refusal `or`. A cut
/// further than the slack from an end cannot make an empty piece, but an
/// arc whose two angles are equal would list and draw as a whole circle,
/// so it is never let into the drawing.
fn real(change: Change, or: Why) -> Result<Change, Why> {
    let empty = |e: &Entity| match e {
        Entity::Line { a, b } => a == b,
        Entity::Arc { start, end, from, to, .. } => start == end || from == to,
        _ => false,
    };
    if empty(&change.kept) || empty(&change.piece) || change.far.as_ref().is_some_and(empty) {
        return Err(or);
    }
    Ok(change)
}

/// The object at `index` with the piece that `pick` points at cut off: the
/// piece between the two places nearest `pick` on either side where the
/// objects at `boundaries` cross it, or from the one such place to the end.
/// A crossing at an end of the object cuts nothing off and is not counted.
pub fn trim(drawing: &Drawing, index: usize, pick: Point, boundaries: &[usize]) -> Result<Change, Why> {
    match drawing.entities[index] {
        Entity::Polyline { .. } | Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => Err(Why::NotCut),
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let length = ux.hypot(uy);
            let along = |p: Point| ((p.x - a.x) * ux + (p.y - a.y) * uy) / length;
            let cuts: Vec<Cut> = meetings(drawing, index, boundaries, false)
                .into_iter()
                .filter(|&(p, tol)| p.dist(a) > tol && p.dist(b) > tol)
                .map(|(at, tol)| Cut { at, pos: along(at), tol })
                .collect();
            let cuts = in_order(cuts);
            let line = |a: Point, b: Point| Entity::Line { a, b };
            let none = Why::NoCrossing { ends: true };
            let change = match beside(&cuts, along(pick).clamp(0.0, length))? {
                (None, None) => return Err(none),
                (Some(cut), None) => Change { kept: line(a, cut.at), far: None, piece: line(cut.at, b), at: vec![cut.at] },
                (None, Some(cut)) => Change { kept: line(cut.at, b), far: None, piece: line(a, cut.at), at: vec![cut.at] },
                (Some(lo), Some(hi)) => {
                    Change { kept: line(a, lo.at), far: Some(line(hi.at, b)), piece: line(lo.at, hi.at), at: vec![lo.at, hi.at] }
                }
            };
            real(change, none)
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            let turn = sweep(start, end);
            let off = |p: Point| (center.angle_to(p) - start).rem_euclid(360.0);
            let length = |deg: f64| deg.to_radians() * radius;
            let cuts: Vec<Cut> = meetings(drawing, index, boundaries, false)
                .into_iter()
                .filter(|&(p, tol)| p.dist(from) > tol && p.dist(to) > tol && off(p) < turn)
                .map(|(at, tol)| Cut { at, pos: length(off(at)), tol })
                .collect();
            let cuts = in_order(cuts);
            // A point off the end of the arc points at the end it is nearer.
            let pos = match off(pick) {
                deg if pick != center && deg <= turn => deg,
                _ if pick.dist(from) <= pick.dist(to) => 0.0,
                _ => turn,
            };
            let arc = Round { center, radius };
            let (first, last) = (End { deg: start, at: from }, End { deg: end, at: to });
            let onto = |cut: &Cut| arc.end_at(cut.at);
            let none = Why::NoCrossing { ends: true };
            let change = match beside(&cuts, length(pos))? {
                (None, None) => return Err(none),
                (Some(cut), None) => {
                    Change { kept: arc.between(first, onto(cut)), far: None, piece: arc.between(onto(cut), last), at: vec![cut.at] }
                }
                (None, Some(cut)) => {
                    Change { kept: arc.between(onto(cut), last), far: None, piece: arc.between(first, onto(cut)), at: vec![cut.at] }
                }
                (Some(lo), Some(hi)) => Change {
                    kept: arc.between(first, onto(lo)),
                    far: Some(arc.between(onto(hi), last)),
                    piece: arc.between(onto(lo), onto(hi)),
                    at: vec![lo.at, hi.at],
                },
            };
            real(change, none)
        }
        Entity::Circle { center, radius } => {
            // Measured counterclockwise from the direction of the pick, so
            // the piece pointed at runs from the last cut round to the first.
            let toward = center.angle_to(pick);
            let round = std::f64::consts::TAU * radius;
            let cuts: Vec<Cut> = meetings(drawing, index, boundaries, false)
                .into_iter()
                .map(|(at, tol)| Cut { at, pos: (center.angle_to(at) - toward).rem_euclid(360.0).to_radians() * radius, tol })
                .collect();
            let cuts = in_order(cuts);
            let none = Why::NoCrossing { ends: false };
            let (first, last) = match &cuts[..] {
                [] => return Err(none),
                [only] => return Err(Why::OneCrossing(only.at)),
                [first, .., last] => (first, last),
            };
            if let Some(on) = [first, last].into_iter().find(|c| c.pos <= c.tol || round - c.pos <= c.tol) {
                return Err(Why::OnCrossing(on.at));
            }
            let arc = Round { center, radius };
            let (opens, closes) = (arc.end_at(last.at), arc.end_at(first.at));
            real(Change { kept: arc.between(closes, opens), far: None, piece: arc.between(opens, closes), at: vec![last.at, first.at] }, none)
        }
    }
}

/// The object at `index` with the end nearer `pick` carried on, straight
/// or round, to the first place it meets one of the objects at
/// `boundaries`. A boundary the end is already on is passed over for the
/// next one. An arc is not carried on past its own other end.
pub fn extend(drawing: &Drawing, index: usize, pick: Point, boundaries: &[usize]) -> Result<Change, Why> {
    match drawing.entities[index] {
        Entity::Polyline { .. } | Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => Err(Why::NotCarried),
        Entity::Circle { .. } => Err(Why::NoEnd),
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let uu = ux * ux + uy * uy;
            let along = |p: Point| ((p.x - a.x) * ux + (p.y - a.y) * uy) / uu;
            let far = along(pick) >= 0.5;
            let tip = if far { b } else { a };
            // How far past that end a point of the line is, in lengths of the line.
            let past = |p: Point| if far { along(p) - 1.0 } else { -along(p) };
            let none = Why::NoMeeting { from: tip, round: false };
            let first = meetings(drawing, index, boundaries, true)
                .into_iter()
                .filter(|&(p, tol)| past(p) > 0.0 && p.dist(tip) > tol)
                .min_by(|x, y| past(x.0).total_cmp(&past(y.0)));
            let Some((at, _)) = first else { return Err(none) };
            let kept = if far { Entity::Line { a, b: at } } else { Entity::Line { a: at, b } };
            real(Change { kept, far: None, piece: Entity::Line { a: tip, b: at }, at: vec![at] }, none)
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            let turn = sweep(start, end);
            // Pointed at the arc: the end nearer along it. Pointed past an
            // end: that end.
            let off = (center.angle_to(pick) - start).rem_euclid(360.0);
            let far = if pick != center && off <= turn { off >= turn / 2.0 } else { pick.dist(to) <= pick.dist(from) };
            let tip = if far { to } else { from };
            // How far round past that end a point of the circle is, in degrees.
            let past = |p: Point| {
                let deg = center.angle_to(p);
                if far { (deg - end).rem_euclid(360.0) } else { (start - deg).rem_euclid(360.0) }
            };
            let none = Why::NoMeeting { from: tip, round: true };
            let first = meetings(drawing, index, boundaries, true)
                .into_iter()
                .filter(|&(p, tol)| p.dist(from) > tol && p.dist(to) > tol && past(p) < 360.0 - turn)
                .min_by(|x, y| past(x.0).total_cmp(&past(y.0)));
            let Some((at, _)) = first else { return Err(none) };
            let arc = Round { center, radius };
            let (first, last, onto) = (End { deg: start, at: from }, End { deg: end, at: to }, arc.end_at(at));
            let (kept, piece) =
                if far { (arc.between(first, onto), arc.between(last, onto)) } else { (arc.between(onto, last), arc.between(onto, first)) };
            real(Change { kept, far: None, piece, at: vec![at] }, none)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Vertex;
    use crate::geom::angle_in_sweep;
    use crate::snap::{self, Mode};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: p(x0, y0), b: p(x1, y1) }
    }

    fn circle(x: f64, y: f64, radius: f64) -> Entity {
        Entity::Circle { center: p(x, y), radius }
    }

    fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Entity {
        Entity::arc(p(x, y), radius, start, end)
    }

    /// The arc about x,y from one point round counterclockwise to another.
    fn arc_from(x: f64, y: f64, radius: f64, from: Point, to: Point) -> Entity {
        let center = p(x, y);
        Entity::Arc { center, radius, start: center.angle_to(from), end: center.angle_to(to), from, to }
    }

    fn drawing(entities: Vec<Entity>) -> Drawing {
        Drawing::of(entities)
    }

    /// Trim of object 0 against every other object.
    fn cut(d: &Drawing, x: f64, y: f64) -> Result<Change, Why> {
        let all: Vec<usize> = (0..d.entities.len()).collect();
        trim(d, 0, p(x, y), &all)
    }

    /// Extend of object 0 to every other object.
    fn carry(d: &Drawing, x: f64, y: f64) -> Result<Change, Why> {
        let all: Vec<usize> = (0..d.entities.len()).collect();
        extend(d, 0, p(x, y), &all)
    }

    /// The two ends of a line or an arc.
    fn ends(e: &Entity) -> (Point, Point) {
        match e {
            Entity::Line { a, b } => (*a, *b),
            Entity::Arc { from, to, .. } => (*from, *to),
            other => panic!("{other:?} has no ends"),
        }
    }

    // Sums and products with their rounding errors kept, to measure how far
    // a point is off a line or a circle with twice the digits the program
    // itself works in.
    fn two_sum(a: f64, b: f64) -> (f64, f64) {
        let s = a + b;
        let bb = s - a;
        (s, (a - (s - bb)) + (b - bb))
    }

    fn two_prod(a: f64, b: f64) -> (f64, f64) {
        let prod = a * b;
        (prod, a.mul_add(b, -prod))
    }

    /// How far `q` is outside the circle (inside if negative).
    fn off_circle(q: Point, c: Point, r: f64) -> f64 {
        let (dx, dxl) = two_sum(q.x, -c.x);
        let (dy, dyl) = two_sum(q.y, -c.y);
        let (h1, l1) = two_prod(dx, dx);
        let (h2, l2) = two_prod(dy, dy);
        let (h3, l3) = two_prod(r, r);
        let (s1, e1) = two_sum(h1, h2);
        let (s2, e2) = two_sum(s1, -h3);
        (s2 + (e1 + e2 + l1 + l2 - l3 + 2.0 * dx * dxl + 2.0 * dy * dyl)) / (2.0 * r)
    }

    /// How far `q` is to one side of the endless line through `a` and `b`.
    fn off_line(q: Point, a: Point, b: Point) -> f64 {
        let (px, pxl) = two_sum(q.x, -a.x);
        let (py, pyl) = two_sum(q.y, -a.y);
        let (ux, uxl) = two_sum(b.x, -a.x);
        let (uy, uyl) = two_sum(b.y, -a.y);
        let (h1, l1) = two_prod(px, uy);
        let (h2, l2) = two_prod(py, ux);
        let (s, e) = two_sum(h1, -h2);
        (s + (e + l1 - l2 + px * uyl + pxl * uy - py * uxl - pyl * ux)) / ux.hypot(uy)
    }

    /// How far `q` is off the line or the circle `shape` lies on.
    fn off(q: Point, shape: &Entity) -> f64 {
        match shape {
            Entity::Line { a, b } => off_line(q, *a, *b).abs(),
            Entity::Circle { center, radius } | Entity::Arc { center, radius, .. } => off_circle(q, *center, *radius).abs(),
            Entity::Polyline { .. } | Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => panic!("not a simple shape"),
        }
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
    fn a_line_is_cut_back_to_the_boundary_on_the_side_pointed_at() {
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(30.0, -20.0, 30.0, 20.0)]);
        let far = cut(&d, 80.0, 3.0).unwrap();
        assert_eq!(far.kept, line(0.0, 0.0, 30.0, 0.0));
        assert_eq!(far.piece, line(30.0, 0.0, 100.0, 0.0));
        assert_eq!((far.far, far.at), (None, vec![p(30.0, 0.0)]));
        let near = cut(&d, 10.0, -3.0).unwrap();
        assert_eq!(near.kept, line(30.0, 0.0, 100.0, 0.0));
        assert_eq!(near.piece, line(0.0, 0.0, 30.0, 0.0));
        // a point past the end of the line points at that end
        assert_eq!(cut(&d, 500.0, 40.0).unwrap().kept, line(0.0, 0.0, 30.0, 0.0));
        assert_eq!(cut(&d, -500.0, 40.0).unwrap().kept, line(30.0, 0.0, 100.0, 0.0));
        // the boundary can be trimmed against the line just the same
        let all = [0, 1];
        assert_eq!(trim(&d, 1, p(30.0, 15.0), &all).unwrap().kept, line(30.0, -20.0, 30.0, 0.0));
    }

    #[test]
    fn a_piece_between_two_boundaries_is_cut_out_and_both_sides_stay() {
        let d = drawing(vec![
            line(0.0, 0.0, 100.0, 0.0),
            line(30.0, -20.0, 30.0, 20.0),
            line(70.0, -20.0, 70.0, 20.0),
            line(90.0, -20.0, 90.0, 20.0),
        ]);
        let middle = cut(&d, 50.0, 0.0).unwrap();
        assert_eq!(middle.kept, line(0.0, 0.0, 30.0, 0.0));
        assert_eq!(middle.far, Some(line(70.0, 0.0, 100.0, 0.0)));
        assert_eq!(middle.piece, line(30.0, 0.0, 70.0, 0.0));
        assert_eq!(middle.at, [p(30.0, 0.0), p(70.0, 0.0)]);
        // the nearest boundary on each side of the point decides, not the first or the last
        assert_eq!(cut(&d, 80.0, 0.0).unwrap().piece, line(70.0, 0.0, 90.0, 0.0));
        assert_eq!(cut(&d, 95.0, 0.0).unwrap().piece, line(90.0, 0.0, 100.0, 0.0));
        // only the objects named are boundaries
        assert_eq!(trim(&d, 0, p(50.0, 0.0), &[3]).unwrap().kept, line(90.0, 0.0, 100.0, 0.0));
        assert_eq!(trim(&d, 0, p(50.0, 0.0), &[]), Err(Why::NoCrossing { ends: true }));
        // and an object is no boundary of itself
        assert_eq!(trim(&d, 0, p(50.0, 0.0), &[0]), Err(Why::NoCrossing { ends: true }));
    }

    #[test]
    fn a_boundary_that_crosses_a_circle_twice_cuts_off_the_side_pointed_at() {
        // a 3-4-5 triangle in a circle of radius 50: the line x = 30 crosses it at 30,40 and 30,-40
        let d = drawing(vec![circle(0.0, 0.0, 50.0), line(30.0, -70.0, 30.0, 70.0)]);
        let cap = cut(&d, 50.0, 0.0).unwrap();
        // the cut places are those two points to the last bit, given counterclockwise round the piece
        assert_eq!(cap.at, [p(30.0, -40.0), p(30.0, 40.0)]);
        let Entity::Arc { center, radius, start, end, from, to } = cap.kept else { panic!("{:?}", cap.kept) };
        assert_eq!((center, radius), (p(0.0, 0.0), 50.0));
        // what is kept runs counterclockwise from 30,40 round the left to 30,-40, and those
        // are its ends to the last bit: at 307 degrees no angle puts a point on 30,-40 itself
        assert_eq!((from, to), (p(30.0, 40.0), p(30.0, -40.0)));
        assert_ne!(center.polar(radius, center.angle_to(to)), to);
        assert!((start - 53.13010235415598).abs() < 1e-12 && (end - 306.86989764584402).abs() < 1e-12, "{start} {end}");
        assert_eq!(cap.piece, arc_from(0.0, 0.0, 50.0, p(30.0, -40.0), p(30.0, 40.0)));
        assert_eq!(cap.far, None);
        // pointed at the other side, the other side goes
        let rest = cut(&d, -50.0, 0.0).unwrap();
        assert_eq!(rest.kept, arc_from(0.0, 0.0, 50.0, p(30.0, -40.0), p(30.0, 40.0)));
        assert_eq!(rest.at, [p(30.0, 40.0), p(30.0, -40.0)]);
        // the line, trimmed against the circle: inside, outside above, outside below
        let all = [0, 1];
        let inside = trim(&d, 1, p(30.0, 0.0), &all).unwrap();
        assert_eq!(inside.kept, line(30.0, -70.0, 30.0, -40.0));
        assert_eq!(inside.far, Some(line(30.0, 40.0, 30.0, 70.0)));
        assert_eq!(trim(&d, 1, p(30.0, 60.0), &all).unwrap().kept, line(30.0, -70.0, 30.0, 40.0));
        assert_eq!(trim(&d, 1, p(30.0, -60.0), &all).unwrap().kept, line(30.0, -40.0, 30.0, 70.0));
    }

    #[test]
    fn a_sloping_line_across_a_circle_is_cut_at_round_points_where_they_are_round() {
        // through -30,-40 and 40,30 of the circle about 150,0, carried on past both
        let d = drawing(vec![line(90.0, -70.0, 220.0, 60.0), circle(150.0, 0.0, 50.0)]);
        let inside = cut(&d, 150.0, -10.0).unwrap();
        assert_eq!(inside.kept, line(90.0, -70.0, 120.0, -40.0));
        assert_eq!(inside.far, Some(line(190.0, 30.0, 220.0, 60.0)));
        // and the circle between those two places
        let all = [0, 1];
        let below = trim(&d, 1, p(150.0, -50.0), &all).unwrap();
        assert_eq!(below.at, [p(120.0, -40.0), p(190.0, 30.0)]);
        let (from, to) = ends(&below.kept);
        assert_eq!(from, p(190.0, 30.0));
        assert!(to.dist(p(120.0, -40.0)) < 2e-14, "{to:?}");
    }

    #[test]
    fn a_line_that_only_just_touches_an_arc_meets_it_in_one_point() {
        // the upper half of a circle of radius 50 about 300,0 and a line that touches it at
        // 330,40, square to the radius there
        let d = drawing(vec![line(370.0, 10.0, 270.0, 85.0), arc(300.0, 0.0, 50.0, 0.0, 180.0)]);
        let touch = p(330.0, 40.0);
        let all = [0, 1];
        // the line is cut there, on whichever side is pointed at
        assert_eq!(cut(&d, 290.0, 70.0).unwrap().kept, line(370.0, 10.0, 330.0, 40.0));
        assert_eq!(cut(&d, 350.0, 25.0).unwrap().kept, line(330.0, 40.0, 270.0, 85.0));
        assert_eq!(cut(&d, 290.0, 70.0).unwrap().at, [touch]);
        // and so is the arc
        let left = trim(&d, 1, p(260.0, 30.0), &all).unwrap();
        assert_eq!((left.at.clone(), left.far.clone()), (vec![touch], None));
        assert_eq!(ends(&left.kept), (p(350.0, 0.0), touch));
        let right = trim(&d, 1, p(349.0, 10.0), &all).unwrap();
        assert_eq!(ends(&right.kept), (touch, p(250.0, 0.0)));
        // a whole circle touched once has no piece between two places
        let d = drawing(vec![circle(300.0, 0.0, 50.0), line(370.0, 10.0, 270.0, 85.0)]);
        assert_eq!(cut(&d, 300.0, -50.0), Err(Why::OneCrossing(touch)));
        // a level line along the top of a circle of awkward size
        let (cx, cy, r) = (1e3 + 0.7, -2e3, 12.3);
        let d = drawing(vec![line(900.0, cy + r, 1100.0, cy + r), arc(cx, cy, r, 20.0, 160.0)]);
        assert_eq!(cut(&d, 1050.0, cy + r).unwrap().kept, line(900.0, cy + r, cx, cy + r));
        let half = trim(&d, 1, p(cx - r, cy + 1.0), &all).unwrap();
        assert_eq!(half.at, [p(cx, cy + r)]);
        assert_eq!(half.kept, arc(cx, cy, r, 20.0, 90.0));
    }

    #[test]
    fn an_arc_keeps_the_end_it_was_given_through_later_trims_and_extends() {
        // the circle cut by x = 30 ends on 30,40 and 30,-40; at 307 degrees its angle alone
        // would put the second a hair off
        let d = drawing(vec![circle(0.0, 0.0, 50.0), line(30.0, -70.0, 30.0, 70.0)]);
        let first = cut(&d, 50.0, 0.0).unwrap().kept;
        assert_eq!(ends(&first), (p(30.0, 40.0), p(30.0, -40.0)));
        // cut again at its other end by y = 30, which crosses it at -40,30: the far end stays
        let d = drawing(vec![first, line(-70.0, 30.0, 0.0, 30.0)]);
        let again = cut(&d, 0.0, 50.0).unwrap();
        assert_eq!(again.at, [p(-40.0, 30.0)]);
        assert_eq!(ends(&again.kept), (p(-40.0, 30.0), p(30.0, -40.0)));
        assert_eq!(ends(&again.piece), (p(30.0, 40.0), p(-40.0, 30.0)));
        // and carried back on from there to x = 30 it ends on 30,40 once more
        let d = drawing(vec![again.kept, line(30.0, 0.0, 30.0, 70.0)]);
        let back = carry(&d, -40.0, 30.0).unwrap();
        assert_eq!(ends(&back.kept), (p(30.0, 40.0), p(30.0, -40.0)));
        // a line carried on to the arc at its stored end meets it there, to the last bit
        let d = drawing(vec![line(100.0, -40.0, 60.0, -40.0), back.kept]);
        assert_eq!(carry(&d, 61.0, -40.0).unwrap().kept, line(100.0, -40.0, 30.0, -40.0));
    }

    #[test]
    fn a_line_a_hair_inside_a_circle_crosses_twice_and_a_hair_outside_not_at_all() {
        let round = circle(0.0, 0.0, 50.0);
        // a billionth inside the top: two crossings 0.0006 apart, each on the line and the circle
        let d = drawing(vec![line(-80.0, 50.0 - 1e-9, 80.0, 50.0 - 1e-9), round.clone()]);
        let sliver = cut(&d, 0.0, 50.0).unwrap();
        let (Entity::Line { b: left, .. }, Some(Entity::Line { a: right, .. })) = (&sliver.kept, &sliver.far) else {
            panic!("{sliver:?}")
        };
        assert!((right.x - left.x - 2.0 * (100.0f64 * 1e-9).sqrt()).abs() < 1e-7, "{left:?} {right:?}");
        assert_eq!((left.y, right.y), (50.0 - 1e-9, 50.0 - 1e-9));
        assert!(off(*left, &round) < 2e-14 && off(*right, &round) < 2e-14);
        // a billionth outside: no meeting, however near
        let d = drawing(vec![line(-80.0, 50.0 + 1e-9, 80.0, 50.0 + 1e-9), round.clone()]);
        assert_eq!(cut(&d, 0.0, 50.0), Err(Why::NoCrossing { ends: true }));
        assert_eq!(trim(&d, 1, p(0.0, -50.0), &[0]), Err(Why::NoCrossing { ends: false }));
        // off by the rounding of a number (the line was drawn to a tangent point worked out in
        // sixteen digits): that touches, at the one point straight above the centre
        for hair in [-1e-13, 1e-13] {
            let y = 50.0 + hair;
            let d = drawing(vec![line(-80.0, y, 80.0, y), round.clone()]);
            assert_eq!(cut(&d, 40.0, y).unwrap().kept, line(-80.0, y, 0.0, y), "{hair}");
            assert_eq!(trim(&d, 1, p(0.0, -50.0), &[0]), Err(Why::OneCrossing(p(0.0, y))), "{hair}");
        }
    }

    #[test]
    fn a_place_where_two_boundaries_cross_is_one_cut() {
        // the upright crosses the circle at 30,40 and 30,-40; the level line at 30,40 again
        let d = drawing(vec![circle(0.0, 0.0, 50.0), line(30.0, -70.0, 30.0, 70.0), line(0.0, 40.0, 60.0, 40.0)]);
        let cap = cut(&d, 50.0, 0.0).unwrap();
        assert_eq!(cap.at, [p(30.0, -40.0), p(30.0, 40.0)]);
        assert_eq!(cut(&d, -50.0, 0.0).unwrap().at, [p(30.0, 40.0), p(30.0, -40.0)]);
        // two boundaries through one point of a circle and nothing else: still one place
        let d = drawing(vec![circle(0.0, 0.0, 50.0), line(30.0, 10.0, 30.0, 70.0), line(0.0, 40.0, 60.0, 40.0)]);
        assert_eq!(cut(&d, 50.0, 0.0), Err(Why::OneCrossing(p(30.0, 40.0))));
        // on a line, likewise: two boundaries through 30,0 and one through 70,0
        let d = drawing(vec![
            line(0.0, 0.0, 100.0, 0.0),
            line(70.0, -20.0, 70.0, 20.0),
            line(30.0, -20.0, 30.0, 20.0),
            line(10.0, -20.0, 50.0, 20.0),
        ]);
        let middle = cut(&d, 50.0, 0.0).unwrap();
        assert_eq!((middle.kept, middle.far), (line(0.0, 0.0, 30.0, 0.0), Some(line(70.0, 0.0, 100.0, 0.0))));
    }

    #[test]
    fn crossings_at_an_end_cut_nothing_off() {
        // the line ends on one boundary and starts on another
        let d = drawing(vec![line(30.0, 0.0, 70.0, 0.0), line(30.0, -20.0, 30.0, 20.0), line(70.0, -20.0, 70.0, 20.0)]);
        assert_eq!(cut(&d, 50.0, 0.0), Err(Why::NoCrossing { ends: true }));
        // with one more across the middle, the piece runs from there to the end
        let d = drawing(vec![
            line(30.0, 0.0, 70.0, 0.0),
            line(30.0, -20.0, 30.0, 20.0),
            line(70.0, -20.0, 70.0, 20.0),
            line(45.0, -20.0, 45.0, 20.0),
        ]);
        let change = cut(&d, 60.0, 0.0).unwrap();
        assert_eq!((change.kept, change.far), (line(30.0, 0.0, 45.0, 0.0), None));
        // an arc from one boundary to another, likewise
        let d = drawing(vec![arc(0.0, 0.0, 50.0, 0.0, 90.0), line(-10.0, 50.0, 10.0, 50.0), line(50.0, -10.0, 50.0, 10.0)]);
        assert_eq!(cut(&d, 35.0, 35.0), Err(Why::NoCrossing { ends: true }));
        // a point that is itself a crossing names no piece
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(30.0, -20.0, 30.0, 20.0)]);
        assert_eq!(cut(&d, 30.0, 0.0), Err(Why::OnCrossing(p(30.0, 0.0))));
        assert_eq!(cut(&d, 30.0, 12.0), Err(Why::OnCrossing(p(30.0, 0.0))));
        let d = drawing(vec![circle(0.0, 0.0, 50.0), line(30.0, -70.0, 30.0, 70.0)]);
        assert_eq!(cut(&d, 30.0, 40.0), Err(Why::OnCrossing(p(30.0, 40.0))));
        assert_eq!(cut(&d, 60.0, -80.0), Err(Why::OnCrossing(p(30.0, -40.0))));
    }

    #[test]
    fn an_arc_is_cut_like_a_line_bent_round() {
        // the upper half circle, cut by uprights at x = -30 and x = 30
        let d = drawing(vec![arc(0.0, 0.0, 50.0, 0.0, 180.0), line(30.0, 0.0, 30.0, 70.0), line(-30.0, 0.0, -30.0, 70.0)]);
        let top = cut(&d, 0.0, 50.0).unwrap();
        assert_eq!(top.at, [p(30.0, 40.0), p(-30.0, 40.0)]);
        assert_eq!(ends(&top.kept), (p(50.0, 0.0), p(30.0, 40.0)));
        let far = top.far.unwrap();
        assert!(ends(&far).0.dist(p(-30.0, 40.0)) < 1.5e-14);
        assert_eq!(ends(&far).1, p(-50.0, 0.0));
        // the untouched angles are the stored ones, not worked out afresh
        assert!(matches!(top.kept, Entity::Arc { start, .. } if start == 0.0));
        assert!(matches!(far, Entity::Arc { end, .. } if end == 180.0));
        // the ends: each as far as the nearest upright
        assert_eq!(ends(&cut(&d, 49.0, 10.0).unwrap().kept).0, p(30.0, 40.0));
        assert!(ends(&cut(&d, -49.0, 10.0).unwrap().kept).1.dist(p(-30.0, 40.0)) < 1.5e-14);
        // a point off the end of the arc points at the end it is nearer
        assert_eq!(cut(&d, 40.0, -30.0).unwrap().piece, cut(&d, 49.0, 10.0).unwrap().piece);
        // an arc that runs through 0 degrees: 300 round to 60, cut by the upright at x = 30
        let d = drawing(vec![arc(0.0, 0.0, 50.0, 300.0, 60.0), line(30.0, -70.0, 30.0, 70.0)]);
        let nose = cut(&d, 50.0, 0.0).unwrap();
        assert_eq!(nose.at, [p(30.0, -40.0), p(30.0, 40.0)]);
        let (Entity::Arc { start: s1, end: e1, .. }, Some(Entity::Arc { start: s2, end: e2, .. })) = (&nose.kept, &nose.far) else {
            panic!("{nose:?}")
        };
        assert!(*s1 == 300.0 && (*e1 - 306.86989764584402).abs() < 1e-12 && (*s2 - 53.13010235415598).abs() < 1e-12 && *e2 == 60.0);
    }

    #[test]
    fn the_sides_of_a_polyline_are_boundaries_and_a_polyline_is_not_cut() {
        let plate = Entity::straight(vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 60.0), p(0.0, 60.0)], true);
        let d = drawing(vec![line(-20.0, 30.0, 120.0, 30.0), plate.clone()]);
        let inside = cut(&d, 50.0, 30.0).unwrap();
        assert_eq!((inside.kept, inside.far), (line(-20.0, 30.0, 0.0, 30.0), Some(line(100.0, 30.0, 120.0, 30.0))));
        // an arc side too: the round end of a slot
        let slot = Entity::Polyline {
            verts: [(0.0, 0.0, 0.0), (40.0, 0.0, 1.0), (40.0, 20.0, 0.0), (0.0, 20.0, 1.0)]
                .iter()
                .map(|&(x, y, bulge)| Vertex { p: p(x, y), bulge })
                .collect(),
            closed: true,
        };
        let d = drawing(vec![line(20.0, 10.0, 80.0, 10.0), slot]);
        assert_eq!(cut(&d, 70.0, 10.0).unwrap().kept, line(20.0, 10.0, 50.0, 10.0));
        let d = drawing(vec![plate, line(-20.0, 30.0, 120.0, 30.0)]);
        assert_eq!(cut(&d, 0.0, 30.0), Err(Why::NotCut));
        assert_eq!(carry(&d, 0.0, 30.0), Err(Why::NotCarried));
    }

    #[test]
    fn a_line_is_carried_on_to_the_first_boundary_and_no_further() {
        // towards a circle about 450,0 that the line carried on crosses at 410,-30 and 480,40
        let mut d = drawing(vec![line(380.0, -60.0, 395.0, -45.0), circle(450.0, 0.0, 50.0)]);
        let first = carry(&d, 394.0, -46.0).unwrap();
        assert_eq!(first.kept, line(380.0, -60.0, 410.0, -30.0));
        assert_eq!(first.piece, line(395.0, -45.0, 410.0, -30.0));
        assert_eq!((first.far, first.at), (None, vec![p(410.0, -30.0)]));
        // already on the circle, the end goes on to where the line leaves it
        d.entities[0] = first.kept;
        let second = carry(&d, 409.0, -31.0).unwrap();
        assert_eq!(second.kept, line(380.0, -60.0, 480.0, 40.0));
        // and beyond that there is nothing
        d.entities[0] = second.kept;
        assert_eq!(carry(&d, 479.0, 39.0), Err(Why::NoMeeting { from: p(480.0, 40.0), round: false }));
        // the other end points away from the circle
        assert_eq!(carry(&d, 381.0, -59.0), Err(Why::NoMeeting { from: p(380.0, -60.0), round: false }));
        // the end nearer the point is the one carried on, wherever the point is
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0), line(-30.0, -5.0, -30.0, 5.0), line(40.0, -5.0, 40.0, 5.0)]);
        assert_eq!(carry(&d, 6.0, 0.0).unwrap().kept, line(0.0, 0.0, 40.0, 0.0));
        assert_eq!(carry(&d, 4.0, 0.0).unwrap().kept, line(-30.0, 0.0, 10.0, 0.0));
        assert_eq!(carry(&d, 900.0, 7.0).unwrap().kept, line(0.0, 0.0, 40.0, 0.0));
        // a boundary has to be there where the line arrives: one that stops short is not met
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0), line(40.0, 1.0, 40.0, 5.0)]);
        assert_eq!(carry(&d, 9.0, 0.0), Err(Why::NoMeeting { from: p(10.0, 0.0), round: false }));
        // nor is one that runs alongside
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0), line(0.0, 5.0, 90.0, 5.0)]);
        assert_eq!(carry(&d, 9.0, 0.0), Err(Why::NoMeeting { from: p(10.0, 0.0), round: false }));
    }

    #[test]
    fn a_line_carried_on_to_where_it_only_touches_a_circle_ends_on_that_point() {
        // level with the top of the circle
        let d = drawing(vec![line(380.0, 50.0, 400.0, 50.0), circle(450.0, 0.0, 50.0)]);
        assert_eq!(carry(&d, 399.0, 50.0).unwrap().kept, line(380.0, 50.0, 450.0, 50.0));
        // along the line that touches the upper half circle about 300,0 at 330,40
        let d = drawing(vec![line(370.0, 10.0, 350.0, 25.0), arc(300.0, 0.0, 50.0, 0.0, 180.0)]);
        assert_eq!(carry(&d, 351.0, 24.0).unwrap().kept, line(370.0, 10.0, 330.0, 40.0));
        // the lower half is not there to be touched
        let d = drawing(vec![line(370.0, 10.0, 350.0, 25.0), arc(300.0, 0.0, 50.0, 180.0, 0.0)]);
        assert_eq!(carry(&d, 351.0, 24.0), Err(Why::NoMeeting { from: p(350.0, 25.0), round: false }));
    }

    #[test]
    fn an_arc_is_carried_on_round_its_circle_from_the_end_pointed_at() {
        // a quarter circle from 600,50 round to 550,0, and an upright that its circle crosses
        // at 630,40 and 630,-40
        let d = drawing(vec![arc(600.0, 0.0, 50.0, 90.0, 180.0), line(630.0, -70.0, 630.0, 70.0)]);
        // the start goes back, clockwise, to 630,40
        let back = carry(&d, 601.0, 50.0).unwrap();
        assert_eq!(back.at, [p(630.0, 40.0)]);
        assert_eq!(back.kept, arc_from(600.0, 0.0, 50.0, p(630.0, 40.0), p(550.0, 0.0)));
        assert_eq!(back.piece, arc_from(600.0, 0.0, 50.0, p(630.0, 40.0), p(600.0, 50.0)));
        // the end goes on, counterclockwise, round the bottom to 630,-40
        let on = carry(&d, 551.0, 5.0).unwrap();
        assert_eq!(on.at, [p(630.0, -40.0)]);
        assert_eq!(on.kept, arc_from(600.0, 0.0, 50.0, p(600.0, 50.0), p(630.0, -40.0)));
        assert_eq!(on.piece, arc_from(600.0, 0.0, 50.0, p(550.0, 0.0), p(630.0, -40.0)));
        // a point off the arc points at the end it is nearer
        assert_eq!(carry(&d, 540.0, -20.0).unwrap().at, [p(630.0, -40.0)]);
        assert_eq!(carry(&d, 620.0, 60.0).unwrap().at, [p(630.0, 40.0)]);
        // a boundary that only crosses the arc itself is not ahead of either end
        let d = drawing(vec![arc(600.0, 0.0, 50.0, 90.0, 180.0), line(560.0, 20.0, 560.0, 40.0)]);
        let start_at = p(600.0, 0.0).polar(50.0, 90.0);
        assert_eq!(carry(&d, 601.0, 50.0), Err(Why::NoMeeting { from: start_at, round: true }));
        assert_eq!(carry(&d, 551.0, 5.0), Err(Why::NoMeeting { from: p(550.0, 0.0), round: true }));
        // a circle has no end, and is refused whatever it could reach
        let d = drawing(vec![circle(0.0, 0.0, 5.0), line(0.0, -9.0, 0.0, 9.0)]);
        assert_eq!(carry(&d, 5.0, 0.0), Err(Why::NoEnd));
    }

    #[test]
    fn what_lies_in_line_ahead_is_met_at_its_near_end() {
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0), line(30.0, 0.0, 20.0, 0.0)]);
        assert_eq!(carry(&d, 9.0, 0.0).unwrap().kept, line(0.0, 0.0, 20.0, 0.0));
        assert_eq!(carry(&d, 1.0, 0.0), Err(Why::NoMeeting { from: p(0.0, 0.0), round: false }));
        // an arc on the same circle further round
        let d = drawing(vec![arc(0.0, 0.0, 5.0, 0.0, 90.0), arc(0.0, 0.0, 5.0, 180.0, 270.0)]);
        assert_eq!(carry(&d, 0.5, 5.0).unwrap().kept, arc(0.0, 0.0, 5.0, 0.0, 180.0));
        assert_eq!(carry(&d, 5.0, 0.5).unwrap().kept, arc(0.0, 0.0, 5.0, 270.0, 90.0));
        // the whole circle it is part of gives it nowhere to stop
        let d = drawing(vec![arc(0.0, 0.0, 5.0, 0.0, 90.0), circle(0.0, 0.0, 5.0)]);
        assert_eq!(carry(&d, 0.5, 5.0), Err(Why::NoMeeting { from: p(0.0, 5.0), round: true }));
    }

    #[test]
    fn new_ends_are_on_the_object_and_on_the_boundary_to_the_rounding_of_their_size() {
        let mut dice = Dice(17);
        let eps = f64::EPSILON;
        let (mut cuts, mut carried) = (0, 0);
        let mut worst = [0.0f64; 3];
        for round in 0..40000 {
            // sizes from hundredths to tens of thousands, up to a million from the origin
            let size = 10f64.powf(dice.roll() * 6.0 - 2.0);
            let away = if round % 3 == 0 { size * 10f64.powf(dice.roll() * 2.0) } else { 0.0 };
            let o = p((dice.roll() - 0.5) * away, (dice.roll() - 0.5) * away);
            let any = |dice: &mut Dice| -> Entity {
                let c = p(o.x + (dice.roll() - 0.5) * size, o.y + (dice.roll() - 0.5) * size);
                match (dice.roll() * 3.0) as u32 {
                    0 => Entity::Line { a: c, b: p(o.x + (dice.roll() - 0.5) * size, o.y + (dice.roll() - 0.5) * size) },
                    1 => Entity::Circle { center: c, radius: size * (0.05 + 0.5 * dice.roll()) },
                    _ => {
                        let start = dice.roll() * 360.0;
                        Entity::arc(c, size * (0.05 + 0.5 * dice.roll()), start, start + 20.0 + 300.0 * dice.roll())
                    }
                }
            };
            let (object, boundary) = (any(&mut dice), any(&mut dice));
            let d = drawing(vec![object.clone(), boundary.clone()]);
            let pick = p(o.x + (dice.roll() - 0.5) * size, o.y + (dice.roll() - 0.5) * size);
            let scale = eps * (o.x.abs() + o.y.abs() + 2.0 * size);
            for (extending, result) in [(false, trim(&d, 0, pick, &[1])), (true, extend(&d, 0, pick, &[1]))] {
                let Ok(change) = result else { continue };
                if extending { carried += 1 } else { cuts += 1 }
                let mut pieces = vec![change.kept.clone()];
                pieces.extend(change.far.clone());
                for at in &change.at {
                    // the meeting point is on both, to a few roundings of numbers this size
                    worst[0] = worst[0].max(off(*at, &object) / scale);
                    worst[1] = worst[1].max(off(*at, &boundary) / scale);
                    // and one end of what is kept is that point to the last bit, line or arc
                    assert!(pieces.iter().any(|e| ends(e).0 == *at || ends(e).1 == *at), "{:?} {pick:?}", d.entities);
                    // the meeting point is on the boundary itself, not on the line or circle it is part of
                    assert!(boundary.distance_to(*at) <= 4.0 * scale, "{:?} {pick:?} {at:?}", d.entities);
                }
                for piece in &pieces {
                    if let Entity::Arc { center, radius, start, end, from, to } = piece {
                        let gap = center.polar(*radius, *start).dist(*from).max(center.polar(*radius, *end).dist(*to));
                        worst[2] = worst[2].max(gap / (4.0 * eps * radius + 2.0 * scale));
                    }
                }
                // what is kept is part of what was there, or for an extend, has it as a part
                let (longer, shorter) = if extending { (&change.kept, &object) } else { (&object, &change.kept) };
                match (longer, shorter) {
                    (Entity::Line { .. }, Entity::Line { a, b }) => {
                        assert!(longer.distance_to(*a) <= 4.0 * scale && longer.distance_to(*b) <= 4.0 * scale, "{:?} {pick:?}", d.entities);
                    }
                    (Entity::Arc { .. } | Entity::Circle { .. }, Entity::Arc { center, radius, start: s, end: e, .. }) => {
                        assert_eq!(circle_of_arc(longer), (*center, *radius));
                        if let Entity::Arc { start, end, .. } = longer {
                            let slack = 1e-9;
                            let within = |deg: f64| angle_in_sweep(deg + slack, *start, *end) || angle_in_sweep(deg - slack, *start, *end);
                            assert!(within(*s) && within(*e) && sweep(*s, *e) <= sweep(*start, *end) + slack, "{:?} {pick:?}", d.entities);
                        }
                    }
                    other => panic!("{other:?}"),
                }
            }
        }
        assert!(cuts > 5000 && carried > 2000, "{cuts} trims and {carried} extends happened");
        // on the object and on the boundary within two roundings of the largest number about
        assert!(worst[0] <= 2.0 && worst[1] <= 2.0, "{worst:?}");
        // an arc's angles point at its ends, to the rounding of an angle and of the end
        assert!(worst[2] <= 1.0, "{worst:?}");
    }

    fn circle_of_arc(e: &Entity) -> (Point, f64) {
        match e {
            Entity::Arc { center, radius, .. } | Entity::Circle { center, radius } => (*center, *radius),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_trimmed_end_is_the_very_point_an_int_snap_gives() {
        let mut dice = Dice(29);
        let mut compared = 0;
        for _ in 0..4000 {
            let at = |dice: &mut Dice| p((dice.roll() - 0.5) * 300.0, (dice.roll() - 0.5) * 300.0);
            let first = Entity::Line { a: at(&mut dice), b: at(&mut dice) };
            let second = if dice.roll() < 0.5 {
                Entity::Line { a: at(&mut dice), b: at(&mut dice) }
            } else {
                Entity::Circle { center: at(&mut dice), radius: 10.0 + 90.0 * dice.roll() }
            };
            // either may have been drawn first
            let entities = if dice.roll() < 0.5 { vec![first.clone(), second] } else { vec![second, first.clone()] };
            let index = entities.iter().position(|e| *e == first).unwrap();
            let d = drawing(entities);
            let Ok(change) = trim(&d, index, at(&mut dice), &[1 - index]) else { continue };
            for cut_at in &change.at {
                let snapped = snap::nearest_of(&d, Mode::Intersection, *cut_at, None).unwrap();
                assert_eq!(snapped, *cut_at, "{:?}", d.entities);
                let (a, b) = ends(&change.kept);
                let far = change.far.as_ref().map(ends);
                assert!(a == snapped || b == snapped || far.is_some_and(|(a, b)| a == snapped || b == snapped), "{:?}", d.entities);
                compared += 1;
            }
        }
        assert!(compared > 800, "{compared}");
    }
}
