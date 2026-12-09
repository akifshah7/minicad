//! Dimension styles: how a dimension is drawn and how its number is
//! written, kept under a name so that many dimensions share it.
//!
//! A style has the size of the arrowheads, the height of the text, the gap
//! between the dimension line and the text, how finely the number is
//! rounded, and what it is written in: millimetres or inches, as a decimal
//! or as a fraction. Each dimension carries a copy of the settings of its
//! style (`Style`), with the number of the style they are of, so that it can
//! be drawn and pointed at knowing nothing else; the drawing writes the copy
//! afresh whenever the style is changed.
//!
//! Rounding is done here, on the way to the text, and nowhere else. What a
//! dimension measures is worked out from its points every time and is never
//! rounded or kept.

use crate::coords::number;
use crate::geom::fmt_num;

/// The name of the style every drawing starts with. It is always there.
pub const FIRST: &str = "Standard";
/// The longest name a style can have, in characters.
pub const NAME_MAX: usize = 16;
/// The most decimals a style can show, and so the finest fraction: 1/512.
pub const DECIMALS_MAX: u8 = 9;
/// The largest an arrowhead, a text height or a gap can be, in drawing units.
pub const SIZE_MAX: f64 = 1000.0;
/// Millimetres to the inch. The drawing is in millimetres.
pub const MM_PER_INCH: f64 = 25.4;

/// What a length is written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Mm,
    /// The length divided by 25.4, with `"` after it.
    Inch,
}

/// How a length is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Decimal,
    /// A whole number and a fraction of halves, quarters, eighths and so on.
    Fractional,
}

/// The settings of a dimension style, as each dimension of it carries them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The number of the named style these are the settings of. A style
    /// keeps its number when it is renamed, and no other style ever gets it.
    pub id: u32,
    /// The length of an arrowhead, in drawing units. Its back is a third as wide.
    pub arrow: f64,
    /// The height of the text.
    pub height: f64,
    /// The space between the dimension line and the foot of the text.
    pub gap: f64,
    /// How many decimals a number is rounded to; in a fractional style, the
    /// nearest of so many halvings: 4 is to the nearest sixteenth.
    pub decimals: u8,
    pub unit: Unit,
    pub form: Form,
}

/// A style under its name, as the drawing lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub style: Style,
}

/// The settings of a style, in the order they are listed and shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    Arrow,
    Text,
    Gap,
    Decimals,
    Units,
}

impl Setting {
    pub const ALL: [Setting; 5] = [Setting::Arrow, Setting::Text, Setting::Gap, Setting::Decimals, Setting::Units];

    /// The word that names it after `dimstyle`.
    pub fn name(self) -> &'static str {
        match self {
            Setting::Arrow => "arrow",
            Setting::Text => "text",
            Setting::Gap => "gap",
            Setting::Decimals => "decimals",
            Setting::Units => "units",
        }
    }

    /// What its row in the panel is headed.
    pub fn label(self) -> &'static str {
        match self {
            Setting::Arrow => "Arrow",
            Setting::Text => "Text",
            Setting::Gap => "Gap",
            Setting::Decimals => "Decimals",
            Setting::Units => "Units",
        }
    }

    /// The setting a word after `dimstyle` names.
    pub fn named(word: &str) -> Option<Setting> {
        match word.to_ascii_lowercase().as_str() {
            "arrow" | "arrows" | "a" => Some(Setting::Arrow),
            "text" | "height" | "t" => Some(Setting::Text),
            "gap" | "g" => Some(Setting::Gap),
            "decimals" | "decimal" | "dec" | "precision" => Some(Setting::Decimals),
            "units" | "unit" | "u" => Some(Setting::Units),
            _ => None,
        }
    }
}

/// `v`, which is not negative, rounded to `decimals` places: the whole
/// number of 10^-decimals nearest it, a half going up. The rounding is done
/// in decimal on the number as `list` shows it, to 9 places, so that 2.675
/// to two places is 2.68 although the nearest number a computer keeps is a
/// little under. Nothing for a number too large to count that finely.
fn steps(v: f64, decimals: u8) -> Option<u128> {
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    let shown = format!("{v:.9}");
    let billionths: u128 = shown.replace('.', "").parse().ok()?;
    let unit = 10u128.pow(9 - u32::from(decimals.min(DECIMALS_MAX)));
    Some((billionths + unit / 2) / unit)
}

