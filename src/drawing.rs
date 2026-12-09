//! The drawing itself: the list of things drawn, in world units.

use crate::geom::{Bounds, Point, angle_in_sweep, arc_bounds, bulge_arc, dist_to_segment, sweep};
use crate::layer::{self, Layer};
use crate::props::{Look, Own};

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

    /// Whether the outline comes round to where it began: a circle, or a
    /// closed polyline of more than one corner.
    pub fn comes_round(&self) -> bool {
        match self {
            Entity::Circle { .. } => true,
            Entity::Polyline { verts, closed } => *closed && verts.len() > 1,
            Entity::Line { .. } | Entity::Arc { .. } => false,
        }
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

pub struct Drawing {
    pub entities: Vec<Entity>,
    /// The layers, in the order they were made. The first is `0` and is
    /// always there.
    pub layers: Vec<Layer>,
    /// The layer new shapes land on, by its place in `layers`. It is
    /// never off or frozen, so what is drawn is seen.
    pub current: usize,
    /// The layer of each entity, by its place in `layers`, in step with
    /// `entities`. An entity that has no number here yet is on layer `0`:
    /// that is where one pushed straight onto `entities` is.
    places: Vec<usize>,
    /// What each entity has of its own in place of what its layer gives
    /// it, in step with `entities` as `places` is. An entity that has no
    /// entry yet has nothing of its own.
    owns: Vec<Own>,
    /// The line type scale: how many times the size their patterns have
    /// the dashes and gaps of every broken line in the drawing are, in
    /// drawing units. 1 in a new drawing, and always more than nothing.
    pub ltscale: f64,
}

/// How the objects of a drawing are filed and drawn, apart from their
/// shapes: the layers, which of them is current, the layer of each object
/// and what it has of its own, and the line type scale. Taken before a
/// line of `layer` or `properties` is carried out, to go back to if the
/// line turns out to have a mistake in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Filing {
    layers: Vec<Layer>,
    current: usize,
    places: Vec<usize>,
    owns: Vec<Own>,
    ltscale: f64,
}

impl Filing {
    /// The names of the layers made since this was taken: those `now`
    /// has at the end of its list, beyond as many as there were.
    pub fn made_since<'a>(&self, now: &'a Drawing) -> Vec<&'a str> {
        now.layers.iter().skip(self.layers.len()).map(|layer| layer.name.as_str()).collect()
    }
}

impl Default for Drawing {
    fn default() -> Drawing {
        Drawing::of(Vec::new())
    }
}

impl Drawing {
    /// A drawing of these entities, all on layer `0`.
    pub fn of(entities: Vec<Entity>) -> Drawing {
        Drawing { entities, layers: vec![Layer::new(layer::FIRST)], current: 0, places: Vec::new(), owns: Vec::new(), ltscale: 1.0 }
    }

    /// Whether the drawing has any layer besides `0`. One that has not
    /// looks, lists and behaves as if there were no layers at all.
    pub fn layered(&self) -> bool {
        self.layers.len() > 1
    }

    /// The place in `layers` of the layer the entity at `index` is on.
    pub fn layer_of(&self, index: usize) -> usize {
        self.places.get(index).copied().filter(|&layer| layer < self.layers.len()).unwrap_or(0)
    }

    /// The layer the entity at `index` is on.
    pub fn layer(&self, index: usize) -> &Layer {
        &self.layers[self.layer_of(index)]
    }

    /// Whether the entity at `index` is on the screen: its layer is on and
    /// not frozen. Only what is seen can be pointed at or snapped to.
    pub fn seen(&self, index: usize) -> bool {
        self.layer(index).seen()
    }

    /// Whether the entity at `index` is seen and its layer is not locked,
    /// so that pointing at it can select it or change it.
    pub fn open(&self, index: usize) -> bool {
        let layer = self.layer(index);
        layer.seen() && !layer.locked
    }

    /// The place of the layer called `name`, whatever the case of its letters.
    pub fn find_layer(&self, name: &str) -> Option<usize> {
        self.layers.iter().position(|layer| layer.name.eq_ignore_ascii_case(name))
    }

