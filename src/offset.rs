//! Offset: a copy of a line, an arc, a circle or a polyline a given
//! distance to one side of it, or through a given point.
//!
//! A line moves square to itself, a circle or an arc keeps its centre and
//! changes its radius, and a polyline does both side by side and is joined
//! up again where the moved sides, carried on, meet; where they no longer
//! meet, with an arc about the corner. A side that the joining leaves with
//! no length, or pointing backwards, has closed up: it is left out and its
//! neighbours are joined to each other. Sides go in the order they would
//! close up if the outline were moved over little by little.
//!
//! That is right while sides close up one by one. An outline can also
//! pinch shut or come apart into several, which it does not follow. So
//! what comes of it is checked before it is given back (`Run::finish`): no
//! part of the copy may be nearer the original than the distance asked
//! for, the copy may not cross itself, it has to be on the side asked for,
//! and nothing may be left over of a side that was left out. A copy that
//! fails is refused with the reason.
//!
//! Nothing here changes the drawing.

use crate::drawing::{Entity, Vertex};
use crate::geom::{Bounds, Point, angle_in_sweep, fmt_exact, fmt_num, fmt_point_exact, sweep};
use crate::intersect::{both_carried, extent, meet, meets_itself, squared};

/// How far the copy is to be from the object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// This far, which is more than nothing.
    By(f64),
    /// As far as the point that names the side is.
    Through,
}

/// The copy an offset makes.
#[derive(Debug, PartialEq)]
pub struct Made {
    pub shape: Entity,
    /// How far it is from the object.
    pub distance: f64,
    /// The sides of a polyline that closed up and are not in the copy,
    /// numbered from 1 as `list` numbers them.
    pub gone: Vec<usize>,
    /// How many corners of a polyline had to be rounded in the copy.
    pub rounded: usize,
}

/// Why an object cannot be offset as asked.
#[derive(Debug, PartialEq)]
pub enum Why {
    /// The object has no length to be beside.
    NoShape,
    /// The point that should name a side is on the object.
    OnObject(Point),
    /// The point a circle or an arc should go through is its centre.
    AtCenter(Point),
    /// A circle or an arc offset towards its centre by its radius or more.
    InwardTooFar { radius: f64, by: f64 },
    /// Every side of a polyline closes up at that distance.
    NothingLeft { by: f64 },
    /// The copy of a polyline would come nearer the original than the
    /// distance, at this place, or would cross itself or be on the wrong
    /// side.
    Folds { by: f64, near: Option<Point> },
}

impl Why {
    /// The message, for an object described by `what` (`Object 3 (circle)`).
    pub fn text(&self, what: &str) -> String {
        let by = |d: &f64| fmt_num(*d, 9);
        match self {
            Why::NoShape => format!("{what} has no length, so there is nothing to be beside. Nothing changed."),
            Why::OnObject(at) => format!(
                "{what} passes through that point, {}, so it names no side of it; give a point to one side. Nothing changed.",
                fmt_point_exact(*at)
            ),
            Why::AtCenter(at) => {
                format!("{what} has its center at that point, {}, and nothing round a center goes through it. Nothing changed.", fmt_point_exact(*at))
            }
            Why::InwardTooFar { radius, by: d } => format!(
                "{what} has a radius of {} and cannot be offset inward by {}: nothing would be left of it. Nothing changed.",
                fmt_exact(*radius),
                by(d)
            ),
            Why::NothingLeft { by: d } => {
                format!("{what} offset by {} to that side leaves nothing: every side of it has closed up by then. Nothing changed.", by(d))
            }
            Why::Folds { by: d, near: Some(at) } => format!(
                "{what} cannot be offset by {} to that side: near {} the copy would pass closer than that to another part of the outline, which pinches shut or doubles back there. Nothing changed.",
                by(d),
                fmt_point_exact(Point::new(tidy(at.x), tidy(at.y)))
            ),
            Why::Folds { by: d, near: None } => {
                format!("{what} cannot be offset by {} to that side: the copy would cross itself or come out inside out. Nothing changed.", by(d))
            }
        }
    }
}

/// A coordinate that only says whereabouts, to 6 decimals.
fn tidy(v: f64) -> f64 {
    fmt_num(v, 6).parse().unwrap_or(v)
}

/// The line from `a` to `b` moved `t` to its left, or to its right for a
/// negative `t`. A level or upright line keeps the coordinates it had along
/// itself and has one addition done to the other; with `pin`, a point the
/// moved line is to go through, that coordinate is the point's own.
pub(crate) fn beside(a: Point, b: Point, t: f64, pin: Option<Point>) -> (Point, Point) {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    if uy == 0.0 {
        let y = pin.map_or(a.y + t * ux.signum(), |p| p.y);
        return (Point::new(a.x, y), Point::new(b.x, y));
    }
    if ux == 0.0 {
        let x = pin.map_or(a.x - t * uy.signum(), |p| p.x);
        return (Point::new(x, a.y), Point::new(x, b.y));
    }
    // Multiplied before the one division: a 3-4-5 slope moved by 5 moves by 3 and 4.
    let length = ux.hypot(uy);
    let (dx, dy) = (-uy * t / length, ux * t / length);
    (Point::new(a.x + dx, a.y + dy), Point::new(b.x + dx, b.y + dy))
}

/// How far `p` is to the left of the endless line from `a` to `b`;
/// negative to its right.
fn left_of(a: Point, b: Point, p: Point) -> f64 {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    if uy == 0.0 {
        return (p.y - a.y) * ux.signum();
    }
    if ux == 0.0 {
        return (a.x - p.x) * uy.signum();
    }
    (ux * (p.y - a.y) - uy * (p.x - a.x)) / ux.hypot(uy)
}

/// `p`, a point of the circle of radius `from` about `center`, moved
/// straight out or in to the radius `to`.
fn at_radius(center: Point, p: Point, from: f64, to: f64) -> Point {
    Point::new(center.x + (p.x - center.x) * to / from, center.y + (p.y - center.y) * to / from)
}

/// The copy of `entity` on the side of it that `toward` is on: `how` far
/// from it, or through `toward`.
pub fn offset(entity: &Entity, how: Reach, toward: Point) -> Result<Made, Why> {
    // Nearer than this, a point is on the object: a few thousand roundings.
    let on = 1e-12 * (extent(entity) + toward.x.abs() + toward.y.abs());
    let plain = |shape: Entity, distance: f64| Ok(Made { shape, distance, gone: Vec::new(), rounded: 0 });
    match entity {
        Entity::Line { a, b } => {
            if a == b {
                return Err(Why::NoShape);
            }
            let off = left_of(*a, *b, toward);
            if off.abs() <= on {
                return Err(Why::OnObject(toward));
            }
            let (t, pin) = match how {
                Reach::By(d) => (d.copysign(off), None),
                Reach::Through => (off, Some(toward)),
            };
            let (a, b) = beside(*a, *b, t, pin);
            plain(Entity::Line { a, b }, t.abs())
        }
        Entity::Circle { center, radius } => {
            let to = radius_for(*center, *radius, how, toward, on)?;
            plain(Entity::Circle { center: *center, radius: to }, (to - radius).abs())
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            let wide = radius_for(*center, *radius, how, toward, on)?;
            let shape = Entity::Arc {
                center: *center,
                radius: wide,
                start: *start,
                end: *end,
                from: at_radius(*center, *from, *radius, wide),
                to: at_radius(*center, *to, *radius, wide),
            };
            plain(shape, (wide - radius).abs())
        }
        Entity::Polyline { verts, closed } => outline(entity, verts, *closed, how, toward, on),
        // A dimension, a text or a hatch is not an outline; the command says so before it asks here.
        Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => Err(Why::NoShape),
    }
}

/// The radius of the copy of a circle or an arc.
fn radius_for(center: Point, radius: f64, how: Reach, toward: Point, on: f64) -> Result<f64, Why> {
    let out = center.dist(toward);
    if (out - radius).abs() <= on {
        return Err(Why::OnObject(toward));
    }
    match how {
        Reach::Through if out <= on => Err(Why::AtCenter(toward)),
        Reach::Through => Ok(out),
        Reach::By(d) if out > radius => Ok(radius + d),
        Reach::By(d) if radius - d > on => Ok(radius - d),
        Reach::By(d) => Err(Why::InwardTooFar { radius, by: d }),
    }
}

/// One side of a polyline, as it is travelled from `a` to `b`.
#[derive(Clone, Debug)]
struct Side {
    /// Its number in the polyline, from 1.
    number: usize,
    a: Point,
    b: Point,
    /// `None` for a straight side.
    round: Option<Round>,
}

#[derive(Clone, Copy, Debug)]
struct Round {
    center: Point,
    radius: f64,
    bulge: f64,
}

impl Round {
    /// 1 where the side turns counterclockwise, its centre on its left.
    fn turn(&self) -> f64 {
        self.bulge.signum()
    }
}

/// A side moved over: its two ends, and the line or circle it lies on.
struct Moved {
    a: Point,
    b: Point,
    on: Entity,
}

impl Side {
    /// The side moved `t` to its left; `None` for an arc moved in to its
    /// centre or past it. `pin` is as for `beside`.
    fn moved(&self, t: f64, pin: Option<Point>) -> Option<Moved> {
        match &self.round {
            None => {
                let (a, b) = beside(self.a, self.b, t, pin);
                Some(Moved { a, b, on: Entity::Line { a, b } })
            }
            Some(round) => {
                let radius = round.radius - t * round.turn();
                if !(radius > 0.0) {
                    return None;
                }
                Some(Moved {
                    a: at_radius(round.center, self.a, round.radius, radius),
                    b: at_radius(round.center, self.b, round.radius, radius),
                    on: Entity::Circle { center: round.center, radius },
                })
            }
        }
    }

