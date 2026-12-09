//! Dimensions: a distance between two points, the radius or diameter of a
//! circle or an arc, or the angle between two lines, written beside the shape.
//!
//! A dimension is two measured points, a point its dimension line goes
//! through, and what it measures between the two: how far apart they are
//! across (`Level`), up (`Upright`), or along the line from one to the other
//! (`Aligned`). The number is not kept. It is worked out from the two points
//! whenever it is drawn or listed, so it cannot differ from them.
//!
//! What is drawn is worked out here, in drawing units, as plain segments:
//! an extension line from each point to the dimension line, the dimension
//! line with an arrowhead at each end, and the number in strokes above its
//! middle. Picking, selection boxes, `zoom extents` and the window all use
//! these same segments.
//!
//! A radius or a diameter is a centre, a radius and the place of its text
//! (`round_layout`): the radius is that of the circle or arc it is attached
//! to, copied whenever that changes. An angle is two lines, each by two
//! points, the place of its arc, and for each line which way from the
//! corner the angle lies along it (`angle_layout`): that is what says which
//! of the four angles between two lines is meant, however they turn later.

use crate::dimstyle::Style;
use crate::exact::total;
use crate::geom::{Bounds, Point, angle_in_sweep, dist_to_segment};
use crate::intersect::crossing;
use crate::stroke::{width as text_width, write};

/// What a dimension measures between its two points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
    /// How far apart they are along X; the dimension line is level.
    Level,
    /// How far apart they are along Y; the dimension line is upright.
    Upright,
    /// How far apart they are; the dimension line runs the way they lie.
    Aligned,
}

impl Measure {
    pub fn name(self) -> &'static str {
        match self {
            Measure::Level => "level",
            Measure::Upright => "upright",
            Measure::Aligned => "aligned",
        }
    }
}

/// How far from its point an extension line begins, and how far past the
/// dimension line it runs. The size of the arrowheads, the height of the
/// text and its distance from the dimension line are the style's.
const EXT_GAP: f64 = 1.0;
const EXT_PAST: f64 = 1.5;

/// The distance a dimension of this kind shows between `a` and `b`. Across
/// and up it is a difference of two stored numbers, worked out in decimal
/// on the numbers as `list` shows them, so 0.3 less 0.1 is 0.2.
pub fn measure(a: Point, b: Point, kind: Measure) -> f64 {
    match kind {
        Measure::Level => total(&[(b.x, 1), (a.x, -1)]).abs(),
        Measure::Upright => total(&[(b.y, 1), (a.y, -1)]).abs(),
        Measure::Aligned => a.dist(b),
    }
}

/// The number a dimension shows: the distance as its style writes it.
/// The distance itself is not rounded: only what is written here is.
pub fn text(a: Point, b: Point, kind: Measure, style: &Style) -> String {
    style.length(measure(a, b, kind))
}

/// Where the dimension line of a dimension through `at` begins and ends:
/// the feet of `a` and `b` on it. A coordinate that is only carried over is
/// copied, so a level dimension line has one Y from end to end.
pub fn feet(a: Point, b: Point, at: Point, kind: Measure) -> (Point, Point) {
    let level = (Point::new(a.x, at.y), Point::new(b.x, at.y));
    let upright = (Point::new(at.x, a.y), Point::new(at.x, b.y));
    match kind {
        Measure::Level => level,
        Measure::Upright => upright,
        Measure::Aligned if a.y == b.y => level,
        Measure::Aligned if a.x == b.x => upright,
        Measure::Aligned => {
            // How far `at` is from the line through the two points, square
            // to it, times the length of that line.
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let across = (at.y - a.y) * dx - (at.x - a.x) * dy;
            let squared = dx * dx + dy * dy;
            let over = Point::new(-dy * across / squared, dx * across / squared);
            (Point::new(a.x + over.x, a.y + over.y), Point::new(b.x + over.x, b.y + over.y))
        }
    }
}

/// Which way a linear dimension measures when it has not been told: level
/// if the dimension line is put above or below the two points, upright if
/// it is put beside them. `at` is further outside their box one way than
/// the other; inside it, the longer side of the box decides. Two points
/// that are level with each other can only be measured across, and two
/// straight above each other only up, wherever the line is put.
pub fn across_or_up(a: Point, b: Point, at: Point) -> Measure {
    let span = Bounds::of(a, b);
    let out_x = (span.min.x - at.x).max(at.x - span.max.x).max(0.0);
    let out_y = (span.min.y - at.y).max(at.y - span.max.y).max(0.0);
    let level = if span.width() == 0.0 || span.height() == 0.0 {
        // Straight above each other there is nothing to measure across.
        span.height() == 0.0
    } else if out_x == out_y {
        span.width() >= span.height()
    } else {
        out_y > out_x
    };
    if level { Measure::Level } else { Measure::Upright }
}

/// Everything a dimension is drawn with.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The dimension line, from the foot of the first point to that of the
    /// second.
    pub line: (Point, Point),
    /// The extension lines, the dimension line with any tails outside
    /// it, the arrowheads and the strokes of the number.
    pub strokes: Vec<(Point, Point)>,
    /// The four corners of the box the number is written in.
    pub text_box: [Point; 4],
    /// The number.
    pub text: String,
    /// The middle of the dimension line, or of the arc of an angle; the
    /// place of the text of a radius or a diameter.
    mid: Point,
}

impl Layout {
    /// The middle of the dimension line: where the number is, and what
    /// says whether a box holds the dimension line.
    pub fn middle(&self) -> Point {
        self.mid
    }

    /// How far `p` is from the nearest stroke; nothing if it is on the
    /// number.
    pub fn distance_to(&self, p: Point) -> f64 {
        let [o, along, _, up] = self.text_box;
        let on_side = |from: Point, to: Point| {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let t = (p.x - from.x) * dx + (p.y - from.y) * dy;
            t >= 0.0 && t <= dx * dx + dy * dy
        };
        if o != along && o != up && on_side(o, along) && on_side(o, up) {
            return 0.0;
        }
        self.strokes.iter().map(|&(a, b)| dist_to_segment(p, a, b)).fold(f64::INFINITY, f64::min)
    }

    pub fn bounds(&self) -> Bounds {
        let ends = self.strokes.iter().flat_map(|&(a, b)| [a, b]).chain(self.text_box);
        ends.map(|p| Bounds::of(p, p)).reduce(Bounds::union).unwrap_or(Bounds::of(self.line.0, self.line.1))
    }
}