    /// How many entities are on the layer at `layer`.
    pub fn count_on(&self, layer: usize) -> usize {
        (0..self.entities.len()).filter(|&i| self.layer_of(i) == layer).count()
    }

    /// The colour, lineweight and line type the entity at `index` has of its
    /// own, each `None` where it takes its layer's, and its line type scale.
    pub fn own(&self, index: usize) -> Own {
        self.owns.get(index).copied().unwrap_or_default()
    }

    /// Gives the entity at `index` these of its own, in place of what it had.
    pub fn set_own(&mut self, index: usize, own: Own) {
        self.in_step();
        if let Some(entry) = self.owns.get_mut(index) {
            *entry = own;
        }
    }

    /// How the entity at `index` is drawn: what it has of its own, and for
    /// the rest what its layer has; its dashes at the drawing's line type
    /// scale times its own.
    pub fn look(&self, index: usize) -> Look {
        let (own, layer) = (self.own(index), self.layer(index));
        Look {
            color: own.color.unwrap_or(layer.color),
            weight: own.weight.unwrap_or(layer.weight),
            line_type: own.line_type.unwrap_or(layer.line_type),
            scale: self.ltscale * own.scale(),
        }
    }

    /// How the objects are filed and drawn now, written out for every
    /// object, so that two of these are equal exactly when nothing differs.
    pub fn filing(&self) -> Filing {
        let count = self.entities.len();
        Filing {
            layers: self.layers.clone(),
            current: self.current,
            places: (0..count).map(|i| self.layer_of(i)).collect(),
            owns: (0..count).map(|i| self.own(i)).collect(),
            ltscale: self.ltscale,
        }
    }

    /// Files the objects as they were when `filing` was taken. It has to
    /// be of the same objects: false, and nothing done, if the drawing
    /// has more or fewer by now.
    pub fn refile(&mut self, filing: Filing) -> bool {
        if filing.places.len() != self.entities.len() {
            return false;
        }
        self.layers = filing.layers;
        self.current = filing.current;
        self.places = filing.places;
        self.owns = filing.owns;
        self.ltscale = filing.ltscale;
        true
    }

    /// Brings `places` and `owns` into step with `entities`.
    fn in_step(&mut self) {
        self.places.resize(self.entities.len(), 0);
        self.owns.resize(self.entities.len(), Own::default());
    }

    /// Whether every entity has its layer written down: true unless an
    /// entity has been pushed straight onto `entities`.
    #[cfg(test)]
    pub fn in_step_now(&self) -> bool {
        self.places.len() == self.entities.len() && self.owns.len() == self.entities.len()
    }

    /// Adds an entity on the current layer, at the end of the drawing.
    pub fn add(&mut self, entity: Entity) {
        self.add_on(entity, self.current);
    }

    /// Adds an entity on the layer at `layer`, at the end of the drawing,
    /// with nothing of its own.
    pub fn add_on(&mut self, entity: Entity, layer: usize) {
        self.add_filed(entity, (layer, Own::default()));
    }

    /// Where the entity at `index` is filed: its layer, and what it has of
    /// its own. What is made from an entity is filed as it is.
    pub fn filed(&self, index: usize) -> (usize, Own) {
        (self.layer_of(index), self.own(index))
    }

    /// Adds an entity filed as `filed` says, at the end of the drawing.
    pub fn add_filed(&mut self, entity: Entity, filed: (usize, Own)) {
        self.in_step();
        self.entities.push(entity);
        self.places.push(if filed.0 < self.layers.len() { filed.0 } else { 0 });
        self.owns.push(filed.1);
    }

    /// Adds an entity made from the one at `index`: on its layer, with
    /// what it has of its own.
    pub fn add_like(&mut self, entity: Entity, index: usize) {
        self.add_filed(entity, self.filed(index));
    }

    /// Takes the last entity out again.
    pub fn pop(&mut self) -> Option<Entity> {
        self.in_step();
        self.places.pop();
        self.owns.pop();
        self.entities.pop()
    }

