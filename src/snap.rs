//! Object snaps: the exact point of the drawing that pointing near it means.
//!
//! `find` is given where the mouse is (or a typed point standing in for it),
//! how far it may reach, and the kinds of snap wanted. It answers with a
//! point worked out from the geometry itself, never from the mouse: a stored
//! end, the middle of two stored ends, a centre, where two shapes meet, the
//! foot of a perpendicular, where a tangent touches. Only `nearest` depends
//! on where the mouse is, and it too lies on the object.

use crate::drawing::{Drawing, Entity};
use crate::geom::{Bounds, Point, angle_in_sweep, sweep};
use crate::intersect::{circle_of, crossings, slack};

/// A kind of object snap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// An end of a line or arc, a vertex of a polyline.
    End,
    /// Half way along a line, an arc or a side of a polyline.
    Mid,
    /// The centre of a circle, an arc or an arc side of a polyline.
    Center,
    /// Where two lines, arcs, circles or sides meet.
    Intersection,
    /// Where a line from the last point given meets the object squarely.
    Perpendicular,
    /// Where a line from the last point given touches a circle or arc.
    Tangent,
    /// The point of the object nearest the mouse.
    Nearest,
}

impl Mode {
    /// Every kind, in the order they are listed and, among snaps equally
    /// near the mouse, preferred.
    pub const ALL: [Mode; 7] = [
        Mode::End,
        Mode::Mid,
        Mode::Center,
        Mode::Intersection,
        Mode::Perpendicular,
        Mode::Tangent,
        Mode::Nearest,
    ];

    /// The word typed for it and shown beside its marker.
    pub fn name(self) -> &'static str {
        match self {
            Mode::End => "end",
            Mode::Mid => "mid",
            Mode::Center => "cen",
            Mode::Intersection => "int",
            Mode::Perpendicular => "per",
            Mode::Tangent => "tan",
            Mode::Nearest => "nea",
        }
    }

    /// The kind named by a typed word, short or in full.
    pub fn parse(word: &str) -> Option<Mode> {
        Some(match word.to_ascii_lowercase().as_str() {
            "end" | "endp" | "endpoint" => Mode::End,
            "mid" | "midpoint" => Mode::Mid,
            "cen" | "center" | "centre" => Mode::Center,
            "int" | "intersection" => Mode::Intersection,
            "per" | "perp" | "perpendicular" => Mode::Perpendicular,
            "tan" | "tangent" => Mode::Tangent,
            "nea" | "near" | "nearest" => Mode::Nearest,
            _ => return None,
        })
    }

    fn bit(self) -> u8 {
        1 << Mode::ALL.iter().position(|&m| m == self).unwrap_or(0)
    }
}

/// A set of snap kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes(u8);

impl Modes {
    pub const NONE: Modes = Modes(0);
    pub const ALL: Modes = Modes(0x7f);

    /// The ones a new drawing starts with: end, mid, cen and int. The other
    /// three answer wherever the mouse touches an object, so they are left
    /// to be asked for.
    pub fn usual() -> Modes {
        Modes::NONE.with(Mode::End).with(Mode::Mid).with(Mode::Center).with(Mode::Intersection)
    }

    pub fn only(mode: Mode) -> Modes {
        Modes::NONE.with(mode)
    }

    pub fn with(self, mode: Mode) -> Modes {
        Modes(self.0 | mode.bit())
    }

    pub fn without(self, mode: Mode) -> Modes {
        Modes(self.0 & !mode.bit())
    }

    pub fn contains(self, mode: Mode) -> bool {
        self.0 & mode.bit() != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The names of the kinds in the set: `end mid cen int`.
    pub fn names(self) -> String {
        let names: Vec<&str> = Mode::ALL.iter().filter(|&&m| self.contains(m)).map(|m| m.name()).collect();
        names.join(" ")
    }
}

/// A snap found: its kind and the exact point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub mode: Mode,
    pub point: Point,
}

/// The point a fraction `t` of the way from `a` to `b`. A line that is
/// exactly level or upright keeps its Y or X to the last bit.
fn along(a: Point, b: Point, t: f64) -> Point {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
    }
}

/// The middle of the side from `a` to `b` with the given bulge (0 for a
/// straight side): the middle of the chord, moved out by the height of the
/// arc. No trigonometry, so a half circle between round points has a round
/// middle.
fn side_middle(a: Point, b: Point, bulge: f64) -> Point {
    let (cx, cy) = (b.x - a.x, b.y - a.y);
    Point::new((a.x + b.x) / 2.0 + bulge * cy / 2.0, (a.y + b.y) / 2.0 - bulge * cx / 2.0)
}

/// Whether `p`, a point of the circle `shape` lies on, is on `shape` itself.
fn on_round(shape: &Entity, p: Point) -> bool {
    match shape {
        Entity::Arc { center, start, end, .. } => angle_in_sweep(center.angle_to(p), *start, *end),
        _ => true,
    }
}

/// Of `points`, the one nearest `to`; of two equally near, the first.
fn closest(points: impl IntoIterator<Item = Point>, to: Point) -> Option<Point> {
    let mut best: Option<(Point, f64)> = None;
    for p in points {
        let d = to.dist(p);
        if d.is_finite() && best.is_none_or(|(_, nearest)| d < nearest) {
            best = Some((p, d));
        }
    }
    best.map(|(p, _)| p)
}

