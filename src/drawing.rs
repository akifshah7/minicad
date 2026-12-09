//! The drawing itself: the list of things drawn, in world units.

use crate::block::{Block, Part};
use crate::dimension::{self, Measure};
use crate::dimstyle::{self, Named, Style};
use crate::geom::{Bounds, Point, angle_in_sweep, arc_bounds, bulge_arc, dist_to_segment, sweep};
use crate::hatch::{self, Fill};
use crate::layer::{self, Layer};
use crate::leader::{self, Spot, Went};
use crate::props::{Look, Own};
use crate::region::{Area, Map};
use crate::text::{self, Justify};
use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

pub mod dxf;
pub mod file;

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
    /// The distance between `a` and `b`, written beside them on a
    /// dimension line through `at` (`dimension.rs`). The number is not
    /// kept: it is worked out from the two points. What the points are
    /// attached to is kept beside the entity, in `Drawing`, as its layer is.
    ///
    /// `style`, here and in the two kinds below, is the settings of the
    /// dimension style it is drawn in, copied from the style whenever that
    /// changes (`Drawing::set_style`), so that the dimension can be drawn,
    /// measured for a box and pointed at by itself.
    Dimension { a: Point, b: Point, at: Point, kind: Measure, style: Style },
    /// The radius of the circle or the arc about `center`, or with `across`
    /// its diameter, written at `at` (`dimension::round_layout`). `sweep` is
    /// the two angles an arc runs between, counterclockwise; a circle has
    /// none. The centre, the radius and the sweep are those of the object
    /// the dimension is attached to, copied whenever that changes.
    Radial { center: Point, radius: f64, at: Point, across: bool, sweep: Option<(f64, f64)>, style: Style },
    /// The angle between two lines, each given by two points of it, drawn
    /// as an arc through `at` about the point where they meet
    /// (`dimension::angle_layout`). Two lines make four angles: `back` says,
    /// for each line, that the one meant lies from the corner the way from
    /// the line's second point to its first, not from its first to its
    /// second. That goes on being true however the lines are turned.
    Angular { legs: [[Point; 2]; 2], back: [bool; 2], at: Point, style: Style },
    /// One line of text, or a note of several (`text.rs`). `at` is the
    /// point of the baseline of the first line that `justify` says,
    /// `height` the height of a capital in drawing units, and `angle` the
    /// way it reads, in degrees counterclockwise from +X, from 0 up to but
    /// not 360. There is at least one line, and no line is empty.
    Text { at: Point, height: f64, angle: f64, justify: Justify, lines: Vec<String> },
    /// An area filled in or ruled with lines (`hatch.rs`). `loops` are the
    /// closed outlines round it, each a run of corners as a closed
    /// polyline has: the outside counterclockwise, and clockwise each hole
    /// that is left clear. The lines of a ruling are not kept; one of them
    /// goes through `origin`. Which objects the outlines were taken from
    /// is kept beside the entity, in `Drawing`, as its layer is: while
    /// the hatch is tied to them, `loops` is what they shut in now.
    Hatch { loops: Vec<Vec<Vertex>>, fill: Fill, origin: Point },
    /// A line with an arrowhead on its first point, through one or two
    /// more, and a note of one line beside its last (`leader.rs`,
    /// `dimension::leader_layout`). The size of the arrowhead, the height
    /// of the note and the gap before it are those of `style`, as for a
    /// dimension. Which shape the arrow is on is kept beside the entity,
    /// in `Drawing`, as its layer is.
    Leader { points: Vec<Point>, text: String, style: Style },
    /// A block put into the drawing (`block.rs`): the parts of `block`,
    /// each as far from `at` as it is from the base point of the block,
    /// and all of them turned about `at` by `angle` degrees,
    /// counterclockwise, as `rotate` would turn them. The angle is the
    /// number that was given, and 0 for a block that is not turned.
    Insert { block: Rc<Block>, at: Point, angle: f64 },
}

/// A circle or an arc as a radius or a diameter is measured of it: its
/// centre, its radius, and the two angles an arc runs between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub center: Point,
    pub radius: f64,
    pub sweep: Option<(f64, f64)>,
}

/// A point of an object that has a name, which a dimension can be on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    /// An end of a line or an arc: the first, or with `far` the second.
    End { far: bool },
    /// A corner of a polyline, counted from 0, and how many corners the
    /// polyline had when this was last looked up. With another number of
    /// corners it has been made over, and the count no longer says which.
    Corner { nth: usize, of: usize },
    /// The centre of a circle or an arc.
    Centre,
    /// A circle or an arc itself, for its radius.
    Round,
    /// An arc side of a polyline, for its radius: the side that leaves
    /// corner `nth`, and how many corners the polyline had, as for `Corner`.
    Side { nth: usize, of: usize },
}

/// What one point of a dimension is attached to: an object, by the number
/// it keeps for as long as it is in the drawing, and a point of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tie {
    pub id: u64,
    pub on: On,
}

/// What is kept beside a dimension: what it is attached to, and the
/// dimension as it was when it was last brought up to date, which tells
/// what has been done to it since from what has been done to the objects
/// it is on.
///
/// A distance has a tie for each of its two points. A radius or a diameter
/// has one, the first, to its circle or arc. An angle has four, to the two
/// points of its first line and then of its second. Nothing for a point
/// that is free.
///
/// A hatch has `bound`: the objects its area lies between. A leader has
/// `grip`: the shape its arrow is on.
#[derive(Clone, Debug, Default, PartialEq)]
struct Hold {
    ties: [Option<Tie>; 4],
    settled: Option<Entity>,
    bound: Option<Bound>,
    grip: Option<Grip>,
}

/// What the arrow of a leader is tied to.
#[derive(Clone, Debug, PartialEq)]
struct Grip {
    /// The number of the shape the arrow is on.
    id: u64,
    /// Where on its outline.
    spot: Spot,
    /// The shape as it was when the leader was last brought up to date.
    was: Entity,
}

/// What became of a leader when the drawing changed.
#[derive(Clone, Debug, PartialEq)]
pub enum LeaderNote {
    /// The leader at this place was moved, turned or scaled without the
    /// shape its arrow is on: the arrow has stayed on the shape, at `at`,
    /// and the rest is where it was put.
    Stays { leader: usize, at: Point },
    /// The shape its arrow was on, a `kind`, is no longer in the drawing:
    /// it is left as it was drawn and is tied to nothing from now on.
    Loose { leader: usize, kind: &'static str },
}

/// What a hatch is tied to: the objects its outlines are pieces of.
#[derive(Clone, Debug, PartialEq)]
struct Bound {
    /// Each side its outlines run along, as the number of the object, the
    /// side of it, and whether the outline runs the way the side does.
    /// With the area on the left of its outline, this says which of the
    /// areas between the objects the hatch is in, however they are moved.
    pieces: Vec<(u64, usize, bool)>,
    /// The objects round the outside of the area, each with the way the
    /// outline runs along it. For as long as the hatch is the area between
    /// these, each gone along that way, it is the same area, whatever
    /// shape it takes and whatever becomes of the holes in it.
    outside: Vec<(u64, bool)>,
    /// The objects, each as it was when the hatch was last brought up to
    /// date.
    objects: Vec<(u64, Entity)>,
    /// A point in the area.
    seed: Point,
    /// The objects are all there, but do not shut the area in as things
    /// stand: the hatch is left as it was drawn until they do again.
    open: bool,
}

/// What became of a hatch when the drawing changed.
#[derive(Clone, Debug, PartialEq)]
pub enum HatchNote {
    /// The hatch at this place was moved, turned or scaled without its
    /// boundary, and has stayed in it.
    Stays { hatch: usize },
    /// So many objects of its boundary are no longer in the drawing, and
    /// what is left does not shut its area in: it is left as it was drawn
    /// and is tied to nothing from now on.
    Loose { hatch: usize, gone: usize },
    /// The objects of its boundary are all there but no longer shut its
    /// area in: it is left as it was drawn, and stays tied to them.
    Open { hatch: usize },
    /// They shut it in again, and it has followed them.
    Closed { hatch: usize },
}

/// A point as a key: two points that are equal are one key, a negative
/// zero and zero among them.
fn spot(p: Point) -> (u64, u64) {
    ((p.x + 0.0).to_bits(), (p.y + 0.0).to_bits())
}

/// The ends and corners, and the centres, of the objects of a drawing by
/// where they are.
#[derive(Default)]
struct Spots {
    ends: HashMap<(u64, u64), Vec<(usize, On)>>,
    centres: HashMap<(u64, u64), Vec<(usize, On)>>,
}

/// A point of a dimension that has come loose: what it was on is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loosed {
    /// The place of the dimension in the drawing.
    pub dim: usize,
    /// Which of its ties, counted from 0: the second point of a distance
    /// is 1, and the circle of a radius 0.
    pub which: usize,
    /// Where the point is, and stays; the centre of a radius or a diameter.
    pub at: Point,
}

impl Entity {
    /// The point of this object that `on` names, if it has such a point.
    pub fn point_on(&self, on: On) -> Option<Point> {
        match (self, on) {
            (Entity::Line { a, b }, On::End { far }) => Some(if far { *b } else { *a }),
            (Entity::Arc { from, to, .. }, On::End { far }) => Some(if far { *to } else { *from }),
            (Entity::Polyline { verts, .. }, On::Corner { nth, .. }) => verts.get(nth).map(|v| v.p),
            (Entity::Circle { center, .. } | Entity::Arc { center, .. }, On::Centre) => Some(*center),
            _ => None,
        }
    }

    /// The points of this object a dimension can be on that are of the
    /// sort `like` is: its ends and corners, or its centre.
    pub fn named(&self, like: On) -> Vec<(On, Point)> {
        match (self, like) {
            (Entity::Line { a, b }, On::End { .. } | On::Corner { .. }) => {
                vec![(On::End { far: false }, *a), (On::End { far: true }, *b)]
            }
            (Entity::Arc { from, to, .. }, On::End { .. } | On::Corner { .. }) => {
                vec![(On::End { far: false }, *from), (On::End { far: true }, *to)]
            }
            (Entity::Polyline { verts, .. }, On::End { .. } | On::Corner { .. }) => {
                verts.iter().enumerate().map(|(nth, v)| (On::Corner { nth, of: verts.len() }, v.p)).collect()
            }
            (Entity::Circle { center, .. } | Entity::Arc { center, .. }, On::Centre) => vec![(On::Centre, *center)],
            _ => Vec::new(),
        }
    }

    /// The circle or the arc of this object that `on` names, if it has it.
    pub fn curve_on(&self, on: On) -> Option<Curve> {
        match (self, on) {
            (Entity::Circle { center, radius }, On::Round) => Some(Curve { center: *center, radius: *radius, sweep: None }),
            (Entity::Arc { center, radius, start, end, .. }, On::Round) => {
                Some(Curve { center: *center, radius: *radius, sweep: Some((*start, *end)) })
            }
            (Entity::Polyline { verts, .. }, On::Side { nth, of }) if verts.len() == of => {
                self.curves().into_iter().find(|(side, _)| *side == On::Side { nth, of }).map(|(_, curve)| curve)
            }
            _ => None,
        }
    }

    /// Every circle and arc of this object a radius can be measured of:
    /// the object itself, or the arc sides of a polyline.
    pub fn curves(&self) -> Vec<(On, Curve)> {
        match self {
            Entity::Circle { .. } | Entity::Arc { .. } => self.curve_on(On::Round).map(|curve| (On::Round, curve)).into_iter().collect(),
            Entity::Polyline { verts, .. } => {
                let sides = self.sides();
                let arcs = sides.iter().enumerate().filter_map(|(nth, side)| match side {
                    Entity::Arc { center, radius, start, end, .. } => {
                        Some((On::Side { nth, of: verts.len() }, Curve { center: *center, radius: *radius, sweep: Some((*start, *end)) }))
                    }
                    _ => None,
                });
                arcs.collect()
            }
            _ => Vec::new(),
        }
    }

    /// Whether this is a dimension of any kind: it measures other objects
    /// and is not a shape itself.
    pub fn is_dimension(&self) -> bool {
        matches!(self, Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. })
    }

    pub fn is_text(&self) -> bool {
        matches!(self, Entity::Text { .. })
    }

    pub fn is_hatch(&self) -> bool {
        matches!(self, Entity::Hatch { .. })
    }

    pub fn is_leader(&self) -> bool {
        matches!(self, Entity::Leader { .. })
    }

    pub fn is_insert(&self) -> bool {
        matches!(self, Entity::Insert { .. })
    }

    /// The parts of an inserted block where it has them, each on its
    /// layer and with what it has of its own; nothing for any other
    /// object.
    pub fn placed(&self) -> Vec<Part> {
        match self {
            Entity::Insert { block, at, angle } => block.placed(*at, *angle),
            _ => Vec::new(),
        }
    }

    /// Whether this is a dimension, a text, a hatch, a leader or an
    /// inserted block: something put on the drawing, not a shape of it.
    /// It is drawn from strokes worked out for it, whole whatever its line
    /// type, has no point of its own for a snap to find (the parts of an
    /// inserted block have theirs, `Drawing::shapes`), and is not cut,
    /// carried on, copied beside or rounded.
    pub fn annotates(&self) -> bool {
        self.is_dimension() || self.is_text() || self.is_hatch() || self.is_leader() || self.is_insert()
    }

    /// What a text is drawn with; nothing for any other object.
    pub fn written(&self) -> Option<text::Layout> {
        match self {
            Entity::Text { at, height, angle, justify, lines } => Some(text::layout(*at, *height, *angle, *justify, lines)),
            _ => None,
        }
    }

    /// The strokes a dimension, a leader or a text is drawn with, or the
    /// lines a hatch is ruled with (none for a solid one); nothing for a
    /// shape.
    pub fn strokes(&self) -> Option<Vec<(Point, Point)>> {
        if let Entity::Hatch { loops, fill, origin } = self {
            return Some(hatch::strokes(loops, *fill, *origin));
        }
        self.drawn().map(|drawn| drawn.strokes).or_else(|| self.written().map(|written| written.strokes))
    }

    /// What a dimension or a leader is drawn with; nothing for any other
    /// object.
    pub fn drawn(&self) -> Option<dimension::Layout> {
        match self {
            Entity::Dimension { a, b, at, kind, style } => Some(dimension::layout(*a, *b, *at, *kind, style)),
            Entity::Radial { center, radius, at, across, sweep, style } => {
                Some(dimension::round_layout(*center, *radius, *at, *across, *sweep, style))
            }
            Entity::Angular { legs, back, at, style } => Some(dimension::angle_layout(*legs, *back, *at, style)),
            Entity::Leader { points, text, style } => Some(dimension::leader_layout(points, text, style)),
            _ => None,
        }
    }

    /// What a dimension reads, as it is written; nothing for any other object.
    pub fn reads(&self) -> Option<String> {
        match self {
            Entity::Dimension { a, b, kind, style, .. } => Some(dimension::text(*a, *b, *kind, style)),
            Entity::Radial { radius, across, style, .. } => Some(dimension::round_text(*radius, *across, style)),
            Entity::Angular { legs, back, style, .. } => Some(dimension::angle_text(*legs, *back, style)),
            _ => None,
        }
    }

    /// What a dimension measures, in drawing units or in degrees, as
    /// exactly as it is kept: the number its style rounds to write it.
    /// Nothing for any other object.
    pub fn measures(&self) -> Option<f64> {
        match self {
            Entity::Dimension { a, b, kind, .. } => Some(dimension::measure(*a, *b, *kind)),
            Entity::Radial { radius, across, .. } => Some(if *across { 2.0 * radius } else { *radius }),
            Entity::Angular { legs, back, .. } => Some(dimension::angle(*legs, *back)),
            _ => None,
        }
    }

    /// The settings of the style a dimension or a leader is drawn in;
    /// nothing for any other object.
    pub fn style(&self) -> Option<Style> {
        match self {
            Entity::Dimension { style, .. } | Entity::Radial { style, .. } | Entity::Angular { style, .. } | Entity::Leader { style, .. } => Some(*style),
            _ => None,
        }
    }

    /// Gives a dimension or a leader these settings to be drawn with;
    /// false for any other object.
    pub fn restyle(&mut self, settings: Style) -> bool {
        match self {
            Entity::Dimension { style, .. } | Entity::Radial { style, .. } | Entity::Angular { style, .. } | Entity::Leader { style, .. } => {
                *style = settings;
                true
            }
            _ => false,
        }
    }

    /// Whether `on` still names the point it named: the object is of the
    /// kind it was, and a polyline has the corners it had.
    fn as_it_was(&self, on: On) -> bool {
        match (self, on) {
            (Entity::Line { .. } | Entity::Arc { .. }, On::End { .. }) => true,
            (Entity::Polyline { verts, .. }, On::Corner { nth, of }) => verts.len() == of && nth < of,
            (Entity::Circle { .. } | Entity::Arc { .. }, On::Centre) => true,
            _ => false,
        }
    }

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
            Entity::Line { .. }
            | Entity::Arc { .. }
            | Entity::Dimension { .. }
            | Entity::Radial { .. }
            | Entity::Angular { .. }
            | Entity::Text { .. }
            | Entity::Hatch { .. }
            | Entity::Leader { .. }
            | Entity::Insert { .. } => false,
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
            Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Leader { .. } => {
                self.drawn().map_or(f64::INFINITY, |drawn| drawn.distance_to(p))
            }
            Entity::Text { .. } => self.written().map_or(f64::INFINITY, |written| written.distance_to(p)),
            // A solid hatch is pointed at anywhere in its area, a ruled one
            // on one of its lines.
            Entity::Hatch { loops, fill, origin } => {
                let lines = hatch::strokes(loops, *fill, *origin);
                if *fill == Fill::Solid && hatch::inside(loops, p) {
                    0.0
                } else if lines.is_empty() {
                    hatch::sides(loops).iter().map(|side| side.distance_to(p)).fold(f64::INFINITY, f64::min)
                } else {
                    lines.iter().map(|&(from, to)| dist_to_segment(p, from, to)).fold(f64::INFINITY, f64::min)
                }
            }
            // The nearest of its parts.
            Entity::Insert { .. } => self.placed().iter().map(|part| part.entity.distance_to(p)).fold(f64::INFINITY, f64::min),
        }
    }

    /// How long the entity is, measured along it.
    pub fn length(&self) -> f64 {
        match self {
            Entity::Line { a, b } => a.dist(*b),
            Entity::Circle { radius, .. } => std::f64::consts::TAU * radius,
            Entity::Arc { radius, start, end, .. } => radius * sweep(*start, *end).to_radians(),
            Entity::Polyline { .. } => self.sides().iter().map(Entity::length).sum(),
            Entity::Dimension { a, b, kind, .. } => dimension::measure(*a, *b, *kind),
            // What it reads: a radius, a diameter, or so many degrees.
            Entity::Radial { radius, across, .. } => if *across { 2.0 * radius } else { *radius },
            Entity::Angular { legs, back, .. } => dimension::angle(*legs, *back),
            // How wide its widest line is.
            Entity::Text { height, lines, .. } => text::width(lines, *height),
            // All the way round its area, holes and all.
            Entity::Hatch { loops, .. } => hatch::sides(loops).iter().map(Entity::length).sum(),
            // From its arrow point to its last point.
            Entity::Leader { points, .. } => points.windows(2).map(|pair| pair[0].dist(pair[1])).sum(),
            // All of its parts, one after another.
            Entity::Insert { block, .. } => block.parts.iter().map(|part| part.entity.length()).sum(),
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
            Entity::Hatch { loops, .. } => Some(hatch::area(loops)),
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
            Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Leader { .. } => {
                self.drawn().map_or(Bounds::of(Point::ORIGIN, Point::ORIGIN), |drawn| drawn.bounds())
            }
            Entity::Text { at, .. } => self.written().and_then(|written| written.bounds()).unwrap_or(Bounds::of(*at, *at)),
            Entity::Hatch { loops, origin, .. } => hatch::bounds(loops).unwrap_or(Bounds::of(*origin, *origin)),
            Entity::Insert { at, .. } => self.placed().iter().map(|part| part.entity.bounds()).reduce(Bounds::union).unwrap_or(Bounds::of(*at, *at)),
        }
    }
}

