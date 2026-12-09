//! What `list` prints about an object: its geometry in numbers.
//!
//! Numbers the drawing stores (points, radii, an arc's angles, a polyline's
//! bulges) are printed in full, with every digit needed to read back
//! exactly the stored value, so a point that is off by a hair shows it.
//! Numbers worked out from those (lengths, angles of lines, areas, the
//! centre and radius of a polyline's arc side) are rounded to 9 decimals.
//! The two ends of an arc are the exception: they are worked out from its
//! centre, radius and angles, but an end snap gives exactly those points to
//! whatever is drawn onto them, so they are printed in full to be compared.

use crate::drawing::Entity;
use crate::geom::{Point, bulge_arc, fmt_exact, fmt_num, fmt_point_exact, sweep};
use crate::intersect::meets_itself;

/// A worked-out number, to 9 decimals.
fn worked(v: f64) -> String {
    fmt_num(v, 9)
}

fn worked_point(p: Point) -> String {
    format!("{},{}", worked(p.x), worked(p.y))
}

/// The lines `list` prints for `entity`, which is number `number` of the
/// `count` objects in the drawing, in the order they were drawn.
pub fn describe(entity: &Entity, number: usize, count: usize) -> Vec<String> {
    let head = format!("object {number} of {count}:");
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
        Entity::Arc { center, radius, start, end } => vec![format!(
            "{head} arc   center {}   radius {}   start angle {}\u{b0}   end angle {}\u{b0}   counterclockwise through {}\u{b0}   length {}   from {} to {}",
            fmt_point_exact(*center),
            fmt_exact(*radius),
            fmt_exact(*start),
            fmt_exact(*end),
            worked(sweep(*start, *end)),
            worked(entity.length()),
            // An arc's ends are where its angles put them, and those are
            // the very points an end snap hands out: in full, like stored ones.
            fmt_point_exact(center.polar(*radius, *start)),
            fmt_point_exact(center.polar(*radius, *end)),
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
        let arc = Entity::Arc { center: p(150.0, 25.0), radius: 8.0, start: 270.0, end: 90.0 };
        assert_eq!(
            describe(&arc, 1, 1),
            ["object 1 of 1: arc   center 150,25   radius 8   start angle 270\u{b0}   end angle 90\u{b0}   counterclockwise through 180\u{b0}   length 25.132741229   from 150,17 to 150,33"]
        );
        // the ends are worked out from the angles, but they are the points an end snap gives, so
        // they are printed in full for comparing with what was snapped to them
        let small = Entity::Arc { center: p(0.0, 0.0), radius: 10.0, start: 12.25, end: 57.25 };
        let text = describe(&small, 1, 1).remove(0);
        assert!(
            text.ends_with("start angle 12.25\u{b0}   end angle 57.25\u{b0}   counterclockwise through 45\u{b0}   length 7.853981634   from 9.772311064626788,2.1217767215644625 to 5.409744713679939,8.410390129643925"),
            "{text}"
        );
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
}
