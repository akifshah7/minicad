//! Arithmetic carried further than a stored number goes, so that a result
//! is rounded once, at the end, and not at every step on the way.
//!
//! A stored number has 53 binary digits. That is enough to hold 0.1 or
//! 12.7 only to the nearest it can, and each sum or product on such numbers
//! rounds again: 0.1 and 0.2 make 0.30000000000000004, three times 12.7
//! makes 38.099999999999994, and 50 times the sine of 60 degrees comes out
//! one step above the number nearest the true 43.301270189221932...
//!
//! Two things are done about it here. A stored number is taken to mean the
//! decimal `list` shows for it, the shortest that reads back as the same
//! number, which for a typed number is the number typed. And the working is
//! done on pairs of numbers (`Fine`), which hold about 32 digits, with the
//! sine and cosine of an angle worked out to that many too. What comes out
//! is then the stored number nearest the true result.

use crate::geom::fmt_num;

/// A stored number as the decimal `list` shows for it: its digits as one
/// whole number, and how many of them come after the point. `None` for a
/// number too long to work on in whole numbers.
fn decimal(v: f64) -> Option<(i128, u32)> {
    let text = format!("{v}");
    let (whole, frac) = text.split_once('.').unwrap_or((&text, ""));
    if whole.len() + frac.len() > 30 {
        return None;
    }
    let digits = format!("{whole}{frac}").parse().ok()?;
    Some((digits, frac.len() as u32))
}

/// The sum of the numbers, each taken a whole number of times, worked out
/// in decimal on the numbers as `list` shows them and rounded once. Numbers
/// too far apart in size for that are added as they are stored.
pub fn total(terms: &[(f64, i64)]) -> f64 {
    let exact = || -> Option<f64> {
        let parts = terms.iter().map(|&(v, times)| decimal(v).map(|(digits, places)| (digits, places, times)));
        let parts = parts.collect::<Option<Vec<_>>>()?;
        let places = parts.iter().map(|part| part.1).max()?;
        let mut sum: i128 = 0;
        for (digits, own, times) in parts {
            let lifted = digits.checked_mul(10i128.checked_pow(places - own)?)?;
            sum = sum.checked_add(lifted.checked_mul(times as i128)?)?;
        }
        let digits = format!("{:0>width$}", sum.unsigned_abs(), width = places as usize + 1);
        let (whole, frac) = digits.split_at(digits.len() - places as usize);
        format!("{}{whole}.{frac}0", if sum < 0 { "-" } else { "" }).parse().ok()
    };
    exact().unwrap_or_else(|| terms.iter().map(|&(v, times)| v * times as f64).sum())
}

/// A number held as the sum of two stored numbers, the second far smaller
/// than the first: about 32 digits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fine {
    hi: f64,
    lo: f64,
}

/// `a + b` as a stored number and what the rounding left out.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let part = sum - a;
    (sum, (a - (sum - part)) + (b - part))
}

/// The pair for `a + b`, where `b` is no larger than `a`.
fn pair(a: f64, b: f64) -> Fine {
    let hi = a + b;
    Fine { hi, lo: b - (hi - a) }
}

/// What a stored number is beyond the decimal `list` shows for it: that
/// decimal less the number, which is at most half a step of the number.
fn beyond(v: f64) -> Option<f64> {
    let (digits, places) = decimal(v)?;
    // The number is `whole * 2^power` exactly.
    let bits = v.abs().to_bits();
    let (field, fraction) = ((bits >> 52) as i32, bits & ((1 << 52) - 1));
    let (mut whole, mut power) = if field == 0 { (fraction, -1074) } else { (fraction | 1 << 52, field - 1075) };
    if whole == 0 {
        return Some(0.0);
    }
    let spare = whole.trailing_zeros() as i32;
    whole >>= spare;
    power += spare;
    let whole = if v < 0.0 { -(whole as i128) } else { whole as i128 };
    // digits / 10^places - whole * 2^power, over a common denominator
    let tens = 10i128.checked_pow(places)?;
    if power >= 0 {
        let stored = whole.checked_mul(1i128.checked_shl(power as u32)?)?.checked_mul(tens)?;
        Some(digits.checked_sub(stored)? as f64 / tens as f64)
    } else {
        let twos = 1i128.checked_shl((-power) as u32).filter(|twos| *twos > 0)?;
        let over = digits.checked_mul(twos)?.checked_sub(whole.checked_mul(tens)?)?;
        Some(over as f64 / tens as f64 / twos as f64)
    }
}

impl Fine {
    /// A stored number, exactly as it is stored.
    pub fn of(v: f64) -> Fine {
        Fine { hi: v, lo: 0.0 }
    }