/// Where the dimension line of a dimension goes when its two points have
/// gone from `was` to `now` and the line, through `at`, has been left
/// alone. Across and up, it goes along as far as both points went the same
/// way: a plate that is moved takes its dimension lines with it, and one
/// that is stretched leaves the line of its length where it was. An
/// aligned dimension line goes with the two points if they went the same
/// way, and otherwise stays as far to the same side of them as it was.
fn line_after(was: [Point; 2], now: [Point; 2], at: Point, kind: Measure) -> Point {
    // As `select::moved_point` has it: nothing is worked out where nothing moved.
    let along = |p: f64, from: f64, to: f64| if to == from { p } else { to + (p - from) };
    let same = |from: [f64; 2], to: [f64; 2]| to[0] - from[0] == to[1] - from[1];
    let (same_x, same_y) = (same([was[0].x, was[1].x], [now[0].x, now[1].x]), same([was[0].y, was[1].y], [now[0].y, now[1].y]));
    if kind != Measure::Aligned || (same_x && same_y) {
        return Point::new(
            if same_x { along(at.x, was[0].x, now[0].x) } else { at.x },
            if same_y { along(at.y, was[0].y, now[0].y) } else { at.y },
        );
    }
    // How far to the left of the way from the first point to the second
    // the line was, and the point that far to the left of them now.
    let (dx, dy) = (was[1].x - was[0].x, was[1].y - was[0].y);
    let (ex, ey) = (now[1].x - now[0].x, now[1].y - now[0].y);
    let (long, longer) = (dx.hypot(dy), ex.hypot(ey));
    if long == 0.0 || longer == 0.0 {
        return at;
    }
    let left = ((at.y - was[0].y) * dx - (at.x - was[0].x) * dy) / long;
    let middle = Point::new((now[0].x + now[1].x) / 2.0, (now[0].y + now[1].y) / 2.0);
    Point::new(middle.x - ey * left / longer, middle.y + ex * left / longer)
}

/// Where the text of a radius or a diameter goes when its circle has gone
/// from the centre and radius `was` to `now` and the text, at `at`, has
/// been left alone. It goes along with the centre. If the radius has
/// changed it keeps its side of the circle: outside, it stays as far from
/// the circle as it was; inside, as far along the radius in proportion.
fn text_after(was: (Point, f64), now: (Point, f64), at: Point) -> Point {
    let along = |p: f64, from: f64, to: f64| if to == from { p } else { to + (p - from) };
    let moved = Point::new(along(at.x, was.0.x, now.0.x), along(at.y, was.0.y, now.0.y));
    let far = was.0.dist(at);
    if was.1 == now.1 || far == 0.0 || was.1 <= 0.0 {
        return moved;
    }
    let far_now = if far > was.1 { now.1 + (far - was.1) } else { far * now.1 / was.1 };
    Point::new(now.0.x + (at.x - was.0.x) * far_now / far, now.0.y + (at.y - was.0.y) * far_now / far)
}

/// Where the place of the arc of an angle goes when its two lines have
/// gone from `was` to `now` and the place, `at`, has been left alone. It
/// goes along with the lines if all of them went the same way, and stays
/// if they still meet where they met at the angle they made (a line cut
/// short is the same line). Otherwise it stays as far from the corner as
/// it was, and as far round from the first line to the second in
/// proportion. Lines that are parallel, before or after, have no corner,
/// and the place stays.
fn arc_after(was: [[Point; 2]; 2], now: [[Point; 2]; 2], back: [bool; 2], at: Point) -> Point {
    if was == now || (dimension::corner(was) == dimension::corner(now) && dimension::arc_of(was, back) == dimension::arc_of(now, back)) {
        return at;
    }
    let by = |nth: usize| (now[nth / 2][nth % 2].x - was[nth / 2][nth % 2].x, now[nth / 2][nth % 2].y - was[nth / 2][nth % 2].y);
    if (1..4).all(|nth| by(nth) == by(0)) {
        let along = |p: f64, from: f64, to: f64| if to == from { p } else { to + (p - from) };
        return Point::new(along(at.x, was[0][0].x, now[0][0].x), along(at.y, was[0][0].y, now[0][0].y));
    }
    let placed = dimension::place_in_angle(was, back, at).and_then(|(part, far)| dimension::placed_in_angle(now, back, part, far));
    placed.unwrap_or(at)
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
    /// A number for each entity that it keeps for as long as it is in the
    /// drawing, in step with `entities` as `places` is. Its place in
    /// `entities` changes when something before it is deleted; this does
    /// not, and no other entity ever gets it. It is what a dimension is
    /// attached by.
    ids: Vec<u64>,
    /// The number the next entity gets.
    next_id: u64,
    /// What each dimension is attached to, in step with `entities` as
    /// `places` is. Nothing for a point that is free, and for everything
    /// that is not a dimension.
    holds: Vec<Hold>,
    /// The number the next entity would have got when the dimensions were
    /// last brought up to date: entities numbered from here on have been
    /// made since.
    followed: u64,
    /// The line type scale: how many times the size their patterns have
    /// the dashes and gaps of every broken line in the drawing are, in
    /// drawing units. 1 in a new drawing, and always more than nothing.
    pub ltscale: f64,
    /// The dimension styles, in the order they were made. The first is
    /// `Standard` and is always there. Changed only through `set_style`,
    /// which brings the dimensions of the style up to date.
    dim_styles: Vec<Named>,
    /// The style new dimensions are drawn in, by its place in `dim_styles`.
    dim_current: usize,
    /// The number the next style gets.
    next_style: u32,
    /// What became of hatches the last time the drawing was brought up to
    /// date, until it is asked for (`hatch_notes`).
    hatch_notes: Vec<HatchNote>,
    /// The same of leaders (`leader_notes`).
    leader_notes: Vec<LeaderNote>,
    /// The blocks, in the order they were made (`block.rs`). Their parts
    /// are no objects of the drawing: they are not counted, and are drawn
    /// and pointed at only where an `Entity::Insert` has put the block.
    /// But each is on one of `layers`, and a dimension or a leader among
    /// them is drawn in one of `dim_styles`, as an object is. An inserted
    /// block shares its block with this list: when a block here is
    /// changed, which only the place of a layer or the settings of a
    /// style do, `reblock` gives it to the inserts again.
    blocks: Vec<Rc<Block>>,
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
    dim_styles: Vec<Named>,
    dim_current: usize,
    next_style: u32,
    /// The settings each dimension is drawn with; nothing for other objects.
    styled: Vec<Option<Style>>,
    /// For each block, the layer of each of its parts and the settings a
    /// dimension among them is drawn with.
    parts: Vec<Vec<(usize, Option<Style>)>>,
}

