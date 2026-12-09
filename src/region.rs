//! Closed areas: what the lines, arcs and circles of a drawing shut in,
//! which of those areas a point is in, and where an outline that does not
//! close has its gap.
//!
//! Every shape is cut where it meets another, and the pieces are joined up
//! into a map of the plane: the pieces are its edges, and the points where
//! they meet or end its nodes. Round each node the pieces that leave it are
//! put in order, and an area is found by walking: along a piece, and at its
//! far end on along the next piece round to the right, which keeps the
//! area on the left hand all the way. A walk that comes back
//! counterclockwise has gone round an area on its inside; one that comes
//! back clockwise has gone round the outside of a group of shapes that hang
//! together, which is a hole in whatever area that group lies in.
//!
//! Shapes may cross, touch or meet end to end, and may run on past where
//! they meet: a piece with the same area on both its sides bounds nothing
//! and is left out of the outline.

use crate::drawing::Entity;
use crate::geom::{Bounds, Point, angle_in_sweep, arc_bounds, bulge_arc, sweep};
use crate::intersect;
use std::collections::HashMap;
use std::f64::consts::TAU;

/// Which side of which object a piece of an outline is a piece of. The
/// object is whatever number the caller gave it; a line, an arc and a
/// circle have one side, numbered 0, and a polyline its sides in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Source {
    pub object: usize,
    pub side: usize,
}

/// Objects numbered from here up are the lines tried across gaps.
const BRIDGES: usize = usize::MAX - 100_000;

/// A piece of the outline of an area, from `a` to `b` with the area on the
/// left: straight, or an arc with a bulge as a side of a polyline has.
/// `forward` says the piece runs the way its side does: a line from its
/// first end to its second, an arc counterclockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub a: Point,
    pub b: Point,
    pub bulge: f64,
    pub source: Source,
    pub forward: bool,
}

impl Piece {
    /// Twice what the piece adds to the area of the outline it is part of.
    fn twice_area(&self) -> f64 {
        let mut twice = self.a.x * self.b.y - self.b.x * self.a.y;
        if self.bulge != 0.0 {
            let b = self.bulge;
            let angle = 4.0 * b.atan();
            let r = self.a.dist(self.b) * (1.0 + b * b) / (4.0 * b.abs());
            twice += r * r * (angle - angle.sin());
        }
        twice
    }

    /// How far round `p` the piece goes as seen from `p`, in radians,
    /// counterclockwise. Seen from outside its circle an arc never goes
    /// half way round; seen from inside it goes round the way it turns.
    fn turn_about(&self, p: Point) -> f64 {
        let (ux, uy, vx, vy) = (self.a.x - p.x, self.a.y - p.y, self.b.x - p.x, self.b.y - p.y);
        let turn = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        if self.bulge == 0.0 {
            return turn;
        }
        let (center, radius, ..) = bulge_arc(self.a, self.b, self.bulge);
        if center.dist(p) >= radius {
            turn
        } else if self.bulge > 0.0 && turn < 0.0 {
            turn + TAU
        } else if self.bulge < 0.0 && turn > 0.0 {
            turn - TAU
        } else {
            turn
        }
    }

    fn bounds(&self) -> Bounds {
        if self.bulge == 0.0 {
            return Bounds::of(self.a, self.b);
        }
        let (center, radius, start, end) = bulge_arc(self.a, self.b, self.bulge);
        let (from, to) = if self.bulge > 0.0 { (self.a, self.b) } else { (self.b, self.a) };
        arc_bounds(center, radius, start, end, from, to)
    }
}

/// How many times the closed runs of `pieces` go round `p`,
/// counterclockwise.
fn winding<'a>(pieces: impl Iterator<Item = &'a Piece>, p: Point) -> i64 {
    (pieces.map(|piece| piece.turn_about(p)).sum::<f64>() / TAU).round() as i64
}

/// One area: the closed runs of pieces that bound it. Its outside runs
/// counterclockwise and the holes in it clockwise, so that the area is on
/// the left of every piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub loops: Vec<Vec<Piece>>,
}

impl Area {
    pub fn pieces(&self) -> impl Iterator<Item = &Piece> {
        self.loops.iter().flatten()
    }

    /// How large the area is, with its holes taken off.
    pub fn size(&self) -> f64 {
        self.pieces().map(Piece::twice_area).sum::<f64>() / 2.0
    }

    /// Whether `p` is in the area: inside its outline and in none of its holes.
    pub fn holds(&self, p: Point) -> bool {
        winding(self.pieces(), p) == 1
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.pieces().map(Piece::bounds).reduce(Bounds::union)
    }

    /// The pieces round the outside of the area, without those round the
    /// holes in it.
    pub fn outside(&self) -> impl Iterator<Item = &Piece> {
        self.loops.iter().filter(|run| run.iter().map(Piece::twice_area).sum::<f64>() >= 0.0).flatten()
    }