/// Where a line from `from` meets `shape` squarely: the foot on a line, if
/// it is not off the end; on a circle or arc the points on the near side
/// and the far side that the arc has. `from` itself is left out: from a
/// point of the object the perpendicular has no length.
fn perpendiculars(shape: &Entity, from: Point) -> Vec<Point> {
    let mut feet = Vec::new();
    match shape {
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let len2 = ux * ux + uy * uy;
            let t = ((from.x - a.x) * ux + (from.y - a.y) * uy) / len2;
            if len2 > 0.0 && (0.0..=1.0).contains(&t) {
                // Straight above or beside a level or upright line, exactly.
                feet.push(if uy == 0.0 {
                    Point::new(from.x, a.y)
                } else if ux == 0.0 {
                    Point::new(a.x, from.y)
                } else {
                    along(*a, *b, t)
                });
            }
        }
        _ => {
            if let Some((center, r)) = circle_of(shape) {
                let (dx, dy) = (from.x - center.x, from.y - center.y);
                let d = dx.hypot(dy);
                if d > 0.0 {
                    let (ox, oy) = (r * dx / d, r * dy / d);
                    feet.push(Point::new(center.x + ox, center.y + oy));
                    feet.push(Point::new(center.x - ox, center.y - oy));
                }
            }
        }
    }
    feet.retain(|p| on_round(shape, *p) && *p != from);
    feet
}

/// Where a line from `from` touches the circle or arc `shape`: two points
/// from outside the circle, as far as an arc has them; none from on or
/// inside it, and none for anything straight.
fn tangents(shape: &Entity, from: Point) -> Vec<Point> {
    let Some((center, r)) = circle_of(shape) else { return Vec::new() };
    let (dx, dy) = (from.x - center.x, from.y - center.y);
    let d2 = dx * dx + dy * dy;
    let l2 = d2 - r * r;
    if !(l2 > 0.0 && r > 0.0) {
        return Vec::new();
    }
    // The tangent is `l` long. Each touching point is r/d of the way out
    // towards `from`, turned by the angle whose cosine is r/d.
    let l = l2.sqrt();
    let at = |sign: f64| {
        Point::new(center.x + r * (r * dx - sign * l * dy) / d2, center.y + r * (r * dy + sign * l * dx) / d2)
    };
    let mut touching = vec![at(1.0), at(-1.0)];
    touching.retain(|p| on_round(shape, *p) && *p != from);
    touching
}

/// The point of `shape` nearest `cursor`.
fn nearest(shape: &Entity, cursor: Point) -> Option<Point> {
    match shape {
        Entity::Line { a, b } => {
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let len2 = ux * ux + uy * uy;
            if len2 == 0.0 {
                return Some(*a);
            }
            let t = ((cursor.x - a.x) * ux + (cursor.y - a.y) * uy) / len2;
            Some(if !(t > 0.0 && t < 1.0) {
                along(*a, *b, t)
            } else if uy == 0.0 {
                Point::new(cursor.x, a.y)
            } else if ux == 0.0 {
                Point::new(a.x, cursor.y)
            } else {
                along(*a, *b, t)
            })
        }
        Entity::Circle { center, radius } | Entity::Arc { center, radius, .. } => {
            let (dx, dy) = (cursor.x - center.x, cursor.y - center.y);
            let d = dx.hypot(dy);
            let out = Point::new(center.x + radius * dx / d, center.y + radius * dy / d);
            if d > 0.0 && on_round(shape, out) {
                return Some(out);
            }
            // Off the swept part of an arc, its nearer end.
            let Entity::Arc { from, to, .. } = shape else { return None };
            Some(if cursor.dist(*from) <= cursor.dist(*to) { *from } else { *to })
        }
        Entity::Polyline { .. } | Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => None,
    }
}

/// The ends, middles and centres of `entity`, whose sides are `sides`: the
/// snaps that are a point of the object whatever else is drawn.
fn fixed_points(entity: &Entity, sides: &[Entity], offer: &mut impl FnMut(Mode, Point)) {
    match entity {
        Entity::Line { a, b } => {
            offer(Mode::End, *a);
            offer(Mode::End, *b);
            offer(Mode::Mid, side_middle(*a, *b, 0.0));
        }
        Entity::Arc { center, radius, start, end, from, to } => {
            offer(Mode::End, *from);
            offer(Mode::End, *to);
            offer(Mode::Mid, center.polar(*radius, start + sweep(*start, *end) / 2.0));
        }
        Entity::Polyline { verts, .. } => {
            for v in verts {
                offer(Mode::End, v.p);
            }
            for i in 0..sides.len() {
                offer(Mode::Mid, side_middle(verts[i].p, verts[(i + 1) % verts.len()].p, verts[i].bulge));
            }
        }
        Entity::Circle { .. } | Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => {}
    }
    for side in sides {
        if let Some((center, _)) = circle_of(side) {
            offer(Mode::Center, center);
        }
    }
}

/// The most shapes under the mouse that are tried against each other for
/// intersections: the nearest ones.
const MOST_TO_CROSS: usize = 48;

/// The snaps that are a point to be pointed at: the nearest to the mouse
/// within reach is kept.
struct Pointed {
    cursor: Point,
    reach: f64,
    modes: Modes,
    held: Option<(Snap, f64)>,
}

impl Pointed {
    fn offer(&mut self, mode: Mode, point: Point) {
        if !self.modes.contains(mode) {
            return;
        }
        let d = self.cursor.dist(point);
        if !(d <= self.reach) {
            return;
        }
        // Two snaps on one spot (an end that is also a crossing) are the
        // same distance away but for rounding; then the kind listed first
        // wins, and of two of one kind the one drawn first.
        let same = 1e-6 * self.reach;
        let rank = |m: Mode| m.bit();
        let better = match self.held {
            None => true,
            Some((held, held_d)) => d < held_d - same || (d <= held_d + same && rank(mode) < rank(held.mode)),
        };
        if better {
            self.held = Some((Snap { mode, point }, d));
        }
    }
}