    /// How far `p` is to the left of the side carried on; negative to its
    /// right.
    fn left_of(&self, p: Point) -> f64 {
        let Some(round) = &self.round else { return left_of(self.a, self.b, p) };
        let radial = (round.radius - round.center.dist(p)) * round.turn();
        let (start, end) = if round.turn() > 0.0 { (self.a, self.b) } else { (self.b, self.a) };
        if angle_in_sweep(round.center.angle_to(p), round.center.angle_to(start), round.center.angle_to(end)) {
            return radial;
        }
        // Out past an end of the arc, its circle no longer says which side
        // is which: a point beyond the far side of the circle is outside
        // it, but on the side the centre is on. The way the arc is heading
        // at that end says.
        let at_start = p.dist(self.a) <= p.dist(self.b);
        let (tip, ahead) = (if at_start { self.a } else { self.b }, self.heading(at_start));
        let flat = left_of(tip, Point::new(tip.x + ahead.x, tip.y + ahead.y), p);
        if flat * radial >= 0.0 { radial } else { p.dist(tip).copysign(flat) }
    }

    /// How far `p` is from the side carried on: from the endless line, or
    /// from the whole circle.
    fn off(&self, p: Point) -> f64 {
        match &self.round {
            None => left_of(self.a, self.b, p).abs(),
            Some(round) => (round.radius - round.center.dist(p)).abs(),
        }
    }

    /// The way the side is heading where it starts, or where it ends.
    fn heading(&self, at_start: bool) -> Point {
        match &self.round {
            None => Point::new(self.b.x - self.a.x, self.b.y - self.a.y),
            Some(round) => {
                let tip = if at_start { self.a } else { self.b };
                Point::new(-(tip.y - round.center.y) * round.turn(), (tip.x - round.center.x) * round.turn())
            }
        }
    }

    fn length(&self) -> f64 {
        match &self.round {
            None => self.a.dist(self.b),
            Some(round) => 4.0 * round.bulge.abs().atan() * round.radius,
        }
    }
}

/// How two sides that follow each other are joined once they are moved over.
#[derive(Clone, Copy, Debug)]
enum Join {
    /// They meet at this point, carried on if need be.
    At(Point),
    /// They no longer meet: an arc about the corner they had, turning the
    /// way the outline turns there (1 for counterclockwise), goes from the
    /// end of one to the start of the other.
    Round { about: Point, turn: f64 },
}

impl Join {
    fn at(self) -> Option<Point> {
        match self {
            Join::At(p) => Some(p),
            Join::Round { .. } => None,
        }
    }
}

/// The bulge of the arc from `start` to `end` about `center`, turning
/// counterclockwise for a `turn` of 1 and clockwise for -1: the rise of the
/// arc over half its chord, from where the centre lies beside the chord,
/// with no angle taken.
fn bulge_about(start: Point, end: Point, center: Point, radius: f64, turn: f64) -> f64 {
    let (cx, cy) = (end.x - start.x, end.y - start.y);
    let chord = cx.hypot(cy);
    let left = (cx * (center.y - start.y) - cy * (center.x - start.x)) / chord;
    turn * (radius - left * turn) / (chord / 2.0)
}

/// An angle as a turn of less than half a circle either way.
fn half_turn(deg: f64) -> f64 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// The offset of one polyline to one side.
struct Run<'a> {
    closed: bool,
    /// How far to the left; negative for the right.
    t: f64,
    /// Nearer than this is the same place.
    tol: f64,
    /// The side, by its number, whose copy is to go through a point.
    pin: Option<(usize, Point)>,
    /// The sides of the polyline as it is, with the box round each.
    was: &'a [(Entity, Bounds)],
    all: &'a [Side],
    /// The polyline as it is.
    around: &'a Entity,
}