    /// The objects its outlines are pieces of: those round the outside of
    /// it, and those round the holes in it, each in ascending order.
    pub fn objects(&self) -> (Vec<usize>, Vec<usize>) {
        let mut outside: Vec<usize> = self.outside().map(|piece| piece.source.object).collect();
        let mut holes = Vec::new();
        for run in &self.loops {
            if run.iter().map(Piece::twice_area).sum::<f64>() < 0.0 {
                holes.extend(run.iter().map(|piece| piece.source.object));
            }
        }
        for list in [&mut outside, &mut holes] {
            list.sort();
            list.dedup();
        }
        (outside, holes)
    }
}

/// A gap in an outline: from the loose end of one object, at `from`, to the
/// nearest thing it could have been meant to meet, at `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub from: Point,
    pub to: Point,
    /// The object whose end is loose.
    pub end_of: Source,
    /// The object the other side of the gap.
    pub onto: Source,
    /// Whether `to` is a loose end too, and not a point along `onto`.
    pub onto_end: bool,
}

impl Gap {
    pub fn width(&self) -> f64 {
        self.from.dist(self.to)
    }
}

/// Why a point is in no area.
#[derive(Clone, Debug, PartialEq)]
pub enum Miss {
    /// It is on this object, not to one side of it.
    On(Source),
    /// What is round it does not close.
    Open,
}

/// An edge of the map: a line or an arc between two nodes, a piece of the
/// side `source`.
struct Edge {
    shape: Entity,
    source: Source,
    ends: [usize; 2],
}

