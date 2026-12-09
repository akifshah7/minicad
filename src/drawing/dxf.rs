//! DXF: the shapes of the drawing and their layers, written as a file
//! that other drafting programs read (`save NAME.dxf`).
//!
//! The file is the text kind of DXF as AutoCAD Release 12 wrote it
//! (`AC1009`). That is the oldest kind still read everywhere and the
//! smallest: a few lines of header, two tables and the objects, with none
//! of the handles, owners and dictionaries a later kind is refused
//! without. Nothing here can open a DXF, so the file cannot be tried in
//! the programs it is for, and the kind with the least in it to get wrong
//! is the one written. What that costs is in `Report`.
//!
//! A DXF is pairs of lines: a number that says what the next line is (a
//! "group code"), and the value.
//!
//! ```text
//! SECTION HEADER      $ACADVER AC1009, $LTSCALE
//! SECTION TABLES
//!   TABLE LTYPE       CONTINUOUS, HIDDEN, CENTER, with their dashes
//!   TABLE LAYER       each layer: name, colour, line type, off, frozen, locked
//! SECTION ENTITIES    LINE, CIRCLE, ARC, POLYLINE with its VERTEXes and SEQEND,
//!                     TEXT for each line of a text
//! EOF
//! ```
//!
//! The line types come before the layers, which name them, as the format
//! asks. Every object names its layer, and its colour and line type only
//! if it has one of its own: without, they are the layer's.

use super::{Drawing, Entity};
use crate::layer;
use crate::linetype::{LineType, TYPES};
use crate::lineweight::Lineweight;
use crate::props::Own;
use crate::text::{self, Justify};

/// What the name of a DXF file ends in.
pub const EXTENSION: &str = ".dxf";

/// What a drawing lost on its way into a DXF.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// How many objects are in the file.
    pub written: usize,
    /// The kinds of object that are not, as `select::kind` names them,
    /// with how many of each, in the order they first come in the drawing.
    pub left_out: Vec<(&'static str, usize)>,
    /// How many colours, of layers and of objects, are not one of the 255
    /// this kind of DXF has and were written as the nearest of them.
    pub nearest: usize,
    /// A layer or an object has a lineweight other than the one every
    /// layer starts with. This kind of DXF has no lineweights.
    pub weights: bool,
    /// How many objects have a line type scale of their own. This kind of
    /// DXF has one scale, the drawing's.
    pub scales: usize,
    /// How many texts have more lines than one. This kind of DXF has no
    /// text of several lines: each line is written as a text by itself,
    /// where it is, and they are no longer one object.
    pub notes: usize,
    /// How many blocks the drawing has. None of them is in the file.
    pub blocks: usize,
}

/// A number as a DXF has it: with a decimal point always, in full, so
/// that it reads back as the same value to the last bit. One too large or
/// too small to write out is given a power of ten, `1.5E-7`, as AutoCAD
/// writes them.
fn real(v: f64) -> String {
    let size = v.abs();
    if v == 0.0 || (1e-5..1e16).contains(&size) {
        let plain = format!("{v}");
        return if plain.contains('.') { plain } else { format!("{plain}.0") };
    }
    let text = format!("{v:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let point = if digits.contains('.') { "" } else { ".0" };
    let sign = if power.starts_with('-') { "" } else { "+" };
    format!("{digits}{point}E{sign}{power}")
}

/// The colour a colour number of a DXF stands for, 1 to 255, as 0xRRGGBB.
///
/// 1 to 7 are red, yellow, green, cyan, blue, magenta and white; 8 and 9
/// two grays. 10 to 249 are 24 hues, 15 degrees apart from red round
/// through green and blue, ten numbers to each: the even ones the full
/// hue at five strengths, the odd ones the same mixed half with white.
/// 250 to 255 are six grays up to white.
///
/// The programs do not draw the darker and the gray ones quite alike, so
/// a colour found here by nearness is the same number in all of them but
/// not to the last shade the same colour.
fn palette(index: u8) -> u32 {
    const FIRST: [u32; 9] = [0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff, 0xffffff, 0x808080, 0xc0c0c0];
    const GRAYS: [u32; 6] = [0x333333, 0x505050, 0x696969, 0x828282, 0xbebebe, 0xffffff];
    const STRENGTHS: [f64; 5] = [1.0, 0.8, 0.6, 0.5, 0.3];
    match index {
        0 => 0,
        1..=9 => FIRST[index as usize - 1],
        250..=255 => GRAYS[index as usize - 250],
        _ => {
            let sixth = ((index - 10) / 10) as f64 / 4.0;
            let most = STRENGTHS[(index % 10 / 2) as usize];
            let least = if index % 2 == 1 { most / 2.0 } else { 0.0 };
            let middle = least + (most - least) * (1.0 - (sixth % 2.0 - 1.0).abs());
            let (r, g, b) = match sixth as u32 {
                0 => (most, middle, least),
                1 => (middle, most, least),
                2 => (least, most, middle),
                3 => (least, middle, most),
                4 => (middle, least, most),
                _ => (most, least, middle),
            };
            let byte = |part: f64| (part * 255.0) as u32;
            byte(r) << 16 | byte(g) << 8 | byte(b)
        }
    }
}

/// The numbers the colours that have names are written as: each the
/// colour of that name in a DXF, which is drawn a little differently
/// there (its red is 255,0,0) but is the colour that was meant.
const NAMED: [(&str, u8); 9] =
    [("white", 7), ("red", 1), ("yellow", 2), ("green", 3), ("cyan", 4), ("blue", 5), ("magenta", 6), ("orange", 30), ("gray", 8)];

/// The colour number a colour is written as, and whether that is the
/// colour itself and not only the nearest there is. Of two as near, the
/// lower number.
fn color_number(rgb: u32) -> (u8, bool) {
    let name = layer::color_name(rgb);
    if let Some(&(_, index)) = NAMED.iter().find(|(named, _)| *named == name) {
        return (index, true);
    }
    let apart = |index: u8| -> u32 {
        let other = palette(index);
        [16, 8, 0].iter().map(|shift| ((rgb >> shift) & 0xff).abs_diff((other >> shift) & 0xff).pow(2)).sum()
    };
    let index = (1..=255u8).min_by_key(|&index| (apart(index), index)).unwrap_or(7);
    (index, apart(index) == 0)
}

/// A line of text as a DXF has it. The three signs that are not on every
/// keyboard are written as the codes every program reads them from, which
/// are also the codes they are typed with here: `%%d` for the degree
/// sign, `%%c` for the diameter sign and `%%p` for plus or minus. A
/// percent sign is written as itself, except where it would then read as
/// the beginning of a code, beside another one or before one of the three
/// signs: there it is `%%%`, the code for a percent sign.
fn text_value(line: &str) -> String {
    let coded = |c: char| matches!(c, '%' | '\u{b0}' | '\u{d8}' | '\u{b1}');
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    for (nth, &c) in chars.iter().enumerate() {
        match c {
            '\u{b0}' => out += "%%d",
            '\u{d8}' => out += "%%c",
            '\u{b1}' => out += "%%p",
            '%' if chars.get(nth + 1).is_some_and(|next| coded(*next)) || (nth > 0 && chars[nth - 1] == '%') => out += "%%%",
            c => out.push(c),
        }
    }
    out
}

/// The name a line type has in the file.
fn type_name(kind: LineType) -> String {
    kind.name().to_ascii_uppercase()
}

/// What a line type looks like, in the letters a list of them shows.
fn type_sketch(kind: LineType) -> &'static str {
    match kind {
        LineType::Continuous => "Solid line",
        LineType::Hidden => "Hidden __ __ __ __ __ __ __ __ __ __ __ __",
        LineType::Center => "Center ____ _ ____ _ ____ _ ____ _ ____ _",
    }
}

/// The lines of a DXF as they are put together: a group code and its
/// value in turn.
#[derive(Default)]
struct Pairs {
    text: String,
}

impl Pairs {
    fn put(&mut self, code: u16, value: &str) {
        self.text += &format!("{code}\n{value}\n");
    }

    fn count(&mut self, code: u16, value: i64) {
        self.put(code, &value.to_string());
    }

    fn real(&mut self, code: u16, value: f64) {
        self.put(code, &real(value));
    }

    /// A point: `code` is 10 for the first of an object and 11 for the
    /// second; y and z are ten and twenty more. The drawing is flat, and
    /// z is written as the 0 it is.
    fn point(&mut self, code: u16, x: f64, y: f64) {
        self.real(code, x);
        self.real(code + 10, y);
        self.real(code + 20, 0.0);
    }

