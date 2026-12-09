//! Lineweights: how heavy a line is, in millimetres as it would be on
//! paper, from the list drafting uses, and how wide that is drawn on the
//! screen.
//!
//! A lineweight is one of the listed values and nothing between them: a
//! pen is 0.25 or 0.35, not 0.3141. On the screen a line is as many
//! pixels wide as its lineweight says at any zoom, since the weight is a
//! property of the line and not a size in the drawing.

/// A lineweight from `LIST`, in hundredths of a millimetre, so that two
/// of them are the same or not without rounding coming into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lineweight(u16);

/// The lineweights there are, lightest first, in hundredths of a millimetre.
const HUNDREDTHS: [u16; 21] = [13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// How many pixels wide a line is drawn for each millimetre of its
/// lineweight: 0.25 mm is one pixel and 0.5 mm two.
pub const PIXELS_PER_MM: f64 = 4.0;
/// The narrowest a line is drawn, in pixels, however light it is, and
/// the width of every line while lineweights are not shown.
pub const THIN: f64 = 1.0;
/// The widest a line used to be when its width was a number of pixels:
/// a whole number up to this, typed with no decimal point and no `mm`, is
/// taken for one of those.
const OLD_PIXELS: u16 = 8;

/// Why a word is not a lineweight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// A whole number from 1 to 8 with nothing to say it is millimetres:
    /// what a width in pixels was typed as.
    Pixels(u16),
    /// A number that is not on the list.
    NotListed,
    /// Not a number at all.
    NotANumber,
}

impl Lineweight {
    /// What a layer has until it is given another, and layer `0` always.
    pub const DEFAULT: Lineweight = Lineweight(25);

    /// The lineweights there are, lightest first.
    pub fn all() -> impl Iterator<Item = Lineweight> {
        HUNDREDTHS.iter().map(|&hundredths| Lineweight(hundredths))
    }

    /// The lineweight of `mm` millimetres, if that is on the list.
    pub fn of(mm: f64) -> Option<Lineweight> {
        let hundredths = mm * 100.0;
        Lineweight::all().find(|weight| (hundredths - weight.0 as f64).abs() < 1e-6)
    }

    pub fn mm(self) -> f64 {
        self.0 as f64 / 100.0
    }

    /// As it is typed: `0.25`, `1.00`.
    pub fn word(self) -> String {
        format!("{}.{:02}", self.0 / 100, self.0 % 100)
    }

    /// As it is listed and shown: `0.25 mm`.
    pub fn text(self) -> String {
        format!("{} mm", self.word())
    }

    /// How many pixels wide a line of this weight is drawn, at any zoom:
    /// in proportion to the weight, and never less than `THIN`, which
    /// everything up to 0.25 mm is.
    pub fn pixels(self) -> f64 {
        (self.mm() * PIXELS_PER_MM).max(THIN)
    }

    /// The lineweight a word names: a number on the list, with `mm` after
    /// it or not, such as `0.5`, `0.50`, `.5mm` or `1.0`. A whole number
    /// from 1 to 8 on its own is refused even where the list has it (1 and
    /// 2): that is how a width in pixels was typed, and a drawing made
    /// with those must not silently get lines of one and two millimetres.
    pub fn named(word: &str) -> Result<Lineweight, Fault> {
        let lower = word.to_ascii_lowercase();
        let (digits, in_mm) = match lower.strip_suffix("mm") {
            Some(digits) => (digits, true),
            None => (lower.as_str(), false),
        };
        let mm = crate::coords::number(digits).ok_or(Fault::NotANumber)?;
        if !in_mm && digits.bytes().all(|b| b.is_ascii_digit()) && (1.0..=OLD_PIXELS as f64).contains(&mm) {
            return Err(Fault::Pixels(mm as u16));
        }
        Lineweight::of(mm).ok_or(Fault::NotListed)
    }
}

/// The listed lineweight of `mm` millimetres, for tests.
#[cfg(test)]
pub fn lw(mm: f64) -> Lineweight {
    Lineweight::of(mm).unwrap_or_else(|| panic!("{mm} is not a lineweight"))
}

/// The lineweights there are, as a complaint or a listing names them.
pub fn listed() -> String {
    Lineweight::all().map(Lineweight::word).collect::<Vec<_>>().join(" ")
}

