//! Hatching: an area filled in solid, or ruled with lines at an angle.
//!
//! A hatch is kept as the closed outlines round its area, each a run of
//! corners with straight and arc sides as a closed polyline has, and how
//! it is filled. A point is in the area when it is inside an odd number of
//! the outlines, so the outline of a hole takes its inside out again. The
//! lines of a ruled hatch are not kept: they are worked out from the
//! outlines whenever the hatch is drawn, pointed at or listed.
//!
//! Both the lines and a solid fill come from one question, where a level
//! line crosses the outlines (`Scan`): the fill asks it for every row of
//! pixels, the ruling for every line of the hatch with the outlines turned
//! so that the lines lie level.

use crate::drawing::{Entity, Vertex};
use crate::geom::{Bounds, Point, bulge_arc, fmt_num, sin_cos_deg};
use crate::region::{Area, Piece};

/// How the area of a hatch is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    Solid,
    /// Lines `spacing` apart, measured square to them, that run at
    /// `angle` degrees counterclockwise from +X, from 0 up to but not 180.
    Lines { angle: f64, spacing: f64 },
}

/// The angle and spacing `hatch` rules with until it is told others.
pub const ANGLE: f64 = 45.0;
pub const SPACING: f64 = 3.0;

/// The most lines one hatch is ruled with. A spacing that would take more
/// is refused when the hatch is made; a hatch that comes to need more
/// afterwards, because its boundary grew, is drawn with every second,
/// third or further line only.
pub const MOST_LINES: f64 = 5000.0;

impl Fill {
    /// As it is said in a report: `solid`, or `lines at 45° 3 apart`.
    pub fn said(&self) -> String {
        match self {
            Fill::Solid => "solid".to_string(),
            Fill::Lines { angle, spacing } => format!("lines at {}\u{b0}, {} apart", fmt_num(*angle, 9), fmt_num(*spacing, 9)),
        }
    }
}

/// The outlines of an area as a hatch keeps them. Pieces that follow each
/// other along one side of one object are made one side again.
pub fn outline(area: &Area) -> Vec<Vec<Vertex>> {
    area.loops.iter().map(|run| corners(run)).collect()
}

fn corners(run: &[Piece]) -> Vec<Vertex> {
    let same = |p: &Piece, q: &Piece| p.source == q.source && p.forward == q.forward && (p.bulge == 0.0) == (q.bulge == 0.0);
    // Begun where one side ends and the next begins, so that a side cut in
    // two where the run happens to start is made whole too.
    let count = run.len();
    let first = (0..count).find(|&k| !same(&run[(k + count - 1) % count], &run[k])).unwrap_or(0);
    let mut sides: Vec<Piece> = Vec::new();
    for k in 0..count {
        let piece = run[(first + k) % count];
        match sides.last_mut() {
            Some(last) if same(last, &piece) && piece.bulge == 0.0 => last.b = piece.b,
            // Two arcs of one circle: the tangent of a quarter of the
            // angle of both together, while that is no more than half a turn.
            Some(last) if same(last, &piece) && last.bulge * piece.bulge < 1.0 && ((last.bulge + piece.bulge) / (1.0 - last.bulge * piece.bulge)).abs() <= 1.0 => {
                last.bulge = (last.bulge + piece.bulge) / (1.0 - last.bulge * piece.bulge);
                last.b = piece.b;
            }
            _ => sides.push(piece),
        }
    }
    sides.iter().map(|side| Vertex { p: side.a, bulge: side.bulge }).collect()
}

/// The sides of the outlines, as lines and arcs.
pub fn sides(loops: &[Vec<Vertex>]) -> Vec<Entity> {
    loops.iter().flat_map(|verts| Entity::Polyline { verts: verts.clone(), closed: true }.sides()).collect()
}

/// The box round the outlines.
pub fn bounds(loops: &[Vec<Vertex>]) -> Option<Bounds> {
    sides(loops).iter().map(Entity::bounds).reduce(Bounds::union)
}

/// What one outline goes round: more than nothing counterclockwise, as
/// the outside of an area runs, and less clockwise, as a hole does.
fn signed(verts: &[Vertex]) -> f64 {
    let mut twice = 0.0;
    for (i, from) in verts.iter().enumerate() {
        let to = verts[(i + 1) % verts.len()].p;
        twice += from.p.x * to.y - to.x * from.p.y;
        if from.bulge != 0.0 {
            let b = from.bulge;
            let angle = 4.0 * b.atan();
            let r = from.p.dist(to) * (1.0 + b * b) / (4.0 * b.abs());
            twice += r * r * (angle - angle.sin());
        }
    }
    twice / 2.0
}

