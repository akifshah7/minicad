//! The drawing itself: the list of things drawn, in world units.

use crate::geom::{Bounds, Point, angle_in_sweep, arc_bounds, bulge_arc, dist_to_segment, sweep};

/// A corner of a polyline and the shape of the side that leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub p: Point,
    /// 0 for a straight side to the next vertex. Otherwise the side is an
    /// arc and this is the tangent of a quarter of the angle it turns
    /// through, positive for counterclockwise (the DXF "bulge"): 1 is a
    /// half circle that turns left, so it swells out to the right of the
    /// straight way to the next vertex.
    pub bulge: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entity {
    Line { a: Point, b: Point },
    Circle { center: Point, radius: f64 },
    /// Runs counterclockwise from angle `start` to angle `end`, both in
    /// degrees from +X. `from` and `to` are its two ends, at those angles.
    /// The ends are stored and not worked out from the angles each time,
    /// because an angle can only put a point within a rounding of where it
    /// should be: an end trimmed to a crossing at 30,-40 is kept as exactly
    /// 30,-40. They are what is listed, snapped to and measured from; the
    /// angles say which way round the arc runs and how far.
    Arc { center: Point, radius: f64, start: f64, end: f64, from: Point, to: Point },
    /// Straight and arc sides through `verts` in order, as one object;
    /// `closed` adds the side from the last vertex back to the first. A
    /// rectangle is a closed polyline.
    Polyline { verts: Vec<Vertex>, closed: bool },
}

impl Entity {
    /// A polyline with straight sides only.
    pub fn straight(pts: Vec<Point>, closed: bool) -> Entity {
        Entity::Polyline { verts: pts.into_iter().map(|p| Vertex { p, bulge: 0.0 }).collect(), closed }
    }

    /// The arc about `center` from angle `start` counterclockwise to angle
    /// `end`, with its ends where those angles put them. The commands make
    /// their arcs from points and keep those; this is for tests.
    #[cfg(test)]
    pub fn arc(center: Point, radius: f64, start: f64, end: f64) -> Entity {
        Entity::Arc { center, radius, start, end, from: center.polar(radius, start), to: center.polar(radius, end) }
    }

    /// The simple shapes this is made of: the sides of a polyline as lines
    /// and arcs, or the entity itself.
    pub fn sides(&self) -> Vec<Entity> {
        let Entity::Polyline { verts, closed } = self else {
            return vec![self.clone()];
        };
        let count = if *closed && verts.len() > 1 { verts.len() } else { verts.len().saturating_sub(1) };
        (0..count)
            .map(|i| {
                let (from, to) = (verts[i], verts[(i + 1) % verts.len()].p);
                if from.bulge == 0.0 {
                    Entity::Line { a: from.p, b: to }
                } else {
                    let (center, radius, start, end) = bulge_arc(from.p, to, from.bulge);
                    // The arc is kept counterclockwise: a negative bulge travels it from its far end.
                    let (first, last) = if from.bulge > 0.0 { (from.p, to) } else { (to, from.p) };
                    Entity::Arc { center, radius, start, end, from: first, to: last }
                }
            })
            .collect()
    }

    /// Distance from `p` to the nearest point of the entity: its outline,
    /// not the area inside a closed one.
    pub fn distance_to(&self, p: Point) -> f64 {
        match self {
            Entity::Line { a, b } => dist_to_segment(p, *a, *b),
            Entity::Circle { center, radius } => (center.dist(p) - radius).abs(),
            Entity::Arc { center, radius, start, end, from, to } => {
                if p != *center && angle_in_sweep(center.angle_to(p), *start, *end) {
                    (center.dist(p) - radius).abs()
                } else {
                    p.dist(*from).min(p.dist(*to))
                }
            }
            Entity::Polyline { verts, .. } => {
                let corners = verts.iter().map(|v| v.p.dist(p));
                let sides = self.sides();
                corners.chain(sides.iter().map(|s| s.distance_to(p))).fold(f64::INFINITY, f64::min)
            }
        }
    }