/// What is said of `word`, a number that is not a lineweight for the
/// reason `fault` gives. (`Fault::NotANumber` is for the caller, who knows
/// what else the word could have been.)
pub fn complaint(word: &str, fault: Fault) -> String {
    match fault {
        Fault::Pixels(pixels) => {
            let meant = match Lineweight::of(pixels as f64) {
                Some(_) => format!(" For {pixels} mm, type {pixels}.00 or {pixels}mm."),
                None => String::new(),
            };
            format!(
                "\"{word}\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {}.{meant}",
                listed()
            )
        }
        Fault::NotListed | Fault::NotANumber => format!("\"{word}\" is not a lineweight. The lineweights are, in millimetres: {}.", listed()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_the_usual_one_from_0_13_to_2_11() {
        assert_eq!(listed(), "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11");
        assert_eq!(Lineweight::all().count(), 21);
        assert!(Lineweight::all().collect::<Vec<_>>().windows(2).all(|pair| pair[0] < pair[1]), "lightest first");
        assert_eq!(Lineweight::DEFAULT.text(), "0.25 mm");
        for weight in Lineweight::all() {
            assert_eq!(Lineweight::of(weight.mm()), Some(weight));
            assert_eq!(Lineweight::named(&weight.word()), Ok(weight), "{}", weight.word());
            assert_eq!(weight.text(), format!("{:.2} mm", weight.mm()));
        }
    }

    #[test]
    fn a_lineweight_is_read_with_or_without_its_unit() {
        let half = Lineweight::of(0.5).unwrap();
        for word in ["0.5", "0.50", ".5", "0.500", "0.5mm", "0.50MM", ".5mm", "+0.5", "5e-1"] {
            assert_eq!(Lineweight::named(word), Ok(half), "{word}");
        }
        // one and two millimetres: with a decimal point or the unit
        for (word, mm) in [("1.0", 1.0), ("1.00", 1.0), ("1mm", 1.0), ("2.0", 2.0), ("2.00mm", 2.0), ("2mm", 2.0), ("1.", 1.0)] {
            assert_eq!(Lineweight::named(word).map(Lineweight::mm), Ok(mm), "{word}");
        }
    }

    #[test]
    fn what_is_not_on_the_list_is_no_lineweight() {
        for word in ["0", "0.0", "0.1", "0.12", "0.14", "0.26", "0.45", "0.251", "0.2499", "1.5", "2.5", "2.12", "3.0", "9", "12", "-0.25", "-1", "0.25e2", "3mm", "25"] {
            assert_eq!(Lineweight::named(word), Err(Fault::NotListed), "{word}");
        }
        for word in ["", "wide", "thin", "mm", "0.5 mm", "0,5", "bylayer", "0.5m", "half", "1px", "nan", "inf"] {
            assert_eq!(Lineweight::named(word), Err(Fault::NotANumber), "{word}");
        }
        assert_eq!(Lineweight::of(0.3141), None);
    }

    #[test]
    fn a_whole_number_of_pixels_is_refused_even_where_the_list_has_it() {
        for pixels in 1..=8 {
            assert_eq!(Lineweight::named(&pixels.to_string()), Err(Fault::Pixels(pixels)));
        }
        assert_eq!(Lineweight::named("01"), Err(Fault::Pixels(1)));
        let list = "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11";
        assert_eq!(
            complaint("2", Fault::Pixels(2)),
            format!("\"2\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}. For 2 mm, type 2.00 or 2mm.")
        );
        assert_eq!(
            complaint("3", Fault::Pixels(3)),
            format!("\"3\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}.")
        );
        assert_eq!(complaint("0.45", Fault::NotListed), format!("\"0.45\" is not a lineweight. The lineweights are, in millimetres: {list}."));
    }

    #[test]
    fn a_heavier_line_is_drawn_wider_and_none_under_a_pixel() {
        let px = |mm: f64| Lineweight::of(mm).unwrap().pixels();
        assert_eq!([px(0.13), px(0.18), px(0.25), px(0.5), px(1.0), px(2.0)], [1.0, 1.0, 1.0, 2.0, 4.0, 8.0]);
        assert!((px(0.35) - 1.4).abs() < 1e-12 && (px(0.7) - 2.8).abs() < 1e-12 && (px(2.11) - 8.44).abs() < 1e-12);
        let widths: Vec<f64> = Lineweight::all().map(Lineweight::pixels).collect();
        assert!(widths.windows(2).all(|pair| pair[0] <= pair[1]));
        // from 0.25 up no two are drawn the same
        assert!(widths[4..].windows(2).all(|pair| pair[0] < pair[1]));
    }
}
