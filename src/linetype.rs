//! Line types: how the lines of a layer are broken into dashes, and how
//! the dashes are fitted to each object.
//!
//! The pattern is measured in drawing units, as the objects are, times the
//! line type scale of the drawing and that of the object. So an object has
//! the same dashes at any zoom, as many of them and in the same places:
//! zooming in makes them longer on the screen, as it does the object. The
//! pattern is laid along the whole of an object, a polyline through all its
//! sides, and made a little longer or shorter so that the object takes a
//! whole number of rounds of it: an open one begins and ends with a whole
//! first dash, a closed one comes round to where it began. Seen from so far
//! off that its gaps would close up on the screen, an object is drawn
//! unbroken.

use crate::canvas::Dash;
use crate::geom::fmt_sig;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineType {
    /// Unbroken.
    Continuous,
    /// Dashes: an edge that is behind something.
    Hidden,
    /// A long dash and a short one in turn: an axis, the middle of a hole.
    Center,
}

/// The line types by the names they are listed and typed with.
pub const TYPES: &[(&str, LineType)] =
    &[("continuous", LineType::Continuous), ("hidden", LineType::Hidden), ("center", LineType::Center)];

/// The least a pattern is shrunk to, to get a whole round of it onto a
/// short object: a third.
pub const SMALLEST: f64 = 1.0 / 3.0;
/// The shortest the dashes at the two ends of an open object are made, in
/// the units of the pattern, once the rest of it is as small as it gets:
/// twice the gap beside them. An object too short even for that is drawn
/// unbroken.
pub const SHORTEST_END: f64 = 2.0;
/// The shortest a dash or a gap may be on the screen, in pixels, for a line
/// one pixel wide. Where the zoom would make one shorter, the object is
/// drawn unbroken: closed up further, the dashes could not be told from a
/// solid line, or from each other.
pub const LEAST_ON_SCREEN: f64 = 2.0;
/// How many pixels a unit of the pattern is in the sample of a line type
/// that a panel shows, for a line one pixel wide.
pub const SAMPLE: f64 = 2.0;
/// The least and the most a line type scale can be, the drawing's or an
/// object's.
pub const SCALE_MIN: f64 = 1e-6;
pub const SCALE_MAX: f64 = 1e6;