    /// Takes the entities at `gone` (ascending) out of the drawing. Those
    /// after them move up.
    pub fn remove_all(&mut self, gone: &[usize]) {
        self.in_step();
        let mut place = 0;
        self.entities.retain(|_| {
            place += 1;
            gone.binary_search(&(place - 1)).is_err()
        });
        place = 0;
        self.places.retain(|_| {
            place += 1;
            gone.binary_search(&(place - 1)).is_err()
        });
        place = 0;
        self.owns.retain(|_| {
            place += 1;
            gone.binary_search(&(place - 1)).is_err()
        });
    }

    /// Puts the entity at `index` on the layer at `layer`.
    pub fn put_on(&mut self, index: usize, layer: usize) {
        self.in_step();
        if let (Some(place), true) = (self.places.get_mut(index), layer < self.layers.len()) {
            *place = layer;
        }
    }

    /// Takes the layer at `layer` out of the list. It has to be empty, and
    /// neither `0` nor the current one; false if it is not.
    pub fn remove_layer(&mut self, layer: usize) -> bool {
        if layer == 0 || layer >= self.layers.len() || layer == self.current || self.count_on(layer) > 0 {
            return false;
        }
        self.in_step();
        self.layers.remove(layer);
        // The layers after it have moved up one.
        for place in self.places.iter_mut().filter(|place| **place > layer) {
            *place -= 1;
        }
        if self.current > layer {
            self.current -= 1;
        }
        true
    }

    /// The entity pointed at from `p` with a reach of `reach`: the nearest
    /// that is seen, as its place in `entities`. One on a locked layer is
    /// given only when nothing else is within reach, so that a locked
    /// object never stands in the way of the one beside it. Of two equally
    /// near, the one drawn later.
    pub fn pick(&self, p: Point, reach: f64) -> Option<usize> {
        let mut best: Option<(usize, f64, bool)> = None;
        for (i, entity) in self.entities.iter().enumerate() {
            if !self.seen(i) {
                continue;
            }
            let (d, open) = (entity.distance_to(p), self.open(i));
            if d <= reach && best.is_none_or(|(_, nearest, was_open)| if open == was_open { d <= nearest } else { open }) {
                best = Some((i, d, open));
            }
        }
        best.map(|(i, ..)| i)
    }

    /// The last entity drawn that is seen.
    pub fn last_seen(&self) -> Option<usize> {
        (0..self.entities.len()).rev().find(|&i| self.seen(i))
    }