impl Run<'_> {
    /// `side` moved over to `reach` of the way.
    fn moved(&self, side: &Side, reach: f64) -> Option<Moved> {
        let pin = self.pin.filter(|(number, _)| *number == side.number && reach == 1.0).map(|(_, p)| p);
        side.moved(self.t * reach, pin)
    }

    /// How `first`, moved over, is joined to the side after it.
    fn join(&self, first: &Side, next: &Side, reach: f64) -> Option<Join> {
        let (m, n) = (self.moved(first, reach)?, self.moved(next, reach)?);
        // Sides that leave each other smoothly still do: the end of one is
        // the start of the next. A line's end has the fewer roundings in it.
        if m.b.dist(n.a) <= self.tol {
            return Some(Join::At(if first.round.is_some() && next.round.is_none() { n.a } else { m.b }));
        }
        if let (None, None) = (&first.round, &next.round) {
            return self.corner(first, next, reach).map(|p| Join::At(squared(p, &m.on, &n.on)));
        }
        let near = Point::new((m.b.x + n.a.x) / 2.0, (m.b.y + n.a.y) / 2.0);
        let met = both_carried(&m.on, &n.on)
            .into_iter()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
            .min_by(|p, q| p.dist(near).total_cmp(&q.dist(near)));
        if let Some(at) = met {
            return Some(Join::At(at));
        }
        // An arc drawn in from the corner and its neighbour drawn away from
        // it may no longer meet however far they are carried on. On the
        // outside of the turn the outline makes at that corner there is
        // then a gap between them, every point of which is the distance
        // from the corner itself: an arc about the corner closes it.
        let (u, v) = (first.heading(false), next.heading(true));
        let turn = u.x * v.y - u.y * v.x;
        let outside = turn * self.t < 0.0 && turn.abs() > 1e-9 * u.x.hypot(u.y) * v.x.hypot(v.y);
        (first.b == next.a && outside).then_some(Join::Round { about: first.b, turn: turn.signum() })
    }

    /// Where two straight sides meet once both are moved over, worked out
    /// from where they meet as they are: that corner, moved by the distance
    /// times a vector the two directions give. The moved lines are not
    /// used, so their roundings stay out of it, and a corner that should
    /// land on round numbers does.
    fn corner(&self, first: &Side, next: &Side, reach: f64) -> Option<Point> {
        let was = if first.b == next.a {
            first.b
        } else {
            let (one, other) = (Entity::Line { a: first.a, b: first.b }, Entity::Line { a: next.a, b: next.b });
            both_carried(&one, &other).into_iter().next()?
        };
        let (ux, uy) = (first.b.x - first.a.x, first.b.y - first.a.y);
        let (vx, vy) = (next.b.x - next.a.x, next.b.y - next.a.y);
        let (lu, lv) = (ux.hypot(uy), vx.hypot(vy));
        let cross = ux * vy - uy * vx;
        if !(cross.abs() > 1e-12 * lu * lv) {
            return None;
        }
        let t = self.t * reach;
        let corner = Point::new(was.x + t * (vx * lu - ux * lv) / cross, was.y + t * (vy * lu - uy * lv) / cross);
        (corner.x.is_finite() && corner.y.is_finite()).then_some(corner)
    }

    /// The two ends of side `i` once it is moved over and joined to its
    /// neighbours, or `None` if that leaves nothing of it: no join, no
    /// length, or its ends the wrong way round.
    fn span(&self, sides: &[Side], i: usize, reach: f64) -> Option<(Point, Point)> {
        self.span_of(sides, self.closed, i, reach)
    }

    /// As `span`, for sides that go round and join up again (`closed`) or
    /// that do not.
    fn span_of(&self, sides: &[Side], closed: bool, i: usize, reach: f64) -> Option<(Point, Point)> {
        let n = sides.len();
        let side = &sides[i];
        let own = self.moved(side, reach)?;
        let before = if i > 0 { Some(i - 1) } else if closed { Some(n - 1) } else { None };
        let after = if i + 1 < n { Some(i + 1) } else if closed { Some(0) } else { None };
        let start = match before.map(|k| self.join(&sides[k], side, reach)) {
            Some(join) => join?.at().unwrap_or(own.a),
            None => own.a,
        };
        let end = match after.map(|k| self.join(side, &sides[k], reach)) {
            Some(join) => join?.at().unwrap_or(own.b),
            None => own.b,
        };
        let length = match &side.round {
            None => {
                let (ux, uy) = (side.b.x - side.a.x, side.b.y - side.a.y);
                ((end.x - start.x) * ux + (end.y - start.y) * uy) / ux.hypot(uy)
            }
            Some(round) => {
                let Entity::Circle { radius, .. } = own.on else { return None };
                // How far each end has gone round from where the side's own
                // end is, the way the side is travelled.
                let gone = |to: Point, from: Point| half_turn((round.center.angle_to(to) - round.center.angle_to(from)) * round.turn());
                let turned = 4.0 * round.bulge.abs().atan().to_degrees() + gone(end, own.b) - gone(start, own.a);
                if turned >= 360.0 {
                    return None;
                }
                turned.to_radians() * radius
            }
        };
        (length > self.tol).then_some((start, end))
    }

    /// How far over, as a part of the whole way, side `i` closes up. It
    /// has these neighbours `since` that far over, and not before.
    fn closes_at(&self, sides: &[Side], i: usize, since: f64) -> f64 {
        if self.span(sides, i, since).is_none() {
            return since;
        }
        let (mut open, mut shut) = (since, 1.0);
        for _ in 0..50 {
            let middle = (open + shut) / 2.0;
            if self.span(sides, i, middle).is_some() { open = middle } else { shut = middle }
        }
        shut
    }

    /// The copy made of `sides`, with those that close up taken out one
    /// at a time, the one that closes up first going first: moving over
    /// little by little, that is the order they go in, and each one that
    /// goes changes what becomes of its neighbours.
    fn settle(&self, mut sides: Vec<Side>) -> Result<Made, Why> {
        let mut fates = vec![Fate::Unknown; sides.len()];
        let (mut gone, mut since) = (Vec::new(), 0.0);
        loop {
            let straight = sides.iter().all(|s| s.round.is_none());
            if sides.len() < if self.closed { 2 } else { 1 } || (self.closed && straight && sides.len() == 2) {
                return Err(Why::NothingLeft { by: self.t.abs() });
            }
            for i in 0..sides.len() {
                if fates[i] == Fate::Unknown {
                    fates[i] = if self.span(&sides, i, 1.0).is_some() { Fate::Stays } else { Fate::Shuts(self.closes_at(&sides, i, since)) };
                }
            }
            let shuts = |i: usize| match fates[i] {
                Fate::Shuts(at) => Some(at),
                _ => None,
            };
            let Some(first) = (0..sides.len()).filter_map(shuts).min_by(f64::total_cmp) else { return self.finish(&sides, gone) };
            let together = |i: usize| shuts(i).is_some_and(|at| at <= first + 1e-9);
            let Some(lowest) = (0..sides.len()).find(|&i| together(i)) else { return self.finish(&sides, gone) };
            // Sides next to each other that close up together: which goes
            // first decides what the others are joined to. The one to go is
            // the one that leaves most of its neighbours standing.
            let n = sides.len();
            let run: Vec<usize> = (lowest..n.min(lowest + 16)).take_while(|&i| together(i)).collect();
            let i = if run.len() > 1 && n >= 5 {
                run.iter().copied().min_by_key(|&i| self.shut_beside(&sides, i, first)).unwrap_or(lowest)
            } else {
                lowest
            };
            if sides[i].length() > self.tol {
                gone.push(sides[i].number);
            }
            since = first;
            take_out(&mut sides, &mut fates, i, self.closed, self.tol);
        }
    }

    /// How many of the sides either side of side `i` are closed up, `at`
    /// that part of the way over, once side `i` is taken out.
    fn shut_beside(&self, sides: &[Side], i: usize, at: f64) -> usize {
        let n = sides.len();
        let near: Vec<Side> = (0..5).map(|k| sides[(i + n + k - 2) % n].clone()).collect();
        let left = without(&near, 2, false, self.tol);
        (1..left.len() - 1).filter(|&k| self.span_of(&left, false, k, at).is_none()).count()
    }

    /// The polyline through `sides` moved over, none of which closes up,
    /// if it is a true copy: nowhere nearer the original than the distance,
    /// not crossing itself, on the side asked for, and with nothing left
    /// over of the sides in `gone`.
    fn finish(&self, sides: &[Side], mut gone: Vec<usize>) -> Result<Made, Why> {
        let by = self.t.abs();
        let folds = Why::Folds { by, near: None };
        let mut verts = Vec::with_capacity(sides.len() + 1);
        let (mut last, mut rounded) = (None, 0);
        for (i, side) in sides.iter().enumerate() {
            let (Some((start, end)), Some(own)) = (self.span(sides, i, 1.0), self.moved(side, 1.0)) else { return Err(folds) };
            let bulge = match (&side.round, &own.on) {
                // Between the ends it had, moved straight out or in, an arc turns as far as it did.
                (Some(round), _) if start.dist(own.a) <= self.tol && end.dist(own.b) <= self.tol => round.bulge,
                (Some(round), Entity::Circle { center, radius }) => bulge_about(start, end, *center, *radius, round.turn()),
                _ => 0.0,
            };
            verts.push(Vertex { p: start, bulge });
            last = Some(end);
            // A corner that has to be rounded: an arc side of its own, from
            // the end of this side to the start of the next.
            let after = if i + 1 < sides.len() { Some(i + 1) } else if self.closed { Some(0) } else { None };
            if let Some(Some(Join::Round { about, turn })) = after.map(|k| self.join(side, &sides[k], 1.0)) {
                let Some(next) = after.and_then(|k| self.moved(&sides[k], 1.0)) else { return Err(folds) };
                verts.push(Vertex { p: end, bulge: bulge_about(end, next.a, about, by, turn) });
                rounded += 1;
            }
        }
        if let (false, Some(end)) = (self.closed, last) {
            verts.push(Vertex { p: end, bulge: 0.0 });
        }
        let shape = Entity::Polyline { verts, closed: self.closed };
        for side in shape.sides() {
            let around = side.bounds();
            for (was, bounds) in self.was {
                if apart(&around, bounds) >= by {
                    continue;
                }
                let (space, at) = gap(&side, was, self.tol);
                if space < by - self.tol {
                    return Err(Why::Folds { by, near: Some(at) });
                }
            }
        }
        if meets_itself(&shape) {
            return Err(folds);
        }
        // A copy made inside a closed outline is inside it, and one made
        // outside goes round it. The two nowhere meet, so one point says.
        if self.closed {
            let fine = by / 4.0;
            if let (Some(ring), Some(copy)) = (ring(self.around, fine), ring(&shape, fine)) {
                let inward = (self.t > 0.0) == (twice_area(&ring) > 0.0);
                let held = if inward { inside(&ring, copy[0]) } else { inside(&copy, ring[0]) };
                if !held {
                    return Err(folds);
                }
            }
        }
        // A side left out has closed up: no part of it, moved over, is
        // still clear of every other side. If some part is, the outline
        // has come apart into more than this one copy.
        for &number in &gone {
            let side = &self.all[number - 1];
            let Some(moved) = side.moved(self.t, None) else { continue };
            let path = match (&side.round, &moved.on) {
                (Some(round), Entity::Circle { center, radius }) => {
                    let (from, to) = if round.turn() > 0.0 { (moved.a, moved.b) } else { (moved.b, moved.a) };
                    Entity::Arc { center: *center, radius: *radius, start: center.angle_to(from), end: center.angle_to(to), from, to }
                }
                _ => Entity::Line { a: moved.a, b: moved.b },
            };
            for at in spread(&path, 16) {
                let clear = self.was.iter().enumerate().filter(|(i, _)| i + 1 != number).all(|(_, (was, _))| was.distance_to(at) > by + 1e4 * self.tol);
                if clear {
                    return Err(Why::Folds { by, near: Some(at) });
                }
            }
        }
        gone.sort_unstable();
        Ok(Made { shape, distance: by, gone, rounded })
    }
}

/// What becomes of a side when the outline is moved all the way over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fate {
    /// Not worked out, or its neighbours have changed since it was.
    Unknown,
    Stays,
    /// It closes up this part of the way over.
    Shuts(f64),
}

/// Takes side `i` out of `sides`, as `without` does, and out of `fates`,
/// where the sides whose neighbours that changes are no longer known.
fn take_out(sides: &mut Vec<Side>, fates: &mut Vec<Fate>, i: usize, closed: bool, tol: f64) {
    let rest = without(sides, i, closed, tol);
    let n = rest.len() as i64;
    if rest.len() + 1 < sides.len() {
        // Two sides became one as well: rare enough to start afresh.
        *fates = vec![Fate::Unknown; rest.len()];
    } else {
        fates.remove(i);
        for k in (i as i64 - 2)..(i as i64 + 2) {
            if closed && n > 0 {
                fates[k.rem_euclid(n) as usize] = Fate::Unknown;
            } else if (0..n).contains(&k) {
                fates[k as usize] = Fate::Unknown;
            }
        }
    }
    *sides = rest;
}

/// `sides` with side `i` taken out. The two it was between become
/// neighbours; if they are straight and in one line, heading the same way,
/// they become one side.
fn without(sides: &[Side], i: usize, closed: bool, tol: f64) -> Vec<Side> {
    let mut rest: Vec<Side> = sides.to_vec();
    rest.remove(i);
    let n = rest.len();
    if n < 2 || (!closed && (i == 0 || i == n)) {
        return rest;
    }
    let (k, j) = ((i + n - 1) % n, i % n);
    let (first, next) = (&rest[k], &rest[j]);
    if k == j || first.round.is_some() || next.round.is_some() {
        return rest;
    }
    let (ux, uy) = (first.b.x - first.a.x, first.b.y - first.a.y);
    let (vx, vy) = (next.b.x - next.a.x, next.b.y - next.a.y);
    let in_line = left_of(first.a, first.b, next.a).abs() <= tol && left_of(first.a, first.b, next.b).abs() <= tol;
    let onward = ux * vx + uy * vy > 0.0 && ux * (next.b.x - first.a.x) + uy * (next.b.y - first.a.y) > 0.0;
    if in_line && onward {
        rest[k].b = rest[j].b;
        rest.remove(j);
    }
    rest
}

/// `n` points spread along a line or an arc, none of them at its ends.
fn spread(path: &Entity, n: usize) -> Vec<Point> {
    let part = |i: usize| (i as f64 + 0.5) / n as f64;
    match path {
        Entity::Line { a, b } => (0..n).map(|i| Point::new(a.x + (b.x - a.x) * part(i), a.y + (b.y - a.y) * part(i))).collect(),
        Entity::Arc { center, radius, start, end, .. } => (0..n).map(|i| center.polar(*radius, start + sweep(*start, *end) * part(i))).collect(),
        _ => Vec::new(),
    }
}