impl LineType {
    pub fn name(self) -> &'static str {
        TYPES.iter().find(|(_, kind)| *kind == self).map_or("", |(name, _)| name)
    }

    /// The line type a word names: one of `TYPES`, `solid` for continuous,
    /// `dashed` for hidden, or `centre`.
    pub fn named(word: &str) -> Option<LineType> {
        let lower = word.to_ascii_lowercase();
        let lower = match lower.as_str() {
            "solid" => "continuous",
            "dashed" => "hidden",
            "centre" => "center",
            other => other,
        };
        TYPES.iter().find(|(name, _)| *name == lower).map(|(_, kind)| *kind)
    }

    /// What is drawn and what is skipped in turn along a line, in drawing
    /// units at a line type scale of 1; nothing for a line that is not
    /// broken. The proportions are the usual ones of drafting: a hidden
    /// line's dashes are twice its gaps, a centre line's long dashes five
    /// times its short ones and its gaps.
    pub fn pattern(self) -> &'static [f64] {
        match self {
            LineType::Continuous => &[],
            LineType::Hidden => &[6.0, 3.0],
            LineType::Center => &[15.0, 3.0, 3.0, 3.0],
        }
    }

    /// The dashes for an object `length` long, in the units of the pattern
    /// as the dashes returned are; `closed` for a circle or a closed
    /// polyline. `None` when it is drawn unbroken: the type is continuous,
    /// or the object is shorter than the smallest round of the pattern.
    pub fn fit(self, length: f64, closed: bool) -> Option<Dash> {
        let parts = self.pattern();
        if parts.is_empty() || !length.is_finite() {
            return None;
        }
        let period = parts.iter().sum::<f64>();
        let first = parts[0];
        if closed {
            // Two rounds at least, where there is room, so that a small
            // circle is not a ring with one piece missing.
            let rounds = whole_rounds(length / period, 0.0).max(2.0);
            let by = Some(length / (rounds * period)).filter(|by| *by >= SMALLEST).unwrap_or(length / period);
            // It begins in the middle of a dash, so that the corner a
            // closed polyline begins and ends at is drawn from both sides.
            return (by >= SMALLEST).then(|| Dash::of(parts, by).from(first * by / 2.0));
        }
        let rounds = whole_rounds(length / period, first / period);
        let by = length / (rounds * period + first);
        if by >= SMALLEST {
            return Some(Dash::of(parts, by));
        }
        // Too short for one round and a dash in proportion: what lies
        // between the two end dashes is as small as it gets, and they share
        // what is left, so that a short centre line still has its short
        // dash in the middle.
        let mut own = [0.0; Dash::PARTS];
        for (to, from) in own.iter_mut().zip(parts) {
            *to = from * SMALLEST;
        }
        let ends = (length - (period - first) * SMALLEST) / 2.0;
        own[0] = ends;
        (ends >= SHORTEST_END).then(|| Dash::of(&own[..parts.len()], 1.0))
    }

    /// The dashes, in pixels, for an object `length` drawing units long
    /// seen at `zoom` pixels a unit and drawn `width` pixels wide, with
    /// the pattern `scale` times its size: the line type scale of the
    /// drawing times the object's own. The object has the same number of
    /// dashes whatever the zoom is. `None` when it is drawn unbroken: as
    /// `fit` says, or the zoom would leave a dash or a gap of it shorter
    /// on the screen than `least_on_screen` allows.
    pub fn on_screen(self, length: f64, closed: bool, scale: f64, zoom: f64, width: f64) -> Option<Dash> {
        let dash = self.fit(length / scale, closed)?.by(scale * zoom);
        (dash.shortest() >= least_on_screen(width) && dash.period().is_finite()).then_some(dash)
    }

    /// How the dashes lie along an object `length` drawing units long,
    /// drawn `width` pixels wide with the pattern `scale` times its size.
    /// `None` for an object that is unbroken at any zoom.
    pub fn laid(self, length: f64, closed: bool, scale: f64, width: f64) -> Option<Laid> {
        let dash = self.fit(length / scale, closed)?.by(scale);
        let round = dash.parts().to_vec();
        let rounds = if closed { length / dash.period() } else { (length - round[0]) / dash.period() };
        let solid_below = least_on_screen(width) / dash.shortest();
        solid_below.is_finite().then(|| Laid {
            dashes: rounds.round() as usize * (round.len() / 2) + !closed as usize,
            round,
            solid_below,
        })
    }

    /// The dashes of a sample `length` pixels long of a line `width` pixels
    /// wide, as a panel shows the line type: always the same size, and
    /// longer for a wide line, so that its gaps do not look like nicks in it.
    pub fn sample(self, length: f64, width: f64, closed: bool) -> Option<Dash> {
        let by = SAMPLE * widened(width);
        Some(self.fit(length / by, closed)?.by(by))
    }
}

/// How a line type lies along one object, in drawing units: the same at
/// any zoom.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    /// How many dashes the object has, long and short together.
    pub dashes: usize,
    /// The lengths of what is drawn and what is skipped in turn, in one
    /// round of the pattern as it is fitted to the object.
    pub round: Vec<f64>,
    /// The zoom, in pixels a drawing unit, below which the object is drawn
    /// unbroken, because its shortest dash or gap would be less on the
    /// screen than `least_on_screen` allows.
    pub solid_below: f64,
}

impl Laid {
    /// As `list` says it: `15 dashes of 6.07, gaps of 3.03`, or for a
    /// centre line `5 dashes, long 15.2 and short 3.04 in turn, gaps of
    /// 3.04`; then the zoom below which they are not drawn.
    pub fn text(&self) -> String {
        let size = |part: usize| fmt_sig(self.round[part], 3);
        let dashes = match self.round.len() {
            2 => format!("{} dashes of {}, gaps of {}", self.dashes, size(0), size(1)),
            _ => format!("{} dashes, long {} and short {} in turn, gaps of {}", self.dashes, size(0), size(2), size(1)),
        };
        format!("{dashes}; drawn unbroken when zoomed out below {} px/unit", fmt_sig(self.solid_below, 3))
    }
}

/// The shortest a dash or a gap of a line `width` pixels wide may be on
/// the screen, in pixels: `LEAST_ON_SCREEN`, or half the width of the line
/// where that is more, since a gap much narrower than the line is wide is
/// a nick in it and not a gap.
pub fn least_on_screen(width: f64) -> f64 {
    LEAST_ON_SCREEN.max(width / 2.0)
}

/// Whether `scale` can be a line type scale: more than nothing, and within
/// what `SCALE_MIN` and `SCALE_MAX` allow.
pub fn scale_allowed(scale: f64) -> bool {
    (SCALE_MIN..=SCALE_MAX).contains(&scale)
}

