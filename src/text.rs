//! Text in the drawing: one line, or a note of several lines, written in
//! the strokes of `stroke.rs`.
//!
//! A text is a point, a height, an angle, a justification and its lines.
//! The point is on the baseline of the first line: its left end, its
//! middle or its right end, as the justification says. The height is that
//! of a capital, in drawing units. The angle is the way the text reads,
//! in degrees counterclockwise from +X. Each further line lies
//! `LINE_SPACE` heights below the one before and is justified about the
//! same point.
//!
//! What is drawn is worked out here, in drawing units, as plain segments,
//! like a dimension: picking, selection boxes, `zoom extents` and the
//! window all use these same segments.

use crate::geom::{Bounds, Point, dist_to_segment, sin_cos_deg};
use crate::stroke;

/// Which point of the baseline of a text its point is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Justify {
    Left,
    Centre,
    Right,
}

impl Justify {
    /// The justification a typed word names, in either case.
    pub fn named(word: &str) -> Option<Justify> {
        match word.to_ascii_lowercase().as_str() {
            "l" | "left" => Some(Justify::Left),
            "c" | "centre" | "center" | "middle" => Some(Justify::Centre),
            "r" | "right" => Some(Justify::Right),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Justify::Left => "left",
            Justify::Centre => "centre",
            Justify::Right => "right",
        }
    }

    /// What the point of a text justified so is, of its first line.
    pub fn point(self) -> &'static str {
        match self {
            Justify::Left => "the left end of its baseline",
            Justify::Centre => "the middle of its baseline",
            Justify::Right => "the right end of its baseline",
        }
    }

    /// How much of the width of a line lies before the point.
    fn before(self) -> f64 {
        match self {
            Justify::Left => 0.0,
            Justify::Centre => 0.5,
            Justify::Right => 1.0,
        }
    }
}

/// From one baseline of a note to the next, in heights of its text.
pub const LINE_SPACE: f64 = 1.6;
/// The height a text has until one has been given.
pub const HEIGHT: f64 = 3.5;

/// Everything a text is drawn with.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The strokes of its characters.
    pub strokes: Vec<(Point, Point)>,
    /// For each line the four corners of the box it is written in, which
    /// reaches from as far below the baseline as a `g` hangs to the top of
    /// a capital: the left end below the baseline, the right end below,
    /// and the two corners above them the other way round.
    pub boxes: Vec<[Point; 4]>,
}

impl Layout {
    /// How far `p` is from the nearest stroke; nothing if it is on a line
    /// of the text, between its characters or not.
    pub fn distance_to(&self, p: Point) -> f64 {
        let on_side = |from: Point, to: Point| {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let t = (p.x - from.x) * dx + (p.y - from.y) * dy;
            t >= 0.0 && t <= dx * dx + dy * dy
        };
        if self.boxes.iter().any(|&[o, along, _, up]| on_side(o, along) && on_side(o, up)) {
            return 0.0;
        }
        self.strokes.iter().map(|&(a, b)| dist_to_segment(p, a, b)).fold(f64::INFINITY, f64::min)
    }

    /// The box round what is drawn of it: its strokes, and not the room
    /// under the baseline that a line without a `g` or a `p` leaves empty,
    /// so that a selection window need only go round what can be seen.
    pub fn bounds(&self) -> Option<Bounds> {
        let ends = self.strokes.iter().flat_map(|&(a, b)| [a, b]);
        ends.map(|p| Bounds::of(p, p)).reduce(Bounds::union)
    }
}

fn off(p: Point, dir: Point, by: f64) -> Point {
    Point::new(p.x + dir.x * by, p.y + dir.y * by)
}

/// The point line `nth` of a text is justified about, counting from 0:
/// that of the first line is `at`, and each further one is a line lower.
pub fn line_point(at: Point, height: f64, angle: f64, nth: usize) -> Point {
    if nth == 0 {
        return at;
    }
    let (sin, cos) = sin_cos_deg(angle);
    off(at, Point::new(-sin, cos), -(nth as f64) * LINE_SPACE * height)
}

