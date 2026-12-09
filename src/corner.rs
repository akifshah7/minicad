//! Fillet and chamfer: the corner between two lines or arcs, or between two
//! sides of a polyline, rounded with an arc that touches both or cut off
//! with a straight line, and both cut back or carried on to end on it.
//!
//! The corner is where the two meet, carried on if need be: the point an
//! `int` snap gives. Each of the two is a leg that leaves the corner for
//! the end it keeps. Which end that is, the point it was pointed at with
//! says, where the corner is on the object; where the object stops short
//! of the corner or ends on it, its far end is the one kept.
//!
//! The arc lies between the two legs. Its centre is where the legs, each
//! moved over by the radius towards the other, meet; it touches each leg
//! at the foot of the centre on it. Both of those points, the corner and
//! the centre are worked out multiplied out and divided once, as the
//! meeting points in `intersect.rs` are, so that they come out as round
//! numbers where they are round. The two objects and the arc store the
//! touching points as their ends, so they share them to the last bit.
//!
//! Nothing here changes the drawing. `fit` says what the two objects
//! would become and what goes between them, or why it cannot be done.

use crate::drawing::{Drawing, Entity, Vertex};
use crate::geom::{Point, bulge_arc, fmt_exact, fmt_num, fmt_point_exact, sweep};
use crate::intersect::{both_carried, circle_of, slack};
use crate::offset::{beside, nearest_on};
use crate::select::kind;

/// What is put in the corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    /// An arc of this radius that touches both. With a radius of 0 there
    /// is no arc: the two end on the corner itself.
    Round(f64),
    /// A straight line from this far along the first from the corner to
    /// this far along the second. Both 0 is the corner itself again.
    Bevel(f64, f64),
    /// A straight line that starts this far along the first from the
    /// corner and leaves it at this angle, in degrees.
    Slant(f64, f64),
}

impl Cut {
    /// Whether this leaves the corner as a point, with nothing put in it.
    fn sharp(self) -> bool {
        matches!(self, Cut::Round(r) if r == 0.0) || matches!(self, Cut::Bevel(a, b) if a == 0.0 && b == 0.0)
    }

    pub fn round(self) -> bool {
        matches!(self, Cut::Round(_))
    }

    /// How it was asked for, as it reads after "filleted" or "chamfered".
    pub fn how(self) -> String {
        match self {
            Cut::Round(radius) => format!("with a radius of {}", fmt_exact(radius)),
            Cut::Bevel(first, second) => format!("by {} and {}", fmt_exact(first), fmt_exact(second)),
            Cut::Slant(first, degrees) => format!("by {} at {} degrees", fmt_exact(first), fmt_exact(degrees)),
        }
    }
}

/// A corner of a polyline that was changed, with sides numbered from 1 as
/// `list` numbers them.
#[derive(Debug, PartialEq)]
pub struct Sides {
    /// The sides pointed at, as they were numbered before, in the order
    /// they were pointed at.
    pub between: (usize, usize),
    /// The number the arc or the cut has as a side of the polyline now.
    pub new: usize,
    /// How many sides it has now.
    pub count: usize,
    /// Sides, as numbered before, that the arc or the cut reaches the far
    /// end of, so that nothing is left of them.
    pub gone: Vec<usize>,
}

/// What a fillet or a chamfer makes of the objects pointed at.
#[derive(Debug, PartialEq)]
pub struct Change {
    /// What they become, with their places in the drawing: the two
    /// objects, or the one polyline.
    pub kept: Vec<(usize, Entity)>,
    /// The arc or the line put in the corner; none for a sharp corner.
    pub piece: Option<Entity>,
    /// The piece is an object of its own, to be added to the drawing. In
    /// a polyline it is one of the sides.
    pub own: bool,
    /// Where the two meet, carried on if need be.
    pub corner: Point,
    /// Where the first and the second now end: where the arc touches
    /// them, or the cut starts and stops.
    pub ends: (Point, Point),
    /// The centre of the arc.
    pub center: Option<Point>,
    /// For a polyline, which sides.
    pub sides: Option<Sides>,
}

/// Why a corner cannot be made as asked.
#[derive(Debug, PartialEq)]
pub enum Why {
    /// One line or arc was pointed at both times.
    Twice,
    /// One of the two is a circle, which has no end.
    Whole { second: bool },
    /// A polyline and some other object.
    Mixed,
    /// Both points are nearest this side of the polyline.
    OneSide(usize),
    /// These two sides of the polyline share no corner.
    NoCorner(usize, usize),
    /// One of the two has no length.
    NoShape { second: bool },
    /// Two lines that are parallel.
    Parallel,
    /// Two lines in one line.
    OneLine,
    /// Two arcs on one circle.
    OneCircle,
    /// A line and an arc, or two arcs, that carried on never meet.
    Apart,
    /// At this point, where they meet, the two run along each other: they
    /// touch there, or one leaves the other smoothly.
    Smooth(Point),
    /// The point one of them was pointed at with is the corner itself,
    /// and the object runs on both ways from there.
    OnCorner { second: bool, corner: Point },
    /// Both already end on the corner.
    AlreadySharp(Point),
    /// No arc of this radius touches both in the corner between them.
    NoRoom,
    /// The arc or the cut would reach one of them `need` from the corner,
    /// along it, and it ends `room` from there.
    PastEnd { second: bool, need: f64, room: f64, corner: Point },
    /// Chamfer was pointed at an arc.
    NotStraight { second: bool },
    /// A cut leaving the first at the angle given never reaches the second.
    Wide,
}

/// The line or circle a leg lies on.
#[derive(Clone, Copy, Debug)]
enum Path {
    /// The endless line through two points, of which `near` is the one
    /// towards the corner.
    Straight { near: Point, far: Point },
    /// A circle, gone round counterclockwise for a `turn` of 1 and
    /// clockwise for -1.
    Round { center: Point, radius: f64, turn: f64 },
}

/// One of the two pieces at a corner, as it leaves the corner for the end
/// it keeps.
#[derive(Clone, Copy, Debug)]
struct Leg {
    path: Path,
    /// How far from the corner its far end is, measured along it.
    room: f64,
    /// It leaves the corner the way the object itself runs: for the second
    /// end of a line, counterclockwise round an arc, on to the next vertex
    /// along a side of a polyline.
    forward: bool,
}

impl Leg {
    /// The way it is heading at `at`, a point of it.
    fn heading(&self, at: Point) -> Point {
        match self.path {
            Path::Straight { near, far } => Point::new(far.x - near.x, far.y - near.y),
            Path::Round { center, turn, .. } => Point::new(-(at.y - center.y) * turn, (at.x - center.x) * turn),
        }
    }

    /// The line or circle it lies on moved `by` to the left of the way it
    /// is heading (`side` 1) or to the right (-1). `None` for a circle
    /// moved in to its centre or past it.
    fn moved(&self, side: f64, by: f64) -> Option<Entity> {
        match self.path {
            Path::Straight { near, far } => {
                let (a, b) = beside(near, far, side * by, None);
                Some(Entity::Line { a, b })
            }
            Path::Round { center, radius, turn } => {
                let radius = radius - turn * side * by;
                (radius > 0.0).then_some(Entity::Circle { center, radius })
            }
        }
    }

    /// Where a circle about `o` that lies `by` to that side of the leg
    /// touches it: the foot of `o` on the line, or the point of the circle
    /// in line with `o` and the centre. Multiplied out before the one
    /// division; a level or upright line keeps its own coordinate.
    fn touched(&self, o: Point, side: f64, by: f64) -> Point {
        match self.path {
            Path::Straight { near, far } => {
                let (ux, uy) = (far.x - near.x, far.y - near.y);
                if uy == 0.0 {
                    return Point::new(o.x, near.y);
                }
                if ux == 0.0 {
                    return Point::new(near.x, o.y);
                }
                let (n, uu) = ((o.x - near.x) * ux + (o.y - near.y) * uy, ux * ux + uy * uy);
                Point::new(near.x + ux * n / uu, near.y + uy * n / uu)
            }
            Path::Round { center, radius, turn } => {
                let reach = radius - turn * side * by;
                Point::new(center.x + (o.x - center.x) * radius / reach, center.y + (o.y - center.y) * radius / reach)
            }
        }
    }

    /// How far along the leg from the corner `p`, a point of it, is. A
    /// point behind the corner is less than nothing along a line and
    /// nearly all the way round a circle.
    fn along(&self, corner: Point, p: Point) -> f64 {
        match self.path {
            Path::Straight { near, far } => {
                let (ux, uy) = (far.x - near.x, far.y - near.y);
                ((p.x - corner.x) * ux + (p.y - corner.y) * uy) / ux.hypot(uy)
            }
            Path::Round { center, radius, turn } => {
                ((center.angle_to(p) - center.angle_to(corner)) * turn).rem_euclid(360.0).to_radians() * radius
            }
        }
    }

    /// The point `d` along a straight leg from the corner.
    fn at(&self, corner: Point, d: f64) -> Point {
        let u = self.heading(corner);
        let length = u.x.hypot(u.y);
        Point::new(corner.x + u.x * d / length, corner.y + u.y * d / length)
    }

    fn straight(&self) -> bool {
        matches!(self.path, Path::Straight { .. })
    }
}

/// The leg a line or an arc makes at `corner`, a point of the line or
/// circle it lies on. Where the corner is on the object, between its ends,
/// the leg is the part `pick` is on. Otherwise it is the whole object,
/// carried on or cut back from its end nearer the corner.
fn leg_of(entity: &Entity, corner: Point, pick: Point, tol: f64, second: bool) -> Result<Leg, Why> {
    match *entity {
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let length = ux.hypot(uy);
            if !(length > 0.0) {
                return Err(Why::NoShape { second });
            }
            let along = |p: Point| ((p.x - a.x) * ux + (p.y - a.y) * uy) / length;
            let (at, to) = (along(corner), along(pick).clamp(0.0, length));
            let forward = if at <= tol {
                true
            } else if at >= length - tol {
                false
            } else if (to - at).abs() <= tol {
                return Err(Why::OnCorner { second, corner });
            } else {
                to > at
            };
            let (near, far) = if forward { (a, b) } else { (b, a) };
            Ok(Leg { path: Path::Straight { near, far }, room: if forward { length - at } else { at }, forward })
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            let turn = sweep(start, end);
            let off = |p: Point| (center.angle_to(p) - start).rem_euclid(360.0);
            let length = |deg: f64| deg.to_radians() * radius;
            let at = off(corner);
            let (at_from, at_to) = (corner.dist(from) <= tol, corner.dist(to) <= tol);
            let forward = if at_from || at_to {
                at_from
            } else if at < turn {
                // A point off the end of the arc points at the end it is nearer.
                let to_pick = match off(pick) {
                    deg if pick != center && deg <= turn => deg,
                    _ if pick.dist(from) <= pick.dist(to) => 0.0,
                    _ => turn,
                };
                if length((to_pick - at).abs()) <= tol {
                    return Err(Why::OnCorner { second, corner });
                }
                to_pick > at
            } else {
                // The corner is off the arc: how far round it is behind
                // the start, and beyond the end.
                let (before, after) = (360.0 - at, at - turn);
                if before != after { before < after } else { pick.dist(from) <= pick.dist(to) }
            };
            let room = match (forward, at_from || at_to) {
                (_, true) => turn,
                (true, false) => (turn - at).rem_euclid(360.0),
                (false, false) => at,
            };
            let path = Path::Round { center, radius, turn: if forward { 1.0 } else { -1.0 } };
            Ok(Leg { path, room: length(room), forward })
        }
        _ => Err(Why::Whole { second }),
    }
}

/// A line or an arc with the end that is towards the corner put on `t`.
fn ending_at(entity: &Entity, forward: bool, t: Point) -> Entity {
    match *entity {
        Entity::Line { a, b } => {
            if forward { Entity::Line { a: t, b } } else { Entity::Line { a, b: t } }
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            // The point as it is, with the angle that is its direction
            // from the centre; the other end is copied.
            if forward {
                Entity::Arc { center, radius, start: center.angle_to(t), end, from: t, to }
            } else {
                Entity::Arc { center, radius, start, end: center.angle_to(t), from, to: t }
            }
        }
        _ => entity.clone(),
    }
}