/// The points where shapes meet or end. Points within `tol` of each other
/// are one node, which is where the first of them was.
struct Nodes {
    tol: f64,
    at: Vec<Point>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Nodes {
    fn node(&mut self, p: Point) -> usize {
        let cell = |v: f64| (v / self.tol).floor() as i64;
        let (kx, ky) = (cell(p.x), cell(p.y));
        for dx in -1..=1 {
            for dy in -1..=1 {
                let here = self.cells.get(&(kx + dx, ky + dy));
                if let Some(found) = here.and_then(|here| here.iter().copied().find(|&n| self.at[n].dist(p) <= self.tol)) {
                    return found;
                }
            }
        }
        self.at.push(p);
        self.cells.entry((kx, ky)).or_default().push(self.at.len() - 1);
        self.at.len() - 1
    }
}

/// The two ends of a line or an arc, in the order it runs.
fn ends(shape: &Entity) -> [Point; 2] {
    match shape {
        Entity::Line { a, b } => [*a, *b],
        Entity::Arc { from, to, .. } => [*from, *to],
        _ => [Point::ORIGIN; 2],
    }
}

/// How far along a line (0 to 1) or round an arc (in degrees from its
/// start) the point of it nearest `p` is.
fn along(shape: &Entity, p: Point) -> f64 {
    match shape {
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            (((p.x - a.x) * ux + (p.y - a.y) * uy) / (ux * ux + uy * uy)).clamp(0.0, 1.0)
        }
        Entity::Arc { center, start, end, .. } => {
            let whole = sweep(*start, *end);
            let off = (center.angle_to(p) - start).rem_euclid(360.0);
            if off <= whole {
                off
            } else if off - whole < 360.0 - off {
                whole
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

/// The point of a line or an arc nearest `p`.
fn nearest(shape: &Entity, p: Point) -> Point {
    match shape {
        Entity::Line { a, b } => {
            let t = along(shape, p);
            Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            let away = center.dist(p);
            if away > 0.0 && angle_in_sweep(center.angle_to(p), *start, *end) {
                Point::new(center.x + (p.x - center.x) * radius / away, center.y + (p.y - center.y) * radius / away)
            } else if p.dist(*from) <= p.dist(*to) {
                *from
            } else {
                *to
            }
        }
        _ => p,
    }
}

/// The lines and arcs of the objects, each with the side it is: a circle
/// as two half circles and an arc of more than half a turn as two arcs, so
/// that no piece comes back to the node it left.
fn simple(objects: &[(usize, &Entity)]) -> Vec<(Source, Entity)> {
    let mut raw = Vec::new();
    for &(object, entity) in objects {
        for (side, shape) in entity.sides().into_iter().enumerate() {
            let source = Source { object, side };
            match shape {
                Entity::Line { a, b } if a != b => raw.push((source, shape)),
                Entity::Circle { center, radius } if radius > 0.0 => {
                    let (east, west) = (Point::new(center.x + radius, center.y), Point::new(center.x - radius, center.y));
                    raw.push((source, Entity::Arc { center, radius, start: 0.0, end: 180.0, from: east, to: west }));
                    raw.push((source, Entity::Arc { center, radius, start: 180.0, end: 0.0, from: west, to: east }));
                }
                Entity::Arc { center, radius, start, end, from, to } if radius > 0.0 => {
                    let whole = sweep(start, end);
                    if whole > 180.0 {
                        let half = (start + whole / 2.0).rem_euclid(360.0);
                        let middle = center.polar(radius, half);
                        raw.push((source, Entity::Arc { center, radius, start, end: half, from, to: middle }));
                        raw.push((source, Entity::Arc { center, radius, start: half, end, from: middle, to }));
                    } else {
                        raw.push((source, shape));
                    }
                }
                _ => {}
            }
        }
    }
    raw
}

/// The map of the plane that a set of shapes makes: its nodes, its edges
/// and the areas they shut in.
pub struct Map {
    tol: f64,
    nodes: Vec<Point>,
    edges: Vec<Edge>,
    /// How many edges end at each node.
    degree: Vec<usize>,
    areas: Vec<Area>,
}

impl Map {
    /// The map of these objects, each with the number its pieces are to be
    /// known by. Anything that is not a line, an arc, a circle or a
    /// polyline bounds nothing and is passed over.
    pub fn of(objects: &[(usize, &Entity)]) -> Map {
        let raw = simple(objects);
        let boxes: Vec<Bounds> = raw.iter().map(|(_, shape)| shape.bounds()).collect();
        let reach = boxes.iter().fold(0.0_f64, |reach, b| reach.max(b.min.x.abs()).max(b.max.x.abs()).max(b.min.y.abs()).max(b.max.y.abs()));
        // Nearer than this is the same point: a billionth of the size of
        // the numbers. A crossing worked out twice, or an end turned onto
        // a line, is out by far less; a gap that was drawn is out by more.
        let tol = 1e-9 * (1.0 + reach);
        let mut nodes = Nodes { tol, at: Vec::new(), cells: HashMap::new() };
        // The ends first, so that a node is where an end is to the last
        // bit and a meeting point worked out beside it is taken for it.
        let tips: Vec<[usize; 2]> = raw.iter().map(|(_, shape)| ends(shape).map(|p| nodes.node(p))).collect();

        // Where each shape is cut: by every other one it meets, taken in
        // pairs whose boxes overlap.
        let mut cuts: Vec<Vec<Point>> = vec![Vec::new(); raw.len()];
        let mut order: Vec<usize> = (0..raw.len()).collect();
        order.sort_by(|&i, &j| boxes[i].min.x.total_cmp(&boxes[j].min.x));
        for (n, &first) in order.iter().enumerate() {
            for &second in &order[n + 1..] {
                if boxes[second].min.x > boxes[first].max.x + tol {
                    break;
                }
                if boxes[second].min.y > boxes[first].max.y + tol || boxes[first].min.y > boxes[second].max.y + tol {
                    continue;
                }
                // The one drawn first goes first, as for a snap.
                let (i, j) = (first.min(second), first.max(second));
                let (a, b) = (&raw[i].1, &raw[j].1);
                for p in intersect::meet(a, b, tol).points {
                    let p = intersect::squared(p, a, b);
                    cuts[i].push(p);
                    cuts[j].push(p);
                }
                // An end of one on the other: where one stops against the
                // other, and where two that lie along each other part.
                for end in ends(b) {
                    if a.distance_to(end) <= tol {
                        cuts[i].push(end);
                    }
                }
                for end in ends(a) {
                    if b.distance_to(end) <= tol {
                        cuts[j].push(end);
                    }
                }
            }
        }

        // The pieces between the cuts. One that lies on another that is
        // already there (two lines drawn over each other) is left out.
        let mut edges: Vec<Edge> = Vec::new();
        let mut lying: HashMap<(usize, usize), Vec<Point>> = HashMap::new();
        for (i, (source, shape)) in raw.iter().enumerate() {
            let whole = match shape {
                Entity::Arc { start, end, .. } => sweep(*start, *end),
                _ => 1.0,
            };
            let mut stops: Vec<(f64, usize)> = vec![(0.0, tips[i][0]), (whole, tips[i][1])];
            for &p in &cuts[i] {
                stops.push((along(shape, p), nodes.node(p)));
            }
            stops.sort_by(|x, y| x.0.total_cmp(&y.0));
            for pair in stops.windows(2) {
                let ((t0, n0), (t1, n1)) = (pair[0], pair[1]);
                if n0 == n1 {
                    continue;
                }
                let (from, to) = (nodes.at[n0], nodes.at[n1]);
                let (piece, middle) = match shape {
                    Entity::Arc { center, radius, start, .. } => {
                        let (s, e) = ((start + t0).rem_euclid(360.0), (start + t1).rem_euclid(360.0));
                        (Entity::Arc { center: *center, radius: *radius, start: s, end: e, from, to }, center.polar(*radius, start + (t0 + t1) / 2.0))
                    }
                    _ => (Entity::Line { a: from, b: to }, Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0)),
                };
                let there = lying.entry((n0.min(n1), n0.max(n1))).or_default();
                if there.iter().any(|m| m.dist(middle) <= 4.0 * tol) {
                    continue;
                }
                there.push(middle);
                edges.push(Edge { shape: piece, source: *source, ends: [n0, n1] });
            }
        }

        let mut map = Map { tol, degree: vec![0; nodes.at.len()], nodes: nodes.at, edges, areas: Vec::new() };
        for edge in &map.edges {
            map.degree[edge.ends[0]] += 1;
            map.degree[edge.ends[1]] += 1;
        }
        map.areas = map.walk();
        map
    }

    /// Half an edge, `2 * edge` for the way the edge runs and one more for
    /// the way back: the direction it leaves its node in, in radians, and
    /// how it curves, plus to the left.
    fn leaving(&self, half: usize) -> (f64, f64) {
        let back = half % 2 == 1;
        match &self.edges[half / 2].shape {
            Entity::Arc { radius, start, end, .. } => {
                if back {
                    ((end - 90.0).to_radians().rem_euclid(TAU), -1.0 / radius)
                } else {
                    ((start + 90.0).to_radians().rem_euclid(TAU), 1.0 / radius)
                }
            }
            shape => {
                let [a, b] = ends(shape);
                let (from, to) = if back { (b, a) } else { (a, b) };
                ((to.y - from.y).atan2(to.x - from.x).rem_euclid(TAU), 0.0)
            }
        }
    }

    /// The half edges that leave each node, counterclockwise. Two that
    /// leave the same way (a line and an arc that touches it) are in the
    /// order they come apart in: the one that curves to the right first.
    fn round_nodes(&self) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for (e, edge) in self.edges.iter().enumerate() {
            out[edge.ends[0]].push(2 * e);
            out[edge.ends[1]].push(2 * e + 1);
        }
        const SAME: f64 = 1e-7;
        for halves in &mut out {
            let mut keyed: Vec<(f64, f64, usize)> = halves.iter().map(|&h| (self.leaving(h).0, self.leaving(h).1, h)).collect();
            keyed.sort_by(|x, y| x.0.total_cmp(&y.0));
            let count = keyed.len();
            // Begin after a real step in direction, so that a group of the
            // same direction is not split over the end of the list.
            let apart = |k: usize| (keyed[k].0 - keyed[(k + count - 1) % count].0).rem_euclid(TAU) > SAME;
            let first = (0..count).find(|&k| apart(k)).unwrap_or(0);
            keyed.rotate_left(first);
            let mut from = 0;
            while from < count {
                let mut to = from + 1;
                while to < count && (keyed[to].0 - keyed[to - 1].0).rem_euclid(TAU) <= SAME {
                    to += 1;
                }
                keyed[from..to].sort_by(|x, y| x.1.total_cmp(&y.1));
                from = to;
            }
            *halves = keyed.into_iter().map(|k| k.2).collect();
        }
        out
    }

    fn piece(&self, half: usize) -> Piece {
        let edge = &self.edges[half / 2];
        let forward = half % 2 == 0;
        let [a, b] = ends(&edge.shape);
        // The tangent of a quarter of the angle the arc turns through;
        // of half a circle that is 1, which the library's tangent just misses.
        let bulge = match &edge.shape {
            Entity::Arc { start, end, .. } if sweep(*start, *end) == 180.0 => 1.0,
            Entity::Arc { start, end, .. } => (sweep(*start, *end).to_radians() / 4.0).tan(),
            _ => 0.0,
        };
        if forward {
            Piece { a, b, bulge, source: edge.source, forward }
        } else {
            Piece { a: b, b: a, bulge: -bulge, source: edge.source, forward }
        }
    }

    /// Walks round every area and gives each its holes.
    fn walk(&self) -> Vec<Area> {
        let out = self.round_nodes();
        let halves = 2 * self.edges.len();
        let mut place = vec![0; halves];
        for list in &out {
            for (k, &h) in list.iter().enumerate() {
                place[h] = k;
            }
        }
        let next = |h: usize| {
            let twin = h ^ 1;
            let list = &out[self.edges[h / 2].ends[1 - h % 2]];
            list[(place[twin] + list.len() - 1) % list.len()]
        };
        // Each walk, and which walk each half edge is on.
        let mut on = vec![usize::MAX; halves];
        let mut walks: Vec<Vec<usize>> = Vec::new();
        for begin in 0..halves {
            if on[begin] != usize::MAX {
                continue;
            }
            let mut walk = Vec::new();
            let mut h = begin;
            while on[h] == usize::MAX {
                on[h] = walks.len();
                walk.push(h);
                h = next(h);
            }
            walks.push(walk);
        }

        // Which shapes hang together: no outline of one group touches
        // another group's.
        let mut group: Vec<usize> = (0..self.nodes.len()).collect();
        fn head(group: &mut [usize], mut n: usize) -> usize {
            while group[n] != n {
                group[n] = group[group[n]];
                n = group[n];
            }
            n
        }
        for edge in &self.edges {
            let (a, b) = (head(&mut group, edge.ends[0]), head(&mut group, edge.ends[1]));
            group[a] = b;
        }

        struct Ring {
            loops: Vec<Vec<Piece>>,
            size: f64,
            group: usize,
            bounds: Bounds,
        }
        let mut rings: Vec<Ring> = Vec::new();
        for walk in &walks {
            // A piece walked both ways has the same area on both sides and
            // bounds nothing: an end that sticks out, or a line from one
            // closed shape to another. What lies between its two passes is
            // a closed run of its own.
            let mut open: Vec<(usize, Vec<Piece>)> = vec![(usize::MAX, Vec::new())];
            let mut loops: Vec<Vec<Piece>> = Vec::new();
            for &h in walk {
                if on[h ^ 1] == on[h] {
                    if open.last().is_some_and(|run| run.0 == h / 2) {
                        loops.extend(open.pop().map(|run| run.1).filter(|run| !run.is_empty()));
                    } else {
                        open.push((h / 2, Vec::new()));
                    }
                } else if let Some(run) = open.last_mut() {
                    run.1.push(self.piece(h));
                }
            }
            loops.extend(open.into_iter().map(|run| run.1).filter(|run| !run.is_empty()));
            let Some(bounds) = loops.iter().flatten().map(Piece::bounds).reduce(Bounds::union) else { continue };
            let size = loops.iter().flatten().map(Piece::twice_area).sum::<f64>() / 2.0;
            let group = head(&mut group, self.edges[walk[0] / 2].ends[0]);
            rings.push(Ring { loops, size, group, bounds });
        }

        let inside = |b: &Bounds, p: Point| p.x >= b.min.x && p.x <= b.max.x && p.y >= b.min.y && p.y <= b.max.y;
        let (outer, holes): (Vec<Ring>, Vec<Ring>) = rings.into_iter().partition(|ring| ring.size > 0.0);
        let mut areas: Vec<Area> = outer.iter().map(|ring| Area { loops: ring.loops.clone() }).collect();
        for hole in holes {
            // The outside of a group of shapes is a hole in the smallest
            // area of another group that goes round it.
            let p = hole.loops[0][0].a;
            let round = (0..outer.len()).filter(|&k| {
                outer[k].group != hole.group && inside(&outer[k].bounds, p) && winding(outer[k].loops.iter().flatten(), p) == 1
            });
            if let Some(k) = round.min_by(|&x, &y| outer[x].size.total_cmp(&outer[y].size)) {
                areas[k].loops.extend(hole.loops);
            }
        }
        areas
    }

    /// Every area the shapes shut in.
    pub fn areas(&self) -> &[Area] {
        &self.areas
    }

    /// The area `p` is in.
    pub fn area_at(&self, p: Point) -> Result<&Area, Miss> {
        if let Some(edge) = self.edges.iter().find(|edge| edge.shape.distance_to(p) <= self.tol) {
            return Err(Miss::On(edge.source));
        }
        let held = self.areas.iter().filter(|area| area.holds(p));
        held.min_by(|x, y| x.size().total_cmp(&y.size())).ok_or(Miss::Open)
    }

    /// The gaps that keep `p` from being in an area: the narrowest ones
    /// that, closed, shut it in, of which the widest is as narrow as can
    /// be. Nothing when no gaps closed would do it: nothing is round `p`.
    /// `objects` are what the map was made of.
    pub fn gaps(&self, objects: &[(usize, &Entity)], p: Point) -> Vec<Gap> {
        // The ends that meet nothing, each with the side it is the end of.
        let loose: Vec<(usize, Source)> = self
            .edges
            .iter()
            .flat_map(|edge| edge.ends.map(|node| (node, edge.source)))
            .filter(|(node, _)| self.degree[*node] == 1)
            .collect();
        // What each could have been meant to meet: the two loose ends
        // nearest it, and the nearest point of a piece that is not its own.
        let mut tried: Vec<Gap> = Vec::new();
        for (n, &(node, end_of)) in loose.iter().enumerate() {
            let from = self.nodes[node];
            let mut others: Vec<usize> = (0..loose.len()).filter(|&m| m != n).collect();
            others.sort_by(|&x, &y| from.dist(self.nodes[loose[x].0]).total_cmp(&from.dist(self.nodes[loose[y].0])));
            for &m in others.iter().take(2) {
                let to = self.nodes[loose[m].0];
                if !tried.iter().any(|gap| gap.onto_end && gap.from == to && gap.to == from) {
                    tried.push(Gap { from, to, end_of, onto: loose[m].1, onto_end: true });
                }
            }
            let beside = self.edges.iter().filter(|edge| !edge.ends.contains(&node)).map(|edge| (nearest(&edge.shape, from), edge.source));
            if let Some((to, onto)) = beside.min_by(|x, y| from.dist(x.0).total_cmp(&from.dist(y.0))) {
                if !loose.iter().any(|(other, _)| self.nodes[*other].dist(to) <= self.tol) {
                    tried.push(Gap { from, to, end_of, onto, onto_end: false });
                }
            }
        }
        tried.sort_by(|x, y| x.width().total_cmp(&y.width()));
        tried.truncate(400);

        // With the first so many of them drawn in as lines: the ones that
        // then bound the area `p` is in.
        let closed = |count: usize| -> Option<Vec<Gap>> {
            let lines: Vec<Entity> = tried[..count].iter().map(|gap| Entity::Line { a: gap.from, b: gap.to }).collect();
            let mut all = objects.to_vec();
            all.extend(lines.iter().enumerate().map(|(k, line)| (BRIDGES + k, line)));
            let map = Map::of(&all);
            let area = map.area_at(p).ok()?;
            let mut across: Vec<usize> = area.pieces().filter(|piece| piece.source.object >= BRIDGES).map(|piece| piece.source.object - BRIDGES).collect();
            across.sort();
            across.dedup();
            Some(across.into_iter().map(|k| tried[k]).collect())
        };
        if tried.is_empty() || closed(tried.len()).is_none() {
            return Vec::new();
        }
        // More lines never open an area again, so the fewest that close it
        // are found by halving.
        let (mut too_few, mut enough) = (0, tried.len());
        while enough - too_few > 1 {
            let middle = (too_few + enough) / 2;
            if closed(middle).is_some() { enough = middle } else { too_few = middle }
        }
        closed(enough).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Vertex;
    use std::f64::consts::PI;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: p(x0, y0), b: p(x1, y1) }
    }

    fn circle(x: f64, y: f64, radius: f64) -> Entity {
        Entity::Circle { center: p(x, y), radius }
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::straight(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], true)
    }