/// Where line `nth` of a text begins, counting from 0: the left end of its
/// baseline, which lies as much of the width of `line` before the point
/// the line is justified about as `justify` says.
pub fn line_origin(at: Point, height: f64, angle: f64, justify: Justify, line: &str, nth: usize) -> Point {
    // A left-justified first line begins on the point itself, to the bit.
    let base = line_point(at, height, angle, nth);
    if justify == Justify::Left {
        return base;
    }
    let (sin, cos) = sin_cos_deg(angle);
    off(base, Point::new(cos, sin), -stroke::width(line, height) * justify.before())
}

/// What a text with these lines is drawn with: `at` is the point of its
/// first line that `justify` says, `height` the height of a capital and
/// `angle` the way it reads.
pub fn layout(at: Point, height: f64, angle: f64, justify: Justify, lines: &[String]) -> Layout {
    let (sin, cos) = sin_cos_deg(angle);
    let (read, above) = (Point::new(cos, sin), Point::new(-sin, cos));
    let below = height * stroke::GRID_BELOW / stroke::GRID_HIGH;
    let mut made = Layout { strokes: Vec::new(), boxes: Vec::new() };
    for (nth, line) in lines.iter().enumerate() {
        let origin = line_origin(at, height, angle, justify, line, nth);
        let [_, end, top_end, top] = stroke::write(line, origin, read, height, &mut made.strokes);
        made.boxes.push([off(origin, above, -below), off(end, above, -below), top_end, top]);
    }
    made
}

/// How wide the widest of `lines` is, written `height` high.
pub fn width(lines: &[String], height: f64) -> f64 {
    lines.iter().map(|line| stroke::width(line, height)).fold(0.0, f64::max)
}