/// Where what is put in a corner meets the two legs.
struct Fit {
    ends: [Point; 2],
    /// How far along each leg from the corner that is.
    reach: [f64; 2],
    /// The centre of the arc.
    center: Option<Point>,
}

/// Whether two legs run along each other where they leave the corner, the
/// same way or opposite ways: the sine of the angle between them there is
/// under what counts as three points in a line.
fn run_together(corner: Point, legs: &[Leg; 2]) -> bool {
    let (u, v) = (legs[0].heading(corner), legs[1].heading(corner));
    !((u.x * v.y - u.y * v.x).abs() > 1e-9 * u.x.hypot(u.y) * v.x.hypot(v.y))
}

/// What `cut` comes to in the corner at `corner` between two legs.
fn solve(corner: Point, legs: &[Leg; 2], cut: Cut) -> Result<Fit, Why> {
    if cut.sharp() {
        return Ok(Fit { ends: [corner; 2], reach: [0.0; 2], center: None });
    }
    if run_together(corner, legs) {
        return Err(Why::Smooth(corner));
    }
    let (u, v) = (legs[0].heading(corner), legs[1].heading(corner));
    let lengths = u.x.hypot(u.y) * v.x.hypot(v.y);
    let (cross, dot) = (u.x * v.y - u.y * v.x, u.x * v.x + u.y * v.y);
    match cut {
        Cut::Round(radius) => {
            // The arc is between the legs: to the side of each that the
            // other leaves the corner on.
            let sides = [cross.signum(), -cross.signum()];
            let (Some(first), Some(second)) = (legs[0].moved(sides[0], radius), legs[1].moved(sides[1], radius)) else {
                return Err(Why::NoRoom);
            };
            // Two circles, or a line and a circle, moved over meet twice:
            // the centre wanted is the one whose arc touches both legs
            // ahead of the corner and nearest to it.
            let mut best: Option<Fit> = None;
            // Of two circles the smaller is named first: where they meet
            // is worked out from its centre, and the direction from that
            // centre is what says where the arc touches.
            let smaller_first = match (&first, &second) {
                (Entity::Circle { radius: r1, .. }, Entity::Circle { radius: r2, .. }) => r1 <= r2,
                _ => true,
            };
            let centers = if smaller_first { both_carried(&first, &second) } else { both_carried(&second, &first) };
            for center in centers {
                if !(center.x.is_finite() && center.y.is_finite()) {
                    continue;
                }
                let ends = [legs[0].touched(center, sides[0], radius), legs[1].touched(center, sides[1], radius)];
                let reach = [legs[0].along(corner, ends[0]), legs[1].along(corner, ends[1])];
                if reach.iter().all(|r| *r > 0.0) && best.as_ref().is_none_or(|b| reach[0] + reach[1] < b.reach[0] + b.reach[1]) {
                    best = Some(Fit { ends, reach, center: Some(center) });
                }
            }
            best.ok_or(Why::NoRoom)
        }
        Cut::Bevel(..) | Cut::Slant(..) => {
            if let Some(arc) = legs.iter().position(|leg| !leg.straight()) {
                return Err(Why::NotStraight { second: arc == 1 });
            }
            let reach = match cut {
                Cut::Slant(first, degrees) => {
                    // The triangle with the corner, where the cut starts
                    // and where it stops: the cut's angle to the first leg
                    // and the corner's own leave what is left of half a
                    // turn for the third.
                    let (sin, cos) = crate::geom::sin_cos_deg(degrees);
                    let third = sin * (dot / lengths) + cos * (cross.abs() / lengths);
                    if !(sin > 0.0 && third > 1e-9) {
                        return Err(Why::Wide);
                    }
                    [first, first * (sin / third)]
                }
                Cut::Bevel(first, second) => [first, second],
                Cut::Round(_) => [0.0; 2],
            };
            Ok(Fit { ends: [legs[0].at(corner, reach[0]), legs[1].at(corner, reach[1])], reach, center: None })
        }
    }
}

/// Which way round the arc about `center` runs from `t`, where it touches
/// `leg`, to where it touches the other leg: 1 for counterclockwise. It
/// leaves the leg the way the leg arrives, which is towards the corner.
fn turn_from(leg: &Leg, center: Point, t: Point) -> f64 {
    let ahead = leg.heading(t);
    -((t.x - center.x) * ahead.y - (t.y - center.y) * ahead.x).signum()
}

/// The arc or the line in the corner, as an object.
fn piece(fit: &Fit, legs: &[Leg; 2], cut: Cut) -> Option<Entity> {
    let [a, b] = fit.ends;
    match (cut, fit.center) {
        _ if cut.sharp() => None,
        (Cut::Round(radius), Some(center)) => {
            let (from, to) = if turn_from(&legs[0], center, a) > 0.0 { (a, b) } else { (b, a) };
            Some(Entity::Arc { center, radius, start: center.angle_to(from), end: center.angle_to(to), from, to })
        }
        _ => Some(Entity::Line { a, b }),
    }
}

/// The bulge of the arc that turns from heading `u` to heading `v`, by half
/// a turn at the most, counterclockwise for a `turn` of 1: the tangent of
/// a quarter of the angle between them. It is taken from the two
/// directions and not from points on the arc, so every arc that rounds a
/// square corner has the very same bulge, whatever its radius.
fn bulge_between(u: Point, v: Point, turn: f64) -> f64 {
    let lengths = u.x.hypot(u.y) * v.x.hypot(v.y);
    let (sin, cos) = ((u.x * v.y - u.y * v.x).abs() / lengths, (u.x * v.x + u.y * v.y) / lengths);
    // Sine and cosine of half the angle: the one that is a root of a sum,
    // and the other from it, so that nothing is lost where they are small.
    let (half_sin, half_cos) = if cos >= 0.0 {
        let half_cos = ((1.0 + cos) / 2.0).sqrt();
        (sin / (2.0 * half_cos), half_cos)
    } else {
        let half_sin = ((1.0 - cos) / 2.0).sqrt();
        (half_sin, sin / (2.0 * half_sin))
    };
    turn * half_sin / (1.0 + half_cos)
}

/// The bulge of the arc from `from` to `to` on the circle about `center`,
/// counterclockwise for a `turn` of 1: its rise over half its chord. The
/// rise of an arc of less than half a circle is taken from the chord and
/// from how far the centre is from it, added, so that a short arc of a
/// large circle loses nothing.
pub(crate) fn bulge_on(from: Point, to: Point, center: Point, radius: f64, turn: f64) -> f64 {
    let (cx, cy) = (to.x - from.x, to.y - from.y);
    let half = cx.hypot(cy) / 2.0;
    // How far the centre is to the side of the chord that the arc is not on.
    let behind = (cx * (center.y - from.y) - cy * (center.x - from.x)) / (2.0 * half) * turn;
    if behind >= 0.0 { turn * half / (radius + behind) } else { turn * (radius - behind) / half }
}

/// Whether a line or an arc is one: not a line of no length, nor an arc
/// whose two ends are one point, which would list and draw as a circle.
fn real(entity: &Entity) -> bool {
    match entity {
        Entity::Line { a, b } => a != b,
        Entity::Arc { start, end, from, to, .. } => start != end && from != to,
        _ => true,
    }
}

/// Why two lines or arcs that, carried on, meet nowhere do not.
fn why_apart(a: &Entity, b: &Entity, tol: f64) -> Why {
    match (a, b) {
        (Entity::Line { a: p, b: q }, Entity::Line { a: s, .. }) => {
            let (ux, uy) = (q.x - p.x, q.y - p.y);
            let off = ((s.x - p.x) * uy - (s.y - p.y) * ux).abs() / ux.hypot(uy);
            if off <= tol { Why::OneLine } else { Why::Parallel }
        }
        _ => match (circle_of(a), circle_of(b)) {
            (Some((c1, r1)), Some((c2, r2))) if c1.dist(c2) <= tol && (r1 - r2).abs() <= tol => Why::OneCircle,
            _ => Why::Apart,
        },
    }
}

/// The corner between two separate objects.
fn pair(drawing: &Drawing, first: (usize, Point), second: (usize, Point), cut: Cut) -> Result<Change, Why> {
    let (a, b) = (&drawing.entities[first.0], &drawing.entities[second.0]);
    for (second, entity) in [(false, a), (true, b)] {
        match entity {
            Entity::Circle { .. } => return Err(Why::Whole { second }),
            Entity::Polyline { .. } => return Err(Why::Mixed),
            Entity::Line { a, b } if a == b => return Err(Why::NoShape { second }),
            Entity::Arc { .. } if !cut.round() => return Err(Why::NotStraight { second }),
            _ => {}
        }
    }
    if first.0 == second.0 {
        return Err(Why::Twice);
    }
    let tol = slack(a, b);
    // The one drawn first is named first, as for an `int` snap and for
    // trim, so that the corner is the very point those give.
    let met = if first.0 < second.0 { both_carried(a, b) } else { both_carried(b, a) };
    let (near_a, near_b) = (nearest_on(a, first.1), nearest_on(b, second.1));
    let away = |p: &Point| p.dist(near_a) + p.dist(near_b);
    // Of two places they meet, the one nearer to where they were pointed at.
    let corner = met.into_iter().filter(|p| p.x.is_finite() && p.y.is_finite()).min_by(|p, q| away(p).total_cmp(&away(q)));
    let Some(corner) = corner else { return Err(why_apart(a, b, tol)) };
    let legs = [leg_of(a, corner, first.1, tol, false)?, leg_of(b, corner, second.1, tol, true)?];
    let fit = solve(corner, &legs, cut)?;
    for (i, leg) in legs.iter().enumerate() {
        if fit.reach[i] >= leg.room - tol {
            return Err(Why::PastEnd { second: i == 1, need: fit.reach[i], room: leg.room, corner });
        }
    }
    let kept = [ending_at(a, legs[0].forward, fit.ends[0]), ending_at(b, legs[1].forward, fit.ends[1])];
    if cut.sharp() && kept[0] == *a && kept[1] == *b {
        return Err(Why::AlreadySharp(corner));
    }
    let piece = piece(&fit, &legs, cut);
    if let Some(i) = kept.iter().position(|e| !real(e)) {
        return Err(Why::PastEnd { second: i == 1, need: fit.reach[i], room: legs[i].room, corner });
    }
    if piece.as_ref().is_some_and(|e| !real(e)) {
        return Err(Why::NoRoom);
    }
    let [one, other] = kept;
    Ok(Change {
        kept: vec![(first.0, one), (second.0, other)],
        piece,
        own: true,
        corner,
        ends: (fit.ends[0], fit.ends[1]),
        center: fit.center,
        sides: None,
    })
}

/// The sides of a polyline nearest to two points, numbered from 0.
fn sides_at(outline: &Entity, first: Point, second: Point) -> (usize, usize) {
    let sides = outline.sides();
    let nearest = |p: Point| {
        let apart: Vec<f64> = sides.iter().map(|s| s.distance_to(p)).collect();
        (0..apart.len()).min_by(|&i, &j| apart[i].total_cmp(&apart[j])).unwrap_or(0)
    };
    (nearest(first), nearest(second))
}