    /// How long the entity is, measured along it.
    pub fn length(&self) -> f64 {
        match self {
            Entity::Line { a, b } => a.dist(*b),
            Entity::Circle { radius, .. } => std::f64::consts::TAU * radius,
            Entity::Arc { radius, start, end, .. } => radius * sweep(*start, *end).to_radians(),
            Entity::Polyline { .. } => self.sides().iter().map(Entity::length).sum(),
        }
    }

    /// The area inside a circle or a closed polyline; `None` for anything
    /// open. For an outline that crosses itself this is not the area
    /// enclosed: loops that run opposite ways round cancel.
    pub fn area(&self) -> Option<f64> {
        match self {
            Entity::Circle { radius, .. } => Some(std::f64::consts::PI * radius * radius),
            Entity::Polyline { verts, closed: true } if verts.len() > 1 => {
                let mut twice = 0.0;
                for (i, from) in verts.iter().enumerate() {
                    let to = verts[(i + 1) % verts.len()].p;
                    // The polygon through the vertices ...
                    twice += from.p.x * to.y - to.x * from.p.y;
                    // ... and, for an arc side, the sliver between the arc
                    // and its chord: r^2 (angle - sin angle) / 2, counted as
                    // plus where the arc turns left like the outline does.
                    if from.bulge != 0.0 {
                        let b = from.bulge;
                        let angle = 4.0 * b.atan();
                        let r = from.p.dist(to) * (1.0 + b * b) / (4.0 * b.abs());
                        twice += r * r * (angle - angle.sin());
                    }
                }
                Some(twice.abs() / 2.0)
            }
            _ => None,
        }
    }

    pub fn bounds(&self) -> Bounds {
        match self {
            Entity::Line { a, b } => Bounds::of(*a, *b),
            Entity::Circle { center, radius } => Bounds::of(
                Point::new(center.x - radius, center.y - radius),
                Point::new(center.x + radius, center.y + radius),
            ),
            Entity::Arc { center, radius, start, end, from, to } => arc_bounds(*center, *radius, *start, *end, *from, *to),
            Entity::Polyline { verts, .. } => {
                let corners = verts.iter().map(|v| Bounds::of(v.p, v.p));
                let sides = self.sides();
                corners
                    .chain(sides.iter().map(Entity::bounds))
                    .reduce(Bounds::union)
                    .unwrap_or(Bounds::of(Point::ORIGIN, Point::ORIGIN))
            }
        }
    }
}

#[derive(Default)]
pub struct Drawing {
    pub entities: Vec<Entity>,
}

impl Drawing {
    /// The entity nearest to `p` and no further from it than `reach`, as
    /// its place in `entities`. Of two equally near, the one drawn later.
    pub fn pick(&self, p: Point, reach: f64) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (i, entity) in self.entities.iter().enumerate() {
            let d = entity.distance_to(p);
            if d <= reach && best.is_none_or(|(_, nearest)| d <= nearest) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }


