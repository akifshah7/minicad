//! The font of the drawing itself, kept in the code: every character is a
//! few runs of straight strokes, so that text is lines like the rest of the
//! drawing and can be any size and lie at any angle. Dimensions write
//! their numbers with it (`dimension.rs`) and `text` and `mtext` whatever
//! is typed (`text.rs`).
//!
//! A capital stands on the baseline, at 0, and is 6 high and 4 wide. A
//! small letter is 4 high; `b` and `d` reach up to 6, and `g`, `p` and the
//! like hang down to -2.

use crate::geom::Point;
use std::collections::HashMap;
use std::sync::OnceLock;

/// How high a capital is, in the units the glyphs are given in.
pub const GRID_HIGH: f64 = 6.0;
/// How far below the baseline the longest small letter hangs, in the same.
pub const GRID_BELOW: f64 = 2.0;
/// The space after a character, which is part of how far the next one is
/// moved on. The space after the last character is not part of the width.
const LETTER_SPACE: f64 = 1.5;
/// How far most characters move the next one on: their width and the space.
const WIDE: f64 = 5.5;

/// A dot on the baseline, as in `.`, with its left side at 0.25.
const DOT: &str = "0.25,0 0.75,0 0.75,0.5 0.25,0.5 0.25,0";

/// Each character, how far it moves the next one on, and its strokes:
/// runs of points joined by lines, the runs parted by `|`.
const GLYPHS: &[(char, f64, &str)] = &[
    // Between the whole number and the fraction of 1 1/2, and between words.
    (' ', 3.0, ""),
    ('!', 2.5, "0.5,6 0.5,1.75 | 0.25,0 0.75,0 0.75,0.5 0.25,0.5 0.25,0"),
    // The mark of inches: two short strokes at the top.
    ('"', 4.0, "0.5,6 0.5,4.5 | 2,6 2,4.5"),
    ('#', WIDE, "1,0 1.5,6 | 2.5,0 3,6 | 0,2 4,2 | 0,4 4,4"),
    ('$', WIDE, "0,1 1,0 3,0 4,1 4,2 3,3 1,3 0,4 0,5 1,6 3,6 4,5 | 2,-0.75 2,6.75"),
    ('%', WIDE, "0,0 4,6 | 0,5 0,6 1,6 1,5 0,5 | 3,0 3,1 4,1 4,0 3,0"),
    ('&', WIDE, "4,0 0.5,4.5 0.5,5.25 1.25,6 2,6 2.75,5.25 2.75,4.5 0,2 0,1 1,0 2.5,0 4,2"),
    ('\'', 2.5, "0.5,6 0.5,4.5"),
    ('(', 3.0, "1.5,-0.5 0.5,1.5 0.5,4.5 1.5,6.5"),
    (')', 3.0, "0,-0.5 1,1.5 1,4.5 0,6.5"),
    ('*', WIDE, "2,1.5 2,4.5 | 0.5,2.25 3.5,3.75 | 0.5,3.75 3.5,2.25"),
    ('+', WIDE, "2,1 2,5 | 0,3 4,3"),
    (',', 2.5, "0.25,0 0.75,0 0.75,0.5 0.25,0.5 0.25,0 | 0.75,0 0.25,-1"),
    ('-', WIDE, "0.5,3 3.5,3"),
    ('.', 2.5, DOT),
    ('/', WIDE, "0.5,0 3.5,6"),
    ('0', WIDE, "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0"),
    ('1', WIDE, "1,5 2,6 2,0"),
    ('2', WIDE, "0,5 1,6 3,6 4,5 4,4 0,0 4,0"),
    ('3', WIDE, "0,5 1,6 3,6 4,5 4,4 3,3 4,2 4,1 3,0 1,0 0,1 | 1.5,3 3,3"),
    ('4', WIDE, "3,0 3,6 0,2 4,2"),
    ('5', WIDE, "4,6 0,6 0,3.5 3,3.5 4,2.5 4,1 3,0 1,0 0,1"),
    ('6', WIDE, "4,5 3,6 1,6 0,5 0,1 1,0 3,0 4,1 4,2.5 3,3.5 1,3.5 0,2.5"),
    ('7', WIDE, "0,6 4,6 1.5,0"),
    ('8', WIDE, "1,3 0,4 0,5 1,6 3,6 4,5 4,4 3,3 1,3 0,2 0,1 1,0 3,0 4,1 4,2 3,3"),
    ('9', WIDE, "0,1 1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,3.5 1,2.5 3,2.5 4,3.5"),
    (':', 2.5, "0.25,0 0.75,0 0.75,0.5 0.25,0.5 0.25,0 | 0.25,3 0.75,3 0.75,3.5 0.25,3.5 0.25,3"),
    (';', 2.5, "0.25,0 0.75,0 0.75,0.5 0.25,0.5 0.25,0 | 0.75,0 0.25,-1 | 0.25,3 0.75,3 0.75,3.5 0.25,3.5 0.25,3"),
    ('<', WIDE, "3.5,5 0.5,3 3.5,1"),
    ('=', WIDE, "0.5,2 3.5,2 | 0.5,4 3.5,4"),
    ('>', WIDE, "0.5,5 3.5,3 0.5,1"),
    ('?', WIDE, "0,5 1,6 3,6 4,5 4,4 2,2.5 2,1.75 | 1.75,0 2.25,0 2.25,0.5 1.75,0.5 1.75,0"),
    ('@', WIDE, "3,2 3,4 1.5,4 1,3.5 1,2.5 1.5,2 3,2 4,2 4,5 3,6 1,6 0,5 0,1 1,0 3.5,0"),
    ('A', WIDE, "0,0 2,6 4,0 | 0.75,2.25 3.25,2.25"),
    ('B', WIDE, "0,0 0,6 3,6 4,5 4,4 3,3 0,3 | 3,3 4,2 4,1 3,0 0,0"),
    ('C', WIDE, "4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5"),
    ('D', WIDE, "0,0 0,6 2.5,6 4,4.5 4,1.5 2.5,0 0,0"),
    ('E', WIDE, "4,0 0,0 0,6 4,6 | 0,3 3,3"),
    ('F', WIDE, "0,0 0,6 4,6 | 0,3 3,3"),
    ('G', WIDE, "4,5 3,6 1,6 0,5 0,1 1,0 3,0 4,1 4,3 2,3"),
    ('H', WIDE, "0,0 0,6 | 4,0 4,6 | 0,3 4,3"),
    ('I', 4.5, "1.5,0 1.5,6 | 0.5,0 2.5,0 | 0.5,6 2.5,6"),
    ('J', WIDE, "0,1 1,0 3,0 4,1 4,6"),
    ('K', WIDE, "0,0 0,6 | 4,6 0,2 | 1.5,3.5 4,0"),
    ('L', WIDE, "0,6 0,0 4,0"),
    ('M', WIDE, "0,0 0,6 2,3 4,6 4,0"),
    ('N', WIDE, "0,0 0,6 4,0 4,6"),
    // Rounder than a zero, which has the same height and width.
    ('O', WIDE, "1.5,0 2.5,0 4,1.5 4,4.5 2.5,6 1.5,6 0,4.5 0,1.5 1.5,0"),
    ('P', WIDE, "0,0 0,6 3,6 4,5 4,4 3,3 0,3"),
    ('Q', WIDE, "1.5,0 2.5,0 4,1.5 4,4.5 2.5,6 1.5,6 0,4.5 0,1.5 1.5,0 | 2.5,1.5 4,0"),
    ('R', WIDE, "0,0 0,6 3,6 4,5 4,4 3,3 0,3 | 2,3 4,0"),
    ('S', WIDE, "0,1 1,0 3,0 4,1 4,2 3,3 1,3 0,4 0,5 1,6 3,6 4,5"),
    ('T', WIDE, "2,0 2,6 | 0,6 4,6"),
    ('U', WIDE, "0,6 0,1 1,0 3,0 4,1 4,6"),
    ('V', WIDE, "0,6 2,0 4,6"),
    ('W', WIDE, "0,6 1,0 2,4 3,0 4,6"),
    ('X', WIDE, "0,0 4,6 | 0,6 4,0"),
    ('Y', WIDE, "0,6 2,3 4,6 | 2,3 2,0"),
    ('Z', WIDE, "0,6 4,6 0,0 4,0"),
    ('[', 3.0, "1.5,-0.5 0.5,-0.5 0.5,6.5 1.5,6.5"),
    ('\\', WIDE, "0.5,6 3.5,0"),
    (']', 3.0, "0,-0.5 1,-0.5 1,6.5 0,6.5"),
    ('^', WIDE, "0.5,4 2,6 3.5,4"),
    ('_', WIDE, "0,-1 4,-1"),
    ('`', 3.0, "0.5,6 1.5,4.5"),
    ('a', WIDE, "4,3 3,4 1,4 0,3 0,1 1,0 3,0 4,1 | 4,4 4,0"),
    ('b', WIDE, "0,6 0,0 | 0,3 1,4 3,4 4,3 4,1 3,0 1,0 0,1"),
    ('c', WIDE, "4,3 3,4 1,4 0,3 0,1 1,0 3,0 4,1"),
    ('d', WIDE, "4,6 4,0 | 4,3 3,4 1,4 0,3 0,1 1,0 3,0 4,1"),
    ('e', WIDE, "0,2 4,2 4,3 3,4 1,4 0,3 0,1 1,0 3,0 4,1"),
    ('f', 4.5, "1,0 1,5 2,6 3,6 | 0,4 2.5,4"),
    ('g', WIDE, "4,3 3,4 1,4 0,3 0,1 1,0 3,0 4,1 | 4,4 4,-1 3,-2 1,-2 0,-1"),
    ('h', WIDE, "0,6 0,0 | 0,3 1,4 3,4 4,3 4,0"),
    ('i', 2.5, "0.5,0 0.5,4 | 0.5,5.5 0.5,6"),
    ('j', 3.5, "0,-2 0.5,-2 1.5,-1 1.5,4 | 1.5,5.5 1.5,6"),
    ('k', 5.0, "0,6 0,0 | 3.5,4 0,1.5 | 1.4,2.5 3.5,0"),
    ('l', 2.5, "0.5,6 0.5,0"),
    ('m', WIDE, "0,0 0,4 | 0,3 1,4 2,3 2,0 | 2,3 3,4 4,3 4,0"),
    ('n', WIDE, "0,0 0,4 | 0,3 1,4 3,4 4,3 4,0"),
    ('o', WIDE, "1,0 3,0 4,1 4,3 3,4 1,4 0,3 0,1 1,0"),
    ('p', WIDE, "0,4 0,-2 | 0,3 1,4 3,4 4,3 4,1 3,0 1,0 0,1"),
    ('q', WIDE, "4,4 4,-2 | 4,3 3,4 1,4 0,3 0,1 1,0 3,0 4,1"),
    ('r', 4.5, "0,0 0,4 | 0,3 1,4 2.5,4 3,3.5"),
    ('s', WIDE, "4,3 3,4 1,4 0,3 1,2 3,2 4,1 3,0 1,0 0,1"),
    ('t', 4.5, "1,6 1,1 2,0 3,0 | 0,4 2.5,4"),
    ('u', WIDE, "0,4 0,1 1,0 3,0 4,1 | 4,4 4,0"),
    ('v', WIDE, "0,4 2,0 4,4"),
    ('w', WIDE, "0,4 1,0 2,3 3,0 4,4"),
    ('x', WIDE, "0,0 4,4 | 0,4 4,0"),
    ('y', WIDE, "0,4 2,0 | 4,4 1,-2 0,-2"),
    ('z', WIDE, "0,4 4,4 0,0 4,0"),
    ('{', 3.5, "2,-0.5 1.5,-0.5 1,0 1,2.5 0.5,3 1,3.5 1,6 1.5,6.5 2,6.5"),
    ('|', 2.5, "0.5,-0.5 0.5,6.5"),
    ('}', 3.5, "0,-0.5 0.5,-0.5 1,0 1,2.5 1.5,3 1,3.5 1,6 0.5,6.5 0,6.5"),
    ('~', WIDE, "0,2.5 1,3.5 3,2.5 4,3.5"),
    // The degree sign: a small ring at the top.
    ('\u{b0}', 3.5, "0.5,4 1.5,4 2,4.5 2,5.5 1.5,6 0.5,6 0,5.5 0,4.5 0.5,4"),
    // Plus or minus: a plus with a stroke under it.
    ('\u{b1}', WIDE, "2,2 2,6 | 0,4 4,4 | 0,0.5 4,0.5"),
    // The diameter sign: a ring, smaller than a zero, with a stroke through it.
    ('\u{d8}', WIDE, "1,1 3,1 4,2 4,4 3,5 1,5 0,4 0,2 1,1 | 0,0 4,6"),
];

