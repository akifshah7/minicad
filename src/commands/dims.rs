//! The dimension commands, `stretch`, `rotate` and `scale`, and what keeps
//! dimensions attached.
//!
//! `dim` (`dli`, `dimlinear`; `dal`, `dimaligned` for one that starts out
//! aligned) asks for two points, or after Enter for a line, an arc or a
//! side of a polyline to take them from, and then for the place of the
//! dimension line. Above or below the two points it measures across,
//! beside them up; `h`, `v` and `a` say which instead.
//!
//! Each of the two points is attached to the end, the corner or the centre
//! of the object it is on, to the last bit, and is free if it is on none.
//! `Commands::attach` runs after every word and every click and brings the
//! dimensions up to date (`Drawing::follow`), whatever was done.
//!
//! `dimradius` (`dra`) and `dimdiameter` (`ddi`) ask for a circle, an arc
//! or an arc side of a polyline, which is pointed at, and for the place of
//! the text. The dimension is attached to that circle or arc as a whole and
//! reads its radius, whatever becomes of it.
//!
//! `dimangular` (`dan`) asks for two lines or straight sides, or after
//! Enter for a corner and a point on each side, and then for the place of
//! the arc, which says which of the four angles between the lines is
//! measured. Its four points are attached as those of `dim` are.
//!
//! `stretch` (`str`) asks for the two corners of a box, a base point and a
//! second point, and moves the ends, corners and centres that are in the
//! box by the way from the one point to the other. `rotate` (`ro`) turns
//! the selection about a base point by an angle, and `scale` (`sc`) makes
//! it so many times the size about one.

use super::{Active, Commands, objects};
use crate::dimension::{self, Measure};
use crate::array;
use crate::drawing::{Curve, Drawing, Entity, On, Tie};
use crate::geom::{Bounds, Point, fmt_exact, fmt_num, fmt_point, fmt_point_exact};
#[cfg(test)]
use super::GIVEN_ALREADY;
use crate::listing::attached;
use crate::select;

impl Commands {
    /// Brings the dimensions up to date with what they are attached to,
    /// and the hatches with what they are tied to, after anything that
    /// may have changed the drawing, and says which points of dimensions
    /// have come loose and which hatches could not follow.
    pub(super) fn attach(&mut self, drawing: &mut Drawing) {
        let loosed = drawing.follow();
        self.hatches_say(drawing);
        self.leaders_say(drawing);
        let mut rest = &loosed[..];
        while let Some(first) = rest.first() {
            // All that one dimension has lost is said at once.
            let (dim, count) = (first.dim, rest.iter().take_while(|loose| loose.dim == first.dim).count());
            let (of, after) = rest.split_at(count);
            rest = after;
            let free = drawing.ties(dim).iter().all(Option::is_none);
            self.info(match &drawing.entities[dim] {
                Entity::Radial { .. } => format!(
                    "Dimension {} is no longer attached to anything: the circle or arc it measured is gone. It stays where it is and reads {} still.",
                    dim + 1,
                    drawing.entities[dim].reads().unwrap_or_default()
                ),
                Entity::Angular { legs, back, .. } if free => format!(
                    "Dimension {} is no longer attached to anything: what its two lines were on is gone. It stays where it is and reads {} still.",
                    dim + 1,
                    drawing.entities[dim].reads().unwrap_or_default()
                ),
                Entity::Angular { .. } => {
                    // The corner of an angle given by three points is a point of both its lines.
                    let mut points: Vec<Point> = Vec::new();
                    for loose in of {
                        if !points.contains(&loose.at) {
                            points.push(loose.at);
                        }
                    }
                    let places: Vec<String> = points.iter().map(|p| fmt_point_exact(*p)).collect();
                    if let [place] = &places[..] {
                        format!("Dimension {} is no longer attached at its point {place}: what that was on is gone. The point stays where it is.", dim + 1)
                    } else {
                        format!(
                            "Dimension {} is no longer attached at its points {}: what those were on is gone. The points stay where they are.",
                            dim + 1,
                            places.join(" and ")
                        )
                    }
                }
                _ => match of {
                    [one, other] => format!(
                        "Dimension {} is no longer attached to anything: what its two points, {} and {}, were on is gone. It stays where it is.",
                        dim + 1,
                        fmt_point_exact(one.at),
                        fmt_point_exact(other.at)
                    ),
                    _ => format!(
                        "Dimension {} is no longer attached at its {} point, {}: what that was on is gone. The point stays where it is.",
                        dim + 1,
                        if first.which == 1 { "second" } else { "first" },
                        fmt_point_exact(first.at)
                    ),
                },
            });
        }
    }

    /// The object at place `index` is a dimension, a text, a hatch, a
    /// leader or an inserted block, which `verb` cannot be done to: says so. False if it is none of
    /// them, and nothing is said.
    pub(super) fn only_measures(&mut self, index: usize, verb: &str, drawing: &Drawing) -> bool {
        let Some(entity) = drawing.entities.get(index).filter(|entity| entity.annotates()) else {
            return false;
        };
        self.error(if entity.is_insert() {
            format!(
                "Object {} is an inserted block and cannot be {verb}: it is its block, whole, put at a point. \
                 It can be moved, copied and deleted, and explode makes objects of its parts. Nothing changed.",
                index + 1
            )
        } else if entity.is_leader() {
            format!(
                "Object {} is a leader and cannot be {verb}: it is a line drawn from its arrow to its note, and follows the shape the arrow is on. \
                 It can be moved, copied, rotated and scaled, and textedit changes its note. Nothing changed.",
                index + 1
            )
        } else if entity.is_hatch() {
            format!(
                "Object {} is a hatch and cannot be {verb}: it fills the area inside its boundary and follows that. \
                 Change the boundary, or delete the hatch and hatch again. Nothing changed.",
                index + 1
            )
        } else if entity.is_text() {
            format!(
                "Object {} is a text and cannot be {verb}: it is written, not an outline. \
                 It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed.",
                index + 1
            )
        } else {
            format!("Object {} is a dimension and cannot be {verb}: it measures other objects and follows them. Nothing changed.", index + 1)
        });
        true
    }