/// The corner between two sides of one polyline that follow each other.
fn within(outline: &Entity, index: usize, first: Point, second: Point, cut: Cut) -> Result<Change, Why> {
    let Entity::Polyline { verts, closed } = outline else { return Err(Why::Mixed) };
    let count = outline.sides().len();
    if count == 0 {
        return Err(Why::NoShape { second: false });
    }
    let picked = sides_at(outline, first, second);
    if picked.0 == picked.1 {
        return Err(Why::OneSide(picked.0 + 1));
    }
    let end_of = |side: usize| verts[(side + 1) % verts.len()].p;
    // The corner is where one of the two ends and the other starts. Two
    // sides that are a closed outline between them share two.
    let follows = |into: usize, out: usize| into + 1 == out || (*closed && into + 1 == count && out == 0);
    let away = |into: usize| end_of(into).dist(first) + end_of(into).dist(second);
    let into = [picked.0, picked.1]
        .into_iter()
        .filter(|&into| follows(into, picked.0 + picked.1 - into))
        .min_by(|&i, &j| away(i).total_cmp(&away(j)));
    let Some(into) = into else { return Err(Why::NoCorner(picked.0 + 1, picked.1 + 1)) };
    let out = picked.0 + picked.1 - into;
    let corner = verts[out].p;
    let tol = slack(outline, outline);
    // A side as a leg: the one that arrives at the corner leaves it backwards.
    let round_of = |side: usize| {
        let from = verts[side];
        (from.bulge != 0.0).then(|| bulge_arc(from.p, end_of(side), from.bulge))
    };
    let leg = |side: usize, forward: bool| -> Result<Leg, Why> {
        let (from, to) = (verts[side], end_of(side));
        if from.p == to {
            return Err(Why::NoShape { second: side == picked.1 });
        }
        let (near, far) = if forward { (from.p, to) } else { (to, from.p) };
        Ok(match round_of(side) {
            None => Leg { path: Path::Straight { near, far }, room: near.dist(far), forward },
            Some((center, radius, ..)) => {
                let turn = from.bulge.signum() * if forward { 1.0 } else { -1.0 };
                Leg { path: Path::Round { center, radius, turn }, room: 4.0 * from.bulge.abs().atan() * radius, forward }
            }
        })
    };
    // In the order they were pointed at, which is the order of a chamfer's
    // two distances.
    let legs = [leg(picked.0, picked.0 == out)?, leg(picked.1, picked.1 == out)?];
    if cut.sharp() {
        // Two sides of a polyline end on their corner as they are.
        return Err(if run_together(corner, &legs) { Why::Smooth(corner) } else { Why::AlreadySharp(corner) });
    }
    let mut fit = solve(corner, &legs, cut)?;
    // A side may be used up to its far end, which the arc or the cut then
    // ends on, but no further.
    let mut gone = Vec::new();
    for (i, side) in [picked.0, picked.1].into_iter().enumerate() {
        if fit.reach[i] > legs[i].room + tol {
            return Err(Why::PastEnd { second: i == 1, need: fit.reach[i], room: legs[i].room, corner });
        }
        if fit.reach[i] >= legs[i].room - tol {
            fit.ends[i] = if side == out { end_of(side) } else { verts[side].p };
            gone.push(side + 1);
        }
    }
    let first_in = picked.0 == into;
    let (t_in, t_out) = if first_in { (fit.ends[0], fit.ends[1]) } else { (fit.ends[1], fit.ends[0]) };
    let (in_gone, out_gone) = (gone.contains(&(into + 1)), gone.contains(&(out + 1)));
    // The new side from where the arriving side now ends to where the
    // leaving one now starts.
    let (leg_in, leg_out) = if first_in { (&legs[0], &legs[1]) } else { (&legs[1], &legs[0]) };
    let bulge = match (cut, fit.center) {
        (Cut::Round(_), Some(center)) => {
            // The outline arrives against the way its leg leaves the corner.
            let (arriving, leaving) = (leg_in.heading(t_in), leg_out.heading(t_out));
            bulge_between(Point::new(-arriving.x, -arriving.y), leaving, turn_from(leg_in, center, t_in))
        }
        _ => 0.0,
    };
    // An arc side that now ends somewhere else keeps its circle.
    let rest = |side: usize, from: Point, to: Point| match round_of(side) {
        Some((center, radius, ..)) => bulge_on(from, to, center, radius, verts[side].bulge.signum()),
        None => 0.0,
    };
    let mut made: Vec<Vertex> = Vec::with_capacity(verts.len() + 1);
    let mut new = 0;
    for (i, vertex) in verts.iter().enumerate() {
        if i == out {
            if !in_gone {
                new = made.len() + 1;
                made.push(Vertex { p: t_in, bulge });
            }
            if !out_gone {
                made.push(Vertex { p: t_out, bulge: rest(out, t_out, end_of(out)) });
            }
        } else if i == into {
            if in_gone {
                new = made.len() + 1;
                made.push(Vertex { p: vertex.p, bulge });
            } else {
                made.push(Vertex { p: vertex.p, bulge: rest(into, vertex.p, t_in) });
            }
        } else {
            made.push(*vertex);
        }
    }
    let shape = Entity::Polyline { verts: made, closed: *closed };
    let sound = match &shape {
        Entity::Polyline { verts, .. } => {
            verts.len() >= 2 && verts.iter().all(|v| v.bulge.is_finite() && v.p.x.is_finite() && v.p.y.is_finite())
        }
        _ => false,
    };
    let sides = shape.sides();
    if !sound || sides.iter().any(|s| !real(s)) || t_in == t_out {
        return Err(Why::NoRoom);
    }
    let between = match (cut, fit.center) {
        (Cut::Round(radius), Some(center)) => {
            let (from, to) = if bulge > 0.0 { (t_in, t_out) } else { (t_out, t_in) };
            Entity::Arc { center, radius, start: center.angle_to(from), end: center.angle_to(to), from, to }
        }
        _ => Entity::Line { a: t_in, b: t_out },
    };
    Ok(Change {
        kept: vec![(index, shape)],
        piece: Some(between),
        own: false,
        corner,
        ends: (fit.ends[0], fit.ends[1]),
        center: fit.center,
        sides: Some(Sides { between: (picked.0 + 1, picked.1 + 1), new, count: sides.len(), gone }),
    })
}

/// What `cut` makes of the corner between the object at place `first.0`,
/// pointed at with `first.1`, and the one at `second.0`, pointed at with
/// `second.1`: two lines or arcs, or two sides of one polyline.
pub fn fit(drawing: &Drawing, first: (usize, Point), second: (usize, Point), cut: Cut) -> Result<Change, Why> {
    match &drawing.entities[first.0] {
        outline @ Entity::Polyline { .. } if first.0 == second.0 => within(outline, first.0, first.1, second.1, cut),
        _ => pair(drawing, first, second, cut),
    }
}