/// `v` to `decimals` places, with no zeros at the end: 44.2, 5, 0.13.
fn decimal(v: f64, decimals: u8) -> String {
    let places = usize::from(decimals.min(DECIMALS_MAX));
    let Some(count) = steps(v.abs(), decimals) else {
        return fmt_num(v, places);
    };
    let unit = 10u128.pow(places as u32);
    let mut text = format!("{}.{:0places$}", count / unit, count % unit);
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if v < 0.0 && text != "0" { format!("-{text}") } else { text }
}

/// `v`, which is not negative, to the nearest of 2^`halvings` parts of
/// one, as a whole number and a fraction in its lowest terms: 1 1/2, 13/64,
/// 2, 0.
fn fraction(v: f64, halvings: u8) -> String {
    let parts = 1u128 << halvings.min(DECIMALS_MAX);
    let Some(count) = steps(v * parts as f64, 0) else {
        return fmt_num(v, 0);
    };
    let (whole, mut over, mut under) = (count / parts, count % parts, parts);
    while over > 0 && over % 2 == 0 {
        over /= 2;
        under /= 2;
    }
    match (whole, over) {
        (whole, 0) => whole.to_string(),
        (0, over) => format!("{over}/{under}"),
        (whole, over) => format!("{whole} {over}/{under}"),
    }
}

impl Style {
    /// How dimensions were drawn before there were styles, and how those
    /// of the style `Standard` are until it is changed.
    pub const STANDARD: Style = Style { id: 0, arrow: 3.0, height: 3.5, gap: 1.0, decimals: DECIMALS_MAX, unit: Unit::Mm, form: Form::Decimal };

    /// Half the width of an arrowhead at its back.
    pub fn arrow_half(&self) -> f64 {
        self.arrow / 6.0
    }

    /// A length of `v` drawing units as this style writes it: in
    /// millimetres or inches, rounded as the style says.
    pub fn length(&self, v: f64) -> String {
        let (v, mark) = match self.unit {
            Unit::Mm => (v, ""),
            Unit::Inch => (v / MM_PER_INCH, "\""),
        };
        let number = match self.form {
            Form::Decimal => decimal(v, self.decimals),
            Form::Fractional => fraction(v, self.decimals),
        };
        number + mark
    }

    /// An angle of `v` degrees as this style writes it: always a decimal,
    /// to as many places as the style has, with the degree sign.
    pub fn degrees(&self, v: f64) -> String {
        format!("{}\u{b0}", decimal(v, self.decimals))
    }

    /// `mm` or `inch`, and `decimal` or `fractional`.
    pub fn units(&self) -> String {
        let unit = match self.unit {
            Unit::Mm => "mm",
            Unit::Inch => "inch",
        };
        let form = match self.form {
            Form::Decimal => "decimal",
            Form::Fractional => "fractional",
        };
        format!("{unit} {form}")
    }

    /// How finely a number is rounded, in words: `2 decimals`, `to 1/16`.
    pub fn rounding(&self) -> String {
        match (self.form, self.decimals) {
            (Form::Decimal, 0) => "no decimals".to_string(),
            (Form::Decimal, 1) => "1 decimal".to_string(),
            (Form::Decimal, n) => format!("{n} decimals"),
            (Form::Fractional, 0) => "to whole numbers".to_string(),
            (Form::Fractional, n) => format!("to 1/{}", 1u32 << n),
        }
    }

    /// What a setting is, as it is listed and as it is typed.
    pub fn value(&self, setting: Setting) -> String {
        match setting {
            Setting::Arrow => fmt_num(self.arrow, 9),
            Setting::Text => fmt_num(self.height, 9),
            Setting::Gap => fmt_num(self.gap, 9),
            Setting::Decimals => self.decimals.to_string(),
            Setting::Units => self.units(),
        }
    }

    /// What a setting is, as its row in the panel shows it: the decimals
    /// of a fractional style with the fraction they stand for.
    pub fn shown(&self, setting: Setting) -> String {
        match (setting, self.form, self.decimals) {
            (Setting::Decimals, Form::Fractional, 0) => "0 (whole)".to_string(),
            (Setting::Decimals, Form::Fractional, n) => format!("{n} (1/{})", 1u32 << n),
            _ => self.value(setting),
        }
    }