    /// What every object begins with: what it is, its layer, and its line
    /// type and colour if it has them of its own.
    fn begin(&mut self, kind: &str, layer: &str, own: Own, report: &mut Report) {
        self.put(0, kind);
        self.put(8, layer);
        if let Some(kind) = own.line_type {
            self.put(6, &type_name(kind));
        }
        if let Some(rgb) = own.color {
            let (index, exact) = color_number(rgb);
            self.count(62, index as i64);
            report.nearest += usize::from(!exact);
        }
    }
}

impl Drawing {
    /// The drawing as the text of a DXF file, and what of it is not in
    /// there.
    ///
    /// In it: every line, circle, arc, polyline and text, in the order
    /// drawn, on its layer, with a colour or a line type of its own if it
    /// has one; a text of several lines as a text for each line;
    /// the layers with their colours, line types and whether each is off,
    /// frozen or locked; the three line types with their dashes, and the
    /// line type scale of the drawing. Coordinates are written in full.
    ///
    /// Not in it: dimensions, hatches and leaders; lineweights; the
    /// line type scale of single objects; which layer is current; the
    /// blocks. A colour is one of 255.
    pub fn dxf_text(&self) -> (String, Report) {
        let mut report = Report { blocks: self.blocks.len(), ..Report::default() };
        let mut out = Pairs::default();

        out.put(0, "SECTION");
        out.put(2, "HEADER");
        out.put(9, "$ACADVER");
        out.put(1, "AC1009");
        out.put(9, "$LTSCALE");
        out.real(40, self.ltscale);
        out.put(0, "ENDSEC");

        out.put(0, "SECTION");
        out.put(2, "TABLES");
        out.put(0, "TABLE");
        out.put(2, "LTYPE");
        out.count(70, TYPES.len() as i64);
        for &(_, kind) in TYPES {
            let dashes = kind.pattern();
            out.put(0, "LTYPE");
            out.put(2, &type_name(kind));
            out.count(70, 0);
            out.put(3, type_sketch(kind));
            // 65 is the letter A: the only way a pattern is ever lined up.
            out.count(72, 65);
            out.count(73, dashes.len() as i64);
            out.real(40, dashes.iter().fold(0.0, |all, part| all + part));
            // A dash is a length, a gap the length with a minus before it.
            for (nth, part) in dashes.iter().enumerate() {
                out.real(49, if nth % 2 == 0 { *part } else { -part });
            }
        }
        out.put(0, "ENDTAB");
        out.put(0, "TABLE");
        out.put(2, "LAYER");
        out.count(70, self.layers.len() as i64);
        for layer in &self.layers {
            let (index, exact) = color_number(layer.color);
            report.nearest += usize::from(!exact);
            report.weights |= layer.weight != Lineweight::DEFAULT;
            out.put(0, "LAYER");
            out.put(2, &layer.name);
            // 1 is frozen and 4 locked; a layer that is off has its colour
            // with a minus before it.
            out.count(70, i64::from(layer.frozen) + 4 * i64::from(layer.locked));
            out.count(62, if layer.on { index as i64 } else { -(index as i64) });
            out.put(6, &type_name(layer.line_type));
        }
        out.put(0, "ENDTAB");
        out.put(0, "ENDSEC");

        out.put(0, "SECTION");
        out.put(2, "ENTITIES");
        for (index, entity) in self.entities.iter().enumerate() {
            let (name, own) = (self.layer(index).name.as_str(), self.own(index));
            match entity {
                Entity::Line { a, b } => {
                    out.begin("LINE", name, own, &mut report);
                    out.point(10, a.x, a.y);
                    out.point(11, b.x, b.y);
                }
                Entity::Circle { center, radius } => {
                    out.begin("CIRCLE", name, own, &mut report);
                    out.point(10, center.x, center.y);
                    out.real(40, *radius);
                }
                Entity::Arc { center, radius, start, end, .. } => {
                    out.begin("ARC", name, own, &mut report);
                    out.point(10, center.x, center.y);
                    out.real(40, *radius);
                    // Counterclockwise from the first angle to the second,
                    // in degrees, as the drawing has them.
                    out.real(50, turn(*start));
                    out.real(51, turn(*end));
                }
                Entity::Polyline { verts, closed } => {
                    out.begin("POLYLINE", name, own, &mut report);
                    // 66: its corners follow, each an object of its own,
                    // up to a SEQEND. The point is not one of them: it is
                    // there to say how high the polyline lies, which is 0.
                    out.count(66, 1);
                    out.point(10, 0.0, 0.0);
                    out.count(70, i64::from(*closed));
                    for vertex in verts {
                        out.put(0, "VERTEX");
                        out.put(8, name);
                        out.point(10, vertex.p.x, vertex.p.y);
                        // The side that leaves the corner, as the drawing
                        // keeps it: the tangent of a quarter of the angle
                        // an arc turns through, and nothing for a
                        // straight one.
                        if vertex.bulge != 0.0 {
                            out.real(42, vertex.bulge);
                        }
                    }
                    out.put(0, "SEQEND");
                    out.put(8, name);
                }
                Entity::Text { at, height, angle, justify, lines } => {
                    // A `TEXT` holds one line, so each line of a note is
                    // one, where it is drawn. Its first point is the left
                    // end of its baseline. A line that is not justified
                    // left says so (72: 1 about its middle, 2 from its
                    // right end) and has the point it is justified about
                    // as its second, which is the one a program then goes
                    // by: its own letters are not as wide as these.
                    for (nth, line) in lines.iter().enumerate() {
                        out.begin("TEXT", name, own, &mut report);
                        let origin = text::line_origin(*at, *height, *angle, *justify, line, nth);
                        out.point(10, origin.x, origin.y);
                        out.real(40, *height);
                        out.put(1, &text_value(line));
                        out.real(50, turn(*angle));
                        if *justify != Justify::Left {
                            let about = text::line_point(*at, *height, *angle, nth);
                            out.count(72, if *justify == Justify::Centre { 1 } else { 2 });
                            out.point(11, about.x, about.y);
                        }
                    }
                    report.notes += usize::from(lines.len() > 1);
                }
                Entity::Dimension { .. }
                | Entity::Radial { .. }
                | Entity::Angular { .. }
                | Entity::Hatch { .. }
                | Entity::Leader { .. }
                | Entity::Insert { .. } => {
                    let kind = crate::select::kind(entity);
                    match report.left_out.iter_mut().find(|(known, _)| *known == kind) {
                        Some((_, many)) => *many += 1,
                        None => report.left_out.push((kind, 1)),
                    }
                    continue;
                }
            }
            report.written += 1;
            report.weights |= own.weight.is_some_and(|weight| weight != Lineweight::DEFAULT);
            report.scales += usize::from(own.scale.is_some());
        }
        out.put(0, "ENDSEC");
        out.put(0, "EOF");
        (out.text, report)
    }
}

/// An angle as a DXF has it: from 0 up to but not 360.
fn turn(degrees: f64) -> f64 {
    // A remainder can round up to 360 itself, and that of a negative zero
    // is one.
    let within = degrees.rem_euclid(360.0);
    if within >= 360.0 { 0.0 } else { within + 0.0 }
}