/// The message for a refusal of `fit` with the same arguments.
pub fn explain(why: &Why, drawing: &Drawing, first: (usize, Point), second: (usize, Point), cut: Cut) -> String {
    let (a, b) = (&drawing.entities[first.0], &drawing.entities[second.0]);
    let (one, other) = (format!("object {} ({})", first.0 + 1, kind(a)), format!("object {} ({})", second.0 + 1, kind(b)));
    let capital = |s: &str| {
        let mut letters = s.chars();
        letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
    };
    // Two sides of one polyline are named as its sides, two objects as objects.
    let same = first.0 == second.0 && matches!(a, Entity::Polyline { .. });
    let whole = one.clone();
    let (both, one, other) = if same {
        let (i, j) = sides_at(a, first.1, second.1);
        (format!("Sides {} and {} of {whole}", i + 1, j + 1), format!("side {}", i + 1), format!("side {}", j + 1))
    } else {
        (format!("Objects {} ({}) and {} ({})", first.0 + 1, kind(a), second.0 + 1, kind(b)), one, other)
    };
    let which = |second: &bool| if *second { &other } else { &one };
    let (verb, done, does) = if cut.round() { ("fillet", "filleted", "round") } else { ("chamfer", "chamfered", "cut off") };
    let num = |v: f64| fmt_num(v, 9);
    let how = cut.how();
    let touching = if cut.round() { "the arc would touch" } else { "the cut would reach" };
    let text = match why {
        Why::Twice => format!("That is {whole} again: {verb} takes two different objects, or two sides of one polyline."),
        Why::Whole { second } if cut.round() => format!(
            "{} has no end to cut back or carry on: fillet works on lines, arcs and the corners of polylines.",
            capital(which(second))
        ),
        Why::Whole { second } | Why::NotStraight { second } => format!(
            "{} is not straight: chamfer cuts the corner between two lines, or two straight sides of a polyline.",
            capital(which(second))
        ),
        Why::Mixed => format!(
            "{both} cannot be {done} together: a side of a polyline goes with the side next to it in the same polyline only."
        ),
        Why::OneSide(side) => {
            format!("Both points are on side {side} of {whole}: point at the two sides either side of the corner.")
        }
        Why::NoCorner(i, j) => {
            format!("Sides {i} and {j} of {whole} do not share a corner: point at two sides that follow each other.")
        }
        Why::NoShape { second } => format!("{} has no length, so it leads to no corner.", capital(which(second))),
        Why::Parallel => format!("{both} are parallel: carried on they never meet, so there is no corner to {does}."),
        Why::OneLine => format!("{both} lie in one line, so there is no corner between them to {does}."),
        Why::OneCircle => format!("{both} lie on one circle, so there is no corner between them to {does}."),
        Why::Apart => format!("{both} never meet, however far they are carried on, so there is no corner to {does}."),
        Why::Smooth(at) => format!(
            "{both} meet at {} running along each other, not at an angle: there is no corner there to {does}.",
            fmt_point_exact(*at)
        ),
        Why::OnCorner { second, corner } => format!(
            "That point is the corner itself, {}, and {} runs on both ways from it: point at the piece of it to keep.",
            fmt_point_exact(*corner),
            which(second)
        ),
        Why::AlreadySharp(at) => format!("{both} already end in a sharp corner at {}.", fmt_point_exact(*at)),
        Why::NoRoom => format!("{both} cannot be {done} {how}: no arc that size fits in the corner between them."),
        Why::PastEnd { second, need, room, corner } => format!(
            "{both} cannot be {done} {how}: {touching} {} {} from the corner at {}, and it ends {} from there.",
            which(second),
            num(*need),
            fmt_point_exact(*corner),
            num(*room)
        ),
        Why::Wide => format!("{both} cannot be {done} {how}: a cut that leaves {one} at that angle never reaches {other}."),
    };
    text + " Nothing changed."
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

    fn drawing(entities: Vec<Entity>) -> Drawing {
        Drawing::of(entities)
    }

    /// Fillet of objects 1 and 2, pointed at with these two points.
    fn fillet(d: &Drawing, radius: f64, a: (f64, f64), b: (f64, f64)) -> Result<Change, Why> {
        fit(d, (0, p(a.0, a.1)), (1, p(b.0, b.1)), Cut::Round(radius))
    }

    /// Chamfer of objects 1 and 2 by two distances.
    fn chamfer(d: &Drawing, first: f64, second: f64, a: (f64, f64), b: (f64, f64)) -> Result<Change, Why> {
        fit(d, (0, p(a.0, a.1)), (1, p(b.0, b.1)), Cut::Bevel(first, second))
    }

    /// The corner of a polyline, object 1, between the sides nearest two points.
    fn corner(e: &Entity, cut: Cut, a: (f64, f64), b: (f64, f64)) -> Result<Change, Why> {
        fit(&drawing(vec![e.clone()]), (0, p(a.0, a.1)), (0, p(b.0, b.1)), cut)
    }

    /// What the two objects became.
    fn kept(change: &Change) -> Vec<Entity> {
        change.kept.iter().map(|(_, e)| e.clone()).collect()
    }

    /// The vertices of a polyline as (x, y, bulge).
    fn corners(e: &Entity) -> Vec<(f64, f64, f64)> {
        let Entity::Polyline { verts, .. } = e else { panic!("{e:?} is no polyline") };
        verts.iter().map(|v| (v.p.x, v.p.y, v.bulge)).collect()
    }

    fn plate(corners: &[(f64, f64)], closed: bool) -> Entity {
        Entity::straight(corners.iter().map(|&(x, y)| p(x, y)).collect(), closed)
    }

    /// The bulge of a quarter circle, as every arc that rounds a square corner has it.
    const QUARTER: f64 = 0.41421356237309503;

    #[track_caller]
    fn assert_corners(e: &Entity, want: &[(f64, f64, f64)]) {
        assert_eq!(corners(e), want);
    }

    #[test]
    fn two_lines_end_on_an_arc_that_touches_both() {
        // a right corner at 100,0: everything is a whole number
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]);
        let made = fillet(&d, 10.0, (50.0, 0.0), (100.0, 30.0)).unwrap();
        assert_eq!(kept(&made), [line(0.0, 0.0, 90.0, 0.0), line(100.0, 10.0, 100.0, 60.0)]);
        let arc = Entity::Arc { center: p(90.0, 10.0), radius: 10.0, start: 270.0, end: 0.0, from: p(90.0, 0.0), to: p(100.0, 10.0) };
        assert_eq!(made.piece, Some(arc));
        assert!(made.own && made.sides.is_none());
        assert_eq!((made.corner, made.ends, made.center), (p(100.0, 0.0), (p(90.0, 0.0), p(100.0, 10.0)), Some(p(90.0, 10.0))));
        // named the other way round, the ends are too; the arc is the same arc
        let other = fit(&d, (1, p(100.0, 30.0)), (0, p(50.0, 0.0)), Cut::Round(10.0)).unwrap();
        assert_eq!(other.kept, [(1, line(100.0, 10.0, 100.0, 60.0)), (0, line(0.0, 0.0, 90.0, 0.0))]);
        assert_eq!((other.ends, &other.piece), ((p(100.0, 10.0), p(90.0, 0.0)), &made.piece));
        // a 3-4-5 slope: the arc touches 10 along each from the corner
        let d = drawing(vec![line(0.0, 100.0, 100.0, 100.0), line(0.0, 100.0, 60.0, 180.0)]);
        let made = fillet(&d, 5.0, (50.0, 100.0), (30.0, 140.0)).unwrap();
        assert_eq!(kept(&made), [line(10.0, 100.0, 100.0, 100.0), line(6.0, 108.0, 60.0, 180.0)]);
        assert_eq!((made.center, made.ends), (Some(p(10.0, 105.0)), (p(10.0, 100.0), p(6.0, 108.0))));
        let Some(Entity::Arc { radius, from, to, .. }) = made.piece else { panic!() };
        assert_eq!((radius, from, to), (5.0, p(6.0, 108.0), p(10.0, 100.0)), "counterclockwise from the slope round to the level line");
    }

    #[test]
    fn the_piece_of_each_line_that_was_pointed_at_is_the_one_kept() {
        // two lines that cross at 0,0: each of the four corners between them
        let d = drawing(vec![line(-50.0, 0.0, 50.0, 0.0), line(0.0, -50.0, 0.0, 50.0)]);
        let made = fillet(&d, 10.0, (30.0, 0.0), (0.0, 30.0)).unwrap();
        assert_eq!(kept(&made), [line(10.0, 0.0, 50.0, 0.0), line(0.0, 10.0, 0.0, 50.0)]);
        assert_eq!(made.center, Some(p(10.0, 10.0)));
        let made = fillet(&d, 10.0, (-30.0, 0.0), (0.0, 30.0)).unwrap();
        assert_eq!(kept(&made), [line(-50.0, 0.0, -10.0, 0.0), line(0.0, 10.0, 0.0, 50.0)]);
        let made = fillet(&d, 10.0, (-30.0, 0.0), (0.0, -30.0)).unwrap();
        assert_eq!(kept(&made), [line(-50.0, 0.0, -10.0, 0.0), line(0.0, -50.0, 0.0, -10.0)]);
        assert_eq!(made.center, Some(p(-10.0, -10.0)));
        let made = fillet(&d, 10.0, (30.0, 0.0), (0.0, -30.0)).unwrap();
        assert_eq!(kept(&made), [line(10.0, 0.0, 50.0, 0.0), line(0.0, -50.0, 0.0, -10.0)]);
        // pointed at near the corner, on the bit the arc replaces: still that side of the corner
        let made = fillet(&d, 10.0, (2.0, 0.0), (0.0, -3.0)).unwrap();
        assert_eq!(kept(&made), [line(10.0, 0.0, 50.0, 0.0), line(0.0, -50.0, 0.0, -10.0)]);
        // beside the line, or out past its end: the place on it that is nearest
        let made = fillet(&d, 10.0, (300.0, 40.0), (-20.0, 99.0)).unwrap();
        assert_eq!(kept(&made), [line(10.0, 0.0, 50.0, 0.0), line(0.0, 10.0, 0.0, 50.0)]);
        // at the corner itself there is no telling
        assert_eq!(fillet(&d, 10.0, (0.0, 0.0), (0.0, 30.0)), Err(Why::OnCorner { second: false, corner: p(0.0, 0.0) }));
        assert_eq!(fillet(&d, 10.0, (30.0, 0.0), (5.0, 0.0)), Err(Why::OnCorner { second: true, corner: p(0.0, 0.0) }));
        // a line that ends on the middle of another: the other is kept on the side pointed at
        let d = drawing(vec![line(0.0, 0.0, 0.0, 40.0), line(-50.0, 0.0, 50.0, 0.0)]);
        let made = fillet(&d, 10.0, (0.0, 20.0), (-20.0, 0.0)).unwrap();
        assert_eq!(kept(&made), [line(0.0, 10.0, 0.0, 40.0), line(-50.0, 0.0, -10.0, 0.0)]);
    }

    #[test]
    fn lines_that_stop_short_of_the_corner_are_carried_on_to_the_arc() {
        // neither reaches 100,0, and where they were pointed at does not matter
        let d = drawing(vec![line(0.0, 0.0, 50.0, 0.0), line(100.0, 60.0, 100.0, 20.0)]);
        for (a, b) in [((40.0, 0.0), (100.0, 30.0)), ((0.0, 0.0), (100.0, 60.0))] {
            let made = fillet(&d, 10.0, a, b).unwrap();
            assert_eq!(kept(&made), [line(0.0, 0.0, 90.0, 0.0), line(100.0, 60.0, 100.0, 10.0)]);
            assert_eq!(made.corner, p(100.0, 0.0));
        }
        // one runs past and is cut back, one stops short and is carried on
        let d = drawing(vec![line(0.0, 0.0, 120.0, 0.0), line(100.0, 20.0, 100.0, 60.0)]);
        let made = fillet(&d, 10.0, (50.0, 0.0), (100.0, 40.0)).unwrap();
        assert_eq!(kept(&made), [line(0.0, 0.0, 90.0, 0.0), line(100.0, 10.0, 100.0, 60.0)]);
        // the same line kept on its other side
        let made = fillet(&d, 10.0, (115.0, 0.0), (100.0, 40.0)).unwrap();
        assert_eq!(kept(&made), [line(110.0, 0.0, 120.0, 0.0), line(100.0, 10.0, 100.0, 60.0)]);
        assert_eq!(made.center, Some(p(110.0, 10.0)));
    }

    #[test]
    fn a_radius_of_nothing_makes_a_sharp_corner() {
        // 0,0 to 40,30 and 100,0 to 90,30 carried on meet at 80,60
        let d = drawing(vec![line(0.0, 0.0, 40.0, 30.0), line(100.0, 0.0, 90.0, 30.0)]);
        let made = fillet(&d, 0.0, (20.0, 15.0), (95.0, 15.0)).unwrap();
        assert_eq!(kept(&made), [line(0.0, 0.0, 80.0, 60.0), line(100.0, 0.0, 80.0, 60.0)]);
        assert_eq!((made.piece, made.center, made.corner, made.ends), (None, None, p(80.0, 60.0), (p(80.0, 60.0), p(80.0, 60.0))));
        // the corner is the point an int snap gives for the two, to the last bit
        let d = drawing(vec![line(0.1, 0.2, 31.7, 12.9), line(77.3, -4.1, 61.9, 8.3)]);
        let made = fillet(&d, 0.0, (10.0, 4.0), (70.0, 2.0)).unwrap();
        let snap = crate::intersect::both_carried(&d.entities[0], &d.entities[1])[0];
        assert_eq!(kept(&made), [Entity::Line { a: p(0.1, 0.2), b: snap }, Entity::Line { a: p(77.3, -4.1), b: snap }]);
        // lines that cross are cut back to where they cross, on the sides pointed at
        let d = drawing(vec![line(-50.0, 0.0, 50.0, 0.0), line(0.0, -50.0, 0.0, 50.0)]);
        let made = fillet(&d, 0.0, (-30.0, 0.0), (0.0, 30.0)).unwrap();
        assert_eq!(kept(&made), [line(-50.0, 0.0, 0.0, 0.0), line(0.0, 0.0, 0.0, 50.0)]);
        // a chamfer by 0 and 0 is the same thing
        assert_eq!(kept(&chamfer(&d, 0.0, 0.0, (-30.0, 0.0), (0.0, 30.0)).unwrap()), kept(&made));
        // two that already end on their corner are left alone
        let d = drawing(vec![line(0.0, 0.0, 80.0, 60.0), line(100.0, 0.0, 80.0, 60.0)]);
        assert_eq!(fillet(&d, 0.0, (20.0, 15.0), (95.0, 15.0)), Err(Why::AlreadySharp(p(80.0, 60.0))));
    }

    #[test]
    fn parallel_lines_have_no_corner() {
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(0.0, 20.0, 100.0, 20.0)]);
        assert_eq!(fillet(&d, 10.0, (50.0, 0.0), (50.0, 20.0)), Err(Why::Parallel));
        assert_eq!(fillet(&d, 0.0, (50.0, 0.0), (50.0, 20.0)), Err(Why::Parallel));
        assert_eq!(chamfer(&d, 5.0, 5.0, (50.0, 0.0), (50.0, 20.0)), Err(Why::Parallel));
        // on a slope, and running opposite ways
        let d = drawing(vec![line(0.0, 0.0, 40.0, 30.0), line(88.0, 71.0, 8.0, 11.0)]);
        assert_eq!(fillet(&d, 3.0, (20.0, 15.0), (48.0, 41.0)), Err(Why::Parallel));
        // in one line: end to end, apart, or over each other
        for other in [line(100.0, 0.0, 150.0, 0.0), line(120.0, 0.0, 150.0, 0.0), line(50.0, 0.0, 150.0, 0.0)] {
            let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), other]);
            assert_eq!(fillet(&d, 10.0, (50.0, 0.0), (140.0, 0.0)), Err(Why::OneLine));
        }
    }

    #[test]
    fn a_radius_too_big_to_fit_is_refused() {
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]);
        // the arc would touch the upright 80 from the corner, and it is 60 long
        let corner = p(100.0, 0.0);
        assert_eq!(fillet(&d, 80.0, (50.0, 0.0), (100.0, 30.0)), Err(Why::PastEnd { second: true, need: 80.0, room: 60.0, corner }));
        assert_eq!(fillet(&d, 150.0, (50.0, 0.0), (100.0, 30.0)), Err(Why::PastEnd { second: false, need: 150.0, room: 100.0, corner }));
        // touching at the very end would leave a line of no length
        assert_eq!(fillet(&d, 60.0, (50.0, 0.0), (100.0, 30.0)), Err(Why::PastEnd { second: true, need: 60.0, room: 60.0, corner }));
        // a little less fits
        let made = fillet(&d, 59.0, (50.0, 0.0), (100.0, 30.0)).unwrap();
        assert_eq!(kept(&made), [line(0.0, 0.0, 41.0, 0.0), line(100.0, 59.0, 100.0, 60.0)]);
        // what counts is the piece kept: on the far side of the corner the level line is 20 long
        let d = drawing(vec![line(0.0, 0.0, 120.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]);
        assert_eq!(fillet(&d, 30.0, (110.0, 0.0), (100.0, 30.0)), Err(Why::PastEnd { second: false, need: 30.0, room: 20.0, corner }));
        assert!(fillet(&d, 30.0, (50.0, 0.0), (100.0, 30.0)).is_ok());
        // a sharp corner between lines that slope towards each other needs more room
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(0.0, 0.0, 60.0, 80.0)]);
        assert_eq!(fillet(&d, 51.0, (50.0, 0.0), (30.0, 40.0)), Err(Why::PastEnd { second: false, need: 102.0, room: 100.0, corner: p(0.0, 0.0) }));
        assert!(fillet(&d, 49.0, (50.0, 0.0), (30.0, 40.0)).is_ok());
    }

    #[test]
    fn a_line_and_an_arc_end_on_an_arc_that_touches_both() {
        // the arc about 0,0 of radius 50 from 50,0 round to 0,50, and a level line across it at
        // y = 37. Outside the arc and above the line, an arc of radius 15 about 39,52 touches
        // the line at 39,37 and the arc at 30,40.
        let d = drawing(vec![line(10.0, 37.0, 80.0, 37.0), arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0))]);
        let made = fillet(&d, 15.0, (60.0, 37.0), (14.0, 48.0)).unwrap();
        assert_eq!(kept(&made), [line(39.0, 37.0, 80.0, 37.0), arc(0.0, 0.0, (30.0, 40.0), (0.0, 50.0))]);
        assert_eq!((made.center, made.ends), (Some(p(39.0, 52.0)), (p(39.0, 37.0), p(30.0, 40.0))));
        let Some(Entity::Arc { center, radius, from, to, .. }) = made.piece else { panic!() };
        assert_eq!((center, radius, from, to), (p(39.0, 52.0), 15.0, p(30.0, 40.0), p(39.0, 37.0)));
        // the end of the arc that was not touched is the very point it was, and so is its angle
        let Entity::Arc { end, to, .. } = made.kept[1].1 else { panic!() };
        assert_eq!((end, to), (90.0, p(0.0, 50.0)));
        // inside the arc and below a level line at y = 42: radius 10 about 24,32, touching at
        // 24,42 and at 30,40 again
        let d = drawing(vec![line(-10.0, 42.0, 80.0, 42.0), arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0))]);
        let made = fillet(&d, 10.0, (0.0, 42.0), (48.0, 14.0)).unwrap();
        assert_eq!(kept(&made), [line(-10.0, 42.0, 24.0, 42.0), arc(0.0, 0.0, (50.0, 0.0), (30.0, 40.0))]);
        assert_eq!((made.center, made.ends), (Some(p(24.0, 32.0)), (p(24.0, 42.0), p(30.0, 40.0))));
        // named arc first
        let d = drawing(vec![arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0)), line(-10.0, 42.0, 80.0, 42.0)]);
        let made = fillet(&d, 10.0, (48.0, 14.0), (0.0, 42.0)).unwrap();
        assert_eq!(kept(&made), [arc(0.0, 0.0, (50.0, 0.0), (30.0, 40.0)), line(-10.0, 42.0, 24.0, 42.0)]);
        assert_eq!(made.ends, (p(30.0, 40.0), p(24.0, 42.0)));
    }

    #[test]
    fn an_arc_that_stops_short_of_the_line_is_carried_on_round_its_circle() {
        // from 0,50 round to -50,0: the line at y = 37 is 42 degrees back from its start
        let d = drawing(vec![line(10.0, 37.0, 80.0, 37.0), arc(0.0, 0.0, (0.0, 50.0), (-50.0, 0.0))]);
        let made = fillet(&d, 15.0, (60.0, 37.0), (-30.0, 40.0)).unwrap();
        assert_eq!(kept(&made), [line(39.0, 37.0, 80.0, 37.0), arc(0.0, 0.0, (30.0, 40.0), (-50.0, 0.0))]);
        // with a radius of 0 both end where the line meets the circle
        let made = fillet(&d, 0.0, (60.0, 37.0), (-30.0, 40.0)).unwrap();
        let at = p(1131f64.sqrt(), 37.0);
        assert_eq!(made.corner, at);
        assert_eq!(kept(&made), [Entity::Line { a: at, b: p(80.0, 37.0) }, arc(0.0, 0.0, (at.x, at.y), (-50.0, 0.0))]);
        // the line meets the circle twice: the corner is the one nearer to where they were pointed at
        let made = fillet(&d, 0.0, (20.0, 37.0), (-45.0, 20.0)).unwrap();
        assert_eq!(made.corner, p(-(1131f64.sqrt()), 37.0));
        assert_eq!(kept(&made), [Entity::Line { a: made.corner, b: p(80.0, 37.0) }, arc(0.0, 0.0, (made.corner.x, 37.0), (-50.0, 0.0))]);
    }

    #[test]
    fn an_arc_has_to_fit_inside_the_arc_it_touches_from_within() {
        // a level line at y = 42 cuts a cap 8 high off the circle of radius 50: an arc in the
        // corner between the line and the cap can have a radius of 4 at the most
        let d = drawing(vec![line(-40.0, 42.0, 40.0, 42.0), arc(0.0, 0.0, (50.0, 0.0), (-50.0, 0.0))]);
        let made = fillet(&d, 3.0, (0.0, 42.0), (14.0, 48.0)).unwrap();
        let (center, [on_line, on_arc]) = (made.center.unwrap(), [made.ends.0, made.ends.1]);
        assert_eq!((center.y, on_line.y), (45.0, 42.0));
        assert!((center.dist(p(0.0, 0.0)) - 47.0).abs() < 1e-13 && (on_arc.dist(center) - 3.0).abs() < 1e-13);
        assert!(center.x > 0.0 && center.x < 1131f64.sqrt());
        assert_eq!(fillet(&d, 5.0, (0.0, 42.0), (14.0, 48.0)), Err(Why::NoRoom));
        // below the line there is room for 46; an arc as large as the one it is inside never fits
        assert!(fillet(&d, 40.0, (0.0, 42.0), (48.0, 14.0)).is_ok());
        assert_eq!(fillet(&d, 47.0, (0.0, 42.0), (48.0, 14.0)), Err(Why::NoRoom));
        assert_eq!(fillet(&d, 50.0, (0.0, 42.0), (48.0, 14.0)), Err(Why::NoRoom));
        assert_eq!(fillet(&d, 80.0, (0.0, 42.0), (48.0, 14.0)), Err(Why::NoRoom));
    }

    #[test]
    fn a_line_that_only_touches_an_arc_makes_no_corner_with_it() {
        // level at y = 50 over the top of the arc: they share 0,50 and no more
        let d = drawing(vec![line(-40.0, 50.0, 40.0, 50.0), arc(0.0, 0.0, (50.0, 0.0), (-50.0, 0.0))]);
        assert_eq!(fillet(&d, 5.0, (-20.0, 50.0), (30.0, 40.0)), Err(Why::Smooth(p(0.0, 50.0))));
        assert_eq!(fillet(&d, 5.0, (20.0, 50.0), (30.0, 40.0)), Err(Why::Smooth(p(0.0, 50.0))));
        // a radius of 0 still ends both on that point
        let made = fillet(&d, 0.0, (-20.0, 50.0), (30.0, 40.0)).unwrap();
        assert_eq!(kept(&made), [line(-40.0, 50.0, 0.0, 50.0), arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0))]);
        // a line and an arc that never meet, however far they are carried on
        let d = drawing(vec![line(-40.0, 60.0, 40.0, 60.0), arc(0.0, 0.0, (50.0, 0.0), (-50.0, 0.0))]);
        assert_eq!(fillet(&d, 5.0, (-20.0, 60.0), (30.0, 40.0)), Err(Why::Apart));
        assert_eq!(fillet(&d, 0.0, (-20.0, 60.0), (30.0, 40.0)), Err(Why::Apart));
    }

    #[test]
    fn two_arcs_end_on_an_arc_that_touches_both() {
        // circles of radius 130 about 117,156 and of radius 65 about -50,120 cross near 6.4,87.7;
        // outside both, an arc of radius 65 about 0,0 touches one at 39,52 and the other at -25,60
        let d = drawing(vec![arc(117.0, 156.0, (5.0, 90.0), (117.0, 26.0)), arc(-50.0, 120.0, (-50.0, 55.0), (10.0, 95.0))]);
        let made = fillet(&d, 65.0, (85.0, 30.0), (-34.0, 57.0)).unwrap();
        assert_eq!(kept(&made), [arc(117.0, 156.0, (39.0, 52.0), (117.0, 26.0)), arc(-50.0, 120.0, (-50.0, 55.0), (-25.0, 60.0))]);
        assert_eq!((made.center, made.ends), (Some(p(0.0, 0.0)), (p(39.0, 52.0), p(-25.0, 60.0))));
        let Some(Entity::Arc { radius, from, to, .. }) = made.piece else { panic!() };
        assert_eq!((radius, from, to), (65.0, p(39.0, 52.0), p(-25.0, 60.0)));
        // arcs on one circle, and arcs whose circles never meet
        let d = drawing(vec![arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0)), arc(0.0, 0.0, (-50.0, 0.0), (0.0, -50.0))]);
        assert_eq!(fillet(&d, 5.0, (40.0, 30.0), (-40.0, -30.0)), Err(Why::OneCircle));
        let d = drawing(vec![arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0)), arc(200.0, 0.0, (150.0, 0.0), (200.0, -50.0))]);
        assert_eq!(fillet(&d, 5.0, (40.0, 30.0), (160.0, -30.0)), Err(Why::Apart));
    }

    #[test]
    fn what_has_no_end_or_no_partner_is_refused() {
        let circle = Entity::Circle { center: p(0.0, 0.0), radius: 20.0 };
        let square = plate(&[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)], true);
        let d = drawing(vec![line(-50.0, 10.0, 50.0, 10.0), circle.clone()]);
        assert_eq!(fillet(&d, 5.0, (-40.0, 10.0), (0.0, 20.0)), Err(Why::Whole { second: true }));
        assert_eq!(fit(&d, (1, p(0.0, 20.0)), (0, p(-40.0, 10.0)), Cut::Round(5.0)), Err(Why::Whole { second: false }));
        assert_eq!(fit(&d, (0, p(-40.0, 10.0)), (0, p(40.0, 10.0)), Cut::Round(5.0)), Err(Why::Twice));
        // a polyline goes with itself only
        let d = drawing(vec![line(-50.0, 10.0, 50.0, 10.0), square]);
        assert_eq!(fillet(&d, 5.0, (-40.0, 10.0), (40.0, 20.0)), Err(Why::Mixed));
        assert_eq!(fit(&d, (1, p(40.0, 20.0)), (0, p(-40.0, 10.0)), Cut::Round(5.0)), Err(Why::Mixed));
        // a line of no length
        let d = drawing(vec![line(-50.0, 10.0, 50.0, 10.0), line(0.0, 0.0, 0.0, 0.0)]);
        assert_eq!(fillet(&d, 5.0, (-40.0, 10.0), (0.0, 0.0)), Err(Why::NoShape { second: true }));
    }

    #[test]
    fn a_corner_of_a_polyline_is_rounded_between_its_two_sides() {
        let rectangle = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)], true);
        let made = corner(&rectangle, Cut::Round(10.0), (50.0, 0.0), (100.0, 30.0)).unwrap();
        let shape = &made.kept[0].1;
        assert_corners(shape, &[(0.0, 0.0, 0.0), (90.0, 0.0, QUARTER), (100.0, 10.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)]);
        assert_eq!((made.kept.len(), made.own), (1, false));
        assert_eq!(made.sides, Some(Sides { between: (1, 2), new: 2, count: 5, gone: vec![] }));
        assert_eq!((made.corner, made.ends, made.center), (p(100.0, 0.0), (p(90.0, 0.0), p(100.0, 10.0)), Some(p(90.0, 10.0))));
        // the arc as it is shown before the click, with the radius as it was asked for
        let arc = Entity::Arc { center: p(90.0, 10.0), radius: 10.0, start: 270.0, end: 0.0, from: p(90.0, 0.0), to: p(100.0, 10.0) };
        assert_eq!(made.piece, Some(arc));
        // pointed at the other way round: the same shape, the ends in the order pointed at
        let other = corner(&rectangle, Cut::Round(10.0), (100.0, 30.0), (50.0, 0.0)).unwrap();
        assert_eq!(&other.kept[0].1, shape);
        assert_eq!((other.ends, other.sides.unwrap().between), ((p(100.0, 10.0), p(90.0, 0.0)), (2, 1)));
        // the corner at the first vertex, between the last side and the first
        let made = corner(&rectangle, Cut::Round(10.0), (0.0, 30.0), (50.0, 0.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 10.0, QUARTER), (10.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)]);
        assert_eq!(made.sides, Some(Sides { between: (4, 1), new: 1, count: 5, gone: vec![] }));
        // drawn clockwise, the arc turns clockwise
        let clockwise = plate(&[(0.0, 0.0), (0.0, 60.0), (100.0, 60.0), (100.0, 0.0)], true);
        let made = corner(&clockwise, Cut::Round(10.0), (50.0, 60.0), (100.0, 30.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 0.0, 0.0), (0.0, 60.0, 0.0), (90.0, 60.0, -QUARTER), (100.0, 50.0, 0.0), (100.0, 0.0, 0.0)]);
        // the area lost at each corner is that of a square less a quarter circle
        let lost = 100.0 - 25.0 * std::f64::consts::PI;
        assert!((made.kept[0].1.area().unwrap() - (6000.0 - lost)).abs() < 1e-9);
    }

    #[test]
    fn only_two_sides_that_share_a_corner_can_be_rounded() {
        let rectangle = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)], true);
        assert_eq!(corner(&rectangle, Cut::Round(10.0), (50.0, 0.0), (20.0, 0.0)), Err(Why::OneSide(1)));
        assert_eq!(corner(&rectangle, Cut::Round(10.0), (50.0, 0.0), (50.0, 60.0)), Err(Why::NoCorner(1, 3)));
        assert_eq!(corner(&rectangle, Cut::Round(10.0), (0.0, 30.0), (100.0, 30.0)), Err(Why::NoCorner(4, 2)));
        // an open one has no corner between its last side and its first
        let open = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)], false);
        assert_eq!(corner(&open, Cut::Round(10.0), (0.0, 60.0), (0.0, 0.0)), Err(Why::NoCorner(3, 1)));
        let made = corner(&open, Cut::Round(10.0), (50.0, 60.0), (100.0, 30.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 50.0, QUARTER), (90.0, 60.0, 0.0), (0.0, 60.0, 0.0)]);
        // a corner of a polyline is sharp as it is
        assert_eq!(corner(&rectangle, Cut::Round(0.0), (50.0, 0.0), (100.0, 30.0)), Err(Why::AlreadySharp(p(100.0, 0.0))));
        assert_eq!(corner(&rectangle, Cut::Bevel(0.0, 0.0), (50.0, 0.0), (100.0, 30.0)), Err(Why::AlreadySharp(p(100.0, 0.0))));
        // sides that leave each other smoothly have no corner: the end of a slot
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let slot = Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)], closed: true };
        assert_eq!(corner(&slot, Cut::Round(2.0), (120.0, 17.0), (158.0, 25.0)), Err(Why::Smooth(p(150.0, 17.0))));
        assert_eq!(corner(&slot, Cut::Round(0.0), (120.0, 17.0), (158.0, 25.0)), Err(Why::Smooth(p(150.0, 17.0))));
        // too big for the shorter side
        let corner_at = p(100.0, 0.0);
        assert_eq!(
            corner(&rectangle, Cut::Round(70.0), (50.0, 0.0), (100.0, 30.0)),
            Err(Why::PastEnd { second: true, need: 70.0, room: 60.0, corner: corner_at })
        );
    }

    #[test]
    fn a_side_of_a_polyline_can_be_used_up_to_its_far_end() {
        // a plate 100 x 16 with both right-hand corners rounded at 8: the second arc takes all
        // that the first left of the short side, and the end is a half circle in two arcs
        let plate = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 16.0), (0.0, 16.0)], true);
        let once = corner(&plate, Cut::Round(8.0), (50.0, 0.0), (100.0, 4.0)).unwrap().kept.remove(0).1;
        assert_corners(&once, &[(0.0, 0.0, 0.0), (92.0, 0.0, QUARTER), (100.0, 8.0, 0.0), (100.0, 16.0, 0.0), (0.0, 16.0, 0.0)]);
        let made = corner(&once, Cut::Round(8.0), (100.0, 12.0), (50.0, 16.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 0.0, 0.0), (92.0, 0.0, QUARTER), (100.0, 8.0, QUARTER), (92.0, 16.0, 0.0), (0.0, 16.0, 0.0)]);
        assert_eq!(made.sides, Some(Sides { between: (3, 4), new: 3, count: 5, gone: vec![3] }));
        assert_eq!(made.ends, (p(100.0, 8.0), p(92.0, 16.0)));
        // any more is too much
        let corner_at = p(100.0, 16.0);
        assert_eq!(
            corner(&once, Cut::Round(8.5), (100.0, 12.0), (50.0, 16.0)),
            Err(Why::PastEnd { second: false, need: 8.5, room: 8.0, corner: corner_at })
        );
        // the whole short side at once, from the sharp corner
        let made = corner(&plate, Cut::Round(16.0), (50.0, 0.0), (100.0, 4.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 0.0, 0.0), (84.0, 0.0, QUARTER), (100.0, 16.0, 0.0), (0.0, 16.0, 0.0)]);
        assert_eq!(made.sides, Some(Sides { between: (1, 2), new: 2, count: 4, gone: vec![2] }));
    }

    #[test]
    fn a_corner_between_a_straight_side_and_an_arc_side_is_rounded() {
        // level from 0,136 to 102,136, then clockwise round 0,0 at radius 170 down to 170,0. An
        // arc of radius 85 about 68,51 touches the line at 68,136 and the arc side at 136,102.
        let bulge = crate::geom::through_bulge(p(102.0, 136.0), p(136.0, 102.0), p(170.0, 0.0)).unwrap();
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let outline = Entity::Polyline { verts: vec![v(0.0, 136.0, 0.0), v(102.0, 136.0, bulge), v(170.0, 0.0, 0.0)], closed: false };
        let made = corner(&outline, Cut::Round(85.0), (50.0, 136.0), (160.0, 57.0)).unwrap();
        // An arc side has no centre of its own: it is worked out from the bulge, which here
        // is no round number, so the touching points are right to a rounding and not to the bit.
        let near = |a: Point, b: Point| a.dist(b) < 1e-13;
        assert!(near(made.center.unwrap(), p(68.0, 51.0)) && near(made.ends.0, p(68.0, 136.0)) && near(made.ends.1, p(136.0, 102.0)), "{made:?}");
        assert_eq!(made.ends.0.y, 136.0, "on the level side exactly");
        let Entity::Polyline { verts, .. } = &made.kept[0].1 else { panic!() };
        assert_eq!(verts.iter().map(|v| v.p).collect::<Vec<_>>(), [p(0.0, 136.0), made.ends.0, made.ends.1, p(170.0, 0.0)]);
        let sides = made.kept[0].1.sides();
        // the new side is the arc, clockwise like the side it runs into, which keeps its circle
        let (Entity::Arc { center, radius, .. }, Entity::Arc { center: c, radius: r, .. }) = (&sides[1], &sides[2]) else { panic!() };
        assert!(center.dist(p(68.0, 51.0)) < 1e-12 && (radius - 85.0).abs() < 1e-12, "{center:?} {radius}");
        assert!(c.dist(p(0.0, 0.0)) < 1e-12 && (r - 170.0).abs() < 1e-12, "{c:?} {r}");
        assert!(verts[1].bulge < 0.0 && verts[2].bulge < 0.0 && verts[2].bulge > bulge);
        assert_eq!(made.sides, Some(Sides { between: (1, 2), new: 2, count: 3, gone: vec![] }));
        // chamfer wants both sides straight
        assert_eq!(corner(&outline, Cut::Bevel(5.0, 5.0), (50.0, 136.0), (160.0, 57.0)), Err(Why::NotStraight { second: true }));
    }

    #[test]
    fn a_chamfer_cuts_the_corner_off_with_a_line() {
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]);
        // the first distance is along the one pointed at first
        let made = chamfer(&d, 5.0, 3.0, (50.0, 0.0), (100.0, 30.0)).unwrap();
        assert_eq!(kept(&made), [line(0.0, 0.0, 95.0, 0.0), line(100.0, 3.0, 100.0, 60.0)]);
        assert_eq!((made.piece, made.center, made.own), (Some(line(95.0, 0.0, 100.0, 3.0)), None, true));
        let made = fit(&d, (1, p(100.0, 30.0)), (0, p(50.0, 0.0)), Cut::Bevel(5.0, 3.0)).unwrap();
        assert_eq!(made.kept, [(1, line(100.0, 5.0, 100.0, 60.0)), (0, line(0.0, 0.0, 97.0, 0.0))]);
        assert_eq!(made.piece, Some(line(100.0, 5.0, 97.0, 0.0)));
        // on a 3-4-5 slope, 5 along is 3 and 4; lines that stop short are carried on
        let d = drawing(vec![line(20.0, 0.0, 100.0, 0.0), line(30.0, 40.0, 60.0, 80.0)]);
        let made = chamfer(&d, 10.0, 5.0, (50.0, 0.0), (45.0, 60.0)).unwrap();
        assert_eq!(kept(&made), [line(10.0, 0.0, 100.0, 0.0), line(3.0, 4.0, 60.0, 80.0)]);
        // too far along the shorter line
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]);
        let at = p(100.0, 0.0);
        assert_eq!(chamfer(&d, 5.0, 60.0, (50.0, 0.0), (100.0, 30.0)), Err(Why::PastEnd { second: true, need: 60.0, room: 60.0, corner: at }));
        assert_eq!(chamfer(&d, 120.0, 5.0, (50.0, 0.0), (100.0, 30.0)), Err(Why::PastEnd { second: false, need: 120.0, room: 100.0, corner: at }));
        // arcs are not chamfered
        let d = drawing(vec![line(10.0, 37.0, 80.0, 37.0), arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0))]);
        assert_eq!(chamfer(&d, 5.0, 5.0, (60.0, 37.0), (14.0, 48.0)), Err(Why::NotStraight { second: true }));
        // a corner of a polyline, with the distances in the order its sides were pointed at
        let rectangle = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)], true);
        let made = corner(&rectangle, Cut::Bevel(5.0, 3.0), (100.0, 30.0), (50.0, 60.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 55.0, 0.0), (97.0, 60.0, 0.0), (0.0, 60.0, 0.0)]);
        assert_eq!((made.piece, made.own), (Some(line(100.0, 55.0, 97.0, 60.0)), false));
        let made = corner(&rectangle, Cut::Bevel(5.0, 3.0), (50.0, 60.0), (100.0, 30.0)).unwrap();
        assert_corners(&made.kept[0].1, &[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 57.0, 0.0), (95.0, 60.0, 0.0), (0.0, 60.0, 0.0)]);
        assert_eq!(made.ends, (p(95.0, 60.0), p(100.0, 57.0)));
    }

    #[test]
    fn a_chamfer_by_a_distance_and_an_angle_leaves_the_first_line_at_that_angle() {
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]);
        let slant = |first: f64, degrees: f64| fit(&d, (0, p(50.0, 0.0)), (1, p(100.0, 30.0)), Cut::Slant(first, degrees));
        // at 45 degrees in a right corner both distances are the same, exactly
        let made = slant(10.0, 45.0).unwrap();
        assert_eq!(kept(&made), [line(0.0, 0.0, 90.0, 0.0), line(100.0, 10.0, 100.0, 60.0)]);
        // at 30 degrees the cut rises 10 tan 30; at 60 degrees, 10 tan 60
        let made = slant(10.0, 30.0).unwrap();
        assert_eq!(made.ends.0, p(90.0, 0.0));
        assert_eq!(made.ends.1.x, 100.0);
        assert!((made.ends.1.y - 10.0 / 3f64.sqrt()).abs() < 1e-14, "{:?}", made.ends);
        let Some(Entity::Line { a, b }) = made.piece else { panic!() };
        assert!((a.angle_to(b) - 30.0).abs() < 1e-12);
        assert!((slant(10.0, 60.0).unwrap().ends.1.y - 10.0 * 3f64.sqrt()).abs() < 1e-14);
        // the angle is measured at the first line whichever that is
        let made = fit(&d, (1, p(100.0, 30.0)), (0, p(50.0, 0.0)), Cut::Slant(10.0, 30.0)).unwrap();
        assert_eq!(made.ends.0, p(100.0, 10.0));
        assert!((made.ends.1.x - (100.0 - 10.0 / 3f64.sqrt())).abs() < 1e-13 && made.ends.1.y == 0.0);
        // square to the first line the cut runs beside the second and never reaches it
        assert_eq!(slant(10.0, 90.0), Err(Why::Wide));
        assert_eq!(slant(10.0, 120.0), Err(Why::Wide));
        // too steep to reach the second line before its end
        assert!(matches!(slant(10.0, 85.0), Err(Why::PastEnd { second: true, room, .. }) if room == 60.0));
        // in a corner of 53 degrees (3-4-5) a cut at 90 degrees does reach: 10 along, 10 * 5/3 along the slope
        let d = drawing(vec![line(0.0, 0.0, 100.0, 0.0), line(0.0, 0.0, 60.0, 80.0)]);
        let made = fit(&d, (0, p(50.0, 0.0)), (1, p(30.0, 40.0)), Cut::Slant(12.0, 90.0)).unwrap();
        assert_eq!(made.ends.0, p(12.0, 0.0));
        assert!(made.ends.1.dist(p(12.0, 16.0)) < 1e-13, "{:?}", made.ends);
    }

    struct Dice(u64);

    impl Dice {
        /// The next number from 0 up to but not including 1.
        fn roll(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }

        fn below(&mut self, n: usize) -> usize {
            (self.roll() * n as f64) as usize
        }
    }

    /// A direction of length 65 with whole-number parts.
    fn whole_direction(dice: &mut Dice) -> (f64, f64) {
        let (x, y) = [(65.0, 0.0), (39.0, 52.0), (25.0, 60.0), (16.0, 63.0), (33.0, 56.0)][dice.below(5)];
        let (x, y) = if dice.below(2) == 0 { (x, y) } else { (y, x) };
        (if dice.below(2) == 0 { x } else { -x }, if dice.below(2) == 0 { y } else { -y })
    }

    #[test]
    fn a_refusal_names_what_was_pointed_at_and_says_why() {
        let said = |d: &Drawing, a: (usize, f64, f64), b: (usize, f64, f64), cut: Cut| {
            let (first, second) = ((a.0, p(a.1, a.2)), (b.0, p(b.1, b.2)));
            explain(&fit(d, first, second, cut).unwrap_err(), d, first, second, cut)
        };
        let d = drawing(vec![
            line(-50.0, 0.0, 50.0, 0.0),
            line(0.0, -50.0, 0.0, 50.0),
            line(60.0, 0.0, 90.0, 0.0),
            arc(0.0, 100.0, (50.0, 100.0), (0.0, 150.0)),
            arc(0.0, 100.0, (-50.0, 100.0), (0.0, 50.0)),
            arc(200.0, 100.0, (150.0, 100.0), (200.0, 50.0)),
            line(7.0, 7.0, 7.0, 7.0),
            plate(&[(100.0, -60.0), (200.0, -60.0), (200.0, 0.0), (100.0, 0.0)], true),
            line(0.0, -100.0, 80.0, -40.0),
            line(100.0, -100.0, 80.0, -40.0),
        ]);
        assert_eq!(
            said(&d, (0, 0.0, 0.0), (1, 0.0, 30.0), Cut::Round(5.0)),
            "That point is the corner itself, 0,0, and object 1 (line) runs on both ways from it: point at the piece of it to keep. Nothing changed."
        );
        assert_eq!(
            said(&d, (0, 30.0, 0.0), (1, 0.0, 0.0), Cut::Bevel(5.0, 5.0)),
            "That point is the corner itself, 0,0, and object 2 (line) runs on both ways from it: point at the piece of it to keep. Nothing changed."
        );
        assert_eq!(
            said(&d, (0, 30.0, 0.0), (2, 70.0, 0.0), Cut::Round(5.0)),
            "Objects 1 (line) and 3 (line) lie in one line, so there is no corner between them to round. Nothing changed."
        );
        assert_eq!(
            said(&d, (0, 30.0, 0.0), (2, 70.0, 0.0), Cut::Bevel(5.0, 5.0)),
            "Objects 1 (line) and 3 (line) lie in one line, so there is no corner between them to cut off. Nothing changed."
        );
        assert_eq!(
            said(&d, (3, 40.0, 130.0), (4, -40.0, 70.0), Cut::Round(5.0)),
            "Objects 4 (arc) and 5 (arc) lie on one circle, so there is no corner between them to round. Nothing changed."
        );
        assert_eq!(
            said(&d, (3, 40.0, 130.0), (5, 160.0, 70.0), Cut::Round(5.0)),
            "Objects 4 (arc) and 6 (arc) never meet, however far they are carried on, so there is no corner to round. Nothing changed."
        );
        assert_eq!(said(&d, (0, 30.0, 0.0), (6, 7.0, 7.0), Cut::Round(5.0)), "Object 7 (line) has no length, so it leads to no corner. Nothing changed.");
        assert_eq!(
            said(&d, (7, 150.0, -60.0), (7, 120.0, -60.0), Cut::Round(5.0)),
            "Both points are on side 1 of object 8 (polyline): point at the two sides either side of the corner. Nothing changed."
        );
        assert_eq!(
            said(&d, (7, 150.0, -60.0), (7, 200.0, -30.0), Cut::Round(0.0)),
            "Sides 1 and 2 of object 8 (polyline) already end in a sharp corner at 200,-60. Nothing changed."
        );
        assert_eq!(
            said(&d, (7, 200.0, -30.0), (7, 150.0, -60.0), Cut::Bevel(5.0, 120.0)),
            "Sides 2 and 1 of object 8 (polyline) cannot be chamfered by 5 and 120: the cut would reach side 1 120 from the corner at 200,-60, and it ends 100 from there. Nothing changed."
        );
        assert_eq!(
            said(&d, (8, 40.0, -70.0), (9, 90.0, -70.0), Cut::Round(0.0)),
            "Objects 9 (line) and 10 (line) already end in a sharp corner at 80,-40. Nothing changed."
        );
    }

    fn ends_of(e: &Entity) -> [Point; 2] {
        match e {
            Entity::Line { a, b } => [*a, *b],
            Entity::Arc { from, to, .. } => [*from, *to],
            other => panic!("{other:?} has no ends"),
        }
    }

    #[test]
    fn touching_points_at_whole_numbers_come_out_as_those_numbers() {
        // Made backwards from the answer: an arc about a whole-number centre, two points of it
        // in directions that are whole-number triangles, and through each a line square to
        // the radius there or a circle that touches there. Whatever corner of the two that
        // arc belongs in, asking for it has to give that centre and those points to the bit.
        let mut dice = Dice(5);
        let (mut found, mut kinds) = (0, [0; 3]);
        for _ in 0..30000 {
            let o = p((dice.below(2001) as f64) - 1000.0, (dice.below(2001) as f64) - 1000.0);
            let k = (1 + dice.below(4)) as f64;
            let radius = 65.0 * k;
            let (n1, n2) = (whole_direction(&mut dice), whole_direction(&mut dice));
            if n1 == n2 || (n1.0 == -n2.0 && n1.1 == -n2.1) {
                continue;
            }
            let mut through = |t: Point, n: (f64, f64)| {
                if dice.below(2) == 0 {
                    // a line through t square to n, some way either side of t
                    let step = |m: f64| p(t.x - n.1 * m, t.y + n.0 * m);
                    return Some(Entity::Line { a: step(-((1 + dice.below(6)) as f64)), b: step((1 + dice.below(6)) as f64) });
                }
                // a circle through t that the arc touches from outside, or from inside
                let size = (1 + dice.below(6)) as f64;
                let outside = dice.below(2) == 0 || 65.0 * size <= radius;
                let c = if outside { p(t.x + size * n.0, t.y + size * n.1) } else { p(t.x - size * n.0, t.y - size * n.1) };
                let (m1, m2) = (whole_direction(&mut dice), whole_direction(&mut dice));
                (m1 != m2).then(|| arc(c.x, c.y, (c.x + size * m1.0, c.y + size * m1.1), (c.x + size * m2.0, c.y + size * m2.1)))
            };
            let (t1, t2) = (p(o.x + k * n1.0, o.y + k * n1.1), p(o.x + k * n2.0, o.y + k * n2.1));
            let (Some(first), Some(second)) = (through(t1, n1), through(t2, n2)) else { continue };
            let d = drawing(vec![first.clone(), second.clone()]);
            // pointed at each end of each: at most one of the four corners holds this arc
            for a in ends_of(&first) {
                for b in ends_of(&second) {
                    let Ok(made) = fit(&d, (0, a), (1, b), Cut::Round(radius)) else { continue };
                    if made.center.is_some_and(|c| c.dist(o) < 1e-6) {
                        assert_eq!((made.center, made.ends), (Some(o), (t1, t2)), "{:?}", d.entities);
                        found += 1;
                        kinds[d.entities.iter().filter(|e| matches!(e, Entity::Arc { .. })).count()] += 1;
                    }
                }
            }
        }
        assert!(found > 20000 && kinds.iter().all(|n| *n > 1500), "{found} {kinds:?}");
    }

    /// The way a line or an arc is heading as it leaves its end `at`.
    fn leaving(e: &Entity, at: Point) -> Point {
        let (x, y) = match e {
            Entity::Line { a, b } => {
                let other = if *a == at { *b } else { *a };
                (other.x - at.x, other.y - at.y)
            }
            Entity::Arc { center, from, .. } => {
                let turn = if *from == at { 1.0 } else { -1.0 };
                (-(at.y - center.y) * turn, (at.x - center.x) * turn)
            }
            other => panic!("{other:?} has no ends"),
        };
        let length = x.hypot(y);
        p(x / length, y / length)
    }

    /// How far `at` is from the line or circle that `e` lies on.
    fn off(e: &Entity, at: Point) -> f64 {
        match e {
            Entity::Line { a, b } => ((b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x)).abs() / a.dist(*b),
            Entity::Arc { center, radius, .. } => (center.dist(at) - radius).abs(),
            other => panic!("{other:?}"),
        }
    }

    /// How well the place where an arc about `center` touches `e` from inside is known: an
    /// arc nearly as large as the one it is inside has its centre close to that one's, and
    /// the direction from one to the other, which says where they touch, is known the less.
    fn firm(e: &Entity, center: Option<Point>) -> f64 {
        match (e, center) {
            (Entity::Arc { center: c, radius, .. }, Some(o)) => (c.dist(o) / radius).min(1.0),
            _ => 1.0,
        }
    }

    #[test]
    fn whatever_is_made_touches_both_and_runs_on_smoothly_into_each() {
        let mut dice = Dice(23);
        let (mut rounded, mut sharp, mut bevelled, mut refused) = (0, 0, 0, 0);
        let mut worst = [0.0f64; 3];
        for round in 0..60000 {
            // sizes from hundredths to tens of thousands, up to a million from the origin
            let size = 10f64.powf(dice.roll() * 6.0 - 2.0);
            let away = if round % 3 == 0 { size * 10f64.powf(dice.roll() * 2.0) } else { 0.0 };
            let o = p((dice.roll() - 0.5) * away, (dice.roll() - 0.5) * away);
            let any = |dice: &mut Dice| -> Entity {
                let c = p(o.x + (dice.roll() - 0.5) * size, o.y + (dice.roll() - 0.5) * size);
                if dice.below(2) == 0 {
                    Entity::Line { a: c, b: p(o.x + (dice.roll() - 0.5) * size, o.y + (dice.roll() - 0.5) * size) }
                } else {
                    let start = dice.roll() * 360.0;
                    Entity::arc(c, size * (0.05 + 0.5 * dice.roll()), start, start + 20.0 + 300.0 * dice.roll())
                }
            };
            let was = [any(&mut dice), any(&mut dice)];
            let d = drawing(was.to_vec());
            let pick = |dice: &mut Dice| p(o.x + (dice.roll() - 0.5) * size, o.y + (dice.roll() - 0.5) * size);
            let (a, b) = (pick(&mut dice), pick(&mut dice));
            let scale = f64::EPSILON * (o.x.abs() + o.y.abs() + 2.0 * size);
            let straight = was.iter().all(|e| matches!(e, Entity::Line { .. }));
            let cuts = [
                Cut::Round(size * 0.2 * dice.roll()),
                Cut::Round(0.0),
                Cut::Bevel(size * 0.2 * dice.roll(), size * 0.2 * dice.roll()),
                Cut::Slant(size * 0.2 * dice.roll(), 5.0 + 170.0 * dice.roll()),
            ];
            for cut in cuts {
                let made = match fit(&d, (0, a), (1, b), cut) {
                    Ok(made) => made,
                    Err(why) => {
                        // the reason can be put into words for these very objects
                        assert!(explain(&why, &d, (0, a), (1, b), cut).ends_with(" Nothing changed."));
                        refused += 1;
                        continue;
                    }
                };
                assert!(straight || cut.round(), "a chamfer of {was:?}");
                let now = kept(&made);
                let touch = [made.ends.0, made.ends.1];
                let scale = scale + f64::EPSILON * (made.corner.x.abs() + made.corner.y.abs());
                for i in 0..2 {
                    // each object ends on its touching point, to the bit; its other end is as
                    // it was, to the bit; and it still lies on the line or circle it did
                    let (before, after) = (ends_of(&was[i]), ends_of(&now[i]));
                    let moved = (0..2).filter(|&k| before[k] != after[k]).count();
                    assert!(after.contains(&touch[i]) && moved <= 1, "{was:?} {a:?} {b:?} {cut:?}");
                    worst[0] = worst[0].max(off(&was[i], touch[i]) * firm(&was[i], made.center) / scale);
                    match (&was[i], &now[i]) {
                        (Entity::Arc { center, radius, .. }, Entity::Arc { center: c, radius: r, .. }) => assert_eq!((center, radius), (c, r)),
                        (Entity::Line { .. }, Entity::Line { .. }) => {}
                        other => panic!("{other:?}"),
                    }
                    // the corner is on both, carried on
                    worst[0] = worst[0].max(off(&was[i], made.corner) / scale);
                }
                // how sharply the two meet: the nearer to touching, the less well any of it is known
                let (u, v) = (leaving(&now[0], touch[0]), leaving(&now[1], touch[1]));
                match (cut, &made.piece) {
                    (_, None) => {
                        assert!(cut.sharp() && touch == [made.corner; 2]);
                        sharp += 1;
                    }
                    (Cut::Round(radius), Some(Entity::Arc { center, radius: r, start, end, from, to })) => {
                        rounded += 1;
                        assert_eq!((*r, Some(*center)), (radius, made.center));
                        assert!([*from, *to] == touch || [*to, *from] == touch);
                        assert!(sweep(*start, *end) <= 180.0 + 1e-6, "{was:?} {a:?} {b:?} {cut:?}");
                        let sine = (u.x * v.y - u.y * v.x).abs().max(1e-9);
                        for i in 0..2 {
                            let sine = sine * firm(&was[i], made.center);
                            // the arc is its radius from the centre at each touching point
                            worst[1] = worst[1].max((center.dist(touch[i]) - radius).abs() * sine / scale);
                            // and there the arc heads into the object: one runs on into the other
                            let turn = if *from == touch[i] { 1.0 } else { -1.0 };
                            let into = p(-(touch[i].y - center.y) * turn / radius, (touch[i].x - center.x) * turn / radius);
                            let out = leaving(&now[i], touch[i]);
                            let kink = (into.x * out.y - into.y * out.x).abs();
                            assert!(into.x * out.x + into.y * out.y < 0.0, "{was:?} {a:?} {b:?} {cut:?}");
                            // (a short piece of line has its direction from two ends close together)
                            let known = match &now[i] {
                                Entity::Line { a, b } => a.dist(*b).min(radius),
                                _ => radius,
                            };
                            worst[2] = worst[2].max(kink * sine * known / scale);
                        }
                    }
                    (Cut::Bevel(first, second), Some(Entity::Line { a: from, b: to })) => {
                        bevelled += 1;
                        assert_eq!([*from, *to], touch);
                        worst[1] = worst[1].max((made.corner.dist(*from) - first).abs().max((made.corner.dist(*to) - second).abs()) / scale);
                    }
                    (Cut::Slant(first, degrees), Some(Entity::Line { a: from, b: to })) => {
                        bevelled += 1;
                        assert_eq!([*from, *to], touch);
                        worst[1] = worst[1].max((made.corner.dist(*from) - first).abs() / scale);
                        // the cut leaves the first line at that angle to it
                        let along = p((to.x - from.x) / from.dist(*to), (to.y - from.y) / from.dist(*to));
                        let (sin, cos) = crate::geom::sin_cos_deg(degrees);
                        let apart = (-(u.x * along.x + u.y * along.y) - cos).abs().max(((u.x * along.y - u.y * along.x).abs() - sin).abs());
                        let [a, b] = ends_of(&now[0]);
                        worst[2] = worst[2].max(apart * from.dist(*to).min(a.dist(b)) / scale);
                    }
                    other => panic!("{other:?}"),
                }
            }
        }
        assert!(rounded > 20000 && sharp > 20000 && bevelled > 10000 && refused > 50000, "{rounded} {sharp} {bevelled} {refused}");
        // The touching points and the corner are on the lines and circles the objects lie on
        // within a few roundings of the largest number about; the arc is its radius from
        // each touching point, and heads into the object there, as nearly; a cut is as long
        // and at the angle asked for, as nearly.
        assert!(worst[0] <= 4.0 && worst[1] <= 16.0 && worst[2] <= 2.0, "{worst:?}");
    }

    /// The way side `i` of a polyline is heading at its start, or at its end.
    fn side_heading(verts: &[Vertex], i: usize, at_end: bool) -> Point {
        let (a, b) = (verts[i], verts[(i + 1) % verts.len()].p);
        let (x, y) = if a.bulge == 0.0 {
            (b.x - a.p.x, b.y - a.p.y)
        } else {
            let (center, ..) = bulge_arc(a.p, b, a.bulge);
            let (at, turn) = (if at_end { b } else { a.p }, a.bulge.signum());
            (-(at.y - center.y) * turn, (at.x - center.x) * turn)
        };
        p(x / x.hypot(y), y / x.hypot(y))
    }

    #[test]
    fn a_polyline_keeps_every_other_side_and_runs_smoothly_through_a_rounded_corner() {
        let mut dice = Dice(41);
        let (mut rounded, mut bevelled) = (0, 0);
        let mut worst = [0.0f64; 3];
        for _ in 0..40000 {
            let size = 10f64.powf(dice.roll() * 4.0 - 1.0);
            let count = 3 + dice.below(5);
            let verts: Vec<Vertex> = (0..count)
                .map(|_| {
                    let bulge = if dice.below(5) < 3 { 0.0 } else { (0.1 + dice.roll()) * if dice.below(2) == 0 { 1.0 } else { -1.0 } };
                    Vertex { p: p((dice.roll() - 0.5) * size, (dice.roll() - 0.5) * size), bulge }
                })
                .collect();
            let closed = dice.below(2) == 0;
            let outline = Entity::Polyline { verts: verts.clone(), closed };
            let sides = outline.sides();
            // a place on each of two sides that follow each other
            let into = dice.below(sides.len());
            let out = (into + 1) % sides.len();
            let on = |side: &Entity, dice: &mut Dice| match side {
                Entity::Line { a, b } => {
                    let t = 0.1 + 0.8 * dice.roll();
                    p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
                }
                Entity::Arc { center, radius, start, end, .. } => center.polar(*radius, start + sweep(*start, *end) * (0.1 + 0.8 * dice.roll())),
                other => panic!("{other:?}"),
            };
            let (a, b) = (on(&sides[into], &mut dice), on(&sides[out], &mut dice));
            if (!closed && out == 0) || sides_at(&outline, a, b) != (into, out) {
                continue;
            }
            let (first, second, flipped) = if dice.below(2) == 0 { (a, b, false) } else { (b, a, true) };
            let cut = if dice.below(3) > 0 { Cut::Round(size * 0.3 * dice.roll()) } else { Cut::Bevel(size * 0.2 * dice.roll(), size * 0.2 * dice.roll()) };
            let d = drawing(vec![outline.clone()]);
            let made = match fit(&d, (0, first), (0, second), cut) {
                Ok(made) => made,
                Err(why) => {
                    assert!(explain(&why, &d, (0, first), (0, second), cut).ends_with(" Nothing changed."));
                    continue;
                }
            };
            // the largest numbers about: the centre of an arc side may be far outside the outline
            let radii: f64 = [into, out].iter().filter_map(|&i| circle_of(&sides[i])).map(|(_, r)| r).sum();
            let scale = f64::EPSILON * (size + radii);
            let info = made.sides.as_ref().unwrap();
            let Entity::Polyline { verts: now, closed: still } = &made.kept[0].1 else { panic!() };
            let after = made.kept[0].1.sides();
            assert_eq!((*still, made.own, after.len(), now.len()), (closed, false, info.count, verts.len() + 1 - info.gone.len()));
            assert_eq!(info.between, if flipped { (out + 1, into + 1) } else { (into + 1, out + 1) });
            let (t_in, t_out) = if flipped { (made.ends.1, made.ends.0) } else { (made.ends.0, made.ends.1) };
            // the new side runs from one touching point to the other, and they are on the old sides
            let new = info.new - 1;
            assert_eq!((now[new].p, now[(new + 1) % now.len()].p), (t_in, t_out), "{verts:?} {a:?} {b:?} {cut:?}");
            assert_eq!(made.corner, verts[out].p);
            worst[0] = worst[0].max(sides[into].distance_to(t_in).max(sides[out].distance_to(t_out)) / scale);
            // every side but the two at the corner is there as it was, to the bit
            let untouched = |v: &Vertex, i: usize| i != into && i != out && now.iter().any(|n| n == v) || i == into || i == out;
            assert!(verts.iter().enumerate().all(|(i, v)| untouched(v, i)), "{verts:?} {now:?}");
            // an arc side at the corner is still on its circle
            for (old, at) in [(into, (new + now.len() - 1) % now.len()), (out, (new + 1) % now.len())] {
                if info.gone.contains(&(old + 1)) {
                    continue;
                }
                match (&sides[old], &after[at]) {
                    (Entity::Arc { center, radius, .. }, Entity::Arc { center: c, radius: r, from, to, .. }) => {
                        // (a side keeps its circle as two ends and a bulge, which say the less
                        // about it the shorter the side is beside its radius)
                        let said = (from.dist(*to) / radius).min(1.0).powi(2);
                        worst[1] = worst[1].max(center.dist(*c).max((radius - r).abs()) * said / (f64::EPSILON * (size + radius)));
                    }
                    (Entity::Line { .. }, Entity::Line { .. }) => {}
                    other => panic!("{other:?}"),
                }
            }
            let (u, v) = (side_heading(&verts, into, true), side_heading(&verts, out, false));
            let sine = (u.x * v.y - u.y * v.x).abs();
            match (cut, &after[new]) {
                (Cut::Round(radius), Entity::Arc { center, radius: r, start, end, .. }) => {
                    rounded += 1;
                    assert!((r - radius).abs() <= 1e-9 * radius.max(scale) / sine.min(1.0) && sweep(*start, *end) <= 180.0 + 1e-6, "{r} {radius}");
                    assert!(center.dist(made.center.unwrap()) <= 1e-9 * size / sine);
                    // where a side is left, the outline runs on into the arc and out of it without a kink
                    for (before, next, gone) in [((new + now.len() - 1) % now.len(), new, into), (new, (new + 1) % now.len(), out)] {
                        if info.gone.contains(&(gone + 1)) || (!closed && next == 0) {
                            continue;
                        }
                        let (arriving, leaving) = (side_heading(now, before, true), side_heading(now, next, false));
                        assert!(arriving.x * leaving.x + arriving.y * leaving.y > 0.0, "{verts:?} {a:?} {b:?} {cut:?}");
                        let short = after[before].length().min(after[next].length()).min(radius);
                        worst[2] = worst[2].max((arriving.x * leaving.y - arriving.y * leaving.x).abs() * sine * short / scale);
                    }
                }
                (Cut::Bevel(first, second), Entity::Line { .. }) => {
                    bevelled += 1;
                    assert_eq!((now[new].bulge, made.center), (0.0, None));
                    let (d_in, d_out) = if flipped { (second, first) } else { (first, second) };
                    let apart = (verts[out].p.dist(t_in) - d_in).abs().max((verts[out].p.dist(t_out) - d_out).abs());
                    assert!(apart <= 8.0 * scale, "{apart}");
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(rounded > 10000 && bevelled > 3000, "{rounded} {bevelled}");
        // The touching points are on the old sides, an arc side that was cut back is on the
        // circle it was on, and the outline has no kink where it meets the new arc: each
        // within some tens of roundings of the largest number about, over sizes from tenths
        // to thousands and corners from square to nearly flat.
        assert!(worst[0] <= 32.0 && worst[1] <= 32.0 && worst[2] <= 4.0, "{worst:?}");
    }
}
