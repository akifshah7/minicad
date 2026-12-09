//! What `list` prints about an object: its geometry in numbers.
//!
//! Numbers the drawing stores (points, radii, an arc's angles and its two
//! ends, a polyline's bulges) are printed in full, with every digit needed
//! to read back exactly the stored value, so a point that is off by a hair
//! shows it. Numbers worked out from those (lengths, angles of lines,
//! areas, the centre and radius of a polyline's arc side) are rounded to 9
//! decimals.

use crate::dimension;
use crate::dimstyle::Style;
use crate::drawing::{Drawing, Entity, On, Tie};
use crate::geom::{Point, bulge_arc, fmt_exact, fmt_num, fmt_point_exact, sweep};
use crate::hatch;
use crate::intersect::meets_itself;
use crate::select::kind;
use crate::text;

/// A worked-out number, to 9 decimals.
fn worked(v: f64) -> String {
    fmt_num(v, 9)
}

fn worked_point(p: Point) -> String {
    format!("{},{}", worked(p.x), worked(p.y))
}

/// What a dimension reads, and where its style has rounded that or
/// written it in inches, what it measures as well: `44.2 (measures
/// 44.196152423)`. The measurement is in drawing units, or in degrees, to
/// the 9 decimals every worked-out number is listed to.
pub fn reading(entity: &Entity) -> String {
    let reads = entity.reads().unwrap_or_default();
    let mut plain = entity.clone();
    plain.restyle(Style::STANDARD);
    match (entity.measures(), plain.reads()) {
        (Some(measures), Some(in_full)) if in_full != reads => {
            let degrees = if matches!(entity, Entity::Angular { .. }) { "\u{b0}" } else { "" };
            format!("{reads} (measures {}{degrees})", worked(measures))
        }
        _ => reads,
    }
}

/// The lines `list` prints for `entity`, which is number `number` of the
/// `count` objects in the drawing, in the order they were drawn.
pub fn describe(entity: &Entity, number: usize, count: usize) -> Vec<String> {
    described(entity, &format!("object {number} of {count}:"))
}