/// What a dimension of `a` and `b` with its line through `at` is drawn
/// with, in the style `style`.
pub fn layout(a: Point, b: Point, at: Point, kind: Measure, style: &Style) -> Layout {
    let (fa, fb) = feet(a, b, at, kind);
    let text = text(a, b, kind, style);
    let arrow = style.arrow;
    let mut strokes = Vec::new();

    // The way the dimension line runs, and the way the number is read:
    // left to right, or upwards on an upright line.
    let run = unit(fa, fb).unwrap_or(match kind {
        Measure::Upright => Point::new(0.0, 1.0),
        _ => Point::new(1.0, 0.0),
    });
    let read = readable(run);
    let above = Point::new(-read.y, read.x);

    // An extension line from just off each point to just past the
    // dimension line; none for a point the dimension line goes through.
    for (p, foot) in [(a, fa), (b, fb)] {
        if let Some(dir) = unit(p, foot) {
            let from = if p.dist(foot) > EXT_GAP { off(p, dir, EXT_GAP) } else { foot };
            strokes.push((from, off(foot, dir, EXT_PAST)));
        }
    }

    // The arrowheads point outwards from between the two feet, or inwards
    // from outside them when there is no room between for both.
    let length = fa.dist(fb);
    let inside = length >= 3.0 * arrow;
    let back = |tip: Point, outward: Point| off(tip, outward, if inside { -arrow } else { arrow });
    if inside {
        strokes.push((fa, fb));
    } else {
        strokes.push((off(fa, run, -2.0 * arrow), off(fb, run, 2.0 * arrow)));
    }
    for (tip, outward) in [(fa, Point::new(-run.x, -run.y)), (fb, run)] {
        let base = back(tip, outward);
        let (left, right) = (off(base, above, style.arrow_half()), off(base, above, -style.arrow_half()));
        strokes.extend([(tip, left), (left, right), (right, tip)]);
    }

    // The number, centred over the middle of the dimension line.
    let middle = Point::new((fa.x + fb.x) / 2.0, (fa.y + fb.y) / 2.0);
    let origin = off(off(middle, above, style.gap), read, -text_width(&text, style.height) / 2.0);
    let text_box = write(&text, origin, read, style.height, &mut strokes);
    Layout { line: (fa, fb), strokes, text_box, text, mid: middle }
}

fn off(p: Point, dir: Point, by: f64) -> Point {
    Point::new(p.x + dir.x * by, p.y + dir.y * by)
}

/// The direction of length 1 from `from` to `to`, if they are apart.
fn unit(from: Point, to: Point) -> Option<Point> {
    let d = from.dist(to);
    (d > 0.0).then(|| Point::new((to.x - from.x) / d, (to.y - from.y) / d))
}

/// `dir`, or the opposite way if that is the way that reads from the left,
/// or from below when it is upright.
fn readable(dir: Point) -> Point {
    if dir.x < 0.0 || (dir.x == 0.0 && dir.y < 0.0) { Point::new(-dir.x, -dir.y) } else { dir }
}

/// Adds an arrowhead with its tip on `tip` and the middle of its back,
/// which is `half` wide each way, on `base`.
fn arrowhead(tip: Point, base: Point, half: f64, strokes: &mut Vec<(Point, Point)>) {
    let Some(along) = unit(base, tip) else { return };
    let across = Point::new(-along.y, along.x);
    let (left, right) = (off(base, across, half), off(base, across, -half));
    strokes.extend([(tip, left), (left, right), (right, tip)]);
}

/// Adds the arc about `center` from angle `from` on through `span` degrees
/// (backwards for a negative span), as short straight strokes.
fn arc_strokes(center: Point, radius: f64, from: f64, span: f64, strokes: &mut Vec<(Point, Point)>) {
    let steps = (span.abs() / 3.0).ceil().max(1.0) as usize;
    let at = |step: usize| center.polar(radius, from + span * step as f64 / steps as f64);
    strokes.extend((0..steps).map(|step| (at(step), at(step + 1))));
}

/// What a radius dimension shows, or with `across` a diameter: the number
/// as its style writes it after an R or the diameter sign.
pub fn round_text(radius: f64, across: bool, style: &Style) -> String {
    if across { format!("\u{d8}{}", style.length(2.0 * radius)) } else { format!("R{}", style.length(radius)) }
}

/// What a radius dimension is drawn with, or with `across` a diameter, of
/// the circle about `center` with its text at `at`.
///
/// The line lies along the way from the centre to the text. A radius is
/// drawn from the centre to the circle when the text is inside it, and from
/// the circle to the text when it is outside, with an arrowhead on the
/// circle; a diameter goes right across, with an arrowhead on each side.
/// Where there is no room inside for the arrowheads they point inwards
/// from outside. `sweep` is the two angles an arc runs between,
/// counterclockwise; where the line meets the circle past an end of the
/// arc, the arc is carried on to there, as an extension line is.
pub fn round_layout(center: Point, radius: f64, at: Point, across: bool, sweep: Option<(f64, f64)>, style: &Style) -> Layout {
    let text = round_text(radius, across, style);
    let wide = text_width(&text, style.height);
    let arrow = style.arrow;
    let out = unit(center, at).unwrap_or(Point::new(1.0, 0.0));
    let far_out = center.dist(at);
    let outside = far_out > radius;
    // Everything is on one line through the centre: how far along it, outwards.
    let on = |along: f64| off(center, out, along);
    let heads_out = if across { 2.0 * radius < 3.0 * arrow } else { outside || radius < 2.0 * arrow };
    let tail = if heads_out { 2.0 * arrow } else { 0.0 };
    let begin = if across { -radius - tail } else if outside { radius } else { 0.0 };
    let mut end = radius + tail;
    if outside {
        end = end.max(far_out + wide / 2.0);
    }
    let mut strokes = vec![(on(begin), on(end))];
    let back = if heads_out { arrow } else { -arrow };
    arrowhead(on(radius), on(radius + back), style.arrow_half(), &mut strokes);
    if across {
        arrowhead(on(-radius), on(-radius - back), style.arrow_half(), &mut strokes);
    }
    if let Some((start, finish)) = sweep {
        let toward = center.angle_to(at);
        let points = if across { vec![toward, (toward + 180.0).rem_euclid(360.0)] } else { vec![toward] };
        let (gap, past) = ((EXT_GAP / radius).to_degrees(), (EXT_PAST / radius).to_degrees());
        for deg in points.into_iter().filter(|deg| radius > 0.0 && !angle_in_sweep(*deg, start, finish)) {
            // The short way round, from whichever end of the arc is nearer.
            let (after, before) = ((deg - finish).rem_euclid(360.0), (start - deg).rem_euclid(360.0));
            let (from, span) = if after <= before { (finish, after) } else { (start, -before) };
            let gap = if span.abs() > gap { gap * span.signum() } else { 0.0 };
            arc_strokes(center, radius, from + gap, span - gap + past * span.signum(), &mut strokes);
        }
    }
    let read = readable(out);
    let above = Point::new(-read.y, read.x);
    let origin = off(off(at, above, style.gap), read, -wide / 2.0);
    let text_box = write(&text, origin, read, style.height, &mut strokes);
    Layout { line: (on(begin), on(radius)), strokes, text_box, text, mid: at }
}