/// The snap for a mouse at `cursor` that reaches `reach` world units, among
/// the kinds in `modes`. `from` is the last point given to the running
/// command, which perpendiculars and tangents come from.
///
/// End, mid, cen and int are points to point at: the nearest one within
/// reach wins. Failing those, the object under the mouse decides, nearest
/// object first: per, then tan, then nea, then the centre of the circle or
/// arc whose outline is pointed at. Objects on layers that are off or
/// frozen take no part; those on locked layers do, and so do the parts of
/// an inserted block that are on the screen.
pub fn find(drawing: &Drawing, cursor: Point, reach: f64, from: Option<Point>, modes: Modes) -> Option<Snap> {
    if modes.is_empty() || !(reach > 0.0) || !(cursor.x.is_finite() && cursor.y.is_finite()) {
        return None;
    }
    let mut pointed = Pointed { cursor, reach, modes, held: None };
    // The lines, arcs and circles within reach, polylines side by side.
    let mut near: Vec<(Entity, f64)> = Vec::new();
    // What is not on the screen cannot be pointed at, and a dimension
    // has no point of its own to give: it is on the points of others.
    // Nor has a text: its strokes are letters, not ends and middles. The
    // shapes among the parts of an inserted block are pointed at like
    // those of the drawing, where the block puts them.
    for entity in drawing.shapes() {
        let sides = entity.sides();
        fixed_points(&entity, &sides, &mut |mode, point| pointed.offer(mode, point));
        for side in sides {
            let d = side.distance_to(cursor);
            if d <= reach {
                near.push((side, d));
            }
        }
    }
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    if modes.contains(Mode::Intersection) {
        // Every pair is tried, so a view zoomed out until thousands of
        // objects are under the mouse would stall. Past the nearest few
        // dozen nothing can be pointed at anyway.
        let crowd = &near[..near.len().min(MOST_TO_CROSS)];
        for (i, (a, _)) in crowd.iter().enumerate() {
            for (b, _) in &crowd[i + 1..] {
                for p in crossings(a, b) {
                    pointed.offer(Mode::Intersection, p);
                }
            }
        }
    }
    if let Some((snap, _)) = pointed.held {
        return Some(snap);
    }

    for mode in [Mode::Perpendicular, Mode::Tangent, Mode::Nearest, Mode::Center] {
        if !modes.contains(mode) {
            continue;
        }
        for (shape, _) in &near {
            // Of two on one object, the one on the side the mouse is.
            let point = match mode {
                Mode::Perpendicular => from.and_then(|from| closest(perpendiculars(shape, from), cursor)),
                Mode::Tangent => from.and_then(|from| closest(tangents(shape, from), cursor)),
                Mode::Nearest => nearest(shape, cursor),
                _ => circle_of(shape).map(|(center, _)| center),
            };
            if let Some(point) = point.filter(|p| p.x.is_finite() && p.y.is_finite()) {
                return Some(Snap { mode, point });
            }
        }
    }
    None
}