/// A line as it is kept, from the line as it was typed: without the
/// spaces before and after it, and with the three signs a keyboard may not
/// have in place of the codes that stand for them, in either case: `%%d`
/// for the degree sign, `%%c` for the diameter sign, `%%p` for plus or
/// minus, and `%%%` for a percent sign itself. The characters a keyboard
/// may give for a sign are that sign too: a small o with a stroke and
/// the diameter sign of its own (U+2300) for the diameter sign, and the
/// ordinal mark (U+00BA) for the degree sign.
pub fn typed(raw: &str) -> String {
    let alike = |c: char| match c {
        '\u{f8}' | '\u{2300}' => '\u{d8}',
        '\u{ba}' => '\u{b0}',
        c => c,
    };
    let raw: String = raw.chars().map(alike).collect();
    let mut out = String::new();
    let mut rest = raw.trim();
    while let Some(at) = rest.find("%%") {
        out.push_str(&rest[..at]);
        let mut after = rest[at + 2..].chars();
        let sign = match after.next().map(|c| c.to_ascii_lowercase()) {
            Some('d') => Some('\u{b0}'),
            Some('c') => Some('\u{d8}'),
            Some('p') => Some('\u{b1}'),
            Some('%') => Some('%'),
            _ => None,
        };
        match sign {
            Some(sign) => {
                out.push(sign);
                rest = after.as_str();
            }
            // Two percent signs and nothing they stand for: as typed.
            None => {
                out.push_str("%%");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Why `line`, as it is kept, cannot be a line of a text, if it cannot.
pub fn fault(line: &str) -> Option<String> {
    if line.trim().is_empty() {
        return Some("There is nothing to write: a text with no characters could not be seen or pointed at.".to_string());
    }
    let mut missing: Vec<char> = line.chars().filter(|c| !stroke::has(*c)).collect();
    missing.sort();
    missing.dedup();
    if missing.is_empty() {
        return None;
    }
    let named: Vec<String> = missing.iter().map(|c| format!("\"{c}\"")).collect();
    Some(format!(
        "{} cannot be written: the font of the drawing has the letters A to Z and a to z, the digits, the signs of a keyboard, and \u{b0} \u{d8} \u{b1} (also typed %%d %%c %%p).",
        named.join(" and ")
    ))
}

/// Why `height` cannot be the height of a text, if it cannot.
pub fn height_fault(height: f64) -> Option<String> {
    if height > 0.0 && height.is_finite() {
        return None;
    }
    Some(if height == 0.0 {
        "A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0.".to_string()
    } else {
        "The height is that of a capital, in drawing units, and must be more than 0.".to_string()
    })
}

/// `angle` as a text keeps it: in degrees from 0 up to, but not, 360.
pub fn turned(angle: f64) -> f64 {
    let a = angle.rem_euclid(360.0);
    if a >= 360.0 { 0.0 } else { a + 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|line| line.to_string()).collect()
    }

    #[test]
    fn a_line_is_written_from_its_point_as_it_is_justified() {
        // "AB" six high is 9.5 wide
        let left = layout(p(10.0, 20.0), 6.0, 0.0, Justify::Left, &lines(&["AB"]));
        assert_eq!(left.boxes, [[p(10.0, 18.0), p(19.5, 18.0), p(19.5, 26.0), p(10.0, 26.0)]]);
        assert_eq!(left.strokes[0], (p(10.0, 20.0), p(12.0, 26.0)));
        let centre = layout(p(10.0, 20.0), 6.0, 0.0, Justify::Centre, &lines(&["AB"]));
        assert_eq!(centre.boxes, [[p(5.25, 18.0), p(14.75, 18.0), p(14.75, 26.0), p(5.25, 26.0)]]);
        let right = layout(p(10.0, 20.0), 6.0, 0.0, Justify::Right, &lines(&["AB"]));
        assert_eq!(right.boxes, [[p(0.5, 18.0), p(10.0, 18.0), p(10.0, 26.0), p(0.5, 26.0)]]);
        // the same strokes, moved along
        let along = |l: &Layout, by: f64| l.strokes.iter().map(|&(a, b)| (p(a.x + by, a.y), p(b.x + by, b.y))).collect::<Vec<_>>();
        assert_eq!(along(&centre, 4.75), left.strokes);
        assert_eq!(along(&right, 9.5), left.strokes);
        assert_eq!(width(&lines(&["AB", "A"]), 6.0), 9.5);
    }

    #[test]
    fn the_lines_of_a_note_go_down_from_the_first_each_justified_about_the_point() {
        let note = layout(p(0.0, 0.0), 5.0, 0.0, Justify::Centre, &lines(&["AB", "A", "ABA"]));
        // baselines 8 apart: 1.6 heights
        let feet: Vec<f64> = note.boxes.iter().map(|b| b[3].y - 5.0).collect();
        assert_eq!(feet, [0.0, -8.0, -16.0]);
        // each line has its middle on the column of the point
        for b in &note.boxes {
            assert!(((b[0].x + b[1].x) / 2.0).abs() < 1e-12, "{b:?}");
        }
        // the box round it is round its strokes: from the last baseline to the top of the first line
        let b = note.bounds().unwrap();
        assert_eq!((b.min.y, b.max.y), (-16.0, 5.0));
        assert!((b.min.x + b.max.x).abs() < 1e-12 && (b.max.x - b.min.x - width(&lines(&["AB", "A", "ABA"]), 5.0)).abs() < 1e-12);
    }

    #[test]
    fn a_text_reads_the_way_its_angle_says() {
        // upright: the point is the foot of the first letter and the text runs up
        let up = layout(p(10.0, 20.0), 6.0, 90.0, Justify::Left, &lines(&["L"]));
        assert_eq!(up.strokes, [(p(4.0, 20.0), p(10.0, 20.0)), (p(10.0, 20.0), p(10.0, 24.0))]);
        // upside down, and it stays upside down
        let over = layout(p(10.0, 20.0), 6.0, 180.0, Justify::Left, &lines(&["L"]));
        assert_eq!(over.strokes, [(p(10.0, 14.0), p(10.0, 20.0)), (p(10.0, 20.0), p(6.0, 20.0))]);
        // at 45 degrees the second line is below the first as the text reads
        let slant = layout(p(0.0, 0.0), 5.0, 45.0, Justify::Left, &lines(&["A", "A"]));
        let (first, second) = (slant.boxes[0][3], slant.boxes[1][3]);
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert!((second.x - first.x - 8.0 * h).abs() < 1e-12 && (second.y - first.y + 8.0 * h).abs() < 1e-12);
    }

    #[test]
    fn pointing_at_a_line_of_the_text_or_at_a_stroke_finds_it() {
        let note = layout(p(0.0, 0.0), 6.0, 0.0, Justify::Left, &lines(&["L L", "L"]));
        // between the two letters of the first line
        assert_eq!(note.distance_to(p(6.0, 3.0)), 0.0);
        // under the baseline, where a tail would hang
        assert_eq!(note.distance_to(p(6.0, -1.5)), 0.0);
        // between the lines, and beside the short second one
        assert!((note.distance_to(p(0.0, -2.5)) - 1.1).abs() < 1e-12);
        assert!((note.distance_to(p(9.0, -9.6)) - 5.0).abs() < 1e-12);
        assert_eq!(note.distance_to(p(-3.0, 3.0)), 3.0);
    }

    #[test]
    fn the_codes_of_the_three_signs_are_put_in_their_place() {
        assert_eq!(typed("  %%c8 %%P0.1 at 45%%d  "), "\u{d8}8 \u{b1}0.1 at 45\u{b0}");
        assert_eq!(typed("\u{d8}8 \u{b1}0.1 at 45\u{b0}"), "\u{d8}8 \u{b1}0.1 at 45\u{b0}");
        // what a keyboard may give in their place
        assert_eq!(typed("\u{f8}8 \u{2300}8 45\u{ba}"), "\u{d8}8 \u{d8}8 45\u{b0}");
        assert_eq!(typed("50%%% off"), "50% off");
        // nothing they stand for: as typed
        assert_eq!(typed("100%%x %% %"), "100%%x %% %");
        assert_eq!(typed("%%"), "%%");
        assert_eq!(typed("   "), "");
    }

    #[test]
    fn an_empty_line_and_a_character_the_font_has_not_are_faults() {
        assert_eq!(fault("SLOT 4 WIDE \u{d8}8 \u{b1}0.1 45\u{b0} (typ.)"), None);
        assert!(fault("").unwrap().starts_with("There is nothing to write"));
        assert!(fault("  ").unwrap().starts_with("There is nothing to write"));
        assert!(fault("caf\u{e9}").unwrap().starts_with("\"\u{e9}\" cannot be written: "));
        assert!(fault("\u{e9}t\u{e9} \u{20ac}5").unwrap().starts_with("\"\u{e9}\" and \"\u{20ac}\" cannot be written: "));
    }

    #[test]
    fn a_height_is_more_than_nothing_and_an_angle_is_kept_under_a_full_turn() {
        assert_eq!(height_fault(3.5), None);
        assert_eq!(height_fault(0.001), None);
        assert!(height_fault(0.0).unwrap().starts_with("A text 0 high could not be seen"));
        assert!(height_fault(-2.0).unwrap().starts_with("The height is that of a capital"));
        assert!(height_fault(f64::NAN).is_some() && height_fault(f64::INFINITY).is_some());
        assert_eq!([turned(45.0), turned(-90.0), turned(360.0), turned(725.0), turned(-0.0)], [45.0, 270.0, 0.0, 5.0, 0.0]);
    }
}