/// How large the area inside the outlines is: what the outer ones go
/// round less what the holes do.
pub fn area(loops: &[Vec<Vertex>]) -> f64 {
    loops.iter().map(|verts| signed(verts)).sum::<f64>().abs()
}

/// How many of the outlines are holes: those that run clockwise.
pub fn holes(loops: &[Vec<Vertex>]) -> usize {
    loops.iter().filter(|verts| signed(verts) < 0.0).count()
}

/// A piece of an outline that goes only up or only down.
enum Run {
    Straight { a: Point, b: Point },
    /// Part of the circle about `center`, from the height `from` to the
    /// height `to`, on its right half or its left.
    Round { center: Point, radius: f64, from: f64, to: f64, right: bool },
}

/// The outlines of a hatch, ready to be asked where a level line crosses them.
pub struct Scan {
    runs: Vec<Run>,
    pub low: f64,
    pub high: f64,
}

impl Scan {
    /// The outlines turned clockwise by `angle` degrees about `origin`, so
    /// that lines at that angle lie level; 0 leaves them as they are.
    pub fn of(loops: &[Vec<Vertex>], origin: Point, angle: f64) -> Scan {
        let (sin, cos) = sin_cos_deg(angle);
        let turn = |p: Point| {
            if angle == 0.0 {
                p
            } else {
                let (x, y) = (p.x - origin.x, p.y - origin.y);
                Point::new(origin.x + x * cos + y * sin, origin.y - x * sin + y * cos)
            }
        };
        let mut runs = Vec::new();
        for verts in loops {
            let turned: Vec<Point> = verts.iter().map(|v| turn(v.p)).collect();
            for (i, from) in verts.iter().enumerate() {
                let (a, b) = (turned[i], turned[(i + 1) % verts.len()]);
                if from.bulge == 0.0 {
                    runs.push(Run::Straight { a, b });
                    continue;
                }
                // An arc, cut at the top and the bottom of its circle where
                // it passes them. The heights of its two ends are those of
                // the corners themselves, which the sides next to it share.
                let (center, radius, start, end) = bulge_arc(a, b, from.bulge);
                let (first, last) = if from.bulge > 0.0 { (a, b) } else { (b, a) };
                let whole = (end - start).rem_euclid(360.0);
                let mut stops: Vec<(f64, f64)> = vec![(0.0, first.y)];
                for (level, height) in [(90.0, center.y + radius), (270.0, center.y - radius)] {
                    let off = (level - start).rem_euclid(360.0);
                    if off > 0.0 && off < whole {
                        stops.push((off, height));
                    }
                }
                stops.sort_by(|x, y| x.0.total_cmp(&y.0));
                stops.push((whole, last.y));
                for pair in stops.windows(2) {
                    let middle = start + (pair[0].0 + pair[1].0) / 2.0;
                    runs.push(Run::Round { center, radius, from: pair[0].1, to: pair[1].1, right: sin_cos_deg(middle).1 > 0.0 });
                }
            }
        }
        let heights = runs.iter().flat_map(|run| match run {
            Run::Straight { a, b } => [a.y, b.y],
            Run::Round { from, to, .. } => [*from, *to],
        });
        let (low, high) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), y| (low.min(y), high.max(y)));
        Scan { runs, low, high }
    }

    /// Where the level line at height `y` crosses the outlines, from left
    /// to right. The area lies between the first and the second crossing,
    /// the third and the fourth, and so on. A run counts from its lower
    /// end up to but not at its upper end, so that a corner on the line is
    /// crossed once where the outline goes through it and not at all where
    /// the outline only touches the line.
    pub fn cross(&self, y: f64) -> Vec<f64> {
        let mut at = Vec::new();
        for run in &self.runs {
            match run {
                Run::Straight { a, b } => {
                    if (a.y <= y) != (b.y <= y) {
                        at.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                    }
                }
                Run::Round { center, radius, from, to, right } => {
                    if (*from <= y) != (*to <= y) {
                        let half = ((radius - (y - center.y)) * (radius + (y - center.y))).max(0.0).sqrt();
                        at.push(if *right { center.x + half } else { center.x - half });
                    }
                }
            }
        }
        at.sort_by(f64::total_cmp);
        at
    }
}

/// Whether `p` is in the area inside the outlines.
pub fn inside(loops: &[Vec<Vertex>], p: Point) -> bool {
    Scan::of(loops, Point::ORIGIN, 0.0).cross(p.y).iter().filter(|&&x| x > p.x).count() % 2 == 1
}