/// The same lines with `head` in place of the number of the object.
fn described(entity: &Entity, head: &str) -> Vec<String> {
    match entity {
        Entity::Line { a, b } => vec![format!(
            "{head} line from {} to {}   length {}   angle {}\u{b0}   delta {}",
            fmt_point_exact(*a),
            fmt_point_exact(*b),
            worked(entity.length()),
            worked(a.angle_to(*b)),
            worked_point(Point::new(b.x - a.x, b.y - a.y)),
        )],
        Entity::Circle { center, radius } => vec![format!(
            "{head} circle   center {}   radius {}   diameter {}   circumference {}   area {}",
            fmt_point_exact(*center),
            fmt_exact(*radius),
            worked(2.0 * radius),
            worked(entity.length()),
            worked(std::f64::consts::PI * radius * radius),
        )],
        Entity::Arc { center, radius, start, end, from, to } => vec![format!(
            "{head} arc   center {}   radius {}   start angle {}\u{b0}   end angle {}\u{b0}   counterclockwise through {}\u{b0}   length {}   from {} to {}",
            fmt_point_exact(*center),
            fmt_exact(*radius),
            fmt_exact(*start),
            fmt_exact(*end),
            worked(sweep(*start, *end)),
            worked(entity.length()),
            fmt_point_exact(*from),
            fmt_point_exact(*to),
        )],
        Entity::Polyline { verts, closed } => {
            let sides = entity.sides().len();
            let mut lines = vec![format!(
                "{head} polyline, {}, {} {}",
                if *closed { "closed" } else { "open" },
                verts.len(),
                if verts.len() == 1 { "vertex" } else { "vertices" },
            )];
            let places: Vec<String> = verts.iter().map(|v| fmt_point_exact(v.p)).collect();
            let (digits, widest) = (verts.len().to_string().len(), places.iter().map(String::len).max().unwrap_or(0));
            for (i, (v, place)) in verts.iter().zip(&places).enumerate() {
                let mut line = format!("  {:>digits$}  {place:<widest$}", i + 1);
                // The last vertex of an open polyline has no side leaving it.
                if i < sides {
                    let next = (i + 1) % verts.len();
                    let to = verts[next].p;
                    line += &if v.bulge == 0.0 {
                        format!(
                            "   line to {}   length {}   angle {}\u{b0}",
                            next + 1,
                            worked(v.p.dist(to)),
                            worked(v.p.angle_to(to))
                        )
                    } else {
                        let (center, radius, start, end) = bulge_arc(v.p, to, v.bulge);
                        // The arc is kept counterclockwise; a negative bulge travels it the
                        // other way. Short words here, so that a row fits the window.
                        let (from, until, way) = if v.bulge > 0.0 { (start, end, "ccw") } else { (end, start, "cw") };
                        format!(
                            "   arc to {}   center {}   radius {}   {}\u{b0} to {}\u{b0} {way}   length {}   bulge {}",
                            next + 1,
                            worked_point(center),
                            worked(radius),
                            worked(from),
                            worked(until),
                            worked(radius * sweep(start, end).to_radians()),
                            fmt_exact(v.bulge),
                        )
                    };
                }
                lines.push(line.trim_end().to_string());
            }
            let mut totals = format!("  total length {}", worked(entity.length()));
            if let Some(area) = entity.area() {
                totals += &if meets_itself(entity) {
                    "   area not given: the outline crosses or touches itself".to_string()
                } else {
                    format!("   area {}", worked(area))
                };
            }
            lines.push(totals);
            lines
        }
        Entity::Dimension { a, b, at, kind, .. } => {
            let (from, to) = dimension::feet(*a, *b, *at, *kind);
            vec![format!(
                "{head} dimension, {}, reads {}   from {} to {}   dimension line from {} to {}",
                kind.name(),
                reading(entity),
                fmt_point_exact(*a),
                fmt_point_exact(*b),
                worked_point(from),
                worked_point(to),
            )]
        }
        // The centre is that of what it measures: of an arc side of a
        // polyline it is worked out, like the radius it reads.
        Entity::Radial { center, at, across, .. } => vec![format!(
            "{head} dimension, {}, reads {}   center {}   text at {}",
            if *across { "diameter" } else { "radius" },
            reading(entity),
            worked_point(*center),
            worked_point(*at),
        )],
        Entity::Angular { legs, at, .. } => {
            let [[a, b], [c, d]] = legs.map(|leg| leg.map(fmt_point_exact));
            let between = if legs[0][0] == legs[1][0] {
                format!("from the corner {a} to {b} and to {d}")
            } else {
                format!("between the lines {a} to {b} and {c} to {d}")
            };
            let arc = match dimension::corner(*legs) {
                Some(corner) if legs[0][0] == legs[1][0] => format!("arc radius {}", worked(corner.dist(*at))),
                Some(corner) => format!("corner {}   arc radius {}", worked_point(corner), worked(corner.dist(*at))),
                None => "the lines are parallel, so there is no corner and no arc".to_string(),
            };
            vec![format!("{head} dimension, angle, reads {}   {between}   {arc}", reading(entity))]
        }
        // What it says, in full, then where and how it is written. A
        // note has a line of the listing for each of its own.
        Entity::Text { at, height, angle, justify, lines } => {
            let placed = format!(
                "at {}   justified {}   height {}   angle {}\u{b0}   width {}",
                fmt_point_exact(*at),
                justify.name(),
                fmt_exact(*height),
                fmt_exact(*angle),
                worked(text::width(lines, *height)),
            );
            match &lines[..] {
                [line] => vec![format!("{head} text \"{line}\"   {placed}")],
                _ => {
                    let mut out = vec![format!("{head} note of {} lines   {placed}", lines.len())];
                    out.extend(lines.iter().enumerate().map(|(nth, line)| format!("  line {}: \"{line}\"", nth + 1)));
                    out
                }
            }
        }
        // How it is filled, how much it fills, and what its outline is
        // made of: its corners are worked out from its boundary, not given.
        Entity::Hatch { loops, fill, origin } => {
            let (holes, sides) = (hatch::holes(loops), loops.iter().map(Vec::len).sum::<usize>());
            let outlines = loops.len() - holes;
            let mut said = format!(
                "{head} hatch, {}   area {}   {} of {sides} {}",
                fill.said(),
                worked(hatch::area(loops)),
                if outlines == 1 { "outline".to_string() } else { format!("{outlines} outlines") },
                if sides == 1 { "side" } else { "sides" },
            );
            said += &match holes {
                0 => String::new(),
                1 => ", 1 hole left clear".to_string(),
                n => format!(", {n} holes left clear"),
            };
            if matches!(fill, hatch::Fill::Lines { .. }) {
                let lines = hatch::strokes(loops, *fill, *origin).len();
                said += &format!("   drawn as {lines} {}, laid out from {}", if lines == 1 { "line" } else { "lines" }, worked_point(*origin));
            }
            vec![said]
        }
        // What it says, the points its line goes through, and the sizes
        // its style gives it.
        Entity::Leader { points, text, style } => {
            let through: Vec<String> = points.iter().skip(1).map(|p| fmt_point_exact(*p)).collect();
            vec![format!(
                "{head} leader \"{text}\"   arrow at {}   then to {}   length {}   arrowhead {}   text height {}",
                points.first().map_or_else(String::new, |p| fmt_point_exact(*p)),
                through.join(" and "),
                worked(entity.length()),
                fmt_exact(style.arrow),
                fmt_exact(style.height),
            )]
        }
        // Which block, where it is put, and each part as it lies there:
        // the numbers a part would be listed with if it were drawn so.
        Entity::Insert { block, at, angle } => {
            let count = block.parts.len();
            let mut lines = vec![format!(
                "{head} insert of block {}   at {}   angle {}\u{b0}   base point {}   {count} {}",
                block.name,
                fmt_point_exact(*at),
                fmt_exact(*angle),
                fmt_point_exact(block.base),
                if count == 1 { "part" } else { "parts" },
            )];
            for (nth, part) in entity.placed().iter().enumerate() {
                lines.extend(described(&part.entity, &format!("  part {} of {count}:", nth + 1)));
            }
            lines
        }
    }
}