    fn map(shapes: &[Entity]) -> Map {
        let numbered: Vec<(usize, &Entity)> = shapes.iter().enumerate().collect();
        Map::of(&numbered)
    }

    fn area_at(shapes: &[Entity], at: Point) -> Result<Area, Miss> {
        map(shapes).area_at(at).cloned()
    }

    fn gaps(shapes: &[Entity], at: Point) -> Vec<Gap> {
        let numbered: Vec<(usize, &Entity)> = shapes.iter().enumerate().collect();
        Map::of(&numbered).gaps(&numbered, at)
    }

    /// The objects an area lies between, and which way round each is gone.
    fn round(area: &Area) -> Vec<(usize, bool)> {
        let mut ways: Vec<(usize, bool)> = area.pieces().map(|piece| (piece.source.object, piece.forward)).collect();
        ways.sort();
        ways.dedup();
        ways
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * (1.0 + b.abs())
    }

    #[test]
    fn a_closed_outline_shuts_in_one_area_and_a_circle_in_it_is_a_hole() {
        let shapes = [rect(0.0, 0.0, 40.0, 20.0), circle(10.0, 10.0, 4.0)];
        let plate = area_at(&shapes, p(30.0, 10.0)).unwrap();
        assert!(near(plate.size(), 800.0 - PI * 16.0), "{}", plate.size());
        // the outline counterclockwise, the way the rectangle was drawn, and the circle clockwise
        assert_eq!(round(&plate), [(0, true), (1, false)]);
        assert_eq!(plate.loops.len(), 2);
        assert_eq!(plate.loops[0].iter().map(|piece| piece.source.side).collect::<Vec<_>>().len(), 4);
        assert!(plate.holds(p(30.0, 10.0)) && plate.holds(p(1.0, 1.0)));
        assert!(!plate.holds(p(10.0, 10.0)) && !plate.holds(p(50.0, 10.0)));
        // inside the circle is an area of its own
        let disc = area_at(&shapes, p(11.0, 9.0)).unwrap();
        assert!(near(disc.size(), PI * 16.0));
        assert_eq!(round(&disc), [(1, true)]);
        // and outside the rectangle is none
        assert_eq!(area_at(&shapes, p(50.0, 10.0)), Err(Miss::Open));
        assert_eq!(area_at(&shapes, p(40.0, 10.0)), Err(Miss::On(Source { object: 0, side: 1 })));
    }