/// The corners of a many-sided polygon standing in for a closed polyline,
/// in the order it is travelled: each arc side in chords that leave it by
/// no more than `fine`. `None` if that would take too many.
fn ring(outline: &Entity, fine: f64) -> Option<Vec<Point>> {
    let Entity::Polyline { verts, .. } = outline else { return None };
    let mut ring = Vec::new();
    for (side, from) in outline.sides().iter().zip(verts) {
        ring.push(from.p);
        let Entity::Arc { center, radius, start, end, .. } = side else { continue };
        let turned = sweep(*start, *end).to_radians();
        // A chord across an angle `a` leaves its arc by r (1 - cos a/2).
        let chords = (turned / (2.0 * (1.0 - (fine / radius).min(1.0)).acos())).ceil();
        if !(chords <= 2000.0) {
            return None;
        }
        let chords = (chords as usize).max(2);
        let mut between: Vec<Point> = (1..chords).map(|i| center.polar(*radius, start + turned.to_degrees() * i as f64 / chords as f64)).collect();
        // An arc is kept counterclockwise; a negative bulge travels it the other way.
        if from.bulge < 0.0 {
            between.reverse();
        }
        ring.extend(between);
    }
    (ring.len() >= 3).then_some(ring)
}

/// Twice the area inside a polygon: more than nothing when its corners go
/// round counterclockwise.
fn twice_area(ring: &[Point]) -> f64 {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

/// Whether `p` is inside a polygon: a ray from it crosses the outline an
/// odd number of times.
fn inside(ring: &[Point], p: Point) -> bool {
    let crossed = |a: Point, b: Point| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
    (0..ring.len()).filter(|&i| crossed(ring[i], ring[(i + 1) % ring.len()])).count() % 2 == 1
}

/// How far apart two boxes are; nothing if they touch or overlap.
fn apart(a: &Bounds, b: &Bounds) -> f64 {
    let dx = (a.min.x - b.max.x).max(b.min.x - a.max.x).max(0.0);
    let dy = (a.min.y - b.max.y).max(b.min.y - a.max.y).max(0.0);
    dx.hypot(dy)
}

/// The point of a line or an arc nearest `p`.
pub(crate) fn nearest_on(shape: &Entity, p: Point) -> Point {
    match shape {
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let uu = ux * ux + uy * uy;
            if uu == 0.0 {
                return *a;
            }
            let along = (((p.x - a.x) * ux + (p.y - a.y) * uy) / uu).clamp(0.0, 1.0);
            Point::new(a.x + ux * along, a.y + uy * along)
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            if p != *center && angle_in_sweep(center.angle_to(p), *start, *end) {
                at_radius(*center, p, center.dist(p), *radius)
            } else if p.dist(*from) <= p.dist(*to) {
                *from
            } else {
                *to
            }
        }
        _ => p,
    }
}

/// The least distance between two shapes, each a line or an arc, and the
/// point of `a` where it is. It is one of: nothing, where they meet; an
/// end of one to the other; or along a line square to both.
fn gap(a: &Entity, b: &Entity, tol: f64) -> (f64, Point) {
    let ends = |shape: &Entity| match shape {
        Entity::Line { a, b } => [*a, *b],
        Entity::Arc { from, to, .. } => [*from, *to],
        _ => [Point::ORIGIN; 2],
    };
    let meeting = meet(a, b, tol);
    if !meeting.is_empty() {
        return (0.0, meeting.points.first().copied().unwrap_or(ends(a)[0]));
    }
    let mut least = (f64::INFINITY, ends(a)[0]);
    let mut offer = |space: f64, at: Point| {
        if space < least.0 {
            least = (space, at);
        }
    };
    for end in ends(a) {
        offer(b.distance_to(end), end);
    }
    for end in ends(b) {
        offer(a.distance_to(end), nearest_on(a, end));
    }
    // Square to both: the foot of a centre on a line and the point of the
    // circle towards it, or the points of two circles on the line through
    // their centres. Each counts only if it is on the shape itself.
    let on = |shape: &Entity, p: Point| shape.distance_to(p) <= tol;
    match (a, b) {
        (Entity::Line { .. }, Entity::Arc { center, radius, .. }) | (Entity::Arc { center, radius, .. }, Entity::Line { .. }) => {
            let (line, round) = if matches!(a, Entity::Line { .. }) { (a, b) } else { (b, a) };
            let Entity::Line { a: p, b: q } = line else { return least };
            let (ux, uy) = (q.x - p.x, q.y - p.y);
            let along = ((center.x - p.x) * ux + (center.y - p.y) * uy) / (ux * ux + uy * uy);
            let foot = Point::new(p.x + ux * along, p.y + uy * along);
            let out = center.dist(foot);
            if (0.0..=1.0).contains(&along) && out > 0.0 {
                let across = at_radius(*center, foot, out, *radius);
                if on(round, across) {
                    offer(foot.dist(across), if matches!(a, Entity::Line { .. }) { foot } else { across });
                }
            }
        }
        (Entity::Arc { center: c1, radius: r1, .. }, Entity::Arc { center: c2, radius: r2, .. }) => {
            let between = c1.dist(*c2);
            if between > 0.0 {
                let (ux, uy) = ((c2.x - c1.x) / between, (c2.y - c1.y) / between);
                for s in [-1.0, 1.0] {
                    for t in [-1.0, 1.0] {
                        let p = Point::new(c1.x + s * r1 * ux, c1.y + s * r1 * uy);
                        let q = Point::new(c2.x + t * r2 * ux, c2.y + t * r2 * uy);
                        if on(a, p) && on(b, q) {
                            offer(p.dist(q), p);
                        }
                    }
                }
            }
        }
        _ => {}
    }
    least
}