    /// All the settings in a line: `arrow 3, text 3.5, gap 1, 2 decimals, mm decimal`.
    pub fn text(&self) -> String {
        format!(
            "arrow {}, text {}, gap {}, {}, {}",
            self.value(Setting::Arrow),
            self.value(Setting::Text),
            self.value(Setting::Gap),
            self.rounding(),
            self.units()
        )
    }

    /// The style with `setting` a step up, or with `forward` false a step
    /// down: the sizes by a half to the next multiple of a half (the gap by a
    /// quarter), the decimals by one, the units round the four there are.
    /// Nothing where the step would leave what the setting can be.
    pub fn stepped(&self, setting: Setting, forward: bool) -> Option<Style> {
        let by = |now: f64, step: f64| {
            let at = now / step;
            let next = if forward { (at + 1e-9).floor() + 1.0 } else { (at - 1e-9).ceil() - 1.0 };
            next * step
        };
        let mut next = *self;
        match setting {
            Setting::Arrow => next.arrow = Some(by(self.arrow, 0.5)).filter(|v| size_fault(*v, false).is_none())?,
            Setting::Text => next.height = Some(by(self.height, 0.5)).filter(|v| size_fault(*v, false).is_none())?,
            Setting::Gap => next.gap = Some(by(self.gap, 0.25)).filter(|v| size_fault(*v, true).is_none())?,
            Setting::Decimals => {
                next.decimals = if forward { self.decimals.checked_add(1).filter(|n| *n <= DECIMALS_MAX)? } else { self.decimals.checked_sub(1)? }
            }
            Setting::Units => {
                let round = [(Unit::Mm, Form::Decimal), (Unit::Mm, Form::Fractional), (Unit::Inch, Form::Decimal), (Unit::Inch, Form::Fractional)];
                let at = round.iter().position(|&both| both == (self.unit, self.form)).unwrap_or(0);
                (next.unit, next.form) = round[(at + if forward { 1 } else { round.len() - 1 }) % round.len()];
            }
        }
        Some(next)
    }
}

/// Why `v` cannot be the size of an arrowhead or the height of the text,
/// or with `or_nothing` the gap, which can be nothing; `None` if it can.
pub fn size_fault(v: f64, or_nothing: bool) -> Option<String> {
    if v.is_nan() {
        Some("it is not a number.".to_string())
    } else if v < 0.0 {
        Some(if or_nothing { "it cannot be less than 0." } else { "it has to be more than 0." }.to_string())
    } else if v == 0.0 && !or_nothing {
        Some("it has to be more than 0.".to_string())
    } else if v > SIZE_MAX {
        Some(format!("the most it can be is {}, in drawing units.", fmt_num(SIZE_MAX, 0)))
    } else {
        None
    }
}

/// How many decimals `word` says, or why it cannot say that.
pub fn decimals_named(word: &str) -> Result<u8, String> {
    let rule = format!("The decimals of a style are a whole number from 0 to {DECIMALS_MAX}");
    let Some(number) = number(word) else {
        return Err(format!("\"{word}\" is not a number of decimals. {rule}."));
    };
    if number.fract() != 0.0 {
        Err(format!("\"{word}\" is not a whole number. {rule}."))
    } else if number < 0.0 {
        Err(format!("A number cannot have {word} decimals. {rule}."))
    } else if number > f64::from(DECIMALS_MAX) {
        Err(format!(
            "{word} decimals are more than a dimension can show: a measurement is kept to about 15 digits in all, so past {DECIMALS_MAX} decimals \
             there is nothing true left to write. {rule}."
        ))
    } else {
        Ok(number as u8)
    }
}

/// The unit or the form `word` names: `mm`, `inch`, `decimal`, `fractional`.
pub fn unit_named(word: &str) -> Option<Result<Unit, Form>> {
    match word.to_ascii_lowercase().as_str() {
        "mm" | "millimetres" | "millimeters" | "metric" => Some(Ok(Unit::Mm)),
        "inch" | "inches" | "in" | "imperial" => Some(Ok(Unit::Inch)),
        "decimal" | "dec" => Some(Err(Form::Decimal)),
        "fractional" | "fraction" | "fractions" | "frac" => Some(Err(Form::Fractional)),
        _ => None,
    }
}