impl Filing {
    /// The names of the layers made since this was taken: those `now`
    /// has at the end of its list, beyond as many as there were.
    pub fn made_since<'a>(&self, now: &'a Drawing) -> Vec<&'a str> {
        now.layers.iter().skip(self.layers.len()).map(|layer| layer.name.as_str()).collect()
    }

    /// The names of the dimension styles made since this was taken: those
    /// `now` has that have a number no style had then.
    pub fn styles_made_since<'a>(&self, now: &'a Drawing) -> Vec<&'a str> {
        now.dim_styles.iter().filter(|named| named.style.id >= self.next_style).map(|named| named.name.as_str()).collect()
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
        Drawing {
            entities,
            layers: vec![Layer::new(layer::FIRST)],
            current: 0,
            places: Vec::new(),
            owns: Vec::new(),
            ids: Vec::new(),
            next_id: 0,
            holds: Vec::new(),
            followed: 0,
            ltscale: 1.0,
            dim_styles: vec![Named { name: dimstyle::FIRST.to_string(), style: Style::STANDARD }],
            dim_current: 0,
            next_style: 1,
            hatch_notes: Vec::new(),
            leader_notes: Vec::new(),
            blocks: Vec::new(),
        }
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
            dim_styles: self.dim_styles.clone(),
            dim_current: self.dim_current,
            next_style: self.next_style,
            styled: self.entities.iter().map(Entity::style).collect(),
            parts: self.blocks.iter().map(|block| block.parts.iter().map(|part| (part.layer, part.entity.style())).collect()).collect(),
        }
    }

    /// Files the objects as they were when `filing` was taken. It has to
    /// be of the same objects and the same blocks: false, and nothing
    /// done, if the drawing has more or fewer by now.
    pub fn refile(&mut self, filing: Filing) -> bool {
        let same_blocks = filing.parts.len() == self.blocks.len() && filing.parts.iter().zip(&self.blocks).all(|(parts, block)| parts.len() == block.parts.len());
        if filing.places.len() != self.entities.len() || !same_blocks {
            return false;
        }
        self.layers = filing.layers;
        self.current = filing.current;
        self.places = filing.places;
        self.owns = filing.owns;
        self.ltscale = filing.ltscale;
        self.dim_styles = filing.dim_styles;
        self.dim_current = filing.dim_current;
        self.next_style = filing.next_style;
        for (entity, style) in self.entities.iter_mut().zip(filing.styled) {
            if let Some(style) = style {
                entity.restyle(style);
            }
        }
        for (block, parts) in self.blocks.iter_mut().zip(filing.parts) {
            let differs = block.parts.iter().zip(&parts).any(|(part, (layer, style))| part.layer != *layer || part.entity.style() != *style);
            if !differs {
                continue;
            }
            for (part, (layer, style)) in Rc::make_mut(block).parts.iter_mut().zip(parts) {
                part.layer = layer;
                if let Some(style) = style {
                    part.entity.restyle(style);
                }
            }
        }
        self.reblock();
        true
    }

    /// The dimension styles, in the order they were made.
    pub fn dim_styles(&self) -> &[Named] {
        &self.dim_styles
    }

    /// The place in `dim_styles` of the style new dimensions are drawn in.
    pub fn dim_current(&self) -> usize {
        self.dim_current
    }

    /// The settings new dimensions are drawn with: those of the current style.
    pub fn style_now(&self) -> Style {
        self.dim_styles[self.dim_current].style
    }

    /// Whether the drawing has any dimension style besides `Standard`.
    pub fn styled(&self) -> bool {
        self.dim_styles.len() > 1
    }

    /// The place of the style called `name`, whatever the case of its letters.
    pub fn find_style(&self, name: &str) -> Option<usize> {
        self.dim_styles.iter().position(|named| named.name.eq_ignore_ascii_case(name))
    }

    /// The place in `dim_styles` of the style the dimension at `index` is
    /// drawn in; nothing for any other object.
    pub fn style_of(&self, index: usize) -> Option<usize> {
        let id = self.entities.get(index)?.style()?.id;
        self.dim_styles.iter().position(|named| named.style.id == id)
    }

    /// The places of the dimensions drawn in the style at `style`.
    pub fn drawn_in(&self, style: usize) -> Vec<usize> {
        (0..self.entities.len()).filter(|&i| self.style_of(i) == Some(style)).collect()
    }

    /// Adds a style called `name` with the settings of the current one,
    /// and gives its place.
    pub fn add_style(&mut self, name: &str) -> usize {
        let style = Style { id: self.next_style, ..self.style_now() };
        self.next_style += 1;
        self.dim_styles.push(Named { name: name.to_string(), style });
        self.dim_styles.len() - 1
    }

    /// Makes the style at `style` the one new dimensions are drawn in.
    pub fn set_dim_current(&mut self, style: usize) {
        if style < self.dim_styles.len() {
            self.dim_current = style;
        }
    }

    /// Gives the style at `style` the name `name`.
    pub fn rename_style(&mut self, style: usize, name: &str) {
        if let Some(named) = self.dim_styles.get_mut(style) {
            name.clone_into(&mut named.name);
        }
    }

    /// Gives the style at `style` these settings, and with them every
    /// dimension drawn in it, there and then: a style and its dimensions
    /// never differ. The style keeps its number. Says how many dimensions
    /// were brought up to date.
    pub fn set_style(&mut self, style: usize, settings: Style) -> usize {
        let Some(named) = self.dim_styles.get_mut(style) else { return 0 };
        let settings = Style { id: named.style.id, ..settings };
        named.style = settings;
        let mut count = 0;
        for entity in self.entities.iter_mut().filter(|entity| entity.style().is_some_and(|had| had.id == settings.id)) {
            entity.restyle(settings);
            count += 1;
        }
        // The dimensions in blocks are drawn in the style as well, and
        // are not counted: they are not in the drawing.
        let drawn_in = |part: &Part| part.entity.style().is_some_and(|had| had.id == settings.id);
        for block in self.blocks.iter_mut().filter(|block| block.parts.iter().any(drawn_in)) {
            for part in Rc::make_mut(block).parts.iter_mut().filter(|part| drawn_in(part)) {
                part.entity.restyle(settings);
            }
        }
        self.reblock();
        count
    }

    /// Draws the dimension at `index` in the style at `style` from now on;
    /// false if it is not a dimension or there is no such style.
    pub fn put_in_style(&mut self, index: usize, style: usize) -> bool {
        match (self.entities.get_mut(index), self.dim_styles.get(style)) {
            (Some(entity), Some(named)) => entity.restyle(named.style),
            _ => false,
        }
    }

    /// Takes the style at `style` out of the list. No dimension may be
    /// drawn in it, in the drawing or in a block, and it may be neither
    /// `Standard` nor the current one; false if it is.
    pub fn remove_style(&mut self, style: usize) -> bool {
        if style == 0 || style >= self.dim_styles.len() || style == self.dim_current || !self.drawn_in(style).is_empty() || !self.blocks_in_style(style).is_empty() {
            return false;
        }
        self.dim_styles.remove(style);
        if self.dim_current > style {
            self.dim_current -= 1;
        }
        true
    }

    /// Brings `places`, `owns`, `ids` and `ties` into step with `entities`.
    fn in_step(&mut self) {
        self.places.resize(self.entities.len(), 0);
        self.owns.resize(self.entities.len(), Own::default());
        self.holds.resize(self.entities.len(), Hold::default());
        self.ids.truncate(self.entities.len());
        while self.ids.len() < self.entities.len() {
            self.ids.push(self.next_id);
            self.next_id += 1;
        }
    }

    /// Whether every entity has its layer written down: true unless an
    /// entity has been pushed straight onto `entities`.
    #[cfg(test)]
    pub fn in_step_now(&self) -> bool {
        let count = self.entities.len();
        self.places.len() == count && self.owns.len() == count && self.ids.len() == count && self.holds.len() == count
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
        self.ids.push(self.next_id);
        self.next_id += 1;
        self.holds.push(Hold::default());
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
        self.ids.pop();
        self.holds.pop();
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
        place = 0;
        self.ids.retain(|_| {
            place += 1;
            gone.binary_search(&(place - 1)).is_err()
        });
        place = 0;
        self.holds.retain(|_| {
            place += 1;
            gone.binary_search(&(place - 1)).is_err()
        });
    }

    /// What the dimension at `index` is attached to: the two points of a
    /// distance, the circle of a radius or a diameter first, or the four
    /// points of an angle.
    pub fn ties(&self, index: usize) -> [Option<Tie>; 4] {
        self.holds.get(index).map_or([None; 4], |hold| hold.ties)
    }

    /// Attaches the dimension at `index` as `ties` says, in the order
    /// `ties` gives them, or frees it; what is not given is free.
    pub fn set_ties(&mut self, index: usize, ties: &[Option<Tie>]) {
        self.in_step();
        if let Some(hold) = self.holds.get_mut(index) {
            let mut all = [None; 4];
            for (tie, given) in all.iter_mut().zip(ties) {
                *tie = *given;
            }
            *hold = Hold { ties: all, ..Hold::default() };
        }
    }

    /// A tie to the circle, the arc or the arc side of a polyline that
    /// `on` names of the object at `index`.
    pub fn tie_to_curve(&mut self, index: usize, on: On) -> Option<(Tie, Curve)> {
        self.in_step();
        let curve = self.entities.get(index)?.curve_on(on)?;
        Some((Tie { id: self.ids[index], on }, curve))
    }

    /// The place of the object a tie is to, if it is still in the drawing.
    pub fn place_of(&self, tie: Tie) -> Option<usize> {
        self.ids.iter().position(|&id| id == tie.id)
    }

    /// A tie to the point `on` of the object at `index`.
    pub fn tie_to(&mut self, index: usize, on: On) -> Option<Tie> {
        self.in_step();
        self.ids.get(index).map(|&id| Tie { id, on })
    }

    /// What a dimension point at `p` is attached to: the first object
    /// drawn, among those that are seen, that has an end or a corner at
    /// exactly `p`, or failing that its centre there. A point that is no
    /// such point of any object is free.
    pub fn tie_at(&mut self, p: Point) -> Option<Tie> {
        self.in_step();
        let ends = On::End { far: false };
        [ends, On::Centre].into_iter().find_map(|sort| {
            (0..self.entities.len()).filter(|&i| self.seen(i)).find_map(|i| {
                let on = self.entities[i].named(sort).into_iter().find(|named| named.1 == p)?.0;
                Some(Tie { id: self.ids[i], on })
            })
        })
    }

    /// Attaches the copies of dimensions to the copies of what the
    /// dimensions are attached to. `originals` are the places of the
    /// objects that were copied, and the copies are the objects from
    /// `first` on: the originals in their order, once or several times
    /// over. A copy of a dimension whose object was not copied with it is
    /// free.
    pub fn tie_copies(&mut self, originals: &[usize], first: usize) {
        self.in_step();
        if originals.is_empty() {
            return;
        }
        for copy in first..self.entities.len() {
            let nth = copy - first;
            let (round, original) = (nth / originals.len(), originals[nth % originals.len()]);
            let ties = self.ties(original).map(|tie| {
                let tie = tie?;
                let among = originals.iter().position(|&i| self.ids.get(i) == Some(&tie.id))?;
                let id = *self.ids.get(first + round * originals.len() + among)?;
                Some(Tie { id, on: tie.on })
            });
            // A copy of a hatch is tied to the copies of its boundary, if
            // all of that was copied with it.
            let bound = self.holds[original].bound.as_ref().and_then(|bound| {
                let copied = |id: u64| {
                    let among = originals.iter().position(|&i| self.ids.get(i) == Some(&id))?;
                    self.ids.get(first + round * originals.len() + among).copied()
                };
                let mut pieces = bound.pieces.iter().map(|&(id, side, forward)| Some((copied(id)?, side, forward))).collect::<Option<Vec<_>>>()?;
                pieces.sort();
                let mut outside = bound.outside.iter().map(|&(id, forward)| Some((copied(id)?, forward))).collect::<Option<Vec<_>>>()?;
                outside.sort();
                let objects = bound.objects.iter().map(|(id, was)| Some((copied(*id)?, was.clone()))).collect::<Option<Vec<_>>>()?;
                Some(Bound { pieces, outside, objects, seed: bound.seed, open: bound.open })
            });
            // A copy of a leader is tied to the copy of the shape its arrow
            // is on, if that was copied with it. It is not settled, so
            // that it is looked at where it lies now.
            let grip = self.holds[original].grip.as_ref().and_then(|grip| {
                let among = originals.iter().position(|&i| self.ids.get(i) == Some(&grip.id))?;
                let id = *self.ids.get(first + round * originals.len() + among)?;
                Some(Grip { id, spot: grip.spot, was: grip.was.clone() })
            });
            self.holds[copy] = Hold { ties, settled: None, bound, grip };
        }
    }

    /// Ties the arrow of the leader at `index` to the shape at `object`,
    /// on whose outline its arrow point lies; false if `index` is no
    /// leader or `object` no shape with an outline.
    pub fn tie_leader(&mut self, index: usize, object: usize) -> bool {
        self.in_step();
        let (Some(Entity::Leader { points, .. }), Some(shape)) = (self.entities.get(index), self.entities.get(object)) else { return false };
        let Some((_, spot)) = points.first().and_then(|tip| leader::nearest(shape, *tip)) else { return false };
        let grip = Grip { id: self.ids[object], spot, was: shape.clone() };
        self.holds[index] = Hold { settled: Some(self.entities[index].clone()), grip: Some(grip), ..Hold::default() };
        true
    }

    /// The place of the shape the arrow of the leader at `index` is on, if
    /// it is tied to one.
    pub fn leader_on(&self, index: usize) -> Option<usize> {
        let grip = self.holds.get(index)?.grip.as_ref()?;
        self.ids.iter().position(|&id| id == grip.id)
    }

    /// What became of leaders since this was last asked: which kept their
    /// arrows on their shapes though they were moved, and which came loose.
    pub fn leader_notes(&mut self) -> Vec<LeaderNote> {
        std::mem::take(&mut self.leader_notes)
    }

    /// Brings each leader up to date with the shape its arrow is on.
    ///
    /// - The shape has changed and the leader has not been touched: the
    ///   arrow point goes where `leader::went` says its place on the shape
    ///   is now, and every other point of the leader goes along by as
    ///   much, the note with them. If the place has been cut out of the
    ///   shape and an object made since has it (the other piece of a
    ///   break), the leader stays and is tied to that.
    /// - The leader has been changed itself (moved, turned, scaled,
    ///   stretched, copied). If its arrow point is on the shape as that
    ///   now is, it went along with the shape, or along it, and is tied
    ///   there. If not, the arrow point is put back on the shape and the
    ///   rest stays where it was put. A leader of which a stretch took
    ///   the arrow point only, along with the shape, counts as untouched.
    /// - The shape is gone. An object that has the arrow point on its
    ///   outline, one made since before any other, takes over (a polyline
    ///   exploded, lines joined). Failing that the leader stays as it is
    ///   drawn, tied to nothing.
    fn follow_leaders(&mut self, made_since: u64) -> Vec<LeaderNote> {
        let mut notes = Vec::new();
        if self.holds.iter().all(|hold| hold.grip.is_none()) {
            return notes;
        }
        let places: HashMap<u64, usize> = self.ids.iter().enumerate().map(|(place, &id)| (id, place)).collect();
        // The first shape, of those numbered from `from` on, with `p` on its outline.
        let holder = |drawing: &Drawing, p: Point, from: u64, but: Option<usize>| {
            (0..drawing.entities.len()).find(|&place| {
                let shape = &drawing.entities[place];
                drawing.ids[place] >= from && Some(place) != but && !shape.annotates() && shape.distance_to(p) <= leader::near(shape)
            })
        };
        for index in 0..self.entities.len() {
            let Some(grip) = self.holds[index].grip.clone() else { continue };
            let Entity::Leader { points, .. } = &self.entities[index] else { continue };
            let Some(&tip) = points.first() else { continue };
            let mut touched = self.holds[index].settled.as_ref() != Some(&self.entities[index]);
            // Only its arrow point has gone, and gone where its place on
            // the shape went (a stretch had both in its box): the leader
            // is as good as untouched, and the rest of it goes along too.
            if let (Some(Entity::Leader { points: before, text: note, style: drawn }), Entity::Leader { points, text, style }, Some(&place)) =
                (&self.holds[index].settled, &self.entities[index], places.get(&grip.id))
            {
                let shape = &self.entities[place];
                let rest_as_it_was = before.len() == points.len() && before[1..] == points[1..] && before[0] != tip && note == text && drawn == style;
                if touched && rest_as_it_was && *shape != grip.was {
                    let gone = match leader::went(&grip.was, shape, grip.spot, before[0]) {
                        Went::Stays => before[0],
                        Went::By(by) => crate::select::moved_point(before[0], Point::ORIGIN, by),
                        Went::To(to) => to,
                    };
                    if gone.dist(tip) <= leader::near(shape) {
                        self.entities[index] = Entity::Leader { points: before.clone(), text: note.clone(), style: *drawn };
                        touched = false;
                    }
                }
            }
            let Entity::Leader { points, .. } = &self.entities[index] else { continue };
            let Some(&tip) = points.first() else { continue };
            // Where the shape is, and where the arrow point is to be.
            let (place, tip_now, by) = match places.get(&grip.id).copied() {
                Some(place) if !touched => {
                    let shape = &self.entities[place];
                    match leader::went(&grip.was, shape, grip.spot, tip) {
                        Went::Stays => (place, tip, None),
                        Went::By(by) => (place, tip, Some(by)),
                        Went::To(to) => match holder(self, tip, made_since, Some(place)) {
                            Some(other) => (other, tip, None),
                            None => (place, to, None),
                        },
                    }
                }
                Some(place) => {
                    let shape = &self.entities[place];
                    if shape.distance_to(tip) <= leader::near(shape) {
                        (place, tip, None)
                    } else {
                        // Where the arrow point was before the leader was
                        // changed, and from there where the shape has it now.
                        let before = match &self.holds[index].settled {
                            Some(Entity::Leader { points, .. }) => points.first().copied().unwrap_or(tip),
                            _ => leader::at(&grip.was, grip.spot).unwrap_or(tip),
                        };
                        let back = match leader::went(&grip.was, shape, grip.spot, before) {
                            Went::Stays => before,
                            Went::By(by) => crate::select::moved_point(before, Point::ORIGIN, by),
                            Went::To(to) => to,
                        };
                        if let Entity::Leader { points, .. } = &mut self.entities[index] {
                            points[0] = back;
                        }
                        notes.push(LeaderNote::Stays { leader: index, at: back });
                        (place, back, None)
                    }
                }
                None => match holder(self, tip, made_since, None).or_else(|| holder(self, tip, 0, None)) {
                    Some(other) => (other, tip, None),
                    None => {
                        self.holds[index] = Hold::default();
                        notes.push(LeaderNote::Loose { leader: index, kind: crate::select::kind(&grip.was) });
                        continue;
                    }
                },
            };
            if let Some(by) = by {
                self.entities[index] = crate::select::moved(&self.entities[index], Point::ORIGIN, by);
            } else if tip_now != tip && !touched {
                self.entities[index] = crate::select::moved(&self.entities[index], tip, tip_now);
            }
            let shape = &self.entities[place];
            let tip = match &self.entities[index] {
                Entity::Leader { points, .. } => points.first().copied(),
                _ => None,
            };
            let Some((_, spot)) = tip.and_then(|tip| leader::nearest(shape, tip)) else { continue };
            let grip = Grip { id: self.ids[place], spot, was: shape.clone() };
            self.holds[index] = Hold { settled: Some(self.entities[index].clone()), grip: Some(grip), ..Hold::default() };
        }
        notes
    }

    /// The lines, arcs, circles and polylines that are seen, each with its
    /// place in the drawing: what an area to hatch can lie between.
    pub fn outlines(&self) -> Vec<(usize, &Entity)> {
        self.entities.iter().enumerate().filter(|(place, entity)| self.seen(*place) && !entity.annotates()).collect()
    }

    /// What ties a hatch to `area`, whose pieces are numbered by the
    /// places of their objects.
    fn bound_to(&self, area: &Area, seed: Point) -> Bound {
        let mut pieces: Vec<(u64, usize, bool)> = area.pieces().map(|piece| (self.ids[piece.source.object], piece.source.side, piece.forward)).collect();
        pieces.sort();
        pieces.dedup();
        let mut outside: Vec<(u64, bool)> = area.outside().map(|piece| (self.ids[piece.source.object], piece.forward)).collect();
        outside.sort();
        outside.dedup();
        let mut places: Vec<usize> = area.pieces().map(|piece| piece.source.object).collect();
        places.sort();
        places.dedup();
        Bound { pieces, outside, objects: places.into_iter().map(|place| (self.ids[place], self.entities[place].clone())).collect(), seed, open: false }
    }

    /// Adds a hatch of `area`, an area of a map of `outlines`, on the
    /// current layer, tied to the objects the area lies between. `seed`
    /// is a point in the area. Gives the place of the hatch.
    pub fn add_hatch(&mut self, area: &Area, fill: Fill, origin: Point, seed: Point) -> usize {
        self.in_step();
        let made = Entity::Hatch { loops: hatch::outline(area), fill, origin };
        let bound = self.bound_to(area, seed);
        self.add(made.clone());
        let place = self.entities.len() - 1;
        self.holds[place] = Hold { ties: [None; 4], settled: Some(made), bound: Some(bound), grip: None };
        place
    }

    /// The places of the objects the hatch at `index` is tied to, in the
    /// order drawn; nothing if it is tied to none.
    pub fn boundary_of(&self, index: usize) -> Option<Vec<usize>> {
        let bound = self.holds.get(index)?.bound.as_ref()?;
        Some((0..self.entities.len()).filter(|&place| bound.objects.iter().any(|(id, _)| self.ids.get(place) == Some(id))).collect())
    }

    /// Whether the hatch at `index` is tied to objects that do not shut
    /// its area in as things stand.
    pub fn hatch_waits(&self, index: usize) -> bool {
        self.holds.get(index).and_then(|hold| hold.bound.as_ref()).is_some_and(|bound| bound.open)
    }

    /// What became of hatches since this was last asked: which stayed in
    /// their boundaries though they were moved, and which came loose.
    pub fn hatch_notes(&mut self) -> Vec<HatchNote> {
        std::mem::take(&mut self.hatch_notes)
    }

    /// The area between the objects at `places` that a hatch tied as
    /// `bound` says is in now. It is an area whose outside still runs
    /// along every object the outside of the hatch ran along, each the way
    /// it did: with the area on the left of its outline, that is the same
    /// area between the same objects, however they have been moved,
    /// stretched or cut back. Of several such, the one with most of the
    /// same sides of those objects, and then the one that the point the
    /// hatch remembers is in. If one of the objects is gone, or is no
    /// longer part of the outline, the area the hatch was in is no more.
    ///
    /// Failing that, an area is taken if it is the very area the hatch
    /// had, whose outlines `like` are, to within a rounding: its boundary
    /// has been made over into other objects (exploded, joined) and shuts
    /// in what it did.
    fn area_again(&self, places: &[usize], bound: &Bound, like: &[Vec<Vertex>]) -> Option<Area> {
        let shapes: Vec<(usize, &Entity)> = places.iter().map(|&place| (place, &self.entities[place])).collect();
        let map = Map::of(&shapes);
        // How much two lists have in common, as a part of all that is in either.
        fn shared<T: PartialEq>(a: &[T], b: &[T]) -> f64 {
            let both = a.iter().filter(|x| b.contains(x)).count();
            if both == 0 { 0.0 } else { both as f64 / (a.len() + b.len() - both) as f64 }
        }
        let mut best: Option<((f64, bool), &Area)> = None;
        for area in map.areas() {
            let now = self.bound_to(area, bound.seed);
            if !bound.outside.iter().all(|way| now.outside.contains(way)) {
                continue;
            }
            let key = (shared(&now.pieces, &bound.pieces), area.holds(bound.seed));
            if best.is_none_or(|(most, _)| key > most) {
                best = Some((key, area));
            }
        }
        if let Some((_, area)) = best {
            return Some(area.clone());
        }
        let (size, edges) = (hatch::area(like), hatch::bounds(like)?);
        let near = 1e-9 * (1.0 + edges.max.x.abs().max(edges.min.x.abs()).max(edges.max.y.abs()).max(edges.min.y.abs()));
        let again = map.areas().iter().find(|area| {
            let Some(b) = area.bounds() else { return false };
            (area.size() - size).abs() <= 1e-9 * size.max(1.0)
                && b.min.dist(edges.min) <= near
                && b.max.dist(edges.max) <= near
                && area.holds(bound.seed)
        });
        again.cloned()
    }

    /// Brings every hatch that is tied to a boundary up to date with it:
    /// its outlines are what the objects of its boundary shut in now. A
    /// hatch whose boundary no longer closes is left as it is drawn: tied
    /// still, if the objects are all there, to follow them again once
    /// they close; tied to nothing, if one of them is gone. One that was
    /// moved without its boundary stays in it. Objects numbered from `made_since` on are new since the
    /// last time, and are looked to when the boundary of before no longer
    /// closes: a piece broken off one of its objects, the arc of a corner
    /// that was rounded, the sides of an exploded polyline.
    fn follow_hatches(&mut self, made_since: u64) -> Vec<HatchNote> {
        let mut notes = Vec::new();
        if self.holds.iter().all(|hold| hold.bound.is_none()) {
            return notes;
        }
        let places: HashMap<u64, usize> = self.ids.iter().enumerate().map(|(place, &id)| (id, place)).collect();
        for index in 0..self.entities.len() {
            let Some(bound) = self.holds[index].bound.clone() else { continue };
            let Entity::Hatch { loops, fill, origin } = self.entities[index].clone() else {
                self.holds[index].bound = None;
                continue;
            };
            let same = bound.objects.iter().all(|(id, was)| places.get(id).is_some_and(|&place| self.entities[place] == *was));
            let settled = self.holds[index].settled.clone();
            if same && settled.as_ref() == Some(&self.entities[index]) {
                continue;
            }
            let tied: Vec<usize> = bound.objects.iter().filter_map(|(id, _)| places.get(id).copied()).collect();
            // The outlines it had when it was last brought up to date.
            let had = match &settled {
                Some(Entity::Hatch { loops, .. }) => loops.clone(),
                _ => loops.clone(),
            };
            let found = self.area_again(&tied, &bound, &had).or_else(|| {
                let new = (0..self.entities.len()).filter(|&place| self.ids[place] >= made_since && !self.entities[place].annotates() && !tied.contains(&place));
                let with: Vec<usize> = tied.iter().copied().chain(new).collect();
                (with.len() > tied.len()).then(|| self.area_again(&with, &bound, &had)).flatten()
            });
            match found {
                Some(area) => {
                    let outlines = hatch::outline(&area);
                    if bound.open {
                        notes.push(HatchNote::Closed { hatch: index });
                    } else if same && outlines != loops {
                        notes.push(HatchNote::Stays { hatch: index });
                    }
                    let seed = if area.holds(bound.seed) { bound.seed } else { hatch::inner_point(&outlines).unwrap_or(bound.seed) };
                    let made = Entity::Hatch { loops: outlines, fill, origin };
                    let mut bound = self.bound_to(&area, seed);
                    // What it was tied to and is not bounded by just now (a
                    // hole moved out of the area) it stays tied to: moved
                    // back in, that is a hole again.
                    for &place in &tied {
                        if !bound.objects.iter().any(|(id, _)| *id == self.ids[place]) {
                            bound.objects.push((self.ids[place], self.entities[place].clone()));
                        }
                    }
                    self.entities[index] = made.clone();
                    self.holds[index] = Hold { ties: [None; 4], settled: Some(made), bound: Some(bound), grip: None };
                }
                // All of its boundary is there and does not close: it
                // waits as it is, where it is, for the day it does.
                None if tied.len() == bound.objects.len() => {
                    if !bound.open {
                        notes.push(HatchNote::Open { hatch: index });
                    }
                    let objects = tied.iter().map(|&place| (self.ids[place], self.entities[place].clone())).collect();
                    let waiting = Bound { objects, open: true, ..bound };
                    self.holds[index] = Hold { ties: [None; 4], settled: Some(self.entities[index].clone()), bound: Some(waiting), grip: None };
                }
                None => {
                    notes.push(HatchNote::Loose { hatch: index, gone: bound.objects.len() - tied.len() });
                    self.holds[index] = Hold::default();
                }
            }
        }
        notes
    }

    /// Brings every dimension up to date with what it is attached to,
    /// after the drawing has changed in any way, and says which points
    /// have come loose. Each attached point is looked up again:
    ///
    /// - The object is as it was made (a line still a line, a polyline with
    ///   the corners it had): the point goes where that end, corner or
    ///   centre is now. But if it is no longer where it was and an object
    ///   made since has an end or a corner on that very place, that is the
    ///   piece of a break, a trim or an explode that has kept it, and the
    ///   point is attached to it and stays.
    /// - The object has been made over (joined into a polyline, exploded
    ///   into a line, a corner rounded): the point stays if the object or
    ///   one made since still has it. If not, its corner is gone, and it
    ///   goes to the nearest corner there now is; of two equally near, to
    ///   the one that changes the number least.
    /// - The object is gone: the point is attached to any other object that
    ///   has an end, a corner or a centre on that very place, and otherwise
    ///   comes loose and stays where it is.
    ///
    /// The dimension line goes along with the points where they have gone
    /// the same way (`line_after`), unless the dimension line itself has
    /// been moved since the last time: then it is where it was put.
    ///
    /// An angle is four such points, two on each of its lines. A radius or
    /// a diameter is attached to a circle, an arc or an arc side of a
    /// polyline as a whole, and takes its centre and radius from it
    /// (`curve_now`). Their text and arc go along as `text_after` and
    /// `arc_after` say.
    pub fn follow(&mut self) -> Vec<Loosed> {
        self.in_step();
        let made_since = std::mem::replace(&mut self.followed, self.next_id);
        let notes = self.follow_hatches(made_since);
        self.hatch_notes.extend(notes);
        let notes = self.follow_leaders(made_since);
        self.leader_notes.extend(notes);
        if self.holds.iter().all(|hold| hold.ties.iter().all(Option::is_none)) {
            return Vec::new();
        }
        let places: HashMap<u64, usize> = self.ids.iter().enumerate().map(|(place, &id)| (id, place)).collect();
        let mut spots = None;
        let mut loosed = Vec::new();
        for dim in 0..self.entities.len() {
            if !self.entities[dim].is_dimension() {
                // Only a hatch and a leader keep anything else here: its
                // boundary, and the shape its arrow is on.
                let bound = self.holds[dim].bound.take().filter(|_| self.entities[dim].is_hatch());
                let grip = self.holds[dim].grip.take().filter(|_| self.entities[dim].is_leader());
                let settled = self.holds[dim].settled.take().filter(|_| bound.is_some() || grip.is_some());
                self.holds[dim] = Hold { ties: [None; 4], settled, bound, grip };
                continue;
            }
            let Hold { mut ties, settled, .. } = self.holds[dim].clone();
            if ties.iter().all(Option::is_none) {
                continue;
            }
            // Each point that is attached, looked up again; one that has
            // come loose stays, and is told of.
            let mut point = |which: usize, was: Point, change: &dyn Fn(Point) -> f64, spots: &mut Option<Spots>| {
                let Some(tie) = ties[which] else { return was };
                match self.look_up(tie, was, made_since, &places, spots, change) {
                    Some((tie, now)) => {
                        ties[which] = Some(tie);
                        now
                    }
                    None => {
                        ties[which] = None;
                        loosed.push(Loosed { dim, which, at: was });
                        was
                    }
                }
            };
            let made = match self.entities[dim] {
                Entity::Dimension { a, b, at, kind, style } => {
                    let a_now = point(0, a, &|p| (dimension::measure(p, b, kind) - dimension::measure(a, b, kind)).abs(), &mut spots);
                    let b_now = point(1, b, &|p| (dimension::measure(p, a_now, kind) - dimension::measure(b, a_now, kind)).abs(), &mut spots);
                    let at = match settled {
                        Some(Entity::Dimension { a: a0, b: b0, at: at0, .. }) if at0 == at => line_after([a0, b0], [a_now, b_now], at, kind),
                        _ => at,
                    };
                    Entity::Dimension { a: a_now, b: b_now, at, kind, style }
                }
                Entity::Angular { legs, back, at, style } => {
                    let mut now = legs;
                    for which in 0..4 {
                        let before = now;
                        let with = |p: Point| {
                            let mut tried = before;
                            tried[which / 2][which % 2] = p;
                            dimension::angle(tried, back)
                        };
                        now[which / 2][which % 2] = point(which, before[which / 2][which % 2], &|p| (with(p) - dimension::angle(before, back)).abs(), &mut spots);
                    }
                    let at = match settled {
                        Some(Entity::Angular { legs: legs0, at: at0, .. }) if at0 == at => arc_after(legs0, now, back, at),
                        _ => at,
                    };
                    Entity::Angular { legs: now, back, at, style }
                }
                Entity::Radial { center, radius, at, across, sweep, style } => {
                    match ties[0].and_then(|tie| self.curve_now(tie, center, radius, made_since, &places)) {
                        Some((tie, curve)) => {
                            ties[0] = Some(tie);
                            let at = match settled {
                                Some(Entity::Radial { center: center0, radius: radius0, at: at0, .. }) if at0 == at => {
                                    text_after((center0, radius0), (curve.center, curve.radius), at)
                                }
                                _ => at,
                            };
                            Entity::Radial { center: curve.center, radius: curve.radius, at, across, sweep: curve.sweep, style }
                        }
                        None => {
                            if ties[0].take().is_some() {
                                loosed.push(Loosed { dim, which: 0, at: center });
                            }
                            Entity::Radial { center, radius, at, across, sweep, style }
                        }
                    }
                }
                _ => continue,
            };
            self.entities[dim] = made.clone();
            self.holds[dim] = Hold { ties, settled: Some(made), bound: None, grip: None };
        }
        loosed
    }

    /// The circle or arc a radius or a diameter attached by `tie` measures
    /// now, and what it is attached to; nothing if it has come loose. It
    /// was about `center` with radius `radius`.
    ///
    /// - The object still has what the tie names (a circle scaled, an arc
    ///   trimmed, a polyline stretched): that, whatever its radius is now.
    /// - The object has been made over (an arc joined into a polyline, a
    ///   polyline with another corner rounded): the arc of it, or of an
    ///   object made since, that has the centre and the radius this one had.
    /// - The object is gone (a polyline exploded into lines and arcs): an
    ///   arc or a circle of any object that has that centre and radius.
    fn curve_now(&self, tie: Tie, center: Point, radius: f64, made_since: u64, places: &HashMap<u64, usize>) -> Option<(Tie, Curve)> {
        // An arc side of a polyline has its centre worked out from its two
        // ends, so the same arc comes back within a rounding, not to the bit.
        let near = 1e-9 * (1.0 + radius + center.x.abs() + center.y.abs());
        let among = |place: usize| {
            let curves = self.entities[place].curves();
            let same = curves.into_iter().find(|(_, curve)| curve.center.dist(center) <= near && (curve.radius - radius).abs() <= near);
            same.map(|(on, curve)| (Tie { id: self.ids[place], on }, curve))
        };
        let all = 0..self.entities.len();
        match places.get(&tie.id) {
            Some(&place) => match self.entities[place].curve_on(tie.on) {
                Some(curve) => Some((tie, curve)),
                None => among(place).or_else(|| all.filter(|&i| self.ids[i] >= made_since).find_map(among)),
            },
            None => all.clone().find_map(among),
        }
    }

    /// Every end, corner and centre in the drawing by where it is: the
    /// places of the objects that have one there, in the order drawn, each
    /// with the name of the point.
    fn spots(&self) -> Spots {
        let mut spots = Spots::default();
        for (place, entity) in self.entities.iter().enumerate() {
            for (on, p) in entity.named(On::End { far: false }) {
                spots.ends.entry(spot(p)).or_default().push((place, on));
            }
            for (on, p) in entity.named(On::Centre) {
                spots.centres.entry(spot(p)).or_default().push((place, on));
            }
        }
        spots
    }

    /// Where a dimension point that was at `was`, attached by `tie`, is
    /// now, and what it is attached to; `None` if it has come loose.
    /// `change` says how much a point would change the number. `spots` is
    /// filled in the first time it is needed, which is not at all while
    /// every point is where it was.
    fn look_up(
        &self,
        tie: Tie,
        was: Point,
        made_since: u64,
        places: &HashMap<u64, usize>,
        spots: &mut Option<Spots>,
        change: &dyn Fn(Point) -> f64,
    ) -> Option<(Tie, Point)> {
        // The first other object numbered from `from` on that has `was`
        // among its points of the sort the tie is to.
        let mut holder = |from: u64| {
            if from >= self.next_id {
                return None;
            }
            let spots = spots.get_or_insert_with(|| self.spots());
            let here = if tie.on == On::Centre { &spots.centres } else { &spots.ends };
            let &(place, on) = here.get(&spot(was))?.iter().find(|(place, _)| self.ids[*place] >= from && self.ids[*place] != tie.id)?;
            Some((Tie { id: self.ids[place], on }, was))
        };
        let Some(&place) = places.get(&tie.id) else {
            return holder(0);
        };
        let object = &self.entities[place];
        if object.as_it_was(tie.on) {
            let now = object.point_on(tie.on)?;
            if now == was {
                return Some((tie, was));
            }
            return holder(made_since).or(Some((tie, now)));
        }
        let named = object.named(tie.on);
        if let Some(&(on, _)) = named.iter().find(|named| named.1 == was) {
            return Some((Tie { id: tie.id, on }, was));
        }
        if let Some(kept) = holder(made_since) {
            return Some(kept);
        }
        let nearest = named.iter().map(|named| named.1.dist(was)).fold(f64::INFINITY, f64::min);
        let near = named.iter().filter(|named| named.1.dist(was) <= nearest * (1.0 + 1e-9));
        let &(on, now) = near.min_by(|p, q| change(p.1).total_cmp(&change(q.1)))?;
        Some((Tie { id: tie.id, on }, now))
    }

    /// Puts the entity at `index` on the layer at `layer`.
    pub fn put_on(&mut self, index: usize, layer: usize) {
        self.in_step();
        if let (Some(place), true) = (self.places.get_mut(index), layer < self.layers.len()) {
            *place = layer;
        }
    }

    /// Takes the layer at `layer` out of the list. It has to be empty,
    /// with no part of a block on it either, and neither `0` nor the
    /// current one; false if it is not.
    pub fn remove_layer(&mut self, layer: usize) -> bool {
        if layer == 0 || layer >= self.layers.len() || layer == self.current || self.count_on(layer) > 0 || !self.blocks_on(layer).is_empty() {
            return false;
        }
        self.in_step();
        self.layers.remove(layer);
        // The layers after it have moved up one.
        for place in self.places.iter_mut().filter(|place| **place > layer) {
            *place -= 1;
        }
        for block in self.blocks.iter_mut().filter(|block| block.parts.iter().any(|part| part.layer > layer)) {
            for part in Rc::make_mut(block).parts.iter_mut().filter(|part| part.layer > layer) {
                part.layer -= 1;
            }
        }
        self.reblock();
        if self.current > layer {
            self.current -= 1;
        }
        true
    }

    /// Whether the dimension, the hatch or the leader at `index` is
    /// attached to anything: an object it goes along with.
    pub fn is_tied(&self, index: usize) -> bool {
        self.holds.get(index).is_some_and(|hold| hold.ties.iter().any(Option::is_some) || hold.bound.is_some() || hold.grip.is_some())
    }

    /// The blocks, in the order they were made.
    pub fn blocks(&self) -> &[Rc<Block>] {
        &self.blocks
    }

    /// Gives every inserted block the block of its name as it is now. A
    /// block that is changed is another copy from then on, and the
    /// inserts still have the one it was.
    fn reblock(&mut self) {
        for entity in &mut self.entities {
            let Entity::Insert { block, .. } = entity else { continue };
            if let Some(now) = self.blocks.iter().find(|now| now.name == block.name).filter(|now| !Rc::ptr_eq(now, block)) {
                *block = Rc::clone(now);
            }
        }
    }

    /// Puts the block at `block` into the drawing with its base point on
    /// `at`, turned about that point by `angle` degrees, as one object
    /// on the current layer with nothing of its own. False, with nothing
    /// added, if there is no such block.
    pub fn insert(&mut self, block: usize, at: Point, angle: f64) -> bool {
        let Some(block) = self.blocks.get(block).map(Rc::clone) else { return false };
        self.add(Entity::Insert { block, at, angle: crate::block::turn(angle) });
        true
    }

    /// How many times the block at `block` is in the drawing.
    pub fn inserts_of(&self, block: usize) -> usize {
        let Some(named) = self.blocks.get(block) else { return 0 };
        self.entities.iter().filter(|entity| matches!(entity, Entity::Insert { block, .. } if block.name == named.name)).count()
    }

    /// How a part of the inserted block at `index` is drawn: with what
    /// the insert has of its own, where it has it, and otherwise as the
    /// part was drawn, with what it has of its own and for the rest what
    /// its layer has. The line type scales of the two are multiplied.
    pub fn part_look(&self, index: usize, part: &Part) -> Look {
        let (over, layer) = (self.own(index), &self.layers[if part.layer < self.layers.len() { part.layer } else { 0 }]);
        Look {
            color: over.color.or(part.own.color).unwrap_or(layer.color),
            weight: over.weight.or(part.own.weight).unwrap_or(layer.weight),
            line_type: over.line_type.or(part.own.line_type).unwrap_or(layer.line_type),
            scale: self.ltscale * over.scale() * part.own.scale(),
        }
    }

    /// The entity at `index` as much as it is on the screen: nothing when
    /// its layer is off or frozen, and of an inserted block the parts
    /// whose own layers are on and thawed, or nothing when none is. What
    /// is pointed at, boxed or snapped to is this.
    pub fn shown(&self, index: usize) -> Option<Cow<'_, Entity>> {
        let entity = self.entities.get(index).filter(|_| self.seen(index))?;
        let Entity::Insert { block, at, angle } = entity else { return Some(Cow::Borrowed(entity)) };
        let seen = |part: &&Part| self.layers.get(part.layer).is_some_and(Layer::seen);
        match block.parts.iter().filter(seen).count() {
            0 => None,
            all if all == block.parts.len() => Some(Cow::Borrowed(entity)),
            _ => {
                let parts = block.parts.iter().filter(seen).cloned().collect();
                Some(Cow::Owned(Entity::Insert { block: Rc::new(Block { name: block.name.clone(), base: block.base, parts }), at: *at, angle: *angle }))
            }
        }
    }

    /// Every shape on the screen that a snap can find a point of: the
    /// lines, circles, arcs and polylines of the drawing, and those among
    /// the parts of each inserted block, where the block puts them.
    pub fn shapes(&self) -> Vec<Cow<'_, Entity>> {
        let mut all = Vec::new();
        for index in 0..self.entities.len() {
            match self.shown(index) {
                Some(entity) if entity.is_insert() => all.extend(entity.placed().into_iter().filter(|part| !part.entity.annotates()).map(|part| Cow::Owned(part.entity))),
                Some(entity) if !entity.annotates() => all.push(entity),
                _ => {}
            }
        }
        all
    }

    /// The place of the block called `name`, whatever the case of its letters.
    pub fn find_block(&self, name: &str) -> Option<usize> {
        self.blocks.iter().position(|block| block.name.eq_ignore_ascii_case(name))
    }

    /// Makes a block called `name` of the entities at `places`, in the
    /// order they are in the drawing, with `base` as its base point. Each
    /// part is the entity as it stands, on its layer and with what it has
    /// of its own; the entities stay as they are. Gives the place of the
    /// block, or nothing, with nothing made, if `places` names no entity.
    pub fn add_block(&mut self, name: &str, base: Point, places: &[usize]) -> Option<usize> {
        let mut places: Vec<usize> = places.iter().copied().filter(|&place| place < self.entities.len()).collect();
        places.sort_unstable();
        places.dedup();
        if places.is_empty() {
            return None;
        }
        let parts = places.iter().map(|&place| Part { entity: self.entities[place].clone(), layer: self.layer_of(place), own: self.own(place) }).collect();
        self.blocks.push(Rc::new(Block { name: name.to_string(), base, parts }));
        Some(self.blocks.len() - 1)
    }

    /// The blocks that have parts on the layer at `layer`, each by its
    /// place with how many.
    pub fn blocks_on(&self, layer: usize) -> Vec<(usize, usize)> {
        self.blocks_with(|part| part.layer == layer)
    }

    /// The blocks that have dimensions or leaders drawn in the style at
    /// `style`, each by its place with how many.
    pub fn blocks_in_style(&self, style: usize) -> Vec<(usize, usize)> {
        let Some(id) = self.dim_styles.get(style).map(|named| named.style.id) else { return Vec::new() };
        self.blocks_with(|part| part.entity.style().is_some_and(|had| had.id == id))
    }

    fn blocks_with(&self, wanted: impl Fn(&Part) -> bool) -> Vec<(usize, usize)> {
        let counted = self.blocks.iter().map(|block| block.parts.iter().filter(|part| wanted(part)).count());
        counted.enumerate().filter(|(_, many)| *many > 0).collect()
    }

    /// The entity pointed at from `p` with a reach of `reach`: the nearest
    /// that is seen, as its place in `entities`. One on a locked layer is
    /// given only when nothing else is within reach, so that a locked
    /// object never stands in the way of the one beside it. Of two equally
    /// near, the one drawn later.
    pub fn pick(&self, p: Point, reach: f64) -> Option<usize> {
        self.pick_among(p, reach, |_| true)
    }

    /// The object a dimension command is pointed at from `p`: as `pick`
    /// has it, but a dimension only when nothing that can be measured is
    /// within reach. A click on a circle is meant for the circle, also
    /// where the arrowhead of a dimension lies on it.
    pub fn pick_to_measure(&self, p: Point, reach: f64) -> Option<usize> {
        self.pick_among(p, reach, |entity| !entity.annotates()).or_else(|| self.pick(p, reach))
    }

    /// The text pointed at from `p`, as `pick` has it among the texts and
    /// the leaders, which have a note to change.
    pub fn pick_text(&self, p: Point, reach: f64) -> Option<usize> {
        self.pick_among(p, reach, |entity| entity.is_text() || entity.is_leader())
    }

    fn pick_among(&self, p: Point, reach: f64, wanted: impl Fn(&Entity) -> bool) -> Option<usize> {
        // What is unlocked goes before what is locked, and among either a
        // hatch goes last: a click on a line that a hatch ends at, or on
        // a hole in a solid one, is meant for the line or the hole.
        let mut best: Option<(usize, f64, (bool, bool))> = None;
        for (i, entity) in self.entities.iter().enumerate() {
            let Some(shown) = self.shown(i).filter(|_| wanted(entity)) else { continue };
            let (d, rank) = (shown.distance_to(p), (self.open(i), !entity.is_hatch()));
            if d <= reach && best.is_none_or(|(_, nearest, over)| if rank == over { d <= nearest } else { rank > over }) {
                best = Some((i, d, rank));
            }
        }
        best.map(|(i, ..)| i)
    }

    /// The last entity drawn that is seen.
    pub fn last_seen(&self) -> Option<usize> {
        (0..self.entities.len()).rev().find(|&i| self.seen(i))
    }

    /// The box round everything that is not on a frozen layer. Of an
    /// inserted block that is the parts whose own layers are not frozen.
    pub fn bounds(&self) -> Option<Bounds> {
        let thawed = self.entities.iter().enumerate().filter(|(i, _)| !self.layer(*i).frozen);
        let of = |entity: &Entity| match entity {
            Entity::Insert { .. } => {
                let parts = entity.placed().into_iter().filter(|part| self.layers.get(part.layer).is_some_and(|layer| !layer.frozen));
                parts.map(|part| part.entity.bounds()).reduce(Bounds::union)
            }
            other => Some(other.bounds()),
        };
        thawed.filter_map(|(_, entity)| of(entity)).reduce(Bounds::union)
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

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn dim(a: Point, b: Point, at: Point, kind: Measure) -> Entity {
        Entity::Dimension { a, b, at, kind, style: Style::STANDARD }
    }

    /// The two points of the dimension at `place`, and the place of its line.
    fn points(d: &Drawing, place: usize) -> (Point, Point, Point) {
        match d.entities[place] {
            Entity::Dimension { a, b, at, .. } => (a, b, at),
            ref other => panic!("{other:?}"),
        }
    }

    /// A line from 0,0 to 100,0 and a level dimension of it, attached at both ends.
    fn measured_line() -> Drawing {
        let mut d = Drawing::default();
        d.add(Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) });
        d.add(dim(p(0.0, 0.0), p(100.0, 0.0), p(50.0, -20.0), Measure::Level));
        let ties = [d.tie_at(p(0.0, 0.0)), d.tie_at(p(100.0, 0.0))];
        assert_eq!(ties.map(|tie| tie.map(|tie| tie.on)), [Some(On::End { far: false }), Some(On::End { far: true })]);
        d.set_ties(1, &ties);
        assert!(d.follow().is_empty());
        d
    }

    #[test]
    fn an_object_keeps_its_number_when_others_before_it_are_deleted() {
        let mut d = Drawing::default();
        for x in [0.0, 10.0, 20.0, 30.0] {
            d.add(Entity::Line { a: p(x, 0.0), b: p(x, 5.0) });
        }
        let third = d.tie_to(2, On::End { far: true }).unwrap();
        assert_eq!(d.place_of(third), Some(2));
        d.remove_all(&[0, 1]);
        assert_eq!(d.place_of(third), Some(0));
        // a new object never gets the number of one that is gone
        d.remove_all(&[0]);
        d.add(Entity::Line { a: p(20.0, 0.0), b: p(20.0, 5.0) });
        assert_eq!(d.place_of(third), None);
        assert_ne!(d.tie_to(1, On::End { far: true }), Some(third));
        // one pushed straight onto the list gets its number when it is first asked for
        d.entities.push(Entity::Circle { center: p(0.0, 0.0), radius: 1.0 });
        let pushed = d.tie_to(2, On::Centre).unwrap();
        assert!(d.in_step_now());
        assert_eq!(d.place_of(pushed), Some(2));
    }

    #[test]
    fn a_point_is_attached_to_the_end_corner_or_centre_it_is_on_to_the_bit() {
        let mut d = Drawing::default();
        d.add(Entity::Circle { center: p(0.0, 0.0), radius: 5.0 });
        d.add(Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], false));
        d.add(Entity::arc(p(50.0, 0.0), 10.0, 0.0, 90.0));
        let on = |d: &mut Drawing, x: f64, y: f64| d.tie_at(p(x, y)).map(|tie| (d.place_of(tie).unwrap(), tie.on));
        // an end or a corner before a centre, on the same point
        assert_eq!(on(&mut d, 0.0, 0.0), Some((1, On::Corner { nth: 0, of: 3 })));
        assert_eq!(on(&mut d, 10.0, 10.0), Some((1, On::Corner { nth: 2, of: 3 })));
        assert_eq!(on(&mut d, 60.0, 0.0), Some((2, On::End { far: false })));
        assert_eq!(on(&mut d, 50.0, 10.0), Some((2, On::End { far: true })));
        assert_eq!(on(&mut d, 50.0, 0.0), Some((2, On::Centre)));
        // a negative zero is zero
        assert_eq!(on(&mut d, -0.0, 0.0), Some((1, On::Corner { nth: 0, of: 3 })));
        // not the middle of a side, not a point a rounding off, not the outline of a circle
        assert_eq!(on(&mut d, 5.0, 0.0), None);
        assert_eq!(on(&mut d, 10.000000000000002, 0.0), None);
        assert_eq!(on(&mut d, 5.0, -0.0), None);
        // what is hidden is not meant
        d.layers.push(Layer::new("OFF"));
        d.layers[1].on = false;
        d.put_on(1, 1);
        assert_eq!(on(&mut d, 0.0, 0.0), Some((0, On::Centre)));
        assert_eq!(on(&mut d, 10.0, 10.0), None);
    }

    #[test]
    fn an_attached_point_goes_where_its_end_goes() {
        let mut d = measured_line();
        d.entities[0] = Entity::Line { a: p(0.0, 0.0), b: p(60.0, 0.0) };
        assert!(d.follow().is_empty());
        assert_eq!(points(&d, 1), (p(0.0, 0.0), p(60.0, 0.0), p(50.0, -20.0)));
        // moved by its own length, each end is still itself
        d.entities[0] = Entity::Line { a: p(60.0, 0.0), b: p(120.0, 0.0) };
        d.follow();
        assert_eq!(points(&d, 1), (p(60.0, 0.0), p(120.0, 0.0), p(110.0, -20.0)));
        // turned end for end, the dimension has its points the other way round
        d.entities[0] = Entity::Line { a: p(120.0, 0.0), b: p(60.0, 0.0) };
        d.follow();
        assert_eq!(points(&d, 1), (p(120.0, 0.0), p(60.0, 0.0), p(110.0, -20.0)));
        // nothing changed: nothing changes, however often it is asked
        let before = d.entities.clone();
        assert!(d.follow().is_empty());
        assert_eq!(d.entities, before);
    }

    #[test]
    fn a_point_that_a_new_piece_has_kept_stays_on_it() {
        // broken at 30: the far end is the end of the piece made since
        let mut d = measured_line();
        d.entities[0] = Entity::Line { a: p(0.0, 0.0), b: p(30.0, 0.0) };
        d.add_like(Entity::Line { a: p(30.0, 0.0), b: p(100.0, 0.0) }, 0);
        assert!(d.follow().is_empty());
        assert_eq!(points(&d, 1), (p(0.0, 0.0), p(100.0, 0.0), p(50.0, -20.0)));
        assert_eq!(d.place_of(d.ties(1)[1].unwrap()), Some(2));
        // but not on an object that was there already and only shares the point
        let mut d = measured_line();
        d.add(Entity::Line { a: p(100.0, 0.0), b: p(100.0, 50.0) });
        d.follow();
        d.entities[0] = Entity::Line { a: p(0.0, 0.0), b: p(30.0, 0.0) };
        d.follow();
        assert_eq!(points(&d, 1).1, p(30.0, 0.0));
        assert_eq!(d.place_of(d.ties(1)[1].unwrap()), Some(0));
    }

    #[test]
    fn a_polyline_made_over_is_looked_through_for_the_point() {
        let mut d = Drawing::default();
        d.add(Entity::straight(vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 120.0), p(0.0, 120.0)], true));
        d.add(dim(p(0.0, 120.0), p(200.0, 120.0), p(100.0, 140.0), Measure::Level));
        let ties = [d.tie_at(p(0.0, 120.0)), d.tie_at(p(200.0, 120.0))];
        d.set_ties(1, &ties);
        d.follow();
        // a corner cut off before them: they are the same corners under new numbers
        d.entities[0] = Entity::straight(vec![p(0.0, 0.0), p(190.0, 0.0), p(200.0, 10.0), p(200.0, 120.0), p(0.0, 120.0)], true);
        assert!(d.follow().is_empty());
        assert_eq!(points(&d, 1), (p(0.0, 120.0), p(200.0, 120.0), p(100.0, 140.0)));
        assert_eq!([0, 1].map(|nth| d.ties(1)[nth].unwrap().on), [On::Corner { nth: 4, of: 5 }, On::Corner { nth: 3, of: 5 }]);
        // its own corner cut off, 10 across and 30 down: the nearer of the two new points
        d.entities[0] = Entity::straight(
            vec![p(0.0, 0.0), p(190.0, 0.0), p(200.0, 10.0), p(200.0, 90.0), p(190.0, 120.0), p(0.0, 120.0)],
            true,
        );
        d.follow();
        assert_eq!(points(&d, 1).1, p(190.0, 120.0));
        // cut off evenly: of two equally near, the one that leaves the number as it was
        d.entities[0] = Entity::straight(vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 120.0), p(0.0, 120.0)], true);
        d.follow();
        assert_eq!(points(&d, 1).1, p(200.0, 120.0));
        d.entities[0] = Entity::straight(vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 110.0), p(190.0, 120.0), p(10.0, 120.0), p(0.0, 110.0)], true);
        d.follow();
        // both have come down 10, and the dimension line with them
        assert_eq!(points(&d, 1), (p(0.0, 110.0), p(200.0, 110.0), p(100.0, 130.0)));
        // become a line: its ends are looked through as its corners were
        d.entities[0] = Entity::Line { a: p(200.0, 110.0), b: p(0.0, 110.0) };
        d.follow();
        assert_eq!([0, 1].map(|nth| d.ties(1)[nth].unwrap().on), [On::End { far: true }, On::End { far: false }]);
    }

    #[test]
    fn what_was_on_an_object_that_is_gone_goes_to_another_on_the_spot_or_comes_loose() {
        let mut d = measured_line();
        d.add(Entity::Line { a: p(100.0, 50.0), b: p(100.0, 0.0) });
        d.follow();
        d.remove_all(&[0]);
        assert_eq!(d.follow(), [Loosed { dim: 0, which: 0, at: p(0.0, 0.0) }]);
        assert_eq!(points(&d, 0), (p(0.0, 0.0), p(100.0, 0.0), p(50.0, -20.0)));
        let ties = d.ties(0);
        assert_eq!(ties[0], None);
        assert_eq!(ties[1].map(|tie| (d.place_of(tie), tie.on)), Some((Some(1), On::End { far: true })));
        // it is said once
        assert!(d.follow().is_empty());
        // a free point follows nothing, even an end drawn onto it later
        d.add(Entity::Line { a: p(0.0, 0.0), b: p(0.0, 50.0) });
        d.entities[2] = Entity::Line { a: p(5.0, 5.0), b: p(0.0, 50.0) };
        d.follow();
        assert_eq!(points(&d, 0).0, p(0.0, 0.0));
    }

    #[test]
    fn the_dimension_line_goes_along_as_far_as_both_points_go_the_same_way() {
        let (level, aligned) = (Measure::Level, Measure::Aligned);
        let was = [p(0.0, 0.0), p(200.0, 0.0)];
        let at = p(100.0, -20.0);
        // moved whole
        assert_eq!(line_after(was, [p(50.0, 30.0), p(250.0, 30.0)], at, level), p(150.0, 10.0));
        // one end out: the line stays
        assert_eq!(line_after(was, [p(0.0, 0.0), p(250.0, 0.0)], at, level), at);
        // out and up together: up with both, not across
        assert_eq!(line_after(was, [p(0.0, 30.0), p(250.0, 30.0)], at, level), p(100.0, 10.0));
        assert_eq!(line_after(was, was, at, level), at);
        // aligned, moved whole
        let slope = [p(0.0, 0.0), p(30.0, 40.0)];
        assert_eq!(line_after(slope, [p(7.0, 1.0), p(37.0, 41.0)], p(-8.0, 6.0), aligned), p(-1.0, 7.0));
        // aligned, one end moved: as far to the left of the two points as it was, 10
        let after = line_after(slope, [p(0.0, 0.0), p(50.0, 0.0)], p(-8.0, 6.0), aligned);
        assert_eq!(after, p(25.0, 10.0));
        let after = line_after(slope, [p(0.0, 0.0), p(0.0, -50.0)], p(-8.0, 6.0), aligned);
        assert_eq!(after, p(10.0, -25.0));
    }

    #[test]
    fn a_dimension_line_that_was_moved_itself_is_where_it_was_put() {
        let mut d = measured_line();
        // line and dimension moved together by 10,10: once, not twice
        d.entities[0] = Entity::Line { a: p(10.0, 10.0), b: p(110.0, 10.0) };
        d.entities[1] = dim(p(10.0, 10.0), p(110.0, 10.0), p(60.0, -10.0), Measure::Level);
        d.follow();
        assert_eq!(points(&d, 1), (p(10.0, 10.0), p(110.0, 10.0), p(60.0, -10.0)));
        // the dimension moved alone: its points go back, its line stays
        d.entities[1] = dim(p(10.0, 40.0), p(110.0, 40.0), p(60.0, 20.0), Measure::Level);
        d.follow();
        assert_eq!(points(&d, 1), (p(10.0, 10.0), p(110.0, 10.0), p(60.0, 20.0)));
        // then the line alone: the dimension line goes with it from there
        d.entities[0] = Entity::Line { a: p(10.0, 0.0), b: p(110.0, 0.0) };
        d.follow();
        assert_eq!(points(&d, 1), (p(10.0, 0.0), p(110.0, 0.0), p(60.0, 10.0)));
    }

    #[test]
    fn copies_of_dimensions_are_attached_to_the_copies_of_their_objects() {
        let mut d = measured_line();
        d.add(Entity::Circle { center: p(0.0, 50.0), radius: 5.0 });
        d.add(dim(p(0.0, 50.0), p(100.0, 0.0), p(0.0, 0.0), Measure::Aligned));
        let ties = [d.tie_at(p(0.0, 50.0)), d.tie_at(p(100.0, 0.0))];
        d.set_ties(3, &ties);
        // the line and both dimensions copied twice over, the circle left out
        for round in 1..=2 {
            let up = 100.0 * round as f64;
            d.add(Entity::Line { a: p(0.0, up), b: p(100.0, up) });
            d.add(dim(p(0.0, up), p(100.0, up), p(50.0, up - 20.0), Measure::Level));
            d.add(dim(p(0.0, up + 50.0), p(100.0, up), p(0.0, up), Measure::Aligned));
        }
        d.tie_copies(&[0, 1, 3], 4);
        let held = |d: &Drawing, place: usize| [0, 1].map(|nth| d.ties(place)[nth].and_then(|tie| d.place_of(tie)));
        assert_eq!(held(&d, 5), [Some(4), Some(4)]);
        assert_eq!(held(&d, 8), [Some(7), Some(7)]);
        // the circle was not copied: that point of the copy is free
        assert_eq!(held(&d, 6), [None, Some(4)]);
        assert_eq!(held(&d, 9), [None, Some(7)]);
        // the originals are as they were
        assert_eq!(held(&d, 1), [Some(0), Some(0)]);
        assert_eq!(held(&d, 3), [Some(2), Some(0)]);
        assert!(d.follow().is_empty());
    }

    #[test]
    fn a_dimension_is_found_by_its_strokes_and_bounded_by_them() {
        let d = dim(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level);
        assert_eq!(d.distance_to(p(50.0, -25.0)), 5.0);
        assert_eq!(d.distance_to(p(100.0, -17.0)), 0.0);
        assert_eq!(d.length(), 200.0);
        assert_eq!(d.area(), None);
        assert!(!d.comes_round());
        let b = d.bounds();
        assert_eq!((b.min, b.max), (p(0.0, -21.5), p(200.0, -1.0)));
        assert_eq!(d.sides(), [d.clone()]);
    }

    /// The radius of the object at place 0 of `d`, written at `at`, as the
    /// last object of `d` and attached by `on`.
    fn with_radius(mut d: Drawing, on: On, at: Point) -> Drawing {
        let (tie, curve) = d.tie_to_curve(0, on).unwrap();
        d.add(Entity::Radial { center: curve.center, radius: curve.radius, at, across: false, sweep: curve.sweep, style: Style::STANDARD });
        let place = d.entities.len() - 1;
        d.set_ties(place, &[Some(tie)]);
        assert!(d.follow().is_empty());
        d
    }

    fn radial(d: &Drawing, place: usize) -> (Point, f64, Point, Option<(f64, f64)>) {
        match d.entities[place] {
            Entity::Radial { center, radius, at, sweep, .. } => (center, radius, at, sweep),
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_radius_takes_its_centre_and_radius_from_its_circle_whatever_becomes_of_it() {
        let hole = Drawing::of(vec![Entity::Circle { center: p(50.0, 60.0), radius: 15.0 }]);
        let mut d = with_radius(hole, On::Round, p(80.0, 60.0));
        assert_eq!(d.entities[1].reads().unwrap(), "R15");
        // the circle twice the size: the text is still 15 outside it
        d.entities[0] = Entity::Circle { center: p(50.0, 60.0), radius: 30.0 };
        assert!(d.follow().is_empty());
        assert_eq!(radial(&d, 1), (p(50.0, 60.0), 30.0, p(95.0, 60.0), None));
        assert_eq!(d.entities[1].reads().unwrap(), "R30");
        // moved: the text goes with it, to the bit
        d.entities[0] = Entity::Circle { center: p(50.5, 10.0), radius: 30.0 };
        d.follow();
        assert_eq!(radial(&d, 1), (p(50.5, 10.0), 30.0, p(95.5, 10.0), None));
        // cut down to an arc: the same object, and the dimension knows where the arc ends
        d.entities[0] = Entity::arc(p(50.5, 10.0), 30.0, 0.0, 90.0);
        assert!(d.follow().is_empty());
        assert_eq!(radial(&d, 1).3, Some((0.0, 90.0)));
        assert_eq!(d.ties(1)[0].unwrap().on, On::Round);

        // text inside the circle stays as far along the radius in proportion
        let hole = Drawing::of(vec![Entity::Circle { center: p(0.0, 0.0), radius: 20.0 }]);
        let mut d = with_radius(hole, On::Round, p(0.0, 5.0));
        d.entities[0] = Entity::Circle { center: p(0.0, 0.0), radius: 40.0 };
        d.follow();
        assert_eq!(radial(&d, 1).2, p(0.0, 10.0));
        // text that was put somewhere else since is where it was put
        d.entities[1] = Entity::Radial { center: p(0.0, 0.0), radius: 40.0, at: p(-70.0, 0.0), across: false, sweep: None, style: Style::STANDARD };
        d.entities[0] = Entity::Circle { center: p(0.0, 0.0), radius: 10.0 };
        d.follow();
        assert_eq!(radial(&d, 1), (p(0.0, 0.0), 10.0, p(-70.0, 0.0), None));
    }

    /// A plate 100 by 60 with its lower right corner rounded with radius
    /// 10: corners at 0,0  90,0  100,10  100,60  0,60.
    fn rounded_plate() -> Entity {
        let bulge = (std::f64::consts::FRAC_PI_8).tan();
        let corner = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        Entity::Polyline {
            verts: vec![corner(0.0, 0.0, 0.0), corner(90.0, 0.0, bulge), corner(100.0, 10.0, 0.0), corner(100.0, 60.0, 0.0), corner(0.0, 60.0, 0.0)],
            closed: true,
        }
    }

    #[test]
    fn a_radius_on_an_arc_side_of_a_polyline_stays_on_that_arc() {
        let mut d = with_radius(Drawing::of(vec![rounded_plate()]), On::Side { nth: 1, of: 5 }, p(110.0, -10.0));
        let (center, radius, _, sweep) = radial(&d, 1);
        assert!(center.dist(p(90.0, 10.0)) < 1e-9 && (radius - 10.0).abs() < 1e-9);
        assert_eq!(d.entities[1].reads().unwrap(), "R10");
        let (start, end) = sweep.unwrap();
        assert!((start - 270.0).abs() < 1e-9 && end.rem_euclid(360.0) < 1e-9, "{start} {end}");
        // a straight side has no radius, and nor has a side there is not
        assert!(d.tie_to_curve(0, On::Side { nth: 0, of: 5 }).is_none());
        assert!(d.tie_to_curve(0, On::Side { nth: 7, of: 5 }).is_none());
        assert!(d.tie_to_curve(0, On::Round).is_none());

        // another corner cut off before it: the same arc, one side further on
        let Entity::Polyline { mut verts, .. } = rounded_plate() else { unreachable!() };
        verts.splice(0..1, [Vertex { p: p(0.0, 5.0), bulge: 0.0 }, Vertex { p: p(5.0, 0.0), bulge: 0.0 }]);
        d.entities[0] = Entity::Polyline { verts, closed: true };
        assert!(d.follow().is_empty());
        assert_eq!(d.ties(1)[0].unwrap().on, On::Side { nth: 2, of: 6 });
        assert_eq!(d.entities[1].reads().unwrap(), "R10");

        // taken apart: the polyline is gone, and the arc that was its side has the radius
        let sides = d.entities[0].sides();
        d.remove_all(&[0]);
        for side in sides {
            d.add(side);
        }
        assert!(d.follow().is_empty());
        let tie = d.ties(0)[0].unwrap();
        assert_eq!(tie.on, On::Round);
        assert!(matches!(d.entities[d.place_of(tie).unwrap()], Entity::Arc { .. }));

        // that arc put back into a polyline, in place: it is a side again
        let arc = d.place_of(tie).unwrap();
        d.entities[arc] = rounded_plate();
        assert!(d.follow().is_empty());
        assert_eq!(d.ties(0)[0].unwrap().on, On::Side { nth: 1, of: 5 });

        // stretched, the side has another radius, and the dimension reads it
        let Entity::Polyline { mut verts, .. } = rounded_plate() else { unreachable!() };
        verts[1].p = p(80.0, 0.0);
        verts[2].p = p(100.0, 20.0);
        d.entities[arc] = Entity::Polyline { verts, closed: true };
        d.follow();
        assert_eq!(d.entities[0].reads().unwrap(), "R20");
    }

    #[test]
    fn a_radius_whose_circle_is_gone_comes_loose_and_reads_what_it_read() {
        let two = Drawing::of(vec![Entity::Circle { center: p(50.0, 60.0), radius: 15.0 }, Entity::Line { a: p(0.0, 0.0), b: p(9.0, 9.0) }]);
        let mut d = with_radius(two, On::Round, p(80.0, 60.0));
        d.remove_all(&[0]);
        assert_eq!(d.follow(), [Loosed { dim: 1, which: 0, at: p(50.0, 60.0) }]);
        assert_eq!(d.ties(1), [None; 4]);
        assert_eq!(radial(&d, 1), (p(50.0, 60.0), 15.0, p(80.0, 60.0), None));
        // and it is said once
        assert!(d.follow().is_empty());
        // another circle on the very same place takes it over
        let two = Drawing::of(vec![Entity::Circle { center: p(50.0, 60.0), radius: 15.0 }, Entity::arc(p(50.0, 60.0), 15.0, 10.0, 80.0)]);
        let mut d = with_radius(two, On::Round, p(80.0, 60.0));
        d.remove_all(&[0]);
        assert!(d.follow().is_empty());
        assert_eq!(d.place_of(d.ties(1)[0].unwrap()), Some(0));
        assert_eq!(radial(&d, 1).3, Some((10.0, 80.0)));
    }

    /// Two lines from 0,0, along +X and straight up, and the angle between
    /// them with its arc through 30,40: object 2.
    fn square_corner() -> Drawing {
        let mut d = Drawing::default();
        d.add(Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) });
        d.add(Entity::Line { a: p(0.0, 0.0), b: p(0.0, 100.0) });
        d.add(Entity::Angular { legs: [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]], back: [false, false], at: p(30.0, 40.0), style: Style::STANDARD });
        let ties = [d.tie_to(0, On::End { far: false }), d.tie_to(0, On::End { far: true }), d.tie_to(1, On::End { far: false }), d.tie_to(1, On::End { far: true })];
        d.set_ties(2, &ties);
        assert!(d.follow().is_empty());
        assert_eq!(d.entities[2].reads().unwrap(), "90\u{b0}");
        d
    }

    fn angular(d: &Drawing, place: usize) -> ([[Point; 2]; 2], Point) {
        match d.entities[place] {
            Entity::Angular { legs, at, .. } => (legs, at),
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_angle_follows_the_two_lines_it_is_between() {
        let mut d = square_corner();
        // the second line turned to 45 degrees: the arc is as far from the
        // corner as it was, 50, and as far round in proportion
        d.entities[1] = Entity::Line { a: p(0.0, 0.0), b: p(70.0, 70.0) };
        assert!(d.follow().is_empty());
        assert_eq!(d.entities[2].reads().unwrap(), "45\u{b0}");
        let (legs, at) = angular(&d, 2);
        assert_eq!(legs[1], [p(0.0, 0.0), p(70.0, 70.0)]);
        let share = p(30.0, 40.0).y.atan2(30.0).to_degrees() / 90.0;
        assert!(at.dist(p(0.0, 0.0).polar(50.0, 45.0 * share)) < 1e-9, "{at:?}");
        // cut short or carried on, a line is the same line: the angle and its arc stay
        d.entities[0] = Entity::Line { a: p(20.0, 0.0), b: p(60.0, 0.0) };
        d.follow();
        assert_eq!(d.entities[2].reads().unwrap(), "45\u{b0}");
        assert_eq!(angular(&d, 2).1, at);
        // turned past the other line and on, it is the same one of the four angles
        d.entities[1] = Entity::Line { a: p(0.0, 0.0), b: p(70.0, -70.0) };
        d.follow();
        assert_eq!(d.entities[2].reads().unwrap(), "45\u{b0}");
        assert!(angular(&d, 2).1.y < 0.0);
        d.entities[1] = Entity::Line { a: p(0.0, 0.0), b: p(-70.0, -70.0) };
        d.follow();
        assert_eq!(d.entities[2].reads().unwrap(), "135\u{b0}");
        // both moved the same way: the arc goes along, to the bit
        let before = angular(&d, 2).1;
        d.entities[0] = Entity::Line { a: p(20.5, 7.0), b: p(60.5, 7.0) };
        d.entities[1] = Entity::Line { a: p(0.5, 7.0), b: p(-69.5, -63.0) };
        d.follow();
        assert_eq!(angular(&d, 2).1, p(before.x + 0.5, before.y + 7.0));
    }

    #[test]
    fn lines_made_parallel_leave_the_angle_its_number_and_take_the_arc_back_after() {
        let mut d = square_corner();
        d.entities[1] = Entity::Line { a: p(0.0, 50.0), b: p(100.0, 50.0) };
        assert!(d.follow().is_empty());
        assert_eq!(d.entities[2].reads().unwrap(), "0\u{b0}");
        // no corner: the place stays where it was, and only the number is drawn there
        assert_eq!(angular(&d, 2).1, p(30.0, 40.0));
        let drawn = d.entities[2].drawn().unwrap();
        assert_eq!(drawn.line, (p(30.0, 40.0), p(30.0, 40.0)));
        // no longer parallel: an arc again, through the place it has
        d.entities[1] = Entity::Line { a: p(0.0, 0.0), b: p(0.0, 100.0) };
        d.follow();
        assert_eq!(d.entities[2].reads().unwrap(), "90\u{b0}");
        assert_eq!(d.entities[2].drawn().unwrap().line, (p(50.0, 0.0), p(0.0, 50.0)));
    }

    #[test]
    fn an_angle_whose_line_is_gone_keeps_that_line_where_it_was() {
        let mut d = square_corner();
        d.remove_all(&[1]);
        // its end on the corner is an end of the other line too, and is attached to that
        assert_eq!(d.follow(), [Loosed { dim: 1, which: 3, at: p(0.0, 100.0) }]);
        assert_eq!(d.entities[1].reads().unwrap(), "90\u{b0}");
        let ties = d.ties(1);
        assert_eq!(ties.map(|tie| tie.and_then(|tie| d.place_of(tie))), [Some(0), Some(0), Some(0), None]);
        // the other line is still followed
        d.entities[0] = Entity::Line { a: p(0.0, 0.0), b: p(50.0, 50.0) };
        assert!(d.follow().is_empty());
        assert_eq!(d.entities[1].reads().unwrap(), "45\u{b0}");

        // two lines that do not touch: the one that is gone leaves both its points free
        let mut d = Drawing::default();
        d.add(Entity::Line { a: p(10.0, 0.0), b: p(100.0, 0.0) });
        d.add(Entity::Line { a: p(0.0, 10.0), b: p(0.0, 100.0) });
        d.add(Entity::Angular { legs: [[p(10.0, 0.0), p(100.0, 0.0)], [p(0.0, 10.0), p(0.0, 100.0)]], back: [false, false], at: p(30.0, 40.0), style: Style::STANDARD });
        let ties = [d.tie_at(p(10.0, 0.0)), d.tie_at(p(100.0, 0.0)), d.tie_at(p(0.0, 10.0)), d.tie_at(p(0.0, 100.0))];
        d.set_ties(2, &ties);
        d.follow();
        d.remove_all(&[0]);
        assert_eq!(d.follow(), [Loosed { dim: 1, which: 0, at: p(10.0, 0.0) }, Loosed { dim: 1, which: 1, at: p(100.0, 0.0) }]);
        assert_eq!(angular(&d, 1).0, [[p(10.0, 0.0), p(100.0, 0.0)], [p(0.0, 10.0), p(0.0, 100.0)]]);
        d.remove_all(&[0]);
        assert_eq!(d.follow().len(), 2);
        assert_eq!(d.ties(0), [None; 4]);
        assert_eq!(d.entities[0].reads().unwrap(), "90\u{b0}");
    }

    #[test]
    fn a_rounded_corner_between_the_two_sides_leaves_their_angle() {
        // the angle at the lower right corner of a plate, between its bottom and its right side
        let mut d = Drawing::of(vec![Entity::straight(vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 60.0), p(0.0, 60.0)], true)]);
        d.add(Entity::Angular { legs: [[p(0.0, 0.0), p(100.0, 0.0)], [p(100.0, 0.0), p(100.0, 60.0)]], back: [true, false], at: p(80.0, 20.0), style: Style::STANDARD });
        let corner = |nth: usize| On::Corner { nth, of: 4 };
        let ties = [d.tie_to(0, corner(0)), d.tie_to(0, corner(1)), d.tie_to(0, corner(1)), d.tie_to(0, corner(2))];
        d.set_ties(1, &ties);
        d.follow();
        assert_eq!(d.entities[1].reads().unwrap(), "90\u{b0}");
        d.entities[0] = rounded_plate();
        assert!(d.follow().is_empty());
        // each line has gone to the end of the arc that is on it
        let (legs, _) = angular(&d, 1);
        assert_eq!(legs, [[p(0.0, 0.0), p(90.0, 0.0)], [p(100.0, 10.0), p(100.0, 60.0)]]);
        assert_eq!(d.entities[1].reads().unwrap(), "90\u{b0}");
    }

    #[test]
    fn copies_of_a_radius_and_an_angle_are_attached_to_the_copies() {
        let mut d = square_corner();
        d.add(Entity::Circle { center: p(50.0, 50.0), radius: 5.0 });
        let (tie, curve) = d.tie_to_curve(3, On::Round).unwrap();
        d.add(Entity::Radial { center: curve.center, radius: 5.0, at: p(60.0, 60.0), across: true, sweep: None, style: Style::STANDARD });
        d.set_ties(4, &[Some(tie)]);
        // all five copied, 200 to the right; then the two lines and the angle alone
        for place in 0..5 {
            let copy = d.entities[place].clone();
            d.add(copy);
        }
        d.tie_copies(&[0, 1, 2, 3, 4], 5);
        d.add(d.entities[2].clone());
        d.add(d.entities[4].clone());
        d.tie_copies(&[2, 4], 10);
        let held = |d: &Drawing, place: usize| d.ties(place).map(|tie| tie.and_then(|tie| d.place_of(tie)));
        assert_eq!(held(&d, 7), [Some(5), Some(5), Some(6), Some(6)]);
        assert_eq!(held(&d, 9), [Some(8), None, None, None]);
        // copied without what they measure, they are free
        assert_eq!(held(&d, 10), [None; 4]);
        assert_eq!(held(&d, 11), [None; 4]);
        assert_eq!(held(&d, 2), [Some(0), Some(0), Some(1), Some(1)]);
        assert!(d.follow().is_empty());
    }

    #[test]
    fn a_radius_and_an_angle_are_found_by_their_strokes() {
        let r = Entity::Radial { center: p(0.0, 0.0), radius: 10.0, at: p(30.0, 0.0), across: false, sweep: None, style: Style::STANDARD };
        assert!(r.is_dimension() && !r.comes_round());
        assert_eq!(r.distance_to(p(20.0, 0.0)), 0.0);
        assert_eq!(r.distance_to(p(20.0, -3.0)), 3.0);
        // not by the circle it measures
        assert!(r.distance_to(p(0.0, 10.0)) > 5.0);
        assert_eq!(r.bounds().min, p(10.0, -0.5));
        assert_eq!(r.length(), 10.0);
        let a = Entity::Angular { legs: [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]], back: [false, false], at: p(30.0, 40.0), style: Style::STANDARD };
        assert!(a.distance_to(p(0.0, 0.0).polar(50.0, 20.0)) < 0.02);
        assert!((a.distance_to(p(0.0, 0.0).polar(45.0, 20.0)) - 5.0).abs() < 0.02);
        assert_eq!(a.length(), 90.0);
        assert!(!Entity::Line { a: p(0.0, 0.0), b: p(1.0, 0.0) }.is_dimension());
        assert_eq!(Entity::Line { a: p(0.0, 0.0), b: p(1.0, 0.0) }.drawn(), None);
    }

    fn styled_drawing() -> Drawing {
        let mut d = Drawing::of(vec![Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) }]);
        d.add(dim(p(0.0, 0.0), p(100.0, 0.0), p(50.0, -20.0), Measure::Level));
        let iso = d.add_style("ISO");
        d.set_dim_current(iso);
        d.add(Entity::Dimension { a: p(0.0, 0.0), b: p(100.0, 0.0), at: p(50.0, -40.0), kind: Measure::Level, style: d.style_now() });
        d.add(Entity::Radial { center: p(0.0, 0.0), radius: 10.0, at: p(20.0, 20.0), across: true, sweep: None, style: d.style_now() });
        d
    }

    #[test]
    fn a_drawing_starts_with_the_style_standard_and_styles_are_added_and_taken_out() {
        let mut d = Drawing::default();
        assert_eq!(d.dim_styles(), [Named { name: "Standard".to_string(), style: Style::STANDARD }]);
        assert_eq!((d.dim_current(), d.style_now(), d.styled()), (0, Style::STANDARD, false));
        // a new style is a copy of the current one under a number of its own, and is not current
        assert_eq!(d.add_style("ISO"), 1);
        assert_eq!(d.dim_styles()[1], Named { name: "ISO".to_string(), style: Style { id: 1, ..Style::STANDARD } });
        assert_eq!((d.dim_current(), d.styled()), (0, true));
        assert_eq!((d.find_style("iso"), d.find_style("Standard"), d.find_style("none")), (Some(1), Some(0), None));
        d.set_dim_current(1);
        d.set_dim_current(7);
        assert_eq!(d.dim_current(), 1);
        d.set_style(1, Style { height: 5.0, ..d.style_now() });
        assert_eq!(d.add_style("BIG"), 2);
        assert_eq!(d.dim_styles()[2].style, Style { id: 2, height: 5.0, ..Style::STANDARD });
        d.rename_style(2, "LARGE");
        assert_eq!((d.find_style("BIG"), d.find_style("LARGE")), (None, Some(2)));
        // Standard, the current style and one with dimensions stay; a number is never given again
        assert!(!d.remove_style(0) && !d.remove_style(1) && !d.remove_style(9));
        assert!(d.remove_style(2));
        assert_eq!(d.add_style("AGAIN"), 2);
        assert_eq!(d.dim_styles()[2].style.id, 3);
        // taking out a style before the current one leaves the current one current
        d.set_dim_current(2);
        assert!(d.remove_style(1));
        assert_eq!((d.dim_current(), d.dim_styles()[d.dim_current()].name.as_str()), (1, "AGAIN"));
    }

    #[test]
    fn a_style_changed_is_given_at_once_to_every_dimension_drawn_in_it() {
        let mut d = styled_drawing();
        assert_eq!([0, 1, 2, 3].map(|i| d.style_of(i)), [None, Some(0), Some(1), Some(1)]);
        assert_eq!((d.drawn_in(0), d.drawn_in(1)), (vec![1], vec![2, 3]));
        let was = d.entities.clone();
        let wanted = Style { arrow: 2.0, height: 5.0, gap: 0.5, decimals: 1, ..d.style_now() };
        // the number of the style is its own: what is given cannot change it
        assert_eq!(d.set_style(1, Style { id: 77, ..wanted }), 2);
        assert_eq!(d.dim_styles()[1].style, wanted);
        assert_eq!((d.entities[2].style(), d.entities[3].style()), (Some(wanted), Some(wanted)));
        // nothing else of them, and nothing of the others, is different
        assert_eq!(d.entities[..2], was[..2]);
        for i in [2, 3] {
            let mut back = d.entities[i].clone();
            back.restyle(Style { id: 1, ..Style::STANDARD });
            assert_eq!(back, was[i]);
        }
        assert_eq!(d.entities[2].drawn().unwrap().text_box[3].y - d.entities[2].drawn().unwrap().text_box[0].y, 5.0);
        // a dimension put in another style is drawn with that style's settings from then on
        assert!(d.put_in_style(1, 1) && !d.put_in_style(0, 1) && !d.put_in_style(1, 5));
        assert_eq!((d.style_of(1), d.entities[1].style()), (Some(1), Some(wanted)));
        assert_eq!(d.set_style(1, Style { height: 2.0, ..wanted }), 3);
        assert_eq!(d.set_style(0, Style { height: 9.0, ..Style::STANDARD }), 0);
        assert_eq!(d.set_style(5, wanted), 0);
        // a style with dimensions is not taken out from under them
        d.set_dim_current(0);
        assert!(!d.remove_style(1));
        for i in d.drawn_in(1) {
            d.put_in_style(i, 0);
        }
        assert!(d.remove_style(1));
        assert_eq!([1, 2, 3].map(|i| d.entities[i].style().unwrap().height), [9.0; 3]);
        // what a dimension measures is its own business
        assert_eq!([1, 2, 3].map(|i| d.entities[i].measures()), [Some(100.0), Some(100.0), Some(20.0)]);
        assert_eq!(d.entities[0].measures(), None);
    }

    #[test]
    fn the_filing_keeps_the_styles_and_what_each_dimension_is_drawn_with() {
        let mut d = styled_drawing();
        let (kept, was) = (d.filing(), d.entities.clone());
        assert!(d.filing() == kept);
        // each of these is a difference, and is put back
        d.set_style(1, Style { decimals: 2, ..d.style_now() });
        assert!(d.filing() != kept);
        assert!(d.refile(kept.clone()) && d.filing() == kept && d.entities == was);
        d.put_in_style(1, 1);
        assert!(d.filing() != kept);
        assert!(d.refile(kept.clone()) && d.entities == was);
        d.set_dim_current(0);
        d.rename_style(1, "OTHER");
        let made = d.add_style("NEW");
        assert_eq!(kept.styles_made_since(&d), ["NEW"]);
        d.put_in_style(2, made);
        assert!(d.refile(kept.clone()) && d.filing() == kept && d.entities == was);
        assert_eq!((d.dim_styles().len(), d.dim_current(), d.dim_styles()[1].name.as_str()), (2, 1, "ISO"));
        assert_eq!(kept.styles_made_since(&d), [""; 0]);
        // the next style made gets the number the one taken back had
        let next = d.add_style("NEXT");
        assert_eq!(d.dim_styles()[next].style.id, 2);
    }

    #[test]
    fn a_text_is_found_on_its_lines_and_bounded_by_its_strokes() {
        let note = Entity::Text { at: p(10.0, 20.0), height: 6.0, angle: 0.0, justify: Justify::Left, lines: vec!["LL".to_string(), "L".to_string()] };
        assert!(note.is_text() && note.annotates() && !note.is_dimension() && !note.comes_round());
        assert!(!Entity::Line { a: p(0.0, 0.0), b: p(1.0, 0.0) }.annotates());
        assert_eq!(note.strokes().map(|strokes| strokes.len()), Some(6));
        assert_eq!((note.drawn(), note.reads(), note.measures(), note.style(), note.area()), (None, None, None, None, None));
        // between the letters of the first line is on the text; beside the short second line is not
        assert_eq!(note.distance_to(p(15.0, 23.0)), 0.0);
        assert!((note.distance_to(p(17.0, 10.4)) - 3.0).abs() < 1e-12);
        // the box round it is round what is written: 9.5 wide, from the second baseline to the top of the first line
        let b = note.bounds();
        assert_eq!((b.min.x, b.max.x, b.max.y), (10.0, 19.5, 26.0));
        assert!((b.min.y - 10.4).abs() < 1e-12);
        // how long it is: how wide
        assert_eq!(note.length(), 9.5);
        // it has no end, corner, centre or arc for a dimension to hold on to
        assert!(note.named(On::End { far: false }).is_empty() && note.named(On::Centre).is_empty() && note.curves().is_empty());
        // pointed at among the texts, past a line that is nearer
        let mut d = Drawing::of(vec![note, Entity::Line { a: p(0.0, 27.0), b: p(30.0, 27.0) }]);
        assert_eq!(d.pick(p(15.0, 26.8), 2.0), Some(1));
        assert_eq!(d.pick_text(p(15.0, 26.8), 2.0), Some(0));
        assert_eq!(d.pick_text(p(15.0, 40.0), 2.0), None);
        assert_eq!(d.pick_to_measure(p(15.0, 23.0), 5.0), Some(1));
        // and it takes no part in what dimensions follow
        assert!(d.follow().is_empty());
        assert_eq!(d.bounds().map(|b| (b.min, b.max)), Some((p(0.0, 20.0 - 1.6 * 6.0), p(30.0, 27.0))));
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::straight(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], true)
    }

    const RULED: Fill = Fill::Lines { angle: 45.0, spacing: 5.0 };

    /// Hatches the area of `d` that `at` is in, as `hatch` does.
    fn hatched(d: &mut Drawing, at: Point, fill: Fill) -> usize {
        let area = Map::of(&d.outlines()).area_at(at).unwrap().clone();
        d.add_hatch(&area, fill, Point::ORIGIN, at)
    }

    /// A plate 60 by 40 with a hole of radius 5 in it, hatched: objects 0, 1 and 2.
    fn hatched_plate(fill: Fill) -> Drawing {
        let mut d = Drawing::of(vec![rect(0.0, 0.0, 60.0, 40.0), Entity::Circle { center: p(40.0, 20.0), radius: 5.0 }]);
        hatched(&mut d, p(10.0, 10.0), fill);
        d
    }

    fn size(d: &Drawing, place: usize) -> f64 {
        d.entities[place].area().unwrap()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * (1.0 + b.abs())
    }

    const PI: f64 = std::f64::consts::PI;

    #[test]
    fn a_hatch_is_the_area_between_its_objects_and_is_tied_to_them() {
        let mut d = hatched_plate(RULED);
        let Entity::Hatch { loops, fill, origin } = &d.entities[2] else { panic!() };
        assert_eq!((loops.len(), *fill, *origin), (2, RULED, p(0.0, 0.0)));
        // the outline as the rectangle has it, and the hole as two half circles, clockwise
        assert_eq!(loops[0].iter().map(|v| v.p).collect::<Vec<_>>(), [p(0.0, 0.0), p(60.0, 0.0), p(60.0, 40.0), p(0.0, 40.0)]);
        assert_eq!(loops[1].iter().map(|v| v.bulge).collect::<Vec<_>>(), [-1.0, -1.0]);
        assert!(near(size(&d, 2), 2400.0 - PI * 25.0));
        assert_eq!(d.boundary_of(2), Some(vec![0, 1]));
        assert_eq!((d.boundary_of(0), d.boundary_of(5)), (None, None));
        // nothing has changed: nothing to follow, nothing to say
        assert!(d.follow().is_empty() && d.hatch_notes().is_empty());
        let hatch = &d.entities[2];
        assert!(hatch.is_hatch() && hatch.annotates() && !hatch.is_dimension() && !hatch.comes_round());
        assert!(hatch.named(On::End { far: false }).is_empty() && hatch.curves().is_empty());
        let b = hatch.bounds();
        assert_eq!((b.min, b.max), (p(0.0, 0.0), p(60.0, 40.0)));
        // it is no outline for another hatch, and what is hidden is none either
        assert_eq!(d.outlines().iter().map(|(place, _)| *place).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn a_hatch_follows_a_hole_that_is_scaled_and_an_outline_that_is_stretched() {
        let mut d = hatched_plate(RULED);
        d.entities[1] = Entity::Circle { center: p(40.0, 20.0), radius: 8.0 };
        assert!(d.follow().is_empty());
        assert!(near(size(&d, 2), 2400.0 - PI * 64.0), "{}", size(&d, 2));
        // the right end of the plate pulled out by 20
        d.entities[0] = Entity::straight(vec![p(0.0, 0.0), p(80.0, 0.0), p(80.0, 40.0), p(0.0, 40.0)], true);
        d.follow();
        assert!(near(size(&d, 2), 3200.0 - PI * 64.0));
        // the hole moved, and then moved out of the plate altogether: it is no hole any more
        d.entities[1] = Entity::Circle { center: p(20.0, 20.0), radius: 8.0 };
        d.follow();
        assert!(!hatch::inside(match &d.entities[2] { Entity::Hatch { loops, .. } => loops, _ => panic!() }, p(20.0, 20.0)));
        d.entities[1] = Entity::Circle { center: p(200.0, 20.0), radius: 8.0 };
        d.follow();
        assert!(near(size(&d, 2), 3200.0));
        // and back in: it is a hole again, for the hatch is still tied to it
        d.entities[1] = Entity::Circle { center: p(40.0, 20.0), radius: 5.0 };
        d.follow();
        assert!(near(size(&d, 2), 3200.0 - PI * 25.0));
        assert_eq!((d.boundary_of(2), d.hatch_notes()), (Some(vec![0, 1]), vec![]));
        // a circle drawn in the area afterwards is not part of its boundary
        d.add(Entity::Circle { center: p(10.0, 10.0), radius: 3.0 });
        d.follow();
        assert!(near(size(&d, 2), 3200.0 - PI * 25.0));
    }

    #[test]
    fn a_hatch_goes_along_with_its_boundary_and_stays_in_it_when_moved_alone() {
        use crate::select::moved;
        let mut d = hatched_plate(RULED);
        let was = d.entities[2].clone();
        // all three moved together: the hatch is where the move put it, its origin too
        for place in 0..3 {
            d.entities[place] = moved(&d.entities[place], p(0.0, 0.0), p(100.0, 7.0));
        }
        d.follow();
        assert_eq!(d.entities[2], moved(&was, p(0.0, 0.0), p(100.0, 7.0)));
        assert_eq!((d.hatch_notes(), d.boundary_of(2)), (vec![], Some(vec![0, 1])));
        // the plate and the hole moved, the hatch not: it follows, and its lines stay where they were
        let was = d.entities[2].clone();
        for place in 0..2 {
            d.entities[place] = moved(&d.entities[place], p(0.0, 0.0), p(-100.0, -7.0));
        }
        d.follow();
        let Entity::Hatch { loops, origin, .. } = &d.entities[2] else { panic!() };
        assert_eq!((loops[0][0].p, *origin), (p(0.0, 0.0), p(100.0, 7.0)));
        assert!(d.hatch_notes().is_empty());
        assert_ne!(d.entities[2], was);
        // the hatch moved alone: it is put back in its boundary, and that is said
        let was = d.entities[2].clone();
        d.entities[2] = moved(&was, p(0.0, 0.0), p(5.0, 50.0));
        d.follow();
        let Entity::Hatch { loops, origin, .. } = &d.entities[2] else { panic!() };
        assert_eq!((loops[0][0].p, *origin), (p(0.0, 0.0), p(105.0, 57.0)));
        assert_eq!(d.hatch_notes(), [HatchNote::Stays { hatch: 2 }]);
        assert_eq!(d.boundary_of(2), Some(vec![0, 1]));
    }

    #[test]
    fn a_hole_deleted_is_filled_and_an_outline_deleted_leaves_the_hatch_loose() {
        let mut d = hatched_plate(Fill::Solid);
        d.remove_all(&[1]);
        d.follow();
        assert!(near(size(&d, 1), 2400.0));
        assert_eq!((d.boundary_of(1), d.hatch_notes()), (Some(vec![0]), vec![]));
        let was = d.entities[1].clone();
        d.remove_all(&[0]);
        d.follow();
        // it stays as it was drawn, tied to nothing, and that is said once
        assert_eq!((d.entities[0].clone(), d.boundary_of(0)), (was.clone(), None));
        assert_eq!(d.hatch_notes(), [HatchNote::Loose { hatch: 0, gone: 1 }]);
        d.follow();
        assert!(d.hatch_notes().is_empty());
        // loose, it is moved like anything else and stays where it is put
        d.entities[0] = crate::select::moved(&was, p(0.0, 0.0), p(10.0, 10.0));
        d.follow();
        assert_eq!(d.entities[0].bounds().min, p(10.0, 10.0));
    }

    #[test]
    fn a_boundary_that_no_longer_closes_leaves_the_hatch_as_it_was_until_it_closes_again() {
        // four lines round a square
        let line = |x0: f64, y0: f64, x1: f64, y1: f64| Entity::Line { a: p(x0, y0), b: p(x1, y1) };
        let mut d = Drawing::of(vec![line(0.0, 0.0, 40.0, 0.0), line(40.0, 0.0, 40.0, 30.0), line(40.0, 30.0, 0.0, 30.0), line(0.0, 30.0, 0.0, 0.0)]);
        hatched(&mut d, p(20.0, 15.0), RULED);
        assert_eq!(d.boundary_of(4), Some(vec![0, 1, 2, 3]));
        let was = d.entities[4].clone();
        // one of them shortened so that it stops short of the corner: the hatch is as it
        // was, tied to the four still, and that is said once
        d.entities[3] = line(0.0, 30.0, 0.0, 2.0);
        d.follow();
        assert_eq!((d.entities[4].clone(), d.boundary_of(4), d.hatch_waits(4)), (was.clone(), Some(vec![0, 1, 2, 3]), true));
        assert_eq!(d.hatch_notes(), [HatchNote::Open { hatch: 4 }]);
        d.entities[3] = line(0.0, 30.0, 0.0, 5.0);
        d.follow();
        assert_eq!((d.entities[4].clone(), d.hatch_notes()), (was.clone(), vec![]));
        // moved while it waits, it is where it is put
        d.entities[4] = crate::select::moved(&was, p(0.0, 0.0), p(0.0, 100.0));
        d.follow();
        assert_eq!((d.entities[4].bounds().min, d.hatch_waits(4), d.hatch_notes()), (p(0.0, 100.0), true, vec![]));
        // the corner closed again, somewhere else: the hatch is what the four shut in now
        d.entities[3] = line(0.0, 30.0, 0.0, 0.0);
        d.entities[1] = line(40.0, 0.0, 50.0, 30.0);
        d.entities[2] = line(50.0, 30.0, 0.0, 30.0);
        d.follow();
        assert_eq!((d.hatch_notes(), d.hatch_waits(4)), (vec![HatchNote::Closed { hatch: 4 }], false));
        assert!(near(size(&d, 4), 1350.0), "{}", size(&d, 4));
        assert_eq!(d.entities[4].bounds().min, p(0.0, 0.0));
        // one of the four deleted: the area is no more, and the hatch is tied to nothing
        d.remove_all(&[0]);
        d.follow();
        assert_eq!((d.boundary_of(3), d.hatch_notes()), (None, vec![HatchNote::Loose { hatch: 3, gone: 1 }]));
    }

    #[test]
    fn a_hatch_between_outlines_that_overlap_follows_while_they_do() {
        let mut d = Drawing::of(vec![rect(0.0, 0.0, 30.0, 20.0), rect(20.0, 10.0, 50.0, 40.0)]);
        // the part of the first that the second does not cover, and the part both do
        hatched(&mut d, p(5.0, 5.0), RULED);
        hatched(&mut d, p(25.0, 15.0), Fill::Solid);
        assert!(near(size(&d, 2), 500.0) && near(size(&d, 3), 100.0));
        // the second moved 5 to the left: 15 by 10 is covered now
        d.entities[1] = rect(15.0, 10.0, 45.0, 40.0);
        d.follow();
        assert!(near(size(&d, 2), 450.0) && near(size(&d, 3), 150.0), "{} {}", size(&d, 2), size(&d, 3));
        assert!(d.hatch_notes().is_empty());
        // moved clear of the first: there is no part both cover, and no part of the first
        // that the second bounds. Both hatches are left as they were, to wait
        d.entities[1] = rect(100.0, 10.0, 130.0, 40.0);
        d.follow();
        assert!(near(size(&d, 2), 450.0) && near(size(&d, 3), 150.0));
        assert_eq!(d.hatch_notes(), [HatchNote::Open { hatch: 2 }, HatchNote::Open { hatch: 3 }]);
        // and moved back over it, they are the two parts again
        d.entities[1] = rect(10.0, 10.0, 40.0, 40.0);
        d.follow();
        assert!(near(size(&d, 2), 400.0) && near(size(&d, 3), 200.0), "{} {}", size(&d, 2), size(&d, 3));
        assert_eq!(d.hatch_notes(), [HatchNote::Closed { hatch: 2 }, HatchNote::Closed { hatch: 3 }]);
    }

    #[test]
    fn a_boundary_made_over_into_other_objects_keeps_its_hatch() {
        let mut d = hatched_plate(RULED);
        let was = d.entities[2].clone();
        d.follow();
        // the rectangle exploded: its four sides are new objects, and it is gone
        let sides = d.entities[0].sides();
        d.remove_all(&[0]);
        for side in sides {
            d.add(side);
        }
        d.follow();
        assert_eq!(d.entities[1], was);
        assert_eq!((d.boundary_of(1), d.hatch_notes()), (Some(vec![0, 2, 3, 4, 5]), vec![]));
        // a side of it cut in two: the piece that is new is part of the boundary from now on
        d.entities[2] = Entity::Line { a: p(0.0, 0.0), b: p(25.0, 0.0) };
        d.add(Entity::Line { a: p(25.0, 0.0), b: p(60.0, 0.0) });
        d.follow();
        assert_eq!((d.boundary_of(1), d.hatch_notes()), (Some(vec![0, 2, 3, 4, 5, 6]), vec![]));
        assert!(near(size(&d, 1), 2400.0 - PI * 25.0));
        // and a corner of it rounded: two sides cut back and an arc between them
        d.entities[6] = Entity::Line { a: p(25.0, 0.0), b: p(50.0, 0.0) };
        d.entities[3] = Entity::Line { a: p(60.0, 10.0), b: p(60.0, 40.0) };
        d.add(Entity::arc(p(50.0, 10.0), 10.0, 270.0, 0.0));
        d.follow();
        assert_eq!((d.boundary_of(1), d.hatch_notes()), (Some(vec![0, 2, 3, 4, 5, 6, 7]), vec![]));
        assert!(near(size(&d, 1), 2400.0 - PI * 25.0 - (100.0 - PI * 25.0)), "{}", size(&d, 1));
    }

    #[test]
    fn a_copy_of_a_hatch_is_tied_to_the_copies_of_its_boundary() {
        use crate::select::moved;
        let mut d = hatched_plate(RULED);
        // all three copied 100 to the right, then the hatch alone 100 up
        for place in 0..3 {
            d.add(moved(&d.entities[place].clone(), p(0.0, 0.0), p(100.0, 0.0)));
        }
        d.tie_copies(&[0, 1, 2], 3);
        d.add(moved(&d.entities[2].clone(), p(0.0, 0.0), p(0.0, 100.0)));
        d.tie_copies(&[2], 6);
        d.follow();
        assert_eq!((d.boundary_of(2), d.boundary_of(5), d.boundary_of(6)), (Some(vec![0, 1]), Some(vec![3, 4]), None));
        assert!(d.hatch_notes().is_empty());
        // the copy of the hole made larger: the copy of the hatch follows, the original does not
        d.entities[4] = Entity::Circle { center: p(140.0, 20.0), radius: 10.0 };
        d.follow();
        assert!(near(size(&d, 5), 2400.0 - PI * 100.0) && near(size(&d, 2), 2400.0 - PI * 25.0) && near(size(&d, 6), 2400.0 - PI * 25.0));
    }

    #[test]
    fn a_hatch_is_pointed_at_on_its_lines_or_in_its_fill_and_after_what_bounds_it() {
        let mut d = hatched_plate(Fill::Lines { angle: 0.0, spacing: 10.0 });
        // level lines at 0, 10, 20 and 30; the one at 20 stops at the hole
        assert_eq!(d.entities[2].strokes().map(|lines| lines.len()), Some(5));
        assert_eq!(d.entities[2].distance_to(p(20.0, 13.0)), 3.0);
        assert_eq!(d.pick(p(20.0, 11.0), 2.0), Some(2));
        assert_eq!(d.pick(p(20.0, 15.0), 2.0), None);
        // on the edge of the plate a line of the hatch is as near, and the plate is meant
        assert_eq!(d.pick(p(20.0, 0.5), 2.0), Some(0));
        // a solid one is pointed at anywhere in it, but not in its hole
        let mut d2 = hatched_plate(Fill::Solid);
        assert_eq!(d2.entities[2].strokes(), Some(vec![]));
        assert_eq!(d2.pick(p(20.0, 15.0), 2.0), Some(2));
        assert_eq!(d2.pick(p(40.0, 20.0), 2.0), None);
        // just inside the hole the fill is within reach, and the hole is meant
        assert_eq!(d2.pick(p(40.0, 24.5), 2.0), Some(1));
        assert_eq!(d2.pick_to_measure(p(40.0, 25.5), 2.0), Some(1));
        assert!(d.follow().is_empty() && d2.follow().is_empty());
    }

    fn leader(points: &[(f64, f64)], text: &str) -> Entity {
        Entity::Leader { points: points.iter().map(|&(x, y)| p(x, y)).collect(), text: text.to_string(), style: Style::STANDARD }
    }

    /// A plate 60 by 40 (0) with a hole of radius 5 at 40,20 (1) and a
    /// leader from the top of the hole (2), tied to the hole.
    fn led_plate() -> Drawing {
        let mut d = Drawing::of(vec![rect(0.0, 0.0, 60.0, 40.0), Entity::Circle { center: p(40.0, 20.0), radius: 5.0 }]);
        d.add(leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE"));
        assert!(d.tie_leader(2, 1));
        d
    }

    #[test]
    fn a_leader_is_its_strokes_and_is_tied_to_the_shape_its_arrow_is_on() {
        let mut d = led_plate();
        let it = d.entities[2].clone();
        assert!(it.is_leader() && it.annotates() && !it.is_dimension() && !it.is_text() && !it.comes_round());
        // two stretches of line, three strokes of arrowhead, and the note
        let strokes = it.strokes().unwrap();
        assert_eq!(strokes[..2], [(p(40.0, 25.0), p(50.0, 35.0)), (p(50.0, 35.0), p(56.0, 35.0))]);
        assert!(strokes.len() > 5);
        assert_eq!((it.reads(), it.measures(), it.area(), it.style()), (None, None, None, Some(Style::STANDARD)));
        assert!((it.length() - (200f64.sqrt() + 6.0)).abs() < 1e-12);
        // pointed at on its line and on its note, and bounded by both
        assert_eq!(it.distance_to(p(53.0, 36.0)), 1.0);
        assert_eq!(it.distance_to(p(60.0, 35.0)), 0.0);
        let b = it.bounds();
        assert_eq!((b.min, b.max.y), (p(40.0, 25.0), 36.75));
        assert_eq!(d.pick(p(53.0, 35.5), 2.0), Some(2));
        assert_eq!(d.pick_text(p(60.0, 35.0), 2.0), Some(2));
        // it has no point for a dimension to hold on to, and is no outline for a hatch
        assert!(it.named(On::End { far: false }).is_empty() && it.curves().is_empty());
        assert_eq!(d.outlines().len(), 2);
        // tied to the hole; a leader is tied to nothing that has no outline, and nothing else is tied
        assert_eq!((d.leader_on(2), d.leader_on(1)), (Some(1), None));
        assert!(!d.tie_leader(2, 2) && !d.tie_leader(1, 0) && !d.tie_leader(2, 7));
        assert_eq!(d.leader_on(2), Some(1));
        assert!(d.follow().is_empty() && d.leader_notes().is_empty());
        assert_eq!(d.entities[2], it);
    }

    #[test]
    fn a_leader_goes_where_its_place_on_the_shape_goes() {
        let mut d = led_plate();
        // the hole moved: all of the leader by as much
        d.entities[1] = Entity::Circle { center: p(30.0, 22.0), radius: 5.0 };
        d.follow();
        assert_eq!(d.entities[2], leader(&[(30.0, 27.0), (40.0, 37.0), (46.0, 37.0)], "HOLE"));
        // the hole made larger: by as much as the arrow point went
        d.entities[1] = Entity::Circle { center: p(30.0, 22.0), radius: 8.0 };
        d.follow();
        assert_eq!(d.entities[2], leader(&[(30.0, 30.0), (40.0, 40.0), (46.0, 40.0)], "HOLE"));
        // the plate changed, which it is not on: it stays
        d.entities[0] = rect(0.0, 0.0, 90.0, 40.0);
        d.follow();
        assert_eq!(d.entities[2], leader(&[(30.0, 30.0), (40.0, 40.0), (46.0, 40.0)], "HOLE"));
        // moved with the hole it has gone where the hole has
        d.entities[1] = Entity::Circle { center: p(35.0, 22.0), radius: 8.0 };
        d.entities[2] = leader(&[(35.0, 30.0), (45.0, 40.0), (51.0, 40.0)], "HOLE");
        d.follow();
        assert_eq!(d.entities[2], leader(&[(35.0, 30.0), (45.0, 40.0), (51.0, 40.0)], "HOLE"));
        assert!(d.leader_notes().is_empty());
        // moved alone its arrow is put back on the hole, and that is told once
        d.entities[2] = leader(&[(38.0, 31.0), (48.0, 41.0), (54.0, 41.0)], "HOLE");
        d.follow();
        assert_eq!(d.entities[2], leader(&[(35.0, 30.0), (48.0, 41.0), (54.0, 41.0)], "HOLE"));
        assert_eq!(d.leader_notes(), [LeaderNote::Stays { leader: 2, at: p(35.0, 30.0) }]);
        d.follow();
        assert!(d.leader_notes().is_empty());
        // only its arrow point taken along with the hole, as a stretch does: the rest goes too
        d.entities[1] = Entity::Circle { center: p(35.0, 12.0), radius: 8.0 };
        d.entities[2] = leader(&[(35.0, 20.0), (48.0, 41.0), (54.0, 41.0)], "HOLE");
        d.follow();
        assert_eq!(d.entities[2], leader(&[(35.0, 20.0), (48.0, 31.0), (54.0, 31.0)], "HOLE"));
        assert!(d.leader_notes().is_empty());
        // a change of its note or its style leaves it tied where it is
        d.entities[2] = leader(&[(35.0, 20.0), (48.0, 31.0), (54.0, 31.0)], "HOLE 16");
        d.follow();
        assert_eq!((d.leader_on(2), d.leader_notes()), (Some(1), vec![]));
    }

    #[test]
    fn a_leader_whose_shape_is_gone_goes_to_another_that_has_its_arrow_point_or_comes_loose() {
        // the plate made over into four lines: the one with the point takes over
        let mut d = Drawing::of(vec![rect(0.0, 0.0, 60.0, 40.0)]);
        d.add(leader(&[(20.0, 40.0), (25.0, 50.0)], "TOP"));
        assert!(d.tie_leader(1, 0));
        d.follow();
        let sides = d.entities[0].sides();
        d.remove_all(&[0]);
        for side in sides {
            d.add(side);
        }
        d.follow();
        assert_eq!(d.entities[0], leader(&[(20.0, 40.0), (25.0, 50.0)], "TOP"));
        assert_eq!(d.leader_on(0), Some(3));
        assert!(d.leader_notes().is_empty());
        // that line moved: the leader goes with it
        d.entities[3] = Entity::Line { a: p(60.0, 45.0), b: p(0.0, 45.0) };
        d.follow();
        assert_eq!(d.entities[0], leader(&[(20.0, 45.0), (25.0, 55.0)], "TOP"));
        // and deleted, with nothing else on the spot: the leader is as it was drawn, tied to nothing
        d.remove_all(&[3]);
        d.follow();
        assert_eq!(d.entities[0], leader(&[(20.0, 45.0), (25.0, 55.0)], "TOP"));
        assert_eq!((d.leader_on(0), d.leader_notes()), (None, vec![LeaderNote::Loose { leader: 0, kind: "line" }]));
        d.follow();
        assert!(d.leader_notes().is_empty());
    }

    #[test]
    fn a_copy_of_a_leader_is_tied_to_the_copy_of_its_shape() {
        let mut d = led_plate();
        let by = |entity: &Entity| crate::select::moved(entity, p(0.0, 0.0), p(100.0, 0.0));
        // the hole and the leader copied, then the leader alone
        let copies = [by(&d.entities[1]), by(&d.entities[2])];
        for copy in copies {
            d.add(copy);
        }
        d.tie_copies(&[1, 2], 3);
        let alone = by(&d.entities[2]);
        d.add(alone);
        d.tie_copies(&[2], 5);
        d.follow();
        assert_eq!((d.leader_on(2), d.leader_on(4), d.leader_on(5)), (Some(1), Some(3), None));
        assert!(d.leader_notes().is_empty());
        // the copy of the hole moved: its leader follows, the others do not
        d.entities[3] = Entity::Circle { center: p(140.0, 10.0), radius: 5.0 };
        d.follow();
        assert_eq!(d.entities[4], leader(&[(140.0, 15.0), (150.0, 25.0), (156.0, 25.0)], "HOLE"));
        assert_eq!(d.entities[5], leader(&[(140.0, 25.0), (150.0, 35.0), (156.0, 35.0)], "HOLE"));
        assert_eq!(d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE"));
    }

    /// A line on layer `0`, a red circle on `B` and a dimension in the
    /// style `ISO` on `C`, with the layer `A` before them all.
    fn for_blocks() -> Drawing {
        let mut d = on_layers(&["A", "B", "C"]);
        d.entities.clear();
        d.in_step();
        d.add_on(Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) }, 0);
        d.add_on(Entity::Circle { center: p(50.0, 30.0), radius: 8.0 }, 2);
        d.set_own(1, Own { color: Some(0xff5050), ..Own::default() });
        let iso = d.add_style("ISO");
        d.add_on(Entity::Dimension { a: p(0.0, 0.0), b: p(100.0, 0.0), at: p(50.0, -20.0), kind: Measure::Level, style: d.dim_styles[iso].style }, 3);
        d
    }

    #[test]
    fn a_block_is_a_copy_of_its_objects_as_they_stand() {
        let mut d = for_blocks();
        let was = d.entities.clone();
        // out of order and named twice, the objects are parts once each, in the order drawn
        assert_eq!(d.add_block("Plate", p(50.0, 30.0), &[2, 0, 1, 2]), Some(0));
        assert_eq!(d.add_block("HOLE", p(0.1 + 0.2, -0.0), &[1]), Some(1));
        // nothing is made of nothing, or of places the drawing has not got
        assert_eq!((d.add_block("NONE", p(0.0, 0.0), &[]), d.add_block("NONE", p(0.0, 0.0), &[3, 9])), (None, None));
        assert_eq!(d.blocks().len(), 2);
        let plate = &d.blocks()[0];
        assert_eq!((plate.name.as_str(), plate.base), ("Plate", p(50.0, 30.0)));
        let red = Own { color: Some(0xff5050), ..Own::default() };
        assert_eq!(
            plate.parts,
            [
                Part { entity: was[0].clone(), layer: 0, own: Own::default() },
                Part { entity: was[1].clone(), layer: 2, own: red },
                Part { entity: was[2].clone(), layer: 3, own: Own::default() },
            ]
        );
        // the base point is kept as it was given, to the sign of a zero
        let hole = &d.blocks()[1];
        assert_eq!((hole.base.x, hole.base.y.to_bits()), (0.30000000000000004, (-0.0f64).to_bits()));
        assert_eq!(hole.parts, [Part { entity: was[1].clone(), layer: 2, own: red }]);
        // found by name whatever the case of its letters
        assert_eq!((d.find_block("plate"), d.find_block("HOLE"), d.find_block("PLAT")), (Some(0), Some(1), None));
        // the objects are as they were, and none of the parts is one of them
        assert_eq!((d.entities.len(), &d.entities), (3, &was));
        assert!(d.in_step_now());
        // what becomes of the objects afterwards is nothing to the blocks
        let made = d.blocks().to_vec();
        d.entities[1] = Entity::Circle { center: p(0.0, 0.0), radius: 1.0 };
        d.put_on(1, 0);
        d.set_own(1, Own::default());
        d.remove_all(&[0, 2]);
        assert_eq!(d.blocks(), made);
        assert_eq!(d.count_on(2), 0, "a part is not counted as an object of its layer");
    }

    #[test]
    fn a_layer_or_a_style_with_a_part_of_a_block_stays_and_the_parts_stay_on_theirs() {
        let mut d = for_blocks();
        d.add_block("PLATE", p(0.0, 0.0), &[0, 1, 2]);
        d.add_block("HOLE", p(0.0, 0.0), &[1]);
        d.remove_all(&[0, 1, 2]);
        assert_eq!((d.blocks_on(0), d.blocks_on(1), d.blocks_on(2), d.blocks_on(3)), (vec![(0, 1)], vec![], vec![(0, 1), (1, 1)], vec![(0, 1)]));
        assert_eq!((d.blocks_in_style(0), d.blocks_in_style(1), d.blocks_in_style(7)), (vec![], vec![(0, 1)], vec![]));
        // nothing in the drawing is on B or C or drawn in ISO, and they stay for the blocks
        assert!(!d.remove_layer(2) && !d.remove_layer(3) && !d.remove_style(1));
        assert_eq!((names(&d).len(), d.layers.len(), d.dim_styles().len()), (0, 4, 2));
        // A goes, and the parts are on the layers they were on, which have moved up one
        let layers = |d: &Drawing| -> Vec<Vec<String>> { d.blocks().iter().map(|block| block.parts.iter().map(|part| d.layers[part.layer].name.clone()).collect()).collect() };
        let before = layers(&d);
        assert_eq!(before, [vec!["0", "B", "C"], vec!["B"]]);
        let kept = d.filing();
        assert!(d.remove_layer(1));
        assert_eq!(layers(&d), before);
        assert_eq!(d.blocks()[0].parts.iter().map(|part| part.layer).collect::<Vec<_>>(), [0, 1, 2]);
        // a style changed is given to the dimension in the block as to one in the drawing
        let wider = Style { arrow: 6.0, ..d.dim_styles()[1].style };
        assert_eq!(d.set_style(1, wider), 0, "no dimension of the drawing is in it");
        assert_eq!(d.blocks()[0].parts[2].entity.style(), Some(wider));
        d.set_style(0, Style { arrow: 9.0, ..Style::STANDARD });
        assert_eq!(d.blocks()[0].parts[2].entity.style(), Some(wider), "it is not in Standard");
        // the filing has the layer and the style of every part, and puts them back
        assert!(d.filing() != kept);
        assert!(d.refile(kept.clone()));
        assert!(d.filing() == kept);
        assert_eq!((layers(&d), d.layers.len()), (before, 4));
        assert_eq!(d.blocks()[0].parts.iter().map(|part| part.layer).collect::<Vec<_>>(), [0, 2, 3]);
        assert_eq!(d.blocks()[0].parts[2].entity.style().map(|style| style.arrow), Some(3.0));
        // it is the filing of these blocks: with one more it is not put back
        d.add(Entity::Circle { center: Point::ORIGIN, radius: 9.0 });
        let with_object = d.filing();
        d.add_block("MORE", p(0.0, 0.0), &[0]);
        d.ltscale = 2.0;
        assert!(!d.refile(with_object));
        assert_eq!(d.ltscale, 2.0, "nothing done");
    }

    #[test]
    fn an_inserted_block_is_its_parts_as_far_from_its_point_as_from_the_base_point() {
        let mut d = Drawing::default();
        d.layers.push(Layer::new("HOLES"));
        d.add(Entity::straight(vec![p(0.0, 0.0), p(60.0, 0.0), p(60.0, 40.0), p(0.0, 40.0)], true));
        // a hole that sticks out of the plate on the right
        d.add_on(Entity::Circle { center: p(70.0, 20.0), radius: 15.0 }, 1);
        assert_eq!(d.add_block("PLATE", p(10.0, 10.0), &[0, 1]), Some(0));
        // no such block, no object
        assert!(!d.insert(1, p(0.0, 0.0), 0.0) && d.entities.len() == 2);
        assert!(d.insert(0, p(110.0, 60.0), 0.0) && d.entities.len() == 3);
        assert_eq!((d.inserts_of(0), d.inserts_of(1), d.count_on(0), d.layer_of(2), d.own(2)), (1, 0, 2, 0, Own::default()));
        let insert = d.entities[2].clone();
        assert!(insert.is_insert() && insert.annotates() && !insert.comes_round() && insert.area().is_none());
        assert_eq!(crate::select::kind(&insert), "insert");
        // the parts are 100,50 from where they were drawn, on their layers
        let placed = insert.placed();
        assert_eq!(placed[0], Part { entity: Entity::straight(vec![p(100.0, 50.0), p(160.0, 50.0), p(160.0, 90.0), p(100.0, 90.0)], true), layer: 0, own: Own::default() });
        assert_eq!(placed[1], Part { entity: Entity::Circle { center: p(170.0, 70.0), radius: 15.0 }, layer: 1, own: Own::default() });
        // it reaches as far as they do, is as near as the nearest of them, and as long as all
        assert_eq!(insert.bounds(), Bounds::of(p(100.0, 50.0), p(185.0, 90.0)));
        assert_eq!((insert.distance_to(p(130.0, 48.0)), insert.distance_to(p(170.0, 70.0)), insert.distance_to(p(190.0, 70.0))), (2.0, 10.0, 5.0));
        assert_eq!(insert.length(), 200.0 + std::f64::consts::TAU * 15.0);
        assert_eq!(d.bounds(), Some(Bounds::of(p(0.0, 0.0), p(185.0, 90.0))));
        // all of it is on the screen, and a snap has the plate, the hole and each of them again
        assert!(matches!(d.shown(2), Some(Cow::Borrowed(_))));
        assert_eq!(d.shapes().iter().map(|shape| shape.bounds().min).collect::<Vec<_>>(), [p(0.0, 0.0), p(55.0, 5.0), p(100.0, 50.0), p(155.0, 55.0)]);
        // a snap finds the middle of a side of the inserted plate, and where its hole crosses it
        use crate::snap::{Mode, nearest_of};
        assert_eq!(nearest_of(&d, Mode::Mid, p(131.0, 51.0), None), Some(p(130.0, 50.0)));
        let crossing = nearest_of(&d, Mode::Intersection, p(161.0, 82.0), None).unwrap();
        assert!(crossing.x == 160.0 && (crossing.y - (70.0 + 125f64.sqrt())).abs() < 1e-12, "{crossing:?}");
        // with the layer of the hole off, what is seen of the insert is its plate
        d.layers[1].on = false;
        assert_eq!(nearest_of(&d, Mode::Intersection, p(161.0, 82.0), None), Some(p(160.0, 90.0)));
        let seen = d.shown(2).unwrap().into_owned();
        assert_eq!(seen.placed(), placed[..1]);
        assert_eq!((seen.bounds(), d.shapes().len(), d.pick(p(185.0, 70.0), 1.0), d.pick(p(160.0, 70.0), 1.0)), (Bounds::of(p(100.0, 50.0), p(160.0, 90.0)), 2, None, Some(2)));
        // off is still in the box round everything; frozen is not
        assert_eq!(d.bounds().map(|all| all.max), Some(p(185.0, 90.0)));
        d.layers[1].frozen = true;
        assert_eq!(d.bounds().map(|all| all.max), Some(p(160.0, 90.0)));
        // with the layer the insert is on off, nothing of it is seen
        d.layers[1] = Layer::new("HOLES");
        d.layers.push(Layer::new("PARTS"));
        d.put_on(2, 2);
        d.layers[2].on = false;
        assert!(d.shown(2).is_none() && d.shapes().len() == 2 && d.pick(p(160.0, 70.0), 1.0).is_none());
        // and one whose every part is hidden is not seen either, though its own layer is
        d.layers[2].on = true;
        d.layers[1].on = false;
        d.remove_all(&[0]);
        d.layers[0].on = false;
        assert!(d.seen(1) && d.shown(1).is_none());
    }

    #[test]
    fn a_turned_insert_is_its_parts_turned_about_its_point_by_the_angle_it_was_given() {
        let mut d = Drawing::default();
        d.layers.push(Layer::new("HOLES"));
        d.add(Entity::straight(vec![p(0.0, 0.0), p(60.0, 0.0), p(60.0, 40.0), p(0.0, 40.0)], true));
        d.add_on(Entity::Circle { center: p(70.0, 20.0), radius: 15.0 }, 1);
        assert_eq!(d.add_block("PLATE", p(10.0, 10.0), &[0, 1]), Some(0));
        // the angle is kept as the number given, and any number of whole turns as none
        for (given, kept) in [(90.0, 90.0), (-90.0, -90.0), (450.0, 450.0), (0.1 + 0.2, 0.1 + 0.2), (360.0, 0.0), (-720.0, 0.0), (-0.0, 0.0), (0.0, 0.0)] {
            assert!(d.insert(0, p(110.0, 60.0), given));
            assert!(matches!(d.entities.last(), Some(Entity::Insert { angle, .. }) if angle.to_bits() == f64::to_bits(kept)), "{given}");
        }
        // a quarter turn: what was 50 to the right of the base point is 50 above the point
        let quarter = d.entities[2].clone();
        let placed = quarter.placed();
        assert_eq!(placed[0], Part { entity: Entity::straight(vec![p(120.0, 50.0), p(120.0, 110.0), p(80.0, 110.0), p(80.0, 50.0)], true), layer: 0, own: Own::default() });
        assert_eq!(placed[1], Part { entity: Entity::Circle { center: p(100.0, 120.0), radius: 15.0 }, layer: 1, own: Own::default() });
        // and the other way round, and by a whole turn more, they are where rotate puts them
        let unturned: Vec<Entity> = d.entities[9].placed().into_iter().map(|part| part.entity).collect();
        for (index, angle) in [(2, 90.0), (3, -90.0), (4, 450.0), (5, 0.1 + 0.2)] {
            let parts: Vec<Entity> = d.entities[index].placed().into_iter().map(|part| part.entity).collect();
            assert_eq!(parts, crate::array::turned(&unturned, p(110.0, 60.0), angle), "{angle}");
        }
        assert_eq!(d.entities[2].placed(), d.entities[4].placed());
        // it reaches, is pointed at and is snapped to where it is turned to
        assert_eq!(quarter.bounds(), Bounds::of(p(80.0, 50.0), p(120.0, 135.0)));
        assert_eq!((quarter.distance_to(p(122.0, 80.0)), quarter.distance_to(p(100.0, 120.0)), quarter.length()), (2.0, 10.0, 200.0 + std::f64::consts::TAU * 15.0));
        use crate::snap::{Mode, nearest_of};
        d.remove_all(&[3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(nearest_of(&d, Mode::Center, p(101.0, 121.0), None), Some(p(100.0, 120.0)));
        assert_eq!(nearest_of(&d, Mode::Mid, p(121.0, 81.0), None), Some(p(120.0, 80.0)));
        assert_eq!((d.pick(p(100.0, 135.0), 1.0), d.pick(p(185.0, 70.0), 1.0)), (Some(2), None));
        // with the layer of the hole off, what is seen of it is its plate, turned as it is
        d.layers[1].on = false;
        let seen = d.shown(2).unwrap().into_owned();
        assert_eq!(seen.placed(), placed[..1]);
        assert_eq!((seen.bounds(), d.pick(p(100.0, 135.0), 1.0), d.pick(p(120.0, 80.0), 1.0)), (Bounds::of(p(80.0, 50.0), p(120.0, 110.0)), None, Some(2)));
    }
}