    /// `dim` pointed at the object at place `index`, with `p`: the two
    /// points to measure between are its ends, or the ends of the side of
    /// a polyline nearest `p`, and the dimension is attached to them.
    pub(super) fn dim_pick(&mut self, index: usize, p: Point, drawing: &mut Drawing) -> bool {
        let Active::Dim { how, .. } = self.active else { return false };
        let Some(entity) = drawing.entities.get(index) else { return false };
        let what = format!("Object {} ({})", index + 1, select::kind(entity));
        let (near, far) = (On::End { far: false }, On::End { far: true });
        let (a, b, on) = match entity {
            Entity::Line { a, b } => (*a, *b, [near, far]),
            Entity::Arc { from, to, .. } => (*from, *to, [near, far]),
            Entity::Polyline { verts, .. } => {
                let sides = entity.sides();
                let nearest = (0..sides.len()).min_by(|&i, &j| sides[i].distance_to(p).total_cmp(&sides[j].distance_to(p)));
                let Some(side) = nearest else {
                    return self.refuse(format!("{what} has no side to measure."));
                };
                let (next, of) = ((side + 1) % verts.len(), verts.len());
                (verts[side].p, verts[next].p, [On::Corner { nth: side, of }, On::Corner { nth: next, of }])
            }
            Entity::Circle { .. } => {
                return self.refuse(format!(
                    "{what} has no ends to measure between; dimradius (dra) and dimdiameter (ddi) measure a circle. \
                     Point at a line, an arc or a side of a polyline."
                ));
            }
            Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } => {
                return self.refuse(format!("{what} is not measured itself. Point at a line, an arc or a side of a polyline."));
            }
            Entity::Text { .. } => {
                return self.refuse(format!("{what} is written, not an outline, and has no ends to measure between. Point at a line, an arc or a side of a polyline."));
            }
            Entity::Hatch { .. } => {
                return self.refuse(format!("{what} fills an area and has no ends to measure between. Point at a line, an arc or a side of a polyline."));
            }
            Entity::Leader { .. } => {
                return self.refuse(format!("{what} points at a shape and is not measured itself. Point at a line, an arc or a side of a polyline."));
            }
            Entity::Insert { .. } => {
                return self.refuse(format!("{what} is a block, and a dimension is not attached to a part of one. Give the two points themselves: a snap finds the ends and corners of its parts."));
            }
        };
        if a == b {
            return self.refuse(format!("{what} begins and ends on one point, {}, so there is nothing to measure.", fmt_point_exact(a)));
        }
        let ties = [drawing.tie_to(index, on[0]), drawing.tie_to(index, on[1])];
        self.info(format!("{what}: from {} to {}.", fmt_point_exact(a), fmt_point_exact(b)));
        self.active = Active::Dim { how, picking: false, first: Some(a), ends: Some((a, b, Some(ties))) };
        self.last_point = b;
        true
    }

    /// Adds the dimension between `a` and `b` with its line through `at`,
    /// attaches its two points and ends the command; or refuses a
    /// dimension that would have nothing to measure. `ties` is what the
    /// points are attached to if an object was pointed at for them;
    /// otherwise each is attached to the end, the corner or the centre it
    /// is on, and is free if it is on none.
    pub(super) fn dim_place(
        &mut self,
        a: Point,
        b: Point,
        ties: Option<[Option<Tie>; 2]>,
        how: Option<Measure>,
        at: Point,
        drawing: &mut Drawing,
    ) -> bool {
        let kind = how.unwrap_or_else(|| dimension::across_or_up(a, b, at));
        if dimension::measure(a, b, kind) == 0.0 {
            return self.refuse(match kind {
                Measure::Level => {
                    "Those two points are straight above each other, so there is nothing to measure across. \
                     Type v for an upright dimension, or a for an aligned one."
                }
                _ => {
                    "Those two points are level with each other, so there is nothing to measure up. \
                     Type h for a level dimension, or a for an aligned one."
                }
            });
        }
        let style = drawing.style_now();
        drawing.add(Entity::Dimension { a, b, at, kind, style });
        let index = drawing.entities.len() - 1;
        let ties = ties.unwrap_or_else(|| [drawing.tie_at(a), drawing.tie_at(b)]);
        drawing.set_ties(index, &ties);
        self.info(format!("Dimension, {}, reads {}: object {}.", kind.name(), dimension::text(a, b, kind, &style), index + 1));
        for line in attached(drawing, index) {
            self.info(line);
        }
        if ties.iter().any(Option::is_none) {
            self.info("  A free point is on no end, corner or center of an object, so it follows nothing.");
        }
        self.active = Active::Idle;
        true
    }

    /// `dimradius` or `dimdiameter` pointed at the object at place `index`,
    /// with `p`: the circle or the arc to measure is that object, or the
    /// arc side of a polyline nearest `p`.
    pub(super) fn round_pick(&mut self, index: usize, p: Point, drawing: &mut Drawing) -> bool {
        let Active::DimRound { across, .. } = self.active else { return false };
        let Some(entity) = drawing.entities.get(index) else { return false };
        let object = format!("bject {} ({})", index + 1, select::kind(entity));
        let wanted = "Point at a circle, an arc or an arc side of a polyline.";
        let on = match entity {
            Entity::Circle { .. } | Entity::Arc { .. } => On::Round,
            Entity::Polyline { verts, .. } => {
                let sides = entity.sides();
                let nearest = (0..sides.len()).min_by(|&i, &j| sides[i].distance_to(p).total_cmp(&sides[j].distance_to(p)));
                match nearest {
                    Some(side) if matches!(sides[side], Entity::Arc { .. }) => On::Side { nth: side, of: verts.len() },
                    Some(side) => {
                        return self.refuse(format!(
                            "The side of o{object} nearest that point, from vertex {} to vertex {}, is straight, so it has no radius. {wanted}",
                            side + 1,
                            (side + 1) % verts.len() + 1
                        ));
                    }
                    None => return self.refuse(format!("O{object} has no side to measure. {wanted}")),
                }
            }
            Entity::Line { .. } => return self.refuse(format!("O{object} is straight, so it has no radius. {wanted}")),
            Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } => {
                return self.refuse(format!("O{object} is not measured itself. {wanted}"));
            }
            Entity::Text { .. } => return self.refuse(format!("O{object} is written, not an outline, so it has no radius. {wanted}")),
            Entity::Hatch { .. } => return self.refuse(format!("O{object} fills an area and has no radius of its own. {wanted}")),
            Entity::Leader { .. } => return self.refuse(format!("O{object} points at a shape and has no radius of its own. {wanted}")),
            Entity::Insert { .. } => return self.refuse(format!("O{object} is a block, and a radius is not measured of a part of one. {wanted}")),
        };
        let Some((tie, curve)) = drawing.tie_to_curve(index, on) else { return false };
        self.info(format!("O{object}: center {}, radius {}.", fmt_point_exact(curve.center), fmt_num(curve.radius, 9)));
        self.active = Active::DimRound { across, curve: Some((tie, curve)) };
        // A place typed with @ is counted from the centre.
        self.last_point = curve.center;
        true
    }

    /// Adds the radius of `curve`, or with `across` its diameter, with the
    /// text at `at`, attaches it by `tie` and ends the command; or refuses
    /// a place that gives the text no side of the circle to be on.
    pub(super) fn round_place(&mut self, tie: Tie, curve: Curve, across: bool, at: Point, drawing: &mut Drawing) -> bool {
        if at == curve.center {
            return self.refuse("That is the center itself, which gives the text no side of the circle to be on. Give any other point.");
        }
        let style = drawing.style_now();
        drawing.add(Entity::Radial { center: curve.center, radius: curve.radius, at, across, sweep: curve.sweep, style });
        let index = drawing.entities.len() - 1;
        drawing.set_ties(index, &[Some(tie)]);
        self.info(format!(
            "Dimension, {}, reads {}: object {}.",
            if across { "diameter" } else { "radius" },
            dimension::round_text(curve.radius, across, &style),
            index + 1
        ));
        for line in attached(drawing, index) {
            self.info(line);
        }
        self.active = Active::Idle;
        true
    }

    /// The two lines `dimangular` has been given, once it has both, with
    /// what their four points are attached to if the lines were pointed at.
    pub(super) fn angle_asked(&self) -> Option<([[Point; 2]; 2], Option<[Option<Tie>; 4]>)> {
        let Active::DimAngle { lines, points, .. } = &self.active else { return None };
        match (&lines[..], &points[..]) {
            ([(first, held), (second, also)], _) => Some(([*first, *second], Some([held[0], held[1], also[0], also[1]]))),
            (_, [corner, first, second]) => Some(([[*corner, *first], [*corner, *second]], None)),
            _ => None,
        }
    }

    /// `dimangular` pointed at the object at place `index`, with `p`: one
    /// of the two lines is that line, or the straight side of a polyline
    /// nearest `p`. Refused if it is the first line again, or parallel to it.
    pub(super) fn angle_pick(&mut self, index: usize, p: Point, drawing: &mut Drawing) -> bool {
        let Active::DimAngle { lines, .. } = &self.active else { return false };
        let first = lines.first().copied();
        let Some(entity) = drawing.entities.get(index) else { return false };
        let object = format!("bject {} ({})", index + 1, select::kind(entity));
        let wanted = "Point at a line or a straight side of a polyline.";
        let (ends, on) = match entity {
            Entity::Line { a, b } => ([*a, *b], [On::End { far: false }, On::End { far: true }]),
            Entity::Polyline { verts, .. } => {
                let sides = entity.sides();
                let nearest = (0..sides.len()).min_by(|&i, &j| sides[i].distance_to(p).total_cmp(&sides[j].distance_to(p)));
                let Some(side) = nearest else {
                    return self.refuse(format!("O{object} has no side to measure. {wanted}"));
                };
                let (next, of) = ((side + 1) % verts.len(), verts.len());
                if verts[side].bulge != 0.0 {
                    return self.refuse(format!(
                        "The side of o{object} nearest that point, from vertex {} to vertex {}, is an arc, and an angle is measured between two lines. {wanted}",
                        side + 1,
                        next + 1
                    ));
                }
                ([verts[side].p, verts[next].p], [On::Corner { nth: side, of }, On::Corner { nth: next, of }])
            }
            Entity::Circle { .. } | Entity::Arc { .. } => {
                return self.refuse(format!("O{object} is not straight, and an angle is measured between two lines. {wanted}"));
            }
            Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } => {
                return self.refuse(format!("O{object} is not measured itself. {wanted}"));
            }
            Entity::Text { .. } => {
                return self.refuse(format!("O{object} is written, not an outline, and an angle is measured between two lines. {wanted}"));
            }
            Entity::Hatch { .. } => {
                return self.refuse(format!("O{object} fills an area, and an angle is measured between two lines. {wanted}"));
            }
            Entity::Leader { .. } => {
                return self.refuse(format!("O{object} points at a shape and is not measured itself. {wanted}"));
            }
            Entity::Insert { .. } => {
                return self.refuse(format!("O{object} is a block, and an angle is not measured between parts of one. {wanted}"));
            }
        };
        if ends[0] == ends[1] {
            return self.refuse(format!("O{object} begins and ends on one point, {}, so it has no direction.", fmt_point_exact(ends[0])));
        }
        let ties = [drawing.tie_to(index, on[0]), drawing.tie_to(index, on[1])];
        if let Some((line, held)) = first {
            if (line, held) == (ends, ties) {
                return self.refuse("That is the first line again. Point at the line it makes the angle with.");
            }
            if dimension::corner([line, ends]).is_none() {
                let before = held[0].and_then(|tie| drawing.place_of(tie));
                let both = match before {
                    Some(place) if place == index => format!("Those two sides of o{object}"),
                    Some(place) => format!("Objects {} ({}) and {} ({})", place + 1, select::kind(&drawing.entities[place]), index + 1, select::kind(&drawing.entities[index])),
                    None => "Those two lines".to_string(),
                };
                return self.refuse(format!(
                    "{both} are parallel: carried on they never meet, so there is no angle between them to measure. Point at another second line."
                ));
            }
        }
        self.info(format!("O{object}: from {} to {}.", fmt_point_exact(ends[0]), fmt_point_exact(ends[1])));
        if let Active::DimAngle { lines, .. } = &mut self.active {
            lines.push((ends, ties));
        }
        // A place typed with @ is counted from the corner.
        if let Some(corner) = self.angle_asked().and_then(|(legs, _)| dimension::corner(legs)) {
            self.info(format!("  They meet at {}.", fmt_point(corner)));
            self.last_point = corner;
        }
        true
    }

    /// A point given to `dimangular` after Enter: the corner of the angle,
    /// then a point on each of its sides.
    pub(super) fn angle_point(&mut self, p: Point) -> bool {
        let Active::DimAngle { points, .. } = &self.active else { return false };
        match points[..] {
            [corner, ..] if corner == p => {
                return self.refuse("That is the corner itself, which gives its side no direction; give another point.");
            }
            [corner, first] if dimension::corner([[corner, first], [corner, p]]).is_none() => {
                return self.refuse(
                    "The corner and those two points are in one straight line, so the two sides make no angle to measure. Give another point.",
                );
            }
            _ => {}
        }
        if let Active::DimAngle { points, .. } = &mut self.active {
            points.push(p);
            // A place typed with @ is counted from the corner.
            self.last_point = points[0];
        }
        true
    }

    /// Adds the angle between the two lines `legs` with its arc through
    /// `at`, the one of the four angles that `at` is in, attaches its
    /// points and ends the command; or refuses a place that is in none.
    /// `ties` is what the points are attached to if the lines were pointed
    /// at; otherwise each is attached to the end, the corner or the centre
    /// it is on, and is free if it is on none.
    pub(super) fn angle_place(&mut self, legs: [[Point; 2]; 2], ties: Option<[Option<Tie>; 4]>, at: Point, drawing: &mut Drawing) -> bool {
        let Some(back) = dimension::sector(legs, at) else {
            return self.refuse(
                "That point is on one of the two lines, or on one of them carried on, where two of the four angles meet, \
                 so it does not say which to measure. Give a point between the lines.",
            );
        };
        let style = drawing.style_now();
        drawing.add(Entity::Angular { legs, back, at, style });
        let index = drawing.entities.len() - 1;
        let ties = ties.unwrap_or_else(|| {
            let [[a, b], [c, d]] = legs;
            [a, b, c, d].map(|p| drawing.tie_at(p))
        });
        drawing.set_ties(index, &ties);
        self.info(format!("Dimension, angle, reads {}: object {}.", dimension::angle_text(legs, back, &style), index + 1));
        for line in attached(drawing, index) {
            self.info(line);
        }
        if ties.iter().any(Option::is_none) {
            self.info("  A free point is on no end, corner or center of an object, so it follows nothing.");
        }
        self.active = Active::Idle;
        true
    }

    /// Turns the selection about `base` by `degrees`, counterclockwise,
    /// and ends the command; or refuses a turn that leaves it as it is.
    pub(super) fn turn(&mut self, base: Point, degrees: f64, drawing: &mut Drawing) -> bool {
        if degrees.rem_euclid(360.0) == 0.0 {
            return self.refuse(format!("A turn of {}\u{b0} leaves everything where it is. Give another angle.", fmt_exact(degrees)));
        }
        self.tidy(drawing);
        let chosen: Vec<Entity> = self.selection.iter().map(|&i| drawing.entities[i].clone()).collect();
        for (&i, made) in self.selection.iter().zip(array::turned(&chosen, base, degrees)) {
            drawing.entities[i] = made;
        }
        self.info(format!(
            "Rotated {} by {}\u{b0} {} about {}.",
            objects(chosen.len()),
            fmt_exact(degrees.abs()),
            if degrees < 0.0 { "clockwise" } else { "counterclockwise" },
            fmt_point_exact(base)
        ));
        self.active = Active::Idle;
        true
    }

    /// Makes the selection `factor` times the size about `base`, and ends
    /// the command; or refuses a factor that is not more than nothing, or
    /// that leaves the selection the size it is.
    pub(super) fn resize(&mut self, base: Point, factor: f64, drawing: &mut Drawing) -> bool {
        if !(factor > 0.0 && factor.is_finite()) {
            return self.refuse(format!(
                "{} cannot be the scale factor: it has to be more than 0. Type a number such as 2 or 0.5.",
                fmt_exact(factor)
            ));
        }
        if factor == 1.0 {
            return self.refuse("A factor of 1 leaves everything the size it is. Give another factor.");
        }
        self.tidy(drawing);
        let chosen: Vec<Entity> = self.selection.iter().map(|&i| drawing.entities[i].clone()).collect();
        for (&i, made) in self.selection.iter().zip(array::scaled(&chosen, base, factor)) {
            drawing.entities[i] = made;
        }
        self.info(format!("Scaled {} by {} about {}.", objects(chosen.len()), fmt_exact(factor), fmt_point_exact(base)));
        self.active = Active::Idle;
        true
    }

    /// What a stretch of the box with corners `c1` and `c2` from `from` to
    /// `to` makes of each object that can be seen and is not locked: the
    /// place of each one that changes with what it becomes and whether all
    /// of it moves, then the arcs left alone for having one end in the
    /// box, and how many objects are left alone for being locked.
    pub(super) fn stretching(&self, c1: Point, c2: Point, from: Point, to: Point, drawing: &Drawing) -> (Vec<(usize, Entity, bool)>, Vec<usize>, usize) {
        let area = Bounds::of(c1, c2);
        let (mut changed, mut held, mut locked) = (Vec::new(), Vec::new(), 0);
        for (i, entity) in drawing.entities.iter().enumerate().filter(|(i, _)| drawing.seen(*i)) {
            match select::stretched(entity, area, from, to) {
                select::Stretched::Left => {}
                _ if !drawing.open(i) => locked += 1,
                select::Stretched::Held => held.push(i),
                select::Stretched::Whole(made) => changed.push((i, made, true)),
                select::Stretched::Part(made) => changed.push((i, made, false)),
            }
        }
        (changed, held, locked)
    }

    /// Moves what is in the box with corners `c1` and `c2` so that `from`
    /// comes to lie on `to`, and ends the command; or refuses a stretch
    /// that would leave a line with no length.
    pub(super) fn stretch(&mut self, c1: Point, c2: Point, from: Point, to: Point, drawing: &mut Drawing) -> bool {
        let (changed, held, locked) = self.stretching(c1, c2, from, to, drawing);
        if let Some((i, _, _)) = changed.iter().find(|(_, made, _)| matches!(made, Entity::Line { a, b } if a == b)) {
            return self.refuse(format!(
                "That would put the two ends of object {} (line) on one point and leave it no length. Nothing changed; give a different second point.",
                i + 1
            ));
        }
        let by = fmt_point(Point::new(to.x - from.x, to.y - from.y));
        let (count, whole) = (changed.len(), changed.iter().filter(|(.., whole)| *whole).count());
        for (i, made, _) in changed {
            drawing.entities[i] = made;
        }
        let mut text = format!("Stretched {} by {by}", objects(count));
        text += &match (whole, count - whole) {
            (0, _) => ".".to_string(),
            (_, 0) => ": all of each moved.".to_string(),
            (whole, _) => format!(": {whole} moved whole."),
        };
        if let [first, ..] = held[..] {
            text += &format!(
                " {} with one end in the box {} left as {}: an arc is not stretched (object {}).",
                if held.len() == 1 { "1 arc".to_string() } else { format!("{} arcs", held.len()) },
                if held.len() == 1 { "is" } else { "are" },
                if held.len() == 1 { "it is" } else { "they are" },
                first + 1
            );
        }
        if locked > 0 {
            text += &format!(" {} on locked layers {} left alone.", objects(locked), if locked == 1 { "is" } else { "are" });
        }
        self.info(text);
        self.active = Active::Idle;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dimstyle::Style;
    use crate::commands::LogKind;
    use crate::drawing::Vertex;
    use crate::view::View;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    impl Bench {
        fn new() -> Bench {
            Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) }
        }

        /// A plate 200 by 120 with its lower left corner on the origin
        /// (object 1), a hole in it (2), its width written below it (3)
        /// and its height to the right of it (4).
        fn plate() -> Bench {
            let mut b = Bench::new();
            b.run(&["rectangle 0,0 @200,120", "circle 50,60 15", "dim 0,0 200,0 100,-20", "dim 200,0 200,120 220,60"]);
            assert_eq!(b.reads(), ["200", "120"]);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
            b
        }

        fn run(&mut self, lines: &[&str]) {
            for line in lines {
                self.c.submit(line, &mut self.d, &mut self.v);
                assert!(self.d.in_step_now(), "after {line}");
            }
        }

        fn click(&mut self, x: f64, y: f64) {
            self.c.click(p(x, y), &mut self.d, &mut self.v);
        }

        /// What the last of `lines` printed, without what was typed.
        fn answer(&mut self, lines: &[&str]) -> Vec<String> {
            let (last, before) = lines.split_last().unwrap();
            self.run(before);
            let from = self.c.log.len();
            self.run(&[last]);
            self.c.log[from..].iter().filter(|l| l.kind != LogKind::Echo).map(|l| l.text.clone()).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }

        /// The two points, the place of the line and the kind of the
        /// dimension that is object `number`.
        fn dim(&self, number: usize) -> (Point, Point, Point, Measure) {
            match self.d.entities[number - 1] {
                Entity::Dimension { a, b, at, kind, .. } => (a, b, at, kind),
                ref other => panic!("object {number} is {other:?}"),
            }
        }

        /// What every dimension of the drawing reads, in the order drawn.
        fn reads(&self) -> Vec<String> {
            self.d.entities.iter().filter_map(Entity::reads).collect()
        }

        /// What the two points of the dimension that is object `number`
        /// are attached to, as `list` says it.
        fn held(&self, number: usize) -> Vec<String> {
            attached(&self.d, number - 1).iter().map(|line| line.trim().to_string()).collect()
        }

        fn corners(&self, number: usize) -> Vec<(f64, f64)> {
            match &self.d.entities[number - 1] {
                Entity::Polyline { verts, .. } => verts.iter().map(|v| (v.p.x, v.p.y)).collect(),
                other => panic!("object {number} is {other:?}"),
            }
        }
    }

    #[test]
    fn two_points_and_a_place_make_a_dimension_attached_to_what_they_are_on() {
        let mut b = Bench::new();
        let said = b.answer(&["rectangle 0,0 @200,120", "dim 0,0 200,0 100,-20"]);
        assert_eq!(
            said,
            [
                "Dimension, level, reads 200: object 2.",
                "  first point 0,0 is attached to vertex 1 of object 1 (polyline)",
                "  second point 200,0 is attached to vertex 2 of object 1 (polyline)",
            ]
        );
        assert_eq!(b.dim(2), (p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level));
        assert_eq!(b.c.prompt(), "Command:");
        // the prompts on the way
        b.run(&["dim"]);
        assert_eq!(b.c.prompt(), "dim - first point (Enter to point at a line or a side instead; a for aligned):");
        b.run(&["200,0"]);
        assert_eq!(b.c.prompt(), "dim - second point:");
        b.run(&["200,0"]);
        assert_eq!(b.errors(), [GIVEN_ALREADY]);
        b.run(&["200,120"]);
        assert_eq!(b.c.prompt(), "dim - where the dimension line goes: above or below for across, beside for up (or h, v, a):");
        // the place can be typed from the second point
        b.run(&["@20,-60"]);
        assert_eq!(b.dim(3), (p(200.0, 0.0), p(200.0, 120.0), p(220.0, 60.0), Measure::Upright));
        assert_eq!(b.reads(), ["200", "120"]);
        // it is on the current layer, and Enter starts another
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "dim - first point (Enter to point at a line or a side instead; a for aligned):");
    }

    #[test]
    fn where_the_line_is_put_says_across_or_up_unless_it_is_told() {
        let mut b = Bench::new();
        b.run(&["dim 0,0 200,120 100,-20", "dim 0,0 200,120 220,60", "dim 0,0 200,120 a 0,60", "dal 0,0 30,40 -8,6"]);
        assert_eq!(b.reads(), ["200", "120", "233.238075794", "50"]);
        assert_eq!(b.dim(3).3, Measure::Aligned);
        // told before the points, between them or after them
        b.run(&["dim v 0,0 200,120 100,-20", "dim 0,0 h 200,120 220,60", "dim 0,0 200,120", "v", "100,-20"]);
        assert_eq!(b.reads()[4..], ["120", "200", "120"]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["dal"]);
        assert_eq!(b.c.prompt(), "dim, aligned - first point (Enter to point at a line or a side instead):");
        b.run(&["0,0 3,4"]);
        assert_eq!(b.c.prompt(), "dim, aligned - where the dimension line goes (or h, v):");
        b.c.cancel();
        assert!(b.errors().is_empty(), "{:?}", b.errors());

        // two points straight above each other have nothing to measure across
        let before = b.d.entities.len();
        b.run(&["dim 0,0 0,50 h 20,20"]);
        assert_eq!(
            b.errors(),
            ["Those two points are straight above each other, so there is nothing to measure across. \
              Type v for an upright dimension, or a for an aligned one."]
        );
        assert_eq!(b.d.entities.len(), before);
        assert_eq!(b.c.prompt(), "dim, level - where the dimension line goes (or v, a for aligned):");
        b.run(&["v", "20,20"]);
        assert_eq!(b.reads().last().unwrap(), "50");
        // left to itself it measures the one way there is, wherever the line is put
        b.run(&["dim 0,0 0,50 0,80", "dim 0,0 70,0 90,0"]);
        assert_eq!(b.reads()[8..], ["50", "70"]);
        b.run(&["dim 0,0 70,0 v 90,10"]);
        assert!(b.errors()[1].starts_with("Those two points are level with each other, so there is nothing to measure up."));
    }

    #[test]
    fn after_enter_a_line_an_arc_or_a_side_is_pointed_at_and_both_its_ends_are_taken() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "rectangle 0,100 @200,120", "arc c 300,0 350,0 300,50", "circle 500,0 20"]);
        b.run(&["dim", ""]);
        assert_eq!(b.c.prompt(), "dim - click the line, the arc or the side of a polyline to measure (or type a point on it):");
        // a typed point means the nearest object, however far
        assert_eq!(b.answer(&["50,7"]), ["Object 1 (line): from 0,0 to 100,0."]);
        // and the place can be typed from its second end
        let said = b.answer(&["@0,-20"]);
        assert_eq!(said[0], "Dimension, level, reads 100: object 5.");
        assert_eq!(b.held(5), ["first point 0,0 is attached to the start of object 1 (line)", "second point 100,0 is attached to the end of object 1 (line)"]);
        // the side of a polyline nearest the point, the closing side too
        b.run(&["dim o 199,160 220,160", "dim o 3,150 -20,160"]);
        assert_eq!(b.dim(6), (p(200.0, 100.0), p(200.0, 220.0), p(220.0, 160.0), Measure::Upright));
        assert_eq!(b.dim(7).0, p(0.0, 220.0));
        assert_eq!(b.dim(7).1, p(0.0, 100.0));
        assert_eq!(
            b.held(7),
            ["first point 0,220 is attached to vertex 4 of object 2 (polyline)", "second point 0,100 is attached to vertex 1 of object 2 (polyline)"]
        );
        // an arc from end to end
        b.run(&["dim o 340,30 a 360,60"]);
        assert_eq!(b.reads()[3], "70.710678119");
        assert_eq!(b.held(8)[1], "second point 300,50 is attached to the end of object 3 (arc)");
        // a click takes the object under the mouse
        b.run(&["dim", ""]);
        b.click(60.0, 1.0);
        b.click(60.0, -30.0);
        assert_eq!(b.dim(9), (p(0.0, 0.0), p(100.0, 0.0), p(60.0, -30.0), Measure::Level));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        b.run(&["dim", ""]);
        b.click(60.0, 50.0);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing there.");
        // a circle has no ends, and a dimension is not measured
        b.run(&["500,20"]);
        assert_eq!(
            b.errors(),
            ["Object 4 (circle) has no ends to measure between; dimradius (dra) and dimdiameter (ddi) measure a circle. \
              Point at a line, an arc or a side of a polyline."]
        );
        b.run(&["50,-20"]);
        assert_eq!(b.errors()[1], "Object 5 (dimension) is not measured itself. Point at a line, an arc or a side of a polyline.");
        assert_eq!(b.c.prompt(), "dim - click the line, the arc or the side of a polyline to measure (or type a point on it):");
        assert_eq!(b.d.entities.len(), 9);
    }

    #[test]
    fn a_point_on_no_end_corner_or_center_is_free_and_says_so() {
        let mut b = Bench::new();
        b.run(&["circle 0,0 5", "line 0,0 100,0", ""]);
        let said = b.answer(&["dim 0,0 50,0 25,-20"]);
        assert_eq!(
            said,
            [
                "Dimension, level, reads 50: object 3.",
                // an end comes before a centre on the same point
                "  first point 0,0 is attached to the start of object 2 (line)",
                "  second point 50,0 is free: it is attached to nothing and stays where it is",
                "  A free point is on no end, corner or center of an object, so it follows nothing.",
            ]
        );
        // a centre, by a snap word as by the bare point
        b.run(&["circle 50,60 15", "dim cen 49,59 50,60 @0,30"]);
        assert_eq!(b.errors(), [GIVEN_ALREADY]);
        b.run(&["100,0 a 90,40"]);
        assert_eq!(
            b.held(5),
            ["first point 50,60 is attached to the center of object 4 (circle)", "second point 100,0 is attached to the end of object 2 (line)"]
        );
        // what is hidden is not meant: a point on it is free
        b.run(&["layer new HID", "layer set HID", "line 0,200 100,200", "", "layer set 0", "layer off HID", "dim 0,200 100,200 50,180"]);
        assert_eq!(b.held(7), [
            "first point 0,200 is free: it is attached to nothing and stays where it is",
            "second point 100,200 is free: it is attached to nothing and stays where it is",
        ]);
    }

    #[test]
    fn a_click_near_a_corner_takes_the_corner_and_is_attached() {
        let mut b = Bench::new();
        b.run(&["rectangle 0,0 @200,120", "dim"]);
        b.click(1.0, 1.5);
        b.click(199.0, -1.0);
        // where the line goes is the place clicked, as it is: no snap
        b.click(199.5, -20.25);
        assert_eq!(b.dim(2), (p(0.0, 0.0), p(200.0, 0.0), p(199.5, -20.25), Measure::Level));
        assert_eq!(
            b.held(2),
            ["first point 0,0 is attached to vertex 1 of object 1 (polyline)", "second point 200,0 is attached to vertex 2 of object 1 (polyline)"]
        );
    }

    #[test]
    fn moved_plate_takes_its_dimensions_with_it_and_a_moved_side_changes_them() {
        let mut b = Bench::plate();
        // the plate alone: the dimensions are not selected and still follow
        b.run(&["select 0,60", "", "move 0,0 @50,30"]);
        assert_eq!(b.corners(1), [(50.0, 30.0), (250.0, 30.0), (250.0, 150.0), (50.0, 150.0)]);
        // each dimension line stays as far from the plate as it was put
        assert_eq!(b.dim(3), (p(50.0, 30.0), p(250.0, 30.0), p(150.0, 10.0), Measure::Level));
        assert_eq!(b.dim(4), (p(250.0, 30.0), p(250.0, 150.0), p(270.0, 90.0), Measure::Upright));
        assert_eq!(b.reads(), ["200", "120"]);
        // with everything selected it is the same, and not twice as far
        b.run(&["select all", "", "move 0,0 @-50,-30"]);
        assert_eq!(b.dim(3), (p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level));
        assert_eq!(b.dim(4), (p(200.0, 0.0), p(200.0, 120.0), p(220.0, 60.0), Measure::Upright));
        assert!(b.errors().is_empty(), "{:?}", b.errors());

        // a line moved by its own length: its far end lands where its near end was
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "dim o 50,0 50,-20", "select 50,0", "", "move 0,0 @100,0"]);
        assert_eq!(b.dim(2), (p(100.0, 0.0), p(200.0, 0.0), p(150.0, -20.0), Measure::Level));
        // one end of it carried off: the dimension reads what the line now is,
        // on the line where it was
        b.run(&["stretch 190,-5 210,5 200,0 @40,30"]);
        assert_eq!(b.dim(2), (p(100.0, 0.0), p(240.0, 30.0), p(150.0, -20.0), Measure::Level));
        assert_eq!(b.reads(), ["140"]);

        // an aligned dimension stays beside its line as the line turns
        let mut b = Bench::new();
        b.run(&["line 0,0 30,40", "", "dal o 15,20 -8,6"]);
        assert_eq!(dimension::feet(p(0.0, 0.0), p(30.0, 40.0), b.dim(2).2, Measure::Aligned), (p(-8.0, 6.0), p(22.0, 46.0)));
        b.run(&["stretch 25,35 35,45 30,40 50,0"]);
        let (a, to, at, _) = b.dim(2);
        assert_eq!((a, to), (p(0.0, 0.0), p(50.0, 0.0)));
        // 10 to its left still: now straight above it
        assert_eq!(dimension::feet(a, to, at, Measure::Aligned), (p(0.0, 10.0), p(50.0, 10.0)));
        assert_eq!(b.reads(), ["50"]);
    }

    #[test]
    fn stretch_moves_what_is_in_its_box_and_the_dimensions_read_the_new_size() {
        let mut b = Bench::plate();
        b.run(&["stretch 180,-40 240,140"]);
        assert_eq!(b.c.log.last().unwrap().text, "Box 180,-40 to 240,140: 3 objects with an end, a corner or a center in it.");
        assert_eq!(b.c.prompt(), "stretch - base point:");
        let said = b.answer(&["0,0", "@50,0"]);
        assert_eq!(said, ["Stretched 3 objects by 50,0: 1 moved whole."]);
        assert_eq!(b.corners(1), [(0.0, 0.0), (250.0, 0.0), (250.0, 120.0), (0.0, 120.0)]);
        assert_eq!(b.reads(), ["250", "120"]);
        // the width is written where it was; the height has gone along with its side
        assert_eq!(b.dim(3), (p(0.0, 0.0), p(250.0, 0.0), p(100.0, -20.0), Measure::Level));
        assert_eq!(b.dim(4), (p(250.0, 0.0), p(250.0, 120.0), p(270.0, 60.0), Measure::Upright));
        // the hole was not in the box
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(50.0, 60.0), radius: 15.0 });
        // the top, by two clicked points: the second corner is typed from the first
        b.run(&["stretch -10,100 @300,40 250,120 250,150"]);
        assert_eq!(b.corners(1), [(0.0, 0.0), (250.0, 0.0), (250.0, 150.0), (0.0, 150.0)]);
        assert_eq!(b.reads(), ["250", "150"]);
        assert_eq!(b.dim(4), (p(250.0, 0.0), p(250.0, 150.0), p(270.0, 60.0), Measure::Upright));
        // a circle moves whole when its centre is in the box
        b.run(&["stretch 40,50 60,70 0,0 @10,0"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(60.0, 60.0), radius: 15.0 });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(b.c.prompt(), "Command:");
    }

    #[test]
    fn a_typed_distance_is_added_to_each_coordinate_once() {
        let mut b = Bench::new();
        b.run(&["line 0.1,0 7,0", "", "stretch -1,-1 1,1 3,3 @0.2,0"]);
        // as `move` has it: the base point drops out
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.1 + 0.2, 0.0), b: p(7.0, 0.0) });
    }

    #[test]
    fn stretch_refuses_what_it_cannot_do_and_changes_nothing() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "arc c 300,0 350,0 300,50", "layer new KEPT", "layer set KEPT", "line 0,50 100,50", "", "layer lock KEPT"]);
        let before = b.d.entities.clone();
        b.run(&["stretch 400,400 500,500"]);
        assert_eq!(
            b.errors(),
            ["Box 400,400 to 500,500: no end, corner or center of an object is in it, so there is nothing to stretch. Give the other corner again."]
        );
        assert_eq!(b.c.prompt(), "stretch - other corner:");
        // one end of an arc
        b.run(&["340,-10"]);
        assert!(b.errors()[1].ends_with("only one end of an arc is in it, and an arc is not stretched. Give the other corner again."));
        b.run(&["stretch -10,40 10,60"]);
        assert!(b.errors()[2].ends_with("what is in it is on locked layers (1 object), and is left alone. Give the other corner again."));
        b.run(&["stretch 400,400 400,400"]);
        assert_eq!(b.errors()[3], "Both corners are the same point.");
        // a line whose ends would come together
        b.run(&["stretch 90,-10 110,10 100,0 100,0"]);
        assert_eq!(b.errors()[4], "That is the base point again, so nothing would move; give a different second point.");
        b.run(&["0,0"]);
        assert_eq!(
            b.errors()[5],
            "That would put the two ends of object 1 (line) on one point and leave it no length. Nothing changed; give a different second point."
        );
        assert_eq!(b.c.prompt(), "stretch - second point:");
        assert_eq!(b.d.entities, before);
        // the arc is left and named when something else does move; so is what is locked
        let said = b.answer(&["stretch 90,-10 320,60 0,0 @0,5"]);
        assert_eq!(
            said[1..],
            ["Stretched 1 object by 0,5. 1 arc with one end in the box is left as it is: an arc is not stretched (object 2). \
              1 object on locked layers is left alone."]
        );
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(100.0, 5.0) });
        assert_eq!(b.d.entities[1..], before[1..]);
        // both ends in the box: the arc moves whole, its centre with it
        b.run(&["stretch 290,-10 360,60 0,0 @10,0"]);
        assert_eq!(b.c.log.last().unwrap().text, "Stretched 1 object by 10,0: all of each moved.");
        match &b.d.entities[1] {
            Entity::Arc { center, from, to, .. } => assert_eq!((*center, *from, *to), (p(310.0, 0.0), p(360.0, 0.0), p(310.0, 50.0))),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_trimmed_or_extended_line_is_measured_as_it_now_is() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 60,-10 60,10", "", "line 130,-10 130,10", "", "dim o 50,0 @0,-20"]);
        assert_eq!(b.reads(), ["100"]);
        b.run(&["select 60,5", "", "trim 80,0"]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(60.0, 0.0) });
        assert_eq!(b.dim(4), (p(0.0, 0.0), p(60.0, 0.0), p(100.0, -20.0), Measure::Level));
        assert_eq!(b.reads(), ["60"]);
        // undo inside the command puts the number back with the line
        b.run(&["undo"]);
        assert_eq!(b.dim(4).1, p(100.0, 0.0));
        assert_eq!(b.reads(), ["100"]);
        b.run(&["80,0", ""]);
        assert_eq!(b.reads(), ["60"]);
        // carried on to the far boundary
        b.run(&["select none", "", "select 130,5", "", "extend 55,0", ""]);
        assert_eq!(b.reads(), ["130"]);
        assert_eq!(b.held(4)[1], "second point 130,0 is attached to the end of object 1 (line)");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_point_that_is_still_there_after_a_cut_stays_on_the_piece_that_has_it() {
        // the middle trimmed out: the far end is now the end of another object
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 40,-10 40,10", "", "line 60,-10 60,10", "", "dim o 50,0 @0,-20"]);
        b.run(&["select 40,5 60,5", "", "trim 50,0"]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(40.0, 0.0) });
        assert_eq!(b.d.entities[4], Entity::Line { a: p(60.0, 0.0), b: p(100.0, 0.0) });
        assert_eq!(b.reads(), ["100"]);
        assert_eq!(b.held(4), ["first point 0,0 is attached to the start of object 1 (line)", "second point 100,0 is attached to the end of object 5 (line)"]);
        // the far piece moved: the dimension goes with it
        b.run(&["", "select none", "", "select 80,0", "", "move 0,0 @0,30"]);
        assert_eq!(b.dim(4).1, p(100.0, 30.0));
        b.run(&["select none", "", "select 80,30", "", "move 0,0 @0,-30"]);
        // and undo of the trim gives the end back to the line
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 40,-10 40,10", "", "line 60,-10 60,10", "", "dim o 50,0 @0,-20"]);
        b.run(&["select 40,5 60,5", "", "trim 50,0", "undo", ""]);
        assert_eq!(b.d.entities.len(), 4);
        assert_eq!(b.reads(), ["100"]);
        assert_eq!(b.held(4)[1], "second point 100,0 is attached to the end of object 1 (line)");

        // a break: both pieces keep the ends the line had
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "dim o 50,0 @0,-20", "break 50,0 30,0", "", ""]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(30.0, 0.0) });
        assert_eq!(b.d.entities[2], Entity::Line { a: p(30.0, 0.0), b: p(100.0, 0.0) });
        assert_eq!(b.reads(), ["100"]);
        assert_eq!(b.held(2)[1], "second point 100,0 is attached to the end of object 3 (line)");
        // joined again, it is one line and the dimension is on it
        b.run(&["select 10,0 90,0", "", "join"]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) });
        assert_eq!(b.held(2), ["first point 0,0 is attached to the start of object 1 (line)", "second point 100,0 is attached to the end of object 1 (line)"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn exploded_and_joined_again_the_plate_keeps_its_dimensions() {
        let mut b = Bench::plate();
        b.run(&["select 0,60", "", "explode"]);
        assert_eq!(b.d.entities.len(), 7);
        assert_eq!(b.reads(), ["200", "120"]);
        assert_eq!(b.held(3), ["first point 0,0 is attached to the start of object 1 (line)", "second point 200,0 is attached to the end of object 1 (line)"]);
        assert_eq!(b.held(4), ["first point 200,0 is attached to the end of object 1 (line)", "second point 200,120 is attached to the end of object 5 (line)"]);
        // one side moved away: only what is on it follows
        b.run(&["select none", "", "select 200,60", "", "move 0,0 @30,0"]);
        assert_eq!(b.dim(4), (p(200.0, 0.0), p(230.0, 120.0), p(220.0, 60.0), Measure::Upright));
        b.run(&["move 0,0 @-30,0", "select all", "", "select r 100,-20 220,60 50,45", "", "join"]);
        assert_eq!(b.corners(1), [(0.0, 0.0), (200.0, 0.0), (200.0, 120.0), (0.0, 120.0)]);
        assert_eq!(b.held(3), ["first point 0,0 is attached to vertex 1 of object 1 (polyline)", "second point 200,0 is attached to vertex 2 of object 1 (polyline)"]);
        assert_eq!(b.held(4), ["first point 200,0 is attached to vertex 2 of object 1 (polyline)", "second point 200,120 is attached to vertex 3 of object 1 (polyline)"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_rounded_corner_leaves_the_plate_as_wide_and_as_high_as_it_read() {
        let mut b = Bench::plate();
        b.run(&["fillet 10 100,0 200,60"]);
        assert_eq!(b.corners(1), [(0.0, 0.0), (190.0, 0.0), (200.0, 10.0), (200.0, 120.0), (0.0, 120.0)]);
        // the corner both were on is gone: each takes the new point that leaves its number as it was
        assert_eq!(b.reads(), ["200", "120"]);
        assert_eq!(b.dim(3).1, p(200.0, 10.0));
        assert_eq!(b.dim(4).0, p(190.0, 0.0));
        // and the corner after it is the same corner under a new number
        assert_eq!(b.held(4)[1], "second point 200,120 is attached to vertex 4 of object 1 (polyline)");
        b.run(&["undo", ""]);
        assert_eq!(b.dim(3), (p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level));
        assert_eq!(b.dim(4), (p(200.0, 0.0), p(200.0, 120.0), p(220.0, 60.0), Measure::Upright));
        // a chamfer of 10 and 30: the nearer of the two new points
        b.run(&["chamfer 10 30 100,0 200,60", ""]);
        assert_eq!(b.corners(1)[1..3], [(190.0, 0.0), (200.0, 30.0)]);
        assert_eq!(b.dim(3).1, p(190.0, 0.0));
        assert_eq!(b.reads(), ["190", "120"]);

        // two lines: the dimension is on the end of one of them, and follows that end
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 100,0 100,50", "", "dim 0,0 100,0 50,-20", "fillet 10 50,0 100,25", ""]);
        assert_eq!(b.dim(3).1, p(90.0, 0.0));
        assert_eq!(b.reads(), ["90"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn deleting_what_a_dimension_is_on_leaves_it_with_a_free_point_and_says_so() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 100,0 100,50", "", "dim 0,0 100,0 50,-20", "select 50,0", ""]);
        let said = b.answer(&["delete"]);
        assert_eq!(
            said,
            [
                "Deleted 1 object; 2 left.",
                "Dimension 2 is no longer attached at its first point, 0,0: what that was on is gone. The point stays where it is.",
            ]
        );
        // the other point is still the start of the line that is left
        assert_eq!(b.dim(2), (p(0.0, 0.0), p(100.0, 0.0), p(50.0, -20.0), Measure::Level));
        assert_eq!(
            b.held(2),
            [
                "first point 0,0 is free: it is attached to nothing and stays where it is",
                "second point 100,0 is attached to the start of object 1 (line)",
            ]
        );
        // which it follows, while the free point stays
        b.run(&["select 100,25", "", "move 0,0 @20,0"]);
        assert_eq!(b.dim(2), (p(0.0, 0.0), p(120.0, 0.0), p(50.0, -20.0), Measure::Level));
        assert_eq!(b.reads(), ["120"]);
        // `list` says both
        let said = b.answer(&["list last"]);
        assert_eq!(
            said,
            [
                "object 2 of 2: dimension, level, reads 120   from 0,0 to 120,0   dimension line from 0,-20 to 120,-20",
                "  first point 0,0 is free: it is attached to nothing and stays where it is",
                "  second point 120,0 is attached to the start of object 1 (line)",
            ]
        );
        // the Delete key, with the last line: nothing is left to be on
        b.run(&["", "select 120,25", ""]);
        b.c.delete_key(&mut b.d);
        assert_eq!(b.c.log.last().unwrap().text, "Dimension 1 is no longer attached at its second point, 120,0: what that was on is gone. The point stays where it is.");
        assert_eq!(b.dim(1), (p(0.0, 0.0), p(120.0, 0.0), p(50.0, -20.0), Measure::Level));
        // both points at once are said in one sentence
        b.run(&["line 0,0 120,0", "", "dim o 60,0 60,20", "select 60,0", ""]);
        assert_eq!(
            b.answer(&["delete"])[1],
            "Dimension 2 is no longer attached to anything: what its two points, 0,0 and 120,0, were on is gone. It stays where it is."
        );
        b.run(&["select all", "", "select r 60,20", "", "delete"]);
        assert_eq!(b.d.entities.len(), 1);
        // a dimension is deleted like anything else
        b.run(&["select last", "", "delete"]);
        assert!(b.d.entities.is_empty());
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_dimension_moved_alone_moves_its_line_and_stays_on_its_points() {
        let mut b = Bench::plate();
        // pointing at its number selects it
        b.run(&["select 100,-17", ""]);
        assert_eq!(b.c.selection(), [2]);
        b.run(&["move 0,0 @7,-10"]);
        assert_eq!(b.dim(3), (p(0.0, 0.0), p(200.0, 0.0), p(107.0, -30.0), Measure::Level));
        // a free one moves whole
        b.run(&["dim 300,0 400,0 350,-20", "select none", "", "select last", "", "move 0,0 @0,50"]);
        assert_eq!(b.dim(5), (p(300.0, 50.0), p(400.0, 50.0), p(350.0, 30.0), Measure::Level));
    }

    #[test]
    fn a_dimension_copied_with_what_it_measures_measures_the_copy() {
        let mut b = Bench::plate();
        b.run(&["select all", "", "copy 0,0 @0,200"]);
        assert_eq!(b.d.entities.len(), 8);
        assert_eq!(
            b.held(7),
            ["first point 0,200 is attached to vertex 1 of object 5 (polyline)", "second point 200,200 is attached to vertex 2 of object 5 (polyline)"]
        );
        // the copy stretched: its dimension reads it, the original's does not change
        b.run(&["stretch 180,190 240,330 0,0 @-40,0"]);
        assert_eq!(b.reads(), ["200", "120", "160", "120"]);
        // copied without the plate, a dimension is attached to nothing
        b.run(&["select none", "", "select 100,-20", "", "copy 0,0 @0,-30"]);
        assert_eq!(b.dim(9), (p(0.0, -30.0), p(200.0, -30.0), p(100.0, -50.0), Measure::Level));
        assert_eq!(b.held(9)[0], "first point 0,-30 is free: it is attached to nothing and stays where it is");
        assert_eq!(b.held(9)[1], "second point 200,-30 is free: it is attached to nothing and stays where it is");

        // an array: each dimension on the plate of its own place
        let mut b = Bench::plate();
        b.run(&["select all", "", "array r 1 3 300"]);
        assert_eq!(b.d.entities.len(), 12);
        assert_eq!(b.held(7)[1], "second point 500,0 is attached to vertex 2 of object 5 (polyline)");
        assert_eq!(b.held(12)[0], "first point 800,0 is attached to vertex 2 of object 9 (polyline)");
        b.run(&["stretch 780,-40 840,140 0,0 @25,0"]);
        assert_eq!(b.reads(), ["200", "120", "200", "120", "225", "120"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_dimension_is_not_cut_copied_beside_or_rounded() {
        let mut b = Bench::plate();
        let before = b.d.entities.clone();
        b.run(&["line 100,-50 100,50", "", "select last", "", "trim 50,-20"]);
        assert_eq!(b.errors(), ["Object 3 (dimension) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed."]);
        b.run(&["", "offset 5 50,-20"]);
        assert_eq!(b.errors()[1], "Object 3 is a dimension and cannot be offset: it measures other objects and follows them. Nothing changed.");
        b.run(&["", "break 50,-20"]);
        assert_eq!(b.errors()[2], "Object 3 is a dimension and cannot be broken: it measures other objects and follows them. Nothing changed.");
        b.run(&["", "fillet 5 50,-20"]);
        assert_eq!(b.errors()[3], "Object 3 is a dimension and cannot be filleted: it measures other objects and follows them. Nothing changed.");
        b.run(&["", "chamfer 5 5 50,-20"]);
        assert_eq!(b.errors()[4], "Object 3 is a dimension and cannot be chamfered: it measures other objects and follows them. Nothing changed.");
        b.run(&["", "select none", "", "select 50,-20 100,-40", "", "join"]);
        assert_eq!(b.errors()[5], "Object 3 (dimension) has no end to join anything to. Nothing changed.");
        assert_eq!(b.d.entities[..4], before[..]);
        // and gives no snap: an end asked for near its arrowhead is the corner of the plate
        b.run(&["line end 0,-20 50,-80", ""]);
        assert_eq!(b.d.entities.last().unwrap(), &Entity::Line { a: p(0.0, 0.0), b: p(50.0, -80.0) });
    }

    #[test]
    fn a_dimension_on_a_locked_layer_still_follows() {
        let mut b = Bench::new();
        b.run(&["rectangle 0,0 @200,120", "layer new DIMS green 0.18", "layer set DIMS", "dim 0,0 200,0 100,-20", "layer set 0", "layer lock DIMS"]);
        b.run(&["stretch 180,-40 240,140 0,0 @50,0"]);
        assert_eq!(b.reads(), ["250"]);
        assert_eq!(b.c.log.last().unwrap().text, "Stretched 1 object by 50,0. 1 object on locked layers is left alone.");
        // frozen too, and when the plate itself is hidden
        b.run(&["layer freeze DIMS", "select all", "", "move 0,0 @10,10", "layer thaw DIMS"]);
        assert_eq!(b.dim(2), (p(10.0, 10.0), p(260.0, 10.0), p(110.0, -10.0), Measure::Level));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn the_rubber_band_shows_the_dimension_and_the_stretch_before_the_click() {
        let mut b = Bench::plate();
        b.run(&["dim 0,120 200,120"]);
        assert_eq!(
            b.c.preview(p(100.0, 140.0)),
            [Entity::Dimension { a: p(0.0, 120.0), b: p(200.0, 120.0), at: p(100.0, 140.0), kind: Measure::Level, style: Style::STANDARD }]
        );
        // nothing where there would be nothing to measure
        b.run(&["v"]);
        assert!(b.c.preview(p(100.0, 140.0)).is_empty());
        b.c.cancel();
        b.run(&["stretch 180,-40"]);
        assert_eq!(b.c.preview(p(240.0, 140.0)), [rect(180.0, -40.0, 240.0, 140.0)]);
        b.run(&["240,140 0,0"]);
        let carried = b.c.carried(p(50.0, 0.0), &b.d);
        assert_eq!(carried.len(), 3);
        assert_eq!(carried[0], Entity::straight(vec![p(0.0, 0.0), p(250.0, 0.0), p(250.0, 120.0), p(0.0, 120.0)], true));
        assert_eq!(carried[2], Entity::Dimension { a: p(250.0, 0.0), b: p(250.0, 120.0), at: p(270.0, 60.0), kind: Measure::Upright, style: Style::STANDARD });
        // nothing has changed yet
        assert_eq!(b.reads(), ["200", "120"]);
    }

    const DEG: &str = "\u{b0}";
    const DIA: &str = "\u{d8}";

    /// A hole (object 1), a quarter circle (2) and a plate with its lower
    /// right corner rounded with radius 10 about 90,110 (3).
    fn curves() -> Bench {
        let mut b = Bench::new();
        b.run(&["circle 50,60 15", "arc c 200,0 250,0 200,50", "rectangle 0,100 @100,60", "fillet 10 95,100 100,105", ""]);
        assert_eq!(b.corners(3), [(0.0, 100.0), (90.0, 100.0), (100.0, 110.0), (100.0, 160.0), (0.0, 160.0)]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        b
    }

    /// Two lines from 0,0, along +X (object 1) and straight up (2), and
    /// the angle between them with its arc 40 from the corner (3).
    fn corner() -> Bench {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 0,0 0,100", "", "dan 50,0 0,50 @40<45"]);
        assert_eq!(b.reads(), [format!("90{DEG}")]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        b
    }

    #[test]
    fn a_circle_an_arc_or_an_arc_side_is_pointed_at_for_its_radius_or_its_diameter() {
        let mut b = curves();
        b.run(&["dra"]);
        assert_eq!(b.c.prompt(), "dimradius - click the arc or the circle to measure (or type a point on it):");
        // a typed point means the nearest object, however far
        assert_eq!(b.answer(&["70,60"]), ["Object 1 (circle): center 50,60, radius 15."]);
        assert_eq!(b.c.prompt(), "dimradius - where the text goes:");
        // the place can be typed from the centre
        assert_eq!(b.answer(&["@30,0"]), ["Dimension, radius, reads R15: object 4.", "  attached to object 1 (circle)"]);
        assert_eq!(b.d.entities[3], Entity::Radial { center: p(50.0, 60.0), radius: 15.0, at: p(80.0, 60.0), across: false, sweep: None, style: Style::STANDARD });
        assert_eq!(b.c.prompt(), "Command:");
        // the diameter, all on one line
        let said = b.answer(&["ddi 65,60 80,90"]);
        assert_eq!(said, ["Object 1 (circle): center 50,60, radius 15.", &format!("Dimension, diameter, reads {DIA}30: object 5."), "  attached to object 1 (circle)"]);
        assert_eq!(b.d.entities[4], Entity::Radial { center: p(50.0, 60.0), radius: 15.0, at: p(80.0, 90.0), across: true, sweep: None, style: Style::STANDARD });
        // an arc: the dimension knows where it begins and ends
        b.run(&["dimradius 240,30 @60<45"]);
        assert!(matches!(b.d.entities[5], Entity::Radial { center, radius: 50.0, sweep: Some((0.0, 90.0)), .. } if center == p(200.0, 0.0)));
        assert_eq!(b.held(6), ["attached to object 2 (arc)"]);
        // the rounded corner of the plate, which is a side of a polyline
        let said = b.answer(&["dra 98,103 @20,-20"]);
        assert_eq!(
            said,
            ["Object 3 (polyline): center 90,110, radius 10.", "Dimension, radius, reads R10: object 7.", "  attached to the arc from vertex 2 to vertex 3 of object 3 (polyline)"]
        );
        // a click takes the object under the mouse, and the place clicked is where the text goes
        b.run(&["dimdiameter"]);
        assert_eq!(b.c.prompt(), "dimdiameter - click the circle or the arc to measure (or type a point on it):");
        b.click(300.0, 300.0);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing there.");
        b.click(50.0, 75.5);
        assert_eq!(b.c.prompt(), "dimdiameter - where the text goes:");
        b.click(20.0, 30.0);
        assert_eq!(b.d.entities[7], Entity::Radial { center: p(50.0, 60.0), radius: 15.0, at: p(20.0, 30.0), across: true, sweep: None, style: Style::STANDARD });
        // Enter starts another
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "dimdiameter - click the circle or the arc to measure (or type a point on it):");
        b.c.cancel();
        assert_eq!(b.reads(), ["R15", &format!("{DIA}30"), "R50", "R10", &format!("{DIA}30")]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn pointing_where_a_dimension_lies_on_its_object_means_the_object() {
        let mut b = curves();
        // the arrowhead of this radius has its tip on the circle, at 65,60
        b.run(&["dra 70,60 @30,0", "ddi"]);
        assert_eq!(b.c.marked(Some(p(65.5, 60.0)), &b.d, &b.v), [0]);
        b.click(65.5, 60.0);
        assert_eq!(b.c.log.last().unwrap().text, "Object 1 (circle): center 50,60, radius 15.");
        // a typed point that is on both
        b.c.cancel();
        assert_eq!(b.answer(&["dim o 65,60"]), ["Object 1 (circle) has no ends to measure between; dimradius (dra) and dimdiameter (ddi) measure a circle. Point at a line, an arc or a side of a polyline."]);
        // out on the dimension alone it is the dimension that is meant, and refused
        b.c.cancel();
        b.run(&["ddi"]);
        assert_eq!(b.c.marked(Some(p(75.0, 60.0)), &b.d, &b.v), [3]);
        b.click(75.0, 60.0);
        assert_eq!(b.errors()[1], "Object 4 (dimension) is not measured itself. Point at a circle, an arc or an arc side of a polyline.");
        b.run(&["75,60"]);
        assert_eq!(b.errors()[2], b.errors()[1]);
        // selecting is as it was: the later of two equally near
        b.c.cancel();
        assert_eq!(b.answer(&["select 65,60"]), ["Object 4 (dimension) selected; 1 in the selection."]);
    }

    #[test]
    fn what_has_no_radius_is_refused_and_so_is_text_on_the_centre() {
        let mut b = curves();
        b.run(&["line 0,-50 100,-50", "", "dra 70,60 @30,0", "dra"]);
        let wanted = "Point at a circle, an arc or an arc side of a polyline.";
        b.run(&["50,-49"]);
        assert_eq!(b.errors(), [format!("Object 4 (line) is straight, so it has no radius. {wanted}")]);
        b.run(&["50,101"]);
        assert_eq!(b.errors()[1], format!("The side of object 3 (polyline) nearest that point, from vertex 1 to vertex 2, is straight, so it has no radius. {wanted}"));
        b.run(&["75,60"]);
        assert_eq!(b.errors()[2], format!("Object 5 (dimension) is not measured itself. {wanted}"));
        b.run(&["nothing"]);
        assert_eq!(b.errors()[3], "\"nothing\" is not an object. Click a circle, an arc or an arc side of a polyline, or type a point on it such as 10,20.");
        assert_eq!(b.c.prompt(), "dimradius - click the arc or the circle to measure (or type a point on it):");
        // the centre gives the text no side to be on
        b.run(&["50,45", "50,60"]);
        assert_eq!(b.errors()[4], "That is the center itself, which gives the text no side of the circle to be on. Give any other point.");
        assert_eq!(b.c.prompt(), "dimradius - where the text goes:");
        b.run(&["here"]);
        assert_eq!(b.errors()[5], "\"here\" is not a place for the text. Click, or type a point such as 10,20 or @15,10.");
        assert_eq!(b.d.entities.len(), 5);
        // a dimension of a radius is not what `dim` measures, nor is it cut or copied beside
        b.c.cancel();
        b.run(&["dim o 75,60"]);
        assert_eq!(b.errors()[6], "Object 5 (dimension) is not measured itself. Point at a line, an arc or a side of a polyline.");
        b.c.cancel();
        b.run(&["offset 5 75,60"]);
        assert_eq!(b.errors()[7], "Object 5 is a dimension and cannot be offset: it measures other objects and follows them. Nothing changed.");
        assert_eq!(b.d.entities.len(), 5);
    }

    #[test]
    fn two_lines_and_a_place_make_an_angle_and_the_place_says_which_of_the_four() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 0,0 @100<30", "", "dan"]);
        assert_eq!(b.c.prompt(), "dimangular - click the first line (or type a point on it; Enter for a corner and two points):");
        assert_eq!(b.answer(&["50,0"]), ["Object 1 (line): from 0,0 to 100,0."]);
        assert_eq!(b.c.prompt(), "dimangular - click the second line (or type a point on it):");
        assert_eq!(b.answer(&["43,25"]), ["Object 2 (line): from 0,0 to 86.60254037844388,50.", "  They meet at 0,0."]);
        assert_eq!(b.c.prompt(), "dimangular - where the arc goes: a point inside the one of the four angles to measure:");
        // the place can be typed from the corner
        let said = b.answer(&["@40<15"]);
        assert_eq!(
            said,
            [
                &format!("Dimension, angle, reads 30{DEG}: object 3."),
                "  first line, 0,0 to 100,0, is attached to object 1 (line)",
                "  second line, 0,0 to 86.60254037844388,50, is attached to object 2 (line)",
            ]
        );
        assert_eq!(b.c.prompt(), "Command:");
        // the other three
        b.run(&["dan 50,0 43,25 @40<100", "dan 50,0 43,25 @40<195", "dimangular 50,0 43,25 @40<-80"]);
        assert_eq!(b.reads(), [format!("30{DEG}"), format!("150{DEG}"), format!("30{DEG}"), format!("150{DEG}")]);
        let backs: Vec<[bool; 2]> = b.d.entities[2..].iter().map(|e| if let Entity::Angular { back, .. } = e { *back } else { panic!() }).collect();
        assert_eq!(backs, [[false, false], [true, false], [true, true], [false, true]]);
        // the lines in the other order, and sides of a polyline: its lower left corner
        b.run(&["rectangle 200,0 @100,60", "dan 200,30 250,0 @20<200"]);
        assert_eq!(b.reads()[4], format!("90{DEG}"));
        assert_eq!(
            b.held(8),
            [
                "first line, 200,60 to 200,0, is attached to vertices 4 and 1 of object 7 (polyline)",
                "second line, 200,0 to 300,0, is attached to vertices 1 and 2 of object 7 (polyline)",
            ]
        );
        // clicks: the lines under the mouse, and the place as it is clicked
        b.run(&["dan"]);
        b.click(300.0, 300.0);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing there.");
        b.click(60.0, 0.5);
        b.click(60.0, 34.5);
        b.click(70.0, 10.25);
        assert_eq!(b.reads()[5], format!("30{DEG}"));
        assert!(matches!(b.d.entities[8], Entity::Angular { at, .. } if at == p(70.0, 10.25)));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn parallel_lines_and_whatever_makes_no_angle_are_refused_with_the_reason() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 0,50 100,50", "", "rectangle 200,0 @100,60", "arc c 0,-100 50,-100 0,-50", "dan 50,0"]);
        b.run(&["50,50"]);
        assert_eq!(
            b.errors(),
            ["Objects 1 (line) and 2 (line) are parallel: carried on they never meet, so there is no angle between them to measure. Point at another second line."]
        );
        assert_eq!(b.c.prompt(), "dimangular - click the second line (or type a point on it):");
        b.run(&["50,0"]);
        assert_eq!(b.errors()[1], "That is the first line again. Point at the line it makes the angle with.");
        b.run(&["35,-65"]);
        assert_eq!(b.errors()[2], "Object 4 (arc) is not straight, and an angle is measured between two lines. Point at a line or a straight side of a polyline.");
        // a line in one line with the first is parallel to it too
        b.run(&["line 150,0 180,0", "", "dan 50,0 160,0"]);
        assert!(b.errors()[3].starts_with("Objects 1 (line) and 5 (line) are parallel:"), "{}", b.errors()[3]);
        // two opposite sides of a plate
        b.c.cancel();
        b.run(&["dan 250,0 250,60"]);
        assert!(b.errors()[4].starts_with("Those two sides of object 3 (polyline) are parallel: carried on they never meet"), "{}", b.errors()[4]);
        // the place has to be inside one of the four angles
        b.run(&["300,30"]);
        assert_eq!(b.c.prompt(), "dimangular - where the arc goes: a point inside the one of the four angles to measure:");
        let between = "That point is on one of the two lines, or on one of them carried on, where two of the four angles meet, \
                       so it does not say which to measure. Give a point between the lines.";
        b.run(&["250,0"]);
        b.run(&["350,0"]);
        b.run(&["300,0"]);
        assert_eq!(b.errors()[5..], [between, between, between]);
        b.run(&["over there"]);
        assert_eq!(b.errors()[8], "\"over\" is not a place for the arc. Click inside the angle to measure, or type a point such as 10,20 or @30<15.");
        // an arc side, and a dimension
        b.c.cancel();
        b.run(&["fillet 10 295,0 300,5", "", "dan 299,2"]);
        assert_eq!(
            b.errors()[9],
            "The side of object 3 (polyline) nearest that point, from vertex 2 to vertex 3, is an arc, and an angle is measured between two lines. \
             Point at a line or a straight side of a polyline."
        );
        b.run(&["dim 0,0 100,0 50,-20", "dan 50,-20"]);
        assert_eq!(b.errors()[10], "Object 6 (dimension) is not measured itself. Point at a line or a straight side of a polyline.");
        b.run(&["what"]);
        assert_eq!(b.errors()[11], "\"what\" is not an object. Click a line or a straight side of a polyline, or type a point on it such as 10,20.");
        assert_eq!(b.d.entities.len(), 6);
    }

    #[test]
    fn after_enter_an_angle_is_a_corner_and_a_point_on_each_side() {
        let mut b = Bench::new();
        b.run(&["circle 0,0 5", "line 100,0 100,50", "", "dan", ""]);
        assert_eq!(b.c.prompt(), "dimangular - the corner of the angle:");
        b.run(&["0,0"]);
        assert_eq!(b.c.prompt(), "dimangular - a point on its first side:");
        b.run(&["0,0"]);
        assert_eq!(b.errors(), ["That is the corner itself, which gives its side no direction; give another point."]);
        b.run(&["100,0"]);
        assert_eq!(b.c.prompt(), "dimangular - a point on its second side:");
        b.run(&["50,0"]);
        b.run(&["-50,0"]);
        let in_line = "The corner and those two points are in one straight line, so the two sides make no angle to measure. Give another point.";
        assert_eq!(b.errors()[1..], [in_line, in_line]);
        b.run(&["100,50"]);
        assert_eq!(b.c.prompt(), "dimangular - where the arc goes: a point inside the one of the four angles to measure:");
        let said = b.answer(&["@40<10"]);
        assert_eq!(
            said,
            [
                &format!("Dimension, angle, reads 26.565051177{DEG}: object 3."),
                "  corner point 0,0 is attached to the center of object 1 (circle)",
                "  first side's point 100,0 is attached to the start of object 2 (line)",
                "  second side's point 100,50 is attached to the end of object 2 (line)",
            ]
        );
        // the hole moved 50 down: the corner goes with it
        b.run(&["select 5,0", "", "move 0,0 @0,-50", "select none"]);
        assert_eq!(b.reads(), [format!("18.434948823{DEG}")]);
        // c for a corner, snaps for the points, and a point on nothing is free; the angle
        // on the far side of the corner is one of the four too
        let said = b.answer(&["dan c cen 4,-50 end 99,1 30,40 @20<230"]);
        assert_eq!(said[2], format!("Dimension, angle, reads 45{DEG}: object 4."));
        assert_eq!(
            said[3..],
            [
                "  corner point 0,-50 is attached to the center of object 1 (circle)",
                "  first side's point 100,0 is attached to the start of object 2 (line)",
                "  second side's point 30,40 is free: it is attached to nothing and stays where it is",
                "  A free point is on no end, corner or center of an object, so it follows nothing.",
            ]
        );
        assert!(matches!(b.d.entities[3], Entity::Angular { back: [true, true], .. }));
    }

    #[test]
    fn rotate_turns_the_selection_about_a_point_by_an_angle_typed_or_pointed_at() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "circle 50,60 15", "select 50,0", "", "rotate"]);
        assert_eq!(b.c.log.last().unwrap().text, "1 object selected.");
        assert_eq!(b.c.prompt(), "rotate - base point:");
        b.run(&["0,0"]);
        assert_eq!(b.c.prompt(), "rotate - angle in degrees, counterclockwise (or a point that way from the base point):");
        assert_eq!(b.answer(&["90"]), [format!("Rotated 1 object by 90{DEG} counterclockwise about 0,0.")]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(0.0, 100.0) });
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["ro 0,0 -90"]).last().unwrap(), &format!("Rotated 1 object by 90{DEG} clockwise about 0,0."));
        assert_eq!(b.d.entities[0], Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) });
        // a point: the way to it from the base point is the angle
        assert_eq!(b.answer(&["rotate 100,0 @0,-5"]).last().unwrap(), &format!("Rotated 1 object by 270{DEG} counterclockwise about 100,0."));
        assert_eq!(b.d.entities[0], Entity::Line { a: p(100.0, 100.0), b: p(100.0, 0.0) });
        // by 30 degrees, to the stored numbers nearest
        b.run(&["rotate 100,0 30"]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(50.0, 86.60254037844386), b: p(100.0, 0.0) });
        // what leaves everything where it is, and what is no angle
        b.run(&["rotate 0,0 360"]);
        b.run(&["0"]);
        b.run(&["0,0"]);
        b.run(&["round"]);
        assert_eq!(
            b.errors(),
            [
                &format!("A turn of 360{DEG} leaves everything where it is. Give another angle."),
                &format!("A turn of 0{DEG} leaves everything where it is. Give another angle."),
                "That is the base point itself, which gives no direction; give another point, or type the angle.",
                "\"round\" is not an angle. Type a number of degrees such as 30 or -90, or a point in that direction from the base point.",
            ]
        );
        assert_eq!(b.d.entities[0], Entity::Line { a: p(50.0, 86.60254037844386), b: p(100.0, 0.0) });
        // with nothing selected it asks what to turn
        b.c.cancel();
        b.run(&["select none", "", "rotate"]);
        assert_eq!(b.c.prompt(), "rotate - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&["last", "", "50,60 180"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(50.0, 60.0), radius: 15.0 });
        b.run(&["rotate 0,60 180"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(-50.0, 60.0), radius: 15.0 });
        // the selection where a click would turn it to
        b.run(&["rotate -50,0"]);
        assert_eq!(b.c.carried(p(-50.0, 30.0), &b.d), [Entity::Circle { center: p(-110.0, 0.0), radius: 15.0 }]);
        assert_eq!(b.c.preview(p(-50.0, 30.0)), [Entity::Line { a: p(-50.0, 0.0), b: p(-50.0, 30.0) }]);
    }

    #[test]
    fn scale_makes_the_selection_so_many_times_the_size_about_a_point() {
        let mut b = Bench::new();
        b.run(&["circle 50,60 15", "rectangle 0,0 @12.7,0.1", "select 65,60", "", "scale"]);
        assert_eq!(b.c.prompt(), "scale - base point:");
        b.run(&["50,60"]);
        assert_eq!(b.c.prompt(), "scale - factor, a number more than 0 such as 2 or 0.5:");
        assert_eq!(b.answer(&["2"]), ["Scaled 1 object by 2 about 50,60."]);
        assert_eq!(b.d.entities[0], Entity::Circle { center: p(50.0, 60.0), radius: 30.0 });
        // about another point the centre goes too
        b.run(&["sc 0,0 0.5"]);
        assert_eq!(b.d.entities[0], Entity::Circle { center: p(25.0, 30.0), radius: 15.0 });
        // in decimal: 12.7 three times is 38.1
        b.run(&["select none", "", "select 6,0", "", "scale 0,0 3"]);
        assert_eq!(b.corners(2), [(0.0, 0.0), (38.1, 0.0), (38.1, 0.3), (0.0, 0.3)]);
        // what is no factor
        b.run(&["scale 0,0 0"]);
        b.run(&["-2"]);
        b.run(&["1"]);
        b.run(&["5,5"]);
        b.run(&["big"]);
        assert_eq!(
            b.errors(),
            [
                "0 cannot be the scale factor: it has to be more than 0. Type a number such as 2 or 0.5.",
                "-2 cannot be the scale factor: it has to be more than 0. Type a number such as 2 or 0.5.",
                "A factor of 1 leaves everything the size it is. Give another factor.",
                "A scale factor is a number, such as 2 or 0.5, not a point.",
                "\"big\" is not a scale factor. Type a number more than 0, such as 2 or 0.5.",
            ]
        );
        assert_eq!(b.corners(2), [(0.0, 0.0), (38.1, 0.0), (38.1, 0.3), (0.0, 0.3)]);
        // a click while the factor is asked for does nothing
        let before = b.c.log.len();
        b.click(5.0, 5.0);
        assert_eq!(b.c.log.len(), before);
        // with nothing selected it asks what to scale
        b.c.cancel();
        b.run(&["select none", "", "scale"]);
        assert_eq!(b.c.prompt(), "scale - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&["all", "", "0,0 10"]);
        assert_eq!(b.d.entities[0], Entity::Circle { center: p(250.0, 300.0), radius: 150.0 });
    }

    #[test]
    fn a_scaled_hole_is_read_as_it_now_is_and_keeps_its_text_outside_it() {
        let mut b = curves();
        b.run(&["ddi 65,60 @30,0", "select 50,75", "", "scale 50,60 2"]);
        assert_eq!(b.reads(), [format!("{DIA}60")]);
        // 15 outside the circle, as it was put
        assert_eq!(b.d.entities[3], Entity::Radial { center: p(50.0, 60.0), radius: 30.0, at: p(95.0, 60.0), across: true, sweep: None, style: Style::STANDARD });
        // about another point: the centre is where the hole now is
        b.run(&["scale 0,0 0.5"]);
        assert_eq!(b.d.entities[3], Entity::Radial { center: p(25.0, 30.0), radius: 15.0, at: p(55.0, 30.0), across: true, sweep: None, style: Style::STANDARD });
        // scaled with its hole, the text is where the scaling puts it, and not moved again
        b.run(&["select all", "", "scale 0,0 2"]);
        assert_eq!(b.d.entities[3], Entity::Radial { center: p(50.0, 60.0), radius: 30.0, at: p(110.0, 60.0), across: true, sweep: None, style: Style::STANDARD });
        assert_eq!(b.held(4), ["attached to object 1 (circle)"]);
        // moved by a stretch of its centre, the text goes along
        b.run(&["select none", "", "stretch 45,55 55,65 50,60 @10,0"]);
        assert_eq!(b.d.entities[3], Entity::Radial { center: p(60.0, 60.0), radius: 30.0, at: p(120.0, 60.0), across: true, sweep: None, style: Style::STANDARD });
        // the dimension moved alone: its text is where it is put, and it stays on its hole
        b.run(&["select 110,60", "", "move 0,0 @-5,40"]);
        assert_eq!(b.d.entities[3], Entity::Radial { center: p(60.0, 60.0), radius: 30.0, at: p(115.0, 100.0), across: true, sweep: None, style: Style::STANDARD });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_rotated_line_changes_the_angle_and_a_cut_or_rounded_one_does_not() {
        let mut b = corner();
        let at = |b: &Bench| if let Entity::Angular { at, .. } = b.d.entities[2] { at } else { panic!() };
        let placed = at(&b);
        // the second line turned down to 30 degrees: the arc is 40 from the corner still,
        // and half way round as it was
        b.run(&["select 0,50", "", "rotate 0,0 -60"]);
        assert_eq!(b.reads(), [format!("30{DEG}")]);
        assert!(at(&b).dist(p(0.0, 0.0).polar(40.0, 15.0)) < 1e-9, "{:?}", at(&b));
        b.run(&["rotate 0,0 60"]);
        assert_eq!(b.reads(), [format!("90{DEG}")]);
        assert!(at(&b).dist(placed) < 1e-9);
        // rotated with everything else, the angle is what it was
        b.run(&["select all", "", "rotate 30,10 77"]);
        assert_eq!(b.reads(), [format!("90{DEG}")]);
        b.run(&["rotate 30,10 -77", "select none"]);
        let placed = at(&b);
        // the corner rounded: both lines end on the arc now, and are the lines they were
        b.run(&["fillet 10 50,0 0,50", ""]);
        assert_eq!(b.d.entities[0], Entity::Line { a: p(10.0, 0.0), b: p(100.0, 0.0) });
        assert_eq!(b.reads(), [format!("90{DEG}")]);
        assert_eq!(at(&b), placed);
        assert_eq!(b.held(3), ["first line, 10,0 to 100,0, is attached to object 1 (line)", "second line, 0,10 to 0,100, is attached to object 2 (line)"]);
        // broken in two: each point is on the piece that has it
        b.run(&["break 50,0 60,0", ""]);
        assert_eq!(b.reads(), [format!("90{DEG}")]);
        assert_eq!(
            b.held(3)[..2],
            [
                "first line's first point 10,0 is attached to the start of object 1 (line)",
                "first line's second point 100,0 is attached to the end of object 5 (line)",
            ]
        );
        // the far piece turned: the first line is now from 10,0 to where that end went
        b.run(&["select 80,0", "", "rotate 60,0 90"]);
        assert_eq!(b.reads(), [format!("51.340191746{DEG}")]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn lines_turned_parallel_keep_their_angle_dimension_without_an_arc() {
        let mut b = corner();
        b.run(&["select 0,50", "", "rotate 0,0 -90", "move 0,0 @0,30"]);
        assert_eq!(b.reads(), [format!("0{DEG}")]);
        assert_eq!(b.answer(&["list last"])[0], format!("object 3 of 3: dimension, angle, reads 0{DEG}   between the lines 0,0 to 100,0 and 0,30 to 100,30   the lines are parallel, so there is no corner and no arc"));
        b.run(&["", "rotate 0,30 45"]);
        assert_eq!(b.reads(), [format!("45{DEG}")]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_radius_stays_on_its_arc_through_trim_explode_and_join() {
        let mut b = curves();
        b.run(&["dra 98,103 @20,-20", "dra 70,60 @30,0", "line 20,60 80,60", ""]);
        assert_eq!(b.held(4), ["attached to the arc from vertex 2 to vertex 3 of object 3 (polyline)"]);
        // the hole cut down to its upper half: an arc, the same object
        b.run(&["select 30,60", "", "trim 50,45", "", "select none"]);
        assert!(matches!(b.d.entities[0], Entity::Arc { .. }), "{:?}", b.d.entities[0]);
        assert_eq!(b.held(5), ["attached to object 1 (arc)"]);
        assert!(matches!(b.d.entities[4], Entity::Radial { sweep: Some((0.0, 180.0)), .. }), "{:?}", b.d.entities[4]);
        // the plate taken apart: the dimension is on the arc that was its corner
        b.run(&["", "select 50,160", "", "explode"]);
        let on = b.held(4)[0].clone();
        assert!(on.starts_with("attached to object ") && on.ends_with(" (arc)"), "{on}");
        assert_eq!(b.reads()[0], "R10");
        // and put together again: on the arc side of the new polyline
        b.run(&["join"]);
        let on = b.held(4 - 0)[0].clone();
        assert!(on.contains("attached to the arc from vertex ") && on.ends_with("(polyline)"), "{on}");
        assert_eq!(b.reads(), ["R10", "R15"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn deleting_what_a_radius_or_an_angle_measures_leaves_it_free_and_says_so() {
        let mut b = curves();
        b.run(&["ddi 65,60 @30,0", "select 50,75", "", "delete"]);
        assert_eq!(
            b.c.log.last().unwrap().text,
            format!("Dimension 3 is no longer attached to anything: the circle or arc it measured is gone. It stays where it is and reads {DIA}30 still.")
        );
        assert_eq!(b.reads(), [format!("{DIA}30")]);
        assert_eq!(b.held(3), ["free: it is attached to nothing and keeps the center and the radius it has"]);

        // two lines that do not touch, and the angle between them
        let mut b = Bench::new();
        b.run(&["line 10,0 100,0", "", "line 0,10 0,100", "", "dan 50,0 0,50 @40<45", "select 50,0", "", "delete"]);
        assert_eq!(
            b.c.log.last().unwrap().text,
            "Dimension 2 is no longer attached at its points 10,0 and 100,0: what those were on is gone. The points stay where they are."
        );
        b.run(&["select 0,50", "", "delete"]);
        assert_eq!(
            b.c.log.last().unwrap().text,
            format!("Dimension 1 is no longer attached to anything: what its two lines were on is gone. It stays where it is and reads 90{DEG} still.")
        );
        assert_eq!(b.reads(), [format!("90{DEG}")]);
        assert_eq!(
            b.held(1)[3],
            "second line's second point 0,100 is free: it is attached to nothing and stays where it is"
        );
        // lines from one point: the corner of the one deleted is still an end of the other
        let mut b = corner();
        b.run(&["select 0,50", "", "delete"]);
        assert_eq!(
            b.c.log.last().unwrap().text,
            "Dimension 2 is no longer attached at its point 0,100: what that was on is gone. The point stays where it is."
        );
    }

    #[test]
    fn copies_of_a_radius_and_an_angle_measure_the_copies() {
        let mut b = corner();
        b.run(&["circle 50,50 5", "dra 55,50 @10,10", "select all", "", "copy 0,0 @200,0", "select none"]);
        assert_eq!(b.d.entities.len(), 10);
        assert_eq!(b.held(8), ["first line, 200,0 to 300,0, is attached to object 6 (line)", "second line, 200,0 to 200,100, is attached to object 7 (line)"]);
        assert_eq!(b.held(10), ["attached to object 9 (circle)"]);
        // the copies follow the copies, and the originals stay
        b.run(&["select 200,50 255,50", "", "scale 200,0 2"]);
        assert_eq!(b.reads(), [format!("90{DEG}"), "R5".to_string(), format!("90{DEG}"), "R10".to_string()]);
        b.run(&["select none", "", "select 200,50", "", "rotate 200,0 -45"]);
        assert_eq!(b.reads()[2], format!("45{DEG}"));
        assert_eq!(b.reads()[0], format!("90{DEG}"));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn the_rubber_band_shows_the_radius_and_the_angle_a_click_would_make() {
        let mut b = curves();
        b.run(&["dra 70,60"]);
        assert_eq!(b.c.preview(p(80.0, 90.0)), [Entity::Radial { center: p(50.0, 60.0), radius: 15.0, at: p(80.0, 90.0), across: false, sweep: None, style: Style::STANDARD }]);
        assert!(b.c.preview(p(50.0, 60.0)).is_empty());
        b.c.cancel();
        b.run(&["line 0,0 100,0", "", "line 0,0 0,-100", "", "dan 50,0 0,-50"]);
        let legs = [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, -100.0)]];
        assert_eq!(b.c.preview(p(-20.0, -30.0)), [Entity::Angular { legs, back: [true, false], at: p(-20.0, -30.0), style: Style::STANDARD }]);
        // on a line there is none of the four to show
        assert!(b.c.preview(p(40.0, 0.0)).is_empty());
        b.c.cancel();
        // a corner and two points: the sides so far
        b.run(&["dan c 0,0"]);
        assert_eq!(b.c.preview(p(30.0, 5.0)), [Entity::Line { a: p(0.0, 0.0), b: p(30.0, 5.0) }]);
        b.run(&["100,0"]);
        assert_eq!(b.c.preview(p(30.0, 5.0)), [Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) }, Entity::Line { a: p(0.0, 0.0), b: p(30.0, 5.0) }]);
        b.run(&["30,40"]);
        assert!(matches!(b.c.preview(p(30.0, 5.0))[..], [Entity::Angular { back: [false, false], .. }]));
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        let v = |x: f64, y: f64| Vertex { p: p(x, y), bulge: 0.0 };
        Entity::Polyline { verts: vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)], closed: true }
    }
}