/// A point well inside the area: the middle of the widest stretch of it
/// on one of a few level lines through it.
pub fn inner_point(loops: &[Vec<Vertex>]) -> Option<Point> {
    let scan = Scan::of(loops, Point::ORIGIN, 0.0);
    for part in [0.5, 0.31, 0.69, 0.17, 0.83] {
        let y = scan.low + part * (scan.high - scan.low);
        let across = scan.cross(y);
        let widest = across.chunks_exact(2).max_by(|x, y| (x[1] - x[0]).total_cmp(&(y[1] - y[0])));
        if let Some(pair) = widest.filter(|pair| pair[1] > pair[0]) {
            return Some(Point::new((pair[0] + pair[1]) / 2.0, y));
        }
    }
    None
}

/// How many lines a ruling of the area at `angle`, `spacing` apart, takes.
pub fn lines_across(loops: &[Vec<Vertex>], origin: Point, angle: f64, spacing: f64) -> f64 {
    let scan = Scan::of(loops, origin, angle);
    if scan.high < scan.low || !(spacing > 0.0) { 0.0 } else { ((scan.high - scan.low) / spacing).floor() + 1.0 }
}

/// The lines a hatch is ruled with: those of the lines `spacing` apart at
/// `angle`, one of them through `origin`, that lie in the area, each cut
/// to the stretches of it that do. Nothing for a solid fill.
pub fn strokes(loops: &[Vec<Vertex>], fill: Fill, origin: Point) -> Vec<(Point, Point)> {
    let Fill::Lines { angle, spacing } = fill else { return Vec::new() };
    if !(spacing > 0.0) {
        return Vec::new();
    }
    let scan = Scan::of(loops, origin, angle);
    if scan.high < scan.low {
        return Vec::new();
    }
    // Every so many lines only, when there would be too many to draw.
    let step = spacing * ((scan.high - scan.low) / spacing / MOST_LINES).ceil().max(1.0);
    let (sin, cos) = sin_cos_deg(angle);
    let back = |x: f64, y: f64| {
        let (x, y) = (x - origin.x, y - origin.y);
        Point::new(origin.x + x * cos - y * sin, origin.y + x * sin + y * cos)
    };
    let mut lines = Vec::new();
    let mut nth = ((scan.low - origin.y) / step).ceil();
    while origin.y + nth * step <= scan.high {
        let y = origin.y + nth * step;
        // Stretches that follow on from each other, where the line only
        // touches a hole, are one stretch.
        let mut stretches: Vec<(f64, f64)> = Vec::new();
        for pair in scan.cross(y).chunks_exact(2) {
            match stretches.last_mut() {
                Some(last) if pair[0] <= last.1 => last.1 = last.1.max(pair[1]),
                _ => stretches.push((pair[0], pair[1])),
            }
        }
        lines.extend(stretches.iter().filter(|(from, to)| to > from).map(|&(from, to)| (back(from, y), back(to, y))));
        nth += 1.0;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vertex> {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].iter().map(|&(x, y)| Vertex { p: p(x, y), bulge: 0.0 }).collect()
    }

    /// A circle, clockwise as the outline of a hole runs.
    fn hole(cx: f64, cy: f64, r: f64) -> Vec<Vertex> {
        vec![Vertex { p: p(cx + r, cy), bulge: -1.0 }, Vertex { p: p(cx - r, cy), bulge: -1.0 }]
    }

    #[test]
    fn a_level_line_crosses_straight_and_round_sides() {
        let loops = vec![square(0.0, 0.0, 40.0, 20.0), hole(20.0, 10.0, 5.0)];
        let scan = Scan::of(&loops, Point::ORIGIN, 0.0);
        assert_eq!((scan.low, scan.high), (0.0, 20.0));
        // through the middle of the hole: in, out at the hole, in again, out
        assert_eq!(scan.cross(10.0), [0.0, 15.0, 25.0, 40.0]);
        // 3 above the middle the hole is 8 wide
        assert_eq!(scan.cross(13.0), [0.0, 16.0, 24.0, 40.0]);
        // clear of the hole
        assert_eq!(scan.cross(17.0), [0.0, 40.0]);
        // a line that only touches the hole does not go into it: at the top
        // it is not crossed, at the bottom in and out on the one spot
        assert_eq!(scan.cross(15.0), [0.0, 40.0]);
        assert_eq!(scan.cross(5.0), [0.0, 20.0, 20.0, 40.0]);
        // outside the outline altogether
        assert_eq!(scan.cross(25.0), [0.0; 0]);
    }

    #[test]
    fn a_point_is_inside_the_outline_and_outside_its_holes() {
        let loops = vec![square(0.0, 0.0, 40.0, 20.0), hole(20.0, 10.0, 5.0)];
        assert!(inside(&loops, p(5.0, 5.0)));
        assert!(inside(&loops, p(26.0, 10.0)));
        assert!(!inside(&loops, p(20.0, 10.0)));
        assert!(!inside(&loops, p(23.0, 13.0)));
        assert!(!inside(&loops, p(45.0, 5.0)));
        assert!(!inside(&loops, p(5.0, 25.0)));
        let within = inner_point(&loops).unwrap();
        assert!(inside(&loops, within), "{within:?}");
    }

    #[test]
    fn the_area_is_the_outline_less_its_holes() {
        let loops = vec![square(0.0, 0.0, 40.0, 20.0), hole(20.0, 10.0, 5.0)];
        assert!((area(&loops) - (800.0 - std::f64::consts::PI * 25.0)).abs() < 1e-9);
        assert_eq!(holes(&loops), 1);
        let b = bounds(&loops).unwrap();
        assert_eq!((b.min, b.max), (p(0.0, 0.0), p(40.0, 20.0)));
    }

    #[test]
    fn level_lines_are_ruled_across_the_area_and_stop_at_a_hole() {
        let loops = vec![square(0.0, 0.0, 40.0, 20.0), hole(20.0, 10.0, 5.0)];
        let fill = Fill::Lines { angle: 0.0, spacing: 5.0 };
        let lines = strokes(&loops, fill, p(0.0, 0.0));
        // at 0, 5, 10 and 15: the one at 20 would lie on the top edge, and
        // the ones at 5 and 15 only touch the hole
        assert_eq!(
            lines,
            [
                (p(0.0, 0.0), p(40.0, 0.0)),
                (p(0.0, 5.0), p(40.0, 5.0)),
                (p(0.0, 10.0), p(15.0, 10.0)),
                (p(25.0, 10.0), p(40.0, 10.0)),
                (p(0.0, 15.0), p(40.0, 15.0)),
            ]
        );
        // the lines go through the origin of the hatch: from 2.5 they are at 2.5, 7.5 ...
        let shifted = strokes(&loops, fill, p(0.0, 2.5));
        assert_eq!(shifted.len(), 6);
        assert_eq!(shifted[0], (p(0.0, 2.5), p(40.0, 2.5)));
        assert_eq!(lines_across(&loops, p(0.0, 0.0), 0.0, 5.0), 5.0);
        assert!(strokes(&loops, Fill::Solid, p(0.0, 0.0)).is_empty());
    }

    #[test]
    fn slanted_lines_are_as_far_apart_as_the_spacing_says_and_end_on_the_outline() {
        let loops = vec![square(0.0, 0.0, 40.0, 20.0)];
        let lines = strokes(&loops, Fill::Lines { angle: 45.0, spacing: 2.0 }, p(0.0, 0.0));
        let on_edge = |q: Point| {
            let near = |v: f64, edge: f64| (v - edge).abs() < 1e-9;
            near(q.x, 0.0) || near(q.x, 40.0) || near(q.y, 0.0) || near(q.y, 20.0)
        };
        assert!(lines.len() > 20);
        for (from, to) in &lines {
            assert!(on_edge(*from) && on_edge(*to), "{from:?} {to:?}");
            // each rises as much as it runs
            assert!(((to.y - from.y) - (to.x - from.x)).abs() < 1e-9);
        }
        // square to the lines, each is 2 further on than the one before:
        // x - y goes down by 2 times the root of 2
        let offs: Vec<f64> = lines.iter().map(|(from, _)| from.x - from.y).collect();
        for pair in offs.windows(2) {
            assert!((pair[0] - pair[1] - 2.0 * std::f64::consts::SQRT_2).abs() < 1e-9, "{pair:?}");
        }
        // upright lines, exactly: the turn by 90 degrees has no rounding in it
        let upright = strokes(&loops, Fill::Lines { angle: 90.0, spacing: 10.0 }, p(0.0, 0.0));
        assert_eq!(upright[1], (p(30.0, 0.0), p(30.0, 20.0)));
    }

    #[test]
    fn a_ruling_too_fine_to_draw_is_drawn_with_fewer_lines() {
        let loops = vec![square(0.0, 0.0, 10.0, 100000.0)];
        let lines = strokes(&loops, Fill::Lines { angle: 0.0, spacing: 1.0 }, p(0.0, 0.0));
        assert!(lines.len() as f64 <= MOST_LINES + 1.0 && lines.len() > 1000, "{}", lines.len());
    }
}