/// What a point of an object is called where a dimension is attached to it.
fn named_point(entity: &Entity, on: On) -> String {
    match (entity, on) {
        (Entity::Line { .. } | Entity::Arc { .. }, On::End { far: false }) => "the start".to_string(),
        (Entity::Line { .. } | Entity::Arc { .. }, On::End { far: true }) => "the end".to_string(),
        (_, On::Corner { nth, .. }) => format!("vertex {}", nth + 1),
        (_, On::Centre) => "the center".to_string(),
        (_, On::End { .. }) => "an end".to_string(),
        (_, On::Round) => "the whole".to_string(),
        (_, On::Side { nth, of }) => format!("the arc from vertex {} to vertex {}", nth + 1, (nth + 1) % of.max(1) + 1),
    }
}

/// The objects at `places` by number and kind: `object 3 (circle)`, or
/// `objects 1 (polyline), 4 (polyline) and 3 (circle)`.
pub fn objects_named(drawing: &Drawing, places: &[usize]) -> String {
    let named: Vec<String> = places.iter().map(|&place| format!("{} ({})", place + 1, kind(&drawing.entities[place]))).collect();
    match &named[..] {
        [] => "no object".to_string(),
        [one] => format!("object {one}"),
        [first @ .., last] => format!("objects {} and {last}", first.join(", ")),
    }
}

