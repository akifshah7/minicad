//! Join and explode: lines, arcs and open polylines that meet end to end
//! made into one object, and a polyline taken apart into its sides.
//!
//! Two ends meet when they are one and the same point, to the last bit. A
//! join moves nothing: every end of every piece is a vertex of the result
//! as it stands, and an explode gives each side back between the very
//! vertices it had. What a polyline keeps of an arc is its two ends and its
//! bulge, so the centre and radius of an arc that has been through a
//! polyline are worked out again from those and can differ from what they
//! were by a rounding.
//!
//! Nothing here changes the drawing. `join` says what the objects would
//! become, or why they cannot be joined.

use std::collections::HashMap;

use crate::corner::bulge_on;
use crate::drawing::{Drawing, Entity, Vertex};
use crate::geom::{Point, fmt_num, fmt_point_exact, fmt_sig, sweep};
use crate::intersect::{extent, slack};
use crate::select::kind;

/// What a join makes of the objects given to it.
#[derive(Debug, PartialEq)]
pub struct Joined {
    /// One line, where all were lines in one line; one arc, where all were
    /// arcs of one circle; otherwise a polyline, closed if the last piece
    /// comes back to the start of the first.
    pub shape: Entity,
    /// The places of the objects in the order they follow each other along
    /// `shape`, each with whether it runs the other way there.
    pub order: Vec<(usize, bool)>,
}

/// Why objects cannot be joined.
#[derive(Debug, PartialEq)]
pub enum Why {
    /// Fewer than two objects were given; this many.
    Few(usize),
    /// The object at this place has no ends: a circle or a closed polyline.
    NoEnds(usize),
    /// The objects at `a` and `b` run along each other between two points.
    Shared { a: usize, b: usize, from: Point, to: Point },
    /// More than two ends are on this point: those of the objects at
    /// `places`, `ends` of them in all.
    Branch { at: Point, ends: usize, places: Vec<usize> },
    /// An end of the object at `end` is on the object at `on`, away from
    /// the ends of that.
    Midway { end: usize, at: Point, on: usize },
    /// The ends do not all meet: the nearest two that would have to, an
    /// end of the object at `a` and one of the object at `b`.
    Apart { a: usize, at_a: Point, b: usize, at_b: Point },
    /// The objects at `places` close on themselves and leave no end for
    /// the others.
    Loop { places: Vec<usize> },
}

/// `Object 3 (line)`.
fn named(drawing: &Drawing, place: usize) -> String {
    format!("Object {} ({})", place + 1, kind(&drawing.entities[place]))
}