/// Why `name` cannot be the name of a style, if it cannot.
pub fn name_fault(name: &str) -> Option<String> {
    let count = name.chars().count();
    if count > NAME_MAX {
        return Some(format!("\"{name}\" has {count} characters; the name of a style has at most {NAME_MAX}."));
    }
    match name.chars().find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))) {
        Some(bad) => Some(format!("The name of a style is made of letters, digits, - _ and . only; \"{name}\" has \"{bad}\" in it.")),
        None if name.is_empty() => Some("A style needs a name.".to_string()),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(decimals: u8, unit: Unit, form: Form) -> Style {
        Style { decimals, unit, form, ..Style::STANDARD }
    }

    #[test]
    fn the_standard_style_writes_a_number_as_it_always_was() {
        let s = Style::STANDARD;
        for v in [0.0, 5.0, 12.5, 233.238075793812, 70.71067811865476, 0.1 + 0.2, 1e-10, 123456789.123456789, 1e20] {
            assert_eq!(s.length(v), fmt_num(v, 9), "{v}");
            assert_eq!(s.degrees(v), format!("{}\u{b0}", fmt_num(v, 9)), "{v}");
        }
    }

    #[test]
    fn a_number_is_rounded_to_the_decimals_of_the_style_a_half_going_up() {
        let to = |decimals: u8, v: f64| style(decimals, Unit::Mm, Form::Decimal).length(v);
        assert_eq!(to(2, 44.196152423), "44.2");
        assert_eq!(to(3, 44.196152423), "44.196");
        assert_eq!(to(0, 44.196152423), "44");
        assert_eq!(to(0, 44.5), "45");
        assert_eq!(to(1, 0.25), "0.3");
        assert_eq!(to(2, 0.125), "0.13");
        // 2.675 is kept as a little less; it is rounded as it is written
        assert_eq!(to(2, 2.675), "2.68");
        assert_eq!(to(2, 1.005), "1.01");
        assert_eq!(to(1, 0.3 - 0.05), "0.3");
        assert_eq!(to(2, 9.999), "10");
        assert_eq!(to(2, 0.004), "0");
        assert_eq!(to(4, 12.0), "12");
        assert_eq!(to(2, 12.30), "12.3");
        // no zeros at the end, but those of a whole number stay
        assert_eq!(to(1, 100.04), "100");
        assert_eq!(to(0, 1299.6), "1300");
    }

    #[test]
    fn every_number_of_decimals_from_none_to_nine() {
        let v = 1.0 / 3.0;
        let all: Vec<String> = (0..=9).map(|n| style(n, Unit::Mm, Form::Decimal).length(v)).collect();
        assert_eq!(all, ["0", "0.3", "0.33", "0.333", "0.3333", "0.33333", "0.333333", "0.3333333", "0.33333333", "0.333333333"]);
        let v = 2.0 / 3.0;
        let all: Vec<String> = (0..=9).map(|n| style(n, Unit::Mm, Form::Decimal).length(v)).collect();
        assert_eq!(all, ["1", "0.7", "0.67", "0.667", "0.6667", "0.66667", "0.666667", "0.6666667", "0.66666667", "0.666666667"]);
    }

    #[test]
    fn an_inch_style_divides_by_25_4_and_marks_the_number() {
        let to = |decimals: u8, v: f64| style(decimals, Unit::Inch, Form::Decimal).length(v);
        assert_eq!(to(3, 25.4), "1\"");
        assert_eq!(to(3, 50.8), "2\"");
        assert_eq!(to(3, 12.7), "0.5\"");
        assert_eq!(to(3, 38.1), "1.5\"");
        assert_eq!(to(3, 5.0), "0.197\"");
        assert_eq!(to(2, 66.0), "2.6\"");
        assert_eq!(to(9, 66.0), "2.598425197\"");
        assert_eq!(to(2, 0.0), "0\"");
    }

    #[test]
    fn a_fractional_style_writes_the_nearest_fraction_in_its_lowest_terms() {
        let inch = |halvings: u8, v: f64| style(halvings, Unit::Inch, Form::Fractional).length(v);
        assert_eq!(inch(4, 38.1), "1 1/2\"");
        assert_eq!(inch(4, 25.4), "1\"");
        assert_eq!(inch(4, 5.0), "3/16\"");
        assert_eq!(inch(6, 5.0), "13/64\"");
        assert_eq!(inch(4, 66.0), "2 5/8\"");
        assert_eq!(inch(0, 66.0), "3\"");
        assert_eq!(inch(4, 0.5), "0\"");
        assert_eq!(inch(1, 25.4 * 0.75), "1\"", "a half goes up");
        assert_eq!(inch(1, 25.4 * 0.74), "1/2\"");
        assert_eq!(inch(9, 25.4 / 512.0), "1/512\"");
        assert_eq!(inch(9, 25.4 * 3.0 / 512.0), "3/512\"");
        // a thirty-second is halfway between two sixteenths
        assert_eq!(inch(4, 25.4 / 32.0), "1/16\"");
        let mm = |halvings: u8, v: f64| style(halvings, Unit::Mm, Form::Fractional).length(v);
        assert_eq!(mm(2, 12.5), "12 1/2");
        assert_eq!(mm(2, 12.3), "12 1/4");
        assert_eq!(mm(3, 0.875), "7/8");
        assert_eq!(mm(2, 40.0), "40");
    }

    #[test]
    fn an_angle_is_a_decimal_in_any_style() {
        assert_eq!(style(1, Unit::Mm, Form::Decimal).degrees(18.434948823), "18.4\u{b0}");
        assert_eq!(style(4, Unit::Inch, Form::Fractional).degrees(18.434948823), "18.4349\u{b0}");
        assert_eq!(style(0, Unit::Inch, Form::Decimal).degrees(30.0), "30\u{b0}");
        assert_eq!(style(2, Unit::Inch, Form::Decimal).degrees(179.996), "180\u{b0}");
    }

    #[test]
    fn rounding_twice_is_never_done_on_a_rounded_number() {
        // 1.4449 to two places is 1.44: it is not first made 1.445 and then 1.45
        assert_eq!(style(2, Unit::Mm, Form::Decimal).length(1.4449), "1.44");
        assert_eq!(style(1, Unit::Mm, Form::Decimal).length(1.4449), "1.4");
        assert_eq!(style(0, Unit::Mm, Form::Decimal).length(1.4449), "1");
    }

    #[test]
    fn sizes_and_decimals_that_cannot_be_are_told_why() {
        assert_eq!(size_fault(3.0, false), None);
        assert_eq!(size_fault(0.001, false), None);
        assert_eq!(size_fault(1000.0, false), None);
        assert_eq!(size_fault(0.0, true), None);
        assert!(size_fault(-3.0, false).unwrap().contains("more than 0"));
        assert!(size_fault(0.0, false).unwrap().contains("more than 0"));
        assert!(size_fault(-0.5, true).unwrap().contains("less than 0"));
        assert!(size_fault(1000.5, false).unwrap().contains("1000"));
        assert!(size_fault(f64::INFINITY, true).unwrap().contains("1000"));
        assert!(size_fault(f64::NAN, true).unwrap().contains("not a number"));

        assert_eq!(decimals_named("0"), Ok(0));
        assert_eq!(decimals_named("9"), Ok(9));
        assert_eq!(decimals_named("2.0"), Ok(2));
        assert!(decimals_named("12").unwrap_err().contains("12 decimals are more"));
        assert!(decimals_named("10").unwrap_err().contains("from 0 to 9"));
        assert!(decimals_named("-1").unwrap_err().contains("cannot have -1 decimals"));
        assert!(decimals_named("2.5").unwrap_err().contains("not a whole number"));
        assert!(decimals_named("two").unwrap_err().contains("not a number of decimals"));
        assert!(decimals_named("nan").unwrap_err().contains("not a number of decimals"));
        assert!(decimals_named("inf").unwrap_err().contains("not a number of decimals"));
        assert!(decimals_named("1e30").unwrap_err().contains("more than a dimension can show"));
    }

    #[test]
    fn units_and_settings_by_their_words() {
        assert_eq!(unit_named("MM"), Some(Ok(Unit::Mm)));
        assert_eq!(unit_named("inch"), Some(Ok(Unit::Inch)));
        assert_eq!(unit_named("in"), Some(Ok(Unit::Inch)));
        assert_eq!(unit_named("decimal"), Some(Err(Form::Decimal)));
        assert_eq!(unit_named("Fractional"), Some(Err(Form::Fractional)));
        assert_eq!(unit_named("feet"), None);
        for setting in Setting::ALL {
            assert_eq!(Setting::named(setting.name()), Some(setting));
            assert_eq!(Setting::named(setting.label()), Some(setting));
        }
        assert_eq!(Setting::named("height"), Some(Setting::Text));
        assert_eq!(Setting::named("colour"), None);
    }

    #[test]
    fn a_style_says_what_it_is() {
        let s = Style::STANDARD;
        assert_eq!(s.text(), "arrow 3, text 3.5, gap 1, 9 decimals, mm decimal");
        let s = Style { arrow: 2.5, height: 2.5, gap: 0.625, ..style(4, Unit::Inch, Form::Fractional) };
        assert_eq!(s.text(), "arrow 2.5, text 2.5, gap 0.625, to 1/16, inch fractional");
        assert_eq!(s.shown(Setting::Decimals), "4 (1/16)");
        assert_eq!(s.value(Setting::Decimals), "4");
        assert_eq!(style(0, Unit::Mm, Form::Fractional).rounding(), "to whole numbers");
        assert_eq!(style(0, Unit::Mm, Form::Fractional).shown(Setting::Decimals), "0 (whole)");
        assert_eq!(style(0, Unit::Mm, Form::Decimal).rounding(), "no decimals");
        assert_eq!(style(1, Unit::Mm, Form::Decimal).rounding(), "1 decimal");
        assert_eq!(s.arrow_half(), 2.5 / 6.0);
        assert_eq!(Style::STANDARD.arrow_half(), 0.5);
    }

    #[test]
    fn a_step_goes_to_the_next_half_and_stops_at_the_ends() {
        let s = Style::STANDARD;
        assert_eq!(s.stepped(Setting::Arrow, true).unwrap().arrow, 3.5);
        assert_eq!(s.stepped(Setting::Arrow, false).unwrap().arrow, 2.5);
        let odd = Style { arrow: 2.7, gap: 0.625, ..s };
        assert_eq!(odd.stepped(Setting::Arrow, true).unwrap().arrow, 3.0);
        assert_eq!(odd.stepped(Setting::Arrow, false).unwrap().arrow, 2.5);
        assert_eq!(odd.stepped(Setting::Gap, true).unwrap().gap, 0.75);
        assert_eq!(odd.stepped(Setting::Gap, false).unwrap().gap, 0.5);
        assert_eq!(Style { height: 0.5, ..s }.stepped(Setting::Text, false), None, "no text of no height");
        assert_eq!(Style { gap: 0.25, ..s }.stepped(Setting::Gap, false).unwrap().gap, 0.0);
        assert_eq!(Style { gap: 0.0, ..s }.stepped(Setting::Gap, false), None);
        assert_eq!(Style { arrow: 1000.0, ..s }.stepped(Setting::Arrow, true), None);
        assert_eq!(s.stepped(Setting::Decimals, true), None, "nine is the most");
        assert_eq!(s.stepped(Setting::Decimals, false).unwrap().decimals, 8);
        assert_eq!(Style { decimals: 0, ..s }.stepped(Setting::Decimals, false), None);
        // the units go round: mm decimal, mm fractional, inch decimal, inch fractional
        let mut round = Vec::new();
        let mut at = s;
        for _ in 0..4 {
            at = at.stepped(Setting::Units, true).unwrap();
            round.push(at.units());
        }
        assert_eq!(round, ["mm fractional", "inch decimal", "inch fractional", "mm decimal"]);
        assert_eq!(s.stepped(Setting::Units, false).unwrap().units(), "inch fractional");
        // only the one setting changes
        assert_eq!(s.stepped(Setting::Text, true).unwrap(), Style { height: 4.0, ..s });
    }

    #[test]
    fn names_are_checked() {
        for good in ["Standard", "ISO-25", "inch_frac", "a.b", "ABCDEFGHIJKLMNOP"] {
            assert_eq!(name_fault(good), None, "{good}");
        }
        assert!(name_fault("").unwrap().contains("needs a name"));
        assert!(name_fault("a b").unwrap().contains("\" \""));
        assert!(name_fault("1/16").unwrap().contains("\"/\""));
        assert!(name_fault("ABCDEFGHIJKLMNOPQ").unwrap().contains("17 characters"));
    }
}