/// The strokes of one character as pairs of points to join.
type Runs = Vec<[(f64, f64); 2]>;

fn parse(art: &str) -> Runs {
    let point = |word: &str| {
        let (x, y) = word.split_once(',').expect("a point of a glyph is x,y");
        (x.parse::<f64>().expect("a number"), y.parse::<f64>().expect("a number"))
    };
    let mut out = Runs::new();
    for run in art.split('|') {
        let points: Vec<(f64, f64)> = run.split_whitespace().map(point).collect();
        out.extend(points.windows(2).map(|pair| [pair[0], pair[1]]));
    }
    out
}

fn table() -> &'static HashMap<char, (Runs, f64)> {
    static TABLE: OnceLock<HashMap<char, (Runs, f64)>> = OnceLock::new();
    TABLE.get_or_init(|| GLYPHS.iter().map(|&(c, advance, art)| (c, (parse(art), advance))).collect())
}

/// Whether the font has `c`.
pub fn has(c: char) -> bool {
    table().contains_key(&c)
}

/// How far `c` moves the next character on. A character the font does not
/// have is left as a blank as wide as a digit.
fn advance(c: char) -> f64 {
    table().get(&c).map_or(WIDE, |glyph| glyph.1)
}

/// How wide `text` is written `height` high, in drawing units.
pub fn width(text: &str, height: f64) -> f64 {
    let grid: f64 = text.chars().map(advance).sum();
    (grid - LETTER_SPACE).max(0.0) * height / GRID_HIGH
}