    #[test]
    fn lines_that_cross_and_run_on_shut_in_what_is_between_them() {
        // like a # : the square in the middle is the only area
        let shapes = [line(0.0, 10.0, 40.0, 10.0), line(0.0, 30.0, 40.0, 30.0), line(10.0, 0.0, 10.0, 40.0), line(30.0, 0.0, 30.0, 40.0)];
        let middle = area_at(&shapes, p(20.0, 20.0)).unwrap();
        assert!(near(middle.size(), 400.0));
        assert_eq!(middle.loops.len(), 1);
        let corners: Vec<Point> = middle.loops[0].iter().map(|piece| piece.a).collect();
        for corner in [p(10.0, 10.0), p(30.0, 10.0), p(30.0, 30.0), p(10.0, 30.0)] {
            assert!(corners.contains(&corner), "{corners:?}");
        }
        // the first line is gone along the way it was drawn, the second against it
        assert_eq!(round(&middle), [(0, true), (1, false), (2, false), (3, true)]);
        assert_eq!(map(&shapes).areas().len(), 1);
        assert_eq!(area_at(&shapes, p(5.0, 5.0)), Err(Miss::Open));
    }

    #[test]
    fn lines_and_arcs_that_meet_end_to_end_close_an_area() {
        // a slot drawn as two lines and two half circles
        let shapes = [
            line(0.0, 0.0, 20.0, 0.0),
            Entity::arc(p(20.0, 5.0), 5.0, 270.0, 90.0),
            line(20.0, 10.0, 0.0, 10.0),
            Entity::arc(p(0.0, 5.0), 5.0, 90.0, 270.0),
        ];
        let slot = area_at(&shapes, p(10.0, 5.0)).unwrap();
        assert!(near(slot.size(), 200.0 + PI * 25.0), "{}", slot.size());
        assert!(slot.holds(p(24.0, 5.0)) && !slot.holds(p(26.0, 5.0)));
        assert_eq!(round(&slot), [(0, true), (1, true), (2, true), (3, true)]);
    }