/// `1`, `1 and 2`, `1, 2 and 3`.
pub fn listed(places: &[usize]) -> String {
    let numbers: Vec<String> = places.iter().map(|place| (place + 1).to_string()).collect();
    match &numbers[..] {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The message for a join that was refused.
pub fn explain(why: &Why, drawing: &Drawing) -> String {
    let text = match why {
        Why::Few(0) => "Join needs two or more objects that meet end to end, and nothing is selected.".to_string(),
        Why::Few(_) => "Join needs two or more objects that meet end to end, and one is selected.".to_string(),
        Why::NoEnds(place) => match &drawing.entities[*place] {
            Entity::Polyline { .. } => format!("{} is closed, so it has no end to join anything to.", named(drawing, *place)),
            _ => format!("{} has no end to join anything to.", named(drawing, *place)),
        },
        Why::Shared { a, b, from, to } => format!(
            "{} and object {} ({}) overlap: both run from {} to {}. Pieces that lie over each other are not joined.",
            named(drawing, *a),
            b + 1,
            kind(&drawing.entities[*b]),
            fmt_point_exact(*from),
            fmt_point_exact(*to)
        ),
        Why::Branch { at, ends, places } => format!(
            "{ends} ends meet at {}, of objects {}; a join takes two ends at a point, one arriving and one leaving.",
            fmt_point_exact(*at),
            listed(places)
        ),
        Why::Midway { end, at, on } => format!(
            "{} ends at {}, which is on object {} ({}) but is not an end of it; objects are joined end to end. {} object {} there first.",
            named(drawing, *end),
            fmt_point_exact(*at),
            on + 1,
            kind(&drawing.entities[*on]),
            if matches!(drawing.entities[*on], Entity::Polyline { .. }) { "Explode it and break" } else { "Break" },
            on + 1
        ),
        Why::Apart { a, at_a, b, at_b } => format!(
            "{} ends at {} and object {} ({}) at {}: those ends are {} apart and do not touch. Ends are joined only where they are the same point.",
            named(drawing, *a),
            fmt_point_exact(*at_a),
            b + 1,
            kind(&drawing.entities[*b]),
            fmt_point_exact(*at_b),
            fmt_sig(at_a.dist(*at_b), 3)
        ),
        Why::Loop { places } => match places[..] {
            [only] => format!("{} ends where it starts, which leaves no end for the others to join.", named(drawing, only)),
            _ => format!("Objects {} close up by themselves, which leaves no end for the others to join.", listed(places)),
        },
    };
    text + " Nothing changed."
}

/// An object as a run of vertices from one of its ends to the other.
struct Run {
    place: usize,
    verts: Vec<Vertex>,
}

impl Run {
    /// Its first point, or with `far` its last.
    fn end(&self, far: bool) -> Point {
        if far { self.verts[self.verts.len() - 1].p } else { self.verts[0].p }
    }
}

fn run_of(entity: &Entity, place: usize) -> Result<Run, Why> {
    let at = |p: Point, bulge: f64| Vertex { p, bulge };
    let verts = match entity {
        Entity::Line { a, b } if a != b => vec![at(*a, 0.0), at(*b, 0.0)],
        Entity::Arc { center, radius, from, to, .. } if from != to => {
            vec![at(*from, bulge_on(*from, *to, *center, *radius, 1.0)), at(*to, 0.0)]
        }
        Entity::Polyline { verts, closed: false } if verts.len() >= 2 => {
            let mut verts = verts.clone();
            // Nothing leaves the last vertex of an open polyline.
            if let Some(last) = verts.last_mut() {
                last.bulge = 0.0;
            }
            verts
        }
        _ => return Err(Why::NoEnds(place)),
    };
    Ok(Run { place, verts })
}

/// The same run travelled from its other end.
fn turned(verts: &[Vertex]) -> Vec<Vertex> {
    let last = verts.len() - 1;
    (0..=last).map(|i| Vertex { p: verts[last - i].p, bulge: if i < last { -verts[last - i - 1].bulge } else { 0.0 } }).collect()
}

/// The stretch that two lines, or two arcs, both run along, if they do for
/// any length: from one of their ends to another.
fn shared(a: &Entity, b: &Entity) -> Option<(Point, Point)> {
    let tol = slack(a, b);
    match (a, b) {
        (Entity::Line { a: p, b: q }, Entity::Line { a: s, b: t }) => {
            let (ux, uy) = (q.x - p.x, q.y - p.y);
            let length = ux.hypot(uy);
            let off = |x: &Point| ((x.x - p.x) * uy - (x.y - p.y) * ux).abs() / length;
            if !(off(s) <= tol && off(t) <= tol) {
                return None;
            }
            let along = |x: &Point| ((x.x - p.x) * ux + (x.y - p.y) * uy) / length;
            let (mut lo, mut hi) = ((along(s), *s), (along(t), *t));
            if lo.0 > hi.0 {
                (lo, hi) = (hi, lo);
            }
            let from = if lo.0 > 0.0 { lo } else { (0.0, *p) };
            let to = if hi.0 < length { hi } else { (length, *q) };
            (to.0 - from.0 > tol).then_some((from.1, to.1))
        }
        (
            Entity::Arc { center: c1, radius: r1, start: s1, end: e1, from: f1, to: t1 },
            Entity::Arc { center: c2, radius: r2, start: s2, end: e2, from: f2, to: t2 },
        ) => {
            if !(c1.dist(*c2) <= tol && (r1 - r2).abs() <= tol && *r1 > 0.0) {
                return None;
            }
            let spare = (tol / r1).to_degrees();
            let (turn1, turn2) = (sweep(*s1, *e1), sweep(*s2, *e2));
            // Where the second starts, counterclockwise from the start of the first.
            let ahead = (s2 - s1).rem_euclid(360.0);
            if ahead < turn1 - spare {
                return Some((*f2, if ahead + turn2 <= turn1 { *t2 } else { *t1 }));
            }
            let behind = (s1 - s2).rem_euclid(360.0);
            if behind < turn2 - spare {
                return Some((*f1, if behind + turn1 <= turn2 { *t1 } else { *t2 }));
            }
            None
        }
        _ => None,
    }
}

/// The first stretch that a side of one object shares with a side of
/// another.
fn overlap(drawing: &Drawing, places: &[usize]) -> Option<Why> {
    let sides: Vec<Vec<Entity>> = places.iter().map(|&place| drawing.entities[place].sides()).collect();
    let boxes: Vec<_> = places.iter().map(|&place| drawing.entities[place].bounds()).collect();
    for i in 0..places.len() {
        for j in i + 1..places.len() {
            let tol = slack(&drawing.entities[places[i]], &drawing.entities[places[j]]);
            let (a, b) = (boxes[i], boxes[j]);
            if a.min.x > b.max.x + tol || b.min.x > a.max.x + tol || a.min.y > b.max.y + tol || b.min.y > a.max.y + tol {
                continue;
            }
            for one in &sides[i] {
                for other in &sides[j] {
                    if let Some((from, to)) = shared(one, other) {
                        return Some(Why::Shared { a: places[i], b: places[j], from, to });
                    }
                }
            }
        }
    }
    None
}

/// How near a point has to be to a line, or a centre and radius to
/// another, to be the same but for rounding: a few steps of numbers as
/// large as `shape` has.
fn rounding(shape: &Entity) -> f64 {
    16.0 * f64::EPSILON * extent(shape)
}

/// An end of a run: which run, and whether its far end.
type End = (usize, bool);

/// The ends of the runs, gathered by the point they are on.
struct Ends {
    at: HashMap<(u64, u64), Vec<End>>,
}

impl Ends {
    fn key(p: Point) -> (u64, u64) {
        // + 0.0 so that a negative zero is the same place as zero
        ((p.x + 0.0).to_bits(), (p.y + 0.0).to_bits())
    }

    fn of(runs: &[Run]) -> Ends {
        let mut at: HashMap<(u64, u64), Vec<End>> = HashMap::new();
        for (i, run) in runs.iter().enumerate() {
            for far in [false, true] {
                at.entry(Ends::key(run.end(far))).or_default().push((i, far));
            }
        }
        Ends { at }
    }

    /// The ends on the point that `end` is on, itself included.
    fn on(&self, runs: &[Run], end: End) -> &[End] {
        &self.at[&Ends::key(runs[end.0].end(end.1))]
    }

    /// The one other end on the same point.
    fn partner(&self, runs: &[Run], end: End) -> Option<End> {
        self.on(runs, end).iter().copied().find(|&other| other != end)
    }
}

/// Which runs hang together through shared ends: for each run, the least
/// run it is joined up with.
fn groups(runs: &[Run], ends: &Ends) -> Vec<usize> {
    // Each run points at a lower run of its group, or at itself.
    fn least(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut group: Vec<usize> = (0..runs.len()).collect();
    for met in ends.at.values() {
        for pair in met.windows(2) {
            let (a, b) = (least(&mut group, pair[0].0), least(&mut group, pair[1].0));
            group[a.max(b)] = a.min(b);
        }
    }
    (0..runs.len()).map(|i| least(&mut group, i)).collect()
}

/// Why runs that do not all hang together do not.
fn why_apart(drawing: &Drawing, runs: &[Run], ends: &Ends, group: &[usize]) -> Why {
    let free: Vec<End> =
        (0..runs.len()).flat_map(|i| [(i, false), (i, true)]).filter(|&end| ends.on(runs, end).len() == 1).collect();
    let tol = |a: usize, b: usize| slack(&drawing.entities[runs[a].place], &drawing.entities[runs[b].place]);
    let mut nearest: Option<(f64, End, End)> = None;
    for (n, &a) in free.iter().enumerate() {
        for &b in &free[n + 1..] {
            let apart = runs[a.0].end(a.1).dist(runs[b.0].end(b.1));
            if group[a.0] != group[b.0] && nearest.is_none_or(|(least, ..)| apart < least) {
                nearest = Some((apart, a, b));
            }
        }
    }
    let apart = |a: End, b: End| Why::Apart { a: runs[a.0].place, at_a: runs[a.0].end(a.1), b: runs[b.0].place, at_b: runs[b.0].end(b.1) };
    // Two ends that all but touch are the ones that were meant to.
    if let Some((_, a, b)) = nearest.filter(|&(gap, a, b)| gap <= tol(a.0, b.0)) {
        return apart(a, b);
    }
    for &(i, far) in &free {
        let p = runs[i].end(far);
        for (j, other) in runs.iter().enumerate() {
            let reach = tol(i, j);
            if group[j] != group[i]
                && drawing.entities[other.place].distance_to(p) <= reach
                && p.dist(other.end(false)) > reach
                && p.dist(other.end(true)) > reach
            {
                return Why::Midway { end: runs[i].place, at: p, on: other.place };
            }
        }
    }
    match nearest {
        Some((_, a, b)) => apart(a, b),
        None => {
            // Every free end is in one group, so some other group has none.
            let with_ends: Vec<usize> = free.iter().map(|&(i, _)| group[i]).collect();
            let closed = (0..runs.len()).map(|i| group[i]).find(|g| !with_ends.contains(g)).unwrap_or(0);
            Why::Loop { places: (0..runs.len()).filter(|&i| group[i] == closed).map(|i| runs[i].place).collect() }
        }
    }
}

/// The objects at `places` (in ascending order) as one object, if they are
/// lines, arcs and open polylines whose ends meet two at a time into one
/// run or one closed outline, and no two of them lie over each other. The
/// result runs the way the first of them does.
pub fn join(drawing: &Drawing, places: &[usize]) -> Result<Joined, Why> {
    if places.len() < 2 {
        return Err(Why::Few(places.len()));
    }
    let runs: Vec<Run> = places.iter().map(|&place| run_of(&drawing.entities[place], place)).collect::<Result<_, _>>()?;
    if let Some(why) = overlap(drawing, places) {
        return Err(why);
    }
    let ends = Ends::of(&runs);
    for (i, run) in runs.iter().enumerate() {
        for far in [false, true] {
            let met = ends.on(&runs, (i, far));
            if met.len() > 2 {
                let mut places: Vec<usize> = met.iter().map(|&(i, _)| runs[i].place).collect();
                places.sort_unstable();
                places.dedup();
                return Err(Why::Branch { at: run.end(far), ends: met.len(), places });
            }
        }
    }
    let group = groups(&runs, &ends);
    if group.iter().any(|&g| g != 0) {
        return Err(why_apart(drawing, &runs, &ends, &group));
    }
    // One group whose ends meet two at a time: a run with two free ends,
    // or a ring with none. Each piece is entered by one end and left by
    // the other, from a free end if there is one.
    let free = (0..runs.len()).flat_map(|i| [(i, false), (i, true)]).find(|&end| ends.on(&runs, end).len() == 1);
    let closed = free.is_none();
    let first = free.unwrap_or((0, false));
    let mut order: Vec<End> = vec![first];
    while let Some(next) = ends.partner(&runs, (order[order.len() - 1].0, !order[order.len() - 1].1)) {
        if next == first || order.len() > runs.len() {
            break;
        }
        order.push(next);
    }
    if order.len() != runs.len() {
        // Cannot happen with ends that meet two at a time in one group.
        return Err(Why::Loop { places: order.iter().map(|&(i, _)| runs[i].place).collect() });
    }
    // The way the first object runs.
    if order.contains(&(0, true)) {
        order.reverse();
        for end in &mut order {
            end.1 = !end.1;
        }
    }
    let mut verts: Vec<Vertex> = Vec::new();
    for &(i, backwards) in &order {
        let part = if backwards { turned(&runs[i].verts) } else { runs[i].verts.clone() };
        match verts.last_mut() {
            // It starts on the vertex the one before ended on.
            Some(last) => {
                last.bulge = part[0].bulge;
                verts.extend_from_slice(&part[1..]);
            }
            None => verts = part,
        }
    }
    if closed {
        // Back on the first vertex.
        verts.pop();
    }
    let order: Vec<(usize, bool)> = order.into_iter().map(|(i, backwards)| (runs[i].place, backwards)).collect();
    let shape = one_line(drawing, places, &verts, closed)
        .or_else(|| one_arc(drawing, &order, closed))
        .unwrap_or(Entity::Polyline { verts, closed });
    Ok(Joined { shape, order })
}

/// The one line that lines in one line make, end to end.
fn one_line(drawing: &Drawing, places: &[usize], verts: &[Vertex], closed: bool) -> Option<Entity> {
    if closed || !places.iter().all(|&place| matches!(drawing.entities[place], Entity::Line { .. })) {
        return None;
    }
    let (a, b) = (verts[0].p, verts[verts.len() - 1].p);
    let whole = Entity::Line { a, b };
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let length = ux.hypot(uy);
    let off = |p: Point| ((p.x - a.x) * uy - (p.y - a.y) * ux).abs() / length;
    (length > 0.0 && verts.iter().all(|v| off(v.p) <= rounding(&whole))).then_some(whole)
}

/// The one arc that arcs of one circle make, end to end.
fn one_arc(drawing: &Drawing, order: &[(usize, bool)], closed: bool) -> Option<Entity> {
    if closed || order.iter().any(|&(_, backwards)| backwards) {
        return None;
    }
    let parts: Vec<&Entity> = order.iter().map(|&(place, _)| &drawing.entities[place]).collect();
    let (Entity::Arc { center, radius, start, from, .. }, Entity::Arc { end, to, .. }) = (parts[0], parts[parts.len() - 1]) else {
        return None;
    };
    let same = |part: &&Entity| match part {
        Entity::Arc { center: c, radius: r, .. } => c.dist(*center) <= rounding(part) && (r - radius).abs() <= rounding(part),
        _ => false,
    };
    parts.iter().all(same).then_some(Entity::Arc { center: *center, radius: *radius, start: *start, end: *end, from: *from, to: *to })
}

/// `v`, or the number of nine decimals nearest it if that is within `by`.
fn settled(v: f64, by: f64) -> f64 {
    let short: f64 = fmt_num(v, 9).parse().unwrap_or(v);
    if (short - v).abs() <= by { short } else { v }
}

/// The sides of a polyline as lines and arcs, each between the very
/// vertices it had; `None` for anything that is one piece already.
///
/// A polyline keeps the two ends of an arc side and its bulge, which fix
/// the centre and the radius only to within a rounding of numbers their
/// size. Where a number of nine decimals lies within that rounding, as it
/// does for an arc drawn about 90,10 with a radius of 10, the arc gets that
/// number: the one `list` shows for the side.
pub fn explode(entity: &Entity) -> Option<Vec<Entity>> {
    if !matches!(entity, Entity::Polyline { .. }) {
        return None;
    }
    let sides: Vec<Entity> = entity
        .sides()
        .into_iter()
        .filter_map(|side| match side {
            Entity::Line { a, b } if a != b => Some(side),
            Entity::Arc { center, radius, from, to, .. } if from != to => {
                let by = rounding(&side);
                let center = Point::new(settled(center.x, by), settled(center.y, by));
                Some(Entity::Arc { center, radius: settled(radius, by), start: center.angle_to(from), end: center.angle_to(to), from, to })
            }
            _ => None,
        })
        .collect();
    (!sides.is_empty()).then_some(sides)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split::split;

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

    fn outline(corners: &[(f64, f64, f64)], closed: bool) -> Entity {
        Entity::Polyline { verts: corners.iter().map(|&(x, y, bulge)| Vertex { p: p(x, y), bulge }).collect(), closed }
    }

    /// All of these, joined.
    fn joined(entities: &[Entity]) -> Result<Joined, Why> {
        let places: Vec<usize> = (0..entities.len()).collect();
        join(&Drawing { entities: entities.to_vec() }, &places)
    }

    fn shape(entities: &[Entity]) -> Entity {
        joined(entities).unwrap().shape
    }

    /// What is said when these are not joined.
    fn said(entities: &[Entity]) -> String {
        explain(&joined(entities).unwrap_err(), &Drawing { entities: entities.to_vec() })
    }

    /// The bulge of a quarter circle.
    const QUARTER: f64 = 0.41421356237309503;

    #[test]
    fn lines_that_meet_end_to_end_become_one_polyline_through_the_same_points() {
        let made = joined(&[line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 100.0, 60.0)]).unwrap();
        assert_eq!(made.shape, outline(&[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 60.0, 0.0)], false));
        assert_eq!(made.order, [(0, false), (1, false)]);
        // in any order and drawn either way: the result runs the way the first of them does
        let made = joined(&[line(100.0, 0.0, 100.0, 60.0), line(30.0, 90.0, 100.0, 60.0), line(100.0, 0.0, 0.0, 0.0)]).unwrap();
        assert_eq!(made.shape, outline(&[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 60.0, 0.0), (30.0, 90.0, 0.0)], false));
        assert_eq!(made.order, [(2, true), (0, false), (1, true)]);
        // a run that comes back to where it started is a closed outline, with each corner once
        let made = shape(&[line(0.0, 0.0, 100.0, 0.0), line(0.0, 0.0, 40.0, 70.0), line(100.0, 0.0, 40.0, 70.0)]);
        assert_eq!(made, outline(&[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (40.0, 70.0, 0.0)], true));
    }

    #[test]
    fn lines_in_one_line_become_one_longer_line() {
        assert_eq!(shape(&[line(0.0, 0.0, 40.0, 0.0), line(40.0, 0.0, 100.0, 0.0)]), line(0.0, 0.0, 100.0, 0.0));
        // three of them, out of order and one drawn backwards, on a slope
        let parts = [line(30.0, 40.0, 60.0, 80.0), line(0.0, 0.0, 15.0, 20.0), line(30.0, 40.0, 15.0, 20.0)];
        assert_eq!(shape(&parts), line(0.0, 0.0, 60.0, 80.0));
        // the way the first of them runs
        assert_eq!(shape(&[line(100.0, 0.0, 40.0, 0.0), line(0.0, 0.0, 40.0, 0.0)]), line(100.0, 0.0, 0.0, 0.0));
        // a corner of a thousandth of a unit is a corner: a polyline, with the point kept
        let bent = shape(&[line(0.0, 0.0, 40.0, 0.0), line(40.0, 0.0, 100.0, 0.001)]);
        assert_eq!(bent, outline(&[(0.0, 0.0, 0.0), (40.0, 0.0, 0.0), (100.0, 0.001, 0.0)], false));
        // a line and a straight polyline are not lines only, so the vertex between them stays
        let mixed = shape(&[line(0.0, 0.0, 40.0, 0.0), outline(&[(40.0, 0.0, 0.0), (100.0, 0.0, 0.0)], false)]);
        assert_eq!(mixed, outline(&[(0.0, 0.0, 0.0), (40.0, 0.0, 0.0), (100.0, 0.0, 0.0)], false));
    }

    #[test]
    fn arcs_of_one_circle_become_one_longer_arc() {
        let parts = [arc(0.0, 100.0, (50.0, 100.0), (40.0, 130.0)), arc(0.0, 100.0, (40.0, 130.0), (0.0, 150.0))];
        assert_eq!(shape(&parts), arc(0.0, 100.0, (50.0, 100.0), (0.0, 150.0)));
        assert_eq!(shape(&[parts[1].clone(), parts[0].clone()]), arc(0.0, 100.0, (50.0, 100.0), (0.0, 150.0)));
        // arcs of different circles that meet smoothly are two sides of a polyline
        let other = arc(0.0, 125.0, (0.0, 150.0), (-25.0, 125.0));
        let made = shape(&[arc(0.0, 100.0, (50.0, 100.0), (0.0, 150.0)), other]);
        assert_eq!(made, outline(&[(50.0, 100.0, QUARTER), (0.0, 150.0, QUARTER), (-25.0, 125.0, 0.0)], false));
        // two halves that close the circle are a closed outline of two arcs
        let made = shape(&[arc(0.0, 0.0, (50.0, 0.0), (-50.0, 0.0)), arc(0.0, 0.0, (-50.0, 0.0), (50.0, 0.0))]);
        assert_eq!(made, outline(&[(50.0, 0.0, 1.0), (-50.0, 0.0, 1.0)], true));
    }

    #[test]
    fn lines_and_arcs_become_sides_of_one_polyline() {
        // a plate 100 x 60 with its bottom right corner rounded at radius 10, piece by piece,
        // the arc and one line the other way round
        let parts = [
            line(0.0, 0.0, 90.0, 0.0),
            arc(90.0, 10.0, (90.0, 0.0), (100.0, 10.0)),
            line(100.0, 10.0, 100.0, 60.0),
            line(0.0, 60.0, 100.0, 60.0),
            line(0.0, 60.0, 0.0, 0.0),
        ];
        let plate = outline(&[(0.0, 0.0, 0.0), (90.0, 0.0, QUARTER), (100.0, 10.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)], true);
        assert_eq!(shape(&parts), plate);
        // an arc travelled against the way it is stored bulges the other way
        let made = shape(&[line(0.0, 60.0, 100.0, 60.0), line(100.0, 60.0, 100.0, 10.0), arc(90.0, 10.0, (90.0, 0.0), (100.0, 10.0))]);
        assert_eq!(made, outline(&[(0.0, 60.0, 0.0), (100.0, 60.0, 0.0), (100.0, 10.0, -QUARTER), (90.0, 0.0, 0.0)], false));
        // a slot: two lines and two half circles, whose bulge is 1 to the last bit
        let slot = [
            line(0.0, 0.0, 80.0, 0.0),
            arc(80.0, 15.0, (80.0, 0.0), (80.0, 30.0)),
            line(80.0, 30.0, 0.0, 30.0),
            arc(0.0, 15.0, (0.0, 30.0), (0.0, 0.0)),
        ];
        assert_eq!(shape(&slot), outline(&[(0.0, 0.0, 0.0), (80.0, 0.0, 1.0), (80.0, 30.0, 0.0), (0.0, 30.0, 1.0)], true));
        // open polylines join on like anything else with two ends, and may be turned round
        let made = shape(&[
            outline(&[(0.0, 0.0, 0.0), (90.0, 0.0, QUARTER), (100.0, 10.0, 0.0)], false),
            outline(&[(0.0, 60.0, 0.5), (100.0, 60.0, 0.0), (100.0, 10.0, 0.0)], false),
        ]);
        assert_eq!(made, outline(&[(0.0, 0.0, 0.0), (90.0, 0.0, QUARTER), (100.0, 10.0, 0.0), (100.0, 60.0, -0.5), (0.0, 60.0, 0.0)], false));
    }

    #[test]
    fn ends_that_do_not_touch_are_not_joined() {
        let level = line(0.0, 0.0, 100.0, 0.0);
        let near = Why::Apart { a: 0, at_a: p(100.0, 0.0), b: 1, at_b: p(100.001, 0.0) };
        assert_eq!(joined(&[level.clone(), line(100.001, 0.0, 100.0, 60.0)]), Err(near));
        // not even by the last bit of one number
        let hair = 100.0 + 100.0 * f64::EPSILON;
        assert_eq!(
            joined(&[level.clone(), line(hair, 0.0, 100.0, 60.0)]),
            Err(Why::Apart { a: 0, at_a: p(100.0, 0.0), b: 1, at_b: p(hair, 0.0) })
        );
        // of three, the two that meet are not the trouble: the nearest ends that would have to
        let far = joined(&[level.clone(), line(100.0, 0.0, 100.0, 60.0), line(100.0, 62.0, 30.0, 90.0)]);
        assert_eq!(far, Err(Why::Apart { a: 1, at_a: p(100.0, 60.0), b: 2, at_b: p(100.0, 62.0) }));
        // an end on the middle of another is not end to end
        assert_eq!(joined(&[level.clone(), line(50.0, 0.0, 50.0, 40.0)]), Err(Why::Midway { end: 1, at: p(50.0, 0.0), on: 0 }));
        // three ends on one point
        let fork = joined(&[level.clone(), line(100.0, 0.0, 100.0, 60.0), line(100.0, 0.0, 150.0, -20.0)]);
        assert_eq!(fork, Err(Why::Branch { at: p(100.0, 0.0), ends: 3, places: vec![0, 1, 2] }));
        // a ring with something left over
        let ring = [level.clone(), line(100.0, 0.0, 40.0, 70.0), line(40.0, 70.0, 0.0, 0.0), line(200.0, 0.0, 300.0, 0.0)];
        assert_eq!(joined(&ring), Err(Why::Loop { places: vec![0, 1, 2] }));
        // nothing with no ends, and never fewer than two
        assert_eq!(joined(&[level.clone(), Entity::Circle { center: p(150.0, 0.0), radius: 50.0 }]), Err(Why::NoEnds(1)));
        assert_eq!(joined(&[level.clone(), outline(&[(100.0, 0.0, 0.0), (150.0, 0.0, 0.0), (150.0, 50.0, 0.0)], true)]), Err(Why::NoEnds(1)));
        assert_eq!(joined(&[level]), Err(Why::Few(1)));
        assert_eq!(joined(&[]), Err(Why::Few(0)));
    }

    #[test]
    fn pieces_that_lie_over_each_other_are_not_joined() {
        // two lines in one line that share the stretch from 40 to 60
        let lapped = joined(&[line(0.0, 0.0, 60.0, 0.0), line(40.0, 0.0, 100.0, 0.0)]);
        assert_eq!(lapped, Err(Why::Shared { a: 0, b: 1, from: p(40.0, 0.0), to: p(60.0, 0.0) }));
        // ends that do meet, with one line doubling back along the other
        let back = joined(&[line(0.0, 0.0, 100.0, 0.0), line(100.0, 0.0, 50.0, 0.0)]);
        assert_eq!(back, Err(Why::Shared { a: 0, b: 1, from: p(50.0, 0.0), to: p(100.0, 0.0) }));
        // one inside the other, and the same line twice
        let within = joined(&[line(0.0, 0.0, 30.0, 40.0), line(6.0, 8.0, 15.0, 20.0)]);
        assert_eq!(within, Err(Why::Shared { a: 0, b: 1, from: p(6.0, 8.0), to: p(15.0, 20.0) }));
        let twice = joined(&[line(0.0, 0.0, 30.0, 40.0), line(30.0, 40.0, 0.0, 0.0)]);
        assert_eq!(twice, Err(Why::Shared { a: 0, b: 1, from: p(0.0, 0.0), to: p(30.0, 40.0) }));
        // two arcs of one circle, from 0 to 90 degrees and from 53 to 180
        let arcs = [arc(0.0, 0.0, (50.0, 0.0), (0.0, 50.0)), arc(0.0, 0.0, (30.0, 40.0), (-50.0, 0.0))];
        assert_eq!(joined(&arcs), Err(Why::Shared { a: 0, b: 1, from: p(30.0, 40.0), to: p(0.0, 50.0) }));
        assert_eq!(joined(&[arcs[1].clone(), arcs[0].clone()]), Err(Why::Shared { a: 0, b: 1, from: p(30.0, 40.0), to: p(0.0, 50.0) }));
        // a side of a polyline over a line
        let side = joined(&[outline(&[(0.0, 50.0, 0.0), (0.0, 0.0, 0.0), (60.0, 0.0, 0.0)], false), line(60.0, 0.0, 20.0, 0.0)]);
        assert_eq!(side, Err(Why::Shared { a: 0, b: 1, from: p(20.0, 0.0), to: p(60.0, 0.0) }));
        // lines in one line that only meet at an end, and lines that cross, share no stretch
        assert!(joined(&[line(0.0, 0.0, 50.0, 0.0), line(50.0, 0.0, 100.0, 0.0)]).is_ok());
        assert!(joined(&[line(0.0, 0.0, 100.0, 100.0), line(100.0, 100.0, 100.0, 0.0), line(100.0, 0.0, 0.0, 100.0)]).is_ok());
    }

    #[test]
    fn a_refusal_names_the_objects_and_says_why() {
        let level = line(0.0, 0.0, 100.0, 0.0);
        assert_eq!(
            said(&[level.clone(), line(100.001, 0.0, 100.0, 60.0)]),
            "Object 1 (line) ends at 100,0 and object 2 (line) at 100.001,0: those ends are 0.001 apart and do not touch. Ends are joined only where they are the same point. Nothing changed."
        );
        assert_eq!(
            said(&[level.clone(), line(100.00000000000001, 0.0, 100.0, 60.0)]),
            "Object 1 (line) ends at 100,0 and object 2 (line) at 100.00000000000001,0: those ends are 0.0000000000000142 apart and do not touch. Ends are joined only where they are the same point. Nothing changed."
        );
        assert_eq!(
            said(&[line(0.0, 0.0, 60.0, 0.0), line(40.0, 0.0, 100.0, 0.0)]),
            "Object 1 (line) and object 2 (line) overlap: both run from 40,0 to 60,0. Pieces that lie over each other are not joined. Nothing changed."
        );
        assert_eq!(
            said(&[level.clone(), line(50.0, 0.0, 50.0, 40.0)]),
            "Object 2 (line) ends at 50,0, which is on object 1 (line) but is not an end of it; objects are joined end to end. Break object 1 there first. Nothing changed."
        );
        assert_eq!(
            said(&[outline(&[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 50.0, 0.0)], false), line(50.0, 0.0, 50.0, -40.0)]),
            "Object 2 (line) ends at 50,0, which is on object 1 (polyline) but is not an end of it; objects are joined end to end. Explode it and break object 1 there first. Nothing changed."
        );
        assert_eq!(
            said(&[level.clone(), line(100.0, 0.0, 100.0, 60.0), line(100.0, 0.0, 150.0, -20.0)]),
            "3 ends meet at 100,0, of objects 1, 2 and 3; a join takes two ends at a point, one arriving and one leaving. Nothing changed."
        );
        assert_eq!(
            said(&[level.clone(), line(100.0, 0.0, 40.0, 70.0), line(40.0, 70.0, 0.0, 0.0), line(200.0, 0.0, 300.0, 0.0)]),
            "Objects 1, 2 and 3 close up by themselves, which leaves no end for the others to join. Nothing changed."
        );
        assert_eq!(
            said(&[level.clone(), Entity::Circle { center: p(150.0, 0.0), radius: 50.0 }]),
            "Object 2 (circle) has no end to join anything to. Nothing changed."
        );
        assert_eq!(
            said(&[level.clone(), outline(&[(100.0, 0.0, 0.0), (150.0, 0.0, 0.0), (150.0, 50.0, 0.0)], true)]),
            "Object 2 (polyline) is closed, so it has no end to join anything to. Nothing changed."
        );
        assert_eq!(said(&[level]), "Join needs two or more objects that meet end to end, and one is selected. Nothing changed.");
    }

    #[test]
    fn a_polyline_explodes_into_its_sides_between_the_very_same_vertices() {
        // the plate with a rounded corner: four lines and the arc about 90,10
        let plate = outline(&[(0.0, 0.0, 0.0), (90.0, 0.0, QUARTER), (100.0, 10.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)], true);
        assert_eq!(
            explode(&plate).unwrap(),
            [
                line(0.0, 0.0, 90.0, 0.0),
                arc(90.0, 10.0, (90.0, 0.0), (100.0, 10.0)),
                line(100.0, 10.0, 100.0, 60.0),
                line(100.0, 60.0, 0.0, 60.0),
                line(0.0, 60.0, 0.0, 0.0),
            ]
        );
        // an arc side that turns clockwise is an arc that runs counterclockwise between the same
        // two vertices
        let open = outline(&[(0.0, 60.0, 0.0), (100.0, 60.0, 0.0), (100.0, 10.0, -QUARTER), (90.0, 0.0, 0.0)], false);
        assert_eq!(
            explode(&open).unwrap(),
            [line(0.0, 60.0, 100.0, 60.0), line(100.0, 60.0, 100.0, 10.0), arc(90.0, 10.0, (90.0, 0.0), (100.0, 10.0))]
        );
        // anything else is one piece already
        assert_eq!(explode(&line(0.0, 0.0, 10.0, 0.0)), None);
        assert_eq!(explode(&Entity::Circle { center: p(0.0, 0.0), radius: 5.0 }), None);
        assert_eq!(explode(&arc(0.0, 0.0, (5.0, 0.0), (0.0, 5.0))), None);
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

        fn whole(&mut self, reach: f64) -> f64 {
            (self.roll() * 2.0 * reach - reach).round()
        }
    }

    /// Whole-number points a whole-number radius from a whole-number centre.
    fn round_points(dice: &mut Dice) -> (Point, f64, Vec<Point>) {
        let (x, y, r) = [(3.0, 4.0, 5.0), (5.0, 12.0, 13.0), (8.0, 15.0, 17.0), (7.0, 24.0, 25.0), (20.0, 21.0, 29.0)][dice.below(5)];
        let k = [1.0, 2.0, 5.0, 10.0][dice.below(4)];
        let center = p(dice.whole(500.0), dice.whole(500.0));
        let mut around = vec![(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r)];
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            around.extend([(x * sx, y * sy), (y * sx, x * sy)]);
        }
        (center, r * k, around.into_iter().map(|(dx, dy)| p(center.x + dx * k, center.y + dy * k)).collect())
    }

    #[test]
    fn an_arc_between_round_points_about_a_round_centre_comes_back_from_a_polyline_as_it_went_in() {
        let mut dice = Dice(7);
        for _ in 0..20_000 {
            let (center, radius, around) = round_points(&mut dice);
            let (from, to) = (around[dice.below(12)], around[dice.below(12)]);
            if from == to {
                continue;
            }
            let round = Entity::Arc { center, radius, start: center.angle_to(from), end: center.angle_to(to), from, to };
            // joined to a line at each end, and then exploded again
            let tails = [Entity::Line { a: p(from.x + 7.0, from.y - 900.0), b: from }, Entity::Line { a: to, b: p(to.x - 3.0, to.y + 900.0) }];
            let whole = shape(&[tails[0].clone(), round.clone(), tails[1].clone()]);
            assert_eq!(explode(&whole).unwrap(), [tails[0].clone(), round, tails[1].clone()]);
        }
    }

    #[test]
    fn exploded_and_joined_again_in_any_order_a_polyline_has_the_same_vertices() {
        let mut dice = Dice(11);
        let (mut same_bulges, mut arcs, mut rejoined) = (0, 0, 0);
        for round in 0..20_000 {
            let closed = dice.below(2) == 0;
            let count = 2 + dice.below(6);
            let mut verts: Vec<Vertex> = Vec::new();
            while verts.len() < count {
                let at = if round % 2 == 0 { p(dice.whole(300.0), dice.whole(300.0)) } else { p(dice.roll() * 600.0 - 300.0, dice.roll() * 600.0 - 300.0) };
                if verts.iter().any(|v| v.p == at) {
                    continue;
                }
                let bulge = match dice.below(8) {
                    0 => QUARTER,
                    1 => -QUARTER,
                    2 => 1.0,
                    3 => -(0.05 + dice.roll() * 3.0),
                    4 => 0.05 + dice.roll() * 3.0,
                    _ => 0.0,
                };
                verts.push(Vertex { p: at, bulge });
            }
            if !closed {
                verts[count - 1].bulge = 0.0;
            }
            if closed && count == 2 && (verts[0].bulge == 0.0 || verts[1].bulge == 0.0 || verts[0].bulge == -verts[1].bulge) {
                continue;
            }
            let whole = Entity::Polyline { verts: verts.clone(), closed };
            let mut sides = explode(&whole).unwrap();
            assert_eq!(sides.len(), if closed { count } else { count - 1 });
            // every side between the very vertices it had
            for (i, side) in sides.iter().enumerate() {
                let (from, to) = (verts[i].p, verts[(i + 1) % count].p);
                match side {
                    Entity::Line { a, b } => assert_eq!((*a, *b), (from, to)),
                    Entity::Arc { from: a, to: b, .. } => assert_eq!((*a, *b), if verts[i].bulge > 0.0 { (from, to) } else { (to, from) }),
                    other => panic!("{other:?}"),
                }
            }
            let ends: Vec<Point> = verts.iter().map(|v| v.p).collect();
            // shuffled, and some lines turned round
            for i in (1..sides.len()).rev() {
                sides.swap(i, dice.below(i + 1));
            }
            for side in &mut sides {
                if let Entity::Line { a, b } = side {
                    if dice.below(2) == 0 {
                        (*a, *b) = (*b, *a);
                    }
                }
            }
            // a single side is nothing to join, and sides that happen to lie over each other
            // are refused: that is for the tests of what join refuses
            let made = match joined(&sides) {
                Ok(made) => made,
                Err(why) => {
                    assert!(matches!(why, Why::Few(1) | Why::Shared { .. }), "{why:?} for {whole:?}");
                    continue;
                }
            };
            let Entity::Polyline { verts: back, closed: back_closed } = &made.shape else {
                // sides in one line, or on one circle, become one line or one arc
                assert!(!closed);
                continue;
            };
            rejoined += 1;
            assert_eq!(*back_closed, closed, "{whole:?}");
            // the same vertices in the same order, from some vertex on, one way round or the other
            let places: Vec<Point> = back.iter().map(|v| v.p).collect();
            let turned_back: Vec<Point> = places.iter().rev().copied().collect();
            let fits = |walk: &[Point]| {
                (0..count).any(|shift| (closed || shift == 0) && (0..count).all(|i| walk[i] == ends[(i + shift) % count]))
            };
            assert_eq!(back.len(), count, "{whole:?} came back as {:?}", made.shape);
            assert!(fits(&places) || fits(&turned_back), "{whole:?} came back as {:?}", made.shape);
            // and the same bulges, to the rounding of a bulge worked out from a centre and a
            // radius, read the way round that the vertices fit (either, for an outline of two):
            let sides = if closed { count } else { count - 1 };
            let shift = (0..count).find(|&shift| back[0].p == verts[shift].p).unwrap();
            let was = |i: usize, forward: bool| if forward { verts[(shift + i) % count].bulge } else { -verts[(shift + count - 1 - i) % count].bulge };
            // a centre is kept to the rounding of numbers as large as the drawing, which is
            // more of a short side than of a long one
            let fine = |i: usize| 64.0 * f64::EPSILON * (1.0 + 600.0 / back[i].p.dist(back[(i + 1) % count].p));
            let near = |forward: bool| (0..sides).all(|i| (back[i].bulge - was(i, forward)).abs() <= fine(i) * was(i, forward).abs().max(1.0));
            let forward = fits(&places) && near(true);
            assert!(forward || (fits(&turned_back) && near(false)), "{whole:?} came back as {:?}", made.shape);
            for i in (0..sides).filter(|&i| was(i, forward) != 0.0) {
                arcs += 1;
                same_bulges += usize::from(back[i].bulge == was(i, forward));
            }
        }
        // most arcs come back with the very bulge they had
        assert!(rejoined > 15_000, "{rejoined}");
        assert!(arcs > 10_000 && same_bulges * 10 > arcs * 6, "{same_bulges} of {arcs}");
    }

    #[test]
    fn a_line_or_an_arc_broken_at_any_point_joins_back_into_what_it_was() {
        let mut dice = Dice(3);
        for round in 0..60_000 {
            let spot = |dice: &mut Dice| if round % 3 == 0 { dice.whole(200.0) } else { dice.roll() * 400.0 - 200.0 };
            let whole = if round % 2 == 0 {
                Entity::Line { a: p(spot(&mut dice), spot(&mut dice)), b: p(spot(&mut dice), spot(&mut dice)) }
            } else {
                let center = p(spot(&mut dice), spot(&mut dice));
                let radius = 1.0 + dice.roll() * 150.0;
                let (start, end) = (dice.roll() * 360.0, dice.roll() * 360.0);
                Entity::Arc { center, radius, start, end, from: center.polar(radius, start), to: center.polar(radius, end) }
            };
            if matches!(whole, Entity::Line { a, b } if a == b) {
                continue;
            }
            // a point somewhere near it, which mostly is not on it
            let near = p(spot(&mut dice), spot(&mut dice));
            let Ok(made) = split(&whole, near, None) else { continue };
            let far = made.far.unwrap();
            // the two pieces end on one and the same point, and keep the ends the object had
            let ends = |e: &Entity| match e {
                Entity::Line { a, b } => (*a, *b),
                Entity::Arc { from, to, .. } => (*from, *to),
                other => panic!("{other:?}"),
            };
            assert_eq!(ends(&made.kept).1, ends(&far).0);
            assert_eq!((ends(&made.kept).0, ends(&far).1), ends(&whole));
            assert_eq!(ends(&far).0, made.at[0].on);
            assert_eq!(shape(&[made.kept.clone(), far.clone()]), whole, "broken near {near:?}");
            assert_eq!(shape(&[far, made.kept]), whole, "broken near {near:?}");
        }
    }
}