    pub fn bounds(&self) -> Option<Bounds> {
        self.entities.iter().map(Entity::bounds).reduce(Bounds::union)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_cover_every_entity() {
        let mut d = Drawing::default();
        assert_eq!(d.bounds(), None);
        d.entities.push(Entity::Line { a: Point::new(0.0, 0.0), b: Point::new(10.0, 5.0) });
        d.entities.push(Entity::Line { a: Point::new(-3.0, 2.0), b: Point::new(4.0, 20.0) });
        let b = d.bounds().unwrap();
        assert_eq!(b.min, Point::new(-3.0, 0.0));
        assert_eq!(b.max, Point::new(10.0, 20.0));
    }

    #[test]
    fn bounds_of_each_kind() {
        let p = Point::new;
        let circle = Entity::Circle { center: p(10.0, 20.0), radius: 5.0 };
        assert_eq!(circle.bounds(), Bounds::of(p(5.0, 15.0), p(15.0, 25.0)));
        let arc = Entity::arc(p(0.0, 0.0), 10.0, 90.0, 180.0);
        assert_eq!(arc.bounds(), Bounds::of(p(-10.0, 0.0), p(0.0, 10.0)));
        let poly = Entity::straight(vec![p(1.0, 1.0), p(9.0, -2.0), p(4.0, 6.0)], true);
        assert_eq!(poly.bounds(), Bounds::of(p(1.0, -2.0), p(9.0, 6.0)));
    }

    #[test]
    fn distance_is_to_the_outline() {
        let p = Point::new;
        let line = Entity::Line { a: p(0.0, 0.0), b: p(10.0, 0.0) };
        assert_eq!(line.distance_to(p(4.0, 3.0)), 3.0);
        assert_eq!(line.distance_to(p(13.0, 4.0)), 5.0, "past the end, the end is nearest");
        assert_eq!(line.distance_to(p(-3.0, -4.0)), 5.0);
        let dot = Entity::Line { a: p(1.0, 1.0), b: p(1.0, 1.0) };
        assert_eq!(dot.distance_to(p(4.0, 5.0)), 5.0);
        let circle = Entity::Circle { center: p(10.0, 10.0), radius: 5.0 };
        assert_eq!(circle.distance_to(p(10.0, 10.0)), 5.0, "the middle of a circle is not on it");
        assert_eq!(circle.distance_to(p(10.0, 17.0)), 2.0);
        assert_eq!(circle.distance_to(p(13.0, 10.0)), 2.0);
        let arc = Entity::arc(p(0.0, 0.0), 10.0, 0.0, 90.0);
        assert_eq!(arc.distance_to(p(6.0, 8.0)), 0.0);
        assert_eq!(arc.distance_to(p(3.0, 4.0)), 5.0);
        assert_eq!(arc.distance_to(p(0.0, 0.0)), 10.0);
        // off the swept part, the nearer end
        assert_eq!(arc.distance_to(p(-3.0, 6.0)), 5.0);
        assert_eq!(arc.distance_to(p(10.0, -2.0)), 2.0);
        assert_eq!(arc.distance_to(p(-10.0, 0.0)), 200f64.sqrt());
        // the ends are the stored points: one trimmed onto 6,-8 is no distance from it
        let end = p(0.0, 0.0).angle_to(p(6.0, -8.0));
        let cut = Entity::Arc { center: p(0.0, 0.0), radius: 10.0, start: 90.0, end, from: p(0.0, 10.0), to: p(6.0, -8.0) };
        assert_eq!(cut.distance_to(p(6.0, -8.0)), 0.0);
        assert_eq!(cut.distance_to(p(9.0, -4.0)), 5.0);
        assert_eq!(cut.bounds(), Bounds::of(p(-10.0, -10.0), p(6.0, 10.0)));
        // a slot: nearest side, straight or round; its inside is not on it
        assert_eq!(slot().distance_to(p(120.0, 15.0)), 2.0);
        assert_eq!(slot().distance_to(p(160.0, 25.0)), 2.0);
        assert_eq!(slot().distance_to(p(120.0, 25.0)), 8.0);
        assert_eq!(slot().distance_to(p(150.0, 25.0)), 8.0);
        assert_eq!(Entity::straight(vec![p(1.0, 1.0)], false).distance_to(p(1.0, 3.0)), 2.0);
    }

    #[test]
    fn pick_takes_the_nearest_within_reach() {
        let p = Point::new;
        let mut d = Drawing::default();
        assert_eq!(d.pick(p(0.0, 0.0), 100.0), None);
        d.entities.push(Entity::Line { a: p(0.0, 0.0), b: p(10.0, 0.0) });
        d.entities.push(Entity::Circle { center: p(5.0, 0.0), radius: 3.0 });
        d.entities.push(Entity::Line { a: p(0.0, 1.0), b: p(10.0, 1.0) });
        assert_eq!(d.pick(p(5.0, 0.2), 0.5), Some(0));
        assert_eq!(d.pick(p(5.0, 0.8), 0.5), Some(2));
        assert_eq!(d.pick(p(5.0, 2.9), 0.5), Some(1));
        assert_eq!(d.pick(p(5.0, 2.2), 0.5), None, "nothing within reach");
        assert_eq!(d.pick(p(5.0, 2.2), 1.0), Some(1), "the reach decides");
        assert_eq!(d.pick(p(5.0, -0.5), 0.5), Some(0), "right at the limit still counts");
        // level between the two lines, the one drawn later
        assert_eq!(d.pick(p(1.0, 0.5), 0.5), Some(2));
        // where the circle crosses the first line both are at distance 0
        assert_eq!(d.pick(p(8.0, 0.0), 0.5), Some(1));
        // inside the circle, away from its outline, is empty space
        assert_eq!(d.pick(p(5.0, -1.5), 0.5), None);
    }

    #[test]
    fn lengths_and_areas() {
        use std::f64::consts::PI;
        let p = Point::new;
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs();
        let line = Entity::Line { a: p(1.0, 2.0), b: p(4.0, 6.0) };
        assert_eq!((line.length(), line.area()), (5.0, None));
        let circle = Entity::Circle { center: p(3.0, 3.0), radius: 2.0 };
        assert_eq!((circle.length(), circle.area()), (4.0 * PI, Some(4.0 * PI)));
        let arc = Entity::arc(p(0.0, 0.0), 10.0, 270.0, 90.0);
        assert_eq!((arc.length(), arc.area()), (10.0 * PI, None));
        let rect = Entity::straight(vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 20.0), p(0.0, 20.0)], true);
        assert_eq!((rect.length(), rect.area()), (100.0, Some(600.0)));
        // the same corners the other way round, and far from the origin
        let back = Entity::straight(vec![p(1e3, 20.0), p(1e3 + 30.0, 20.0), p(1e3 + 30.0, 0.0), p(1e3, 0.0)], true);
        assert_eq!(back.area(), Some(600.0));
        // open: three sides long and no area
        let open = Entity::straight(vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 20.0), p(0.0, 20.0)], false);
        assert_eq!((open.length(), open.area()), (80.0, None));
        // the slot: a 60 x 16 rectangle and two half discs of radius 8
        assert!(close(slot().length(), 120.0 + 16.0 * PI));
        assert!(close(slot().area().unwrap(), 960.0 + 64.0 * PI));
        // drawn the other way round its arcs have bulge -1
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let other_way =
            Entity::Polyline { verts: vec![v(90.0, 33.0, 0.0), v(150.0, 33.0, -1.0), v(150.0, 17.0, 0.0), v(90.0, 17.0, -1.0)], closed: true };
        assert!(close(other_way.area().unwrap(), 960.0 + 64.0 * PI));
        // arcs that cut into the outline take area away: a 60 x 16 rectangle with a half disc bitten out of each end
        let bitten =
            Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, -1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, -1.0)], closed: true };
        assert!(close(bitten.area().unwrap(), 960.0 - 64.0 * PI));
        assert!(close(bitten.length(), 120.0 + 16.0 * PI));
        // a circle as two half circles, and a D: a quarter disc less its triangle
        let round = Entity::Polyline { verts: vec![v(-5.0, 0.0, 1.0), v(5.0, 0.0, 1.0)], closed: true };
        assert!(close(round.area().unwrap(), 25.0 * PI));
        assert!(close(round.length(), 10.0 * PI));
        let quarter = 2f64.sqrt() - 1.0;
        let d = Entity::Polyline { verts: vec![v(10.0, 0.0, quarter), v(0.0, 10.0, 0.0)], closed: true };
        assert!(close(d.area().unwrap(), 25.0 * PI - 50.0));
        assert!(close(d.length(), 5.0 * PI + 200f64.sqrt()));
        // a long way round: three quarters of a circle of radius 10 and the chord back
        let most = Entity::Polyline { verts: vec![v(10.0, 0.0, (67.5f64).to_radians().tan()), v(0.0, -10.0, 0.0)], closed: true };
        assert!(close(most.area().unwrap(), 75.0 * PI + 50.0));
        assert!(close(most.length(), 15.0 * PI + 200f64.sqrt()));
        // one point is no outline
        assert_eq!(Entity::straight(vec![p(1.0, 1.0)], true).area(), None);
    }

    /// The area formula against a many-sided polygon standing in for the arcs.
    #[test]
    fn area_agrees_with_a_fine_polygon() {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: Point::new(x, y), bulge };
        let shapes = [
            vec![v(0.0, 0.0, 0.2), v(40.0, 5.0, -0.7), v(35.0, 40.0, 1.6), v(-5.0, 30.0, 0.0)],
            vec![v(3.0, -2.0, -0.3), v(1.0, 9.0, -0.3), v(12.0, 14.0, 0.0), v(20.0, 2.0, 0.45)],
            vec![v(-7.0, 0.0, 2.5), v(7.0, 0.0, 0.1)],
        ];
        for verts in shapes {
            let outline = Entity::Polyline { verts, closed: true };
            assert!(!crate::intersect::meets_itself(&outline));
            let Entity::Polyline { verts, .. } = &outline else { unreachable!() };
            let (mut twice, mut along) = (0.0, 0.0);
            for (i, (from, side)) in verts.iter().zip(outline.sides()).enumerate() {
                let to = verts[(i + 1) % verts.len()].p;
                // the side cut into short chords
                let mut pts: Vec<Point> = match side {
                    Entity::Line { .. } => vec![from.p, to],
                    Entity::Arc { center, radius, start, end, .. } => {
                        let n = 20000;
                        (0..=n).map(|i| center.polar(radius, start + sweep(start, end) * i as f64 / n as f64)).collect()
                    }
                    _ => unreachable!(),
                };
                // an arc is kept counterclockwise; one with a negative bulge is travelled the other way
                if from.bulge < 0.0 {
                    pts.reverse();
                }
                assert!(pts[0].dist(from.p) < 1e-9 && pts[pts.len() - 1].dist(to) < 1e-9);
                for w in pts.windows(2) {
                    twice += w[0].x * w[1].y - w[1].x * w[0].y;
                    along += w[0].dist(w[1]);
                }
            }
            let (area, length) = (outline.area().unwrap(), outline.length());
            assert!((area - twice.abs() / 2.0).abs() < 1e-6 * area, "{area} against {}", twice.abs() / 2.0);
            assert!((length - along).abs() < 1e-6 * length, "{length} against {along}");
        }
    }

    /// The slot of examples/plate.cmd: 60 between centres, 16 wide.
    fn slot() -> Entity {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: Point::new(x, y), bulge };
        Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)], closed: true }
    }

    #[test]
    fn polyline_sides_are_lines_and_arcs() {
        let p = Point::new;
        assert_eq!(
            slot().sides(),
            [
                Entity::Line { a: p(90.0, 17.0), b: p(150.0, 17.0) },
                Entity::arc(p(150.0, 25.0), 8.0, 270.0, 90.0),
                Entity::Line { a: p(150.0, 33.0), b: p(90.0, 33.0) },
                Entity::arc(p(90.0, 25.0), 8.0, 90.0, 270.0),
            ]
        );
        // an arc side ends on the vertices themselves, whichever way it is travelled
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let (a, b) = (p(0.1, 0.7), p(24.3, -9.9));
        for bulge in [0.37, -0.37] {
            let side = Entity::Polyline { verts: vec![v(a.x, a.y, bulge), v(b.x, b.y, 0.0)], closed: false }.sides().remove(0);
            let Entity::Arc { from, to, .. } = side else { panic!("{side:?}") };
            assert_eq!((from, to), if bulge > 0.0 { (a, b) } else { (b, a) });
        }
        // the round ends reach 8 beyond the corners
        assert_eq!(slot().bounds(), Bounds::of(p(82.0, 17.0), p(158.0, 33.0)));

        let open = Entity::straight(vec![p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0)], false);
        assert_eq!(open.sides().len(), 2);
        let closed = Entity::straight(vec![p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0)], true);
        assert_eq!(closed.sides()[2], Entity::Line { a: p(5.0, 5.0), b: p(0.0, 0.0) });
        // two half circles make a closed outline of two vertices
        let v = |x: f64, bulge: f64| Vertex { p: p(x, 0.0), bulge };
        let round = Entity::Polyline { verts: vec![v(-5.0, 1.0), v(5.0, 1.0)], closed: true };
        assert_eq!(round.sides().len(), 2);
        assert_eq!(round.bounds(), Bounds::of(p(-5.0, -5.0), p(5.0, 5.0)));
        // other entities are their own single side
        let line = Entity::Line { a: p(0.0, 0.0), b: p(1.0, 1.0) };
        assert_eq!(line.sides(), [line.clone()]);
        assert!(Entity::straight(vec![p(1.0, 1.0)], true).sides().is_empty());
    }
}