    #[test]
    fn outlines_that_overlap_make_an_area_of_each_part() {
        let shapes = [rect(0.0, 0.0, 30.0, 20.0), rect(20.0, 10.0, 50.0, 40.0)];
        let sizes: Vec<f64> = [p(5.0, 5.0), p(25.0, 15.0), p(40.0, 30.0)].iter().map(|at| area_at(&shapes, *at).unwrap().size()).collect();
        assert!(near(sizes[0], 600.0 - 100.0) && near(sizes[1], 100.0) && near(sizes[2], 900.0 - 100.0), "{sizes:?}");
        // the first alone: its own sides the way it was drawn, the other's against
        assert_eq!(round(&area_at(&shapes, p(5.0, 5.0)).unwrap()), [(0, true), (1, false)]);
        assert_eq!(round(&area_at(&shapes, p(25.0, 15.0)).unwrap()), [(0, true), (1, true)]);
        assert_eq!(round(&area_at(&shapes, p(40.0, 30.0)).unwrap()), [(0, false), (1, true)]);
    }

    #[test]
    fn what_is_inside_a_hole_is_left_out_with_it() {
        // a ring in a plate, and a small circle in the ring
        let shapes = [rect(0.0, 0.0, 60.0, 40.0), circle(30.0, 20.0, 15.0), circle(30.0, 20.0, 5.0)];
        let plate = area_at(&shapes, p(5.0, 5.0)).unwrap();
        assert!(near(plate.size(), 2400.0 - PI * 225.0));
        assert_eq!(round(&plate), [(0, true), (1, false)]);
        let ring = area_at(&shapes, p(40.0, 20.0)).unwrap();
        assert!(near(ring.size(), PI * 200.0));
        assert_eq!(round(&ring), [(1, true), (2, false)]);
        assert_eq!(map(&shapes).areas().len(), 3);
    }

