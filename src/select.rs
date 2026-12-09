//! Selecting and moving objects: which objects a selection box takes, which
//! one a typed point means, and an object set down somewhere else.

use crate::dimension;
use crate::drawing::{Drawing, Entity, Vertex};
use crate::geom::{Bounds, Point};
use crate::hatch::{self, Fill};
use crate::intersect::meet;

/// Whether all of `entity` lies in the box, the edges of the box included.
pub fn inside(entity: &Entity, area: Bounds) -> bool {
    let b = entity.bounds();
    b.min.x >= area.min.x && b.max.x <= area.max.x && b.min.y >= area.min.y && b.max.y <= area.max.y
}

fn holds(area: Bounds, p: Point) -> bool {
    p.x >= area.min.x && p.x <= area.max.x && p.y >= area.min.y && p.y <= area.max.y
}

/// Whether some point of the segment from `a` to `b` is in the box: the
/// part of the segment between the two upright edges and the part between
/// the two level ones have something in common.
fn segment_touches(a: Point, b: Point, area: Bounds) -> bool {
    let (mut enters, mut leaves) = (0.0f64, 1.0f64);
    for (d, low, high) in [(b.x - a.x, area.min.x - a.x, area.max.x - a.x), (b.y - a.y, area.min.y - a.y, area.max.y - a.y)] {
        if d == 0.0 {
            if low > 0.0 || high < 0.0 {
                return false;
            }
        } else {
            let (t, u) = (low / d, high / d);
            enters = enters.max(t.min(u));
            leaves = leaves.min(t.max(u));
            if enters > leaves {
                return false;
            }
        }
    }
    true
}

/// Whether the circle itself, not the disc inside it, has a point in the
/// box: the box reaches at least as near the centre as the radius and at
/// least as far.
fn circle_touches(center: Point, radius: f64, area: Bounds) -> bool {
    let near = Point::new(center.x.clamp(area.min.x, area.max.x), center.y.clamp(area.min.y, area.max.y));
    let far = Point::new(
        if center.x - area.min.x > area.max.x - center.x { area.min.x } else { area.max.x },
        if center.y - area.min.y > area.max.y - center.y { area.min.y } else { area.max.y },
    );
    center.dist(near) <= radius && radius <= center.dist(far)
}

/// Whether a line, circle or arc has a point in the box.
fn side_touches(side: &Entity, area: Bounds) -> bool {
    match side {
        Entity::Line { a, b } => segment_touches(*a, *b, area),
        Entity::Circle { center, radius } => circle_touches(*center, *radius, area),
        Entity::Arc { center, radius, from, to, .. } => {
            if !circle_touches(*center, *radius, area) {
                return false;
            }
            if holds(area, *from) || holds(area, *to) {
                return true;
            }
            // Both ends outside: it is in the box only if it crosses an edge.
            let corners = [area.min, Point::new(area.max.x, area.min.y), area.max, Point::new(area.min.x, area.max.y)];
            let tol = 1e-12 * (radius + area.width() + area.height());
            (0..4).any(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                a != b && !meet(side, &Entity::Line { a, b }, tol).is_empty()
            })
        }
        Entity::Polyline { .. } => side.sides().iter().any(|s| side_touches(s, area)),
        // Any stroke of a dimension: its lines, its arrowheads, its number.
        // Any stroke of a text: it is touched where one of its characters is.
        // Any stroke of a leader: its line, its arrowhead, its note.
        Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Leader { .. } => {
            side.strokes().is_some_and(|strokes| strokes.iter().any(|&(from, to)| segment_touches(from, to, area)))
        }
        // A ruled hatch where one of its lines is. A solid one anywhere in
        // its area: where the box is in it, or its outline is in the box.
        Entity::Hatch { loops, fill: Fill::Solid, .. } => {
            hatch::inside(loops, area.min) || hatch::sides(loops).iter().any(|outline| side_touches(outline, area))
        }
        Entity::Hatch { loops, fill, origin } => hatch::strokes(loops, *fill, *origin).iter().any(|&(from, to)| segment_touches(from, to, area)),
        // An inserted block where any of its parts is.
        Entity::Insert { .. } => side.placed().iter().any(|part| side_touches(&part.entity, area)),
    }
}

/// Whether any part of the outline of `entity` is in the box or on its
/// edge. The space inside a circle or a closed polyline is not part of it.
pub fn touches(entity: &Entity, area: Bounds) -> bool {
    side_touches(entity, area)
}

/// The objects a selection box with opposite corners `a` and `b` takes, by
/// their places in the drawing: a window takes those wholly inside it, a
/// crossing box those any part of which is in it. Only what is seen and
/// not on a locked layer is taken, and an inserted block by the parts of
/// it that are seen.
pub fn in_box(drawing: &Drawing, a: Point, b: Point, crossing: bool) -> Vec<usize> {
    let area = Bounds::of(a, b);
    let takes = |i: usize| drawing.shown(i).is_some_and(|e| if crossing { touches(&e, area) } else { inside(&e, area) });
    (0..drawing.entities.len()).filter(|&i| drawing.open(i) && takes(i)).collect()
}

