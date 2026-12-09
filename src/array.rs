//! Arrays: copies of objects in rows and columns, or round a centre.
//!
//! Every copy is worked out from the original and never from the copy
//! before it, so nothing adds up along a row or round a circle: the tenth
//! column is nine spacings from the first, rounded once, and the last hole
//! of a bolt circle is as true as the second.
//!
//! The working is done in `exact.rs`, further than a stored number goes,
//! and only the result is rounded: three spacings of 12.7 are 38.1 and not
//! 38.099999999999994, and a hole turned 60 degrees about the origin from
//! 50,0 is at 25 and the stored number nearest 43.301270189221932...
//!
//! Nothing here changes the drawing. `grid` and `round` return the copies,
//! or say why there can be none.
//!
//! `rotate` and `scale` are worked out here too, the same way (`turned`,
//! `scaled`): a selection turned about a point, or made so many times the
//! size about one.

use crate::dimension::Measure;
use crate::drawing::{Entity, Vertex};
use crate::exact::{Fine, sin_cos, total};
use crate::geom::{Bounds, Point};
use crate::hatch::Fill;

/// The most objects one array may add.
pub const MOST: usize = 10_000;

/// Why an array cannot be made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// A copy of this object, by its place among those given, would lie
    /// exactly on the object itself: a circle turned about its own centre.
    Still(usize),
    /// The point that carries copies round is the centre, so none of them
    /// would move.
    Centered,
}

/// A coordinate `steps` spacings of `gap` on. With no step it is copied,
/// not worked out.
fn stepped(v: f64, gap: f64, steps: usize) -> f64 {
    if steps == 0 { v } else { total(&[(v, 1), (gap, steps as i64)]) }
}

/// A turn about a centre: its angle in degrees, counterclockwise, with the
/// sine and cosine of that.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    degrees: f64,
    sin: Fine,
    cos: Fine,
}

impl Turn {
    /// The turn that is `steps` of the `parts` equal parts of an angle of
    /// `fill` degrees, taken as the decimal `list` would show for it.
    fn of(fill: f64, steps: usize, parts: f64) -> Turn {
        let (sin, cos) = sin_cos(Fine::listed(fill).times(Fine::of(steps as f64)), parts);
        Turn { degrees: fill * steps as f64 / parts, sin, cos }
    }

    /// Where the turn about `center` takes `p`, before it is rounded.
    ///
    /// The numbers given are right to half a step each, so what comes out
    /// is right to a step of a number the size of the distance from the
    /// centre. Where a round number lies within two such steps of it, the
    /// point is meant to be there: 0 for a point that comes to lie on an
    /// axis, 25 for half of 50.
    fn about(&self, p: Point, center: Point) -> (Fine, Fine) {
        let (cx, cy) = (Fine::listed(center.x), Fine::listed(center.y));
        let (x, y) = (Fine::listed(p.x).minus(cx), Fine::listed(p.y).minus(cy));
        let near = 2.0 * f64::EPSILON * x.rounded().abs().max(y.rounded().abs());
        let across = x.times(self.cos).minus(y.times(self.sin)).settled(near);
        let up = x.times(self.sin).plus(y.times(self.cos)).settled(near);
        (cx.plus(across), cy.plus(up))
    }

    /// Where the turn about `center` takes `p`: each coordinate the stored
    /// number nearest where it truly goes.
    fn takes(&self, p: Point, center: Point) -> Point {
        let (x, y) = self.about(p, center);
        Point::new(x.rounded(), y.rounded())
    }
}

/// An angle of an arc after a turn of `by` degrees, in [0, 360).
fn swung(angle: f64, by: f64) -> f64 {
    let a = (angle + by).rem_euclid(360.0);
    if a >= 360.0 { 0.0 } else { a }
}

/// `entity` with every point of it put where `at` says, and its angles
/// turned by `by` degrees. Radii and bulges stay as they are.
fn placed(entity: &Entity, at: impl Fn(Point) -> Point, by: f64) -> Entity {
    match entity {
        Entity::Line { a, b } => Entity::Line { a: at(*a), b: at(*b) },
        Entity::Circle { center, radius } => Entity::Circle { center: at(*center), radius: *radius },
        Entity::Arc { center, radius, start, end, from, to } => Entity::Arc {
            center: at(*center),
            radius: *radius,
            start: swung(*start, by),
            end: swung(*end, by),
            from: at(*from),
            to: at(*to),
        },
        Entity::Polyline { verts, closed } => {
            Entity::Polyline { verts: verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect(), closed: *closed }
        }
        // A dimension turned a quarter of the way round measures up what
        // it measured across; turned by any other angle it can only go on
        // measuring along the line between its two points.
        Entity::Dimension { a, b, at: line, kind, style } => {
            let quarters = (by / 90.0).rem_euclid(4.0);
            let kind = match (*kind, quarters == 1.0 || quarters == 3.0, quarters == 0.0 || quarters == 2.0) {
                (Measure::Aligned, ..) | (_, false, false) => Measure::Aligned,
                (kind, false, true) => kind,
                (Measure::Level, true, _) => Measure::Upright,
                (Measure::Upright, true, _) => Measure::Level,
            };
            Entity::Dimension { a: at(*a), b: at(*b), at: at(*line), kind, style: *style }
        }
        Entity::Radial { center, radius, at: text, across, sweep, style } => Entity::Radial {
            center: at(*center),
            radius: *radius,
            at: at(*text),
            across: *across,
            sweep: sweep.map(|(start, end)| (swung(start, by), swung(end, by))),
            style: *style,
        },
        Entity::Angular { legs, back, at: arc, style } => {
            Entity::Angular { legs: legs.map(|leg| leg.map(&at)), back: *back, at: at(*arc), style: *style }
        }
        // A text turns with the rest: it reads the way it read, turned by as much.
        Entity::Text { at: point, height, angle, justify, lines } => {
            Entity::Text { at: at(*point), height: *height, angle: swung(*angle, by), justify: *justify, lines: lines.clone() }
        }
        // So do the lines of a hatch, which run the same way turned half round.
        Entity::Hatch { loops, fill, origin } => Entity::Hatch {
            loops: loops.iter().map(|verts| verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect()).collect(),
            fill: match *fill {
                Fill::Lines { angle, spacing } => Fill::Lines { angle: swung(angle, by) % 180.0, spacing },
                Fill::Solid => Fill::Solid,
            },
            origin: at(*origin),
        },
        // A leader turns point by point; its note stays level.
        Entity::Leader { points, text, style } => Entity::Leader { points: points.iter().map(|p| at(*p)).collect(), text: text.clone(), style: *style },
        // An inserted block goes where its point goes, turned as it was
        // put in and no further. `rotate`, `scale` and an array that
        // turns its copies refuse one.
        Entity::Insert { block, at: point, angle } => Entity::Insert { block: block.clone(), at: at(*point), angle: *angle },
    }
}

