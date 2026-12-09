//! Selecting and moving objects: which objects a selection box takes, which
//! one a typed point means, and an object set down somewhere else.

use crate::drawing::{Drawing, Entity, Vertex};
use crate::geom::{Bounds, Point};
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
/// not on a locked layer is taken.
pub fn in_box(drawing: &Drawing, a: Point, b: Point, crossing: bool) -> Vec<usize> {
    let area = Bounds::of(a, b);
    let takes = |e: &Entity| if crossing { touches(e, area) } else { inside(e, area) };
    drawing.entities.iter().enumerate().filter(|(i, e)| drawing.open(*i) && takes(e)).map(|(i, _)| i).collect()
}

/// The objects the same box would take but for the lock on their layers.
pub fn locked_in_box(drawing: &Drawing, a: Point, b: Point, crossing: bool) -> Vec<usize> {
    let area = Bounds::of(a, b);
    let takes = |e: &Entity| if crossing { touches(e, area) } else { inside(e, area) };
    let locked = |i: usize| drawing.seen(i) && !drawing.open(i);
    drawing.entities.iter().enumerate().filter(|(i, e)| locked(*i) && takes(e)).map(|(i, _)| i).collect()
}

/// The object nearest to `p` among those that are seen, however far, and
/// how far that is. Of two equally near, one that is not locked before one
/// that is, and then the one drawn later, as for a click.
pub fn nearest(drawing: &Drawing, p: Point) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64, bool)> = None;
    for (i, entity) in drawing.entities.iter().enumerate() {
        if !drawing.seen(i) {
            continue;
        }
        let (d, open) = (entity.distance_to(p), drawing.open(i));
        if d.is_finite() && best.is_none_or(|(_, least, was_open)| d < least || (d == least && (open || !was_open))) {
            best = Some((i, d, open));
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
    }
}

/// What kind of object this is, as a word.
pub fn kind(entity: &Entity) -> &'static str {
    match entity {
        Entity::Line { .. } => "line",
        Entity::Circle { .. } => "circle",
        Entity::Arc { .. } => "arc",
        Entity::Polyline { .. } => "polyline",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