/// The objects the same box would take but for the lock on their layers.
pub fn locked_in_box(drawing: &Drawing, a: Point, b: Point, crossing: bool) -> Vec<usize> {
    let area = Bounds::of(a, b);
    let takes = |i: usize| drawing.shown(i).is_some_and(|e| if crossing { touches(&e, area) } else { inside(&e, area) });
    let locked = |i: usize| drawing.seen(i) && !drawing.open(i);
    (0..drawing.entities.len()).filter(|&i| locked(i) && takes(i)).collect()
}

/// The object nearest to `p` among those that are seen, however far, and
/// how far that is. Of two equally near, one that is not locked before one
/// that is, and then the one drawn later, as for a click.
pub fn nearest(drawing: &Drawing, p: Point) -> Option<(usize, f64)> {
    // Of two equally near, the one that is not locked, then the one that
    // is not a hatch (a point on the edge of a hole in a solid hatch means
    // the hole), then the one drawn later.
    let mut best: Option<(usize, f64, (bool, bool))> = None;
    for (i, entity) in drawing.entities.iter().enumerate() {
        let Some(shown) = drawing.shown(i) else { continue };
        let (d, rank) = (shown.distance_to(p), (drawing.open(i), !entity.is_hatch()));
        if d.is_finite() && best.is_none_or(|(_, least, over)| d < least || (d == least && rank >= over)) {
            best = Some((i, d, rank));
        }
    }
    best.map(|(i, d, _)| (i, d))
}

/// Where `p` goes when what it belongs to is moved so that `from` comes to
/// lie on `to`. The point at `from` lands on `to` itself, and a coordinate
/// the move leaves alone is copied, not worked out, so what was level or
/// upright stays so. For a displacement typed as `@dx,dy`, `from` is the
/// origin and `to` the displacement: every coordinate is then itself plus
/// the typed amount, rounded once.
pub fn moved_point(p: Point, from: Point, to: Point) -> Point {
    let along = |p: f64, from: f64, to: f64| if to == from { p } else { to + (p - from) };
    Point::new(along(p.x, from.x, to.x), along(p.y, from.y, to.y))
}

/// `entity` moved so that `from` comes to lie on `to`. Radii, angles and
/// bulges are kept as they are.
pub fn moved(entity: &Entity, from: Point, to: Point) -> Entity {
    let at = |p: Point| moved_point(p, from, to);
    match entity {
        Entity::Line { a, b } => Entity::Line { a: at(*a), b: at(*b) },
        Entity::Circle { center, radius } => Entity::Circle { center: at(*center), radius: *radius },
        Entity::Arc { center, radius, start, end, from, to } => {
            Entity::Arc { center: at(*center), radius: *radius, start: *start, end: *end, from: at(*from), to: at(*to) }
        }
        Entity::Polyline { verts, closed } => Entity::Polyline {
            verts: verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect(),
            closed: *closed,
        },
        Entity::Dimension { a, b, at: line, kind, style } => Entity::Dimension { a: at(*a), b: at(*b), at: at(*line), kind: *kind, style: *style },
        Entity::Radial { center, radius, at: text, across, sweep, style } => {
            Entity::Radial { center: at(*center), radius: *radius, at: at(*text), across: *across, sweep: *sweep, style: *style }
        }
        Entity::Angular { legs, back, at: arc, style } => {
            Entity::Angular { legs: legs.map(|leg| leg.map(&at)), back: *back, at: at(*arc), style: *style }
        }
        Entity::Text { at: point, height, angle, justify, lines } => {
            Entity::Text { at: at(*point), height: *height, angle: *angle, justify: *justify, lines: lines.clone() }
        }
        // The lines of a ruling go along: the one through its origin goes
        // through where that has gone.
        Entity::Hatch { loops, fill, origin } => Entity::Hatch {
            loops: loops.iter().map(|verts| verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect()).collect(),
            fill: *fill,
            origin: at(*origin),
        },
        Entity::Leader { points, text, style } => Entity::Leader { points: points.iter().map(|p| at(*p)).collect(), text: text.clone(), style: *style },
        // The point the block is put at goes; its parts follow from it.
        Entity::Insert { block, at: point, angle } => Entity::Insert { block: block.clone(), at: at(*point), angle: *angle },
    }
}

/// What a stretch makes of an object.
#[derive(Clone, Debug, PartialEq)]
pub enum Stretched {
    /// No point of it is in the box: it is left as it is.
    Left,
    /// An arc with one end in the box and one out of it. Its ends cannot
    /// be moved apart and leave it the arc it is, so it is left as it is.
    Held,
    /// Every point of it is in the box: all of it has moved.
    Whole(Entity),
    /// Some of its points are in the box, and those have moved.
    Part(Entity),
}