/// Where the two lines of an angle meet: its corner. Nothing if they are
/// parallel. Two lines given from one and the same point meet there.
pub fn corner(legs: [[Point; 2]; 2]) -> Option<Point> {
    let [[a, b], [c, d]] = legs;
    let met = crossing(a, b, c, d)?;
    Some(if a == c { a } else { met })
}

/// The direction, in degrees, in which the angle lies along line `nth`
/// from the corner: from its first point to its second, or the other way.
fn heading(legs: [[Point; 2]; 2], back: [bool; 2], nth: usize) -> f64 {
    let deg = legs[nth][0].angle_to(legs[nth][1]);
    if back[nth] { (deg + 180.0).rem_euclid(360.0) } else { deg }
}

/// The angle between the two lines, in degrees, from 0 to 180: between the
/// two ways from the corner that `back` says.
pub fn angle(legs: [[Point; 2]; 2], back: [bool; 2]) -> f64 {
    let turn = (heading(legs, back, 1) - heading(legs, back, 0)).rem_euclid(360.0);
    if turn > 180.0 { 360.0 - turn } else { turn }
}

/// What an angle dimension shows: the angle as its style writes it, with
/// a degree sign.
pub fn angle_text(legs: [[Point; 2]; 2], back: [bool; 2], style: &Style) -> String {
    style.degrees(angle(legs, back))
}

/// Which of the four angles between two lines the point `at` is in: for
/// each line, whether the angle lies from the corner the way from its
/// second point to its first, not from its first to its second. Nothing if
/// the lines are parallel, or `at` is on one of them or its continuation,
/// where two of the angles meet.
pub fn sector(legs: [[Point; 2]; 2], at: Point) -> Option<[bool; 2]> {
    let v = corner(legs)?;
    let way = |leg: [Point; 2]| (leg[1].x - leg[0].x, leg[1].y - leg[0].y);
    let ((ux, uy), (vx, vy), (wx, wy)) = (way(legs[0]), way(legs[1]), (at.x - v.x, at.y - v.y));
    // `at` is the corner and so much of the first way and so much of the second.
    let cross = ux * vy - uy * vx;
    let (first, second) = ((wx * vy - wy * vx) / cross, (ux * wy - uy * wx) / cross);
    let long = wx.hypot(wy);
    let on_line = |part: f64, length: f64| !(part.abs() * length > 1e-12 * long);
    if long == 0.0 || on_line(first, ux.hypot(uy)) || on_line(second, vx.hypot(vy)) {
        return None;
    }
    Some([first < 0.0, second < 0.0])
}

/// The angles the arc of an angle dimension runs between: where it begins
/// and how far it goes on counterclockwise, in degrees, and whether it is
/// the first line it begins on.
pub fn arc_of(legs: [[Point; 2]; 2], back: [bool; 2]) -> (f64, f64, bool) {
    let (first, second) = (heading(legs, back, 0), heading(legs, back, 1));
    let turn = (second - first).rem_euclid(360.0);
    if turn > 180.0 { (second, 360.0 - turn, false) } else { (first, turn, true) }
}

/// How far round its arc the place `at` of an angle dimension is: 0 on the
/// first line and 1 on the second, a half if it is outside the angle. With
/// how far it is from the corner. Nothing if the lines are parallel.
pub fn place_in_angle(legs: [[Point; 2]; 2], back: [bool; 2], at: Point) -> Option<(f64, f64)> {
    let v = corner(legs)?;
    let (from, span, first) = arc_of(legs, back);
    let round = (v.angle_to(at) - from).rem_euclid(360.0);
    let part = if span > 0.0 && round <= span { round / span } else { 0.5 };
    // Counted from the first line, whichever of the two the arc begins on.
    Some((if first { part } else { 1.0 - part }, v.dist(at)))
}

/// The point `far` from the corner of the angle and `part` of the way
/// round from its first line to its second. Nothing if they are parallel.
pub fn placed_in_angle(legs: [[Point; 2]; 2], back: [bool; 2], part: f64, far: f64) -> Option<Point> {
    let v = corner(legs)?;
    let (from, span, first) = arc_of(legs, back);
    Some(v.polar(far, from + span * if first { part } else { 1.0 - part }))
}

/// What an angle dimension is drawn with: an arc about the corner of the
/// two lines, through `at`, from the one line to the other, with an
/// arrowhead at each end and the angle written outside its middle. A line
/// that does not reach the arc gets an extension line to it.
///
/// Two lines that are parallel have no corner to draw an arc about: there
/// is the number alone, at `at`.
pub fn angle_layout(legs: [[Point; 2]; 2], back: [bool; 2], at: Point, style: &Style) -> Layout {
    let text = angle_text(legs, back, style);
    let wide = text_width(&text, style.height);
    let arrow = style.arrow;
    let mut strokes = Vec::new();
    let v = match corner(legs) {
        Some(v) if v != at => v,
        _ => {
            let read = Point::new(1.0, 0.0);
            let text_box = write(&text, off(at, read, -wide / 2.0), read, style.height, &mut strokes);
            return Layout { line: (at, at), strokes, text_box, text, mid: at };
        }
    };
    let far = v.dist(at);
    let (from, span, first) = arc_of(legs, back);
    let ends = (v.polar(far, from), v.polar(far, from + span));

    // An extension line from the nearer end of each line to its end of the
    // arc, unless the line itself is there.
    for (nth, leg) in legs.iter().enumerate() {
        let end = if (nth == 0) == first { ends.0 } else { ends.1 };
        let (dx, dy) = (leg[1].x - leg[0].x, leg[1].y - leg[0].y);
        let along = ((end.x - leg[0].x) * dx + (end.y - leg[0].y) * dy) / (dx * dx + dy * dy);
        if along.is_finite() && (-1e-9..=1.0 + 1e-9).contains(&along) {
            continue;
        }
        let near = if along < 0.0 { leg[0] } else { leg[1] };
        if let Some(dir) = unit(near, end) {
            let begin = if near.dist(end) > EXT_GAP { off(near, dir, EXT_GAP) } else { end };
            strokes.push((begin, off(end, dir, EXT_PAST)));
        }
    }

    // The arrowheads point outwards from inside the angle, or inwards from
    // outside it when the arc is too short for both.
    let head = (arrow / far).to_degrees().min(60.0);
    let inside = far * span.to_radians() >= 3.0 * arrow;
    if inside {
        arc_strokes(v, far, from, span, &mut strokes);
    } else {
        arc_strokes(v, far, from - 2.0 * head, span + 4.0 * head, &mut strokes);
    }
    let back_by = if inside { head } else { -head };
    arrowhead(ends.0, v.polar(far, from + back_by), style.arrow_half(), &mut strokes);
    arrowhead(ends.1, v.polar(far, from + span - back_by), style.arrow_half(), &mut strokes);

    // The number, outside the middle of the arc, along it.
    let middle = from + span / 2.0;
    let mid = v.polar(far, middle);
    let out = unit(v, mid).unwrap_or(Point::new(1.0, 0.0));
    let read = readable(Point::new(-out.y, out.x));
    let above = Point::new(-read.y, read.x);
    let outwards = above.x * out.x + above.y * out.y > 0.0;
    let foot = far + style.gap + if outwards { 0.0 } else { style.height };
    let text_box = write(&text, off(off(v, out, foot), read, -wide / 2.0), read, style.height, &mut strokes);
    Layout { line: ends, strokes, text_box, text, mid }
}