/// Writes `drawing` to the file at `path` as a DXF, whole or not at all,
/// as `file::save` writes its own. Says whether a file was there, and
/// what of the drawing is not in this one.
pub fn save(drawing: &Drawing, path: &str) -> std::io::Result<(bool, Report)> {
    let (text, report) = drawing.dxf_text();
    super::file::write_whole(path, &text).map(|replaced| (replaced, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::geom::Point;
    use crate::layer::Layer;
    use crate::drawing::Vertex;

    /// A DXF as a second pair of eyes reads it. Nothing here is shared
    /// with the writing above: it is the rules of the format set down a
    /// second time, as strictly as they can be put, so that a slip in the
    /// writing does not pass because the same slip reads it back.
    ///
    /// It is not another program. What is believed wrongly about the
    /// format is believed wrongly here too.
    #[derive(Debug, Default, PartialEq)]
    struct Read {
        ltscale: f64,
        /// Each line type: its name and its dashes, gaps with a minus.
        types: Vec<(String, Vec<f64>)>,
        layers: Vec<ReadLayer>,
        shapes: Vec<Shape>,
    }

    #[derive(Debug, PartialEq)]
    struct ReadLayer {
        name: String,
        frozen: bool,
        locked: bool,
        on: bool,
        color: i64,
        line_type: String,
    }

    #[derive(Debug, Default, PartialEq)]
    struct Shape {
        kind: String,
        layer: String,
        line_type: Option<String>,
        color: Option<i64>,
        /// The numbers of its geometry as bits, in the order of the file,
        /// each with its group code: a negative zero is not a zero here.
        numbers: Vec<(u16, u64)>,
        /// Of a polyline: whether it is closed, and its corners as x, y
        /// and bulge.
        closed: bool,
        corners: Vec<[u64; 3]>,
        /// Of a text: what it says, with the codes for signs read as the
        /// signs, and 1 if it is justified about its middle or 2 if from
        /// its right end.
        says: String,
        justified: i64,
    }

    /// A line of text as a program reads it from a DXF: `%%d`, `%%c` and
    /// `%%p` in either case are the degree sign, the diameter sign and
    /// plus or minus, and `%%%` is a percent sign. Two percent signs
    /// before anything else begin a code that was not meant: they switch
    /// underlining on, or stand for a character by its number.
    fn read_text(value: &str) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = value;
        while let Some(at) = rest.find("%%") {
            out.push_str(&rest[..at]);
            let mut after = rest[at + 2..].chars();
            out.push(match after.next() {
                Some('d' | 'D') => '\u{b0}',
                Some('c' | 'C') => '\u{d8}',
                Some('p' | 'P') => '\u{b1}',
                Some('%') => '%',
                other => return Err(format!("\"{value}\" has %% before {other:?}")),
            });
            rest = after.as_str();
        }
        out.push_str(rest);
        Ok(out)
    }

    /// A real number, by the letter: digits, a point, digits, and a power
    /// of ten after an `E` if any.
    fn read_real(text: &str) -> Result<f64, String> {
        let (digits, power) = text.split_once('E').map_or((text, None), |(digits, power)| (digits, Some(power)));
        let unsigned = digits.strip_prefix('-').unwrap_or(digits);
        let (whole, part) = unsigned.split_once('.').ok_or(format!("\"{text}\" has no decimal point"))?;
        let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !all_digits(whole) || !all_digits(part) {
            return Err(format!("\"{text}\" is not a number"));
        }
        if let Some(power) = power {
            let size = power.strip_prefix(['+', '-']).ok_or(format!("\"{text}\" has a power with no sign"))?;
            if !all_digits(size) {
                return Err(format!("\"{text}\" is not a number"));
            }
        }
        text.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or(format!("\"{text}\" is not a number that can be held"))
    }

    /// The pairs of a file, each value checked for the kind its group
    /// code says it is.
    fn pairs(text: &str) -> Result<Vec<(u16, String)>, String> {
        if !text.is_ascii() {
            return Err("not all of it is ASCII".to_string());
        }
        if text.contains('\r') || text.contains('\t') || !text.ends_with('\n') {
            return Err("a line end that is not one new line, or a tab".to_string());
        }
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() % 2 != 0 {
            return Err(format!("{} lines: not pairs", lines.len()));
        }
        let mut found = Vec::new();
        for (nth, pair) in lines.chunks(2).enumerate() {
            let at = nth * 2 + 1;
            let (code, value) = (pair[0], pair[1]);
            if value.len() > 255 {
                return Err(format!("line {}: {} characters", at + 1, value.len()));
            }
            if code.is_empty() || code.len() > 3 || !code.bytes().all(|b| b.is_ascii_digit()) || (code.len() > 1 && code.starts_with('0')) {
                return Err(format!("line {at}: \"{code}\" is not a group code"));
            }
            let number: u16 = code.parse().map_err(|_| format!("line {at}: \"{code}\""))?;
            match number {
                // What a text says may have spaces at its ends; a name may not.
                1 if !value.is_empty() => {}
                0..=9 => {
                    if value.is_empty() || value != value.trim() {
                        return Err(format!("line {}: \"{value}\" is empty or has spaces round it", at + 1));
                    }
                }
                10..=59 => {
                    read_real(value).map_err(|why| format!("line {}: {why}", at + 1))?;
                }
                60..=79 => {
                    let unsigned = value.strip_prefix('-').unwrap_or(value);
                    let whole = !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit()) && (unsigned == "0" || !unsigned.starts_with('0'));
                    if !whole || value.parse::<i16>().is_err() || value == "-0" {
                        return Err(format!("line {}: \"{value}\" is not a whole number of 16 bits", at + 1));
                    }
                }
                _ => return Err(format!("line {at}: group code {number} is not one Release 12 has for these")),
            }
            found.push((number, value.to_string()));
        }
        Ok(found)
    }

    /// The pairs still to be read, taken one at a time by what each has
    /// to be.
    struct Left<'a> {
        pairs: &'a [(u16, String)],
        at: usize,
    }

    impl Left<'_> {
        fn peek(&self) -> Option<(u16, &str)> {
            self.pairs.get(self.at).map(|(code, value)| (*code, value.as_str()))
        }

        fn here(&self) -> String {
            match self.peek() {
                Some((code, value)) => format!("pair {} ({code}, \"{value}\")", self.at + 1),
                None => "the end".to_string(),
            }
        }

        /// Whether the next pair is this one; it is taken if so.
        fn takes(&mut self, code: u16, value: &str) -> bool {
            let is = self.peek() == Some((code, value));
            self.at += usize::from(is);
            is
        }

        fn expect(&mut self, code: u16, value: &str) -> Result<(), String> {
            if self.takes(code, value) { Ok(()) } else { Err(format!("{}: expected {code}, \"{value}\"", self.here())) }
        }

        fn text(&mut self, code: u16) -> Result<String, String> {
            match self.peek() {
                Some((found, value)) if found == code => {
                    let value = value.to_string();
                    self.at += 1;
                    Ok(value)
                }
                _ => Err(format!("{}: expected group {code}", self.here())),
            }
        }

        fn text_if(&mut self, code: u16) -> Option<String> {
            let is = self.peek().is_some_and(|(found, _)| found == code);
            if is { self.text(code).ok() } else { None }
        }

        fn real(&mut self, code: u16) -> Result<f64, String> {
            let text = self.text(code)?;
            read_real(&text)
        }

        fn whole(&mut self, code: u16) -> Result<i64, String> {
            let text = self.text(code)?;
            text.parse::<i64>().map_err(|_| format!("\"{text}\""))
        }
    }

    /// A name of a layer or a line type as any of the programs takes it:
    /// 1 to 31 characters, none of them a space or one of the marks a
    /// name may not have.
    fn name_fault(name: &str) -> Option<String> {
        let bad = |c: char| c.is_whitespace() || c.is_control() || "<>/\\\":;?*|=,`".contains(c);
        (name.is_empty() || name.len() > 31 || name.chars().any(bad)).then(|| format!("\"{name}\" cannot be a name"))
    }

    /// What every object begins with after its kind: its layer, which the
    /// table has, and a line type the table has and a colour from 1 to
    /// 255 if it has them of its own, in that order.
    fn begun(left: &mut Left, kind: &str, read: &Read) -> Result<Shape, String> {
        let layer = left.text(8)?;
        if !read.layers.iter().any(|known| known.name == layer) {
            return Err(format!("{kind} on layer \"{layer}\", which the table has not got"));
        }
        let line_type = left.text_if(6);
        if let Some(name) = &line_type {
            if !read.types.iter().any(|(known, _)| known == name) {
                return Err(format!("{kind} of line type \"{name}\", which the table has not got"));
            }
        }
        let color = match left.peek() {
            Some((62, _)) => Some(left.whole(62)?),
            _ => None,
        };
        if color.is_some_and(|index| !(1..=255).contains(&index)) {
            return Err(format!("{kind} of colour {color:?}"));
        }
        Ok(Shape { kind: kind.to_string(), layer, line_type, color, ..Shape::default() })
    }

    /// The numbers of an object, each under its group code, in order. A
    /// height above the drawing has to be 0.
    fn numbers(left: &mut Left, codes: &[u16], shape: &mut Shape) -> Result<(), String> {
        for &code in codes {
            let value = left.real(code)?;
            if (30..40).contains(&code) {
                if value.to_bits() != 0 {
                    return Err(format!("a height of {value}"));
                }
            } else {
                shape.numbers.push((code, value.to_bits()));
            }
        }
        Ok(())
    }

    /// Reads a whole file by the rules of Release 12, or says where it
    /// breaks one.
    fn check(text: &str) -> Result<Read, String> {
        let pairs = pairs(text)?;
        let mut left = Left { pairs: &pairs, at: 0 };
        let mut read = Read::default();

        left.expect(0, "SECTION")?;
        left.expect(2, "HEADER")?;
        left.expect(9, "$ACADVER")?;
        left.expect(1, "AC1009")?;
        left.expect(9, "$LTSCALE")?;
        read.ltscale = left.real(40)?;
        if read.ltscale <= 0.0 {
            return Err(format!("a line type scale of {}", read.ltscale));
        }
        left.expect(0, "ENDSEC")?;

        // The line types first: the layers name them.
        left.expect(0, "SECTION")?;
        left.expect(2, "TABLES")?;
        left.expect(0, "TABLE")?;
        left.expect(2, "LTYPE")?;
        let said = left.whole(70)?;
        while left.takes(0, "LTYPE") {
            let name = left.text(2)?;
            if name != name.to_ascii_uppercase() || name_fault(&name).is_some() || read.types.iter().any(|(known, _)| *known == name) {
                return Err(format!("line type \"{name}\": not a name in capitals, or there twice"));
            }
            if left.whole(70)? != 0 {
                return Err(format!("line type {name}: flags"));
            }
            left.text(3)?;
            if left.whole(72)? != 65 {
                return Err(format!("line type {name}: lined up by something that is not 65"));
            }
            let many = left.whole(73)?;
            let length = left.real(40)?;
            let mut dashes = Vec::new();
            while let Some((49, _)) = left.peek() {
                dashes.push(left.real(49)?);
            }
            let alternate = dashes.iter().enumerate().all(|(nth, part)| if nth % 2 == 0 { *part > 0.0 } else { *part < 0.0 });
            if dashes.len() as i64 != many || !alternate || dashes.iter().map(|part| part.abs()).sum::<f64>() != length || length.is_sign_negative() {
                return Err(format!("line type {name}: {many} parts and a length of {length} said, {dashes:?} there"));
            }
            read.types.push((name, dashes));
        }
        if read.types.len() as i64 != said || read.types.first().map(|(name, dashes)| (name.as_str(), dashes.len())) != Some(("CONTINUOUS", 0)) {
            return Err(format!("{said} line types said, {} there, or the first is not CONTINUOUS", read.types.len()));
        }
        left.expect(0, "ENDTAB")?;

        left.expect(0, "TABLE")?;
        left.expect(2, "LAYER")?;
        let said = left.whole(70)?;
        while left.takes(0, "LAYER") {
            let name = left.text(2)?;
            if let Some(why) = name_fault(&name) {
                return Err(format!("layer: {why}"));
            }
            // The programs take names for the same whatever the case of
            // their letters.
            if read.layers.iter().any(|known| known.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("layer \"{name}\" is there twice"));
            }
            let flags = left.whole(70)?;
            if flags & !5 != 0 {
                return Err(format!("layer {name}: flags {flags}"));
            }
            let color = left.whole(62)?;
            if color == 0 || color.abs() > 255 {
                return Err(format!("layer {name}: colour {color}"));
            }
            let line_type = left.text(6)?;
            if !read.types.iter().any(|(known, _)| *known == line_type) {
                return Err(format!("layer {name} of line type \"{line_type}\", which the table has not got"));
            }
            read.layers.push(ReadLayer { name, frozen: flags & 1 != 0, locked: flags & 4 != 0, on: color > 0, color: color.abs(), line_type });
        }
        if read.layers.len() as i64 != said || read.layers.first().map(|layer| layer.name.as_str()) != Some("0") {
            return Err(format!("{said} layers said, {} there, or the first is not 0", read.layers.len()));
        }
        left.expect(0, "ENDTAB")?;
        left.expect(0, "ENDSEC")?;

        left.expect(0, "SECTION")?;
        left.expect(2, "ENTITIES")?;
        while !left.takes(0, "ENDSEC") {
            let kind = left.text(0)?;
            let mut shape = begun(&mut left, &kind, &read)?;
            match kind.as_str() {
                "LINE" => numbers(&mut left, &[10, 20, 30, 11, 21, 31], &mut shape)?,
                "CIRCLE" | "ARC" => {
                    let codes: &[u16] = if kind == "ARC" { &[10, 20, 30, 40, 50, 51] } else { &[10, 20, 30, 40] };
                    numbers(&mut left, codes, &mut shape)?;
                    let of = |code: u16| shape.numbers.iter().find(|(known, _)| *known == code).map(|(_, bits)| f64::from_bits(*bits));
                    if of(40).is_none_or(|radius| radius <= 0.0) {
                        return Err(format!("{kind} of radius {:?}", of(40)));
                    }
                    if kind == "ARC" && [of(50), of(51)].iter().any(|angle| angle.is_none_or(|a| !(0.0..360.0).contains(&a) || a.is_sign_negative())) {
                        return Err(format!("ARC from {:?} to {:?}", of(50), of(51)));
                    }
                }
                "POLYLINE" => {
                    // Its corners follow, it lies at no height, and it is
                    // open or closed and nothing else.
                    left.expect(66, "1")?;
                    numbers(&mut left, &[10, 20, 30], &mut shape)?;
                    if shape.numbers.iter().any(|(_, bits)| *bits != 0) {
                        return Err("POLYLINE with a point that is not 0,0".to_string());
                    }
                    shape.numbers.clear();
                    shape.closed = match left.whole(70)? {
                        0 => false,
                        1 => true,
                        other => return Err(format!("POLYLINE with flags {other}")),
                    };
                    while left.takes(0, "VERTEX") {
                        left.expect(8, &shape.layer)?;
                        let mut corner = Shape::default();
                        numbers(&mut left, &[10, 20, 30], &mut corner)?;
                        let bulge = match left.peek() {
                            Some((42, _)) => left.real(42)?,
                            _ => 0.0,
                        };
                        shape.corners.push([corner.numbers[0].1, corner.numbers[1].1, bulge.to_bits()]);
                    }
                    if shape.corners.len() < 2 {
                        return Err(format!("POLYLINE of {} corners", shape.corners.len()));
                    }
                    left.expect(0, "SEQEND")?;
                    left.expect(8, &shape.layer)?;
                }
                "TEXT" => {
                    // Where it begins, how high it is, what it says and
                    // which way it reads. If it is not justified left, how
                    // it is and the point it is justified about; if it
                    // is, neither.
                    numbers(&mut left, &[10, 20, 30, 40], &mut shape)?;
                    shape.says = read_text(&left.text(1)?)?;
                    numbers(&mut left, &[50], &mut shape)?;
                    let of = |code: u16| shape.numbers.iter().find(|(known, _)| *known == code).map(|(_, bits)| f64::from_bits(*bits));
                    if of(40).is_none_or(|height| height <= 0.0) || of(50).is_none_or(|a| !(0.0..360.0).contains(&a) || a.is_sign_negative()) {
                        return Err(format!("TEXT {} high at {} degrees", of(40).unwrap_or(0.0), of(50).unwrap_or(0.0)));
                    }
                    if let Some((72, _)) = left.peek() {
                        shape.justified = left.whole(72)?;
                        if !(1..=2).contains(&shape.justified) {
                            return Err(format!("TEXT justified {}", shape.justified));
                        }
                        numbers(&mut left, &[11, 21, 31], &mut shape)?;
                    }
                }
                other => return Err(format!("{}: {other} is not written", left.here())),
            }
            // Nothing after what the object has to have.
            if !matches!(left.peek(), Some((0, _))) {
                return Err(format!("{}: left over after a {kind}", left.here()));
            }
            read.shapes.push(shape);
        }
        left.expect(0, "EOF")?;
        if left.peek().is_some() {
            return Err(format!("{}: after EOF", left.here()));
        }
        Ok(read)
    }

    /// What the names of minicad's colours are in a DXF, set down here a
    /// second time.
    fn named_number(rgb: u32) -> Option<i64> {
        let known = [(0xf0f0f0, 7), (0xff5050, 1), (0xffe04a, 2), (0x4cd964, 3), (0x40e0e0, 4), (0x5a8cff, 5), (0xe070e0, 6), (0xf07820, 30), (0x8c96a0, 8)];
        known.iter().find(|(named, _)| *named == rgb).map(|(_, index)| *index)
    }

    fn type_in_file(kind: LineType) -> &'static str {
        match kind {
            LineType::Continuous => "CONTINUOUS",
            LineType::Hidden => "HIDDEN",
            LineType::Center => "CENTER",
        }
    }

    /// Checks the DXF of `d` by the rules and against `d` itself: every
    /// layer as it is, every shape in order with its layer, what it has of
    /// its own and every number to the last bit, and the rest counted as
    /// left out. Gives the file.
    fn checked(d: &Drawing, what: &str) -> String {
        let (text, report) = d.dxf_text();
        let read = match check(&text) {
            Ok(read) => read,
            Err(why) => panic!("{what}: {why}\n{text}"),
        };
        assert_eq!(read.ltscale.to_bits(), d.ltscale.to_bits(), "{what}");
        let types: Vec<(String, Vec<f64>)> = vec![
            ("CONTINUOUS".to_string(), vec![]),
            ("HIDDEN".to_string(), vec![6.0, -3.0]),
            ("CENTER".to_string(), vec![15.0, -3.0, 3.0, -3.0]),
        ];
        assert_eq!(read.types, types, "{what}");

        let color = |rgb: u32, found: i64| match named_number(rgb) {
            Some(index) => assert_eq!(found, index, "{what}: {rgb:06x}"),
            None => assert!((1..=255).contains(&found), "{what}: {rgb:06x} as {found}"),
        };
        assert_eq!(read.layers.len(), d.layers.len(), "{what}");
        for (found, layer) in read.layers.iter().zip(&d.layers) {
            assert_eq!((&found.name, found.on, found.frozen, found.locked), (&layer.name, layer.on, layer.frozen, layer.locked), "{what}");
            assert_eq!(found.line_type, type_in_file(layer.line_type), "{what}");
            color(layer.color, found.color);
        }

        let mut shapes = read.shapes.iter();
        let (mut left_out, mut written, mut notes) = (0, 0, 0);
        for (index, entity) in d.entities.iter().enumerate() {
            let bits = |values: &[(u16, f64)]| values.iter().map(|(code, v)| (*code, v.to_bits())).collect::<Vec<_>>();
            let own = d.own(index);
            let begun = |found: &Shape, kind: &str| {
                assert_eq!((found.kind.as_str(), &found.layer), (kind, &d.layer(index).name), "{what}: object {}", index + 1);
                assert_eq!(found.line_type.as_deref(), own.line_type.map(type_in_file), "{what}: object {}", index + 1);
                assert_eq!(found.color.is_some(), own.color.is_some(), "{what}: object {}", index + 1);
                if let (Some(rgb), Some(index)) = (own.color, found.color) {
                    color(rgb, index);
                }
            };
            if let Entity::Text { at, height, angle, justify, lines } = entity {
                // Each line is a text where it is drawn: its beginning is
                // the corner of the box the window draws it in, lifted
                // from below the baseline onto it, and the point it is
                // justified about is the point of the text, a line lower
                // for each line.
                let drawn = text::layout(*at, *height, *angle, *justify, lines);
                let (sin, cos) = crate::geom::sin_cos_deg(*angle);
                let below = height * crate::stroke::GRID_BELOW / crate::stroke::GRID_HIGH;
                for (nth, line) in lines.iter().enumerate() {
                    let found = shapes.next().unwrap_or_else(|| panic!("{what}: object {} is not in the file", index + 1));
                    begun(found, "TEXT");
                    assert_eq!(&found.says, line, "{what}: object {}", index + 1);
                    let value = |code: u16| found.numbers.iter().find(|(known, _)| *known == code).map(|(_, bits)| f64::from_bits(*bits));
                    let corner = drawn.boxes[nth][0];
                    let begins = Point::new(corner.x - sin * below, corner.y + cos * below);
                    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * (1.0 + b.abs() + height.abs() * line.len() as f64);
                    assert!(near(value(10).unwrap(), begins.x) && near(value(20).unwrap(), begins.y), "{what}: object {} begins at {:?},{:?}, drawn from {begins:?}", index + 1, value(10), value(20));
                    assert_eq!((value(40).map(f64::to_bits), value(50).map(f64::to_bits)), (Some(height.to_bits()), Some(angle.to_bits())), "{what}: object {}", index + 1);
                    let about = Point::new(at.x + sin * nth as f64 * 1.6 * height, at.y - cos * nth as f64 * 1.6 * height);
                    match justify {
                        Justify::Left => {
                            assert_eq!((found.justified, value(11), found.numbers.len()), (0, None, 4), "{what}: object {}", index + 1);
                            assert!(near(value(10).unwrap(), about.x) && near(value(20).unwrap(), about.y), "{what}: object {}", index + 1);
                            if nth == 0 {
                                assert_eq!((value(10).map(f64::to_bits), value(20).map(f64::to_bits)), (Some(at.x.to_bits()), Some(at.y.to_bits())), "{what}: object {}", index + 1);
                            }
                        }
                        Justify::Centre | Justify::Right => {
                            assert_eq!(found.justified, if *justify == Justify::Centre { 1 } else { 2 }, "{what}: object {}", index + 1);
                            assert!(near(value(11).unwrap(), about.x) && near(value(21).unwrap(), about.y), "{what}: object {}", index + 1);
                            if nth == 0 {
                                assert_eq!((value(11).map(f64::to_bits), value(21).map(f64::to_bits)), (Some(at.x.to_bits()), Some(at.y.to_bits())), "{what}: object {}", index + 1);
                            }
                            // It begins as far before that point as the
                            // window draws it: the whole of its width, or
                            // half of it.
                            let wide = crate::stroke::width(line, *height) * if *justify == Justify::Centre { 0.5 } else { 1.0 };
                            let along = (about.x - value(10).unwrap()) * cos + (about.y - value(20).unwrap()) * sin;
                            assert!(near(along, wide), "{what}: object {}: {along} before its point, {wide} drawn", index + 1);
                        }
                    }
                }
                written += 1;
                notes += usize::from(lines.len() > 1);
                continue;
            }
            let (kind, numbers, closed, corners) = match entity {
                Entity::Line { a, b } => ("LINE", bits(&[(10, a.x), (20, a.y), (11, b.x), (21, b.y)]), false, vec![]),
                Entity::Circle { center, radius } => ("CIRCLE", bits(&[(10, center.x), (20, center.y), (40, *radius)]), false, vec![]),
                Entity::Arc { center, radius, start, end, .. } => {
                    // The angles are the drawing's own wherever those are
                    // from 0 up to 360, as every arc drawn has them.
                    let within = |a: f64| if (0.0..360.0).contains(&a) && !a.is_sign_negative() { a } else { a.rem_euclid(360.0) % 360.0 + 0.0 };
                    ("ARC", bits(&[(10, center.x), (20, center.y), (40, *radius), (50, within(*start)), (51, within(*end))]), false, vec![])
                }
                Entity::Polyline { verts, closed } => {
                    ("POLYLINE", vec![], *closed, verts.iter().map(|v| [v.p.x.to_bits(), v.p.y.to_bits(), (v.bulge + 0.0).to_bits()]).collect())
                }
                _ => {
                    left_out += 1;
                    continue;
                }
            };
            let found = shapes.next().unwrap_or_else(|| panic!("{what}: object {} is not in the file", index + 1));
            begun(found, kind);
            assert_eq!((&found.numbers, found.closed, &found.corners), (&numbers, closed, &corners), "{what}: object {}", index + 1);
            written += 1;
        }
        assert!(shapes.next().is_none(), "{what}: more in the file than in the drawing");
        assert_eq!((report.written, report.notes), (written, notes), "{what}");
        assert_eq!(report.left_out.iter().map(|(_, many)| many).sum::<usize>(), left_out, "{what}");
        assert_eq!(report.written + left_out, d.entities.len(), "{what}");
        text
    }

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn random(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    /// Any number a drawing can hold: any bits at all that are a number,
    /// or one of the ones that are written in a way of their own.
    fn any_number(seed: &mut u64) -> f64 {
        const ODD: [f64; 14] = [0.0, -0.0, 1.0, -1.0, 0.1, 1e-5, 9.999999999999999e-6, 1e16, 9999999999999998.0, f64::MAX, f64::MIN_POSITIVE, 5e-324, 123456.789, -1e300];
        match random(seed) % 4 {
            0 => ODD[(random(seed) % ODD.len() as u64) as usize],
            1 => (random(seed) % 2_000_001) as f64 / 1000.0 - 1000.0,
            _ => loop {
                let v = f64::from_bits(random(seed));
                if v.is_finite() {
                    break v;
                }
            },
        }
    }

    #[test]
    fn a_number_is_written_in_full_with_a_point_and_reads_back_to_the_last_bit() {
        let cases = [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (10.0, "10.0"),
            (-20.0, "-20.0"),
            (0.5, "0.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (-0.41421356237309503, "-0.41421356237309503"),
            (1e-5, "0.00001"),
            (9.999999999999999e-6, "9.999999999999999E-6"),
            (1e-7, "1.0E-7"),
            (9999999999999998.0, "9999999999999998.0"),
            (1e16, "1.0E+16"),
            (-2.5e300, "-2.5E+300"),
            (5e-324, "5.0E-324"),
            (f64::MAX, "1.7976931348623157E+308"),
        ];
        for (v, text) in cases {
            assert_eq!(real(v), text);
        }
        let mut seed = 0x9e3779b97f4a7c15;
        for _ in 0..200_000 {
            let v = any_number(&mut seed);
            let text = real(v);
            let back = read_real(&text).unwrap_or_else(|why| panic!("{v:?}: {why}"));
            assert_eq!(back.to_bits(), v.to_bits(), "{v:?} as {text}");
            assert!(text.len() <= 26, "{text}");
        }
    }

    /// The colours the numbers stand for, at the places where there is no
    /// doubt what they are: the seven that have names in every program,
    /// the full hues every 15 degrees, and one row of the strengths and
    /// the half-white ones as LibreCAD's table has them.
    #[test]
    fn a_colour_number_stands_for_the_colour_the_programs_draw() {
        let known = [
            (1, 0xff0000),
            (2, 0xffff00),
            (3, 0x00ff00),
            (4, 0x00ffff),
            (5, 0x0000ff),
            (6, 0xff00ff),
            (7, 0xffffff),
            (10, 0xff0000),
            (20, 0xff3f00),
            (30, 0xff7f00),
            (40, 0xffbf00),
            (50, 0xffff00),
            (70, 0x7fff00),
            (90, 0x00ff00),
            (110, 0x00ff7f),
            (130, 0x00ffff),
            (150, 0x007fff),
            (170, 0x0000ff),
            (190, 0x7f00ff),
            (210, 0xff00ff),
            (230, 0xff007f),
            (240, 0xff003f),
            (11, 0xff7f7f),
            (12, 0xcc0000),
            (13, 0xcc6666),
            (14, 0x990000),
            (15, 0x994c4c),
            (16, 0x7f0000),
            (17, 0x7f3f3f),
            (18, 0x4c0000),
            (19, 0x4c2626),
            (21, 0xff9f7f),
            (248, 0x4c0013),
            (249, 0x4c262f),
            (255, 0xffffff),
        ];
        for (index, rgb) in known {
            assert_eq!(palette(index), rgb, "{index}: {:06x}", palette(index));
        }
    }

    #[test]
    fn a_colour_is_written_as_its_namesake_or_as_the_nearest_number() {
        // Each colour that has a name in minicad is the colour of that
        // name in a DXF.
        for &(name, rgb) in layer::COLORS {
            let (index, exact) = color_number(rgb);
            assert_eq!((index as i64, exact), (named_number(rgb).unwrap(), true), "{name}");
        }
        assert_eq!(layer::COLORS.len(), NAMED.len());
        // A colour that is one of the 255 is that one, and of two numbers
        // for one colour the lower: white is 7, not 255, and red 1, not 10.
        assert_eq!(color_number(0xffffff), (7, true));
        assert_eq!(color_number(0xff0000), (1, true));
        assert_eq!(color_number(0xff7f00), (30, true));
        assert_eq!(color_number(0xcc6666), (13, true));
        // Any other is the nearest: a light blue between two hues, a dark
        // red, a gray.
        assert_eq!(color_number(0x40a0ff), (161, false));
        assert_eq!(color_number(0x6f8fa8), (color_number(0x6f8fa8).0, false));
        assert_eq!(color_number(0x9a0101), (14, false));
        assert_eq!(color_number(0x6a6a6a), (252, false));
        // And it is the nearest: nothing in the table is nearer.
        let apart = |a: u32, b: u32| -> u32 { [16, 8, 0].iter().map(|s| ((a >> s) & 0xff).abs_diff((b >> s) & 0xff).pow(2)).sum() };
        let mut seed = 77;
        for _ in 0..2000 {
            let rgb = (random(&mut seed) & 0xffffff) as u32;
            if layer::COLORS.iter().any(|(_, named)| *named == rgb) {
                continue;
            }
            let (index, exact) = color_number(rgb);
            let found = apart(rgb, palette(index));
            assert!((1..=255u8).all(|other| apart(rgb, palette(other)) >= found), "{rgb:06x} as {index}");
            assert_eq!(exact, found == 0);
        }
    }

    #[test]
    fn a_line_of_text_is_written_so_that_a_program_reads_what_it_says() {
        let cases = [
            ("PLATE 4 THICK", "PLATE 4 THICK"),
            ("\u{d8}12 \u{b1}0.1 at 45\u{b0}", "%%c12 %%p0.1 at 45%%d"),
            // a percent sign is itself where nothing can be made of it
            ("100%", "100%"),
            ("50% of 3", "50% of 3"),
            ("%d", "%d"),
            // and the code for one where it would begin a code: beside
            // another, or before a sign
            ("%%", "%%%%%%"),
            ("%%u", "%%%%%%u"),
            ("5%%%", "5%%%%%%%%%"),
            ("%\u{d8}", "%%%%%c"),
            ("\u{b0}%", "%%d%"),
            ("\u{b0}%%", "%%d%%%%%%"),
            ("% %", "% %"),
            (" a ", " a "),
        ];
        for (kept, written) in cases {
            assert_eq!(text_value(kept), written, "{kept}");
            assert_eq!(read_text(written).unwrap(), kept);
        }
        // What is typed with the codes is written with them again.
        assert_eq!(text_value(&text::typed("%%C8 %%P0.1 45%%D 100%%%")), "%%c8 %%p0.1 45%%d 100%");
        let mut seed = 31;
        for _ in 0..20_000 {
            const LETTERS: [char; 8] = ['%', '%', '%', '\u{b0}', '\u{d8}', '\u{b1}', 'd', ' '];
            let kept: String = (0..1 + random(&mut seed) % 9).map(|_| LETTERS[(random(&mut seed) % 8) as usize]).collect();
            let written = text_value(&kept);
            assert!(written.is_ascii(), "{kept}");
            assert_eq!(read_text(&written).as_deref(), Ok(kept.as_str()), "{written}");
        }
    }

    /// A drawing of one of each, and its file as it was worked out by
    /// hand from the DXF reference: a pair to a line here, `code value`.
    #[test]
    fn the_dxf_of_a_small_drawing_pair_for_pair() {
        let mut d = Drawing::default();
        d.ltscale = 2.0;
        d.layers.push(Layer { color: 0xff5050, line_type: LineType::Center, frozen: true, locked: true, ..Layer::new("Axes") });
        d.layers.push(Layer { color: 0x40a0ff, line_type: LineType::Hidden, on: false, ..Layer::new("far.side") });
        d.entities.push(Entity::Line { a: p(0.0, 0.0), b: p(100.0, 50.5) });
        d.entities.push(Entity::Circle { center: p(-20.0, 30.0), radius: 12.5 });
        d.entities.push(Entity::Arc { center: p(150.0, 30.0), radius: 25.0, start: 270.0, end: 90.0, from: p(150.0, 5.0), to: p(150.0, 55.0) });
        // a note of two lines that reads upwards, so its second line is 1.6 heights to the right
        let lines = vec!["\u{d8}8 \u{b1}0.1 45\u{b0}".to_string(), "50%% %\u{d8}".to_string()];
        d.entities.push(Entity::Text { at: p(10.0, 20.0), height: 2.5, angle: 90.0, justify: Justify::Left, lines });
        let verts = vec![Vertex { p: p(30.0, 70.0), bulge: 0.0 }, Vertex { p: p(70.0, 70.0), bulge: 1.0 }, Vertex { p: p(70.0, 90.0), bulge: -0.5 }];
        d.entities.push(Entity::Polyline { verts, closed: true });
        // and a text centred on a point: it begins half its width before it
        d.entities.push(Entity::Text { at: p(100.0, 50.0), height: 4.0, angle: 0.0, justify: Justify::Centre, lines: vec!["AB".to_string()] });
        let begins = 100.0 - crate::stroke::width("AB", 4.0) / 2.0;
        assert!(begins < 100.0 && begins > 90.0 && begins.fract() != 0.0, "{begins}");
        d.in_step();
        d.put_on(1, 1);
        d.put_on(5, 1);
        d.put_on(2, 2);
        d.set_own(2, Own { color: Some(0x4cd964), line_type: Some(LineType::Continuous), ..Own::default() });
        d.set_own(4, Own { line_type: Some(LineType::Hidden), weight: Lineweight::of(0.5), scale: Some(3.0), ..Own::default() });

        let expected = "\
0 SECTION|2 HEADER|9 $ACADVER|1 AC1009|9 $LTSCALE|40 2.0|0 ENDSEC
0 SECTION|2 TABLES
0 TABLE|2 LTYPE|70 3
0 LTYPE|2 CONTINUOUS|70 0|3 Solid line|72 65|73 0|40 0.0
0 LTYPE|2 HIDDEN|70 0|3 Hidden __ __ __ __ __ __ __ __ __ __ __ __|72 65|73 2|40 9.0|49 6.0|49 -3.0
0 LTYPE|2 CENTER|70 0|3 Center ____ _ ____ _ ____ _ ____ _ ____ _|72 65|73 4|40 24.0|49 15.0|49 -3.0|49 3.0|49 -3.0
0 ENDTAB
0 TABLE|2 LAYER|70 3
0 LAYER|2 0|70 0|62 7|6 CONTINUOUS
0 LAYER|2 Axes|70 5|62 1|6 CENTER
0 LAYER|2 far.side|70 0|62 -161|6 HIDDEN
0 ENDTAB
0 ENDSEC
0 SECTION|2 ENTITIES
0 LINE|8 0|10 0.0|20 0.0|30 0.0|11 100.0|21 50.5|31 0.0
0 CIRCLE|8 Axes|10 -20.0|20 30.0|30 0.0|40 12.5
0 ARC|8 far.side|6 CONTINUOUS|62 3|10 150.0|20 30.0|30 0.0|40 25.0|50 270.0|51 90.0
0 TEXT|8 0|10 10.0|20 20.0|30 0.0|40 2.5|1 %%c8 %%p0.1 45%%d|50 90.0
0 TEXT|8 0|10 14.0|20 20.0|30 0.0|40 2.5|1 50%%%%%% %%%%%c|50 90.0
0 POLYLINE|8 0|6 HIDDEN|66 1|10 0.0|20 0.0|30 0.0|70 1
0 VERTEX|8 0|10 30.0|20 70.0|30 0.0
0 VERTEX|8 0|10 70.0|20 70.0|30 0.0|42 1.0
0 VERTEX|8 0|10 70.0|20 90.0|30 0.0|42 -0.5
0 SEQEND|8 0
0 TEXT|8 Axes|10 BEGINS|20 50.0|30 0.0|40 4.0|1 AB|50 0.0|72 1|11 100.0|21 50.0|31 0.0
0 ENDSEC
0 EOF
";
        let expected = expected.replace("BEGINS", &format!("{begins:?}"));
        let expected: String = expected.split(['|', '\n']).filter(|pair| !pair.is_empty()).map(|pair| pair.replacen(' ', "\n", 1) + "\n").collect();
        let (text, report) = d.dxf_text();
        assert_eq!(text, expected);
        assert_eq!(report, Report { written: 6, left_out: vec![], nearest: 1, weights: true, scales: 1, notes: 1, blocks: 0 });
        assert_eq!(checked(&d, "small"), text);
    }

    /// The reading above is no use if it lets anything through. Each of
    /// these is the chart with one thing wrong that a program could
    /// refuse a file for, and each is found.
    #[test]
    fn the_second_reading_finds_a_file_that_breaks_a_rule() {
        let good = chart().0;
        assert!(check(&good).is_ok());
        let cases: &[(&str, &str, &str)] = &[
            ("no end of file", "0\nEOF\n", ""),
            ("a section not ended", "0\nENDSEC\n0\nSECTION\n2\nENTITIES\n", "0\nSECTION\n2\nENTITIES\n"),
            ("a polyline not ended", "0\nSEQEND\n8\nPLATE\n", ""),
            ("a corner on another layer", "0\nVERTEX\n8\nPLATE\n10\n30.0\n", "0\nVERTEX\n8\n0\n10\n30.0\n"),
            ("a layer the table has not got", "0\nCIRCLE\n8\nHoles.2\n", "0\nCIRCLE\n8\nHOLES\n"),
            ("a line type the table has not got", "6\nHIDDEN\n10\n", "6\nDASHED\n10\n"),
            ("fewer layers than are said", "2\nLAYER\n70\n9\n", "2\nLAYER\n70\n10\n"),
            ("a layer twice but for its capitals", "2\nPLATE\n70\n0\n", "2\nHoles.2\n70\n0\n2\nHOLES.2\n70\n0\n"),
            ("the layers before the line types", "0\nTABLE\n2\nLTYPE\n", "0\nTABLE\n2\nLAYER\n"),
            ("a whole number where a real one goes", "40\n12.0\n", "40\n12\n"),
            ("a real number where a whole one goes", "70\n1\n0\nVERTEX", "70\n1.0\n0\nVERTEX"),
            ("a radius of nothing", "40\n8.0\n", "40\n0.0\n"),
            ("an angle of 360", "51\n180.0\n", "51\n360.0\n"),
            ("a point with no height", "20\n-20.0\n30\n0.0\n", "20\n-20.0\n"),
            ("a version that is not Release 12", "AC1009", "AC1015"),
            ("a group Release 12 has not got", "0\nLINE\n8\n0\n", "0\nLINE\n8\n0\n370\n25\n"),
            ("a line of its own without its pair", "0\nEOF\n", "0\nEOF\n0\n"),
            ("line ends of two characters", "\n", "\r\n"),
            ("dashes that do not add up", "40\n9.0\n", "40\n9.5\n"),
            ("a colour of 0", "62\n3\n", "62\n0\n"),
            ("a text justified with no point to be justified about", "72\n2\n11\n200.0\n21\n-40.0\n31\n0.0\n", "72\n2\n"),
            ("a text of no height", "40\n5.0\n1\nLEFT", "40\n0.0\n1\nLEFT"),
            ("a text with a code in it that was not meant", "1\nLEFT END", "1\n%%uLEFT END"),
            ("a text with a sign that is not ASCII", "1\n%%c12", "1\n\u{d8}12"),
            ("a text that says nothing", "1\nLEFT END AT 0,-40\n", "1\n\n"),
        ];
        for (what, from, to) in cases {
            assert!(good.contains(from), "{what}");
            let bad = if *what == "line ends of two characters" { good.replace(from, to) } else { good.replacen(from, to, 1) };
            assert!(check(&bad).is_err(), "{what} was let through");
        }
    }

    fn play(app: &mut App, script: &str) {
        for line in script.lines() {
            for event in crate::script::parse_line(line).unwrap() {
                app.handle(event);
            }
        }
    }

    /// The DXF of `examples/dxf.cmd`, and what was left out of it.
    fn chart() -> (String, Report) {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../../examples/dxf.cmd"));
        app.drawing.dxf_text()
    }

    /// `docs/dxf.dxf` is the file to try in other programs. It is what
    /// `examples/dxf.cmd` writes now, to the byte, so that what is tried
    /// there is what the program does.
    #[test]
    fn the_chart_in_docs_is_the_dxf_the_program_writes() {
        let (text, report) = chart();
        assert_eq!(report, Report { written: 30, left_out: vec![("dimension", 1)], nearest: 1, weights: true, scales: 1, notes: 2, blocks: 0 });
        let read = check(&text).unwrap();
        // One of each thing a DXF from minicad can hold is in it.
        let kinds: Vec<&str> = read.shapes.iter().map(|shape| shape.kind.as_str()).collect();
        for kind in ["LINE", "CIRCLE", "ARC", "POLYLINE", "TEXT"] {
            assert!(kinds.contains(&kind), "{kind}");
        }
        // Text justified each way, level, upright and at a slant, with
        // each of the signs and a percent sign, and two notes.
        let texts: Vec<&Shape> = read.shapes.iter().filter(|shape| shape.kind == "TEXT").collect();
        assert_eq!(texts.len(), 10);
        for justified in [0, 1, 2] {
            assert!(texts.iter().any(|text| text.justified == justified), "{justified}");
        }
        for angle in [0.0f64, 30.0, 90.0] {
            assert!(texts.iter().any(|text| text.numbers[3] == (50, angle.to_bits())), "{angle}");
        }
        assert!(texts.iter().any(|text| text.says == "\u{d8}12 \u{b1}0.1 45\u{b0} 100%"));
        assert!(text.contains("\n1\n%%c12 %%p0.1 45%%d 100%\n"));
        assert!(read.shapes.iter().any(|shape| shape.closed) && read.shapes.iter().any(|shape| shape.kind == "POLYLINE" && !shape.closed));
        let bulges: Vec<f64> = read.shapes.iter().flat_map(|shape| &shape.corners).map(|corner| f64::from_bits(corner[2])).collect();
        assert!(bulges.contains(&1.0) && bulges.iter().any(|bulge| *bulge < 0.0), "{bulges:?}");
        assert!(read.shapes.iter().any(|shape| shape.kind == "ARC" && shape.numbers[3].1 > shape.numbers[4].1), "an arc through 0 degrees");
        assert!(read.shapes.iter().any(|shape| shape.color.is_some()) && read.shapes.iter().any(|shape| shape.line_type.is_some()));
        let states: Vec<(bool, bool, bool)> = read.layers.iter().map(|layer| (layer.on, layer.frozen, layer.locked)).collect();
        for state in [(true, false, false), (false, false, false), (true, true, false), (true, false, true)] {
            assert!(states.contains(&state), "{state:?}");
        }
        assert!(read.layers.iter().any(|layer| layer.line_type == "HIDDEN") && read.layers.iter().any(|layer| layer.line_type == "CENTER"));
        assert!(read.ltscale != 1.0);
        let kept = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/dxf.dxf")).unwrap();
        assert!(text == kept, "docs/dxf.dxf is not what examples/dxf.cmd writes now: save it again (README.md, \"DXF\")");
    }

    /// Every script in `examples/`, with the drawing written as a DXF
    /// after every line and the file read by the rules and against the
    /// drawing.
    #[test]
    fn every_example_is_a_sound_dxf_after_every_line() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert!(names.len() >= 63, "{} scripts in {dir}", names.len());
        let (mut files, mut shapes, mut left_out) = (0, 0, std::collections::BTreeSet::new());
        let (mut texts, mut notes) = (0, 0);
        for name in names {
            let script = std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
            // The scripts it says it is played after, first.
            let before = script.lines().take_while(|line| line.starts_with('#')).find(|line| line.contains("--script"));
            let before: Vec<&str> = before.map(|line| line.split_whitespace().filter_map(|word| word.strip_prefix("examples/")).filter(|other| *other != name).collect()).unwrap_or_default();
            let mut app = App::new(1280, 800, 2);
            for other in before {
                play(&mut app, &std::fs::read_to_string(format!("{dir}/{other}")).unwrap());
            }
            let mut last = String::new();
            for (number, line) in script.lines().enumerate() {
                play(&mut app, line);
                let (text, report) = app.drawing.dxf_text();
                if text != last {
                    checked(&app.drawing, &format!("{name}:{}", number + 1));
                    files += 1;
                    shapes += report.written;
                    left_out.extend(report.left_out.iter().map(|(kind, _)| *kind));
                    texts += app.drawing.entities.iter().filter(|entity| entity.is_text()).count();
                    notes += report.notes;
                    last = text;
                }
            }
        }
        assert!(files >= 500 && shapes >= 4000, "{files} files, {shapes} shapes");
        assert_eq!(left_out.into_iter().collect::<Vec<_>>(), ["dimension", "hatch", "insert", "leader"]);
        assert!(texts >= 150 && notes >= 30, "{texts} texts, {notes} of them of several lines");
    }

    /// Drawings no script makes: any numbers at all for the coordinates,
    /// layers in any state and of any colour, properties of any kind.
    #[test]
    fn a_drawing_of_any_numbers_at_all_is_a_sound_dxf() {
        let mut seed = 0x2545f4914f6cdd1d;
        let mut pick = |n: u64| random(&mut seed) % n;
        let mut seed = 0x0123456789abcdef;
        let mut kinds = [0; 5];
        for round in 0..400 {
            let mut d = Drawing::default();
            d.ltscale = [1.0, 0.5, 2.0, 1e-6, 1e6][pick(5) as usize];
            for nth in 0..pick(5) {
                let color = if pick(2) == 0 { layer::COLORS[pick(9) as usize].1 } else { (pick(0xffffff) as u32) | 0x555555 };
                let name = ["Walls", "a.b", "x-1_y", "UPPER", "0123456789abcdef"][nth as usize];
                let line_type = TYPES[pick(3) as usize].1;
                d.layers.push(Layer { color, line_type, on: pick(2) == 0, frozen: pick(3) == 0, locked: pick(3) == 0, ..Layer::new(name) });
            }
            let many = pick(12);
            for _ in 0..many {
                let mut n = || any_number(&mut seed);
                let kind = pick(5) as usize;
                kinds[kind] += 1;
                d.entities.push(match kind {
                    0 => Entity::Line { a: p(n(), n()), b: p(n(), n()) },
                    1 => Entity::Circle { center: p(n(), n()), radius: n().abs().max(f64::MIN_POSITIVE) },
                    2 => {
                        let (start, end) = (n().abs() % 360.0, [n(), -90.0, 360.0, 725.0, -1e-300][pick(5) as usize]);
                        Entity::Arc { center: p(n(), n()), radius: n().abs().max(5e-324), start, end, from: p(n(), n()), to: p(n(), n()) }
                    }
                    4 => {
                        // Any characters the font has, the signs and
                        // percent signs in any run among them, and spaces
                        // at the ends, which only a file can give a line.
                        const LETTERS: [char; 12] = ['A', 'g', '7', ' ', '%', '%', '\u{b0}', '\u{d8}', '\u{b1}', '"', '\\', 'd'];
                        let lines = (0..1 + pick(4)).map(|_| (0..1 + pick(12)).map(|_| LETTERS[pick(12) as usize]).collect::<String>() + "x").collect();
                        const PLACES: [f64; 7] = [0.0, -0.0, 12.5, -1000.0, 1e6, 0.1, 123456.789];
                        let at = p(PLACES[pick(7) as usize], PLACES[pick(7) as usize]);
                        let justify = [Justify::Left, Justify::Centre, Justify::Right][pick(3) as usize];
                        let angle = [0.0, 30.0, 90.0, 180.0, 359.999, 17.3][pick(6) as usize];
                        Entity::Text { at, height: [0.001, 2.5, 3.5, 1000.0][pick(4) as usize], angle, justify, lines }
                    }
                    _ => {
                        let verts = (0..2 + pick(5)).map(|_| Vertex { p: p(n(), n()), bulge: if pick(2) == 0 { 0.0 } else { n() } }).collect();
                        Entity::Polyline { verts, closed: pick(2) == 0 }
                    }
                });
            }
            d.in_step();
            for index in 0..d.entities.len() {
                d.put_on(index, pick(d.layers.len() as u64) as usize);
                let color = Some((pick(0xffffff) as u32) | 0x555555).filter(|_| pick(3) == 0);
                let line_type = Some(TYPES[pick(3) as usize].1).filter(|_| pick(3) == 0);
                let weight = Lineweight::all().nth(pick(21) as usize).filter(|_| pick(4) == 0);
                d.set_own(index, Own { color, line_type, weight, scale: Some(2.5).filter(|_| pick(4) == 0) });
            }
            let text = checked(&d, &format!("round {round}"));
            assert!(text.lines().all(|line| line.len() <= 60), "round {round}");
        }
        assert!(kinds.iter().all(|many| *many > 250), "{kinds:?}");
    }

    /// An empty drawing is a file too: a header, the line types, layer
    /// `0` and no objects.
    #[test]
    fn an_empty_drawing_is_a_sound_dxf() {
        let d = Drawing::default();
        let text = checked(&d, "empty");
        assert_eq!(text.lines().count(), 108);
        assert_eq!(d.dxf_text().1, Report::default());
    }

    #[test]
    fn a_dxf_is_written_to_the_disk_whole_or_not_at_all() {
        let dir = format!("{}/target/tmp/unit-dxf-disk", env!("CARGO_MANIFEST_DIR"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../../examples/dxf.cmd"));
        let path = format!("{dir}/chart.dxf");
        let (replaced, report) = save(&app.drawing, &path).unwrap();
        assert!(!replaced);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), chart().0);
        assert_eq!(report, chart().1);
        // again over it, and into a folder that is not there
        play(&mut app, "line 0,0 1,1");
        assert!(save(&app.drawing, &path).unwrap().0);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), app.drawing.dxf_text().0);
        assert!(save(&app.drawing, &format!("{dir}/none/chart.dxf")).is_err());
        let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["chart.dxf"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