/// What the dimension at place `index` is attached to: a line for each of
/// the two points of a distance, one for a radius or a diameter, and one
/// for each point of the lines of an angle. For a hatch, the objects it is
/// tied to. Nothing for any other object.
pub fn attached(drawing: &Drawing, index: usize) -> Vec<String> {
    let ties = drawing.ties(index);
    let held = |tie: Option<Tie>| tie.and_then(|tie| drawing.place_of(tie).map(|place| (place, tie.on)));
    let line = |name: &str, p: Point, tie: Option<Tie>| match held(tie) {
        Some((place, on)) => {
            let object = &drawing.entities[place];
            format!("  {name} point {} is attached to {} of object {} ({})", fmt_point_exact(p), named_point(object, on), place + 1, kind(object))
        }
        None => format!("  {name} point {} is free: it is attached to nothing and stays where it is", fmt_point_exact(p)),
    };
    match drawing.entities.get(index) {
        Some(Entity::Hatch { .. }) => match drawing.boundary_of(index) {
            Some(places) if drawing.hatch_waits(index) => vec![format!(
                "  tied to {}, which {} not shut its area in as things stand: it stays as it is drawn until {} again",
                objects_named(drawing, &places),
                if places.len() == 1 { "does" } else { "do" },
                if places.len() == 1 { "it does" } else { "they do" },
            )],
            Some(places) if places.len() == 1 => {
                vec![format!("  tied to {}: it fills what that shuts in, and follows when it changes", objects_named(drawing, &places))]
            }
            Some(places) => vec![format!("  tied to {}: it fills what they shut in, and follows when they change", objects_named(drawing, &places))],
            None => vec!["  free: it is tied to no boundary and stays as it is drawn".to_string()],
        },
        Some(Entity::Leader { .. }) => vec![match drawing.leader_on(index) {
            Some(place) => format!(
                "  its arrow is on object {} ({}): moved or changed, that takes the leader and its note along",
                place + 1,
                kind(&drawing.entities[place])
            ),
            None => "  free: its arrow is on no object, and it stays where it is".to_string(),
        }],
        Some(Entity::Dimension { a, b, .. }) => vec![line("first", *a, ties[0]), line("second", *b, ties[1])],
        Some(Entity::Radial { .. }) => vec![match held(ties[0]) {
            Some((place, on @ On::Side { .. })) => {
                let object = &drawing.entities[place];
                format!("  attached to {} of object {} ({})", named_point(object, on), place + 1, kind(object))
            }
            Some((place, _)) => format!("  attached to object {} ({})", place + 1, kind(&drawing.entities[place])),
            None => "  free: it is attached to nothing and keeps the center and the radius it has".to_string(),
        }],
        Some(Entity::Angular { legs, .. }) if legs[0][0] == legs[1][0] && ties[0] == ties[2] => {
            vec![line("corner", legs[0][0], ties[0]), line("first side's", legs[0][1], ties[1]), line("second side's", legs[1][1], ties[3])]
        }
        // A line whose two points are on one object is said in one go;
        // one that has come apart, point by point.
        Some(Entity::Angular { legs, .. }) => {
            let mut lines = Vec::new();
            for (nth, name) in ["first", "second"].into_iter().enumerate() {
                let (from, to) = (legs[nth][0], legs[nth][1]);
                let whole = match (held(ties[2 * nth]), held(ties[2 * nth + 1])) {
                    (Some((place, one)), Some((also, other))) if place == also => {
                        let object = &drawing.entities[place];
                        let which = match (one, other) {
                            (On::End { .. }, On::End { .. }) => Some(String::new()),
                            (On::Corner { nth: i, .. }, On::Corner { nth: j, .. }) => Some(format!("vertices {} and {} of ", i + 1, j + 1)),
                            _ => None,
                        };
                        which.map(|which| format!("{which}object {} ({})", place + 1, kind(object)))
                    }
                    _ => None,
                };
                match whole {
                    Some(on) => lines.push(format!("  {name} line, {} to {}, is attached to {on}", fmt_point_exact(from), fmt_point_exact(to))),
                    None => {
                        lines.push(line(&format!("{name} line's first"), from, ties[2 * nth]));
                        lines.push(line(&format!("{name} line's second"), to, ties[2 * nth + 1]));
                    }
                }
            }
            lines
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Vertex;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_line_gives_ends_length_angle_and_delta() {
        let line = Entity::Line { a: p(10.0, 20.0), b: p(40.0, 60.0) };
        assert_eq!(
            describe(&line, 3, 7),
            ["object 3 of 7: line from 10,20 to 40,60   length 50   angle 53.130102354\u{b0}   delta 30,40"]
        );
        let back = Entity::Line { a: p(0.0, 0.0), b: p(-12.5, 0.0) };
        assert_eq!(describe(&back, 1, 1), ["object 1 of 1: line from 0,0 to -12.5,0   length 12.5   angle 180\u{b0}   delta -12.5,0"]);
    }

    #[test]
    fn stored_numbers_are_printed_in_full_and_worked_ones_rounded() {
        // 0.1 + 0.2 is not 0.3, and the listing must not hide that
        let line = Entity::Line { a: p(0.1 + 0.2, 0.0), b: p(1.0 / 3.0, -0.0) };
        assert_eq!(
            describe(&line, 1, 1),
            ["object 1 of 1: line from 0.30000000000000004,0 to 0.3333333333333333,0   length 0.033333333   angle 0\u{b0}   delta 0.033333333,0"]
        );
        let circle = Entity::Circle { center: p(-1e-7, 2.5e6), radius: 7.999999999999 };
        let text = describe(&circle, 1, 1).remove(0);
        assert!(text.starts_with("object 1 of 1: circle   center -0.0000001,2500000   radius 7.999999999999   diameter 16   "), "{text}");
    }

    #[test]
    fn a_circle_gives_centre_radius_and_what_follows_from_them() {
        let circle = Entity::Circle { center: p(0.0, 0.0), radius: 25.0 };
        assert_eq!(
            describe(&circle, 2, 16),
            ["object 2 of 16: circle   center 0,0   radius 25   diameter 50   circumference 157.079632679   area 1963.495408494"]
        );
    }

    #[test]
    fn an_arc_gives_centre_radius_angles_and_ends() {
        let arc = Entity::arc(p(150.0, 25.0), 8.0, 270.0, 90.0);
        assert_eq!(
            describe(&arc, 1, 1),
            ["object 1 of 1: arc   center 150,25   radius 8   start angle 270\u{b0}   end angle 90\u{b0}   counterclockwise through 180\u{b0}   length 25.132741229   from 150,17 to 150,33"]
        );
        // the ends are stored points, printed in full
        let small = Entity::arc(p(0.0, 0.0), 10.0, 12.25, 57.25);
        let text = describe(&small, 1, 1).remove(0);
        assert!(
            text.ends_with("start angle 12.25\u{b0}   end angle 57.25\u{b0}   counterclockwise through 45\u{b0}   length 7.853981634   from 9.772311064626788,2.1217767215644625 to 5.409744713679939,8.410390129643925"),
            "{text}"
        );
    }

    #[test]
    fn the_ends_of_an_arc_are_listed_as_stored() {
        // trimmed to end on 30,-40: at 307 degrees the angle alone would put the end a hair off
        let o = p(0.0, 0.0);
        let (start, end) = (o.angle_to(p(30.0, 40.0)), o.angle_to(p(30.0, -40.0)));
        assert_ne!(o.polar(50.0, end), p(30.0, -40.0));
        let arc = Entity::Arc { center: o, radius: 50.0, start, end, from: p(30.0, 40.0), to: p(30.0, -40.0) };
        let text = describe(&arc, 1, 1).remove(0);
        assert!(text.ends_with("   from 30,40 to 30,-40"), "{text}");
    }

    fn slot() -> Entity {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        Entity::Polyline { verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)], closed: true }
    }

    #[test]
    fn a_closed_polyline_gives_vertices_sides_length_and_area() {
        assert_eq!(
            describe(&slot(), 9, 16),
            [
                "object 9 of 16: polyline, closed, 4 vertices",
                "  1  90,17    line to 2   length 60   angle 0\u{b0}",
                "  2  150,17   arc to 3   center 150,25   radius 8   270\u{b0} to 90\u{b0} ccw   length 25.132741229   bulge 1",
                "  3  150,33   line to 4   length 60   angle 180\u{b0}",
                "  4  90,33    arc to 1   center 90,25   radius 8   90\u{b0} to 270\u{b0} ccw   length 25.132741229   bulge 1",
                "  total length 170.265482457   area 1161.06192983",
            ]
        );
    }

    #[test]
    fn an_open_polyline_ends_at_its_last_vertex_and_has_no_area() {
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let open = Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, -1.0), v(10.0, -4.0, 0.0)], closed: false };
        assert_eq!(
            describe(&open, 1, 2),
            [
                "object 1 of 2: polyline, open, 3 vertices",
                "  1  0,0     line to 2   length 10   angle 0\u{b0}",
                "  2  10,0    arc to 3   center 10,-2   radius 2   90\u{b0} to 270\u{b0} cw   length 6.283185307   bulge -1",
                "  3  10,-4",
                "  total length 16.283185307",
            ]
        );
        // vertex numbers line up past nine
        let many = Entity::straight((0..12).map(|i| p(i as f64, 0.0)).collect(), false);
        let lines = describe(&many, 1, 1);
        assert_eq!(lines[1], "   1  0,0    line to 2   length 1   angle 0\u{b0}");
        assert_eq!(lines[12], "  12  11,0");
    }

    #[test]
    fn an_outline_that_crosses_itself_is_given_no_area() {
        let bow = Entity::straight(vec![p(0.0, 0.0), p(10.0, 10.0), p(10.0, 0.0), p(0.0, 10.0)], true);
        assert_eq!(
            describe(&bow, 1, 1).last().unwrap(),
            "  total length 48.284271247   area not given: the outline crosses or touches itself"
        );
        let square = Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], true);
        assert_eq!(describe(&square, 1, 1).last().unwrap(), "  total length 40   area 100");
    }

    #[test]
    fn a_dimension_lists_what_it_reads_its_points_and_what_they_are_on() {
        use crate::dimension::Measure;
        let mut d = Drawing::default();
        d.add(Entity::Line { a: Point::new(0.0, 0.0), b: Point::new(30.0, 40.0) });
        d.add(Entity::Circle { center: Point::new(0.0, 40.0), radius: 5.0 });
        d.add(Entity::Dimension { a: Point::new(0.0, 0.0), b: Point::new(30.0, 40.0), at: Point::new(-8.0, 6.0), kind: Measure::Aligned, style: Style::STANDARD });
        d.add(Entity::Dimension { a: Point::new(0.0, 40.0), b: Point::new(30.5, 40.0), at: Point::new(15.0, 60.0), kind: Measure::Level, style: Style::STANDARD });
        assert_eq!(
            describe(&d.entities[2], 3, 4),
            ["object 3 of 4: dimension, aligned, reads 50   from 0,0 to 30,40   dimension line from -8,6 to 22,46"]
        );
        assert_eq!(
            describe(&d.entities[3], 4, 4),
            ["object 4 of 4: dimension, level, reads 30.5   from 0,40 to 30.5,40   dimension line from 0,60 to 30.5,60"]
        );
        let ties = [d.tie_at(Point::new(0.0, 0.0)), d.tie_at(Point::new(30.0, 40.0))];
        d.set_ties(2, &ties);
        let ties = [d.tie_at(Point::new(0.0, 40.0)), d.tie_at(Point::new(30.5, 40.0))];
        d.set_ties(3, &ties);
        assert_eq!(
            attached(&d, 2),
            ["  first point 0,0 is attached to the start of object 1 (line)", "  second point 30,40 is attached to the end of object 1 (line)"]
        );
        assert_eq!(
            attached(&d, 3),
            [
                "  first point 0,40 is attached to the center of object 2 (circle)",
                "  second point 30.5,40 is free: it is attached to nothing and stays where it is",
            ]
        );
        // nothing for what is not a dimension
        assert!(attached(&d, 0).is_empty());
        assert!(attached(&d, 9).is_empty());
    }

    #[test]
    fn a_radius_a_diameter_and_an_angle_list_what_they_read_and_what_they_are_on() {
        let p = Point::new;
        let mut d = Drawing::default();
        d.add(Entity::Circle { center: p(50.0, 60.0), radius: 15.0 });
        d.add(Entity::Line { a: p(0.0, 0.0), b: p(100.0, 0.0) });
        d.add(Entity::straight(vec![p(0.0, 0.0), p(0.0, 80.0), p(40.0, 80.0)], false));
        d.add(Entity::Radial { center: p(50.0, 60.0), radius: 15.0, at: p(80.0, 60.5), across: false, sweep: None, style: Style::STANDARD });
        d.add(Entity::Radial { center: p(50.0, 60.0), radius: 15.0, at: p(80.0, 60.5), across: true, sweep: None, style: Style::STANDARD });
        d.add(Entity::Angular { legs: [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 80.0)]], back: [false, false], at: p(30.0, 40.0), style: Style::STANDARD });
        d.add(Entity::Angular { legs: [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(30.0, 40.0)]], back: [false, false], at: p(20.0, 10.0), style: Style::STANDARD });
        assert_eq!(describe(&d.entities[3], 4, 7), ["object 4 of 7: dimension, radius, reads R15   center 50,60   text at 80,60.5"]);
        assert_eq!(describe(&d.entities[4], 5, 7), ["object 5 of 7: dimension, diameter, reads \u{d8}30   center 50,60   text at 80,60.5"]);
        // two lines from one point are a corner and its two sides
        assert_eq!(describe(&d.entities[5], 6, 7), ["object 6 of 7: dimension, angle, reads 90\u{b0}   from the corner 0,0 to 100,0 and to 0,80   arc radius 50"]);
        let apart = Entity::Angular { legs: [[p(20.0, 0.0), p(100.0, 0.0)], [p(0.0, 30.0), p(0.0, 80.0)]], back: [true, false], at: p(-30.0, 40.0), style: Style::STANDARD };
        assert_eq!(
            describe(&apart, 1, 1),
            ["object 1 of 1: dimension, angle, reads 90\u{b0}   between the lines 20,0 to 100,0 and 0,30 to 0,80   corner 0,0   arc radius 50"]
        );
        let level = Entity::Angular { legs: [[p(20.0, 0.0), p(100.0, 0.0)], [p(0.0, 30.0), p(80.0, 30.0)]], back: [false, false], at: p(-30.0, 40.0), style: Style::STANDARD };
        assert!(describe(&level, 1, 1)[0].ends_with("reads 0\u{b0}   between the lines 20,0 to 100,0 and 0,30 to 80,30   the lines are parallel, so there is no corner and no arc"));

        // free until they are attached
        assert_eq!(attached(&d, 3), ["  free: it is attached to nothing and keeps the center and the radius it has"]);
        let (tie, _) = d.tie_to_curve(0, On::Round).unwrap();
        d.set_ties(3, &[Some(tie)]);
        assert_eq!(attached(&d, 3), ["  attached to object 1 (circle)"]);
        // each line of an angle on one object: a line, and two corners of a polyline
        let corner = |nth: usize| On::Corner { nth, of: 3 };
        let ties = [d.tie_to(1, On::End { far: false }), d.tie_to(1, On::End { far: true }), d.tie_to(2, corner(0)), d.tie_to(2, corner(1))];
        d.set_ties(5, &ties);
        assert_eq!(
            attached(&d, 5),
            ["  first line, 0,0 to 100,0, is attached to object 2 (line)", "  second line, 0,0 to 0,80, is attached to vertices 1 and 2 of object 3 (polyline)"]
        );
        // a line with one point free is told point by point
        d.set_ties(5, &[ties[0], None, ties[2], ties[3]]);
        assert_eq!(
            attached(&d, 5)[..2],
            [
                "  first line's first point 0,0 is attached to the start of object 2 (line)",
                "  first line's second point 100,0 is free: it is attached to nothing and stays where it is",
            ]
        );
        // a corner and two points
        let ties = [d.tie_at(p(0.0, 0.0)), d.tie_at(p(100.0, 0.0)), d.tie_at(p(0.0, 0.0)), d.tie_at(p(30.0, 40.0))];
        d.set_ties(6, &ties);
        assert_eq!(
            attached(&d, 6),
            [
                "  corner point 0,0 is attached to the start of object 2 (line)",
                "  first side's point 100,0 is attached to the end of object 2 (line)",
                "  second side's point 30,40 is free: it is attached to nothing and stays where it is",
            ]
        );
        // an arc side of a polyline
        let slot = Entity::Polyline { verts: vec![Vertex { p: p(0.0, 0.0), bulge: 1.0 }, Vertex { p: p(0.0, 4.0), bulge: 0.0 }, Vertex { p: p(-9.0, 4.0), bulge: 0.0 }], closed: true };
        d.add(slot);
        let (tie, curve) = d.tie_to_curve(7, On::Side { nth: 0, of: 3 }).unwrap();
        assert_eq!((curve.center, curve.radius), (p(0.0, 2.0), 2.0));
        d.set_ties(4, &[Some(tie)]);
        assert_eq!(attached(&d, 4), ["  attached to the arc from vertex 1 to vertex 2 of object 8 (polyline)"]);
    }

    #[test]
    fn a_dimension_that_is_rounded_or_in_inches_lists_what_it_measures_too() {
        use crate::dimension::Measure;
        use crate::dimstyle::{Form, Unit};
        let dim = |style: Style| Entity::Dimension { a: Point::new(0.0, 0.0), b: Point::new(30.0, 40.5), at: Point::new(0.0, 60.0), kind: Measure::Aligned, style };
        assert_eq!(reading(&dim(Style::STANDARD)), "50.400892849");
        assert_eq!(reading(&dim(Style { decimals: 2, ..Style::STANDARD })), "50.4 (measures 50.400892849)");
        assert_eq!(reading(&dim(Style { unit: Unit::Inch, decimals: 3, ..Style::STANDARD })), "1.984\" (measures 50.400892849)");
        assert_eq!(reading(&dim(Style { unit: Unit::Inch, form: Form::Fractional, decimals: 4, ..Style::STANDARD })), "2\" (measures 50.400892849)");
        // a number its style does not round is listed once
        let whole = Entity::Dimension { a: Point::new(0.0, 0.0), b: Point::new(30.0, 40.0), at: Point::new(0.0, 60.0), kind: Measure::Aligned, style: Style { decimals: 0, ..Style::STANDARD } };
        assert_eq!(reading(&whole), "50");
        // a diameter measures the diameter, an angle degrees
        let hole = |style: Style| Entity::Radial { center: Point::new(0.0, 0.0), radius: 2.5, at: Point::new(9.0, 9.0), across: true, sweep: None, style };
        assert_eq!(reading(&hole(Style { unit: Unit::Inch, form: Form::Fractional, decimals: 6, ..Style::STANDARD })), "\u{d8}13/64\" (measures 5)");
        assert_eq!(reading(&hole(Style { decimals: 1, ..Style::STANDARD })), "\u{d8}5");
        let legs = [[Point::new(0.0, 0.0), Point::new(3.0, 0.0)], [Point::new(0.0, 0.0), Point::new(3.0, 1.0)]];
        let angle = Entity::Angular { legs, back: [false, false], at: Point::new(2.0, 0.3), style: Style { decimals: 1, ..Style::STANDARD } };
        assert_eq!(reading(&angle), "18.4\u{b0} (measures 18.434948823\u{b0})");
        // and the line `list` prints has it where the number was
        let lines = describe(&dim(Style { decimals: 0, ..Style::STANDARD }), 1, 1);
        assert!(lines[0].starts_with("object 1 of 1: dimension, aligned, reads 50 (measures 50.400892849)   from 0,0 to 30,40.5"), "{lines:?}");
    }

    #[test]
    fn a_hatch_gives_its_fill_its_area_and_what_its_outline_is_made_of() {
        use crate::hatch::Fill;
        let square: Vec<Vertex> = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)].iter().map(|&(x, y)| Vertex { p: p(x, y), bulge: 0.0 }).collect();
        let hole = vec![Vertex { p: p(25.0, 10.0), bulge: -1.0 }, Vertex { p: p(15.0, 10.0), bulge: -1.0 }];
        let ruled = Entity::Hatch { loops: vec![square.clone(), hole.clone()], fill: Fill::Lines { angle: 0.0, spacing: 5.0 }, origin: p(0.0, 0.0) };
        assert_eq!(
            describe(&ruled, 3, 3),
            ["object 3 of 3: hatch, lines at 0\u{b0}, 5 apart   area 721.46018366   outline of 6 sides, 1 hole left clear   drawn as 5 lines, laid out from 0,0"]
        );
        let solid = Entity::Hatch { loops: vec![square], fill: Fill::Solid, origin: p(0.0, 0.0) };
        assert_eq!(describe(&solid, 1, 1), ["object 1 of 1: hatch, solid   area 800   outline of 4 sides"]);
        // one that is tied to nothing says so; `Drawing::add_hatch` ties one, which the tests of the command list
        let d = Drawing::of(vec![solid]);
        assert_eq!(attached(&d, 0), ["  free: it is tied to no boundary and stays as it is drawn"]);
        assert_eq!(objects_named(&d, &[0]), "object 1 (hatch)");
    }

    #[test]
    fn a_leader_gives_its_note_its_points_and_what_its_arrow_is_on() {
        let it = Entity::Leader { points: vec![p(40.0, 25.0), p(50.0, 35.0), p(56.0, 35.0)], text: "\u{d8}10 THRU".to_string(), style: Style { arrow: 2.5, height: 5.0, ..Style::STANDARD } };
        assert_eq!(
            describe(&it, 3, 3),
            ["object 3 of 3: leader \"\u{d8}10 THRU\"   arrow at 40,25   then to 50,35 and 56,35   length 20.142135624   arrowhead 2.5   text height 5"]
        );
        let short = Entity::Leader { points: vec![p(0.1, 0.0), p(3.1, 4.0)], text: "A".to_string(), style: Style::STANDARD };
        assert_eq!(describe(&short, 1, 1), ["object 1 of 1: leader \"A\"   arrow at 0.1,0   then to 3.1,4   length 5   arrowhead 3   text height 3.5"]);
        // tied to the shape its arrow is on, or to nothing
        let mut d = Drawing::of(vec![Entity::Circle { center: p(40.0, 20.0), radius: 5.0 }, it.clone(), it]);
        assert!(d.tie_leader(1, 0));
        assert_eq!(attached(&d, 1), ["  its arrow is on object 1 (circle): moved or changed, that takes the leader and its note along"]);
        assert_eq!(attached(&d, 2), ["  free: its arrow is on no object, and it stays where it is"]);
    }
}