/// The point of kind `mode` nearest `to`, wherever in the drawing it is.
/// This is what a snap word before a typed point means: no reach in pixels
/// comes into it, so a script draws the same thing at any zoom. Of two
/// points equally near, the one of the object drawn first.
///
/// `end`, `mid`, `cen` and `int` choose among all such points of the
/// drawing; for `cen` that is the nearest centre, not the centre of the
/// nearest outline. `per` and `tan` choose among the points where a line
/// from `from` meets any object squarely or touches any circle or arc.
/// `nea` is the nearest point of any object. Objects on layers that are off
/// or frozen take no part; those on locked layers do.
pub fn nearest_of(drawing: &Drawing, mode: Mode, to: Point, from: Option<Point>) -> Option<Point> {
    if !(to.x.is_finite() && to.y.is_finite()) {
        return None;
    }
    let mut found: Vec<Point> = Vec::new();
    let mut shapes: Vec<Entity> = Vec::new();
    for entity in drawing.shapes() {
        let sides = entity.sides();
        fixed_points(&entity, &sides, &mut |kind, point| {
            if kind == mode {
                found.push(point);
            }
        });
        shapes.extend(sides);
    }
    match mode {
        Mode::End | Mode::Mid | Mode::Center => {}
        Mode::Intersection => {
            // Every pair whose boxes meet.
            let boxes: Vec<Bounds> = shapes.iter().map(Entity::bounds).collect();
            for (i, a) in shapes.iter().enumerate() {
                for (j, b) in shapes.iter().enumerate().skip(i + 1) {
                    let tol = slack(a, b);
                    let (p, q) = (boxes[i], boxes[j]);
                    let apart = p.max.x + tol < q.min.x
                        || q.max.x + tol < p.min.x
                        || p.max.y + tol < q.min.y
                        || q.max.y + tol < p.min.y;
                    if !apart {
                        found.extend(crossings(a, b));
                    }
                }
            }
        }
        Mode::Perpendicular => found.extend(shapes.iter().flat_map(|s| from.map_or(Vec::new(), |from| perpendiculars(s, from)))),
        Mode::Tangent => found.extend(shapes.iter().flat_map(|s| from.map_or(Vec::new(), |from| tangents(s, from)))),
        Mode::Nearest => found.extend(shapes.iter().filter_map(|s| nearest(s, to))),
    }
    closest(found, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Vertex;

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

    fn drawing(entities: Vec<Entity>) -> Drawing {
        Drawing::of(entities)
    }

    /// The snap of one kind for a mouse at `x, y` that reaches 2 units.
    fn one(d: &Drawing, mode: Mode, x: f64, y: f64, from: Option<Point>) -> Option<Point> {
        let snap = find(d, p(x, y), 2.0, from, Modes::only(mode))?;
        assert_eq!(snap.mode, mode);
        Some(snap.point)
    }

    /// The slot of examples/plate.cmd.
    fn slot() -> Entity {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)], closed: true }
    }

    #[test]
    fn names_read_back_and_sets_list_them_in_order() {
        for mode in Mode::ALL {
            assert_eq!(Mode::parse(mode.name()), Some(mode));
        }
        assert_eq!(Mode::parse("ENDPOINT"), Some(Mode::End));
        assert_eq!(Mode::parse("centre"), Some(Mode::Center));
        assert_eq!(Mode::parse("perp"), Some(Mode::Perpendicular));
        assert_eq!(Mode::parse("near"), Some(Mode::Nearest));
        assert_eq!(Mode::parse("e"), None);
        assert_eq!(Mode::parse(""), None);
        assert_eq!(Modes::usual().names(), "end mid cen int");
        assert_eq!(Modes::ALL.names(), "end mid cen int per tan nea");
        assert_eq!(Modes::NONE.with(Mode::Nearest).with(Mode::End).names(), "end nea");
        assert!(Modes::NONE.is_empty() && !Modes::only(Mode::Tangent).is_empty());
        assert!(Mode::ALL.iter().all(|&m| Modes::ALL.contains(m)));
        assert!(!Modes::usual().contains(Mode::Nearest));
    }

    #[test]
    fn end_gives_the_stored_end_whatever_the_mouse_is_on() {
        // ends with digits to spare: what comes back is the stored value, bit for bit
        let (a, b) = (p(0.1 + 0.2, 1.0 / 3.0), p(40.0 * 60f64.to_radians().sin(), -7.25));
        let d = drawing(vec![Entity::Line { a, b }]);
        assert_eq!(one(&d, Mode::End, 0.9, 1.4, None), Some(a));
        assert_eq!(one(&d, Mode::End, b.x - 1.3, b.y + 0.2, None), Some(b));
        // just out of reach, and with nothing drawn
        assert_eq!(one(&d, Mode::End, a.x + 2.01, a.y, None), None);
        assert_eq!(one(&Drawing::default(), Mode::End, 0.0, 0.0, None), None);
        // of two ends within reach, the nearer
        let short = drawing(vec![line(0.0, 0.0, 1.0, 0.0)]);
        assert_eq!(one(&short, Mode::End, 0.4, 0.5, None), Some(p(0.0, 0.0)));
        assert_eq!(one(&short, Mode::End, 0.6, 0.5, None), Some(p(1.0, 0.0)));
    }

    #[test]
    fn the_ends_of_an_arc_are_its_stored_ends() {
        let d = drawing(vec![arc(120.0, -62.5, 32.5, 22.619864948040426, 157.38013505195957)]);
        let Entity::Arc { center, radius, start, end, .. } = d.entities[0] else { unreachable!() };
        assert_eq!(one(&d, Mode::End, 150.5, -49.0, None), Some(center.polar(radius, start)));
        assert_eq!(one(&d, Mode::End, 89.0, -50.5, None), Some(center.polar(radius, end)));
        // an end that was trimmed onto 30,-40, where the angle alone would put it a hair off
        let o = p(0.0, 0.0);
        let (start, end) = (o.angle_to(p(30.0, 40.0)), o.angle_to(p(30.0, -40.0)));
        assert_ne!(o.polar(50.0, end), p(30.0, -40.0));
        let d = drawing(vec![Entity::Arc { center: o, radius: 50.0, start, end, from: p(30.0, 40.0), to: p(30.0, -40.0) }]);
        assert_eq!(one(&d, Mode::End, 30.5, -40.5, None), Some(p(30.0, -40.0)));
        assert_eq!(one(&d, Mode::End, 30.5, 40.5, None), Some(p(30.0, 40.0)));
        // off the swept part, the nearest point of the arc is that end
        assert_eq!(one(&d, Mode::Nearest, 31.0, -40.0, None), Some(p(30.0, -40.0)));
        // a quarter circle between round points has round ends and a middle on the diagonal
        let quarter = drawing(vec![arc(10.0, 20.0, 5.0, 0.0, 90.0)]);
        assert_eq!(one(&quarter, Mode::End, 15.5, 20.5, None), Some(p(15.0, 20.0)));
        assert_eq!(one(&quarter, Mode::End, 10.5, 25.5, None), Some(p(10.0, 25.0)));
        let h = 5.0 * std::f64::consts::FRAC_1_SQRT_2;
        assert_eq!(one(&quarter, Mode::Mid, 14.0, 24.0, None), Some(p(10.0 + h, 20.0 + h)));
        // the long way round: the middle of an arc from 90 to 0 degrees is at 225
        let most = drawing(vec![arc(0.0, 0.0, 10.0, 90.0, 0.0)]);
        assert_eq!(one(&most, Mode::Mid, -7.5, -7.5, None), Some(p(0.0, 0.0).polar(10.0, 225.0)));
        // a circle has no ends and no middle
        let round = drawing(vec![circle(0.0, 0.0, 5.0)]);
        assert_eq!(one(&round, Mode::End, 5.0, 0.0, None), None);
        assert_eq!(one(&round, Mode::Mid, 0.0, 5.0, None), None);
    }

    #[test]
    fn mid_is_half_way_between_the_stored_ends() {
        let d = drawing(vec![line(0.0, 0.0, 60.0, 0.0), line(1.0, 10.0, 4.0, 15.0)]);
        assert_eq!(one(&d, Mode::Mid, 31.0, 1.5, None), Some(p(30.0, 0.0)));
        assert_eq!(one(&d, Mode::Mid, 2.0, 12.0, None), Some(p(2.5, 12.5)));
        assert_eq!(one(&d, Mode::Mid, 10.0, 0.5, None), None, "on the line but far from its middle");
    }

    #[test]
    fn a_polyline_snaps_at_its_vertices_side_middles_and_arc_centres() {
        let d = drawing(vec![slot()]);
        assert_eq!(one(&d, Mode::End, 150.8, 16.2, None), Some(p(150.0, 17.0)));
        assert_eq!(one(&d, Mode::End, 89.0, 34.0, None), Some(p(90.0, 33.0)));
        // straight sides, the closing arc included
        assert_eq!(one(&d, Mode::Mid, 120.5, 17.5, None), Some(p(120.0, 17.0)));
        assert_eq!(one(&d, Mode::Mid, 119.0, 33.0, None), Some(p(120.0, 33.0)));
        // the round ends: their middles are exactly 8 out from the centres
        assert_eq!(one(&d, Mode::Mid, 157.0, 25.5, None), Some(p(158.0, 25.0)));
        assert_eq!(one(&d, Mode::Mid, 82.5, 24.0, None), Some(p(82.0, 25.0)));
        assert_eq!(one(&d, Mode::Center, 150.5, 24.0, None), Some(p(150.0, 25.0)));
        assert_eq!(one(&d, Mode::Center, 91.0, 26.0, None), Some(p(90.0, 25.0)));
        // an arc side that turns clockwise swells the other way
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let dip = drawing(vec![Entity::Polyline { verts: vec![v(0.0, 0.0, -1.0), v(10.0, 0.0, 0.0)], closed: false }]);
        assert_eq!(one(&dip, Mode::Mid, 5.0, 4.0, None), Some(p(5.0, 5.0)));
        // an open polyline has no side back to its start
        let open = drawing(vec![Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], false)]);
        assert_eq!(one(&open, Mode::Mid, 5.0, 5.0, None), None);
        assert_eq!(one(&open, Mode::Mid, 10.0, 5.5, None), Some(p(10.0, 5.0)));
    }

    #[test]
    fn centre_answers_at_the_centre_and_along_the_outline() {
        let d = drawing(vec![circle(30.0, 40.0, 12.5), arc(-20.0, 0.0, 8.0, 90.0, 180.0)]);
        assert_eq!(one(&d, Mode::Center, 31.0, 39.0, None), Some(p(30.0, 40.0)));
        // pointing at the outline also gives the centre, however far away it is
        assert_eq!(one(&d, Mode::Center, 30.0, 53.0, None), Some(p(30.0, 40.0)));
        assert_eq!(one(&d, Mode::Center, 42.0, 41.0, None), Some(p(30.0, 40.0)));
        assert_eq!(one(&d, Mode::Center, -25.5, 5.5, None), Some(p(-20.0, 0.0)));
        // inside the circle but near neither its centre nor its outline
        assert_eq!(one(&d, Mode::Center, 36.0, 40.0, None), None);
        // off the swept part of the arc
        assert_eq!(one(&d, Mode::Center, -14.0, -5.0, None), None);
        // lines have no centre
        assert_eq!(one(&drawing(vec![line(0.0, 0.0, 9.0, 0.0)]), Mode::Center, 4.5, 0.0, None), None);
    }

    #[test]
    fn intersection_is_where_two_shapes_meet() {
        let d = drawing(vec![
            line(0.0, 0.0, 10.0, 10.0),
            line(0.0, 10.0, 10.0, 0.0),
            circle(40.0, 0.0, 5.0),
            line(30.0, 3.0, 50.0, 3.0),
            circle(46.0, 0.0, 5.0),
        ]);
        assert_eq!(one(&d, Mode::Intersection, 5.5, 4.5, None), Some(p(5.0, 5.0)));
        // a line across a circle: both crossings, each from near it
        assert_eq!(one(&d, Mode::Intersection, 36.5, 3.5, None), Some(p(36.0, 3.0)));
        assert_eq!(one(&d, Mode::Intersection, 44.4, 2.4, None), Some(p(44.0, 3.0)));
        // two circles
        assert_eq!(one(&d, Mode::Intersection, 43.0, -4.5, None), Some(p(43.0, -4.0)));
        // near one shape only
        assert_eq!(one(&d, Mode::Intersection, 2.0, 2.0, None), None);
        assert_eq!(one(&d, Mode::Intersection, 35.0, 0.0, None), None);
    }

    #[test]
    fn a_crowd_under_the_mouse_still_gives_its_crossing() {
        // 300 lines fanned through 5,5, far more than are tried against each other
        let spokes: Vec<Entity> = (0..300).map(|i| line(5.0 - 50.0, 5.0 - i as f64, 5.0 + 50.0, 5.0 + i as f64)).collect();
        let d = drawing(spokes);
        assert_eq!(one(&d, Mode::Intersection, 5.4, 5.3, None), Some(p(5.0, 5.0)));
    }

    #[test]
    fn level_and_upright_lines_cross_at_exactly_their_own_x_and_y() {
        // coordinates that do not survive being multiplied out and divided back
        let (x, y) = (0.1 + 0.2, 1.0 / 3.0);
        for (level, upright) in [(line(-7.3, y, 11.9, y), line(x, 5.7, x, -2.1)), (line(11.9, y, -7.3, y), line(x, -2.1, x, 5.7))] {
            for d in [drawing(vec![level.clone(), upright.clone()]), drawing(vec![upright.clone(), level.clone()])] {
                assert_eq!(one(&d, Mode::Intersection, 0.5, 0.5, None), Some(p(x, y)));
            }
        }
        // a level line across a circle keeps its Y
        let d = drawing(vec![circle(0.0, 0.0, 5.0), line(-9.0, y, 9.0, y)]);
        let hit = one(&d, Mode::Intersection, 5.0, 0.5, None).unwrap();
        assert_eq!(hit.y, y);
        assert!((hit.x - (25.0 - y * y).sqrt()).abs() < 1e-14);
    }

    #[test]
    fn sides_of_polylines_meet_other_things_and_each_other() {
        let square = Entity::straight(vec![p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0), p(0.0, 20.0)], true);
        let d = drawing(vec![square, line(-5.0, 12.0, 25.0, 12.0), slot()]);
        assert_eq!(one(&d, Mode::Intersection, 20.5, 11.5, None), Some(p(20.0, 12.0)));
        assert_eq!(one(&d, Mode::Intersection, 0.5, 12.5, None), Some(p(0.0, 12.0)));
        // a corner is where two sides meet; it is also an end, which is preferred
        assert_eq!(one(&d, Mode::Intersection, 20.5, 0.5, None), Some(p(20.0, 0.0)));
        let both = Modes::only(Mode::Intersection).with(Mode::End);
        assert_eq!(find(&d, p(20.5, 0.5), 2.0, None, both), Some(Snap { mode: Mode::End, point: p(20.0, 20.0 - 20.0) }));
        // where the slot's straight side runs into its round end, the stored vertex wins
        assert_eq!(find(&d, p(150.3, 17.3), 2.0, None, both), Some(Snap { mode: Mode::End, point: p(150.0, 17.0) }));
    }

    #[test]
    fn a_line_that_touches_a_circle_meets_it_at_one_exact_point() {
        // level lines along the top of circles of awkward sizes: one meeting point, straight above the centre
        for (cx, cy, r) in [(0.0, 0.0, 5.0), (0.1 + 0.2, 1.0 / 3.0, 7.0 / 3.0), (1e3 + 0.7, -2e3, 12.3)] {
            let top = cy + r;
            let d = drawing(vec![circle(cx, cy, r), line(cx - 2.0 * r, top, cx + 3.0 * r, top)]);
            assert_eq!(one(&d, Mode::Intersection, cx + 0.7, top - 0.4, None), Some(p(cx, top)), "{cx} {cy} {r}");
        }
        // two circles that touch, from outside and from inside
        let d = drawing(vec![circle(0.0, 0.0, 5.0), circle(12.0, 0.0, 7.0), circle(3.0, 0.0, 2.0)]);
        assert_eq!(one(&d, Mode::Intersection, 5.5, 0.5, None), Some(p(5.0, 0.0)));
    }

    #[test]
    fn perpendicular_drops_onto_the_object_from_the_last_point() {
        let d = drawing(vec![line(0.0, 0.0, 60.0, 0.0), line(0.0, 0.0, 30.0, 40.0), line(70.0, -5.0, 70.0, 55.0)]);
        let from = Some(p(0.1 + 0.2, 25.0));
        // onto a level line: straight below, wherever along it the mouse is
        assert_eq!(one(&d, Mode::Perpendicular, 44.0, 0.5, from), Some(p(0.1 + 0.2, 0.0)));
        assert_eq!(one(&d, Mode::Perpendicular, 70.5, 3.0, from), Some(p(70.0, 25.0)));
        // onto a sloping one: 3-4-5, from 25,0 the foot is at 9,12
        assert_eq!(one(&d, Mode::Perpendicular, 21.0, 28.0, Some(p(25.0, 0.0))), Some(p(9.0, 12.0)));
        // no point to come from, or a foot that is off the end of the line
        assert_eq!(one(&d, Mode::Perpendicular, 44.0, 0.5, None), None);
        assert_eq!(one(&d, Mode::Perpendicular, 44.0, 0.5, Some(p(61.0, 9.0))), None);
        assert_eq!(one(&d, Mode::Perpendicular, 21.0, 28.0, Some(p(40.0, 40.0))), None);
        // from a point of the line itself there is nowhere to go
        assert_eq!(one(&d, Mode::Perpendicular, 44.0, 0.5, Some(p(20.0, 0.0))), None);
        // the mouse has to be on the object
        assert_eq!(one(&d, Mode::Perpendicular, 44.0, 9.0, from), None);
    }

    #[test]
    fn perpendicular_to_a_circle_is_on_the_line_through_its_centre() {
        let d = drawing(vec![circle(10.0, 10.0, 5.0), arc(50.0, 10.0, 5.0, 0.0, 180.0)]);
        let from = Some(p(10.0, 30.0));
        // near side or far side, whichever the mouse is at
        assert_eq!(one(&d, Mode::Perpendicular, 12.0, 14.5, from), Some(p(10.0, 15.0)));
        assert_eq!(one(&d, Mode::Perpendicular, 8.0, 5.5, from), Some(p(10.0, 5.0)));
        // from inside the circle too, but not from its centre
        assert_eq!(one(&d, Mode::Perpendicular, 14.5, 12.0, Some(p(13.0, 10.0))), Some(p(15.0, 10.0)));
        assert_eq!(one(&d, Mode::Perpendicular, 14.5, 12.0, Some(p(10.0, 10.0))), None);
        // an arc: only where it is
        assert_eq!(one(&d, Mode::Perpendicular, 51.0, 15.0, Some(p(50.0, 40.0))), Some(p(50.0, 15.0)));
        assert_eq!(one(&d, Mode::Perpendicular, 51.0, 15.0, Some(p(50.0, -40.0))), Some(p(50.0, 15.0)), "the far side is on the arc");
        // level with the centre both ends of the half circle qualify: the one on the mouse's side
        assert_eq!(one(&d, Mode::Perpendicular, 49.0, 15.0, Some(p(40.0, 10.0))), Some(p(45.0, 10.0)));
        assert_eq!(one(&d, Mode::Perpendicular, 51.0, 15.0, Some(p(40.0, 10.0))), Some(p(55.0, 10.0)));
        let lower = drawing(vec![arc(50.0, 10.0, 5.0, 200.0, 340.0)]);
        assert_eq!(one(&lower, Mode::Perpendicular, 50.0, 5.5, Some(p(90.0, 10.0))), None);
    }

    #[test]
    fn tangent_touches_the_circle_on_the_side_the_mouse_is() {
        let d = drawing(vec![circle(0.0, 0.0, 5.0)]);
        // from 5,10 the two tangents touch at 5,0 and at -3,4
        let from = Some(p(5.0, 10.0));
        assert_eq!(one(&d, Mode::Tangent, 4.9, 1.2, from), Some(p(5.0, 0.0)));
        assert_eq!(one(&d, Mode::Tangent, -4.0, 3.2, from), Some(p(-3.0, 4.0)));
        // the tangent is square to the radius at the point it touches
        let from = p(17.3, -4.1);
        for (x, y) in [(0.0, 5.0), (0.0, -5.0)] {
            let t = one(&d, Mode::Tangent, x, y, Some(from)).unwrap();
            assert!((t.x.hypot(t.y) - 5.0).abs() < 1e-14);
            assert!((t.x * (from.x - t.x) + t.y * (from.y - t.y)).abs() < 1e-12);
        }
        // from inside or on the circle, or with no point to come from, there is none
        assert_eq!(one(&d, Mode::Tangent, 4.9, 1.2, Some(p(1.0, 1.0))), None);
        assert_eq!(one(&d, Mode::Tangent, 4.9, 1.2, Some(p(5.0, 0.0))), None);
        assert_eq!(one(&d, Mode::Tangent, 4.9, 1.2, None), None);
        // an arc: only a touching point on it counts; a line has none
        let top = drawing(vec![arc(0.0, 0.0, 5.0, 90.0, 180.0), line(-9.0, -9.0, 9.0, -9.0)]);
        assert_eq!(one(&top, Mode::Tangent, -3.2, 4.2, Some(p(5.0, 10.0))), Some(p(-3.0, 4.0)));
        assert_eq!(one(&top, Mode::Tangent, -3.2, 4.2, Some(p(5.0, -10.0))), None);
        assert_eq!(one(&top, Mode::Tangent, 0.0, -9.0, Some(p(5.0, 10.0))), None);
    }

    #[test]
    fn nearest_is_on_the_object_under_the_mouse() {
        let d = drawing(vec![line(0.0, 0.0, 60.0, 0.0), line(0.0, 10.0, 30.0, 50.0), circle(100.0, 0.0, 10.0), arc(100.0, 50.0, 10.0, 0.0, 90.0)]);
        // on a level line: the mouse's own X, the line's own Y
        assert_eq!(one(&d, Mode::Nearest, 12.34, 1.5, None), Some(p(12.34, 0.0)));
        // past the end, the end
        assert_eq!(one(&d, Mode::Nearest, 61.0, 1.0, None), Some(p(60.0, 0.0)));
        // a sloping line: 3-4-5 again
        assert_eq!(one(&d, Mode::Nearest, 14.2, 30.6, None), Some(p(15.0, 30.0)));
        // a circle: straight out from the centre
        assert_eq!(one(&d, Mode::Nearest, 100.0, 11.5, None), Some(p(100.0, 10.0)));
        // anywhere else on it the point is worked out from the mouse, and is on the circle to the last digits
        let on = one(&d, Mode::Nearest, 106.6, 8.8, None).unwrap();
        assert!(on.dist(p(106.0, 8.0)) < 1e-14 && (on.dist(p(100.0, 0.0)) - 10.0).abs() < 1e-14, "{on:?}");
        // an arc, and off its end
        let on = one(&d, Mode::Nearest, 105.4, 57.2, None).unwrap();
        assert!(on.dist(p(106.0, 58.0)) < 1e-14 && (on.dist(p(100.0, 50.0)) - 10.0).abs() < 1e-14, "{on:?}");
        assert_eq!(one(&d, Mode::Nearest, 110.5, 49.0, None), Some(p(110.0, 50.0)));
        // nothing within reach
        assert_eq!(one(&d, Mode::Nearest, 30.0, 20.0, None), None);
        // the side of a polyline
        assert_eq!(one(&drawing(vec![slot()]), Mode::Nearest, 100.25, 18.0, None), Some(p(100.25, 17.0)));
    }

    #[test]
    fn the_nearest_point_wins_and_ties_go_by_kind() {
        let d = drawing(vec![line(0.0, 0.0, 3.0, 0.0), line(3.0, 0.0, 3.0, 8.0), circle(3.0, 0.0, 6.0)]);
        let all = Modes::ALL;
        let at = |x: f64, y: f64| find(&d, p(x, y), 2.0, None, all).unwrap();
        // an end that is also a crossing and a centre: end is listed first
        assert_eq!(at(3.2, 0.3), Snap { mode: Mode::End, point: p(3.0, 0.0) });
        // closer to the middle of the short line than to its ends
        assert_eq!(at(1.6, 0.2), Snap { mode: Mode::Mid, point: p(1.5, 0.0) });
        assert_eq!(at(1.0, 0.2), Snap { mode: Mode::Mid, point: p(1.5, 0.0) });
        assert_eq!(at(0.7, 0.2), Snap { mode: Mode::End, point: p(0.0, 0.0) });
        // where the upright line leaves the circle
        assert_eq!(at(3.5, 6.5), Snap { mode: Mode::Intersection, point: p(3.0, 6.0) });
        // on an object with no such point within reach, nearest is all that is left
        assert_eq!(at(9.2, 0.4).mode, Mode::Nearest);
        // without nearest, the outline of the circle gives its centre
        assert_eq!(find(&d, p(9.2, 0.4), 2.0, None, Modes::usual()), Some(Snap { mode: Mode::Center, point: p(3.0, 0.0) }));
        // with a point to come from, perpendicular comes before nearest
        let from = Some(p(-20.0, 3.0));
        assert_eq!(find(&d, p(3.3, 5.0), 1.0, from, all), Some(Snap { mode: Mode::Perpendicular, point: p(3.0, 3.0) }));
        // tangent comes before nearest too: from -20,-6 a level line touches the bottom of the circle
        let touching = Modes::only(Mode::Tangent).with(Mode::Nearest);
        assert_eq!(find(&d, p(3.0, -6.2), 1.0, Some(p(-20.0, -6.0)), touching), Some(Snap { mode: Mode::Tangent, point: p(3.0, -6.0) }));
    }

    #[test]
    fn the_point_the_command_holds_can_be_snapped_to_again() {
        // A second click on the point just given must come back as that very point, which the command can
        // then refuse; a point a hair off it would be drawn to.
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0), line(10.0, 0.0, 10.0, 9.0)]);
        let from = Some(p(10.0, 0.0));
        assert_eq!(find(&d, p(10.2, 0.2), 2.0, from, Modes::usual()), Some(Snap { mode: Mode::End, point: p(10.0, 0.0) }));
        // but a perpendicular or a tangent from a point to itself is no line
        assert_eq!(one(&d, Mode::Perpendicular, 10.2, 0.2, from), None);
        assert_eq!(one(&d, Mode::Perpendicular, 10.2, 6.0, from), None);
        assert_eq!(one(&d, Mode::Nearest, 10.2, 6.0, from), Some(p(10.0, 6.0)));
    }

    #[test]
    fn nothing_is_found_without_kinds_reach_or_a_real_position() {
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0)]);
        assert_eq!(find(&d, p(0.0, 0.0), 2.0, None, Modes::NONE), None);
        assert_eq!(find(&d, p(0.0, 0.0), 0.0, None, Modes::ALL), None);
        assert_eq!(find(&d, p(f64::NAN, 0.0), 2.0, None, Modes::ALL), None);
        // a line of no length is still an end
        let dot = drawing(vec![line(4.0, 4.0, 4.0, 4.0)]);
        assert_eq!(find(&dot, p(4.5, 4.5), 2.0, None, Modes::ALL).map(|s| s.point), Some(p(4.0, 4.0)));
    }

    #[test]
    fn the_nearest_of_a_kind_is_found_however_far_away() {
        let d = drawing(vec![line(0.0, 0.0, 10.0, 0.0), circle(100.0, 0.0, 5.0), line(0.0, 20.0, 10.0, 20.0), slot(), line(5.0, -5.0, 5.0, 30.0)]);
        let far = p(-1e6, 3e5);
        assert_eq!(nearest_of(&d, Mode::End, far, None), Some(p(0.0, 20.0)));
        assert_eq!(nearest_of(&d, Mode::Mid, far, None), Some(p(5.0, 20.0)));
        assert_eq!(nearest_of(&d, Mode::Center, far, None), Some(p(90.0, 25.0)));
        assert_eq!(nearest_of(&d, Mode::Intersection, far, None), Some(p(5.0, 20.0)));
        assert_eq!(nearest_of(&d, Mode::Nearest, far, None), Some(p(0.0, 20.0)));
        // the nearest centre, though the point is on the outline of another circle
        assert_eq!(nearest_of(&d, Mode::Center, p(95.0, 0.0), None), Some(p(100.0, 0.0)));
        assert_eq!(nearest_of(&d, Mode::Center, p(96.0, 20.0), None), Some(p(90.0, 25.0)));
        // every crossing is a candidate, not just those of the nearest objects
        assert_eq!(nearest_of(&d, Mode::Intersection, p(4.0, 1.0), None), Some(p(5.0, 0.0)));
        assert_eq!(nearest_of(&d, Mode::Intersection, p(140.0, 0.0), None), Some(p(150.0, 17.0)));
        // equally near two ends: the one drawn first
        assert_eq!(nearest_of(&d, Mode::End, p(5.0, 10.0), None), Some(p(0.0, 0.0)));
        // perpendiculars and tangents are from the last point; without one there are none
        assert_eq!(nearest_of(&d, Mode::Perpendicular, p(0.0, 0.0), None), None);
        assert_eq!(nearest_of(&d, Mode::Tangent, p(0.0, 0.0), None), None);
        // nothing of the kind, nothing drawn, no real position
        assert_eq!(nearest_of(&drawing(vec![circle(0.0, 0.0, 5.0)]), Mode::End, p(1.0, 1.0), None), None);
        assert_eq!(nearest_of(&Drawing::default(), Mode::Nearest, p(1.0, 1.0), None), None);
        assert_eq!(nearest_of(&d, Mode::End, p(f64::NAN, 1.0), None), None);
    }

    #[test]
    fn the_nearest_perpendicular_or_tangent_is_chosen_among_all_objects() {
        let d = drawing(vec![line(0.0, 0.0, 60.0, 0.0), line(70.0, -5.0, 70.0, 55.0), circle(0.0, 40.0, 5.0)]);
        let from = Some(p(25.0, 30.0));
        // feet from 25,30: 25,0 on the level line, 70,30 on the upright one, and two on the circle
        assert_eq!(nearest_of(&d, Mode::Perpendicular, p(30.0, 5.0), from), Some(p(25.0, 0.0)));
        assert_eq!(nearest_of(&d, Mode::Perpendicular, p(500.0, 500.0), from), Some(p(70.0, 30.0)));
        // from 40,10 the circle's centre is 40 left and 30 up, 50 away: its near side is at 4,37 and
        // its far side at -4,43
        let from = Some(p(40.0, 10.0));
        assert_eq!(nearest_of(&d, Mode::Perpendicular, p(10.0, 39.0), from), Some(p(4.0, 37.0)));
        assert_eq!(nearest_of(&d, Mode::Perpendicular, p(-10.0, 45.0), from), Some(p(-4.0, 43.0)));
        // tangents from 5,50 to that circle touch at 5,40 and at -3,44
        let from = Some(p(5.0, 50.0));
        assert_eq!(nearest_of(&d, Mode::Tangent, p(900.0, 0.0), from), Some(p(5.0, 40.0)));
        assert_eq!(nearest_of(&d, Mode::Tangent, p(-900.0, 100.0), from), Some(p(-3.0, 44.0)));
        // from the foot itself there is no perpendicular to that object, but there is to another
        assert_eq!(nearest_of(&d, Mode::Perpendicular, p(30.0, 0.0), Some(p(25.0, 0.0))), Some(p(70.0, 0.0)));
    }
}