    #[test]
    fn ends_that_stick_out_and_lines_between_shapes_bound_nothing() {
        // a line from the edge into the plate, a circle, and a line from the circle to the edge
        let shapes = [rect(0.0, 0.0, 60.0, 40.0), line(0.0, 20.0, 10.0, 20.0), circle(30.0, 20.0, 5.0), line(35.0, 20.0, 60.0, 20.0)];
        let plate = area_at(&shapes, p(5.0, 5.0)).unwrap();
        assert!(near(plate.size(), 2400.0 - PI * 25.0), "{}", plate.size());
        assert_eq!(round(&plate), [(0, true), (2, false)]);
        assert_eq!(plate.loops.len(), 2);
        // the same area either side of the lines
        assert!(plate.holds(p(5.0, 25.0)) && plate.holds(p(50.0, 25.0)) && !plate.holds(p(30.0, 20.0)));
        assert_eq!(map(&shapes).areas().len(), 2);
    }

    #[test]
    fn a_circle_that_touches_a_line_is_not_cut_open_by_it() {
        // the circle stands on the bottom edge of the plate
        let shapes = [rect(0.0, 0.0, 60.0, 40.0), circle(30.0, 10.0, 10.0)];
        let plate = area_at(&shapes, p(5.0, 30.0)).unwrap();
        assert!(near(plate.size(), 2400.0 - PI * 100.0), "{}", plate.size());
        let disc = area_at(&shapes, p(30.0, 10.0)).unwrap();
        assert!(near(disc.size(), PI * 100.0), "{}", disc.size());
        // in the corner beside the touching point, under the circle
        assert!(plate.holds(p(22.0, 1.0)) && plate.holds(p(38.0, 1.0)));
    }

    #[test]
    fn lines_drawn_over_each_other_count_once() {
        let shapes = [rect(0.0, 0.0, 40.0, 20.0), line(0.0, 0.0, 40.0, 0.0), line(10.0, 0.0, 25.0, 0.0), circle(20.0, 10.0, 5.0), circle(20.0, 10.0, 5.0)];
        let plate = area_at(&shapes, p(5.0, 5.0)).unwrap();
        assert!(near(plate.size(), 800.0 - PI * 25.0), "{}", plate.size());
        assert_eq!(map(&shapes).areas().len(), 2);
    }