    /// The decimal `list` shows for a stored number: 0.1 for the number
    /// stored for 0.1, which is a little more than a tenth.
    pub fn listed(v: f64) -> Fine {
        Fine { hi: v, lo: beyond(v).filter(|lo| lo.is_finite()).unwrap_or(0.0) }
    }

    pub fn neg(self) -> Fine {
        Fine { hi: -self.hi, lo: -self.lo }
    }

    pub fn plus(self, other: Fine) -> Fine {
        let (sum, rest) = two_sum(self.hi, other.hi);
        let (small, least) = two_sum(self.lo, other.lo);
        let most = pair(sum, rest + small);
        pair(most.hi, most.lo + least)
    }

    pub fn minus(self, other: Fine) -> Fine {
        self.plus(other.neg())
    }

    pub fn times(self, other: Fine) -> Fine {
        let product = self.hi * other.hi;
        let rest = self.hi.mul_add(other.hi, -product);
        pair(product, rest + (self.hi * other.lo + self.lo * other.hi))
    }

    /// Divided by a stored number.
    fn over(self, by: f64) -> Fine {
        let first = self.hi / by;
        let back = first * by;
        let rest = ((self.hi - back) - first.mul_add(by, -back)) + self.lo;
        pair(first, rest / by)
    }

    /// The stored number nearest to this one.
    pub fn rounded(self) -> f64 {
        // + 0.0 turns a negative zero into plain zero
        self.hi + 0.0
    }

    /// This number, or a round number that lies within `by` of it.
    ///
    /// Round means few enough decimals, nine at most, that such numbers
    /// lie at least a hundred thousand times `by` apart. A number that is
    /// not meant to be round then has two chances in a hundred thousand
    /// of being taken for one, and is moved by no more than `by` if it is.
    pub fn settled(self, by: f64) -> Fine {
        let places = if by > 0.0 { (-(by * 1e5).log10()).floor().min(9.0) } else { 9.0 };
        if places < 0.0 {
            return self;
        }
        let short = Fine::listed(fmt_num(self.hi, places as usize).parse().unwrap_or(self.hi));
        if self.minus(short).hi.abs() <= by { short } else { self }
    }
}

/// Pi: the stored number nearest it, and what that leaves out.
const PI: Fine = Fine { hi: std::f64::consts::PI, lo: 1.2246467991473532e-16 };

/// Sine and cosine of `num / den` degrees, for a `den` of more than zero:
/// `k * 360` over `n` for the k-th of n equal steps round a circle.
///
/// The angle is folded into 0..45 degrees while it is still `num` over
/// `den`, where folding takes no rounding, and divided only then. So steps
/// that are mirror images of each other have the very same sine and
/// cosine, the way round changes only the sign of the sine, and quarter
/// turns give 0 and 1 and nothing else.
pub fn sin_cos(num: Fine, den: f64) -> (Fine, Fine) {
    let quarter_turn = 90.0 * den;
    let size = if num.hi < 0.0 { num.neg() } else { num };
    let a = Fine::of(size.hi % (4.0 * quarter_turn)).plus(Fine::of(size.lo));
    let quarter = ((a.hi / quarter_turn).floor() as i32).clamp(0, 3);
    let within = a.minus(Fine::of(quarter_turn * quarter as f64));
    let (s, c) = if within.hi <= quarter_turn / 2.0 {
        low(within, den)
    } else {
        let (s, c) = low(Fine::of(quarter_turn).minus(within), den);
        (c, s)
    };
    let (sin, cos) = match quarter {
        0 => (s, c),
        1 => (c, s.neg()),
        2 => (s.neg(), c.neg()),
        _ => (c.neg(), s),
    };
    (if num.hi < 0.0 { sin.neg() } else { sin }, cos)
}