/// `objects` turned about `center` by `degrees`, counterclockwise: what
/// `rotate` makes of them. Each coordinate is the stored number nearest
/// where the turn truly takes it, as for the copies of an array.
pub fn turned(objects: &[Entity], center: Point, degrees: f64) -> Vec<Entity> {
    let turn = Turn::of(degrees, 1, 1.0);
    objects.iter().map(|object| placed(object, |p| turn.takes(p, center), turn.degrees)).collect()
}

/// `objects` made `factor` times the size, about `base`, which stays where
/// it is: what `scale` makes of them. Every distance from the base, and
/// every radius, is multiplied in decimal on the numbers as `list` shows
/// them and rounded once: 12.7 scaled by 3 is 38.1. So is the height of a
/// text. Angles and bulges stay as they are.
pub fn scaled(objects: &[Entity], base: Point, factor: f64) -> Vec<Entity> {
    let by = Fine::listed(factor);
    let along = |v: f64, from: f64| if v == from { v } else { Fine::listed(v).minus(Fine::listed(from)).times(by).plus(Fine::listed(from)).rounded() };
    let at = |p: Point| Point::new(along(p.x, base.x), along(p.y, base.y));
    let sized = |radius: f64| Fine::listed(radius).times(by).rounded();
    let one = |object: &Entity| match placed(object, at, 0.0) {
        Entity::Circle { center, radius } => Entity::Circle { center, radius: sized(radius) },
        Entity::Arc { center, radius, start, end, from, to } => Entity::Arc { center, radius: sized(radius), start, end, from, to },
        Entity::Radial { center, radius, at, across, sweep, style } => Entity::Radial { center, radius: sized(radius), at, across, sweep, style },
        Entity::Text { at, height, angle, justify, lines } => Entity::Text { at, height: sized(height), angle, justify, lines },
        // The lines of a hatch are as many times as far apart.
        Entity::Hatch { loops, fill: Fill::Lines { angle, spacing }, origin } => {
            Entity::Hatch { loops, fill: Fill::Lines { angle, spacing: sized(spacing) }, origin }
        }
        other => other,
    };
    objects.iter().map(one).collect()
}

/// Whether `copy` is `original` over again, in the same place.
fn on_itself(copy: &Entity, original: &Entity) -> bool {
    match (copy, original) {
        (Entity::Line { a, b }, Entity::Line { a: was_a, b: was_b }) => (a, b) == (was_a, was_b) || (a, b) == (was_b, was_a),
        _ => copy == original,
    }
}

/// The copies of one place in an array: each object as `place` puts it.
fn copies(objects: &[Entity], place: impl Fn(&Entity) -> Entity, into: &mut Vec<Entity>) -> Result<(), Why> {
    for (i, object) in objects.iter().enumerate() {
        let copy = place(object);
        if on_itself(&copy, object) {
            return Err(Why::Still(i));
        }
        into.push(copy);
    }
    Ok(())
}

/// The copies that make `objects` into `rows` rows and `cols` columns,
/// each row `up` above the one before and each column `across` to the
/// right of the one before; a negative distance goes the other way.
///
/// They come row by row, the rest of the originals' own row first, and
/// within one place in the order of `objects`. A coordinate is the
/// original's plus so many times the distance, rounded once.
pub fn grid(objects: &[Entity], rows: usize, cols: usize, up: f64, across: f64) -> Result<Vec<Entity>, Why> {
    let mut made = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            if (row, col) != (0, 0) {
                let at = |p: Point| Point::new(stepped(p.x, across, col), stepped(p.y, up, row));
                copies(objects, |object| placed(object, at, 0.0), &mut made)?;
            }
        }
    }
    Ok(made)
}

/// How far apart, in degrees, `count` places are that fill `fill` degrees
/// round a centre, the original's place among them. Through a full turn
/// the last is one step short of the first; through less, the last is at
/// the far end of the angle.
pub fn step(count: usize, fill: f64) -> f64 {
    fill / gaps(count, fill)
}

/// The number of steps the fill angle is divided into.
fn gaps(count: usize, fill: f64) -> f64 {
    (if fill.abs() == 360.0 { count } else { count - 1 }) as f64
}

/// The copies that make `objects` into `count` round `center`, through
/// `fill` degrees: counterclockwise, or clockwise for a negative angle.
/// `count` is 2 or more and `fill` is not zero.
///
/// Each copy is the objects turned about the centre. With a point in
/// `loose` they are not turned: each copy is the objects moved, as they
/// stand, so that this point of them goes to where the turn takes it.
///
/// They come in order round the centre, and within one place in the order
/// of `objects`.
pub fn round(objects: &[Entity], center: Point, count: usize, fill: f64, loose: Option<Point>) -> Result<Vec<Entity>, Why> {
    let mut made = Vec::new();
    for k in 1..count {
        let turn = Turn::of(fill, k, gaps(count, fill));
        match loose {
            None => copies(objects, |object| placed(object, |p| turn.takes(p, center), turn.degrees), &mut made)?,
            Some(from) => {
                // How far the point carried goes, kept unrounded so that
                // every other point goes exactly as far.
                let (x, y) = turn.about(from, center);
                let (dx, dy) = (x.minus(Fine::listed(from.x)), y.minus(Fine::listed(from.y)));
                if (x.rounded(), y.rounded()) == (from.x, from.y) {
                    return Err(Why::Centered);
                }
                let along = |v: f64, by: Fine| Fine::listed(v).plus(by).rounded();
                let at = |p: Point| Point::new(along(p.x, dx), along(p.y, dy));
                copies(objects, |object| placed(object, at, 0.0), &mut made)?;
            }
        }
    }
    Ok(made)
}