/// Where the note of a leader through `points` is written from: the left
/// end of its baseline. It is level, beside the last point with the gap of
/// the style between them and with the middle of its capitals on the level
/// of that point: to the right of the point when the leader comes to it
/// from the left, or straight from above or below, and to the left of it,
/// ending there, when the leader comes from the right.
pub fn leader_text_at(points: &[Point], text: &str, style: &Style) -> Point {
    let end = points.last().copied().unwrap_or(Point::ORIGIN);
    let from_right = points.iter().rev().skip(1).find(|p| p.x != end.x).is_some_and(|p| p.x > end.x);
    let x = if from_right { end.x - style.gap - text_width(text, style.height) } else { end.x + style.gap };
    Point::new(x, end.y - style.height / 2.0)
}

/// What a leader is drawn with: the line from its arrow point, the first
/// of `points`, through each of the others, an arrowhead of the style's
/// size on the arrow point that lies back along the line, and the note
/// `text` at the style's height beside the last point (`leader_text_at`).
pub fn leader_layout(points: &[Point], text: &str, style: &Style) -> Layout {
    let tip = points.first().copied().unwrap_or(Point::ORIGIN);
    let end = points.last().copied().unwrap_or(tip);
    let mut strokes: Vec<(Point, Point)> = points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if let Some(back) = points.iter().find(|p| **p != tip).and_then(|p| unit(tip, *p)) {
        arrowhead(tip, off(tip, back, style.arrow), style.arrow_half(), &mut strokes);
    }
    let text_box = write(text, leader_text_at(points, text, style), Point::new(1.0, 0.0), style.height, &mut strokes);
    Layout { line: (tip, points.get(1).copied().unwrap_or(tip)), strokes, text_box, text: text.to_string(), mid: end }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The style every dimension had before there were styles.
    const S: &Style = &Style::STANDARD;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn the_number_is_the_distance_across_up_or_along() {
        let (a, b) = (p(10.0, 20.0), p(40.0, 60.0));
        assert_eq!(text(a, b, Measure::Level, S), "30");
        assert_eq!(text(a, b, Measure::Upright, S), "40");
        assert_eq!(text(a, b, Measure::Aligned, S), "50");
        // either way round
        assert_eq!(text(b, a, Measure::Level, S), "30");
        // worked out in decimal: stored, 0.3 less 0.1 is 0.19999999999999998
        assert_eq!(measure(p(0.1, 0.0), p(0.3, 0.0), Measure::Level), 0.2);
        assert_eq!(text(p(0.0, 0.0), p(12.7, 0.0), Measure::Level, S), "12.7");
        // to 9 decimals, as `list` gives a length
        assert_eq!(text(p(0.0, 0.0), p(1.0, 1.0), Measure::Aligned, S), "1.414213562");
    }

    #[test]
    fn the_dimension_line_runs_between_the_feet_of_the_two_points() {
        let (a, b) = (p(0.0, 0.0), p(200.0, 120.0));
        assert_eq!(feet(a, b, p(77.0, -20.0), Measure::Level), (p(0.0, -20.0), p(200.0, -20.0)));
        assert_eq!(feet(a, b, p(220.0, 3.0), Measure::Upright), (p(220.0, 0.0), p(220.0, 120.0)));
        // aligned: beside a 3-4-5 line, 10 to its left
        let (fa, fb) = feet(p(0.0, 0.0), p(30.0, 40.0), p(-8.0, 6.0), Measure::Aligned);
        assert_eq!((fa, fb), (p(-8.0, 6.0), p(22.0, 46.0)));
        // aligned between points that are level is a level dimension
        assert_eq!(feet(p(0.0, 5.0), p(50.0, 5.0), p(20.0, 30.0), Measure::Aligned), (p(0.0, 30.0), p(50.0, 30.0)));
    }

    #[test]
    fn above_or_below_measures_across_and_beside_measures_up() {
        let (a, b) = (p(0.0, 0.0), p(200.0, 120.0));
        assert_eq!(across_or_up(a, b, p(100.0, -20.0)), Measure::Level);
        assert_eq!(across_or_up(a, b, p(100.0, 150.0)), Measure::Level);
        assert_eq!(across_or_up(a, b, p(220.0, 60.0)), Measure::Upright);
        assert_eq!(across_or_up(a, b, p(-30.0, 60.0)), Measure::Upright);
        // out past a corner: the way it is further out
        assert_eq!(across_or_up(a, b, p(210.0, -30.0)), Measure::Level);
        assert_eq!(across_or_up(a, b, p(240.0, -30.0)), Measure::Upright);
        // between the points: the longer side of their box
        assert_eq!(across_or_up(a, b, p(100.0, 60.0)), Measure::Level);
        assert_eq!(across_or_up(p(0.0, 0.0), p(0.0, 50.0), p(0.0, 20.0)), Measure::Upright);
        // points that are level with each other, with the line below them
        assert_eq!(across_or_up(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0)), Measure::Level);
        // and wherever else it is put: there is nothing to measure up
        assert_eq!(across_or_up(p(0.0, 0.0), p(200.0, 0.0), p(300.0, 0.0)), Measure::Level);
        assert_eq!(across_or_up(p(0.0, 0.0), p(0.0, 50.0), p(0.0, 90.0)), Measure::Upright);
    }

    #[test]
    fn the_strokes_are_extension_lines_a_dimension_line_arrowheads_and_digits() {
        let l = layout(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level, S);
        assert_eq!(l.text, "200");
        assert_eq!(l.line, (p(0.0, -20.0), p(200.0, -20.0)));
        assert_eq!(l.middle(), p(100.0, -20.0));
        // extension lines start 1 off the point and run 1.5 past the line
        assert_eq!(l.strokes[0], (p(0.0, -1.0), p(0.0, -21.5)));
        assert_eq!(l.strokes[1], (p(200.0, -1.0), p(200.0, -21.5)));
        assert_eq!(l.strokes[2], l.line);
        // an arrowhead with its tip on each foot, pointing outwards
        assert_eq!(l.strokes[3], (p(0.0, -20.0), p(3.0, -19.5)));
        assert_eq!(l.strokes[6], (p(200.0, -20.0), p(197.0, -19.5)));
        // the number sits over the middle, above the line, 3.5 high
        let [low, right, top, _] = l.text_box;
        assert_eq!((low.x + right.x) / 2.0, 100.0);
        assert_eq!((low.y, top.y), (-19.0, -15.5));
        let digits = &l.strokes[9..];
        assert!(!digits.is_empty());
        for (from, to) in digits {
            for q in [from, to] {
                assert!(q.x >= low.x - 1e-12 && q.x <= right.x + 1e-12 && q.y >= low.y - 1e-12 && q.y <= top.y + 1e-12, "{q:?}");
            }
        }
    }

    #[test]
    fn an_upright_number_reads_upwards_on_the_left_of_its_line() {
        let l = layout(p(200.0, 0.0), p(200.0, 120.0), p(220.0, 60.0), Measure::Upright, S);
        assert_eq!(l.text, "120");
        let [low, along, _, up] = l.text_box;
        assert_eq!(low.x, 219.0);
        assert_eq!(up.x, 215.5);
        assert!(along.y > low.y);
        // the same whichever point is given first
        let turned = layout(p(200.0, 120.0), p(200.0, 0.0), p(220.0, 60.0), Measure::Upright, S);
        assert_eq!(turned.text_box, l.text_box);
    }

    #[test]
    fn a_short_dimension_has_its_arrowheads_outside() {
        let l = layout(p(0.0, 0.0), p(4.0, 0.0), p(2.0, 10.0), Measure::Level, S);
        assert_eq!(l.text, "4");
        // tails beyond the feet, and heads whose backs are outside them
        assert_eq!(l.strokes[2], (p(-6.0, 10.0), p(10.0, 10.0)));
        assert_eq!(l.strokes[3], (p(0.0, 10.0), p(-3.0, 10.5)));
        assert_eq!(l.strokes[6], (p(4.0, 10.0), p(7.0, 10.5)));
    }

    #[test]
    fn pointing_at_any_stroke_or_at_the_number_finds_the_dimension() {
        let l = layout(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level, S);
        assert_eq!(l.distance_to(p(50.0, -20.0)), 0.0);
        assert_eq!(l.distance_to(p(50.0, -23.0)), 3.0);
        assert_eq!(l.distance_to(p(0.0, -10.0)), 0.0);
        // inside the box of the number, between its strokes
        assert_eq!(l.distance_to(p(100.0, -17.0)), 0.0);
        let b = l.bounds();
        assert_eq!((b.min, b.max), (p(0.0, -21.5), p(200.0, -1.0)));
    }

    #[test]
    fn every_character_a_number_can_have_is_drawn() {
        for c in "0123456789.-/\"R\u{d8}\u{b0}".chars() {
            let mut strokes = Vec::new();
            let [o, along, _, up] = write(&c.to_string(), p(0.0, 0.0), p(1.0, 0.0), 6.0, &mut strokes);
            assert!(!strokes.is_empty() && along.x > 0.0 && (o, up) == (p(0.0, 0.0), p(0.0, 6.0)), "{c}");
            for q in strokes.iter().flat_map(|&(from, to)| [from, to]) {
                assert!((0.0..=4.0).contains(&q.x) && (0.0..=6.0).contains(&q.y), "{c}: {q:?}");
            }
        }
    }

    #[test]
    fn a_radius_reads_r_and_a_diameter_the_diameter_sign() {
        assert_eq!(round_text(15.0, false, S), "R15");
        assert_eq!(round_text(15.0, true, S), "\u{d8}30");
        assert_eq!(round_text(0.05, true, S), "\u{d8}0.1");
        // to 9 decimals: a radius worked out from the ends of an arc side
        assert_eq!(round_text(4.000000000000001, false, S), "R4");
        assert_eq!(round_text(12.7, false, S), "R12.7");
    }

    #[test]
    fn a_radius_with_its_text_outside_runs_from_the_circle_to_the_text() {
        let l = round_layout(p(0.0, 0.0), 10.0, p(30.0, 0.0), false, None, S);
        assert_eq!(l.text, "R10");
        assert_eq!(l.middle(), p(30.0, 0.0));
        // from the circle to the far end of the text, which is centred on the place given
        let [low, right, top, _] = l.text_box;
        assert_eq!((low.x + right.x) / 2.0, 30.0);
        assert_eq!((low.y, top.y), (1.0, 4.5));
        assert_eq!(l.strokes[0], (p(10.0, 0.0), p(right.x, 0.0)));
        // an arrowhead on the circle, pointing at the centre from outside
        assert_eq!(l.strokes[1], (p(10.0, 0.0), p(13.0, -0.5)));
        assert_eq!(l.strokes[2], (p(13.0, -0.5), p(13.0, 0.5)));
        assert_eq!(l.line, (p(10.0, 0.0), p(10.0, 0.0)));
        // to the left of the circle the text still reads from the left
        let left = round_layout(p(0.0, 0.0), 10.0, p(-30.0, 0.0), false, None, S);
        let [low, right, ..] = left.text_box;
        assert!(right.x > low.x);
        assert_eq!((low.x + right.x) / 2.0, -30.0);
        assert_eq!(left.strokes[0], (p(-10.0, 0.0), p(low.x, 0.0)));
    }

    #[test]
    fn a_radius_with_its_text_inside_runs_from_the_centre_to_the_circle() {
        let l = round_layout(p(100.0, 50.0), 20.0, p(100.0, 58.0), false, None, S);
        assert_eq!(l.strokes[0], (p(100.0, 50.0), p(100.0, 70.0)));
        // the arrowhead points outwards from inside
        assert_eq!(l.strokes[1].0, p(100.0, 70.0));
        assert_eq!(l.strokes[2].0.y, 67.0);
        // the text reads upwards, to the left of the line
        let [low, along, _, up] = l.text_box;
        assert!(along.y > low.y);
        assert_eq!((low.x, up.x), (99.0, 95.5));
        // a circle too small to hold the arrowhead has it outside
        let small = round_layout(p(0.0, 0.0), 4.0, p(2.0, 0.0), false, None, S);
        assert_eq!(small.strokes[0], (p(0.0, 0.0), p(10.0, 0.0)));
        assert_eq!(small.strokes[1], (p(4.0, 0.0), p(7.0, -0.5)));
    }

    #[test]
    fn a_diameter_goes_right_across_with_an_arrowhead_on_each_side() {
        let l = round_layout(p(0.0, 0.0), 10.0, p(30.0, 0.0), true, None, S);
        assert_eq!(l.text, "\u{d8}20");
        let [_, right, ..] = l.text_box;
        assert_eq!(l.strokes[0], (p(-10.0, 0.0), p(right.x, 0.0)));
        // both arrowheads inside, pointing outwards
        assert_eq!(l.strokes[1], (p(10.0, 0.0), p(7.0, 0.5)));
        assert_eq!(l.strokes[4], (p(-10.0, 0.0), p(-7.0, -0.5)));
        assert_eq!(l.line, (p(-10.0, 0.0), p(10.0, 0.0)));
        // with the text inside, the line ends on the circle
        let inside = round_layout(p(0.0, 0.0), 10.0, p(3.0, 0.0), true, None, S);
        assert_eq!(inside.strokes[0], (p(-10.0, 0.0), p(10.0, 0.0)));
        // a small hole has its arrowheads outside, with a tail on the far side
        let small = round_layout(p(0.0, 0.0), 2.5, p(-20.0, 0.0), true, None, S);
        assert_eq!(small.strokes[0].0, p(8.5, 0.0));
        assert_eq!(small.strokes[1], (p(-2.5, 0.0), p(-5.5, 0.5)));
        assert_eq!(small.strokes[4], (p(2.5, 0.0), p(5.5, -0.5)));
    }

    #[test]
    fn past_the_end_of_an_arc_the_arc_is_carried_on_to_the_arrowhead() {
        // a quarter circle from 0 to 90 degrees, with the text out at 135
        let off_arc = round_layout(p(0.0, 0.0), 20.0, p(-30.0, 30.0), false, Some((0.0, 90.0)), S);
        let on_arc = round_layout(p(0.0, 0.0), 20.0, p(30.0, 30.0), false, Some((0.0, 90.0)), S);
        let whole = round_layout(p(0.0, 0.0), 20.0, p(-30.0, 30.0), false, None, S);
        let on_circle = |l: &Layout| -> Vec<f64> {
            let strokes = l.strokes.iter().filter(|(a, b)| (a.dist(p(0.0, 0.0)) - 20.0).abs() < 1e-9 && (b.dist(p(0.0, 0.0)) - 20.0).abs() < 1e-9);
            strokes.flat_map(|(a, b)| [p(0.0, 0.0).angle_to(*a), p(0.0, 0.0).angle_to(*b)]).collect()
        };
        assert!(on_circle(&on_arc).is_empty());
        assert!(on_circle(&whole).is_empty());
        let carried = on_circle(&off_arc);
        // from 1 unit past the end of the arc to 1.5 units past the arrowhead
        let (least, most) = (carried.iter().copied().fold(f64::INFINITY, f64::min), carried.iter().copied().fold(0.0, f64::max));
        assert!((least - (90.0 + (1.0f64 / 20.0).to_degrees())).abs() < 1e-9, "{least}");
        assert!((most - (135.0 + (1.5f64 / 20.0).to_degrees())).abs() < 1e-9, "{most}");
        // the nearer end: out at 315 degrees it is carried back from the start
        let before = on_circle(&round_layout(p(0.0, 0.0), 20.0, p(30.0, -30.0), false, Some((0.0, 90.0)), S));
        assert!(before.iter().all(|deg| *deg > 300.0), "{before:?}");
        // a diameter is carried on to both of its arrowheads
        let across = on_circle(&round_layout(p(0.0, 0.0), 20.0, p(30.0, 30.0), true, Some((0.0, 90.0)), S));
        assert!(across.iter().any(|deg| (*deg - 225.0).abs() < 3.0), "{across:?}");
    }

    /// Two lines from the origin: along +X, and 30 degrees up from it.
    fn thirty() -> [[Point; 2]; 2] {
        [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 0.0).polar(100.0, 30.0)]]
    }

    #[test]
    fn two_lines_meet_in_a_corner_unless_they_are_parallel() {
        assert_eq!(corner([[p(0.0, 0.0), p(10.0, 0.0)], [p(50.0, 5.0), p(50.0, 25.0)]]), Some(p(50.0, 0.0)));
        assert_eq!(corner([[p(0.0, 0.0), p(10.0, 0.0)], [p(0.0, 5.0), p(-10.0, 5.0)]]), None);
        // in one line
        assert_eq!(corner([[p(0.0, 0.0), p(10.0, 0.0)], [p(20.0, 0.0), p(30.0, 0.0)]]), None);
        // two lines from one point meet there, to the bit
        let from = p(0.1, 0.7);
        assert_eq!(corner([[from, p(3.3, 9.1)], [from, p(-2.7, 0.3)]]), Some(from));
    }

    #[test]
    fn the_place_of_the_arc_says_which_of_the_four_angles() {
        let legs = thirty();
        let at = |deg: f64| p(0.0, 0.0).polar(40.0, deg);
        assert_eq!(sector(legs, at(15.0)), Some([false, false]));
        assert_eq!(sector(legs, at(100.0)), Some([true, false]));
        assert_eq!(sector(legs, at(195.0)), Some([true, true]));
        assert_eq!(sector(legs, at(-80.0)), Some([false, true]));
        assert_eq!(angle_text(legs, [false, false], S), "30\u{b0}");
        assert_eq!(angle_text(legs, [true, false], S), "150\u{b0}");
        assert_eq!(angle_text(legs, [true, true], S), "30\u{b0}");
        assert_eq!(angle_text(legs, [false, true], S), "150\u{b0}");
        // on one of the lines, on one carried on, or on the corner: none of them
        assert_eq!(sector(legs, p(40.0, 0.0)), None);
        assert_eq!(sector(legs, p(-40.0, 0.0)), None);
        assert_eq!(sector(legs, at(210.0)), None);
        assert_eq!(sector(legs, p(0.0, 0.0)), None);
        assert_eq!(sector([[p(0.0, 0.0), p(10.0, 0.0)], [p(0.0, 5.0), p(10.0, 5.0)]], p(5.0, 2.0)), None);
        // lines that do not reach their corner, either way round
        let apart = [[p(60.0, 0.0), p(20.0, 0.0)], [p(0.0, 30.0), p(0.0, 90.0)]];
        assert_eq!(sector(apart, p(10.0, 10.0)), Some([true, false]));
        assert_eq!(angle_text(apart, [true, false], S), "90\u{b0}");
        assert_eq!(angle(apart, [false, false]), 90.0);
        // 3-4-5
        let slope = [[p(0.0, 0.0), p(4.0, 0.0)], [p(0.0, 0.0), p(4.0, 3.0)]];
        assert_eq!(angle_text(slope, [false, false], S), "36.869897646\u{b0}");
    }

    #[test]
    fn an_angle_is_an_arc_from_line_to_line_with_the_number_outside_it() {
        let legs = [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]];
        let l = angle_layout(legs, [false, false], p(30.0, 40.0), S);
        assert_eq!(l.text, "90\u{b0}");
        // about the corner, through the place given: 50 from it
        assert_eq!(l.line, (p(50.0, 0.0), p(0.0, 50.0)));
        assert!(l.middle().dist(p(0.0, 0.0).polar(50.0, 45.0)) < 1e-9);
        // both lines reach the arc: no extension lines, and the arc comes first
        let arc: Vec<&(Point, Point)> = l.strokes.iter().take(30).collect();
        assert_eq!(arc[0].0, p(50.0, 0.0));
        assert!(arc.iter().all(|(a, b)| (a.dist(p(0.0, 0.0)) - 50.0).abs() < 1e-9 && (b.dist(p(0.0, 0.0)) - 50.0).abs() < 1e-9));
        assert!(arc[29].1.dist(p(0.0, 50.0)) < 1e-9);
        // an arrowhead with its tip on each line
        assert_eq!(l.strokes[30].0, p(50.0, 0.0));
        assert!(l.strokes[33].0.dist(p(0.0, 50.0)) < 1e-9);
        // the number is outside the arc
        assert!(l.text_box.iter().all(|q| q.dist(p(0.0, 0.0)) >= 51.0 - 1e-9), "{:?}", l.text_box);
        assert!(l.text_box.iter().all(|q| q.dist(p(0.0, 0.0)) <= 51.0 + 3.5 + 6.0));
        // below the corner too, where it reads from the left all the same
        let below = angle_layout(legs, [true, true], p(-30.0, -40.0), S);
        assert_eq!(below.text, "90\u{b0}");
        let [low, along, ..] = below.text_box;
        assert!(along.x > low.x);
        assert!(below.text_box.iter().all(|q| q.dist(p(0.0, 0.0)) >= 51.0 - 1e-9), "{:?}", below.text_box);
    }

    #[test]
    fn a_line_that_does_not_reach_the_arc_gets_an_extension_line() {
        // the first line stops 10 from the corner, the second reaches the arc
        let legs = [[p(0.0, 0.0), p(10.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]];
        let l = angle_layout(legs, [false, false], p(30.0, 40.0), S);
        assert_eq!(l.strokes[0], (p(11.0, 0.0), p(51.5, 0.0)));
        assert_eq!(l.strokes[1].0, p(50.0, 0.0));
        // the angle on the other side of the corner: carried back from the near end
        let back = angle_layout(legs, [true, false], p(-30.0, 40.0), S);
        assert_eq!(back.text, "90\u{b0}");
        assert_eq!(back.strokes[0], (p(-1.0, 0.0), p(-51.5, 0.0)));
        // an arc too short for two arrowheads has them outside, on tails
        let tight = angle_layout(thirty(), [false, false], p(0.0, 0.0).polar(10.0, 15.0), S);
        let tails: Vec<f64> = tight.strokes.iter().take(14).map(|(a, _)| p(0.0, 0.0).angle_to(*a)).collect();
        assert!(tails.iter().any(|deg| *deg > 300.0), "{tails:?}");
    }

    #[test]
    fn parallel_lines_have_no_arc_only_the_number() {
        let legs = [[p(0.0, 0.0), p(10.0, 0.0)], [p(0.0, 5.0), p(10.0, 5.0)]];
        let l = angle_layout(legs, [false, false], p(50.0, 20.0), S);
        assert_eq!(l.text, "0\u{b0}");
        assert_eq!(l.line, (p(50.0, 20.0), p(50.0, 20.0)));
        assert!(!l.strokes.is_empty());
        let [low, right, top, _] = l.text_box;
        assert_eq!(((low.x + right.x) / 2.0, low.y, top.y), (50.0, 20.0, 23.5));
        // pointing opposite ways they read half a turn
        assert_eq!(angle_text(legs, [true, false], S), "180\u{b0}");
    }

    #[test]
    fn a_place_in_an_angle_is_kept_by_how_far_out_and_how_far_round() {
        let legs = thirty();
        let (part, far) = place_in_angle(legs, [false, false], p(0.0, 0.0).polar(40.0, 10.0)).unwrap();
        assert!((part - 1.0 / 3.0).abs() < 1e-12 && (far - 40.0).abs() < 1e-12, "{part} {far}");
        // the same share of an angle of 90 degrees
        let square = [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]];
        let placed = placed_in_angle(square, [false, false], part, far).unwrap();
        assert!(placed.dist(p(0.0, 0.0).polar(40.0, 30.0)) < 1e-9, "{placed:?}");
        // counted from the first line, whichever way round the two lie
        let turned = [legs[1], legs[0]];
        let (part, _) = place_in_angle(turned, [false, false], p(0.0, 0.0).polar(40.0, 10.0)).unwrap();
        assert!((part - 2.0 / 3.0).abs() < 1e-12, "{part}");
        // outside the angle: the middle of it
        assert_eq!(place_in_angle(legs, [false, false], p(-5.0, 0.0)).unwrap().0, 0.5);
        assert_eq!(place_in_angle([[p(0.0, 0.0), p(1.0, 0.0)], [p(0.0, 1.0), p(1.0, 1.0)]], [false, false], p(5.0, 5.0)), None);
    }

    #[test]
    fn a_style_sets_the_size_of_the_arrowheads_the_text_and_the_gap() {
        let style = Style { arrow: 6.0, height: 7.0, gap: 2.0, ..Style::STANDARD };
        let l = layout(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level, &style);
        let was = layout(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level, S);
        // the extension lines and the dimension line are where they were
        assert_eq!((l.line, &l.strokes[..3]), (was.line, &was.strokes[..3]));
        // the arrowheads are twice as long and twice as wide
        assert_eq!(l.strokes[3], (p(0.0, -20.0), p(6.0, -19.0)));
        assert_eq!(l.strokes[4], (p(6.0, -19.0), p(6.0, -21.0)));
        assert_eq!(l.strokes[6], (p(200.0, -20.0), p(194.0, -19.0)));
        // the number is twice as high and as wide, 2 above the line, still over its middle
        let [low, right, top, _] = l.text_box;
        assert_eq!((low.x + right.x) / 2.0, 100.0);
        assert_eq!((low.y, top.y), (-18.0, -11.0));
        assert_eq!(right.x - low.x, 2.0 * (was.text_box[1].x - was.text_box[0].x));
        assert_eq!((l.strokes.len(), &l.text), (was.strokes.len(), &was.text));
        // with no gap the foot of the number is on the dimension line
        let none = layout(p(0.0, 0.0), p(200.0, 0.0), p(100.0, -20.0), Measure::Level, &Style { gap: 0.0, ..Style::STANDARD });
        assert_eq!(none.text_box[0].y, -20.0);
        // the arrowheads go outside a dimension line shorter than three of them: 9 as they were, 18 now
        let dim_line = |style: &Style| layout(p(0.0, 0.0), p(15.0, 0.0), p(7.5, -10.0), Measure::Level, style).strokes[2];
        assert_eq!(dim_line(S), (p(0.0, -10.0), p(15.0, -10.0)));
        assert_eq!(dim_line(&style), (p(-12.0, -10.0), p(27.0, -10.0)));
        // and what is pointed at and boxed is what is drawn
        assert_eq!(l.distance_to(p(100.0, -14.0)), 0.0, "on the number, which is higher now");
        assert!(was.distance_to(p(100.0, -14.0)) > 1.0);
        assert_eq!(l.bounds().max.y, -1.0);
        assert_eq!(l.bounds().min.y, -21.5);
    }

    #[test]
    fn a_radius_and_an_angle_take_their_sizes_from_the_style_too() {
        let style = Style { arrow: 6.0, height: 7.0, gap: 2.0, ..Style::STANDARD };
        // a radius with its text inside: the arrowhead lies back from the circle along the line
        let l = round_layout(p(0.0, 0.0), 50.0, p(20.0, 0.0), false, None, &style);
        assert_eq!(l.strokes[1], (p(50.0, 0.0), p(44.0, 1.0)));
        let [low, _, _, up] = l.text_box;
        assert_eq!((low.y, up.y), (2.0, 9.0));
        // a radius smaller than two arrowheads has its arrowhead outside
        let outside = |style: &Style| round_layout(p(0.0, 0.0), 10.0, p(3.0, 0.0), false, None, style).strokes[1].1.x;
        assert_eq!((outside(S), outside(&style)), (7.0, 16.0));
        // an angle: the number stands the gap outside its arc
        let legs = [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 0.0), p(0.0, 100.0)]];
        let far = |l: &Layout| p(0.0, 0.0).dist(p((l.text_box[0].x + l.text_box[1].x) / 2.0, (l.text_box[0].y + l.text_box[1].y) / 2.0));
        let (was, now) = (angle_layout(legs, [false; 2], p(30.0, 30.0), S), angle_layout(legs, [false; 2], p(30.0, 30.0), &style));
        let radius = p(30.0, 30.0).dist(p(0.0, 0.0));
        assert!((far(&was) - (radius + 1.0)).abs() < 1e-9 && (far(&now) - (radius + 2.0)).abs() < 1e-9);
        assert!((now.text_box[0].dist(now.text_box[3]) - 7.0).abs() < 1e-9);
        // lines made parallel leave the number alone, in the height of its style
        let level = [[p(0.0, 0.0), p(100.0, 0.0)], [p(0.0, 50.0), p(100.0, 50.0)]];
        let alone = angle_layout(level, [false; 2], p(30.0, 30.0), &style);
        assert_eq!(alone.text_box[3].y - alone.text_box[0].y, 7.0);
    }

    #[test]
    fn the_number_is_written_as_the_style_says_and_measured_as_ever() {
        use crate::dimstyle::{Form, Unit};
        let inch = Style { unit: Unit::Inch, form: Form::Fractional, decimals: 4, ..Style::STANDARD };
        let two = Style { decimals: 2, ..Style::STANDARD };
        assert_eq!(text(p(0.0, 0.0), p(38.1, 0.0), Measure::Level, &inch), "1 1/2\"");
        assert_eq!(text(p(0.0, 0.0), p(1.0, 1.0), Measure::Aligned, &two), "1.41");
        assert_eq!(round_text(2.5, true, &inch), "\u{d8}3/16\"");
        assert_eq!(round_text(2.5, false, &two), "R2.5");
        assert_eq!(round_text(1.0 / 3.0, false, &two), "R0.33");
        // an angle is in degrees whatever lengths are written in
        assert_eq!(angle_text(thirty(), [false, false], &inch), "30\u{b0}");
        let third = [[p(0.0, 0.0), p(3.0, 0.0)], [p(0.0, 0.0), p(3.0, 1.0)]];
        assert_eq!(angle_text(third, [false, false], S), "18.434948823\u{b0}");
        assert_eq!(angle_text(third, [false, false], &two), "18.43\u{b0}");
        // the fraction is drawn: 1, a space, 1, the stroke, 2 and the mark of inches after the
        // two extension lines, the dimension line and the two arrowheads
        let l = layout(p(0.0, 0.0), p(38.1, 0.0), p(19.0, -10.0), Measure::Level, &inch);
        assert_eq!((l.text.as_str(), l.strokes.len()), ("1 1/2\"", 2 + 1 + 6 + 2 + 2 + 1 + 6 + 2));
        // the box is as wide as what is written in it, and that is over the middle
        let wide = l.text_box[1].x - l.text_box[0].x;
        assert!((wide - text_width("1 1/2\"", 3.5)).abs() < 1e-12);
        assert!(wide > text_width("38.1", 3.5));
        assert!(((l.text_box[0].x + l.text_box[1].x) / 2.0 - 19.05).abs() < 1e-12);
        // nothing of the style reaches what is measured
        assert_eq!(measure(p(0.0, 0.0), p(1.0, 1.0), Measure::Aligned), 2.0f64.sqrt());
    }

    #[test]
    fn a_leader_is_its_line_an_arrowhead_on_its_first_point_and_its_note_beside_its_last() {
        let style = Style { arrow: 3.0, height: 4.0, gap: 1.0, ..Style::STANDARD };
        let made = leader_layout(&[p(10.0, 0.0), p(20.0, 10.0), p(26.0, 10.0)], "A1", &style);
        // the two stretches of the line, then the arrowhead: its tip on the
        // first point, its back 3 along the line and half a unit to each side
        assert_eq!(made.strokes[..2], [(p(10.0, 0.0), p(20.0, 10.0)), (p(20.0, 10.0), p(26.0, 10.0))]);
        let (tip, left) = made.strokes[2];
        let (_, right) = made.strokes[3];
        assert_eq!(tip, p(10.0, 0.0));
        let middle = p((left.x + right.x) / 2.0, (left.y + right.y) / 2.0);
        let along = 3.0 / 2f64.sqrt();
        assert!(middle.dist(p(10.0 + along, along)) < 1e-12 && (left.dist(right) - 1.0).abs() < 1e-12, "{left:?} {right:?}");
        // the note begins a gap to the right of the last point, half its height below it
        assert_eq!(made.text_box[0], p(27.0, 8.0));
        assert_eq!(made.text_box[3], p(27.0, 12.0));
        assert_eq!((made.text.as_str(), made.middle()), ("A1", p(26.0, 10.0)));
        // a leader that comes from the right has its note to the left, ending a gap short of the point
        let wide = text_width("A1", 4.0);
        let made = leader_layout(&[p(10.0, 0.0), p(0.0, 10.0), p(-6.0, 10.0)], "A1", &style);
        assert_eq!(made.text_box[..2], [p(-7.0 - wide, 8.0), p(-7.0 - wide + wide, 8.0)]);
        // one that ends straight above its point has it to the right
        let made = leader_layout(&[p(10.0, 0.0), p(10.0, 10.0)], "A1", &style);
        assert_eq!(made.text_box[0], p(11.0, 8.0));
        // every stroke and the box of the note are in its bounds, and it is pointed at on the note
        let b = made.bounds();
        assert!(b.min.x <= 9.5 && b.max.x >= 11.0 + wide && b.max.y >= 12.0, "{b:?}");
        assert_eq!(made.distance_to(p(12.0, 10.0)), 0.0);
    }
}