/// Sine and cosine of `num / den` degrees, an angle of 45 degrees or less,
/// by their series: 16 terms of each are beyond what a pair can hold.
fn low(num: Fine, den: f64) -> (Fine, Fine) {
    if num == Fine::of(0.0) {
        return (Fine::of(0.0), Fine::of(1.0));
    }
    let x = PI.times(num).over(180.0 * den);
    let square = x.times(x);
    let (mut sin, mut cos) = (x, Fine::of(1.0));
    let (mut odd, mut even) = (x, Fine::of(1.0));
    for n in (2..=32).step_by(2) {
        even = even.times(square).over(((n - 1) * n) as f64).neg();
        cos = cos.plus(even);
        odd = odd.times(square).over((n * (n + 1)) as f64).neg();
        sin = sin.plus(odd);
    }
    // The sine of 30 degrees is a half and nothing more.
    if num == Fine::of(30.0 * den) {
        sin = Fine::of(0.5);
    }
    (sin, cos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_are_worked_out_in_decimal_and_rounded_once() {
        assert_ne!(0.1 + 0.2, 0.3);
        assert_eq!(total(&[(0.1, 1), (0.2, 1)]), 0.3);
        assert_ne!(3.0 * 12.7, 38.1);
        assert_eq!(total(&[(0.0, 1), (12.7, 3)]), 38.1);
        assert_eq!(total(&[(10.1, 1), (12.7, 3)]), 48.2);
        assert_eq!(total(&[(1.1, 1), (2.2, 1), (3.3, -1)]), 0.0);
        assert!(total(&[(1.1, 1), (2.2, 1), (3.3, -1)]).is_sign_positive());
        assert_eq!(total(&[(-0.15, 1), (0.35, 1)]), 0.2);
        assert_eq!(total(&[(50.0, 1), (-0.1, 7)]), 49.3);
        assert_eq!(total(&[(1e-9, 1), (1e-9, 2)]), 3e-9);
        // every column of a row is the first plus so many spacings, to the last bit
        for (start, gap) in [(0.1, 0.1), (10.1, 12.7), (-3.3, 0.07), (1234.5678, 0.001), (0.0, 25.4), (7.0, -0.3)] {
            for n in 0..2000i64 {
                let exact: f64 = format!("{:.4}", start + gap * n as f64).parse().unwrap();
                assert_eq!(total(&[(start, 1), (gap, n)]), exact, "{start} + {n} * {gap}");
            }
        }
        // numbers too far apart in size to line up fall back on plain sums
        assert_eq!(total(&[(1e300, 1), (1.0, 2)]), 1e300);
        assert_eq!(total(&[(1e25, 1), (1e-25, 1)]), 1e25);
        assert_eq!(total(&[(f64::INFINITY, 1), (1.0, 1)]), f64::INFINITY);
    }

    #[test]
    fn a_stored_number_stands_for_the_decimal_it_is_listed_as() {
        // exact in binary: nothing beyond
        for v in [0.0, 1.0, -50.0, 0.5, 43.25, 1e15, 0.0078125] {
            assert_eq!(Fine::listed(v), Fine::of(v), "{v}");
        }
        // 0.1 is stored as 0.1000000000000000055511151231257827...
        assert_eq!(Fine::listed(0.1).lo, -5.551115123125783e-18);
        assert_eq!(Fine::listed(-0.1).lo, 5.551115123125783e-18);
        // 100.1 as 100.099999999999994315658113919198513031005859375
        assert_eq!(Fine::listed(100.1).lo, 5.684341886080802e-15);
        // ten tenths are one, three tenths less 0.3 nothing
        let tenth = Fine::listed(0.1);
        let mut sum = Fine::of(0.0);
        for _ in 0..10 {
            sum = sum.plus(tenth);
        }
        assert!(sum.minus(Fine::of(1.0)).hi.abs() < 1e-31, "{sum:?}");
        let three = tenth.times(Fine::of(3.0)).minus(Fine::listed(0.3));
        assert!(three.hi.abs() < 1e-32, "{three:?}");
        // what is beyond is never more than half a step
        for v in [0.3, 12.7, 43.30127018922193, 1e-9, 123456.789, 0.000123, 9.87e-20, 1.5e20] {
            let lo = Fine::listed(v).lo;
            assert!(lo.abs() <= v * f64::EPSILON / 2.0, "{v}: {lo}");
            assert_eq!(v + lo, v);
        }
        // too long to work on: taken as stored
        assert_eq!(Fine::listed(1e300), Fine::of(1e300));
        assert_eq!(Fine::listed(1e-300), Fine::of(1e-300));
    }

    /// The pair nearest a number given to 40 digits or so: both parts.
    fn fine(hi: f64, lo: f64) -> Fine {
        Fine { hi, lo }
    }

    fn close(got: Fine, want: Fine) -> bool {
        got.minus(want).hi.abs() <= 4e-31 * want.hi.abs().max(1e-3)
    }

    #[test]
    fn sines_and_cosines_are_right_to_thirty_digits() {
        // degrees as a fraction, then the sine and the cosine, worked out to 80 digits elsewhere:
        // the stored number nearest each, and what that leaves out
        let cases = [
            (360.0, 7.0, fine(0.7818314824680298, 5.074320362582868e-18), fine(0.6234898018587335, 4.716099920540896e-17)),
            (720.0, 7.0, fine(0.9749279121818236, -1.232383765062425e-17), fine(-0.2225209339563144, -1.1412494827220627e-17)),
            (360.0, 11.0, fine(0.5406408174555976, 2.6677788920071333e-17), fine(0.8412535328311812, -3.664728514985868e-17)),
            (1.0, 1.0, fine(0.01745240643728351, 1.1662166393407661e-18), fine(0.9998476951563913, -3.0420500034710914e-17)),
            (44.99, 1.0, fine(0.7069833570023731, 1.2849589552436477e-18), fine(0.7072301838310177, -9.66503587922104e-18)),
            (17.3, 1.0, fine(0.29737487407778596, 2.0022228715114755e-17), fine(0.9547607995027975, -4.344208114492422e-17)),
            (1800.0, 17.0, fine(0.961825643172819, 2.5651591625656695e-17), fine(-0.2736629900720829, 2.6530460117120804e-17)),
            (22.5, 1.0, fine(0.3826834323650898, -1.0050772696461588e-17), fine(0.9238795325112867, 1.7645047084336677e-17)),
            (45.0, 1.0, fine(0.7071067811865476, -4.833646656726457e-17), fine(0.7071067811865476, -4.833646656726457e-17)),
            (-100.0, 3.0, fine(-0.549508978070806, -2.627634285543486e-17), fine(0.8354878114129364, 4.3233180213633e-17)),
        ];
        for (num, den, sin, cos) in cases {
            let (s, c) = sin_cos(Fine::of(num), den);
            assert!(close(s, sin), "sin {num}/{den}: {s:?} for {sin:?}");
            assert!(close(c, cos), "cos {num}/{den}: {c:?} for {cos:?}");
        }
    }

    #[test]
    fn round_angles_and_mirror_images_are_exact() {
        let turn = |num: f64, den: f64| sin_cos(Fine::of(num), den);
        let (zero, one, half) = (Fine::of(0.0), Fine::of(1.0), Fine::of(0.5));
        assert_eq!(turn(0.0, 1.0), (zero, one));
        assert_eq!(turn(90.0, 1.0), (one, zero.neg()));
        assert_eq!(turn(360.0, 4.0), (one, zero.neg()));
        assert_eq!(turn(720.0, 4.0).1, one.neg());
        assert_eq!(turn(3.0 * 360.0, 4.0).0, one.neg());
        assert_eq!(turn(360.0, 12.0).0, half);
        assert_eq!(turn(360.0, 6.0).1, half);
        assert_eq!(turn(2.0 * 360.0, 6.0).1, half.neg());
        assert_eq!(turn(-360.0, 12.0).0, half.neg());
        assert_eq!(turn(5.0 * 360.0, 12.0).0, half);
        // the k-th of n steps and the k-th from the end are mirror images in the X axis, and
        // half a turn on from a step is that step through the centre
        for n in 2..=60 {
            let den = n as f64;
            for k in 1..n {
                let (s, c) = turn(360.0 * k as f64, den);
                assert_eq!(turn(360.0 * (n - k) as f64, den), (s.neg(), c), "{k} of {n}");
                assert_eq!(turn(-360.0 * k as f64, den), (s.neg(), c), "{k} of {n}");
                assert_eq!(turn(360.0 * k as f64 + 180.0 * den, den), (s.neg(), c.neg()), "{k} of {n}");
                assert_eq!(turn(360.0 * (k + n) as f64, den), (s, c), "{k} of {n}");
                // and sine squared and cosine squared make one
                let one_again = s.times(s).plus(c.times(c));
                assert!(one_again.minus(one).hi.abs() < 1e-30, "{k} of {n}: {one_again:?}");
            }
        }
    }

    #[test]
    fn a_number_within_reach_of_a_round_one_is_given_it() {
        assert_eq!(Fine::of(24.999999999999996).settled(1e-14).rounded(), 25.0);
        assert_eq!(Fine::of(-1.2e-15).settled(1e-14).rounded(), 0.0);
        assert!(Fine::of(-1.2e-15).settled(1e-14).rounded().is_sign_positive());
        assert_eq!(Fine::of(0.30000000000000004).settled(1e-15), Fine::listed(0.3));
        assert_eq!(Fine::of(43.30127018922193).settled(1e-14).rounded(), 43.30127018922193);
        assert_eq!(Fine::of(24.9999).settled(1e-14).rounded(), 24.9999);
        assert_eq!(Fine::of(25.00000001).settled(1e-14).rounded(), 25.00000001);
        // nine decimals count as round for a number near 1, and fewer the less sure the number
        // is: of numbers right to 1.5e-11, three in a hundred lie that near some number of
        // nine decimals by chance, so there five decimals are the most that count as round
        assert_eq!(Fine::of(1.2345678910000002).settled(1e-15).rounded(), 1.234567891);
        assert_eq!(Fine::of(3846.314973947008).settled(1.5e-11).rounded(), 3846.314973947008);
        assert_eq!(Fine::of(30000.250000000004).settled(1.5e-11).rounded(), 30000.25);
        assert_eq!(Fine::of(30000.000010000004).settled(1.5e-11).rounded(), 30000.00001);
        assert_eq!(Fine::of(30000.000001000004).settled(1.5e-11).rounded(), 30000.000001000004);
        assert_eq!(Fine::of(4e15 + 0.5).settled(100.0).rounded(), 4e15 + 0.5);
    }
}