    /// The box round everything that is not on a frozen layer.
    pub fn bounds(&self) -> Option<Bounds> {
        let thawed = self.entities.iter().enumerate().filter(|(i, _)| !self.layer(*i).frozen);
        thawed.map(|(_, entity)| entity.bounds()).reduce(Bounds::union)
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

    /// Lines level at y = 0, 10, 20 ... on the layers named, which are made
    /// as they are first met.
    fn on_layers(names: &[&str]) -> Drawing {
        let mut d = Drawing::default();
        for (nth, name) in names.iter().enumerate() {
            let layer = d.find_layer(name).unwrap_or_else(|| {
                d.layers.push(Layer::new(name));
                d.layers.len() - 1
            });
            let y = 10.0 * nth as f64;
            d.add_on(Entity::Line { a: Point::new(0.0, y), b: Point::new(50.0, y) }, layer);
        }
        d
    }

    fn names(d: &Drawing) -> Vec<&str> {
        (0..d.entities.len()).map(|i| d.layer(i).name.as_str()).collect()
    }

    #[test]
    fn the_filing_of_a_drawing_is_kept_compared_and_put_back() {
        let mut d = on_layers(&["A", "B", "A"]);
        let kept = d.filing();
        // the same however it is asked for, and however the lists stand behind it
        assert!(d.filing() == kept);
        d.entities.push(Entity::Circle { center: Point::ORIGIN, radius: 9.0 });
        assert!(d.filing() != kept, "one object more");
        d.entities.pop();
        assert!(d.filing() == kept);
        // each thing it holds makes it differ
        d.put_on(0, 2);
        assert!(d.filing() != kept, "an object on another layer");
        assert!(d.refile(kept.clone()) && d.filing() == kept);
        d.set_own(1, Own { color: Some(0xff0000), ..Own::default() });
        assert!(d.filing() != kept, "an object with a colour of its own");
        assert!(d.refile(kept.clone()));
        d.layers[1].color = 0x00ff00;
        assert!(d.filing() != kept, "a layer of another colour");
        assert!(d.refile(kept.clone()));
        d.current = 1;
        assert!(d.filing() != kept, "another current layer");
        assert!(d.refile(kept.clone()));
        d.ltscale = 2.0;
        assert!(d.filing() != kept, "another line type scale");
        assert!(d.refile(kept.clone()));
        // layers made since are named, a layer renamed is not; and all of it goes back
        assert!(kept.made_since(&d).is_empty());
        d.layers[1].name = "Q".to_string();
        d.layers.push(Layer::new("C"));
        d.layers.push(Layer::new("D"));
        d.put_on(2, 3);
        assert_eq!(kept.made_since(&d), ["C", "D"]);
        assert!(d.refile(kept.clone()));
        assert_eq!((names(&d), d.layers.len(), d.current, d.ltscale), (vec!["A", "B", "A"], 3, 0, 1.0));
        assert!(d.filing() == kept && d.in_step_now());
        // it is the filing of these objects: with one more or one fewer it is not put back
        d.add(Entity::Circle { center: Point::ORIGIN, radius: 9.0 });
        d.layers[1].color = 0x00ff00;
        assert!(!d.refile(kept.clone()));
        assert_eq!(d.layers[1].color, 0x00ff00, "nothing done");
        d.pop();
        d.pop();
        assert!(!d.refile(kept));
    }

    #[test]
    fn every_entity_has_a_layer() {
        let mut d = Drawing::default();
        assert_eq!((d.layers.len(), d.layers[0].name.as_str(), d.current, d.layered()), (1, "0", 0, false));
        // pushed straight onto the list, an entity is on layer 0, and what is added after is in step
        d.entities.push(Entity::Circle { center: Point::ORIGIN, radius: 1.0 });
        assert!(!d.in_step_now());
        assert_eq!(d.layer_of(0), 0);
        d.layers.push(Layer::new("A"));
        d.layers.push(Layer::new("B"));
        assert!(d.layered());
        d.current = 2;
        d.add(Entity::Circle { center: Point::ORIGIN, radius: 2.0 });
        d.add_on(Entity::Circle { center: Point::ORIGIN, radius: 3.0 }, 1);
        d.add_on(Entity::Circle { center: Point::ORIGIN, radius: 4.0 }, 7);
        assert!(d.in_step_now());
        assert_eq!(names(&d), ["0", "B", "A", "0"], "a layer that is not there is layer 0");
        assert_eq!((d.count_on(0), d.count_on(1), d.count_on(2)), (2, 1, 1));
        assert_eq!((d.find_layer("a"), d.find_layer("B"), d.find_layer("C")), (Some(1), Some(2), None));
        // the last one off again, and one moved to another layer
        assert_eq!(d.pop(), Some(Entity::Circle { center: Point::ORIGIN, radius: 4.0 }));
        d.put_on(0, 1);
        d.put_on(1, 9);
        d.put_on(9, 1);
        assert_eq!(names(&d), ["A", "B", "A"]);
        assert!(d.in_step_now());
        let mut empty = Drawing::default();
        assert_eq!(empty.pop(), None);
        assert!(empty.in_step_now());
    }

    #[test]
    fn taking_entities_out_keeps_the_rest_on_their_layers() {
        let mut d = on_layers(&["A", "B", "C", "A", "B", "C"]);
        d.remove_all(&[0, 4]);
        assert_eq!(names(&d), ["B", "C", "A", "C"]);
        assert_eq!(d.entities.iter().map(|e| e.bounds().min.y).collect::<Vec<_>>(), [10.0, 20.0, 30.0, 50.0]);
        d.remove_all(&[]);
        assert_eq!(d.entities.len(), 4);
        d.remove_all(&[0, 1, 2, 3]);
        assert!(d.entities.is_empty() && d.in_step_now());
    }

    #[test]
    fn a_layer_is_taken_out_only_when_it_is_empty_and_not_in_use() {
        let mut d = on_layers(&["A", "C", "C"]);
        d.layers.insert(2, Layer::new("B"));
        // the entities on C were on the layer at place 2, which is B now: put them back
        d.put_on(1, 3);
        d.put_on(2, 3);
        assert_eq!(names(&d), ["A", "C", "C"]);
        d.current = 3;
        assert!(!d.remove_layer(0), "layer 0 stays");
        assert!(!d.remove_layer(1), "A has an entity on it");
        assert!(!d.remove_layer(3), "C is the current layer");
        assert!(!d.remove_layer(4), "there is no such layer");
        assert_eq!(d.layers.len(), 4);
        assert!(d.remove_layer(2));
        assert_eq!(d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["0", "A", "C"]);
        assert_eq!(names(&d), ["A", "C", "C"], "the entities after it are on the layers they were on");
        assert_eq!(d.layers[d.current].name, "C");
    }

    #[test]
    fn what_is_seen_and_what_can_be_changed() {
        let mut d = on_layers(&["A", "B", "C", "D"]);
        d.layers[2].on = false;
        d.layers[3].frozen = true;
        d.layers[4].locked = true;
        assert_eq!((0..4).map(|i| d.seen(i)).collect::<Vec<_>>(), [true, false, false, true]);
        assert_eq!((0..4).map(|i| d.open(i)).collect::<Vec<_>>(), [true, false, false, false]);
        assert_eq!(d.last_seen(), Some(3));
        d.layers[4].frozen = true;
        assert_eq!(d.last_seen(), Some(0));
        d.layers[1].on = false;
        assert_eq!(d.last_seen(), None);
        // the box round the drawing leaves out what is frozen, not what is off
        assert_eq!(d.bounds(), Some(Bounds::of(Point::new(0.0, 0.0), Point::new(50.0, 10.0))));
        d.layers[2].frozen = true;
        assert_eq!(d.bounds(), Some(Bounds::of(Point::new(0.0, 0.0), Point::new(50.0, 0.0))));
        d.layers[1].frozen = true;
        assert_eq!(d.bounds(), None);
    }

    #[test]
    fn pick_passes_over_what_is_hidden_and_puts_locked_last() {
        let p = Point::new;
        // lines at y = 0 (A), 1 (B) and 2 (C)
        let mut d = Drawing::default();
        for (y, name) in [(0.0, "A"), (1.0, "B"), (2.0, "C")] {
            d.layers.push(Layer::new(name));
            d.add_on(Entity::Line { a: p(0.0, y), b: p(50.0, y) }, d.layers.len() - 1);
        }
        assert_eq!(d.pick(p(25.0, 1.1), 3.0), Some(1));
        // off or frozen, the line is not there to be pointed at
        d.layers[2].on = false;
        assert_eq!(d.pick(p(25.0, 1.1), 3.0), Some(2));
        assert_eq!(d.pick(p(25.0, 1.1), 0.5), None);
        d.layers[2].on = true;
        d.layers[2].frozen = true;
        assert_eq!(d.pick(p(25.0, 1.1), 3.0), Some(2));
        d.layers[2].frozen = false;
        // locked, it is given only when nothing else is within reach
        d.layers[2].locked = true;
        assert_eq!(d.pick(p(25.0, 1.1), 3.0), Some(2), "the line at 2 is further off but can be changed");
        assert_eq!(d.pick(p(25.0, 1.1), 0.5), Some(1), "nothing else within reach");
        d.layers[1].locked = true;
        d.layers[3].locked = true;
        assert_eq!(d.pick(p(25.0, 1.1), 3.0), Some(1), "all locked: the nearest");
        assert_eq!(d.pick(p(25.0, 1.5), 3.0), Some(2), "and of two equally near the one drawn later");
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