    #[test]
    fn rounded_corners_and_a_crossing_outline_as_on_the_bracket() {
        // a strap with two rounded corners, and a leg at 45 degrees across its left end
        let strap = Entity::Polyline {
            verts: vec![
                Vertex { p: p(-6.0, -6.0), bulge: 0.0 },
                Vertex { p: p(56.0, -6.0), bulge: 0.41421356237309503 },
                Vertex { p: p(60.0, -2.0), bulge: 0.0 },
                Vertex { p: p(60.0, 2.0), bulge: 0.41421356237309503 },
                Vertex { p: p(56.0, 6.0), bulge: 0.0 },
                Vertex { p: p(-6.0, 6.0), bulge: 0.0 },
            ],
            closed: true,
        };
        let turn = |x: f64, y: f64| p((x - y) * std::f64::consts::FRAC_1_SQRT_2, (x + y) * std::f64::consts::FRAC_1_SQRT_2);
        let leg = Entity::straight(vec![turn(-6.0, -6.0), turn(66.0, -6.0), turn(66.0, 6.0), turn(-6.0, 6.0)], true);
        let shapes = [strap, circle(46.0, 0.0, 4.0), leg];
        let hatched = area_at(&shapes, p(30.0, 3.0)).unwrap();
        // the strap the way it was drawn, the leg against, and the hole
        assert_eq!(round(&hatched), [(0, true), (1, false), (2, false)]);
        // from the edge of the leg, x - y = 6 root 2, to the end of the strap: a
        // trapezium to x = 60, less the corners left off by the rounding and the hole
        let root = 6.0 * std::f64::consts::SQRT_2;
        let expected = 12.0 * (60.0 - root) - 2.0 * (16.0 - PI * 4.0) - PI * 16.0;
        assert!(near(hatched.size(), expected), "{} {expected}", hatched.size());
        assert!(!hatched.holds(p(46.0, 1.0)) && !hatched.holds(p(3.0, 0.0)) && hatched.holds(p(59.0, 0.0)));
    }

    #[test]
    fn an_outline_with_a_gap_shuts_nothing_in_and_the_gap_is_found() {
        // four lines round a square, the last stopping half a unit short of the first
        let shapes = [line(0.0, 0.0, 40.0, 0.0), line(40.0, 0.0, 40.0, 30.0), line(40.0, 30.0, 0.0, 30.0), line(0.0, 30.0, 0.0, 0.5)];
        assert_eq!(area_at(&shapes, p(20.0, 15.0)), Err(Miss::Open));
        let found = gaps(&shapes, p(20.0, 15.0));
        assert_eq!(found.len(), 1, "{found:?}");
        let ends = [found[0].from, found[0].to];
        assert!(ends.contains(&p(0.0, 0.5)) && ends.contains(&p(0.0, 0.0)), "{found:?}");
        assert_eq!(found[0].width(), 0.5);
        assert!(found[0].onto_end);
        // a point outside it has nothing round it, gap or no gap
        assert_eq!(gaps(&shapes, p(60.0, 15.0)), []);
    }

    #[test]
    fn a_line_that_stops_short_of_another_leaves_a_gap_to_it() {
        // the top line stops 2 short of the right side, which runs on past it
        let shapes = [line(0.0, 0.0, 40.0, 0.0), line(40.0, -10.0, 40.0, 40.0), line(38.0, 30.0, 0.0, 30.0), line(0.0, 30.0, 0.0, 0.0)];
        let found = gaps(&shapes, p(20.0, 15.0));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].from, found[0].to), (p(38.0, 30.0), p(40.0, 30.0)));
        assert_eq!((found[0].end_of.object, found[0].onto.object, found[0].onto_end), (2, 1, false));
    }

    #[test]
    fn of_several_gaps_those_round_the_point_are_given() {
        // two squares side by side that share a wall; each has a gap in its outer wall
        let shapes = [
            line(0.0, 0.0, 20.0, 0.0),
            line(20.0, 0.0, 40.0, 0.0),
            line(40.0, 0.0, 40.0, 9.0),
            line(40.0, 10.0, 40.0, 20.0),
            line(40.0, 20.0, 0.0, 20.0),
            line(0.0, 20.0, 0.0, 12.0),
            line(0.0, 9.0, 0.0, 0.0),
            line(20.0, 0.0, 20.0, 20.0),
        ];
        let left = gaps(&shapes, p(10.0, 10.0));
        assert_eq!(left.iter().map(Gap::width).collect::<Vec<_>>(), [3.0], "{left:?}");
        let right = gaps(&shapes, p(30.0, 10.0));
        assert_eq!(right.iter().map(Gap::width).collect::<Vec<_>>(), [1.0], "{right:?}");
    }
}