/// The middle of the box around `objects`: the point that carries copies
/// round a centre when none is given.
pub fn middle(objects: &[Entity]) -> Option<Point> {
    let around = objects.iter().map(Entity::bounds).reduce(Bounds::union)?;
    Some(Point::new(total(&[(around.min.x, 1), (around.max.x, 1)]) / 2.0, total(&[(around.min.y, 1), (around.max.y, 1)]) / 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dimstyle::Style;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn hole(x: f64, y: f64, radius: f64) -> Entity {
        Entity::Circle { center: p(x, y), radius }
    }

    fn centers(made: &[Entity]) -> Vec<(f64, f64)> {
        made.iter()
            .map(|e| match e {
                Entity::Circle { center, .. } => (center.x, center.y),
                other => panic!("{other:?} is not a circle"),
            })
            .collect()
    }

    /// A small generator of numbers that look random, the same every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        /// A number between -span and span with up to `places` decimals.
        fn decimal(&mut self, span: i64, places: u32) -> f64 {
            let scale = 10i64.pow(places);
            let whole = (self.next() % (2 * span * scale) as u64) as i64 - span * scale;
            format!("{}{}.{:0>width$}", if whole < 0 { "-" } else { "" }, whole.abs() / scale, whole.abs() % scale, width = places as usize)
                .parse()
                .unwrap()
        }
    }

    #[test]
    fn six_holes_on_a_radius_of_50_land_exactly() {
        // 25 times the root of 3 is 43.301270189221932338...; the stored number nearest it is
        // the root of 1875 as the machine takes it, and shows as 43.30127018922193
        let rise = 1875f64.sqrt();
        assert_eq!(format!("{rise}"), "43.30127018922193");
        let made = round(&[hole(50.0, 0.0, 5.0)], Point::ORIGIN, 6, 360.0, None).unwrap();
        assert_eq!(centers(&made), [(25.0, rise), (-25.0, rise), (-50.0, 0.0), (-25.0, -rise), (25.0, -rise)]);
        assert!(made.iter().all(|e| matches!(e, Entity::Circle { radius, .. } if *radius == 5.0)));
        // nothing is a negative zero, which would list as 0 but is another number
        assert!(centers(&made).iter().all(|&(x, y)| (x != 0.0 || x.is_sign_positive()) && (y != 0.0 || y.is_sign_positive())));
        // the other way round the same holes come in the other order
        let back = round(&[hole(50.0, 0.0, 5.0)], Point::ORIGIN, 6, -360.0, None).unwrap();
        assert_eq!(centers(&back), centers(&made).into_iter().rev().collect::<Vec<_>>());
        // from the top: the first hole at 0,50
        let made = round(&[hole(0.0, 50.0, 5.0)], Point::ORIGIN, 6, 360.0, None).unwrap();
        assert_eq!(centers(&made), [(-rise, 25.0), (-rise, -25.0), (0.0, -50.0), (rise, -25.0), (rise, 25.0)]);
        // about a centre that is no round number in binary, from a hole that is none either:
        // every coordinate is the stored number nearest the true one, 50.2 + 43.3012701892219323...
        let made = round(&[hole(150.1, 50.2, 4.0)], p(100.1, 50.2), 6, 360.0, None).unwrap();
        assert_eq!(
            centers(&made),
            [(125.1, 93.50127018922193), (75.1, 93.50127018922193), (50.1, 50.2), (75.1, 6.898729810778067), (125.1, 6.898729810778067)]
        );
        // a hole typed as 50<30 is stored at 43.30127018922194,25, a step beyond the true
        // place. Turned by 60 degrees it is taken to be meant on the Y axis, at 0,50 and not
        // at 0.000000000000004,50.00000000000001; the hole opposite the first mirrors it
        let Point { x, y } = Point::ORIGIN.polar(50.0, 30.0);
        let made = round(&[hole(x, y, 5.0)], Point::ORIGIN, 6, 360.0, None).unwrap();
        assert_eq!(centers(&made), [(0.0, 50.0), (-x, 25.0), (-x, -25.0), (0.0, -50.0), (x, -25.0)]);
    }

    #[test]
    fn a_full_turn_leaves_no_copy_on_the_original_and_less_ends_on_the_angle() {
        // 4 through 360: 90 apart, and no fifth on top of the first
        let made = round(&[hole(50.0, 0.0, 5.0)], Point::ORIGIN, 4, 360.0, None).unwrap();
        assert_eq!(centers(&made), [(0.0, 50.0), (-50.0, 0.0), (0.0, -50.0)]);
        assert_eq!(step(4, 360.0), 90.0);
        assert_eq!(step(4, -360.0), -90.0);
        // 4 through 90: 30 apart, the last at the end of the angle
        let rise = 1875f64.sqrt();
        let made = round(&[hole(50.0, 0.0, 5.0)], Point::ORIGIN, 4, 90.0, None).unwrap();
        assert_eq!(centers(&made), [(rise, 25.0), (25.0, rise), (0.0, 50.0)]);
        assert_eq!(step(4, 90.0), 30.0);
        // clockwise
        let made = round(&[hole(50.0, 0.0, 5.0)], Point::ORIGIN, 4, -90.0, None).unwrap();
        assert_eq!(centers(&made), [(rise, -25.0), (25.0, -rise), (0.0, -50.0)]);
        // 2 through 180 is one copy, opposite; 2 through 360 is the same one
        for fill in [180.0, 360.0, -180.0, -360.0] {
            let made = round(&[hole(50.5, 0.25, 5.0)], p(0.1, 0.2), 2, fill, None).unwrap();
            assert_eq!(centers(&made), [(-50.3, 0.15)], "{fill}");
        }
        // for every count the copies and the original are that many different places, each
        // as far from the centre as the original to within a rounding, and each the mirror
        // image of the one as far round the other way
        for count in 2..=400usize {
            let made = round(&[hole(80.0, 0.0, 1.0)], p(30.0, 0.0), count, 360.0, None).unwrap();
            let at = centers(&made);
            assert_eq!(at.len(), count - 1);
            for (k, &(x, y)) in at.iter().enumerate() {
                assert!(((x - 30.0).hypot(y) - 50.0).abs() <= 1.5e-14, "{count}: {x},{y}");
                assert_eq!(at[count - 2 - k], (x, -y + 0.0), "{count}: copy {k}");
                assert_ne!((x, y), (80.0, 0.0), "{count}: copy {k} is on the original");
            }
            let mut sorted = at.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            sorted.dedup();
            assert_eq!(sorted.len(), count - 1, "{count}: two copies in one place");
        }
    }

    #[test]
    fn a_turned_point_is_the_stored_number_nearest_where_it_truly_goes() {
        // centre, point, how many in all, the angle filled, which copy, and where that copy
        // of the point is, worked out to 80 digits elsewhere and rounded once
        #[rustfmt::skip]
        let cases: [((f64, f64), (f64, f64), usize, f64, usize, (f64, f64)); 56] = [
            ((-18.14, 77.76), (-277.89, 661.16), 41, 360.0, 22, (367.7071234463436, -431.10896135270633)),
            ((-368.5, -371.6), (-3.7, -3.3), 13, -45.0, 12, (149.879981287858, -369.1251262658471)),
            ((69.0, -191.0), (-36.0, -31.0), 17, 360.0, 14, (165.42359926027345, -25.689717483472332)),
            ((184.495, -765.819), (-3.085, -19.318), 4, 360.0, 1, (-562.006, -953.399)),
            ((-783.0, 457.0), (7.0, 29.0), 14, 360.0, 6, (-1309.0631653005962, 1185.3828293651063)),
            ((28.44, -659.23), (-560.46, 300.79), 19, -360.0, 4, (814.5172399298593, 147.32079397658168)),
            ((-46.65, -896.81), (-2.67, -87.43), 34, 360.0, 30, (531.127392234015, -328.3000969875185)),
            ((972.3, 460.46), (-475.67, 71.59), 42, 22.5, 30, (-306.0975804489423, -322.8257869911148)),
            ((-82.34, -78.25), (-60.58, -575.46), 17, -360.0, 8, (-195.09159240269864, 406.49566538614425)),
            ((-3.384, -112.55), (2.573, -45.095), 7, -360.0, 3, (20.51655607608017, -175.90950041828097)),
            ((-4.53, 0.52), (-20.2, 33.86), 31, 22.5, 16, (-26.78934867536283, 29.87346481335079)),
            ((5.3, 364.7), (6.7, -78.9), 43, 270.0, 42, (-438.3, 363.3)),
            ((105.084, 967.43), (-157.289, -84.0), 37, -360.0, 8, (-978.0234569933544, 1002.3995958568147)),
            ((-6.0, 7.0), (-466.0, -57.0), 39, -360.0, 33, (-214.63881607913765, -407.9287221018759)),
            ((-109.0, -771.0), (-100.0, 573.0), 5, 360.0, 1, (-1384.4388049513118, -347.12165091341427)),
            ((-32.432, 88.96), (-460.571, 7.362), 25, 360.0, 11, (395.67980214167443, 7.219423833644202)),
            ((31.7916, -467.8726), (-5.936, -2.5883), 14, 360.0, 8, (267.66228489737097, -870.7098768678379)),
            ((872.383, -233.265), (919.359, 675.01), 38, 22.5, 24, (688.9778492105735, 657.5395637876513)),
            ((-99.4837, 4.1784), (6.0678, 844.524), 2, -45.0, 1, (569.3665537146899, 523.7562908858661)),
            ((-1.99, 628.72), (-1.91, -0.68), 42, 360.0, 4, (352.629743647189, 108.73038105015792)),
            ((25.537, 72.143), (-27.598, -4.637), 26, 360.0, 25, (-44.42865017293196, 10.310125079947108)),
            ((25.1156, 253.4914), (-66.6709, -809.5796), 8, -360.0, 1, (-791.4919695541433, -433.31045641138525)),
            ((558.64, 281.99), (-16.68, -6.41), 43, 180.0, 1, (6.480870396048192, -48.59729254919396)),
            ((773.06, 67.87), (65.53, 897.45), 38, -360.0, 20, (1334.395832791437, -866.851220538158)),
            ((-1.99, -7.88), (-299.82, -35.88), 34, 360.0, 17, (295.84, 20.12)),
            ((0.1323, 2.7505), (-96.8459, 66.9362), 6, 270.0, 5, (64.318, 99.7287)),
            ((-56.21, -53.92), (-46.64, -445.99), 2, 180.0, 1, (-65.78, 338.15)),
            ((62.0, -56.0), (48.0, 978.0), 32, 180.0, 18, (-935.4826054560332, -328.7277980196439)),
            ((3.77, 9.933), (-76.217, -819.261), 4, 90.0, 3, (832.964, -70.054)),
            ((343.5457, -632.5431), (-322.082, -21.6345), 16, 90.0, 9, (-541.9358849871657, -811.9641556480676)),
            ((-5.83, 1.67), (-237.12, -431.36), 34, 22.5, 18, (-139.787151295344, -470.6281331921992)),
            ((-702.9, -311.4), (7.1, -87.4), 43, 360.0, 3, (-155.11005192804848, 192.78466140029354)),
            ((-898.27, -69.67), (-5.45, 663.88), 19, 90.0, 13, (-1185.7700407334032, 1049.5113443219518)),
            ((67.309, 47.7276), (-38.2716, -324.0164), 47, 270.0, 12, (382.2320538513588, -176.24636006074942)),
            ((404.93, -0.207), (-881.044, 972.267), 36, 180.0, 9, (-1186.657811373913, -257.66194370471374)),
            ((873.0, -1.0), (6.0, -37.0), 41, 360.0, 12, (1137.4520882408187, -827.4684464787935)),
            ((-944.6, -37.0), (949.3, -621.1), 23, 360.0, 13, (-2914.412560500367, -255.7887028504616)),
            ((-278.42, -3.55), (35.92, -71.43), 38, 180.0, 34, (-565.5129037322537, 141.34649625364617)),
            ((-453.53, -7.29), (676.74, -3.63), 41, 270.0, 23, (-1481.5092797186617, 462.58473753022906)),
            ((5.15, 48.05), (-2.38, -3.63), 34, 360.0, 7, (52.796466923928506, 26.66454957998343)),
            ((-860.3206, -379.3893), (6.3055, 17.7525), 44, 360.0, 12, (-1376.753822372097, 421.89662483508806)),
            ((4.22, 403.35), (79.17, -79.04), 7, -45.0, 5, (-229.97859288468868, -24.98238692729254)),
            ((588.2, -6.2), (-8.5, -65.5), 25, 360.0, 15, (1036.0847750825874, 392.5061678093531)),
            ((-2.85, -166.165), (61.025, 0.034), 21, 180.0, 20, (-66.725, -332.364)),
            ((8.402, -6.742), (-9.0128, 994.1658), 35, 270.0, 32, (975.8665747311986, -263.9034201237443)),
            ((54.0, -14.0), (795.0, 202.0), 21, 360.0, 8, (-636.1087483844199, 331.6687943730088)),
            ((312.92, 68.41), (233.0, -62.81), 21, 180.0, 17, (443.7018747889577, 149.04495536481306)),
            ((-569.9, -19.7), (-409.4, 1.4), 24, 360.0, 15, (-668.4706852974048, -148.11059146347702)),
            // angles that are no round numbers in binary, over a long reach
            ((-36428.3, -30460.6), (-6.5, 3.7), 16, 33.3, 12, (-17532.66722777907, 13100.577117559282)),
            ((6.9, -6.6), (9.7, 50324.7), 28, 133.7, 7, (-28616.62094568627, 41393.08376934611)),
            ((9.7, 11624.7), (-57.9, 284.3), 25, 33.3, 20, (5230.129742002392, 1557.1106545401426)),
            ((-14.8, -8.7), (-27.2, -58.3), 11, 133.7, 7, (35.47911103574006, -17.969897165326174)),
            ((-14206.8, 63.1), (17064.4, -32.3), 43, 359.9, 15, (-33614.20699806033, 24583.49159988354)),
            ((101.0, 95.5), (41045.8, -301.6), 49, -0.1, 7, (41045.69760097116, -312.0215516099986)),
            ((-693.6, -60.6), (5.3, -686.6), 44, -0.1, 26, (4.638983527102866, -687.3372111842715)),
            ((-62.65, -26009.2), (165.69, -51858.17), 37, -0.1, 8, (155.66443563807735, -51858.256617673534)),
        ];
        for (center, point, count, fill, k, want) in cases {
            let made = round(&[hole(point.0, point.1, 1.0)], p(center.0, center.1), count, fill, None).unwrap();
            assert_eq!(centers(&made)[k - 1], want, "copy {k} of {count} through {fill} about {center:?} from {point:?}");
        }
    }

    #[test]
    fn rows_and_columns_are_exact_spacings_from_the_original() {
        let plate = Entity::straight(vec![p(0.0, 100.0), p(10.1, 100.0), p(10.1, 105.0), p(0.0, 105.0)], true);
        let made = grid(std::slice::from_ref(&plate), 3, 4, 12.7, 25.4).unwrap();
        assert_eq!(made.len(), 11);
        // row by row: the rest of the first row, then the rows above it from the left
        let corner = |e: &Entity| match e {
            Entity::Polyline { verts, closed: true } => (verts[0].p.x, verts[0].p.y, verts[2].p.x, verts[2].p.y),
            other => panic!("{other:?}"),
        };
        assert_eq!(corner(&made[0]), (25.4, 100.0, 35.5, 105.0));
        assert_eq!(corner(&made[1]), (50.8, 100.0, 60.9, 105.0));
        assert_eq!(corner(&made[2]), (76.2, 100.0, 86.3, 105.0));
        assert_eq!(corner(&made[3]), (0.0, 112.7, 10.1, 117.7));
        assert_eq!(corner(&made[6]), (76.2, 112.7, 86.3, 117.7));
        assert_eq!(corner(&made[7]), (0.0, 125.4, 10.1, 130.4));
        assert_eq!(corner(&made[10]), (76.2, 125.4, 86.3, 130.4));
        // added the way numbers are stored, the fourth column would be off
        assert_ne!(3.0 * 25.4 + 10.1, 86.3);
        // down and to the left
        let made = grid(&[hole(0.3, 0.3, 1.0)], 2, 3, -0.1, -0.1).unwrap();
        assert_eq!(centers(&made), [(0.2, 0.3), (0.1, 0.3), (0.3, 0.2), (0.2, 0.2), (0.1, 0.2)]);
        // one row, and one column: the distance that is not used has no say
        assert_eq!(centers(&grid(&[hole(1.0, 2.0, 1.0)], 1, 3, 0.0, 0.7).unwrap()), [(1.7, 2.0), (2.4, 2.0)]);
        assert_eq!(centers(&grid(&[hole(1.0, 2.0, 1.0)], 3, 1, 0.7, 0.0).unwrap()), [(1.0, 2.7), (1.0, 3.4)]);
        // several objects keep their order in every place, and arcs keep centre, radius and angles
        let arc = Entity::Arc { center: p(5.0, 5.0), radius: 2.5, start: 0.0, end: 90.0, from: p(7.5, 5.0), to: p(5.0, 7.5) };
        let line = Entity::Line { a: p(0.0, 0.0), b: p(1.5, 2.5) };
        let made = grid(&[arc.clone(), line.clone()], 2, 2, 10.0, 20.0).unwrap();
        assert_eq!(
            made,
            [
                Entity::Arc { center: p(25.0, 5.0), radius: 2.5, start: 0.0, end: 90.0, from: p(27.5, 5.0), to: p(25.0, 7.5) },
                Entity::Line { a: p(20.0, 0.0), b: p(21.5, 2.5) },
                Entity::Arc { center: p(5.0, 15.0), radius: 2.5, start: 0.0, end: 90.0, from: p(7.5, 15.0), to: p(5.0, 17.5) },
                Entity::Line { a: p(0.0, 10.0), b: p(1.5, 12.5) },
                Entity::Arc { center: p(25.0, 15.0), radius: 2.5, start: 0.0, end: 90.0, from: p(27.5, 15.0), to: p(25.0, 17.5) },
                Entity::Line { a: p(20.0, 10.0), b: p(21.5, 12.5) },
            ]
        );
        // every column of a long row is where the decimal sum puts it, whatever the numbers
        let mut rng = Rng(0x9E3779B97F4A7C15);
        for _ in 0..300 {
            let (x, gap) = (rng.decimal(500, 3), rng.decimal(40, 3));
            if gap == 0.0 {
                continue;
            }
            let made = grid(&[hole(x, 0.0, 1.0)], 1, 60, 0.0, gap).unwrap();
            for (n, &(at, level)) in centers(&made).iter().enumerate() {
                let thousandths = (x * 1000.0).round() as i64 + (n as i64 + 1) * (gap * 1000.0).round() as i64;
                let want: f64 = format!("{}{}.{:03}", if thousandths < 0 { "-" } else { "" }, thousandths.abs() / 1000, thousandths.abs() % 1000)
                    .parse()
                    .unwrap();
                assert_eq!((at, level), (want, 0.0), "{x} + {} * {gap}", n + 1);
            }
        }
    }

    #[test]
    fn turned_copies_turn_and_loose_copies_keep_their_bearing() {
        // a key 10 by 4 standing on the X axis from 40 to 50, and an arc over its end
        let key = Entity::straight(vec![p(40.0, -2.0), p(50.0, -2.0), p(50.0, 2.0), p(40.0, 2.0)], true);
        let arc = Entity::Arc { center: p(50.0, 0.0), radius: 2.0, start: 270.0, end: 90.0, from: p(50.0, -2.0), to: p(50.0, 2.0) };
        let made = round(&[key.clone(), arc.clone()], Point::ORIGIN, 4, 360.0, None).unwrap();
        assert_eq!(made.len(), 6);
        assert_eq!(made[0], Entity::straight(vec![p(2.0, 40.0), p(2.0, 50.0), p(-2.0, 50.0), p(-2.0, 40.0)], true));
        assert_eq!(made[1], Entity::Arc { center: p(0.0, 50.0), radius: 2.0, start: 0.0, end: 180.0, from: p(2.0, 50.0), to: p(-2.0, 50.0) });
        assert_eq!(made[2], Entity::straight(vec![p(-40.0, 2.0), p(-50.0, 2.0), p(-50.0, -2.0), p(-40.0, -2.0)], true));
        assert_eq!(made[3], Entity::Arc { center: p(-50.0, 0.0), radius: 2.0, start: 90.0, end: 270.0, from: p(-50.0, 2.0), to: p(-50.0, -2.0) });
        assert_eq!(made[5], Entity::Arc { center: p(0.0, -50.0), radius: 2.0, start: 180.0, end: 0.0, from: p(-2.0, -50.0), to: p(2.0, -50.0) });
        // bulges go round with a polyline untouched, and an arc's angles by the step
        let slot = Entity::Polyline {
            verts: vec![Vertex { p: p(40.0, -2.0), bulge: 0.0 }, Vertex { p: p(50.0, -2.0), bulge: 1.0 }, Vertex { p: p(50.0, 2.0), bulge: 0.0 }],
            closed: false,
        };
        let made = round(&[slot, arc.clone()], Point::ORIGIN, 6, 360.0, None).unwrap();
        let Entity::Polyline { verts, closed: false } = &made[0] else { panic!("{:?}", made[0]) };
        assert_eq!(verts.iter().map(|v| v.bulge).collect::<Vec<_>>(), [0.0, 1.0, 0.0]);
        let Entity::Arc { center, start, end, from, to, .. } = &made[1] else { panic!("{:?}", made[1]) };
        assert_eq!((*start, *end), (330.0, 150.0));
        assert_eq!(*center, p(25.0, 1875f64.sqrt()));
        // the ends of the arc are the very vertices of the slot beside it
        assert_eq!((*from, *to), (verts[1].p, verts[2].p));

        // loose: the key stays level, and its middle goes where a turn takes it
        let made = round(std::slice::from_ref(&key), Point::ORIGIN, 4, 360.0, Some(p(45.0, 0.0))).unwrap();
        assert_eq!(made[0], Entity::straight(vec![p(-5.0, 43.0), p(5.0, 43.0), p(5.0, 47.0), p(-5.0, 47.0)], true));
        assert_eq!(made[1], Entity::straight(vec![p(-50.0, -2.0), p(-40.0, -2.0), p(-40.0, 2.0), p(-50.0, 2.0)], true));
        assert_eq!(made[2], Entity::straight(vec![p(-5.0, -47.0), p(5.0, -47.0), p(5.0, -43.0), p(-5.0, -43.0)], true));
        assert_eq!(middle(std::slice::from_ref(&key)), Some(p(45.0, 0.0)));
        // a circle carried by its own centre goes exactly where a turned one goes
        let about = p(100.1, 50.2);
        for count in 2..40 {
            let ring = [hole(150.1, 50.2, 4.0)];
            assert_eq!(round(&ring, about, count, 360.0, Some(p(150.1, 50.2))), round(&ring, about, count, 360.0, None), "{count}");
        }
        // the middle of a box whose sides are no round numbers in binary
        assert_eq!(middle(&[hole(0.1, 0.2, 0.25)]), Some(p(0.1, 0.2)));
        assert_eq!(middle(&[Entity::Line { a: p(0.1, 0.7), b: p(0.5, 0.2) }, hole(0.2, 0.3, 0.05)]), Some(p(0.3, 0.45)));
        assert_eq!(middle(&[]), None);
    }

    #[test]
    fn a_copy_that_would_lie_on_its_original_is_refused() {
        // a circle about the centre it is turned round, alone or among others
        let hub = hole(10.0, 20.0, 8.0);
        assert_eq!(round(std::slice::from_ref(&hub), p(10.0, 20.0), 6, 360.0, None), Err(Why::Still(0)));
        assert_eq!(round(&[hole(60.0, 20.0, 5.0), hub.clone()], p(10.0, 20.0), 6, 360.0, None), Err(Why::Still(1)));
        // a line through the centre, turned half way round, is itself end for end
        let spoke = Entity::Line { a: p(-5.0, 0.0), b: p(5.0, 0.0) };
        assert_eq!(round(std::slice::from_ref(&spoke), Point::ORIGIN, 2, 360.0, None), Err(Why::Still(0)));
        assert_eq!(round(std::slice::from_ref(&spoke), Point::ORIGIN, 4, 360.0, None), Err(Why::Still(0)));
        assert!(round(std::slice::from_ref(&spoke), Point::ORIGIN, 3, 360.0, None).is_ok());
        assert!(round(std::slice::from_ref(&spoke), Point::ORIGIN, 4, 90.0, None).is_ok());
        // carried by the centre itself nothing moves; by any other point it does, the hub too
        assert_eq!(round(std::slice::from_ref(&hub), p(10.0, 20.0), 6, 360.0, Some(p(10.0, 20.0))), Err(Why::Centered));
        assert_eq!(round(std::slice::from_ref(&hub), p(10.0, 20.0), 6, 360.0, Some(p(18.0, 20.0))).map(|made| made.len()), Ok(5));
        // a distance too small to move a number its size
        assert_eq!(grid(std::slice::from_ref(&hub), 1, 2, 0.0, 1e-18), Err(Why::Still(0)));
        assert_eq!(grid(std::slice::from_ref(&hub), 1, 2, 0.0, 1e-9).map(|made| centers(&made)), Ok(vec![(10.000000001, 20.0)]));
    }

    #[test]
    fn copies_of_what_meets_still_meet() {
        // points that are one point before a turn are one point after it, whatever they
        // belong to: every copy of a closed run of lines and arcs is closed to the last bit
        let mut rng = Rng(0xD1B54A32D192ED03);
        for _ in 0..2000 {
            let corners: Vec<Point> = (0..4).map(|_| p(rng.decimal(300, 2), rng.decimal(300, 2))).collect();
            let run: Vec<Entity> = (0..4).map(|i| Entity::Line { a: corners[i], b: corners[(i + 1) % 4] }).collect();
            let (center, count) = (p(rng.decimal(300, 2), rng.decimal(300, 2)), 2 + (rng.next() % 30) as usize);
            let fill = [360.0, -360.0, 90.0, 123.4][(rng.next() % 4) as usize];
            let loose = (rng.next() % 2 == 0).then(|| corners[0]);
            let Ok(made) = round(&run, center, count, fill, loose) else { continue };
            for copy in made.chunks(4) {
                for i in 0..4 {
                    let (Entity::Line { b, .. }, Entity::Line { a, .. }) = (&copy[i], &copy[(i + 1) % 4]) else { panic!() };
                    assert_eq!(a, b);
                }
            }
            let made = grid(&run, 3, 3, rng.decimal(50, 3) + 60.0, rng.decimal(50, 3) + 60.0).unwrap();
            for copy in made.chunks(4) {
                for i in 0..4 {
                    let (Entity::Line { b, .. }, Entity::Line { a, .. }) = (&copy[i], &copy[(i + 1) % 4]) else { panic!() };
                    assert_eq!(a, b);
                }
            }
        }
    }

    #[test]
    fn a_dimension_turned_with_its_plate_reads_what_it_read() {
        let plate = Entity::straight(vec![p(100.0, 0.0), p(140.0, 0.0), p(140.0, 20.0), p(100.0, 20.0)], true);
        let width = Entity::Dimension { a: p(100.0, 0.0), b: p(140.0, 0.0), at: p(120.0, -10.0), kind: Measure::Level, style: Style::STANDARD };
        let height = Entity::Dimension { a: p(140.0, 0.0), b: p(140.0, 20.0), at: p(150.0, 10.0), kind: Measure::Upright, style: Style::STANDARD };
        let reads = |e: &Entity| e.length();
        // four round the origin: a quarter turn makes across into up
        let made = round(&[plate.clone(), width.clone(), height.clone()], p(0.0, 0.0), 4, 360.0, None).unwrap();
        assert_eq!(made[1], Entity::Dimension { a: p(0.0, 100.0), b: p(0.0, 140.0), at: p(10.0, 120.0), kind: Measure::Upright, style: Style::STANDARD });
        assert_eq!(made[2], Entity::Dimension { a: p(0.0, 140.0), b: p(-20.0, 140.0), at: p(-10.0, 150.0), kind: Measure::Level, style: Style::STANDARD });
        // half way round they are what they were, and the last quarter is like the first
        assert_eq!(made[4], Entity::Dimension { a: p(-100.0, 0.0), b: p(-140.0, 0.0), at: p(-120.0, 10.0), kind: Measure::Level, style: Style::STANDARD });
        assert_eq!(made[7], Entity::Dimension { a: p(0.0, -100.0), b: p(0.0, -140.0), at: p(-10.0, -120.0), kind: Measure::Upright, style: Style::STANDARD });
        assert!(made.iter().skip(1).step_by(3).all(|e| reads(e) == 40.0));
        assert!(made.iter().skip(2).step_by(3).all(|e| reads(e) == 20.0));
        // by any other angle: along the line between the two points, which for these is the same
        let made = round(&[plate.clone(), width.clone(), height.clone()], p(0.0, 0.0), 6, 360.0, None).unwrap();
        assert!(matches!(made[1], Entity::Dimension { kind: Measure::Aligned, .. }));
        assert_eq!((reads(&made[1]), reads(&made[2])), (40.0, 20.0));
        // carried round unturned, and in rows and columns, they are as they were
        let made = round(&[width.clone()], p(0.0, 0.0), 4, 360.0, Some(p(100.0, 0.0))).unwrap();
        assert_eq!(made[0], Entity::Dimension { a: p(0.0, 100.0), b: p(40.0, 100.0), at: p(20.0, 90.0), kind: Measure::Level, style: Style::STANDARD });
        let made = grid(&[width], 1, 2, 0.0, 50.0).unwrap();
        assert_eq!(made[0], Entity::Dimension { a: p(150.0, 0.0), b: p(190.0, 0.0), at: p(170.0, -10.0), kind: Measure::Level, style: Style::STANDARD });
    }

    #[test]
    fn a_turn_puts_round_numbers_where_they_belong() {
        let line = Entity::Line { a: p(10.0, 0.0), b: p(50.0, 0.0) };
        // a quarter turn about the origin, and one about a point of the line itself
        assert_eq!(turned(&[line.clone()], p(0.0, 0.0), 90.0), [Entity::Line { a: p(0.0, 10.0), b: p(0.0, 50.0) }]);
        assert_eq!(turned(&[line.clone()], p(10.0, 0.0), -90.0), [Entity::Line { a: p(10.0, 0.0), b: p(10.0, -40.0) }]);
        // 30 degrees: half of 50 up, and the number nearest 50 times the cosine across
        assert_eq!(turned(&[line.clone()], p(0.0, 0.0), 30.0)[0], Entity::Line { a: p(8.660254037844387, 5.0), b: p(43.30127018922193, 25.0) });
        // there and back again is where it was
        let there = turned(&[line.clone()], p(3.0, 7.0), 37.0);
        assert_eq!(turned(&there, p(3.0, 7.0), -37.0), [line]);
        // an arc keeps its radius and has its angles turned with its ends
        let arc = Entity::arc(p(0.0, 0.0), 20.0, 0.0, 90.0);
        let Entity::Arc { center, radius, start, end, from, to } = turned(&[arc], p(0.0, 0.0), 90.0)[0] else { panic!() };
        assert_eq!((center, radius, start, end, from, to), (p(0.0, 0.0), 20.0, 90.0, 180.0, p(0.0, 20.0), p(-20.0, 0.0)));
        // a radius goes round with the angles of its arc, and an angle with its points
        let radius = Entity::Radial { center: p(10.0, 0.0), radius: 5.0, at: p(20.0, 0.0), across: false, sweep: Some((350.0, 80.0)), style: Style::STANDARD };
        assert_eq!(
            turned(&[radius], p(0.0, 0.0), 90.0)[0],
            Entity::Radial { center: p(0.0, 10.0), radius: 5.0, at: p(0.0, 20.0), across: false, sweep: Some((80.0, 170.0)), style: Style::STANDARD }
        );
        let angle = Entity::Angular { legs: [[p(0.0, 0.0), p(10.0, 0.0)], [p(0.0, 0.0), p(0.0, 10.0)]], back: [false, true], at: p(5.0, -5.0), style: Style::STANDARD };
        assert_eq!(
            turned(&[angle], p(0.0, 0.0), 180.0)[0],
            Entity::Angular { legs: [[p(0.0, 0.0), p(-10.0, 0.0)], [p(0.0, 0.0), p(0.0, -10.0)]], back: [false, true], at: p(-5.0, 5.0), style: Style::STANDARD }
        );
    }

    #[test]
    fn a_scaling_is_worked_out_in_decimal_and_leaves_the_base_point_where_it_is() {
        let hole = hole(46.0, 0.0, 2.5);
        assert_eq!(scaled(&[hole.clone()], p(46.0, 0.0), 1.6), [Entity::Circle { center: p(46.0, 0.0), radius: 4.0 }]);
        // about another point the centre goes too: 46 is 36 from 10, and 1.5 times that is 54
        assert_eq!(scaled(&[hole], p(10.0, 0.0), 1.5), [Entity::Circle { center: p(64.0, 0.0), radius: 3.75 }]);
        // 12.7 three times is 38.1, and 0.1 three times 0.3; stored, they are 38.099999999999994 and 0.30000000000000004
        let line = Entity::Line { a: p(0.0, 0.0), b: p(12.7, 0.1) };
        assert_eq!(scaled(&[line], p(0.0, 0.0), 3.0), [Entity::Line { a: p(0.0, 0.0), b: p(38.1, 0.3) }]);
        // a tenth of the size about a corner
        let plate = Entity::straight(vec![p(100.0, 50.0), p(300.0, 50.0), p(300.0, 170.0), p(100.0, 170.0)], true);
        assert_eq!(
            scaled(&[plate], p(100.0, 50.0), 0.1),
            [Entity::straight(vec![p(100.0, 50.0), p(120.0, 50.0), p(120.0, 62.0), p(100.0, 62.0)], true)]
        );
        // an arc keeps its angles, and a side of a polyline its bulge
        let arc = Entity::arc(p(10.0, 10.0), 20.0, 0.0, 90.0);
        let Entity::Arc { center, radius, start, end, from, to } = scaled(&[arc], p(0.0, 0.0), 2.0)[0] else { panic!() };
        assert_eq!((center, radius, start, end, from, to), (p(20.0, 20.0), 40.0, 0.0, 90.0, p(60.0, 20.0), p(20.0, 60.0)));
        let slot = Entity::Polyline { verts: vec![Vertex { p: p(0.0, 0.0), bulge: 1.0 }, Vertex { p: p(0.0, 4.0), bulge: 0.0 }], closed: false };
        assert_eq!(
            scaled(&[slot], p(0.0, 0.0), 2.5),
            [Entity::Polyline { verts: vec![Vertex { p: p(0.0, 0.0), bulge: 1.0 }, Vertex { p: p(0.0, 10.0), bulge: 0.0 }], closed: false }]
        );
        // a radius dimension is as many times the size as its circle
        let radius = Entity::Radial { center: p(10.0, 0.0), radius: 5.0, at: p(20.0, 0.0), across: true, sweep: None, style: Style::STANDARD };
        assert_eq!(
            scaled(&[radius], p(0.0, 0.0), 2.0)[0],
            Entity::Radial { center: p(20.0, 0.0), radius: 10.0, at: p(40.0, 0.0), across: true, sweep: None, style: Style::STANDARD }
        );
    }


    #[test]
    fn a_text_is_turned_and_scaled_with_the_rest() {
        use crate::text::Justify;
        let label = |at: Point, height: f64, angle: f64| Entity::Text { at, height, angle, justify: Justify::Centre, lines: vec!["SLOT".to_string(), "4 WIDE".to_string()] };
        // its point goes round the centre, and it reads the way it read turned by as much
        assert_eq!(turned(&[label(p(40.0, 0.0), 3.0, 0.0)], p(0.0, 0.0), 90.0), [label(p(0.0, 40.0), 3.0, 90.0)]);
        // past a full turn it starts again from 0
        let Entity::Text { angle, .. } = turned(&[label(p(40.0, 0.0), 3.0, 350.0)], p(0.0, 0.0), 30.0)[0] else { panic!() };
        assert_eq!(angle, 20.0);
        // upside down it stays upside down
        assert_eq!(turned(&[label(p(0.0, 0.0), 3.0, 0.0)], p(0.0, 0.0), 180.0), [label(p(0.0, 0.0), 3.0, 180.0)]);
        // scaled, it is as many times as high and as far from the base; its angle is as it was
        assert_eq!(scaled(&[label(p(10.0, 20.0), 3.0, 45.0)], p(0.0, 0.0), 2.0), [label(p(20.0, 40.0), 6.0, 45.0)]);
        // in decimal, as a radius is: 12.7 three times is 38.1 and a third of 3.6 is 1.2
        assert_eq!(scaled(&[label(p(0.0, 0.0), 12.7, 0.0)], p(0.0, 0.0), 3.0), [label(p(0.0, 0.0), 38.1, 0.0)]);
        // a copy turned in an array reads round the centre; one carried loose reads as the original
        let made = round(&[label(p(40.0, 0.0), 3.0, 0.0)], p(0.0, 0.0), 4, 360.0, None).unwrap();
        assert_eq!(made, [label(p(0.0, 40.0), 3.0, 90.0), label(p(-40.0, 0.0), 3.0, 180.0), label(p(0.0, -40.0), 3.0, 270.0)]);
        let loose = round(&[label(p(40.0, 0.0), 3.0, 0.0)], p(0.0, 0.0), 4, 360.0, Some(p(40.0, 0.0))).unwrap();
        assert_eq!(loose, [label(p(0.0, 40.0), 3.0, 0.0), label(p(-40.0, 0.0), 3.0, 0.0), label(p(0.0, -40.0), 3.0, 0.0)]);
    }

    #[test]
    fn a_hatch_is_turned_and_scaled_with_the_rest() {
        use crate::hatch::Fill;
        let square = |corners: [(f64, f64); 4]| -> Vec<Vertex> { corners.iter().map(|&(x, y)| Vertex { p: p(x, y), bulge: 0.0 }).collect() };
        let hatch = |corners: [(f64, f64); 4], fill: Fill, origin: Point| Entity::Hatch { loops: vec![square(corners)], fill, origin };
        let lines = |angle: f64, spacing: f64| Fill::Lines { angle, spacing };
        let was = hatch([(10.0, 0.0), (30.0, 0.0), (30.0, 10.0), (10.0, 10.0)], lines(45.0, 2.5), p(10.0, 0.0));
        // a quarter turn: its corners go round, and lines at 45 degrees are at 135
        assert_eq!(turned(std::slice::from_ref(&was), p(0.0, 0.0), 90.0), [hatch([(0.0, 10.0), (0.0, 30.0), (-10.0, 30.0), (-10.0, 10.0)], lines(135.0, 2.5), p(0.0, 10.0))]);
        // lines run both ways: turned on past 180 they are counted from 0 again
        let Entity::Hatch { fill, .. } = &turned(std::slice::from_ref(&was), p(0.0, 0.0), 150.0)[0] else { panic!() };
        assert_eq!(*fill, lines(15.0, 2.5));
        // twice the size: the lines twice as far apart, in decimal as a radius is
        assert_eq!(scaled(std::slice::from_ref(&was), p(0.0, 0.0), 2.0), [hatch([(20.0, 0.0), (60.0, 0.0), (60.0, 20.0), (20.0, 20.0)], lines(45.0, 5.0), p(20.0, 0.0))]);
        let Entity::Hatch { fill, .. } = &scaled(&[hatch([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], lines(0.0, 12.7), p(0.0, 0.0))], p(0.0, 0.0), 3.0)[0] else { panic!() };
        assert_eq!(*fill, lines(0.0, 38.1));
        // a solid one has only its corners to turn and scale
        let solid = hatch([(10.0, 0.0), (30.0, 0.0), (30.0, 10.0), (10.0, 10.0)], Fill::Solid, p(0.0, 0.0));
        assert_eq!(scaled(std::slice::from_ref(&solid), p(10.0, 0.0), 0.5), [hatch([(10.0, 0.0), (20.0, 0.0), (20.0, 5.0), (10.0, 5.0)], Fill::Solid, p(5.0, 0.0))]);
    }

    #[test]
    fn a_leader_is_turned_and_scaled_point_by_point_and_keeps_its_note_level_and_its_sizes() {
        let leader = |points: &[(f64, f64)]| Entity::Leader { points: points.iter().map(|&(x, y)| p(x, y)).collect(), text: "HOLE".to_string(), style: Style::STANDARD };
        let it = leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)]);
        // a quarter turn about the origin: every point goes round, the style is as it was
        assert_eq!(turned(std::slice::from_ref(&it), p(0.0, 0.0), 90.0), [leader(&[(-25.0, 40.0), (-35.0, 50.0), (-35.0, 56.0)])]);
        // twice the size about its arrow point: the points are twice as far from it, the arrowhead and the note as large as they were
        assert_eq!(scaled(std::slice::from_ref(&it), p(40.0, 25.0), 2.0), [leader(&[(40.0, 25.0), (60.0, 45.0), (72.0, 45.0)])]);
    }
}