/// The copy of a polyline.
fn outline(entity: &Entity, verts: &[Vertex], closed: bool, how: Reach, toward: Point, on: f64) -> Result<Made, Why> {
    let shapes = entity.sides();
    let sides: Vec<Side> = shapes
        .iter()
        .enumerate()
        .map(|(i, shape)| {
            let (from, to) = (verts[i], verts[(i + 1) % verts.len()].p);
            let round = match shape {
                Entity::Arc { center, radius, .. } => Some(Round { center: *center, radius: *radius, bulge: from.bulge }),
                _ => None,
            };
            Side { number: i + 1, a: from.p, b: to, round }
        })
        .collect();
    if sides.iter().all(|s| s.a == s.b) {
        return Err(Why::NoShape);
    }
    // The side the point is nearest says which side of the outline it is on.
    let apart: Vec<f64> = shapes.iter().map(|s| s.distance_to(toward)).collect();
    let nearest = apart.iter().copied().fold(f64::INFINITY, f64::min);
    let near: Vec<usize> = (0..sides.len()).filter(|&i| sides[i].a != sides[i].b && apart[i] <= nearest + on).collect();
    let Some(&first) = near.first() else { return Err(Why::OnObject(toward)) };
    // Out past a corner two sides are as near as each other, and neither,
    // carried on, need have the point on its true side. Such a point is
    // always on the outside of the turn the outline makes there.
    let corner = near.iter().copied().find(|&i| {
        let next = if i + 1 < sides.len() { Some(i + 1) } else if closed { Some(0) } else { None };
        next.is_some_and(|j| j != i && near.contains(&j)) && sides[i].b.dist(toward) <= nearest + on
    });
    let turn = corner.map_or(0.0, |i| {
        let (u, v) = (sides[i].heading(false), sides[(i + 1) % sides.len()].heading(true));
        let cross = u.x * v.y - u.y * v.x;
        if cross.abs() > 1e-9 * u.x.hypot(u.y) * v.x.hypot(v.y) { cross } else { 0.0 }
    });
    let off = if turn != 0.0 { -nearest.copysign(turn) } else { sides[first].left_of(toward) };
    if nearest <= on || off.abs() <= on {
        return Err(Why::OnObject(toward));
    }
    let was: Vec<(Entity, Bounds)> = shapes.iter().map(|s| (s.clone(), s.bounds())).collect();
    let size = extent(entity);
    let attempt = |t: f64, pin: Option<(usize, Point)>| {
        let run = Run { closed, t, tol: 1e-10 * (size + t.abs()), pin, was: &was, all: &sides, around: entity };
        run.settle(sides.clone())
    };
    match how {
        Reach::By(d) => attempt(d.copysign(off), None),
        Reach::Through => {
            // As far over as the point is from one of the nearest sides
            // carried on, the furthest first: beyond a corner that is the
            // copy with the point on a side. Failing those, as far as the
            // point is from the outline.
            let mut far: Vec<(f64, Option<(usize, Point)>)> =
                near.iter().map(|&i| (sides[i].off(toward), Some((sides[i].number, toward)))).filter(|(d, _)| *d > on).collect();
            far.sort_by(|a, b| b.0.total_cmp(&a.0));
            far.push((nearest, None));
            let tried: Vec<Result<Made, Why>> = far.into_iter().map(|(d, pin)| attempt(d.copysign(off), pin)).collect();
            let through = |made: &Made| made.shape.distance_to(toward) <= 1e-9 * (size + made.distance);
            let best = tried.iter().position(|r| r.as_ref().is_ok_and(through)).or(tried.iter().position(|r| r.is_ok())).unwrap_or(0);
            tried.into_iter().nth(best).unwrap_or(Err(Why::OnObject(toward)))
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

    fn circle(x: f64, y: f64, radius: f64) -> Entity {
        Entity::Circle { center: p(x, y), radius }
    }

    /// A closed polyline with straight sides through these corners.
    fn plate(corners: &[(f64, f64)]) -> Entity {
        Entity::straight(corners.iter().map(|&(x, y)| p(x, y)).collect(), true)
    }

    /// The vertices of a polyline as (x, y, bulge).
    fn corners(e: &Entity) -> Vec<(f64, f64, f64)> {
        let Entity::Polyline { verts, .. } = e else { panic!("{e:?} is no polyline") };
        verts.iter().map(|v| (v.p.x, v.p.y, v.bulge)).collect()
    }

    fn by(e: &Entity, d: f64, x: f64, y: f64) -> Result<Made, Why> {
        offset(e, Reach::By(d), p(x, y))
    }

    fn through(e: &Entity, x: f64, y: f64) -> Result<Made, Why> {
        offset(e, Reach::Through, p(x, y))
    }

    /// The slot of examples/plate.cmd: 60 between centres, 16 wide, drawn counterclockwise.
    fn slot() -> Entity {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)], closed: true }
    }

    /// A 100 x 60 plate with its lower right corner cut off by a side 10 long: 8 along, 6 up.
    fn chamfered() -> Entity {
        plate(&[(0.0, 0.0), (92.0, 0.0), (100.0, 6.0), (100.0, 60.0), (0.0, 60.0)])
    }

    #[test]
    fn a_line_moves_square_to_itself_to_the_side_pointed_at() {
        // level and upright: one coordinate has the distance added, the rest are copied
        let level = line(0.1, 0.7, 24.3, 0.7);
        assert_eq!(by(&level, 5.0, 3.0, 9.0).unwrap().shape, line(0.1, 5.7, 24.3, 5.7));
        assert_eq!(by(&level, 5.0, 300.0, -0.1).unwrap().shape, line(0.1, -4.3, 24.3, -4.3));
        let upright = line(7.0, 30.0, 7.0, -30.0);
        assert_eq!(by(&upright, 2.5, 8.0, 0.0).unwrap().shape, line(9.5, 30.0, 9.5, -30.0));
        assert_eq!(by(&upright, 2.5, -8.0, 0.0).unwrap().shape, line(4.5, 30.0, 4.5, -30.0));
        // a 3-4-5 slope moved by 5 moves by 3 and 4, whichever way it was drawn
        let slope = line(0.0, 0.0, 40.0, 30.0);
        assert_eq!(by(&slope, 5.0, 0.0, 10.0).unwrap().shape, line(-3.0, 4.0, 37.0, 34.0));
        assert_eq!(by(&slope, 5.0, 10.0, 0.0).unwrap().shape, line(3.0, -4.0, 43.0, 26.0));
        assert_eq!(by(&line(40.0, 30.0, 0.0, 0.0), 5.0, 0.0, 10.0).unwrap().shape, line(37.0, 34.0, -3.0, 4.0));
        let made = by(&slope, 5.0, 0.0, 10.0).unwrap();
        assert_eq!((made.distance, made.gone), (5.0, vec![]));
        // a point past the end of the line is still to one side of it
        assert_eq!(by(&level, 1.0, 500.0, 0.8).unwrap().shape, line(0.1, 1.7, 24.3, 1.7));
        // a point on the line, or on it carried on, names no side; a line of no length has none
        assert_eq!(by(&level, 5.0, 12.0, 0.7), Err(Why::OnObject(p(12.0, 0.7))));
        assert_eq!(by(&slope, 5.0, 80.0, 60.0), Err(Why::OnObject(p(80.0, 60.0))));
        assert_eq!(by(&line(1.0, 1.0, 1.0, 1.0), 5.0, 3.0, 3.0), Err(Why::NoShape));
    }

    #[test]
    fn a_line_through_a_point_goes_through_it() {
        // level or upright, the coordinate is the point's own, awkward or not
        let made = through(&line(0.1, 0.7, 24.3, 0.7), 3.0, 0.1 + 0.2).unwrap();
        assert_eq!(made.shape, line(0.1, 0.1 + 0.2, 24.3, 0.1 + 0.2));
        assert!((made.distance - 0.4).abs() < 1e-15);
        assert_eq!(through(&line(7.0, 30.0, 7.0, -30.0), 1.0 / 3.0, 99.0).unwrap().shape, line(1.0 / 3.0, 30.0, 1.0 / 3.0, -30.0));
        // on a slope: -3,4 is 5 from the line through 0,0 and 40,30
        let made = through(&line(0.0, 0.0, 40.0, 30.0), -3.0, 4.0).unwrap();
        assert_eq!((made.shape, made.distance), (line(-3.0, 4.0, 37.0, 34.0), 5.0));
        // the line carried on is what goes through a point beyond its end
        assert_eq!(through(&line(0.0, 0.0, 40.0, 30.0), 77.0, 64.0).unwrap().shape, line(-3.0, 4.0, 37.0, 34.0));
        assert_eq!(through(&line(0.0, 0.0, 40.0, 30.0), 8.0, 6.0), Err(Why::OnObject(p(8.0, 6.0))));
    }

    #[test]
    fn a_circle_keeps_its_centre_and_grows_or_shrinks() {
        let c = circle(10.0, 20.0, 25.0);
        assert_eq!(by(&c, 5.0, 100.0, 20.0).unwrap().shape, circle(10.0, 20.0, 30.0));
        assert_eq!(by(&c, 5.0, 12.0, 21.0).unwrap().shape, circle(10.0, 20.0, 20.0));
        // the centre itself is inside
        assert_eq!(by(&c, 24.5, 10.0, 20.0).unwrap().shape, circle(10.0, 20.0, 0.5));
        // through a point: 3-4-5 from the centre
        let made = through(&c, 13.0, 24.0).unwrap();
        assert_eq!((made.shape, made.distance), (circle(10.0, 20.0, 5.0), 20.0));
        assert_eq!(through(&c, 10.0, 80.0).unwrap().shape, circle(10.0, 20.0, 60.0));
    }

    #[test]
    fn a_circle_or_an_arc_offset_inward_by_its_radius_or_more_is_refused() {
        let c = circle(10.0, 20.0, 5.0);
        assert_eq!(by(&c, 8.0, 11.0, 20.0), Err(Why::InwardTooFar { radius: 5.0, by: 8.0 }));
        assert_eq!(by(&c, 5.0, 11.0, 20.0), Err(Why::InwardTooFar { radius: 5.0, by: 5.0 }));
        assert_eq!(by(&c, 4.999, 11.0, 20.0).unwrap().shape, circle(10.0, 20.0, 5.0 - 4.999));
        // outward the same distance is no trouble
        assert_eq!(by(&c, 8.0, 20.0, 20.0).unwrap().shape, circle(10.0, 20.0, 13.0));
        let arc = Entity::arc(p(0.0, 0.0), 5.0, 0.0, 90.0);
        assert_eq!(by(&arc, 8.0, 1.0, 1.0), Err(Why::InwardTooFar { radius: 5.0, by: 8.0 }));
        assert_eq!(by(&arc, 8.0, 9.0, 9.0).unwrap().shape, Entity::arc(p(0.0, 0.0), 13.0, 0.0, 90.0));
        // a point on the circle names no side, and nothing goes through the centre
        assert_eq!(by(&c, 1.0, 15.0, 20.0), Err(Why::OnObject(p(15.0, 20.0))));
        assert_eq!(through(&c, 10.0, 25.0), Err(Why::OnObject(p(10.0, 25.0))));
        assert_eq!(through(&c, 10.0, 20.0), Err(Why::AtCenter(p(10.0, 20.0))));
        assert_eq!(
            Why::InwardTooFar { radius: 5.0, by: 8.0 }.text("Object 1 (circle)"),
            "Object 1 (circle) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed."
        );
    }

    #[test]
    fn an_arc_keeps_its_angles_and_its_ends_move_straight_out_or_in() {
        // from 30,40 round to -40,30 about 0,0: stored ends, as a trim leaves them
        let o = p(0.0, 0.0);
        let arc = Entity::Arc { center: o, radius: 50.0, start: o.angle_to(p(30.0, 40.0)), end: o.angle_to(p(-40.0, 30.0)), from: p(30.0, 40.0), to: p(-40.0, 30.0) };
        let Entity::Arc { center, radius, start, end, from, to } = by(&arc, 10.0, 0.0, 70.0).unwrap().shape else { panic!() };
        assert_eq!((center, radius, from, to), (o, 60.0, p(36.0, 48.0), p(-48.0, 36.0)));
        assert_eq!((start, end), (o.angle_to(p(30.0, 40.0)), o.angle_to(p(-40.0, 30.0))));
        let Entity::Arc { radius, from, to, .. } = by(&arc, 25.0, 0.0, 10.0).unwrap().shape else { panic!() };
        assert_eq!((radius, from, to), (25.0, p(15.0, 20.0), p(-20.0, 15.0)));
        // the side is told by the arc's circle, also off the end of the arc
        let Entity::Arc { radius, .. } = by(&arc, 10.0, 0.0, -10.0).unwrap().shape else { panic!() };
        assert_eq!(radius, 40.0);
        // through a point
        let Entity::Arc { radius, from, .. } = through(&arc, 0.0, 100.0).unwrap().shape else { panic!() };
        assert_eq!((radius, from), (100.0, p(60.0, 80.0)));
    }

    #[test]
    fn a_rectangle_is_offset_to_a_rectangle_whichever_way_round_it_was_drawn() {
        let ccw = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]);
        let cw = plate(&[(0.0, 0.0), (0.0, 60.0), (100.0, 60.0), (100.0, 0.0)]);
        let made = by(&ccw, 5.0, 50.0, 30.0).unwrap();
        assert_eq!(made.shape, plate(&[(5.0, 5.0), (95.0, 5.0), (95.0, 55.0), (5.0, 55.0)]));
        assert_eq!((made.distance, made.gone), (5.0, vec![]));
        assert_eq!(by(&cw, 5.0, 50.0, 30.0).unwrap().shape, plate(&[(5.0, 5.0), (5.0, 55.0), (95.0, 55.0), (95.0, 5.0)]));
        // outward the corners stay sharp, and the side is told from a point near any side
        let out = plate(&[(-7.5, -7.5), (107.5, -7.5), (107.5, 67.5), (-7.5, 67.5)]);
        assert_eq!(by(&ccw, 7.5, 50.0, -1.0).unwrap().shape, out);
        assert_eq!(by(&ccw, 7.5, 101.0, 30.0).unwrap().shape, out);
        // also from out past a corner, where two sides are equally near
        assert_eq!(by(&ccw, 7.5, 104.0, -2.0).unwrap().shape, out);
        assert_eq!(by(&cw, 7.5, -3.0, 66.0).unwrap().shape, plate(&[(-7.5, -7.5), (-7.5, 67.5), (107.5, 67.5), (107.5, -7.5)]));
        // a point on the outline, or on a corner, names no side
        assert_eq!(by(&ccw, 5.0, 50.0, 0.0), Err(Why::OnObject(p(50.0, 0.0))));
        assert_eq!(by(&ccw, 5.0, 100.0, 60.0), Err(Why::OnObject(p(100.0, 60.0))));
        // awkward numbers: every corner is one addition to each coordinate
        let odd = plate(&[(0.1, 0.7), (24.3, 0.7), (24.3, 9.9), (0.1, 9.9)]);
        assert_eq!(by(&odd, 0.3, 1.0, 1.0).unwrap().shape, plate(&[(0.1 + 0.3, 0.7 + 0.3), (24.3 - 0.3, 0.7 + 0.3), (24.3 - 0.3, 9.9 - 0.3), (0.1 + 0.3, 9.9 - 0.3)]));
    }

    #[test]
    fn a_plate_offset_inward_until_all_of_it_closes_up_leaves_nothing() {
        let ccw = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]);
        assert_eq!(corners(&by(&ccw, 29.0, 50.0, 30.0).unwrap().shape), [(29.0, 29.0, 0.0), (71.0, 29.0, 0.0), (71.0, 31.0, 0.0), (29.0, 31.0, 0.0)]);
        // 60 across: at 30 the long sides meet, and beyond that they have passed each other
        for d in [30.0, 31.0, 50.0, 500.0] {
            assert_eq!(by(&ccw, d, 50.0, 30.0), Err(Why::NothingLeft { by: d }), "{d}");
        }
        assert_eq!(
            Why::NothingLeft { by: 31.0 }.text("Object 1 (polyline)"),
            "Object 1 (polyline) offset by 31 to that side leaves nothing: every side of it has closed up by then. Nothing changed."
        );
    }

    #[test]
    fn arc_sides_keep_their_centres_and_stay_joined_to_their_neighbours() {
        // the slot grows to one of radius 10 and shrinks to one of radius 5, each still two
        // half circles (bulge exactly 1) that leave the straight sides smoothly
        let out = by(&slot(), 2.0, 120.0, 0.0).unwrap();
        assert_eq!(corners(&out.shape), [(90.0, 15.0, 0.0), (150.0, 15.0, 1.0), (150.0, 35.0, 0.0), (90.0, 35.0, 1.0)]);
        let inside = by(&slot(), 3.0, 120.0, 25.0).unwrap();
        assert_eq!(corners(&inside.shape), [(90.0, 20.0, 0.0), (150.0, 20.0, 1.0), (150.0, 30.0, 0.0), (90.0, 30.0, 1.0)]);
        assert!(out.gone.is_empty() && inside.gone.is_empty());
        // the side is told from a point beside a round end as well: inside, then outside
        assert_eq!(by(&slot(), 3.0, 155.0, 25.0).unwrap().shape, inside.shape);
        assert_eq!(by(&slot(), 2.0, 160.0, 25.0).unwrap().shape, out.shape);
        // drawn the other way round, with bulges of -1
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let other = Entity::Polyline { verts: vec![v(90.0, 33.0, 0.0), v(150.0, 33.0, -1.0), v(150.0, 17.0, 0.0), v(90.0, 17.0, -1.0)], closed: true };
        assert_eq!(corners(&by(&other, 2.0, 120.0, 0.0).unwrap().shape), [(90.0, 35.0, 0.0), (150.0, 35.0, -1.0), (150.0, 15.0, 0.0), (90.0, 15.0, -1.0)]);
        // 16 wide: at 8 it has closed up
        assert_eq!(by(&slot(), 8.0, 120.0, 25.0), Err(Why::NothingLeft { by: 8.0 }));
        assert_eq!(by(&slot(), 9.0, 120.0, 25.0), Err(Why::NothingLeft { by: 9.0 }));
    }

    #[test]
    fn an_arc_side_that_is_not_smooth_with_its_neighbours_is_joined_where_they_cross() {
        // a D: the upper half of a circle of radius 50 about 0,0 and the chord back along y = 0
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let d = Entity::Polyline { verts: vec![v(50.0, 0.0, 1.0), v(-50.0, 0.0, 0.0)], closed: true };
        // inward by 10: a circle of radius 40 and the line y = 10 cross where x*x = 1600 - 100
        let made = by(&d, 10.0, 0.0, 20.0).unwrap();
        let x = 1500f64.sqrt();
        let got = corners(&made.shape);
        assert_eq!(got.len(), 2);
        assert!((got[0].0 - x).abs() < 1e-12 && got[0].1 == 10.0 && (got[1].0 + x).abs() < 1e-12 && got[1].1 == 10.0, "{got:?}");
        // the arc now turns less than half way round: its bulge is the rise 30 over half the chord
        assert!((got[0].2 - 30.0 / x).abs() < 1e-12 && got[1].2 == 0.0, "{got:?}");
        // outward by 10: radius 60 and y = -10, and more than half way round
        let got = corners(&by(&d, 10.0, 0.0, 70.0).unwrap().shape);
        let x = 3500f64.sqrt();
        assert!((got[0].0 - x).abs() < 1e-12 && got[0].1 == -10.0 && (got[0].2 - 70.0 / x).abs() < 1e-12, "{got:?}");
        // every point of the copy inside is 10 from the D; outside, where the corners are
        // carried on to a point, 10 or more
        for (inward, y) in [(true, 20.0), (false, 70.0)] {
            let made = by(&d, 10.0, 0.0, y).unwrap();
            for on in made.shape.sides().iter().flat_map(|side| along(side, 20)) {
                let apart = d.distance_to(on);
                assert!(apart > 10.0 - 1e-9 && (apart < 10.0 + 1e-9 || !inward), "{on:?} {apart}");
            }
        }
        // 50 high: at 25 the arc and the chord close up together
        assert_eq!(by(&d, 25.0, 0.0, 20.0), Err(Why::NothingLeft { by: 25.0 }));
        assert_eq!(by(&d, 40.0, 0.0, 20.0), Err(Why::NothingLeft { by: 40.0 }));
    }

    #[test]
    fn a_short_side_that_closes_up_is_left_out_and_its_neighbours_are_joined() {
        // the cut-off corner is 10 long and closes up at 12
        let made = by(&chamfered(), 6.0, 50.0, 30.0).unwrap();
        assert_eq!(made.shape, plate(&[(6.0, 6.0), (90.0, 6.0), (94.0, 9.0), (94.0, 54.0), (6.0, 54.0)]));
        assert!(made.gone.is_empty());
        let made = by(&chamfered(), 9.0, 50.0, 30.0).unwrap();
        assert_eq!(made.shape, plate(&[(9.0, 9.0), (89.0, 9.0), (91.0, 10.5), (91.0, 51.0), (9.0, 51.0)]));
        // at 12 exactly and beyond, the copy is a rectangle and side 2 is reported gone
        for d in [12.0, 15.0, 29.0] {
            let made = by(&chamfered(), d, 50.0, 30.0).unwrap();
            assert_eq!(made.shape, plate(&[(d, d), (100.0 - d, d), (100.0 - d, 60.0 - d), (d, 60.0 - d)]), "{d}");
            assert_eq!(made.gone, [2], "{d}");
        }
        // outward nothing closes up: the short side gets longer
        let made = by(&chamfered(), 6.0, 50.0, -30.0).unwrap();
        assert_eq!(made.shape, plate(&[(-6.0, -6.0), (94.0, -6.0), (106.0, 3.0), (106.0, 66.0), (-6.0, 66.0)]));
        // and far enough inward everything closes up
        assert_eq!(by(&chamfered(), 30.0, 50.0, 30.0), Err(Why::NothingLeft { by: 30.0 }));
    }

    #[test]
    fn a_rounded_corner_offset_inward_past_its_radius_becomes_a_sharp_one() {
        // a 100 x 60 plate with its upper right corner rounded to a radius of 5
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let quarter = 2f64.sqrt() - 1.0;
        let rounded =
            Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(100.0, 0.0, 0.0), v(100.0, 55.0, quarter), v(95.0, 60.0, 0.0), v(0.0, 60.0, 0.0)], closed: true };
        // by 2 the corner is a quarter circle of radius 3 about the same centre
        let made = by(&rounded, 2.0, 50.0, 30.0).unwrap();
        assert_eq!(corners(&made.shape), [(2.0, 2.0, 0.0), (98.0, 2.0, 0.0), (98.0, 55.0, quarter), (95.0, 58.0, 0.0), (2.0, 58.0, 0.0)]);
        // by 5 and by 8 it is gone, and the sides either side of it meet in a corner
        for d in [5.0, 8.0] {
            let made = by(&rounded, d, 50.0, 30.0).unwrap();
            assert_eq!(made.shape, plate(&[(d, d), (100.0 - d, d), (100.0 - d, 60.0 - d), (d, 60.0 - d)]), "{d}");
            assert_eq!(made.gone, [3]);
        }
        // outward it grows
        let made = by(&rounded, 5.0, 50.0, 90.0).unwrap();
        assert_eq!(corners(&made.shape), [(-5.0, -5.0, 0.0), (105.0, -5.0, 0.0), (105.0, 55.0, quarter), (95.0, 65.0, 0.0), (-5.0, 65.0, 0.0)]);
    }

    #[test]
    fn a_corner_whose_sides_no_longer_meet_is_rounded() {
        // a 100 x 60 plate with a half circle of radius 10 bitten out of its lower side
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let bitten = Entity::Polyline {
            verts: vec![v(0.0, 0.0, 0.0), v(40.0, 0.0, -1.0), v(60.0, 0.0, 0.0), v(100.0, 0.0, 0.0), v(100.0, 60.0, 0.0), v(0.0, 60.0, 0.0)],
            closed: true,
        };
        // outward by 4 the bite has a radius of 6, and the line 4 below still crosses its circle
        let made = by(&bitten, 4.0, 50.0, -30.0).unwrap();
        let got = corners(&made.shape);
        let x = 20f64.sqrt();
        assert_eq!((got.len(), made.rounded), (6, 0));
        assert!((got[1].0 - (50.0 - x)).abs() < 1e-12 && got[1].1 == -4.0 && (got[2].0 - (50.0 + x)).abs() < 1e-12 && got[2].1 == -4.0, "{got:?}");
        // by 6 its radius is 4 and the line 6 below misses it: each corner of the bite becomes
        // a quarter circle of radius 6 about where the corner was
        let made = by(&bitten, 6.0, 50.0, -30.0).unwrap();
        let quarter = 2f64.sqrt() - 1.0;
        let got = corners(&made.shape);
        let want = [
            (-6.0, -6.0, 0.0),
            (40.0, -6.0, quarter),
            (46.0, 0.0, -1.0),
            (54.0, 0.0, quarter),
            (60.0, -6.0, 0.0),
            (106.0, -6.0, 0.0),
            (106.0, 66.0, 0.0),
            (-6.0, 66.0, 0.0),
        ];
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert!(g.0 == w.0 && g.1 == w.1 && (g.2 - w.2).abs() < 1e-15, "{got:?}");
        }
        assert_eq!((made.rounded, made.gone.len()), (2, 0));
        // every point of that copy is 6 from the plate
        for on in made.shape.sides().iter().flat_map(|side| along(side, 20)) {
            let apart = bitten.distance_to(on);
            assert!(apart > 6.0 - 1e-9 && (apart < 6.0 + 1e-9 || on.x < 0.0 || on.x > 100.0 || on.y > 60.0), "{on:?} {apart}");
        }
        // by 10 and more the bite has closed up, and the lower side is one straight side
        for d in [10.0, 12.0] {
            let made = by(&bitten, d, 50.0, -30.0).unwrap();
            assert_eq!(made.shape, plate(&[(-d, -d), (100.0 + d, -d), (100.0 + d, 60.0 + d), (-d, 60.0 + d)]), "{d}");
            assert_eq!((made.gone, made.rounded), (vec![2], 0));
        }
        // inward the bite grows and stays sharp
        let made = by(&bitten, 5.0, 50.0, 30.0).unwrap();
        assert_eq!((corners(&made.shape).len(), made.rounded), (6, 0));
    }

    #[test]
    fn a_tab_narrower_than_twice_the_distance_closes_up_whole() {
        // a 100 x 60 plate with a tab 4 wide and 10 high on its top edge
        let tab = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (60.0, 60.0), (60.0, 70.0), (56.0, 70.0), (56.0, 60.0), (0.0, 60.0)]);
        let made = by(&tab, 1.0, 50.0, 30.0).unwrap();
        assert_eq!(
            made.shape,
            plate(&[(1.0, 1.0), (99.0, 1.0), (99.0, 59.0), (59.0, 59.0), (59.0, 69.0), (57.0, 69.0), (57.0, 59.0), (1.0, 59.0)])
        );
        // at 3 the tab is gone, and the top edge either side of it is one side again
        let made = by(&tab, 3.0, 50.0, 30.0).unwrap();
        assert_eq!(made.shape, plate(&[(3.0, 3.0), (97.0, 3.0), (97.0, 57.0), (3.0, 57.0)]));
        assert_eq!(made.gone, [4, 5, 6]);
        // a tab at a step: its walls are 8 and 10 long, and 2 of the longer one is left as the step
        let step = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 62.0), (60.0, 62.0), (60.0, 70.0), (56.0, 70.0), (56.0, 60.0), (0.0, 60.0)]);
        let made = by(&step, 3.0, 50.0, 30.0).unwrap();
        assert_eq!(made.shape, plate(&[(3.0, 3.0), (97.0, 3.0), (97.0, 59.0), (59.0, 59.0), (59.0, 57.0), (3.0, 57.0)]));
        assert_eq!(made.gone, [4, 5]);
    }

    #[test]
    fn an_outline_that_would_pinch_shut_is_refused() {
        // two rooms 40 square joined by a passage 4 wide and 20 long
        let rooms = plate(&[
            (0.0, 0.0),
            (40.0, 0.0),
            (40.0, 18.0),
            (60.0, 18.0),
            (60.0, 0.0),
            (100.0, 0.0),
            (100.0, 40.0),
            (60.0, 40.0),
            (60.0, 22.0),
            (40.0, 22.0),
            (40.0, 40.0),
            (0.0, 40.0),
        ]);
        // by 1 the passage is 2 wide
        let made = by(&rooms, 1.0, 20.0, 20.0).unwrap();
        assert_eq!(corners(&made.shape)[2..4], [(39.0, 19.0, 0.0), (61.0, 19.0, 0.0)]);
        // by 3 it would have closed, leaving two rooms: that is not one outline
        let Err(Why::Folds { by: d, near: Some(near) }) = by(&rooms, 3.0, 20.0, 20.0) else { panic!() };
        assert_eq!(d, 3.0);
        assert!((37.0..=63.0).contains(&near.x) && (15.0..=25.0).contains(&near.y), "{near:?}");
        // outward is no trouble
        assert_eq!(corners(&by(&rooms, 3.0, 20.0, -20.0).unwrap().shape).len(), 12);
        let text = Why::Folds { by: 3.0, near: Some(p(43.0, 21.000000000000004)) }.text("Object 1 (polyline)");
        assert_eq!(
            text,
            "Object 1 (polyline) cannot be offset by 3 to that side: near 43,21 the copy would pass closer than that to another part of the outline, which pinches shut or doubles back there. Nothing changed."
        );
    }

    #[test]
    fn an_open_polyline_is_offset_to_either_side_with_its_ends_square() {
        // along, up, and round a half circle back down
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let hook = Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(40.0, 0.0, 0.0), v(40.0, 30.0, 1.0), v(20.0, 30.0, 0.0), v(20.0, 20.0, 0.0)], closed: false };
        let inside = by(&hook, 2.0, 30.0, 10.0).unwrap();
        assert_eq!(corners(&inside.shape), [(0.0, 2.0, 0.0), (38.0, 2.0, 0.0), (38.0, 30.0, 1.0), (22.0, 30.0, 0.0), (22.0, 20.0, 0.0)]);
        let outside = by(&hook, 2.0, 30.0, -10.0).unwrap();
        assert_eq!(corners(&outside.shape), [(0.0, -2.0, 0.0), (42.0, -2.0, 0.0), (42.0, 30.0, 1.0), (18.0, 30.0, 0.0), (18.0, 20.0, 0.0)]);
        // an end side that closes up would leave the copy starting too near where it was: refused
        let short = Entity::straight(vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 10.0)], false);
        assert!(matches!(by(&short, 3.0, 0.0, 5.0), Err(Why::Folds { .. })), "{:?}", by(&short, 3.0, 0.0, 5.0));
        assert_eq!(by(&short, 3.0, 5.0, 5.0).unwrap().shape, Entity::straight(vec![p(0.0, -3.0), p(4.0, -3.0), p(4.0, 10.0)], false));
        // one point, or the same point twice, is no outline
        assert_eq!(by(&Entity::straight(vec![p(1.0, 1.0)], false), 1.0, 0.0, 0.0), Err(Why::NoShape));
        assert_eq!(by(&Entity::straight(vec![p(1.0, 1.0), p(1.0, 1.0)], true), 1.0, 0.0, 0.0), Err(Why::NoShape));
    }

    #[test]
    fn a_polyline_through_a_point_goes_through_it() {
        let ccw = plate(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]);
        // beside a side: as far as the point is from that side
        let made = through(&ccw, 40.0, 0.1 + 0.2).unwrap();
        let low = 0.1 + 0.2;
        assert_eq!(made.shape, plate(&[(low, low), (100.0 - low, low), (100.0 - low, 60.0 - low), (low, 60.0 - low)]));
        assert_eq!(made.distance, low);
        assert_eq!(through(&ccw, 40.0, -7.5).unwrap().shape, plate(&[(-7.5, -7.5), (107.5, -7.5), (107.5, 67.5), (-7.5, 67.5)]));
        // out past a corner: the copy that has the point on a side, not the nearer one that misses it
        let made = through(&ccw, 103.0, -8.0).unwrap();
        assert_eq!(made.shape, plate(&[(-8.0, -8.0), (108.0, -8.0), (108.0, 68.0), (-8.0, 68.0)]));
        assert_eq!(made.shape.distance_to(p(103.0, -8.0)), 0.0);
        // beside a round end of the slot
        let made = through(&slot(), 150.0, 37.0).unwrap();
        assert_eq!(corners(&made.shape), [(90.0, 13.0, 0.0), (150.0, 13.0, 1.0), (150.0, 37.0, 0.0), (90.0, 37.0, 1.0)]);
        let made = through(&slot(), 155.0, 25.0).unwrap();
        assert_eq!(corners(&made.shape), [(90.0, 20.0, 0.0), (150.0, 20.0, 1.0), (150.0, 30.0, 0.0), (90.0, 30.0, 1.0)]);
        // through a point too far inside for anything to be left
        assert_eq!(through(&slot(), 120.0, 25.0), Err(Why::NothingLeft { by: 8.0 }));
        assert_eq!(through(&ccw, 100.0, 30.0), Err(Why::OnObject(p(100.0, 30.0))));
    }

    /// Numbers from 0 up to 1, the same every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Points along a line or an arc, ends included.
    fn along(side: &Entity, n: usize) -> Vec<Point> {
        match side {
            Entity::Line { a, b } => (0..=n).map(|i| p(a.x + (b.x - a.x) * i as f64 / n as f64, a.y + (b.y - a.y) * i as f64 / n as f64)).collect(),
            Entity::Arc { center, radius, start, end, .. } => {
                (0..=n).map(|i| center.polar(*radius, start + crate::geom::sweep(*start, *end) * i as f64 / n as f64)).collect()
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_copy_that_is_given_back_keeps_its_distance_whatever_closes_up() {
        // outlines with sides of every length from a twentieth of the size up, some of them
        // arcs, offset inward and outward by up to a third of the size
        let mut dice = Dice(41);
        let (mut made_count, mut closed_up, mut refused, mut rounded) = (0, 0, 0, 0);
        for round in 0..3000 {
            let n = 3 + (dice.roll() * 6.0) as usize;
            let (ox, oy) = ((dice.roll() - 0.5) * 2000.0, (dice.roll() - 0.5) * 2000.0);
            // corners in order round a centre, so the outline does not cross itself
            let mut turns: Vec<f64> = (0..n).map(|_| dice.roll() * 360.0).collect();
            turns.sort_by(f64::total_cmp);
            let verts: Vec<Vertex> = turns
                .iter()
                .map(|&deg| {
                    let bulge = if dice.roll() < 0.3 { (dice.roll() - 0.5) * 0.8 } else { 0.0 };
                    Vertex { p: p(ox, oy).polar(20.0 + 80.0 * dice.roll(), deg), bulge }
                })
                .collect();
            let outline = Entity::Polyline { verts, closed: true };
            if meets_itself(&outline) || outline.sides().iter().any(|s| s.length() < 1.0) {
                continue;
            }
            let d = 0.5 + 30.0 * dice.roll();
            let toward = if dice.roll() < 0.5 { p(ox, oy) } else { p(ox + 500.0, oy + 300.0) };
            // which side that is, found another way: by counting the crossings of a ray
            let Entity::Polyline { verts, .. } = &outline else { unreachable!() };
            let ring: Vec<Point> = outline
                .sides()
                .iter()
                .zip(verts)
                .flat_map(|(side, from)| {
                    // an arc is kept counterclockwise; a negative bulge travels it the other way
                    let mut points = along(side, 64);
                    if from.bulge < 0.0 {
                        points.reverse();
                    }
                    points
                })
                .collect();
            let crossed = |a: Point, b: Point| (a.y > toward.y) != (b.y > toward.y) && toward.x < a.x + (toward.y - a.y) / (b.y - a.y) * (b.x - a.x);
            let inside = (0..ring.len()).filter(|&i| crossed(ring[i], ring[(i + 1) % ring.len()])).count() % 2 == 1;
            if outline.distance_to(toward) < 1.0 {
                continue;
            }
            match by(&outline, d, toward.x, toward.y) {
                Ok(made) => {
                    made_count += 1;
                    closed_up += !made.gone.is_empty() as i32;
                    assert!(!meets_itself(&made.shape), "round {round}");
                    let sides = made.shape.sides();
                    assert!(sides.len() + made.gone.len() <= n + made.rounded);
                    rounded += made.rounded;
                    for side in &sides {
                        for (i, on) in along(side, 16).into_iter().enumerate() {
                            let apart = outline.distance_to(on);
                            assert!(apart >= d - 1e-7, "round {round}: {on:?} is {apart} from the outline, not {d}");
                            // and exactly that far from one side of it, carried on if need be,
                            // or from one corner of it: every side of the copy is a side of
                            // the outline moved over, or an arc about a corner
                            let Entity::Polyline { verts, .. } = &outline else { unreachable!() };
                            let from_one = verts.iter().any(|v| (v.p.dist(on) - d).abs() < 1e-7) || outline.sides().iter().any(|was| {
                                let off = match was {
                                    Entity::Line { a, b } => left_of(*a, *b, on).abs(),
                                    Entity::Arc { center, radius, .. } => (center.dist(on) - radius).abs(),
                                    _ => unreachable!(),
                                };
                                (off - d).abs() < 1e-7
                            });
                            assert!(from_one, "round {round}: {on:?}, point {i} of a side, is {d} from no side");
                        }
                    }
                    // nothing is missing from it: any point inside the outline that far or
                    // further from every side carried on (a copy inside is cut back to a
                    // sharp corner where the outline turns outward) is inside the copy, and
                    // any point outside a copy made round the outline is that far or further
                    // from the outline
                    let clear_of_all = |at: Point| {
                        outline.sides().iter().all(|was| match was {
                            Entity::Line { a, b } => left_of(*a, *b, at).abs() > d,
                            Entity::Arc { center, radius, .. } => (center.dist(at) - radius).abs() > d,
                            _ => unreachable!(),
                        })
                    };
                    let copy = super::ring(&made.shape, 1e-4).unwrap();
                    for _ in 0..300 {
                        let at = p(ox + (dice.roll() - 0.5) * 320.0, oy + (dice.roll() - 0.5) * 320.0);
                        let (in_outline, in_copy, apart) = (super::inside(&ring, at), super::inside(&copy, at), outline.distance_to(at));
                        if (apart - d).abs() < 1e-3 || made.shape.distance_to(at) < 1e-3 {
                            continue;
                        }
                        if inside {
                            assert!(!in_copy || (in_outline && apart > d), "round {round}: {at:?} is in the copy");
                            assert!(in_copy || !in_outline || !clear_of_all(at), "round {round}: {at:?} is {apart} inside and not in the copy");
                        } else {
                            assert!(in_copy || (!in_outline && apart > d), "round {round}: {at:?} is not in the copy");
                        }
                    }
                    // the copy is on the side asked for: inside, it is the smaller
                    let (was, now) = (outline.area().unwrap(), made.shape.area().unwrap());
                    assert_eq!(now < was, inside, "round {round}: {was} to {now}");
                }
                Err(Why::NothingLeft { .. } | Why::Folds { .. }) => refused += 1,
                Err(other) => panic!("round {round}: {other:?}"),
            }
        }
        assert!(
            made_count > 2000 && closed_up > 300 && rounded > 300 && refused > 100,
            "{made_count} made, {closed_up} with sides closed up, {rounded} corners rounded, {refused} refused"
        );
    }

    #[test]
    fn the_gap_between_two_sides_is_measured_end_to_side_or_square_to_both() {
        let tol = 1e-9;
        let near = |a: &Entity, b: &Entity| gap(a, b, tol).0;
        // lines: crossing, end to side, end to end
        assert_eq!(near(&line(0.0, 0.0, 10.0, 0.0), &line(5.0, -1.0, 5.0, 1.0)), 0.0);
        assert_eq!(near(&line(0.0, 0.0, 10.0, 0.0), &line(5.0, 3.0, 5.0, 9.0)), 3.0);
        assert_eq!(near(&line(0.0, 0.0, 10.0, 0.0), &line(13.0, 4.0, 20.0, 9.0)), 5.0);
        assert_eq!(near(&line(0.0, 0.0, 10.0, 0.0), &line(0.0, 2.0, 10.0, 2.0)), 2.0);
        // a line and an arc: square to both, where the foot of the centre is on the line and the
        // point of the circle towards it is on the arc
        let top = Entity::arc(p(0.0, 0.0), 5.0, 0.0, 180.0);
        assert_eq!(near(&line(-10.0, 8.0, 10.0, 8.0), &top), 3.0);
        assert_eq!(near(&top, &line(-10.0, 8.0, 10.0, 8.0)), 3.0);
        assert_eq!(gap(&top, &line(-10.0, 8.0, 10.0, 8.0), tol).1, p(0.0, 5.0));
        assert_eq!(gap(&line(-10.0, 8.0, 10.0, 8.0), &top, tol).1, p(0.0, 8.0));
        // below the arc's ends the nearest is an end
        assert_eq!(near(&line(-10.0, -4.0, 10.0, -4.0), &top), 4.0);
        // a line inside the circle is nearest at its own end
        assert_eq!(near(&line(0.0, 1.0, 3.0, 1.0), &top), 5.0 - 10f64.sqrt());
        // two arcs: on the line through the centres, facing each other, one inside the other
        let other = Entity::arc(p(20.0, 0.0), 5.0, 90.0, 270.0);
        assert_eq!(near(&Entity::arc(p(0.0, 0.0), 5.0, 270.0, 90.0), &other), 10.0);
        assert_eq!(near(&Entity::arc(p(0.0, 0.0), 5.0, 270.0, 90.0), &Entity::arc(p(-1.0, 0.0), 8.0, 270.0, 90.0)), 2.0);
        // off that line, an end of one to the other: 1,8 is nearer the first arc than 9,0 is
        let space = near(&Entity::arc(p(0.0, 0.0), 5.0, 270.0, 90.0), &Entity::arc(p(1.0, 0.0), 8.0, 270.0, 90.0));
        assert!((space - (65f64.sqrt() - 5.0)).abs() < 1e-12, "{space}");
        assert_eq!(near(&top, &Entity::arc(p(0.0, 0.0), 7.5, 10.0, 170.0)), 2.5);
        assert_eq!(near(&top, &other), 10.0);
    }
}