fn off(p: Point, dir: Point, by: f64) -> Point {
    Point::new(p.x + dir.x * by, p.y + dir.y * by)
}

/// Adds the strokes of `text` written `height` high from `origin`, the
/// left end of its baseline, in the direction `read`, which is of length
/// 1; gives the four corners of its box, which stands on the baseline and
/// is as high as a capital: `origin`, the far end of the baseline, and the
/// two corners above them the other way round.
pub fn write(text: &str, origin: Point, read: Point, height: f64, strokes: &mut Vec<(Point, Point)>) -> [Point; 4] {
    let above = Point::new(-read.y, read.x);
    let (wide, size) = (width(text, height), height / GRID_HIGH);
    let place = |x: f64, y: f64| off(off(origin, read, x * size), above, y * size);
    let mut pen = 0.0;
    for c in text.chars() {
        if let Some((runs, _)) = table().get(&c) {
            for [from, to] in runs {
                strokes.push((place(pen + from.0, from.1), place(pen + to.0, to.1)));
            }
        }
        pen += advance(c);
    }
    [origin, off(origin, read, wide), off(off(origin, read, wide), above, height), off(origin, above, height)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_has_printable_ascii_and_the_three_signs_and_nothing_twice() {
        let chars: Vec<char> = GLYPHS.iter().map(|glyph| glyph.0).collect();
        let mut sorted = chars.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(chars, sorted, "the table is in code-point order, each character once");
        for c in (' '..='~').chain(['\u{b0}', '\u{d8}', '\u{b1}']) {
            assert!(has(c), "missing {c:?}");
        }
        assert!(!has('\u{e9}') && !has('\n') && !has('\u{1F600}'));
    }

    #[test]
    fn every_glyph_stays_in_its_place_and_no_two_look_the_same() {
        let mut seen: Vec<(char, Vec<[(f64, f64); 2]>)> = Vec::new();
        for &(c, advance, art) in GLYPHS {
            let runs = parse(art);
            assert_eq!(runs.is_empty(), c == ' ', "{c:?}");
            for [from, to] in &runs {
                assert_ne!(from, to, "{c:?} has a stroke of no length");
                for (x, y) in [from, to] {
                    // Within its width, so that it does not run into the next
                    // character, and between the lowest tail and a little over a capital.
                    assert!((0.0..=advance - LETTER_SPACE).contains(x), "{c:?} x {x}");
                    assert!((-GRID_BELOW..=GRID_HIGH + 0.75).contains(y), "{c:?} y {y}");
                }
            }
            assert!(advance >= 2.5 && advance <= WIDE, "{c:?} moves on by {advance}");
            // The same strokes, in whatever order they are drawn.
            let mut shape: Vec<[(f64, f64); 2]> = runs.iter().map(|&[a, b]| if a <= b { [a, b] } else { [b, a] }).collect();
            shape.sort_by(|a, b| a.partial_cmp(b).unwrap());
            if let Some((other, _)) = seen.iter().find(|(_, drawn)| *drawn == shape) {
                panic!("{c:?} and {other:?} look the same");
            }
            seen.push((c, shape));
        }
    }

    #[test]
    fn capitals_stand_on_the_baseline_and_are_six_high() {
        for c in ('A'..='Z').chain('0'..='9') {
            let (runs, _) = &table()[&c];
            let ys: Vec<f64> = runs.iter().flat_map(|[a, b]| [a.1, b.1]).collect();
            let (low, high) = (ys.iter().cloned().fold(f64::INFINITY, f64::min), ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            assert_eq!((low, high), (0.0, 6.0), "{c:?}");
        }
        // small letters: four high, with the tall ones up to six and the tails down to minus two
        let reach = |c: char| {
            let ys: Vec<f64> = table()[&c].0.iter().flat_map(|[a, b]| [a.1, b.1]).collect();
            (ys.iter().cloned().fold(f64::INFINITY, f64::min), ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max))
        };
        for c in "acemnorsuvwxz".chars() {
            assert_eq!(reach(c), (0.0, 4.0), "{c:?}");
        }
        for c in "bdfhklt".chars() {
            assert_eq!(reach(c), (0.0, 6.0), "{c:?}");
        }
        for c in "gpqy".chars() {
            assert_eq!(reach(c), (-2.0, 4.0), "{c:?}");
        }
    }

    #[test]
    fn width_is_what_the_characters_move_on_by_less_the_last_space() {
        assert_eq!(width("", 6.0), 0.0);
        assert_eq!(width("A", 6.0), 4.0);
        assert_eq!(width("AB", 6.0), 9.5);
        assert_eq!(width("A B", 6.0), 12.5);
        assert_eq!(width("il", 6.0), 3.5);
        // twice as high, twice as wide
        assert_eq!(width("AB", 12.0), 19.0);
        // a character the font has not is a blank as wide as a digit
        assert_eq!(width("\u{e9}", 6.0), width("0", 6.0));
    }

    #[test]
    fn text_is_written_along_any_direction_from_the_left_end_of_its_baseline() {
        let p = Point::new;
        let mut strokes = Vec::new();
        let corners = write("L", p(10.0, 20.0), p(1.0, 0.0), 6.0, &mut strokes);
        assert_eq!(strokes, [(p(10.0, 26.0), p(10.0, 20.0)), (p(10.0, 20.0), p(14.0, 20.0))]);
        assert_eq!(corners, [p(10.0, 20.0), p(14.0, 20.0), p(14.0, 26.0), p(10.0, 26.0)]);
        // upright: reading upwards, the top of the letter is to the left
        let mut strokes = Vec::new();
        let corners = write("L", p(10.0, 20.0), p(0.0, 1.0), 3.0, &mut strokes);
        assert_eq!(strokes, [(p(7.0, 20.0), p(10.0, 20.0)), (p(10.0, 20.0), p(10.0, 22.0))]);
        assert_eq!(corners, [p(10.0, 20.0), p(10.0, 22.0), p(7.0, 22.0), p(7.0, 20.0)]);
        // a character the font has not leaves a gap and no stroke
        let mut strokes = Vec::new();
        write("\u{e9}L", p(0.0, 0.0), p(1.0, 0.0), 6.0, &mut strokes);
        assert_eq!(strokes, [(p(5.5, 6.0), p(5.5, 0.0)), (p(5.5, 0.0), p(9.5, 0.0))]);
    }
}