/// `entity` with each of its points that is in the box `area` (edges
/// included) moved as `moved_point` moves it, so that `from` comes to lie
/// on `to`; the rest stay. The points are the ends of a line, the corners
/// of a polyline (an arc side keeps its bulge), the centre of a circle,
/// which moves it whole, and the two ends of an arc, which moves whole if
/// both are in the box. Of a dimension they are its two points, and its
/// dimension line goes along if the middle of that line is in the box; of
/// an angle the two points of each line, and the middle of its arc; of a
/// radius or a diameter the centre and the place of the text. A text has
/// one point, the one it is written from, and moves whole with it; so has
/// an inserted block, the point it is put at.
pub fn stretched(entity: &Entity, area: Bounds, from: Point, to: Point) -> Stretched {
    let at = |p: Point| if holds(area, p) { moved_point(p, from, to) } else { p };
    let of = |inside: usize, all: usize, made: Entity| match inside {
        0 => Stretched::Left,
        n if n == all => Stretched::Whole(made),
        _ => Stretched::Part(made),
    };
    let count = |points: &[Point]| points.iter().filter(|p| holds(area, **p)).count();
    match entity {
        Entity::Line { a, b } => of(count(&[*a, *b]), 2, Entity::Line { a: at(*a), b: at(*b) }),
        Entity::Circle { center, .. } => of(count(&[*center]), 1, moved(entity, from, to)),
        Entity::Arc { from: start, to: end, .. } => match count(&[*start, *end]) {
            0 => Stretched::Left,
            1 => Stretched::Held,
            _ => Stretched::Whole(moved(entity, from, to)),
        },
        Entity::Polyline { verts, closed } => {
            let corners: Vec<Point> = verts.iter().map(|v| v.p).collect();
            let made = Entity::Polyline { verts: verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect(), closed: *closed };
            of(count(&corners), corners.len(), made)
        }
        Entity::Dimension { a, b, at: line, kind, style } => {
            let middle = dimension::layout(*a, *b, *line, *kind, style).middle();
            let line = if holds(area, middle) { moved_point(*line, from, to) } else { *line };
            of(count(&[*a, *b, middle]), 3, Entity::Dimension { a: at(*a), b: at(*b), at: line, kind: *kind, style: *style })
        }
        Entity::Radial { center, radius, at: text, across, sweep, style } => {
            let made = Entity::Radial { center: at(*center), radius: *radius, at: at(*text), across: *across, sweep: *sweep, style: *style };
            of(count(&[*center, *text]), 2, made)
        }
        Entity::Angular { legs, back, at: arc, style } => {
            let middle = dimension::angle_layout(*legs, *back, *arc, style).middle();
            let arc = if holds(area, middle) { moved_point(*arc, from, to) } else { *arc };
            let [[a, b], [c, d]] = *legs;
            of(count(&[a, b, c, d, middle]), 5, Entity::Angular { legs: legs.map(|leg| leg.map(&at)), back: *back, at: arc, style: *style })
        }
        Entity::Text { at: point, .. } => of(count(&[*point]), 1, moved(entity, from, to)),
        // A hatch is not pulled out of shape: it goes whole when every
        // corner of it is in the box. One that is tied to a boundary is
        // then put back in it, as the boundary now is (`Drawing::follow`).
        Entity::Hatch { loops, .. } => {
            let corners: Vec<Point> = loops.iter().flatten().map(|v| v.p).collect();
            if !corners.is_empty() && count(&corners) == corners.len() { Stretched::Whole(moved(entity, from, to)) } else { Stretched::Left }
        }
        // Each point of a leader that is in the box goes; the note goes
        // with the last. An arrow that is tied to a shape is then put on
        // the shape as that now is (`Drawing::follow`).
        Entity::Leader { points, text, style } => {
            of(count(points), points.len(), Entity::Leader { points: points.iter().map(|p| at(*p)).collect(), text: text.clone(), style: *style })
        }
        Entity::Insert { at: point, .. } => of(count(&[*point]), 1, moved(entity, from, to)),
    }
}

/// The object a typed point means to a dimension command: the nearest, as
/// `nearest` has it, but of a dimension and something that can be measured
/// equally near, such as a circle and the arrowhead that lies on it, the
/// one that can be measured.
pub fn nearest_to_measure(drawing: &Drawing, p: Point) -> Option<(usize, f64)> {
    let (index, least) = nearest(drawing, p)?;
    if !drawing.entities[index].annotates() {
        return Some((index, least));
    }
    let measured = |i: &usize| drawing.seen(*i) && !drawing.entities[*i].annotates() && drawing.entities[*i].distance_to(p) <= least;
    // Of two such, the one that is not locked, and then the one drawn later.
    let as_near = (0..drawing.entities.len()).filter(measured).max_by_key(|&i| (drawing.open(i), i));
    Some((as_near.unwrap_or(index), least))
}