/// Why `scale`, which is not allowed, cannot be a line type scale.
pub fn scale_rule(scale: f64) -> String {
    if scale <= 0.0 {
        "it has to be more than 0. Type a number such as 0.5 or 2.".to_string()
    } else {
        format!("it has to be from {SCALE_MIN} to {SCALE_MAX}.")
    }
}

/// How many whole rounds of a pattern, with `over` of a round more at the
/// end, go on a length that is `rounds` rounds long: at least one, and of
/// the two whole numbers either side the one that changes the size of the
/// pattern by the smaller factor. Rounding to the nearer would stretch a
/// pattern more readily than it shrinks it: on two and a half rounds, two
/// are a quarter longer each, three only a sixth shorter.
fn whole_rounds(rounds: f64, over: f64) -> f64 {
    let fewer = (rounds - over).floor().max(1.0);
    let more = fewer + 1.0;
    if rounds * rounds <= (fewer + over) * (more + over) { fewer } else { more }
}

/// How many times longer the dashes and gaps of a sample `width` pixels
/// wide are than those of one a pixel wide: a quarter more for each pixel.
pub fn widened(width: f64) -> f64 {
    1.0 + (width - 1.0).max(0.0) / 4.0
}

/// The names of the line types, for a prompt or a complaint.
pub fn names() -> String {
    TYPES.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lengths of what is drawn and skipped along an object `length`
    /// long, as the dashes returned would break it, each to a tenth of a pixel.
    fn laid(dash: Dash, length: f64) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        let (mut drawn, mut run) = (dash.covers(0.0, length), 0.0);
        let steps = (length * 100.0).round() as usize;
        for i in 0..steps {
            let now = dash.covers((i as f64 + 0.5) / 100.0, length);
            if now != drawn {
                out.push((run * 10.0f64).round() / 10.0);
                (drawn, run) = (now, 0.0);
            }
            run += 0.01;
        }
        out.push((run * 10.0f64).round() / 10.0);
        out
    }

    #[test]
    fn names_are_read_and_unknown_ones_are_not() {
        for (name, kind) in TYPES {
            assert_eq!(LineType::named(name), Some(*kind));
            assert_eq!(kind.name(), *name);
            assert!(names().contains(name));
        }
        assert_eq!(LineType::named("Hidden"), Some(LineType::Hidden));
        assert_eq!(LineType::named("dashed"), Some(LineType::Hidden));
        assert_eq!(LineType::named("centre"), Some(LineType::Center));
        assert_eq!(LineType::named("CENTER"), Some(LineType::Center));
        assert_eq!(LineType::named("solid"), Some(LineType::Continuous));
        for unknown in ["dotted", "phantom", "dash", "hid", "", "hidden2", "1"] {
            assert_eq!(LineType::named(unknown), None, "{unknown}");
        }
        assert_eq!(names(), "continuous, hidden, center");
    }

    #[test]
    fn a_continuous_line_is_never_broken() {
        for length in [0.0, 5.0, 100.0, 1e9] {
            assert_eq!(LineType::Continuous.sample(length, 1.0, false), None);
            assert_eq!(LineType::Continuous.sample(length, 3.0, true), None);
        }
    }

    #[test]
    fn an_open_object_begins_and_ends_with_a_whole_dash() {
        // 48 pixels: dash, gap, dash, gap, dash, exactly as the pattern has them
        let dash = LineType::Hidden.sample(48.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 48.0), [12.0, 6.0, 12.0, 6.0, 12.0]);
        // 100 pixels is 5 rounds and a dash (102) made a little shorter
        let dash = LineType::Hidden.sample(100.0, 1.0, false).unwrap();
        let parts = laid(dash, 100.0);
        assert_eq!(parts.len(), 11);
        assert!(parts.iter().step_by(2).all(|on| (on - 11.8).abs() < 0.11), "{parts:?}");
        assert!(parts.iter().skip(1).step_by(2).all(|off| (off - 5.9).abs() < 0.11), "{parts:?}");
        // a centre line: long, short, long, with the short dash in the middle
        let dash = LineType::Center.sample(78.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 78.0), [30.0, 6.0, 6.0, 6.0, 30.0]);
        // and two rounds of it: a long dash in the middle
        let dash = LineType::Center.sample(126.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 126.0), [30.0, 6.0, 6.0, 6.0, 30.0, 6.0, 6.0, 6.0, 30.0]);
    }

    #[test]
    fn the_dashes_are_the_same_size_at_any_length() {
        // Whatever the length, from the first that takes two rounds to one
        // a million million times that, the dashes are within a fifth of
        // what the pattern says: fitting an object never closes them up
        // or draws them out.
        let mut length = 48.0;
        while length < 1e13 {
            for (kind, first) in [(LineType::Hidden, 12.0), (LineType::Center, 30.0)] {
                if length < 2.0 * SAMPLE * kind.pattern().iter().sum::<f64>() + first {
                    continue;
                }
                let dash = kind.sample(length, 1.0, false).unwrap();
                let by = dash.period() / (SAMPLE * kind.pattern().iter().sum::<f64>());
                assert!((0.8..=1.2).contains(&by), "{kind:?} at {length}: {by}");
                // a whole number of rounds and one dash more
                let rounds = (length - first * by) / dash.period();
                assert!((rounds - rounds.round()).abs() < 1e-6 * rounds.max(1.0), "{kind:?} at {length}: {rounds}");
            }
            length *= 1.37;
        }
    }

    #[test]
    fn the_pattern_is_shrunk_as_readily_as_it_is_stretched() {
        assert_eq!(whole_rounds(2.0, 0.0), 2.0);
        // two and a half rounds: three shorter ones, not two longer ones
        assert_eq!(whole_rounds(2.5, 0.0), 3.0);
        assert_eq!(whole_rounds(2.44, 0.0), 2.0);
        assert_eq!(whole_rounds(2.46, 0.0), 3.0);
        // never none
        assert_eq!(whole_rounds(0.2, 0.0), 1.0);
        assert_eq!(whole_rounds(0.2, 0.6), 1.0);
        // with most of a round over at the end: 2.4 rounds and that are 3 rounds long in all
        assert_eq!(whole_rounds(3.0, 0.6), 2.0);
        assert_eq!(whole_rounds(3.2, 0.6), 3.0);
        // a hidden line of 57 pixels could have 3 dashes of 14.3 or 4 of 10.4: the 4 are
        // nearer 12 in proportion. One of 56 has 3 of 14.
        assert_eq!(laid(LineType::Hidden.sample(57.0, 1.0, false).unwrap(), 57.0).len(), 7);
        assert_eq!(laid(LineType::Hidden.sample(56.0, 1.0, false).unwrap(), 56.0).len(), 5);
        // right up to the longest line there can be on the screen
        assert_eq!(whole_rounds(1e12 + 0.3, 0.0), 1e12);
        assert_eq!(whole_rounds(1e12 + 0.7, 0.0), 1e12 + 1.0);
    }

    #[test]
    fn a_short_object_takes_a_smaller_pattern_and_a_shorter_one_none() {
        // one round and a dash, down to a third of the size
        let dash = LineType::Hidden.sample(15.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 15.0), [6.0, 3.0, 6.0]);
        let dash = LineType::Hidden.sample(10.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 10.0), [4.0, 2.0, 4.0]);
        assert_eq!(LineType::Hidden.sample(9.9, 1.0, false), None);
        let dash = LineType::Center.sample(26.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 26.0), [10.0, 2.0, 2.0, 2.0, 10.0]);
        // shorter than that, a centre line keeps its short dash and its gaps at 2 pixels and
        // gives up length at its ends, down to 4 pixels each
        let dash = LineType::Center.sample(20.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 20.0), [7.0, 2.0, 2.0, 2.0, 7.0]);
        let dash = LineType::Center.sample(14.0, 1.0, false).unwrap();
        assert_eq!(laid(dash, 14.0), [4.0, 2.0, 2.0, 2.0, 4.0]);
        assert_eq!(LineType::Center.sample(13.9, 1.0, false), None);
        // a wide line needs more room for the same
        assert!(LineType::Center.sample(27.9, 5.0, false).is_none() && LineType::Center.sample(28.0, 5.0, false).is_some());
        // nothing odd for no length at all, or one that is not a number
        assert_eq!(LineType::Hidden.sample(0.0, 1.0, false), None);
        assert_eq!(LineType::Hidden.sample(f64::NAN, 1.0, false), None);
        assert_eq!(LineType::Hidden.sample(f64::INFINITY, 1.0, true), None);
    }

    #[test]
    fn a_closed_object_comes_round_to_where_it_began() {
        // 90 pixels round: 5 rounds of 18, begun half way along a dash
        let dash = LineType::Hidden.sample(90.0, 1.0, true).unwrap();
        assert_eq!(laid(dash, 90.0), [6.0, 6.0, 12.0, 6.0, 12.0, 6.0, 12.0, 6.0, 12.0, 6.0, 6.0]);
        // a centre line round a circle: the long dashes all alike
        let dash = LineType::Center.sample(100.0, 1.0, true).unwrap();
        let parts = laid(dash, 100.0);
        assert_eq!(parts.len(), 9);
        assert!((parts[0] + parts[8] - parts[4]).abs() < 0.11, "{parts:?}");
        // a small circle has two dashes while there is room for two, then one, then none
        assert_eq!(laid(LineType::Hidden.sample(12.0, 1.0, true).unwrap(), 12.0), [2.0, 2.0, 4.0, 2.0, 2.0]);
        assert_eq!(laid(LineType::Hidden.sample(9.0, 1.0, true).unwrap(), 9.0), [3.0, 3.0, 3.0]);
        assert_eq!(LineType::Hidden.sample(5.9, 1.0, true), None);
    }

    #[test]
    fn a_wider_line_has_longer_dashes() {
        assert_eq!(widened(1.0), 1.0);
        assert_eq!(widened(2.0), 1.25);
        assert_eq!(widened(8.0), 2.75);
        assert_eq!(widened(0.5), 1.0);
        // width 5: twice the size, so 96 pixels take what 48 take at width 1
        let dash = LineType::Hidden.sample(96.0, 5.0, false).unwrap();
        assert_eq!(laid(dash, 96.0), [24.0, 12.0, 24.0, 12.0, 24.0]);
    }

    #[test]
    fn the_pattern_is_in_drawing_units() {
        // 24 units: dash, gap, dash, gap, dash, exactly as the pattern has them
        assert_eq!(laid(LineType::Hidden.fit(24.0, false).unwrap(), 24.0), [6.0, 3.0, 6.0, 3.0, 6.0]);
        assert_eq!(laid(LineType::Center.fit(39.0, false).unwrap(), 39.0), [15.0, 3.0, 3.0, 3.0, 15.0]);
        // the smallest: a third of the size, and for a centre line ends of twice a gap
        assert_eq!(laid(LineType::Hidden.fit(5.0, false).unwrap(), 5.0), [2.0, 1.0, 2.0]);
        assert_eq!(LineType::Hidden.fit(4.9, false), None);
        assert_eq!(laid(LineType::Center.fit(7.0, false).unwrap(), 7.0), [2.0, 1.0, 1.0, 1.0, 2.0]);
        assert_eq!(LineType::Center.fit(6.9, false), None);
        // a sample in a panel is the same pattern at two pixels a unit
        assert_eq!(laid(LineType::Hidden.sample(48.0, 1.0, false).unwrap(), 48.0), [12.0, 6.0, 12.0, 6.0, 12.0]);
    }

    /// The dashes and gaps along an object `length` units long seen at
    /// `zoom` pixels a unit, in drawing units to a tenth.
    fn seen(kind: LineType, length: f64, closed: bool, scale: f64, zoom: f64) -> Option<Vec<f64>> {
        let dash = kind.on_screen(length, closed, scale, zoom, 1.0)?;
        Some(laid(dash.by(1.0 / zoom), length))
    }

    #[test]
    fn an_object_has_the_same_dashes_at_any_zoom() {
        // the groove of the plate, 129.13 long; a circle of radius 35; a centre line of 220
        for (kind, length, closed, dashes) in
            [(LineType::Hidden, 129.132741229, false, 15), (LineType::Hidden, 219.911485751, true, 24), (LineType::Center, 220.0, false, 19)]
        {
            let at_one = seen(kind, length, closed, 1.0, 1.0).unwrap();
            // a closed one begins and ends in the middle of the same dash
            assert_eq!(at_one.len().div_ceil(2) - closed as usize, dashes, "{kind:?} of {length}");
            assert_eq!(kind.laid(length, closed, 1.0, 1.0).unwrap().dashes, dashes);
            for zoom in [0.75, 3.554, 19.12, 400.0, 1e6] {
                assert_eq!(seen(kind, length, closed, 1.0, zoom).unwrap(), at_one, "{kind:?} of {length} at {zoom}");
            }
        }
    }

    #[test]
    fn the_scale_makes_the_dashes_longer_and_fewer() {
        // 200 units: 22 rounds and a dash at 1, 10 at 2, 44 at a half
        let dashes = |scale: f64| LineType::Hidden.laid(200.0, false, scale, 1.0).unwrap();
        assert_eq!([dashes(1.0).dashes, dashes(2.0).dashes, dashes(0.5).dashes], [23, 11, 45]);
        assert!((dashes(2.0).round[0] - 12.5).abs() < 1e-9 && (dashes(2.0).round[1] - 6.25).abs() < 1e-9);
        // twice the scale on twice the length is the same dashes, twice the size
        let (one, two) = (LineType::Center.laid(63.0, false, 1.0, 1.0).unwrap(), LineType::Center.laid(126.0, false, 2.0, 1.0).unwrap());
        assert_eq!(one.dashes, two.dashes);
        assert_eq!(one.round.iter().map(|part| part * 2.0).collect::<Vec<_>>(), two.round);
        // an object too short for the scale is not broken: 5 units is the least at 1, 10 at 2
        assert!(LineType::Hidden.laid(5.0, false, 1.0, 1.0).is_some() && LineType::Hidden.laid(9.9, false, 2.0, 1.0).is_none());
        assert_eq!(LineType::Hidden.on_screen(9.9, false, 2.0, 50.0, 1.0), None);
        assert_eq!(LineType::Continuous.laid(200.0, false, 1.0, 1.0), None);
        // as list says it
        assert_eq!(dashes(2.0).text(), "11 dashes of 12.5, gaps of 6.25; drawn unbroken when zoomed out below 0.32 px/unit");
        assert_eq!(
            LineType::Center.laid(39.0, false, 1.0, 1.0).unwrap().text(),
            "3 dashes, long 15 and short 3 in turn, gaps of 3; drawn unbroken when zoomed out below 0.667 px/unit"
        );
    }

    #[test]
    fn seen_from_too_far_off_an_object_is_unbroken() {
        // 24 units of hidden line have gaps of 3: two pixels at two thirds of a pixel a unit
        let below = |kind: LineType, length: f64, scale: f64, width: f64| kind.laid(length, false, scale, width).unwrap().solid_below;
        assert!((below(LineType::Hidden, 24.0, 1.0, 1.0) - 2.0 / 3.0).abs() < 1e-12);
        assert!(LineType::Hidden.on_screen(24.0, false, 1.0, 0.67, 1.0).is_some());
        assert_eq!(LineType::Hidden.on_screen(24.0, false, 1.0, 0.66, 1.0), None);
        // at twice the scale, from half as far in; the gaps of a centre line are the same 3
        assert!((below(LineType::Hidden, 48.0, 2.0, 1.0) - 1.0 / 3.0).abs() < 1e-12);
        assert!((below(LineType::Center, 39.0, 1.0, 1.0) - 2.0 / 3.0).abs() < 1e-12);
        // a short object with a smaller pattern gives up sooner: gaps of 1 unit
        assert!((below(LineType::Hidden, 5.0, 1.0, 1.0) - 2.0).abs() < 1e-12);
        // and so does a wide line, whose gaps have to be half its width
        assert_eq!([least_on_screen(1.0), least_on_screen(4.0), least_on_screen(8.0)], [2.0, 2.0, 4.0]);
        assert!((below(LineType::Hidden, 24.0, 1.0, 8.0) - 4.0 / 3.0).abs() < 1e-12);
        assert_eq!(LineType::Hidden.on_screen(24.0, false, 1.0, 1.3, 8.0), None);
        // nothing odd at the ends of what a scale and a zoom can be
        for (scale, zoom) in [(SCALE_MIN, 1e-9), (SCALE_MAX, 1e12), (SCALE_MIN, 1e12), (SCALE_MAX, 1e-9)] {
            for length in [0.0, 1e-9, 24.0, 1e12] {
                let dash = LineType::Center.on_screen(length, true, scale, zoom, 1.0);
                assert!(dash.is_none_or(|dash| dash.period().is_finite() && dash.shortest() >= 2.0), "{length} at {scale} and {zoom}");
            }
        }
    }

    #[test]
    fn a_scale_is_more_than_nothing() {
        for scale in [0.0, -1.0, -0.5, f64::NAN, f64::INFINITY, 1e-7, 1e7] {
            assert!(!scale_allowed(scale), "{scale}");
        }
        for scale in [SCALE_MIN, 0.001, 0.5, 1.0, 2.0, 48.0, SCALE_MAX] {
            assert!(scale_allowed(scale), "{scale}");
        }
        assert_eq!(scale_rule(0.0), "it has to be more than 0. Type a number such as 0.5 or 2.");
        assert_eq!(scale_rule(-3.0), scale_rule(0.0));
        assert_eq!(scale_rule(1e7), "it has to be from 0.000001 to 1000000.");
    }
}