/// What kind of object this is, as a word.
pub fn kind(entity: &Entity) -> &'static str {
    match entity {
        Entity::Line { .. } => "line",
        Entity::Circle { .. } => "circle",
        Entity::Arc { .. } => "arc",
        Entity::Polyline { .. } => "polyline",
        Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } => "dimension",
        Entity::Text { .. } => "text",
        Entity::Hatch { .. } => "hatch",
        Entity::Leader { .. } => "leader",
        Entity::Insert { .. } => "insert",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dimstyle::Style;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn area(x0: f64, y0: f64, x1: f64, y1: f64) -> Bounds {
        Bounds::of(p(x0, y0), p(x1, y1))
    }

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: p(x0, y0), b: p(x1, y1) }
    }

    /// A slot 60 between centres and 16 wide: round ends reach 82 and 158.
    fn slot() -> Entity {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)], closed: true }
    }

    #[test]
    fn a_window_takes_only_what_is_wholly_inside_edges_included() {
        let a = area(0.0, 0.0, 100.0, 60.0);
        assert!(inside(&line(10.0, 10.0, 90.0, 50.0), a));
        assert!(inside(&line(0.0, 0.0, 100.0, 60.0), a), "from corner to corner");
        assert!(!inside(&line(10.0, 10.0, 100.5, 50.0), a), "one end outside");
        assert!(!inside(&line(-20.0, 30.0, 120.0, 30.0), a), "through it");
        let circle = |x: f64, r: f64| Entity::Circle { center: p(x, 30.0), radius: r };
        assert!(inside(&circle(50.0, 30.0), a), "touching top and bottom from inside");
        assert!(!inside(&circle(50.0, 30.5), a));
        assert!(!inside(&circle(95.0, 10.0), a));
        // an arc is as big as the part of the circle it runs over
        let arc = |start: f64, end: f64| Entity::arc(p(95.0, 30.0), 10.0, start, end);
        assert!(inside(&arc(90.0, 270.0), a), "the left half");
        assert!(!inside(&arc(270.0, 90.0), a), "the right half");
        // the round ends of a slot count, not only its corners
        assert!(inside(&slot(), area(82.0, 17.0, 158.0, 33.0)));
        assert!(!inside(&slot(), area(85.0, 17.0, 158.0, 33.0)));
        assert!(!inside(&slot(), area(89.0, 16.0, 151.0, 34.0)), "corners inside, round ends not");
    }

    #[test]
    fn a_crossing_box_takes_what_has_any_part_in_it() {
        let a = area(0.0, 0.0, 100.0, 60.0);
        assert!(touches(&line(10.0, 10.0, 90.0, 50.0), a), "inside");
        assert!(touches(&line(50.0, 30.0, 500.0, 300.0), a), "one end inside");
        assert!(touches(&line(-20.0, 30.0, 120.0, 30.0), a), "through it, both ends outside");
        assert!(touches(&line(-20.0, 20.0, 20.0, -20.0), a), "across a corner");
        assert!(touches(&line(100.0, 70.0, 100.0, 60.0), a), "an end on the edge");
        assert!(touches(&line(-5.0, 60.0, 300.0, 60.0), a), "along the edge");
        assert!(!touches(&line(-20.0, 5.0, 5.0, -20.0), a), "past a corner");
        assert!(!touches(&line(101.0, 0.0, 101.0, 60.0), a), "beside it");
        assert!(!touches(&line(-30.0, 30.0, -1.0, 30.0), a), "stops short");
        assert!(!touches(&line(120.0, 70.0, 300.0, 80.0), a));
        // a line that is one point
        assert!(touches(&line(5.0, 5.0, 5.0, 5.0), a));
        assert!(!touches(&line(-5.0, 5.0, -5.0, 5.0), a));

        // a circle is its outline: a box wholly inside it touches nothing
        let circle = |x: f64, y: f64, r: f64| Entity::Circle { center: p(x, y), radius: r };
        assert!(touches(&circle(50.0, 30.0, 10.0), a), "inside");
        assert!(touches(&circle(0.0, 0.0, 20.0), a), "round a corner");
        assert!(touches(&circle(110.0, 30.0, 10.0), a), "touching the edge from outside");
        assert!(touches(&circle(50.0, 30.0, 40.0), a), "through top and bottom");
        assert!(!touches(&circle(111.0, 30.0, 10.0), a));
        assert!(!touches(&circle(50.0, 30.0, 200.0), a), "the box is inside the circle");
        assert!(touches(&circle(50.0, 30.0, 200.0), area(240.0, 20.0, 260.0, 40.0)));

        // an arc: only where it runs
        let arc = |start: f64, end: f64| Entity::arc(p(120.0, 30.0), 40.0, start, end);
        assert!(touches(&arc(120.0, 240.0), a), "in through the top and out through the bottom, both ends outside");
        assert!(touches(&arc(170.0, 200.0), a), "wholly inside");
        assert!(touches(&arc(0.0, 180.0), a), "an end inside");
        assert!(!touches(&arc(270.0, 90.0), a), "the half that faces away");
        assert!(!touches(&arc(100.0, 130.0), a), "stops above the box");

        // a polyline by any of its sides, straight or round
        assert!(touches(&slot(), area(155.0, 20.0, 170.0, 30.0)), "only the round end");
        assert!(touches(&slot(), area(100.0, 30.0, 110.0, 40.0)), "only the top side");
        assert!(!touches(&slot(), area(100.0, 20.0, 140.0, 30.0)), "the space inside it");
        assert!(!touches(&slot(), area(159.0, 17.0, 170.0, 33.0)));
        // a box with no height is a line; it takes what it crosses
        let flat = area(0.0, 25.0, 200.0, 25.0);
        assert!(touches(&slot(), flat));
        assert!(touches(&circle(50.0, 30.0, 10.0), flat));
        assert!(touches(&arc(135.0, 225.0), flat));
        assert!(!touches(&line(0.0, 26.0, 200.0, 26.0), flat));
    }

    #[test]
    fn boxes_and_typed_points_find_objects_by_their_place_in_the_drawing() {
        let mut d = Drawing::default();
        assert_eq!(nearest(&d, p(0.0, 0.0)), None);
        d.entities.push(line(0.0, 0.0, 100.0, 0.0));
        d.entities.push(Entity::Circle { center: p(50.0, 30.0), radius: 10.0 });
        d.entities.push(line(0.0, 60.0, 100.0, 60.0));
        d.entities.push(line(200.0, 0.0, 200.0, 60.0));
        // the same box as a window and as a crossing; the corners in any order
        assert_eq!(in_box(&d, p(-5.0, -5.0), p(105.0, 45.0), false), [0, 1]);
        assert_eq!(in_box(&d, p(105.0, 45.0), p(-5.0, -5.0), false), [0, 1]);
        assert_eq!(in_box(&d, p(40.0, 35.0), p(250.0, 70.0), false), [0usize; 0]);
        assert_eq!(in_box(&d, p(40.0, 35.0), p(250.0, 70.0), true), [1, 2, 3]);
        assert_eq!(in_box(&d, p(300.0, 0.0), p(310.0, 5.0), true), [0usize; 0]);
        // nearest, at any distance
        assert_eq!(nearest(&d, p(50.0, 41.0)), Some((1, 1.0)));
        assert_eq!(nearest(&d, p(1e6, 30.0)), Some((3, 1e6 - 200.0)));
        assert_eq!(nearest(&d, p(50.0, 0.0)), Some((0, 0.0)));
        // of two equally near, the one drawn later
        assert_eq!(nearest(&d, p(-40.0, 30.0)), Some((2, 50.0)));
        assert_eq!(nearest(&d, p(f64::NAN, 0.0)), None);
    }

    #[test]
    fn boxes_and_typed_points_leave_out_what_is_hidden_and_what_is_locked() {
        use crate::layer::Layer;
        // lines level at y = 0, 10, 20 and 30, on layers 0, OFF, FROZEN and LOCKED
        let mut d = Drawing::default();
        for (nth, name) in ["OFF", "FROZEN", "LOCKED"].iter().enumerate() {
            d.layers.push(Layer::new(name));
            d.add_on(line(0.0, 10.0 * nth as f64, 50.0, 10.0 * nth as f64), nth);
        }
        d.add_on(line(0.0, 30.0, 50.0, 30.0), 3);
        d.layers[1].on = false;
        d.layers[2].frozen = true;
        d.layers[3].locked = true;
        for crossing in [false, true] {
            assert_eq!(in_box(&d, p(-1.0, -1.0), p(51.0, 31.0), crossing), [0]);
            assert_eq!(locked_in_box(&d, p(-1.0, -1.0), p(51.0, 31.0), crossing), [3]);
        }
        assert!(locked_in_box(&d, p(-1.0, -1.0), p(51.0, 25.0), false).is_empty());
        // a typed point passes over the hidden lines to the nearest that is seen, locked or not
        assert_eq!(nearest(&d, p(25.0, 12.0)), Some((0, 12.0)));
        assert_eq!(nearest(&d, p(25.0, 22.0)), Some((3, 8.0)));
        // half way between the two, the one that is not locked, whichever was drawn first
        assert_eq!(nearest(&d, p(25.0, 15.0)), Some((0, 15.0)));
        d.layers[0].locked = true;
        d.layers[3].locked = false;
        assert_eq!(nearest(&d, p(25.0, 15.0)), Some((3, 15.0)));
        d.layers[0].locked = false;
        assert_eq!(nearest(&d, p(25.0, 15.0)), Some((3, 15.0)), "neither locked: the one drawn later");
        d.layers[0].frozen = true;
        d.layers[3].on = false;
        assert_eq!(nearest(&d, p(25.0, 15.0)), None);
    }

    #[test]
    fn a_moved_object_keeps_its_shape_and_lands_exactly() {
        // typed as @150,0: every x is itself plus 150, every y untouched
        let by = p(150.0, 0.0);
        assert_eq!(moved(&line(0.1, 0.7, 24.24871130596428, -0.3), Point::ORIGIN, by), line(150.1, 0.7, 174.24871130596428, -0.3));
        assert_eq!(
            moved(&Entity::Circle { center: p(-20.0, 34.64101615137754), radius: 5.0 }, Point::ORIGIN, by),
            Entity::Circle { center: p(130.0, 34.64101615137754), radius: 5.0 }
        );
        assert_eq!(
            moved(&Entity::arc(p(120.0, -62.5), 32.5, 22.61986494804043, 157.38013505195957), Point::ORIGIN, by),
            Entity::arc(p(270.0, -62.5), 32.5, 22.61986494804043, 157.38013505195957)
        );
        // an arc's stored ends move with it: one trimmed to end on 30,-40 ends on 180,-40
        let (start, end) = (p(0.0, 0.0).angle_to(p(30.0, 40.0)), p(0.0, 0.0).angle_to(p(30.0, -40.0)));
        let trimmed = Entity::Arc { center: p(0.0, 0.0), radius: 50.0, start, end, from: p(30.0, 40.0), to: p(30.0, -40.0) };
        assert_eq!(
            moved(&trimmed, Point::ORIGIN, by),
            Entity::Arc { center: p(150.0, 0.0), radius: 50.0, start, end, from: p(180.0, 40.0), to: p(180.0, -40.0) }
        );
        let Entity::Polyline { verts, closed } = moved(&slot(), Point::ORIGIN, p(-0.5, 100.0)) else { panic!() };
        assert!(closed);
        assert_eq!(verts.iter().map(|v| (v.p.x, v.p.y, v.bulge)).collect::<Vec<_>>(), [
            (89.5, 117.0, 0.0),
            (149.5, 117.0, 1.0),
            (149.5, 133.0, 0.0),
            (89.5, 133.0, 1.0)
        ]);

        // from one point onto another: the point itself lands on the target to the last bit,
        // where adding the difference would miss it
        let (from, to) = (p(0.3, 0.7), p(0.9, 0.7));
        assert_ne!(from.x + (to.x - from.x), to.x);
        assert_eq!(moved_point(from, from, to), to);
        // level with the base, the height is copied: 0.3 plus what 0.9 is above it would not be 0.9
        let (from, to) = (p(1.0, 0.3), p(5.0, 0.3));
        assert_ne!(0.3 + (0.9 - 0.3), 0.9);
        assert_eq!(moved_point(p(3.0, 0.9), from, to), p(7.0, 0.9));
        // what was upright stays upright: equal coordinates stay equal
        let Entity::Line { a, b } = moved(&line(0.3, 1.0, 0.3, 9.0), p(0.1, 0.2), p(7.7, 3.1)) else { panic!() };
        assert_eq!(a.x, b.x);
        assert_eq!(b.y - a.y, 8.0);
    }

    #[test]
    fn kinds_have_names() {
        assert_eq!(kind(&line(0.0, 0.0, 1.0, 1.0)), "line");
        assert_eq!(kind(&slot()), "polyline");
        assert_eq!(kind(&Entity::Circle { center: p(0.0, 0.0), radius: 1.0 }), "circle");
        assert_eq!(kind(&Entity::arc(p(0.0, 0.0), 1.0, 0.0, 90.0)), "arc");
    }

    #[test]
    fn a_stretch_moves_the_points_that_are_in_the_box() {
        let a = area(90.0, -10.0, 210.0, 50.0);
        let (from, to) = (p(0.0, 0.0), p(30.0, 5.0));
        let go = |e: &Entity| stretched(e, a, from, to);
        // a line: neither end, one end, both
        assert_eq!(go(&line(0.0, 0.0, 50.0, 0.0)), Stretched::Left);
        assert_eq!(go(&line(0.0, 0.0, 100.0, 0.0)), Stretched::Part(line(0.0, 0.0, 130.0, 5.0)));
        assert_eq!(go(&line(100.0, 0.0, 200.0, 40.0)), Stretched::Whole(line(130.0, 5.0, 230.0, 45.0)));
        // a line that only passes through the box has no point in it
        assert_eq!(go(&line(0.0, 20.0, 300.0, 20.0)), Stretched::Left);
        // an end on the edge of the box is in it
        assert_eq!(go(&line(0.0, 0.0, 90.0, 50.0)), Stretched::Part(line(0.0, 0.0, 120.0, 55.0)));
        // a circle by its centre, whatever of its outline is in the box
        let circle = |x: f64, y: f64| Entity::Circle { center: p(x, y), radius: 30.0 };
        assert_eq!(go(&circle(100.0, 0.0)), Stretched::Whole(circle(130.0, 5.0)));
        assert_eq!(go(&circle(70.0, 0.0)), Stretched::Left);
        // an arc: whole with both ends in, held with one
        let arc = Entity::arc(p(150.0, 0.0), 40.0, 0.0, 90.0);
        assert_eq!(go(&arc), Stretched::Whole(moved(&arc, from, to)));
        assert_eq!(go(&Entity::arc(p(150.0, 0.0), 40.0, 0.0, 180.0)), Stretched::Whole(moved(&Entity::arc(p(150.0, 0.0), 40.0, 0.0, 180.0), from, to)));
        assert_eq!(go(&Entity::arc(p(100.0, 0.0), 40.0, 0.0, 180.0)), Stretched::Held);
        assert_eq!(go(&Entity::arc(p(0.0, 0.0), 40.0, 0.0, 180.0)), Stretched::Left);
        // a polyline corner by corner; an arc side keeps its bulge
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let outline = Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(100.0, 0.0, 1.0), v(100.0, 40.0, 0.0), v(0.0, 40.0, 0.0)], closed: true };
        let longer =
            Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(130.0, 5.0, 1.0), v(130.0, 45.0, 0.0), v(0.0, 40.0, 0.0)], closed: true };
        assert_eq!(go(&outline), Stretched::Part(longer));
        // a coordinate the stretch leaves alone is copied
        assert_eq!(stretched(&line(0.1, 0.3, 100.0, 0.7), a, p(0.0, 0.0), p(0.2, 0.0)), Stretched::Part(line(0.1, 0.3, 100.2, 0.7)));
    }

    #[test]
    fn a_stretch_takes_a_dimension_by_its_points_and_the_middle_of_its_line() {
        use crate::dimension::Measure;
        let (from, to) = (p(0.0, 0.0), p(30.0, 0.0));
        let dim = |ax: f64, bx: f64, at: Point| Entity::Dimension { a: p(ax, 0.0), b: p(bx, 0.0), at, kind: Measure::Level, style: Style::STANDARD };
        let width = dim(0.0, 200.0, p(100.0, -20.0));
        // one point in the box: the line, whose middle is outside, stays
        assert_eq!(
            stretched(&width, area(190.0, -30.0, 210.0, 10.0), from, to),
            Stretched::Part(dim(0.0, 230.0, p(100.0, -20.0)))
        );
        // the middle of the line alone: the line moves, by what it can
        assert_eq!(
            stretched(&width, area(90.0, -30.0, 110.0, -10.0), p(0.0, 0.0), p(30.0, -7.0)),
            Stretched::Part(dim(0.0, 200.0, p(130.0, -27.0)))
        );
        assert_eq!(stretched(&width, area(-10.0, -30.0, 210.0, 10.0), from, to), Stretched::Whole(dim(30.0, 230.0, p(130.0, -20.0))));
        assert_eq!(stretched(&width, area(20.0, 20.0, 40.0, 40.0), from, to), Stretched::Left);
    }

    #[test]
    fn a_box_takes_a_dimension_by_its_strokes() {
        use crate::dimension::Measure;
        let dim = Entity::Dimension { a: p(0.0, 0.0), b: p(200.0, 0.0), at: p(100.0, -20.0), kind: Measure::Level, style: Style::STANDARD };
        // a window from its first extension line to its last, and down past the line
        assert!(inside(&dim, area(0.0, -21.5, 200.0, -1.0)));
        assert!(!inside(&dim, area(0.0, -21.0, 200.0, -1.0)));
        // crossing: an extension line, the dimension line, a digit; not the space between
        assert!(touches(&dim, area(-5.0, -12.0, 5.0, -8.0)));
        assert!(touches(&dim, area(40.0, -25.0, 50.0, -15.0)));
        assert!(touches(&dim, area(95.0, -18.0, 105.0, -16.0)));
        assert!(!touches(&dim, area(40.0, -15.0, 60.0, -5.0)));
        assert_eq!(kind(&dim), "dimension");
        assert_eq!(
            moved(&dim, p(0.0, 0.0), p(5.0, 7.0)),
            Entity::Dimension { a: p(5.0, 7.0), b: p(205.0, 7.0), at: p(105.0, -13.0), kind: Measure::Level, style: Style::STANDARD }
        );
    }

    #[test]
    fn a_radius_and_an_angle_are_taken_moved_and_stretched_by_their_own_points() {
        let radius = Entity::Radial { center: p(0.0, 0.0), radius: 10.0, at: p(30.0, 0.0), across: false, sweep: None, style: Style::STANDARD };
        assert_eq!(kind(&radius), "dimension");
        // by its line and its text, not by the circle it measures
        assert!(touches(&radius, area(18.0, -2.0, 22.0, 2.0)));
        assert!(!touches(&radius, area(-2.0, 8.0, 2.0, 12.0)));
        let (from, to) = (p(0.0, 0.0), p(5.0, 7.0));
        assert_eq!(moved(&radius, from, to), Entity::Radial { center: p(5.0, 7.0), radius: 10.0, at: p(35.0, 7.0), across: false, sweep: None, style: Style::STANDARD });
        // a box round the text alone takes the text along
        assert_eq!(
            stretched(&radius, area(25.0, -5.0, 35.0, 5.0), from, to),
            Stretched::Part(Entity::Radial { center: p(0.0, 0.0), radius: 10.0, at: p(35.0, 7.0), across: false, sweep: None, style: Style::STANDARD })
        );
        assert_eq!(stretched(&radius, area(50.0, 50.0, 60.0, 60.0), from, to), Stretched::Left);

        let legs = [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]];
        let angle = Entity::Angular { legs, back: [false, false], at: p(30.0, 40.0), style: Style::STANDARD };
        assert_eq!(kind(&angle), "dimension");
        assert!(touches(&angle, area(48.0, -2.0, 52.0, 2.0)));
        assert!(!touches(&angle, area(70.0, -2.0, 90.0, 2.0)));
        let Entity::Angular { legs: there, at, .. } = moved(&angle, from, to) else { panic!() };
        assert_eq!((there, at), ([[p(5.0, 7.0), p(105.0, 7.0)], [p(5.0, 7.0), p(5.0, 107.0)]], p(35.0, 47.0)));
        // a box round the far end of the first line: that point goes, the arc stays
        let Stretched::Part(Entity::Angular { legs: there, at, .. }) = stretched(&angle, area(90.0, -5.0, 110.0, 5.0), from, to) else { panic!() };
        assert_eq!((there, at), ([[p(0.0, 0.0), p(105.0, 7.0)], legs[1]], p(30.0, 40.0)));
        // a box round the middle of the arc: the arc goes
        let Stretched::Part(Entity::Angular { legs: there, at, .. }) = stretched(&angle, area(30.0, 30.0, 40.0, 40.0), from, to) else { panic!() };
        assert_eq!((there, at), (legs, p(35.0, 47.0)));
    }


    #[test]
    fn a_text_is_boxed_moved_and_stretched_by_what_is_written_and_by_its_point() {
        use crate::text::Justify;
        // "LL" six high, from 10,20: 9.5 wide, strokes from x 10 to 19.5 and y 20 to 26
        let label = |at: Point| Entity::Text { at, height: 6.0, angle: 0.0, justify: Justify::Left, lines: vec!["LL".to_string()] };
        let text = label(p(10.0, 20.0));
        assert_eq!(kind(&text), "text");
        // a window takes it when what is written is inside: the room under the baseline is not part of it
        assert!(inside(&text, area(10.0, 20.0, 19.5, 26.0)));
        assert!(!inside(&text, area(10.0, 20.0, 19.0, 26.0)));
        // a crossing box takes it where it touches a stroke, not in the gap between two letters
        assert!(touches(&text, area(9.0, 22.0, 11.0, 23.0)));
        assert!(!touches(&text, area(11.0, 22.0, 15.0, 25.0)));
        let (from, to) = (p(0.0, 0.0), p(5.0, 7.0));
        assert_eq!(moved(&text, from, to), label(p(15.0, 27.0)));
        // stretched, it goes whole with its point or stays whole
        assert_eq!(stretched(&text, area(9.0, 19.0, 11.0, 21.0), from, to), Stretched::Whole(label(p(15.0, 27.0))));
        assert_eq!(stretched(&text, area(12.0, 19.0, 30.0, 30.0), from, to), Stretched::Left);
    }

    #[test]
    fn a_hatch_is_boxed_by_its_lines_or_its_fill_and_moved_whole() {
        use crate::drawing::Vertex;
        let square = |x0: f64, y0: f64, x1: f64, y1: f64| -> Vec<Vertex> { [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].iter().map(|&(x, y)| Vertex { p: p(x, y), bulge: 0.0 }).collect() };
        let hole: Vec<Vertex> = [(30.0, 28.0), (30.0, 12.0), (20.0, 12.0), (20.0, 28.0)].iter().map(|&(x, y)| Vertex { p: p(x, y), bulge: 0.0 }).collect();
        let hatch = |fill: Fill, by: f64| Entity::Hatch { loops: vec![square(by, 0.0, 40.0 + by, 40.0), hole.iter().map(|v| Vertex { p: p(v.p.x + by, v.p.y), bulge: 0.0 }).collect()], fill, origin: p(by, 0.0) };
        // level lines 10 apart: at 0, 10, 20 and 30, the one at 20 in two pieces either side of the hole
        let ruled = hatch(Fill::Lines { angle: 0.0, spacing: 10.0 }, 0.0);
        assert_eq!(kind(&ruled), "hatch");
        // a window takes it when its whole area is inside
        assert!(inside(&ruled, area(0.0, 0.0, 40.0, 40.0)) && !inside(&ruled, area(1.0, 0.0, 40.0, 40.0)));
        // a crossing box takes it where one of its lines is: not between two lines, not in the hole
        assert!(touches(&ruled, area(5.0, 8.0, 8.0, 12.0)));
        assert!(!touches(&ruled, area(5.0, 12.0, 8.0, 18.0)));
        assert!(!touches(&ruled, area(22.0, 18.0, 28.0, 22.0)));
        // a solid one anywhere in its area, also where the box is wholly inside it, and not in the hole
        let solid = hatch(Fill::Solid, 0.0);
        assert!(touches(&solid, area(5.0, 12.0, 8.0, 18.0)));
        assert!(!touches(&solid, area(22.0, 14.0, 28.0, 26.0)));
        assert!(touches(&solid, area(22.0, 14.0, 32.0, 26.0)));
        assert!(!touches(&solid, area(45.0, 0.0, 50.0, 40.0)));
        // moved, all of it goes, and the line its ruling is laid out from with it
        assert_eq!(moved(&ruled, p(0.0, 0.0), p(100.0, 0.0)), hatch(Fill::Lines { angle: 0.0, spacing: 10.0 }, 100.0));
        // stretched, it goes whole when every corner is in the box, and is left otherwise
        assert_eq!(stretched(&solid, area(-1.0, -1.0, 41.0, 41.0), p(0.0, 0.0), p(100.0, 0.0)), Stretched::Whole(hatch(Fill::Solid, 100.0)));
        assert_eq!(stretched(&solid, area(10.0, -1.0, 41.0, 41.0), p(0.0, 0.0), p(100.0, 0.0)), Stretched::Left);
    }

    #[test]
    fn a_leader_is_boxed_by_its_strokes_moved_whole_and_stretched_point_by_point() {
        use crate::dimstyle::Style;
        let leader = |points: &[(f64, f64)]| Entity::Leader { points: points.iter().map(|&(x, y)| p(x, y)).collect(), text: "LL".to_string(), style: Style::STANDARD };
        // from 40,25 by way of 50,35 to 56,35, with its note from 57 on, 3.5 high about 35
        let it = leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)]);
        assert_eq!(kind(&it), "leader");
        // a window takes it when its line, its arrowhead and its note are inside
        assert!(inside(&it, area(40.0, 25.0, 63.0, 36.75)));
        assert!(!inside(&it, area(40.0, 25.0, 62.0, 36.75)) && !inside(&it, area(41.0, 25.0, 63.0, 36.75)));
        // a crossing box takes it where it touches the line or a stroke of the note
        assert!(touches(&it, area(44.0, 28.0, 46.0, 32.0)));
        assert!(touches(&it, area(56.5, 33.0, 57.5, 34.0)));
        assert!(!touches(&it, area(44.0, 34.0, 47.0, 38.0)));
        let (from, to) = (p(0.0, 0.0), p(5.0, 7.0));
        assert_eq!(moved(&it, from, to), leader(&[(45.0, 32.0), (55.0, 42.0), (61.0, 42.0)]));
        // stretched, each of its points that is in the box goes, and the note with the last
        assert_eq!(stretched(&it, area(49.0, 30.0, 60.0, 40.0), from, to), Stretched::Part(leader(&[(40.0, 25.0), (55.0, 42.0), (61.0, 42.0)])));
        assert_eq!(stretched(&it, area(30.0, 20.0, 60.0, 40.0), from, to), Stretched::Whole(leader(&[(45.0, 32.0), (55.0, 42.0), (61.0, 42.0)])));
        assert_eq!(stretched(&it, area(57.0, 30.0, 70.0, 40.0), from, to), Stretched::Left);
    }
}
