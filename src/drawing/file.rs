//! The drawing written out as text: minicad's own file format, versions 1
//! and 2. Version 2 is version 1 with blocks, and only a drawing that has
//! a block is written as it: one without is the version 1 file it always
//! was, which a minicad from before the blocks reads.
//!
//! A file is UTF-8 text, one thing to a line, each line a keyword and what
//! belongs to it, separated by single spaces:
//!
//! ```text
//! minicad drawing 2
//! ltscale 1
//! layer "0" color #f0f0f0 weight 0.25 type continuous on thawed unlocked
//! layer "CENTER" color #ffe04a weight 0.18 type center on thawed locked
//! current layer 1
//! dimstyle "Standard" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal
//! current dimstyle 0
//! next dimstyle 1
//! next object 3
//! followed 3
//! block "HOLE" 50,30
//!   part layer 1 color #ff5050 scale 0.5 circle 50,30 12.5
//! object 0 layer 0
//!   line 0,0 100,0
//! object 1 layer 1 color #ff5050 scale 0.5
//!   circle 50,30 12.5
//! object 2 layer 0
//!   dimension level 0,0 100,0 50,-12 style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal
//!   tie 0 0 end first
//!   tie 1 0 end second
//!   settled same
//! end 3
//! ```
//!
//! Everything the drawing holds is in it and nothing is worked out again
//! on the way: the number each object keeps, what each dimension, hatch
//! and leader is tied to, and the copy of each of those as it was last
//! brought up to date are written as they stand. A layer and a dimension
//! style are meant by their place in the file, counted from 0; an object
//! by its number. The blocks come before the objects, each with its name,
//! its base point and a line for each of its parts.
//!
//! A number is the shortest text that reads back as the very same value,
//! a negative zero included, so a coordinate comes back to the last bit. A
//! name or a line of text is between double quotes, with `\"` and `\\` for
//! those two characters and `\u{..}` for one that could end the line. The
//! last line counts the objects, so a file that was cut short shows it.
//!
//! `DESIGN.md` has every line with what follows its keyword.
//!
//! Reading is the same the other way round, and takes nothing on trust:
//! a file is read whole into a drawing of its own before anything is done
//! with it, and anything in it that is not as the format says, or that no
//! drawing could hold, ends the reading with the line and the reason.

use super::{Bound, Drawing, Entity, Grip, Hold, On, Tie, Vertex};
use crate::block::{self, Block, Part};
use crate::dimension::Measure;
use crate::dimstyle::{self, Form, Named, Style, Unit};
use crate::geom::Point;
use crate::hatch::Fill;
use crate::layer::{self, Layer};
use crate::leader::Spot;
use crate::linetype::{self, LineType, TYPES};
use crate::lineweight::Lineweight;
use crate::props::Own;
use crate::text::{self, Justify};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

/// What the name of a drawing file ends in.
pub const EXTENSION: &str = ".mcad";
/// What the first line of a file begins with; the version of the format
/// follows it.
const HEADER_START: &str = "minicad drawing ";
/// The latest version of the format, and the last this minicad reads.
const VERSION: u32 = 2;
/// The version `block` and `part` lines came with. A file says it is of
/// this version only when it has one, so that a minicad from before it
/// names the later format instead of a line it does not know.
const BLOCKS_FROM: u32 = 2;

/// A stored number as the shortest text that reads back as exactly the
/// same value, to the sign of a zero. Very large and very small ones are
/// written with an exponent, where the plain form would run to hundreds
/// of digits.
fn num(v: f64) -> String {
    let size = v.abs();
    if v.is_finite() && v != 0.0 && !(1e-5..1e16).contains(&size) { format!("{v:e}") } else { format!("{v}") }
}

fn point(p: Point) -> String {
    format!("{},{}", num(p.x), num(p.y))
}

/// A corner as `x,y`, and as `x,y,bulge` when the side that leaves it is
/// an arc (or its bulge is the negative zero, which `x,y` would lose).
fn vertex(v: &Vertex) -> String {
    let Vertex { p, bulge } = *v;
    if bulge.to_bits() == 0 { point(p) } else { format!("{},{}", point(p), num(bulge)) }
}

fn vertices(verts: &[Vertex]) -> String {
    verts.iter().map(vertex).collect::<Vec<_>>().join(" ")
}

/// A name or a line of text between double quotes, whatever is in it.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The settings of a dimension style, as a style and each dimension,
/// radius, angle and leader drawn in it has them.
fn style(style: &Style) -> String {
    let Style { id, arrow, height, gap, decimals, unit, form } = *style;
    let unit = match unit {
        Unit::Mm => "mm",
        Unit::Inch => "inch",
    };
    let form = match form {
        Form::Decimal => "decimal",
        Form::Fractional => "fractional",
    };
    format!("style {id} arrow {} text {} gap {} decimals {decimals} {unit} {form}", num(arrow), num(height), num(gap))
}

/// An entity on one line: its kind, then what it is made of in the order
/// `Entity` has it.
fn entity(entity: &Entity) -> String {
    match entity {
        Entity::Line { a, b } => format!("line {} {}", point(*a), point(*b)),
        Entity::Circle { center, radius } => format!("circle {} {}", point(*center), num(*radius)),
        Entity::Arc { center, radius, start, end, from, to } => {
            format!("arc {} {} {} {} {} {}", point(*center), num(*radius), num(*start), num(*end), point(*from), point(*to))
        }
        Entity::Polyline { verts, closed } => {
            let mut line = format!("polyline {}", if *closed { "closed" } else { "open" });
            for v in verts {
                line.push(' ');
                line += &vertex(v);
            }
            line
        }
        Entity::Dimension { a, b, at, kind, style: settings } => {
            format!("dimension {} {} {} {} {}", kind.name(), point(*a), point(*b), point(*at), style(settings))
        }
        Entity::Radial { center, radius, at, across, sweep, style: settings } => {
            let what = if *across { "diameter" } else { "radius" };
            let sweep = match sweep {
                Some((start, end)) => format!("sweep {} {}", num(*start), num(*end)),
                None => "whole".to_string(),
            };
            format!("radial {what} {} {} {} {sweep} {}", point(*center), num(*radius), point(*at), style(settings))
        }
        Entity::Angular { legs, back, at, style: settings } => {
            let way = |back: bool| if back { "back" } else { "ahead" };
            let [[a, b], [c, d]] = *legs;
            format!(
                "angular {} {} {} {} {} {} {} {}",
                point(a),
                point(b),
                point(c),
                point(d),
                way(back[0]),
                way(back[1]),
                point(*at),
                style(settings)
            )
        }
        Entity::Text { at, height, angle, justify, lines } => {
            let mut line = format!("text {} {} {} {}", justify.name(), point(*at), num(*height), num(*angle));
            for written in lines {
                line.push(' ');
                line += &quoted(written);
            }
            line
        }
        Entity::Hatch { loops, fill, origin } => {
            let mut line = match fill {
                Fill::Solid => "hatch solid".to_string(),
                Fill::Lines { angle, spacing } => format!("hatch lines {} {}", num(*angle), num(*spacing)),
            };
            line.push(' ');
            line += &point(*origin);
            for outline in loops {
                line += " loop";
                if !outline.is_empty() {
                    line.push(' ');
                    line += &vertices(outline);
                }
            }
            line
        }
        Entity::Leader { points, text, style: settings } => {
            let mut line = "leader".to_string();
            for p in points {
                line.push(' ');
                line += &point(*p);
            }
            format!("{line} {} {}", style(settings), quoted(text))
        }
        // The block by its name: it is written before the objects. One
        // that is turned says by how much; one that is not, nothing more.
        Entity::Insert { block, at, angle } => {
            let turned = if *angle == 0.0 { String::new() } else { format!(" turned {}", num(*angle)) };
            format!("insert {} {}{turned}", quoted(&block.name), point(*at))
        }
    }
}

/// The point of an object that a dimension is on.
fn on(on: On) -> String {
    match on {
        On::End { far: false } => "end first".to_string(),
        On::End { far: true } => "end second".to_string(),
        On::Corner { nth, of } => format!("corner {nth} of {of}"),
        On::Centre => "centre".to_string(),
        On::Round => "round".to_string(),
        On::Side { nth, of } => format!("side {nth} of {of}"),
    }
}

fn way(forward: bool) -> &'static str {
    if forward { "forward" } else { "backward" }
}

/// What an object or a part of a block has of its own, each with a space
/// before it; nothing for what it takes from its layer.
fn own(own: Own) -> String {
    let Own { color, weight, line_type, scale } = own;
    let mut out = String::new();
    if let Some(color) = color {
        out += &format!(" color #{color:06x}");
    }
    if let Some(weight) = weight {
        out += &format!(" weight {}", weight.word());
    }
    if let Some(line_type) = line_type {
        out += &format!(" type {}", line_type.name());
    }
    if let Some(scale) = scale {
        out += &format!(" scale {}", num(scale));
    }
    out
}

/// The lines that follow the entity of an object: what it is tied to and
/// how it stood when it was last brought up to date, if it keeps either.
fn hold(hold: &Hold, now: &Entity, out: &mut String) {
    let Hold { ties, settled, bound, grip } = hold;
    for (which, tie) in ties.iter().enumerate() {
        if let Some(Tie { id, on: place }) = tie {
            *out += &format!("  tie {which} {id} {}\n", on(*place));
        }
    }
    match settled {
        // The same text is the same entity to the bit: a zero and a
        // negative zero are equal, and are not written alike.
        Some(was) if entity(was) == entity(now) => *out += "  settled same\n",
        Some(was) => *out += &format!("  settled {}\n", entity(was)),
        None => {}
    }
    if let Some(Bound { pieces, outside, objects, seed, open }) = bound {
        *out += &format!("  bound {} {}\n", point(*seed), if *open { "open" } else { "shut" });
        for (id, side, forward) in pieces {
            *out += &format!("  piece {id} {side} {}\n", way(*forward));
        }
        for (id, forward) in outside {
            *out += &format!("  outside {id} {}\n", way(*forward));
        }
        for (id, was) in objects {
            *out += &format!("  was {id} {}\n", entity(was));
        }
    }
    if let Some(Grip { id, spot: Spot { side, part }, was }) = grip {
        *out += &format!("  grip {id} {side} {} {}\n", num(*part), entity(was));
    }
}

impl Drawing {
    /// The whole drawing as the text of a file, from which it can be made
    /// again as it is, to the last bit of every number: the objects in
    /// the order drawn, each with its number, its layer, what it has of
    /// its own and what it is tied to; the layers and the dimension
    /// styles with which of each is current; the blocks; and the line
    /// type scale.
    ///
    /// What is not in it is not the drawing's: the view, the selection and
    /// the drafting aids are the window's, and what was to be said of
    /// hatches and leaders the last time they were brought up to date is
    /// said or dropped, not kept.
    pub fn file_text(&self) -> String {
        let Drawing {
            entities,
            layers,
            current,
            places: _,
            owns: _,
            ids,
            next_id,
            holds,
            followed,
            ltscale,
            dim_styles,
            dim_current,
            next_style,
            hatch_notes: _,
            leader_notes: _,
            blocks,
        } = self;
        // An entity pushed straight onto `entities` has no number yet: it
        // is written with the one it gets the moment anything is asked of
        // the drawing, the next in turn.
        let numbered = ids.len().min(entities.len());
        let id = |place: usize| if place < numbered { ids[place] } else { next_id + (place - numbered) as u64 };
        let version = if blocks.is_empty() { 1 } else { BLOCKS_FROM };
        let mut out = format!("{HEADER_START}{version}\nltscale {}\n", num(*ltscale));
        for layer in layers {
            let Layer { name, color, weight, line_type, on, frozen, locked } = layer;
            out += &format!(
                "layer {} color #{color:06x} weight {} type {} {} {} {}\n",
                quoted(name),
                weight.word(),
                line_type.name(),
                if *on { "on" } else { "off" },
                if *frozen { "frozen" } else { "thawed" },
                if *locked { "locked" } else { "unlocked" },
            );
        }
        out += &format!("current layer {current}\n");
        for Named { name, style: settings } in dim_styles {
            out += &format!("dimstyle {} {}\n", quoted(name), style(settings));
        }
        out += &format!("current dimstyle {dim_current}\nnext dimstyle {next_style}\n");
        out += &format!("next object {}\nfollowed {followed}\n", id(entities.len()));
        for block in blocks {
            let Block { name, base, parts } = &**block;
            out += &format!("block {} {}\n", quoted(name), point(*base));
            for Part { entity: shape, layer, own: has } in parts {
                out += &format!("  part layer {layer}{} {}\n", own(*has), entity(shape));
            }
        }
        let free = Hold::default();
        for (place, shape) in entities.iter().enumerate() {
            out += &format!("object {} layer {}{}", id(place), self.layer_of(place), own(self.own(place)));
            out += &format!("\n  {}\n", entity(shape));
            hold(holds.get(place).unwrap_or(&free), shape, &mut out);
        }
        out += &format!("end {}\n", entities.len());
        out
    }
}


/// Why a file cannot be read: the line it went wrong at, counted from 1,
/// and what is wrong with it, as a sentence.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub line: usize,
    pub why: String,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.why)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Quoted(String),
}

impl Token {
    /// As it is named in a complaint.
    fn shown(&self) -> String {
        match self {
            Token::Word(word) => format!("\"{word}\""),
            Token::Quoted(text) => format!("the text {}", quoted(text)),
        }
    }
}

/// The words and the quoted texts of one line of a file.
fn tokens(line: &str) -> Result<VecDeque<Token>, String> {
    let mut out = VecDeque::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c == ' ' {
            chars.next();
        } else if c == '"' {
            chars.next();
            let mut text = String::new();
            loop {
                match chars.next() {
                    None => return Err("a text begins with a quote and has none to end it.".to_string()),
                    Some('"') => break,
                    Some('\\') => match chars.next() {
                        Some(c @ ('"' | '\\')) => text.push(c),
                        Some('u') => {
                            let code: String = chars.by_ref().take_while(|c| *c != '}').collect();
                            let named = code.strip_prefix('{').and_then(|hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32);
                            text.push(named.ok_or_else(|| format!("\"\\u{code}}}\" in a text names no character; one is written \\u{{a}}."))?);
                        }
                        Some(c) => return Err(format!("\"\\{c}\" in a text means nothing: after a backslash comes a quote, a backslash or u{{..}}.")),
                        None => return Err("a text ends in a backslash.".to_string()),
                    },
                    Some(c) => text.push(c),
                }
            }
            if chars.peek().is_some_and(|c| *c != ' ') {
                return Err(format!("the text {} runs on into what follows it, with no space between.", quoted(&text)));
            }
            out.push_back(Token::Quoted(text));
        } else {
            let mut word = String::new();
            while let Some(c) = chars.next_if(|c| *c != ' ') {
                word.push(c);
            }
            out.push_back(Token::Word(word));
        }
    }
    Ok(out)
}

/// A number as a file has it: digits with a sign, a point and an exponent
/// if it needs them, and a value there is. `inf` and `NaN` are no numbers
/// of a drawing, nor is one too large to hold.
fn number(word: &str) -> Option<f64> {
    let plain = word.bytes().any(|b| b.is_ascii_digit()) && word.bytes().all(|b| b.is_ascii_digit() || b"-.e".contains(&b));
    word.parse::<f64>().ok().filter(|v| plain && v.is_finite())
}

/// The numbers of a word that has commas between them.
fn numbers(word: &str) -> Option<Vec<f64>> {
    word.split(',').map(number).collect()
}

/// The words an entity begins with.
const KINDS: [&str; 11] = ["line", "circle", "arc", "polyline", "dimension", "radial", "angular", "text", "hatch", "leader", "insert"];

/// What is left of a line, taken a word at a time from the front. Each
/// taking says what should have been there if it is not.
struct Rest {
    tokens: VecDeque<Token>,
    /// Whether what is read has to be what a drawing can hold, and not
    /// only what the format can say.
    sound: bool,
}

impl Rest {
    fn word(&mut self, what: &str) -> Result<String, String> {
        match self.tokens.pop_front() {
            Some(Token::Word(word)) => Ok(word),
            Some(other) => Err(format!("{} is where {what} should be.", other.shown())),
            None => Err(format!("the line ends where {what} should be.")),
        }
    }

    fn quoted(&mut self, what: &str) -> Result<String, String> {
        match self.tokens.pop_front() {
            Some(Token::Quoted(text)) => Ok(text),
            Some(other) => Err(format!("{} is where {what}, between quotes, should be.", other.shown())),
            None => Err(format!("the line ends where {what}, between quotes, should be.")),
        }
    }

    fn next_is(&self, word: &str) -> bool {
        matches!(self.tokens.front(), Some(Token::Word(next)) if next == word)
    }

    fn expect(&mut self, word: &str) -> Result<(), String> {
        let found = self.word(&format!("\"{word}\""))?;
        if found == word { Ok(()) } else { Err(format!("\"{found}\" is where \"{word}\" should be.")) }
    }

    /// The word, which is one of these two; whether it is the first.
    fn either(&mut self, yes: &str, no: &str) -> Result<bool, String> {
        let found = self.word(&format!("\"{yes}\" or \"{no}\""))?;
        if found == yes || found == no { Ok(found == yes) } else { Err(format!("\"{found}\" is where \"{yes}\" or \"{no}\" should be.")) }
    }

    fn number(&mut self, what: &str) -> Result<f64, String> {
        let word = self.word(what)?;
        number(&word).ok_or_else(|| format!("\"{word}\" is where {what} should be, and is not a number."))
    }

    /// A whole number that is not negative.
    fn count<T: std::str::FromStr>(&mut self, what: &str) -> Result<T, String> {
        let word = self.word(what)?;
        let digits = !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
        word.parse().ok().filter(|_| digits).ok_or_else(|| format!("\"{word}\" is where {what} should be, and is not a whole number it could be."))
    }

    fn color(&mut self) -> Result<u32, String> {
        let word = self.word("a colour")?;
        let color = word.strip_prefix('#').filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|hex| u32::from_str_radix(hex, 16).ok());
        match color {
            Some(color) if !self.sound || color <= 0xffffff => Ok(color),
            _ => Err(format!("\"{word}\" is where a colour should be, and is not one: a colour is written #rrggbb.")),
        }
    }

    fn weight(&mut self) -> Result<Lineweight, String> {
        let word = self.word("a lineweight")?;
        number(&word).and_then(Lineweight::of).ok_or_else(|| format!("\"{word}\" is where a lineweight should be, and is not one. {}", crate::lineweight::listed()))
    }

    fn line_type(&mut self) -> Result<LineType, String> {
        let word = self.word("a line type")?;
        let found = TYPES.iter().find(|(name, _)| *name == word);
        found.map(|(_, kind)| *kind).ok_or_else(|| format!("\"{word}\" is where a line type should be, and is not one: continuous, hidden or center."))
    }

    fn vertex(&mut self, what: &str) -> Result<Vertex, String> {
        let word = self.word(what)?;
        match numbers(&word).as_deref() {
            Some([x, y]) => Ok(Vertex { p: Point::new(*x, *y), bulge: 0.0 }),
            Some([x, y, bulge]) => Ok(Vertex { p: Point::new(*x, *y), bulge: *bulge }),
            _ => Err(format!("\"{word}\" is where {what} should be, and is not one: x,y, or x,y,bulge where the side that leaves it is an arc.")),
        }
    }

    fn point(&mut self, what: &str) -> Result<Point, String> {
        let word = self.word(what)?;
        match numbers(&word).as_deref() {
            Some([x, y]) => Ok(Point::new(*x, *y)),
            _ => Err(format!("\"{word}\" is where {what} should be, and is not a point: two numbers with a comma between them.")),
        }
    }

    /// The corners that follow, up to the end of the line or to `loop`.
    fn vertices(&mut self) -> Result<Vec<Vertex>, String> {
        let mut verts = Vec::new();
        while matches!(self.tokens.front(), Some(Token::Word(word)) if word != "loop") {
            verts.push(self.vertex("a corner")?);
        }
        Ok(verts)
    }

    fn style(&mut self) -> Result<Style, String> {
        self.expect("style")?;
        let id = self.count("the number of a dimension style")?;
        self.expect("arrow")?;
        let arrow = self.number("the size of the arrowheads")?;
        self.expect("text")?;
        let height = self.number("the height of the text")?;
        self.expect("gap")?;
        let gap = self.number("the gap")?;
        self.expect("decimals")?;
        let decimals: u8 = self.count("the number of decimals")?;
        let unit = if self.either("mm", "inch")? { Unit::Mm } else { Unit::Inch };
        let form = if self.either("decimal", "fractional")? { Form::Decimal } else { Form::Fractional };
        if self.sound {
            for (what, size, or_nothing) in [("arrow", arrow, false), ("text", height, false), ("gap", gap, true)] {
                if let Some(why) = dimstyle::size_fault(size, or_nothing) {
                    return Err(format!("{what} {} cannot be in a dimension style: {why}", num(size)));
                }
            }
            if decimals > dimstyle::DECIMALS_MAX {
                return Err(format!("decimals {decimals} cannot be in a dimension style: the most is {}.", dimstyle::DECIMALS_MAX));
            }
        }
        Ok(Style { id, arrow, height, gap, decimals, unit, form })
    }

    fn on(&mut self) -> Result<On, String> {
        let what = "what the point is on (end, corner, centre, round or side)";
        let kind = self.word(what)?;
        match kind.as_str() {
            "end" => Ok(On::End { far: self.either("second", "first")? }),
            "centre" => Ok(On::Centre),
            "round" => Ok(On::Round),
            "corner" | "side" => {
                let nth = self.count("the number of a corner")?;
                self.expect("of")?;
                let of = self.count("how many corners there are")?;
                Ok(if kind == "corner" { On::Corner { nth, of } } else { On::Side { nth, of } })
            }
            _ => Err(format!("\"{kind}\" is where {what} should be.")),
        }
    }

    /// The entity the rest of the line is, which begins with `kind`.
    fn entity(&mut self, kind: &str) -> Result<Entity, String> {
        let made = match kind {
            "line" => Entity::Line { a: self.point("the first end")?, b: self.point("the second end")? },
            "circle" => Entity::Circle { center: self.point("the centre")?, radius: self.number("the radius")? },
            "arc" => Entity::Arc {
                center: self.point("the centre")?,
                radius: self.number("the radius")?,
                start: self.number("the angle it starts at")?,
                end: self.number("the angle it ends at")?,
                from: self.point("the end it starts at")?,
                to: self.point("the end it ends at")?,
            },
            "polyline" => {
                let closed = self.either("closed", "open")?;
                Entity::Polyline { verts: self.vertices()?, closed }
            }
            "dimension" => {
                let what = "what the dimension measures (level, upright or aligned)";
                let kind = match self.word(what)?.as_str() {
                    "level" => Measure::Level,
                    "upright" => Measure::Upright,
                    "aligned" => Measure::Aligned,
                    other => return Err(format!("\"{other}\" is where {what} should be.")),
                };
                Entity::Dimension {
                    a: self.point("the first point")?,
                    b: self.point("the second point")?,
                    at: self.point("the point the dimension line goes through")?,
                    kind,
                    style: self.style()?,
                }
            }
            "radial" => {
                let across = self.either("diameter", "radius")?;
                let (center, radius, at) = (self.point("the centre")?, self.number("the radius")?, self.point("the place of the text")?);
                let sweep = if self.either("sweep", "whole")? {
                    Some((self.number("the angle the arc starts at")?, self.number("the angle the arc ends at")?))
                } else {
                    None
                };
                Entity::Radial { center, radius, at, across, sweep, style: self.style()? }
            }
            "angular" => {
                let first = [self.point("the first point of the first line")?, self.point("the second point of the first line")?];
                let second = [self.point("the first point of the second line")?, self.point("the second point of the second line")?];
                let back = [self.either("back", "ahead")?, self.either("back", "ahead")?];
                Entity::Angular { legs: [first, second], back, at: self.point("the point on the arc")?, style: self.style()? }
            }
            "text" => {
                let what = "how the text is justified (left, centre or right)";
                let justify = match self.word(what)?.as_str() {
                    "left" => Justify::Left,
                    "centre" => Justify::Centre,
                    "right" => Justify::Right,
                    other => return Err(format!("\"{other}\" is where {what} should be.")),
                };
                let (at, height, angle) = (self.point("the point of the text")?, self.number("the height")?, self.number("the angle")?);
                let mut lines = Vec::new();
                while !self.tokens.is_empty() {
                    lines.push(self.quoted("a line of the text")?);
                }
                Entity::Text { at, height, angle, justify, lines }
            }
            "hatch" => {
                let fill = if self.either("solid", "lines")? {
                    Fill::Solid
                } else {
                    Fill::Lines { angle: self.number("the angle of the lines")?, spacing: self.number("the spacing of the lines")? }
                };
                let origin = self.point("the point a line of the hatch goes through")?;
                let mut loops = Vec::new();
                while !self.tokens.is_empty() {
                    self.expect("loop")?;
                    loops.push(self.vertices()?);
                }
                Entity::Hatch { loops, fill, origin }
            }
            "leader" => {
                let mut points = Vec::new();
                while !self.next_is("style") {
                    points.push(self.point("a point of the leader or \"style\"")?);
                }
                Entity::Leader { points, style: self.style()?, text: self.quoted("the note")? }
            }
            // The reading of the objects takes an insert before it comes here.
            "insert" => return Err("an inserted block is an object of the drawing by itself: it is no part of a block, and nothing is kept beside another object as one.".to_string()),
            other => return Err(format!("\"{other}\" is no kind of object: the kinds are {}.", KINDS.join(", "))),
        };
        match flaw(&made).filter(|_| self.sound) {
            Some(why) => Err(why),
            None => Ok(made),
        }
    }

    /// What `whose` has of its own: any of `color`, `weight`, `type` and
    /// `scale`, each with its value. They run to the end of the line, or
    /// with `then_more` to the first word that is none of the four.
    fn own(&mut self, whose: &str, then_more: bool) -> Result<Own, String> {
        let what = "color, weight, type or scale";
        let mut own = Own::default();
        loop {
            match self.tokens.front() {
                None => return Ok(own),
                Some(Token::Word(word)) if then_more && !matches!(word.as_str(), "color" | "weight" | "type" | "scale") => return Ok(own),
                Some(Token::Quoted(_)) if then_more => return Ok(own),
                Some(_) => {}
            }
            let given = match self.word(what)?.as_str() {
                "color" => own.color.replace(self.color()?).is_some(),
                "weight" => own.weight.replace(self.weight()?).is_some(),
                "type" => own.line_type.replace(self.line_type()?).is_some(),
                "scale" => {
                    let scale = self.number("a line type scale")?;
                    if self.sound && !linetype::scale_allowed(scale) {
                        return Err(format!("{} cannot be the line type scale of an object: {}", num(scale), linetype::scale_rule(scale)));
                    }
                    own.scale.replace(scale).is_some()
                }
                other => return Err(format!("\"{other}\" is where {what} should be.")),
            };
            if given {
                return Err(format!("{whose} is given one of {what} twice."));
            }
        }
    }

    /// The entity the rest of the line is: its kind, then what it is made of.
    fn whole_entity(&mut self) -> Result<Entity, String> {
        let kind = self.word("the kind of an object")?;
        self.entity(&kind)
    }

    fn done(self) -> Result<(), String> {
        match self.tokens.front() {
            Some(over) => Err(format!("{} is left over at the end of the line.", over.shown())),
            None => Ok(()),
        }
    }
}

/// Why no drawing could hold `entity`, if none could: what every command
/// refuses to draw, and what would not be seen or could not be drawn.
fn flaw(entity: &Entity) -> Option<String> {
    let lines_flaw = |verts: &[Vertex], what: &str| (verts.len() < 2).then(|| format!("{what} has {} of its corners: it takes two at least.", verts.len()));
    match entity {
        Entity::Line { .. } | Entity::Dimension { .. } | Entity::Angular { .. } | Entity::Insert { .. } => None,
        Entity::Circle { radius, .. } | Entity::Arc { radius, .. } | Entity::Radial { radius, .. } => {
            (*radius <= 0.0).then(|| format!("a radius of {} is none: it has to be more than 0.", num(*radius)))
        }
        Entity::Polyline { verts, .. } => lines_flaw(verts, "the polyline"),
        Entity::Text { height, lines, .. } => text::height_fault(*height)
            .map(|why| format!("a height of {}: {why}", num(*height)))
            .or_else(|| lines.is_empty().then(|| "the text has no line: it has one at least, between quotes.".to_string()))
            .or_else(|| lines.iter().find_map(|line| text::fault(line).map(|why| format!("the line {}: {why}", quoted(line))))),
        Entity::Hatch { loops, fill, .. } => match fill {
            Fill::Lines { spacing, .. } if *spacing <= 0.0 => Some(format!("a spacing of {} is none: it has to be more than 0.", num(*spacing))),
            _ if loops.is_empty() => Some("the hatch has no outline: it has one at least, each after \"loop\".".to_string()),
            _ => loops.iter().find_map(|outline| lines_flaw(outline, "an outline of the hatch")),
        },
        Entity::Leader { points, text, .. } => {
            if (2..=3).contains(&points.len()) {
                text::fault(text).map(|why| format!("the note {}: {why}", quoted(text)))
            } else {
                Some(format!("the leader has {} points: it has two or three.", points.len()))
            }
        }
    }
}

/// What a file says before its first object.
#[derive(Default)]
struct Top {
    ltscale: Option<f64>,
    layers: Vec<Layer>,
    current: Option<usize>,
    dim_styles: Vec<Named>,
    dim_current: Option<usize>,
    next_style: Option<u32>,
    next_id: Option<u64>,
    followed: Option<u64>,
}

impl Top {
    /// Puts down what a line says there is one of, unless it has been said.
    fn once<T>(slot: &mut Option<T>, value: T, line: &str) -> Result<(), String> {
        match slot.replace(value) {
            None => Ok(()),
            Some(_) => Err(format!("the file has a \"{line}\" line already.")),
        }
    }

    /// Whether everything is said that has to be before the objects, and
    /// with `sound` whether a drawing could be so.
    fn whole(&self, sound: bool) -> Result<(), String> {
        let said = [
            ("ltscale", self.ltscale.is_some()),
            ("layer", !self.layers.is_empty()),
            ("current layer", self.current.is_some()),
            ("dimstyle", !self.dim_styles.is_empty()),
            ("current dimstyle", self.dim_current.is_some()),
            ("next dimstyle", self.next_style.is_some()),
            ("next object", self.next_id.is_some()),
            ("followed", self.followed.is_some()),
        ];
        if let Some((line, _)) = said.iter().find(|(_, said)| !said) {
            return Err(format!("the file has no \"{line}\" line, which comes before the objects."));
        }
        let (current, dim_current) = (self.current.unwrap_or(0), self.dim_current.unwrap_or(0));
        if current >= self.layers.len() {
            return Err(format!("the current layer is layer {current}, and the file has {}, counted from 0.", self.layers.len()));
        }
        if dim_current >= self.dim_styles.len() {
            return Err(format!("the current dimension style is style {dim_current}, and the file has {}, counted from 0.", self.dim_styles.len()));
        }
        if !sound {
            return Ok(());
        }
        let (ltscale, next_style) = (self.ltscale.unwrap_or(1.0), self.next_style.unwrap_or(0));
        if !linetype::scale_allowed(ltscale) {
            return Err(format!("{} cannot be the line type scale: {}", num(ltscale), linetype::scale_rule(ltscale)));
        }
        if self.layers[0].name != layer::FIRST {
            return Err(format!("the first layer is \"{}\": the first layer of a drawing is \"{}\".", self.layers[0].name, layer::FIRST));
        }
        if self.dim_styles[0].name != dimstyle::FIRST {
            return Err(format!("the first dimension style is \"{}\": the first of a drawing is \"{}\".", self.dim_styles[0].name, dimstyle::FIRST));
        }
        if let Some(named) = self.dim_styles.iter().find(|named| named.style.id >= next_style) {
            return Err(format!("the dimension style \"{}\" has the number {}, and the next style is to get {next_style}.", named.name, named.style.id));
        }
        if self.followed > self.next_id {
            return Err("\"followed\" is more than \"next object\": no object has a number that high.".to_string());
        }
        Ok(())
    }
}

/// The drawing the text of a file holds. With `sound` it also has to be
/// one a drawing can be: layers and styles named as they can be, every
/// object on a layer there is and numbered as no other, and nothing in it
/// that no command would have drawn. Without, anything the format can say
/// is taken, which is for the tests of the format itself.
fn read(text: &str, sound: bool) -> Result<Drawing, Fault> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut top = Top::default();
    let mut d = Drawing::of(Vec::new());
    let mut numbers = HashSet::new();
    let mut blocks: Vec<Block> = Vec::new();
    // Before the first block or object (the blocks come first), in the
    // objects, or past the last line.
    let (mut past_top, mut in_objects, mut ended) = (false, false, false);
    // An object line has been read and its entity has not.
    let mut bare = false;
    let mut last = 0;
    // The version the first line says the file is of.
    let mut version = 1;
    for (at, line) in text.lines().enumerate() {
        last = at + 1;
        let fault = |why: String| Fault { line: at + 1, why };
        if at == 0 {
            let said = line.strip_prefix(HEADER_START).map(str::trim_end);
            // Written as `file_text` writes it: `01` is no version.
            if let Some(known) = (1..=VERSION).find(|known| said == Some(known.to_string().as_str())) {
                version = known;
                continue;
            }
            return Err(fault(match said.map(str::trim) {
                Some(later) if later.parse::<u32>().is_ok_and(|later| later > VERSION) => {
                    format!("this is a drawing in format {later}, written by a later minicad; this one reads formats 1 and {VERSION}.")
                }
                _ => format!("the file does not begin with \"{HEADER_START}1\" or \"{HEADER_START}{VERSION}\": it is not a minicad drawing."),
            }));
        }
        let mut rest = Rest { tokens: tokens(line).map_err(fault)?, sound };
        let Some(first) = rest.tokens.pop_front() else { continue };
        let Token::Word(keyword) = first else { return Err(fault(format!("{} is where the line should begin with a word.", first.shown()))) };
        if ended {
            return Err(fault(format!("\"{keyword}\" comes after the last line of the drawing, \"end\".")));
        }
        let heading = matches!(keyword.as_str(), "ltscale" | "layer" | "current" | "dimstyle" | "next" | "followed");
        let of_block = matches!(keyword.as_str(), "block" | "part");
        if (of_block || keyword == "insert") && version < BLOCKS_FROM {
            return Err(fault(format!(
                "a \"{keyword}\" line belongs to format {BLOCKS_FROM}, and the first line says this file is format {version}."
            )));
        }
        if (heading || of_block) && in_objects {
            return Err(fault(format!("a \"{keyword}\" line comes before the objects, and this one is among them.")));
        }
        if heading && past_top {
            return Err(fault(format!("a \"{keyword}\" line comes before the blocks, and this one is among them.")));
        }
        let of_object = matches!(keyword.as_str(), "tie" | "settled" | "bound" | "piece" | "outside" | "was" | "grip");
        let object_begins = !in_objects && (of_object || matches!(keyword.as_str(), "object" | "end") || KINDS.contains(&keyword.as_str()));
        if !past_top && (of_block || object_begins) {
            // The first line that is not about the drawing as a whole.
            top.whole(sound).map_err(fault)?;
            past_top = true;
        }
        // A block is whole when the next one begins, or the objects do.
        if sound && (object_begins || keyword == "block") {
            if let Some(empty) = blocks.last().filter(|block| block.parts.is_empty()) {
                return Err(fault(format!("the block \"{}\" has no part: a block is made of one object at least, each on a \"part\" line after it.", empty.name)));
            }
        }
        in_objects |= object_begins;
        if bare && matches!(keyword.as_str(), "object" | "end" | "tie" | "settled" | "bound" | "piece" | "outside" | "was" | "grip") {
            return Err(fault(format!("\"{keyword}\" is where the object of the line before should be: a line, a circle or another.")));
        }
        if of_object && d.entities.is_empty() {
            return Err(fault(format!("a \"{keyword}\" line belongs to an object, and none comes before this one.")));
        }
        let place = d.entities.len().saturating_sub(1);
        let done = match keyword.as_str() {
            "ltscale" => rest.number("the line type scale").and_then(|scale| Top::once(&mut top.ltscale, scale, "ltscale")),
            "layer" => (|| {
                let name = rest.quoted("the name of the layer")?;
                rest.expect("color")?;
                let color = rest.color()?;
                rest.expect("weight")?;
                let weight = rest.weight()?;
                rest.expect("type")?;
                let line_type = rest.line_type()?;
                let (on, frozen, locked) = (rest.either("on", "off")?, rest.either("frozen", "thawed")?, rest.either("locked", "unlocked")?);
                if sound {
                    if let Some(why) = layer::name_fault(&name) {
                        return Err(why);
                    }
                    if top.layers.iter().any(|layer| layer.name.eq_ignore_ascii_case(&name)) {
                        return Err(format!("the file has a layer \"{name}\" already."));
                    }
                }
                top.layers.push(Layer { name, color, weight, line_type, on, frozen, locked });
                Ok(())
            })(),
            "dimstyle" => (|| {
                let named = Named { name: rest.quoted("the name of the dimension style")?, style: rest.style()? };
                if sound {
                    if let Some(why) = dimstyle::name_fault(&named.name) {
                        return Err(why);
                    }
                    if top.dim_styles.iter().any(|other| other.name.eq_ignore_ascii_case(&named.name)) {
                        return Err(format!("the file has a dimension style \"{}\" already.", named.name));
                    }
                    if top.dim_styles.iter().any(|other| other.style.id == named.style.id) {
                        return Err(format!("the file has a dimension style with the number {} already.", named.style.id));
                    }
                }
                top.dim_styles.push(named);
                Ok(())
            })(),
            "current" => (|| {
                if rest.either("layer", "dimstyle")? {
                    Top::once(&mut top.current, rest.count("the place of the current layer")?, "current layer")
                } else {
                    Top::once(&mut top.dim_current, rest.count("the place of the current dimension style")?, "current dimstyle")
                }
            })(),
            "next" => (|| {
                if rest.either("object", "dimstyle")? {
                    Top::once(&mut top.next_id, rest.count("the number the next object gets")?, "next object")
                } else {
                    Top::once(&mut top.next_style, rest.count("the number the next dimension style gets")?, "next dimstyle")
                }
            })(),
            "followed" => rest.count("the number of an object").and_then(|from| Top::once(&mut top.followed, from, "followed")),
            "block" => (|| {
                let (name, base) = (rest.quoted("the name of the block")?, rest.point("the base point")?);
                if sound {
                    if let Some(why) = block::name_fault(&name) {
                        return Err(why);
                    }
                    if blocks.iter().any(|other| other.name.eq_ignore_ascii_case(&name)) {
                        return Err(format!("the file has a block \"{name}\" already."));
                    }
                }
                blocks.push(Block { name, base, parts: Vec::new() });
                Ok(())
            })(),
            "part" => (|| {
                let Some(of) = blocks.last_mut() else { return Err("a \"part\" line belongs to a block, and none comes before this one.".to_string()) };
                rest.expect("layer")?;
                let layer: usize = rest.count("the place of its layer")?;
                if layer >= top.layers.len() {
                    return Err(format!("a part of the block \"{}\" is on layer {layer}, and the file has {}, counted from 0.", of.name, top.layers.len()));
                }
                let own = rest.own("a part", true)?;
                of.parts.push(Part { entity: rest.whole_entity()?, layer, own });
                Ok(())
            })(),
            "object" => (|| {
                let id: u64 = rest.count("the number of the object")?;
                rest.expect("layer")?;
                let on_layer: usize = rest.count("the place of its layer")?;
                if on_layer >= top.layers.len() {
                    return Err(format!("object {id} is on layer {on_layer}, and the file has {}, counted from 0.", top.layers.len()));
                }
                if sound && !numbers.insert(id) {
                    return Err(format!("the file has an object {id} already: no two have one number."));
                }
                if sound && top.next_id.is_some_and(|next| id >= next) {
                    return Err(format!("object {id} has a number the next object is still to get: \"next object\" is {}.", top.next_id.unwrap_or(0)));
                }
                let own = rest.own(&format!("object {id}"), false)?;
                d.ids.push(id);
                d.places.push(on_layer);
                d.owns.push(own);
                d.holds.push(Hold::default());
                bare = true;
                Ok(())
            })(),
            "tie" => (|| {
                let which: usize = rest.count("which point of the dimension, 0 to 3,")?;
                let tie = Tie { id: rest.count("the number of an object")?, on: rest.on()? };
                match d.holds[place].ties.get_mut(which) {
                    Some(slot @ None) => *slot = Some(tie),
                    Some(Some(_)) => return Err(format!("point {which} of this dimension is attached already, on a line before.")),
                    None => return Err(format!("a dimension has points 0 to 3 to attach, and no point {which}.")),
                }
                Ok(())
            })(),
            "settled" => (|| {
                let was = if rest.next_is("same") {
                    rest.expect("same")?;
                    d.entities[place].clone()
                } else {
                    rest.whole_entity()?
                };
                Top::once(&mut d.holds[place].settled, was, "settled")
            })(),
            "bound" => (|| {
                let (seed, open) = (rest.point("a point in the area")?, rest.either("open", "shut")?);
                Top::once(&mut d.holds[place].bound, Bound { pieces: Vec::new(), outside: Vec::new(), objects: Vec::new(), seed, open }, "bound")
            })(),
            "piece" | "outside" | "was" => (|| {
                let no_bound = format!("a \"{keyword}\" line follows the \"bound\" line of a hatch, and this object has none.");
                let id = rest.count("the number of an object")?;
                let side = if keyword == "piece" { rest.count("the number of a side")? } else { 0 };
                let forward = if keyword == "was" { false } else { rest.either("forward", "backward")? };
                let was = if keyword == "was" { Some(rest.whole_entity()?) } else { None };
                let bound = d.holds[place].bound.as_mut().ok_or(no_bound)?;
                match was {
                    Some(was) => bound.objects.push((id, was)),
                    None if keyword == "piece" => bound.pieces.push((id, side, forward)),
                    None => bound.outside.push((id, forward)),
                }
                Ok(())
            })(),
            "grip" => (|| {
                let id = rest.count("the number of an object")?;
                let spot = Spot { side: rest.count("the number of a side")?, part: rest.number("how far along the side")? };
                Top::once(&mut d.holds[place].grip, Grip { id, spot, was: rest.whole_entity()? }, "grip")
            })(),
            "end" => (|| {
                let count: usize = rest.count("how many objects the drawing has")?;
                if count != d.entities.len() {
                    return Err(format!("the file says it has {count} objects and has {}: part of it is missing.", d.entities.len()));
                }
                ended = true;
                Ok(())
            })(),
            // An inserted block is the block of its name, which the file has before its objects.
            "insert" if bare => (|| {
                let (name, at) = (rest.quoted("the name of the block")?, rest.point("the point the block is put at")?);
                let Some(block) = blocks.iter().find(|block| block.name == name) else {
                    return Err(format!("the file has no block \"{name}\": a block comes before the objects, on a \"block\" line."));
                };
                // A block that is not turned has nothing after its point,
                // so "turned" is followed by an angle that turns it.
                let angle = if rest.next_is("turned") {
                    rest.expect("turned")?;
                    let angle = rest.number("the angle the block is turned by")?;
                    if crate::block::turn(angle) == 0.0 {
                        return Err(format!("a block turned by {} is not turned: a block that is as it was made has nothing after its point.", num(angle)));
                    }
                    angle
                } else {
                    0.0
                };
                // Shared with the list of the blocks once that is whole.
                d.entities.push(Entity::Insert { block: Rc::new(block.clone()), at, angle });
                bare = false;
                Ok(())
            })(),
            // Anything else is the entity of the object line before it, or nothing a file has.
            kind if bare => rest.entity(kind).map(|made| {
                d.entities.push(made);
                bare = false;
            }),
            kind if KINDS.contains(&kind) => Err(format!("a \"{kind}\" line follows the \"object\" line it belongs to, and the object before this one has its own already.")),
            other => Err(format!("\"{other}\" is not what a line of a drawing file begins with.")),
        };
        done.and_then(|()| rest.done()).map_err(fault)?;
    }
    if !ended {
        let why = if last == 0 { "the file is empty." } else { "the file stops here, before its last line, \"end\" and the number of its objects: it was cut short." };
        return Err(Fault { line: last.max(1), why: why.to_string() });
    }
    let Top { ltscale, layers, current, dim_styles, dim_current, next_style, next_id, followed } = top;
    d.layers = layers;
    d.dim_styles = dim_styles;
    d.blocks = blocks.into_iter().map(Rc::new).collect();
    d.reblock();
    // Every one of these was there when the first block, the first object
    // or `end` was read.
    d.ltscale = ltscale.unwrap_or(1.0);
    d.current = current.unwrap_or(0);
    d.dim_current = dim_current.unwrap_or(0);
    d.next_style = next_style.unwrap_or(1);
    d.next_id = next_id.unwrap_or(0);
    d.followed = followed.unwrap_or(0);
    Ok(d)
}

impl Drawing {
    /// The drawing the text of a file holds, as `file_text` wrote it:
    /// every object, layer and style, every number to the last bit, and
    /// what is tied to what. Or the line at which the text is not a
    /// drawing, and why. Nothing is made of a file that is not whole and
    /// sound from its first line to its last.
    pub fn from_file_text(text: &str) -> Result<Drawing, Fault> {
        read(text, true)
    }
}

/// Writes `drawing` to the file at `path`, whole or not at all: the text
/// goes to a file beside it first, which takes the name only once all of
/// it is on the disk, so a save that fails part of the way leaves the file
/// that was there as it was. Says whether there was one.
pub fn save(drawing: &Drawing, path: &str) -> std::io::Result<bool> {
    write_whole(path, &drawing.file_text())
}

/// Puts `text` in the file at `path`, whole or not at all, as `save`
/// says. Says whether a file was there.
pub fn write_whole(path: &str, text: &str) -> std::io::Result<bool> {
    use std::io::Write;
    let replaced = std::path::Path::new(path).exists();
    let part = format!("{path}.part");
    let written = std::fs::File::create(&part)
        .and_then(|mut file| file.write_all(text.as_bytes()).and_then(|()| file.sync_all()))
        .and_then(|()| std::fs::rename(&part, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written.map(|()| replaced)
}

/// The drawing in the file at `path`, or why there is none to be had from
/// it, as the end of a sentence that begins `Cannot open NAME:`.
pub fn open(path: &str) -> Result<Drawing, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{e}."))?;
    let text = String::from_utf8(bytes).map_err(|_| "it is not text: a drawing file is text from its first line to its last.".to_string())?;
    Drawing::from_file_text(&text).map_err(|fault| fault.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Event};
    use crate::canvas::Canvas;

    /// Everything a drawing holds, with every number to the last bit: a
    /// zero and a negative zero are told apart here, where `==` takes
    /// them for one.
    fn whole(d: &Drawing) -> String {
        assert!(d.in_step_now());
        let filed = (&d.entities, &d.layers, d.current, &d.places, &d.owns, &d.ids, d.next_id);
        format!("{:?}", (filed, &d.holds, d.followed, d.ltscale, &d.dim_styles, d.dim_current, d.next_style, &d.blocks))
    }

    /// Checks that the file of `d` reads back as `d` and is written the
    /// same again; gives the file.
    fn there_and_back(d: &Drawing, what: &str) -> String {
        let text = d.file_text();
        let back = match Drawing::from_file_text(&text) {
            Ok(back) => back,
            Err(fault) => panic!("{what}: {fault}\n{text}"),
        };
        assert_eq!(whole(&back), whole(d), "{what}\n{text}");
        assert_eq!(back.file_text(), text, "{what}");
        text
    }

    fn play(app: &mut App, script: &str) {
        for line in script.lines() {
            for event in crate::script::parse_line(line).unwrap() {
                app.handle(event);
            }
        }
    }

    #[test]
    fn a_number_is_written_so_that_it_reads_back_to_the_last_bit() {
        for (v, text) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (100.0, "100"),
            (-12.5, "-12.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (43.30127018922194, "43.30127018922194"),
            (1e-5, "0.00001"),
            (9.5e-6, "9.5e-6"),
            (123456789012345.67, "123456789012345.67"),
            (1e16, "1e16"),
            (-2.5e300, "-2.5e300"),
            (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
            (5e-324, "5e-324"),
            (f64::MAX, "1.7976931348623157e308"),
        ] {
            assert_eq!(num(v), text);
            assert_eq!(number(text).map(f64::to_bits), Some(v.to_bits()), "{text}");
        }
        // any number at all: 200000 of them, every bit drawn at random
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut tried = 0;
        while tried < 200_000 {
            let v = f64::from_bits(random(&mut seed));
            if v.is_finite() {
                assert_eq!(number(&num(v)).map(f64::to_bits), Some(v.to_bits()), "{v:e}");
                tried += 1;
            }
        }
        // and what is no number of a drawing is none
        for word in ["", "-", ".", "e", "inf", "-inf", "NaN", "nan", "infinity", "1e999", "-1e999", "+1", "1E5", "0x10", "1,5", "1 ", "12a", "--1", "1e", "1.2.3"] {
            assert_eq!(number(word), None, "{word:?}");
        }
        for (word, v) in [("5", 5.0), ("-5", -5.0), (".5", 0.5), ("5.", 5.0), ("1e3", 1000.0), ("1e-3", 0.001), ("007", 7.0)] {
            assert_eq!(number(word), Some(v), "{word}");
        }
    }

    fn random(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        seed.wrapping_mul(0x2545f4914f6cdd1d)
    }

    #[test]
    fn a_text_is_quoted_so_that_it_reads_back_whatever_is_in_it() {
        for text in ["", " ", "PLATE", "  Ø8 THRU  2 PLACES ", "say \"when\"", "a\\b", "\\\"", "\\u{41}", "50° ±0.1", "# not a comment", "!click", "tab\there", "two\nlines\r", "\u{7f}"] {
            let written = quoted(text);
            assert!(!written.contains(['\n', '\r', '\t']), "{written:?}");
            let read = tokens(&format!("text {written} after")).unwrap();
            assert_eq!(read, [Token::Word("text".into()), Token::Quoted(text.into()), Token::Word("after".into())]);
        }
        assert_eq!(quoted("say \"when\" \\ now"), r#""say \"when\" \\ now""#);
        assert_eq!(quoted("a\nb"), r#""a\u{a}b""#);
        // spaces between words do not count, and those inside quotes do
        assert_eq!(tokens("  a   \" b \"  ").unwrap(), [Token::Word("a".into()), Token::Quoted(" b ".into())]);
        for (line, why) in [
            ("text \"open", "a text begins with a quote and has none to end it."),
            ("text \"a\\", "a text ends in a backslash."),
            ("text \"a\\n\"", "\"\\n\" in a text means nothing: after a backslash comes a quote, a backslash or u{..}."),
            ("text \"a\\u{110000}\"", "\"\\u{110000}\" in a text names no character; one is written \\u{a}."),
            ("text \"a\\u41\"", "\"\\u41\"}\" in a text names no character; one is written \\u{a}."),
            ("text \"a\"b", "the text \"a\" runs on into what follows it, with no space between."),
        ] {
            assert_eq!(tokens(line), Err(why.to_string()), "{line}");
        }
    }

    /// The whole of a small file, line for line: a change to the format
    /// shows here, and has to be meant.
    #[test]
    fn the_file_of_a_small_drawing_line_for_line() {
        let mut app = App::new(1280, 800, 2);
        play(
            &mut app,
            "line 0,0 100,0\n\
             layer new CENTER yellow 0.18 center\n\
             layer set CENTER\n\
             circle 50,30 12.5\n\
             select last\n\
             properties color red\n\
             properties scale 0.5\n\
             select none\n\
             layer lock CENTER\n\
             layer set 0\n\
             dim 0,0 100,0 50,-12\n\
             text 10,40 3.5 0 Ø25 \"BORE\"\n\
             polyline 0,60 20,60 a 20,70 l 0,70 close\n\
             ltscale 2\n",
        );
        assert_eq!(app.commands.log.iter().filter(|line| line.kind == crate::commands::LogKind::Error).count(), 0);
        let expected = "\
minicad drawing 1
ltscale 2
layer \"0\" color #f0f0f0 weight 0.25 type continuous on thawed unlocked
layer \"CENTER\" color #ffe04a weight 0.18 type center on thawed locked
current layer 0
dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal
current dimstyle 0
next dimstyle 1
next object 8
followed 8
object 0 layer 0
  line 0,0 100,0
object 1 layer 1 color #ff5050 scale 0.5
  circle 50,30 12.5
object 2 layer 0
  dimension level 0,0 100,0 50,-12 style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal
  tie 0 0 end first
  tie 1 0 end second
  settled same
object 3 layer 0
  text left 10,40 3.5 0 \"Ø25 \\\"BORE\\\"\"
object 7 layer 0
  polyline closed 0,60 20,60,1 20,70 0,70
end 5
";
        assert_eq!(app.drawing.file_text(), expected);
        assert_eq!(there_and_back(&app.drawing, "the small drawing"), expected);
    }

    /// The scripts an example says it is played after, from the line of
    /// its heading that shows how it is run:
    /// `#   xvfb-run -a target/debug/minicad --script examples/a.cmd --script examples/this.cmd ...`
    fn played_before(name: &str, script: &str) -> Vec<String> {
        let shown = script.lines().take_while(|line| line.starts_with('#')).find(|line| line.contains("--script"));
        shown.map(|line| line.split_whitespace().filter_map(|word| word.strip_prefix("examples/")).filter(|other| *other != name).map(str::to_string).collect()).unwrap_or_default()
    }

    /// Every script in `examples/` by its name, in order.
    fn examples() -> Vec<(String, String)> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
        let mut all: Vec<(String, String)> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&path).unwrap()))
            .collect();
        all.sort();
        assert!(all.len() >= 62, "{} scripts in {dir}", all.len());
        all
    }

    fn example(name: &str) -> String {
        std::fs::read_to_string(format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// An app that has played the scripts `name` follows.
    fn app_before(name: &str, script: &str) -> App {
        let mut app = App::new(1280, 800, 2);
        for other in played_before(name, script) {
            play(&mut app, &example(&other));
        }
        app
    }

    /// Every script in `examples/`, each played after the scripts its
    /// first lines say it follows, with the drawing written and read back
    /// after every line of it: layers, properties, dimensions and what
    /// they are attached to, styles, text, hatches and their boundaries,
    /// leaders, in every state the scripts leave them in on the way. The
    /// reading is the one `open` does, so this is also every one of those
    /// drawings found sound.
    #[test]
    fn every_example_is_written_and_read_back_as_it_was_after_every_line() {
        let dir = folder("every-example");
        let (mut files, mut waiting, mut kinds) = (0, 0, std::collections::BTreeSet::new());
        for (name, script) in examples() {
            let mut app = app_before(&name, &script);
            let mut last = String::new();
            for (number, line) in script.lines().enumerate() {
                for event in crate::script::parse_line(line).unwrap() {
                    app.handle(event);
                }
                let text = app.drawing.file_text();
                if text != last {
                    there_and_back(&app.drawing, &format!("{name}:{}", number + 1));
                    // Brought up to date, as it is after the next word, an opened
                    // drawing has nothing to say: nothing has come loose in the file.
                    let mut opened = Drawing::from_file_text(&text).unwrap();
                    let said = (opened.follow().len(), opened.hatch_notes().len(), opened.leader_notes().len());
                    assert_eq!(said, (0, 0, 0), "{name}:{}", number + 1);
                    // Where that does change what is kept beside the objects (a
                    // text entered or a style changed since the last time), it is
                    // the next word's to do, as it was when the drawing was saved:
                    // `open` itself leaves the drawing as the file has it.
                    if opened.file_text() != text {
                        let path = format!("{dir}/{name}-{}.mcad", number + 1);
                        std::fs::write(&path, &text).unwrap();
                        let mut fresh = App::new(1280, 800, 2);
                        typed(&mut fresh, &format!("line 1,1 2,2 open {path}"));
                        assert_eq!(fresh.drawing.file_text(), text, "{name}:{}", number + 1);
                        typed(&mut fresh, "zoom e");
                        assert_eq!(fresh.drawing.file_text(), opened.file_text(), "{name}:{}", number + 1);
                        waiting += 1;
                    }
                    files += 1;
                    last = text;
                }
            }
            for line in last.lines() {
                kinds.insert(line.split_whitespace().next().unwrap().to_string());
            }
        }
        assert!(files >= 600, "{files} drawings written");
        assert!(waiting >= 10, "{waiting} drawings with something waiting to be brought up to date");
        std::fs::remove_dir_all(&dir).unwrap();
        // between them the examples leave every kind of line a file can have
        let all = [
            "angular", "arc", "block", "bound", "circle", "current", "dimension", "dimstyle", "end", "followed", "grip", "hatch", "insert", "layer", "leader", "line",
            "ltscale", "minicad", "next", "object", "outside", "part", "piece", "polyline", "radial", "settled", "text", "tie", "was",
        ];
        assert_eq!(kinds.iter().map(String::as_str).collect::<Vec<_>>(), all);
    }

    /// A number such as a drawing may hold, awkward ones among them.
    fn any_number(seed: &mut u64) -> f64 {
        match random(seed) % 8 {
            0 => 0.0,
            1 => -0.0,
            2 => (random(seed) % 2001) as f64 - 1000.0,
            3 => ((random(seed) % 200_001) as f64 - 100_000.0) / 1000.0,
            4 => [f64::MAX, f64::MIN_POSITIVE, 5e-324, -1e16, 1e-5, 0.1 + 0.2][(random(seed) % 6) as usize],
            _ => loop {
                let v = f64::from_bits(random(seed));
                if v.is_finite() {
                    break v;
                }
            },
        }
    }

    fn any_point(seed: &mut u64) -> Point {
        Point::new(any_number(seed), any_number(seed))
    }

    fn any_vertices(seed: &mut u64) -> Vec<Vertex> {
        (0..random(seed) % 5).map(|_| Vertex { p: any_point(seed), bulge: if random(seed) % 2 == 0 { 0.0 } else { any_number(seed) } }).collect()
    }

    fn any_text(seed: &mut u64) -> String {
        let from: Vec<char> = "aZ9 \"\\#!'{}u,.Ø°±\t\n".chars().collect();
        (0..random(seed) % 9).map(|_| from[(random(seed) % from.len() as u64) as usize]).collect()
    }

    fn any_style(seed: &mut u64) -> Style {
        Style {
            id: random(seed) as u32,
            arrow: any_number(seed),
            height: any_number(seed),
            gap: any_number(seed),
            decimals: random(seed) as u8,
            unit: if random(seed) % 2 == 0 { Unit::Mm } else { Unit::Inch },
            form: if random(seed) % 2 == 0 { Form::Decimal } else { Form::Fractional },
        }
    }

    fn any_entity(seed: &mut u64) -> Entity {
        let flip = |seed: &mut u64| random(seed) % 2 == 0;
        match random(seed) % 10 {
            0 => Entity::Line { a: any_point(seed), b: any_point(seed) },
            1 => Entity::Circle { center: any_point(seed), radius: any_number(seed) },
            2 => Entity::Arc {
                center: any_point(seed),
                radius: any_number(seed),
                start: any_number(seed),
                end: any_number(seed),
                from: any_point(seed),
                to: any_point(seed),
            },
            3 => Entity::Polyline { verts: any_vertices(seed), closed: flip(seed) },
            4 => Entity::Dimension {
                a: any_point(seed),
                b: any_point(seed),
                at: any_point(seed),
                kind: [Measure::Level, Measure::Upright, Measure::Aligned][(random(seed) % 3) as usize],
                style: any_style(seed),
            },
            5 => Entity::Radial {
                center: any_point(seed),
                radius: any_number(seed),
                at: any_point(seed),
                across: flip(seed),
                sweep: flip(seed).then(|| (any_number(seed), any_number(seed))),
                style: any_style(seed),
            },
            6 => Entity::Angular {
                legs: [[any_point(seed), any_point(seed)], [any_point(seed), any_point(seed)]],
                back: [flip(seed), flip(seed)],
                at: any_point(seed),
                style: any_style(seed),
            },
            7 => Entity::Text {
                at: any_point(seed),
                height: any_number(seed),
                angle: any_number(seed),
                justify: [Justify::Left, Justify::Centre, Justify::Right][(random(seed) % 3) as usize],
                lines: (0..random(seed) % 4).map(|_| any_text(seed)).collect(),
            },
            8 => Entity::Hatch {
                loops: (0..random(seed) % 4).map(|_| any_vertices(seed)).collect(),
                fill: if flip(seed) { Fill::Solid } else { Fill::Lines { angle: any_number(seed), spacing: any_number(seed) } },
                origin: any_point(seed),
            },
            _ => Entity::Leader { points: (0..random(seed) % 4).map(|_| any_point(seed)).collect(), text: any_text(seed), style: any_style(seed) },
        }
    }

    fn any_on(seed: &mut u64) -> On {
        let (nth, of) = ((random(seed) % 50) as usize, (random(seed) % 50) as usize);
        match random(seed) % 6 {
            0 => On::End { far: false },
            1 => On::End { far: true },
            2 => On::Corner { nth, of },
            3 => On::Centre,
            4 => On::Round,
            _ => On::Side { nth, of },
        }
    }

    fn any_own(seed: &mut u64, weights: &[Lineweight]) -> Own {
        Own {
            color: (random(seed) % 2 == 0).then(|| (random(seed) % 0x1000000) as u32),
            weight: (random(seed) % 2 == 0).then(|| weights[(random(seed) % weights.len() as u64) as usize]),
            line_type: (random(seed) % 2 == 0).then(|| TYPES[(random(seed) % 3) as usize].1),
            scale: (random(seed) % 2 == 0).then(|| any_number(seed)),
        }
    }

    /// Drawings such as no command makes, put together bit by bit, to
    /// show that the file takes whatever a drawing holds and not only
    /// what is usual: every kind of entity with any numbers in it, names
    /// and texts with quotes, backslashes and line ends in them, objects
    /// numbered out of order, every tie there is, copies of how a
    /// dimension, a boundary or a shape was that differ from how it is,
    /// blocks of any parts, of none among them, and blocks put anywhere.
    #[test]
    fn a_drawing_of_anything_at_all_is_written_and_read_back_as_it_was() {
        let mut seed = 0x243f6a8885a308d3u64;
        let weights: Vec<Lineweight> = Lineweight::all().collect();
        let mut kinds = std::collections::BTreeSet::new();
        for round in 0..400 {
            let mut d = Drawing::default();
            d.layers = (0..1 + random(&mut seed) % 4)
                .map(|_| Layer {
                    name: any_text(&mut seed),
                    color: (random(&mut seed) % 0x1000000) as u32,
                    weight: weights[(random(&mut seed) % weights.len() as u64) as usize],
                    line_type: TYPES[(random(&mut seed) % 3) as usize].1,
                    on: random(&mut seed) % 2 == 0,
                    frozen: random(&mut seed) % 2 == 0,
                    locked: random(&mut seed) % 2 == 0,
                })
                .collect();
            d.current = (random(&mut seed) % d.layers.len() as u64) as usize;
            d.dim_styles = (0..1 + random(&mut seed) % 3).map(|_| Named { name: any_text(&mut seed), style: any_style(&mut seed) }).collect();
            d.dim_current = (random(&mut seed) % d.dim_styles.len() as u64) as usize;
            d.next_style = random(&mut seed) as u32;
            d.ltscale = any_number(&mut seed);
            d.next_id = random(&mut seed);
            d.followed = random(&mut seed);
            for _ in 0..random(&mut seed) % 4 {
                let parts = (0..random(&mut seed) % 4)
                    .map(|_| Part { entity: any_entity(&mut seed), layer: (random(&mut seed) % d.layers.len() as u64) as usize, own: any_own(&mut seed, &weights) })
                    .collect();
                d.blocks.push(Rc::new(Block { name: any_text(&mut seed), base: any_point(&mut seed), parts }));
            }
            for _ in 0..random(&mut seed) % 12 {
                // One object in six is a block put somewhere, where there
                // is a block that can be told from the others by its name.
                let named = |block: &Rc<Block>| d.blocks.iter().filter(|other| other.name == block.name).count() == 1;
                let block = d.blocks.get((random(&mut seed) % 6) as usize).filter(|block| named(block)).cloned();
                let inserted = block.is_some();
                let made = match block {
                    // Half of them are turned, by any angle that turns one.
                    Some(block) => Entity::Insert { block, at: any_point(&mut seed), angle: if random(&mut seed) % 2 == 0 { crate::block::turn(any_number(&mut seed)) } else { 0.0 } },
                    None => any_entity(&mut seed),
                };
                let mut hold = Hold::default();
                for tie in &mut hold.ties {
                    if random(&mut seed) % 3 == 0 {
                        *tie = Some(Tie { id: random(&mut seed), on: any_on(&mut seed) });
                    }
                }
                // The copy of how it was is no inserted block: nothing follows one.
                hold.settled = match random(&mut seed) % 3 {
                    0 => None,
                    1 if !inserted => Some(made.clone()),
                    _ => Some(any_entity(&mut seed)),
                };
                if random(&mut seed) % 3 == 0 {
                    hold.bound = Some(Bound {
                        pieces: (0..random(&mut seed) % 4).map(|_| (random(&mut seed), (random(&mut seed) % 9) as usize, random(&mut seed) % 2 == 0)).collect(),
                        outside: (0..random(&mut seed) % 4).map(|_| (random(&mut seed), random(&mut seed) % 2 == 0)).collect(),
                        objects: (0..random(&mut seed) % 3).map(|_| (random(&mut seed), any_entity(&mut seed))).collect(),
                        seed: any_point(&mut seed),
                        open: random(&mut seed) % 2 == 0,
                    });
                }
                if random(&mut seed) % 3 == 0 {
                    let spot = Spot { side: (random(&mut seed) % 9) as usize, part: any_number(&mut seed) };
                    hold.grip = Some(Grip { id: random(&mut seed), spot, was: any_entity(&mut seed) });
                }
                d.entities.push(made);
                d.places.push((random(&mut seed) % d.layers.len() as u64) as usize);
                d.owns.push(any_own(&mut seed, &weights));
                d.ids.push(random(&mut seed));
                d.holds.push(hold);
            }
            // Read as the format has it, with no question of whether a
            // drawing could be so: most of these could not.
            let text = d.file_text();
            let back = read(&text, false).unwrap_or_else(|fault| panic!("round {round}: {fault}\n{text}"));
            assert_eq!(whole(&back), whole(&d), "round {round}\n{text}");
            assert_eq!(back.file_text(), text, "round {round}");
            for line in text.lines() {
                kinds.insert(line.split_whitespace().next().unwrap().to_string());
            }
        }
        assert_eq!(kinds.len(), 29, "{kinds:?}");
    }

    /// A drawing with two blocks: a plate with its hole, its width and
    /// its label, on their layers and with what the hole has of its own,
    /// and the hole by itself.
    fn with_blocks() -> App {
        let mut app = App::new(1280, 800, 2);
        play(
            &mut app,
            "rectangle 0,0 100,60\n\
             layer new HOLES red 0.35 center\n\
             layer set HOLES\n\
             circle 50,30 12.5\n\
             select last\n\
             properties color yellow\n\
             properties scale 0.5\n\
             layer set 0\n\
             dim 0,0 100,0 50,-12\n\
             text centre 50,48 3.5 0 \"A\" PLATE\n\
             select all\n\
             block PLATE-100 0,0\n\
             select none\n\
             select 50,42.5\n\
             block Hole.25 cen 50,30\n\
             select none\n",
        );
        assert_eq!(app.commands.log.iter().filter(|line| line.kind == crate::commands::LogKind::Error).count(), 0);
        app
    }

    /// The blocks of a file, line for line: between what is said of the
    /// drawing as a whole and its objects, each with its name and its
    /// base point, and a line for each part with its layer, what it has
    /// of its own and the object it is.
    #[test]
    fn the_blocks_of_a_drawing_line_for_line() {
        let app = with_blocks();
        let style = "style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal";
        let expected = format!(
            "\
minicad drawing 2
ltscale 1
layer \"0\" color #f0f0f0 weight 0.25 type continuous on thawed unlocked
layer \"HOLES\" color #ff5050 weight 0.35 type center on thawed unlocked
current layer 0
dimstyle \"Standard\" {style}
current dimstyle 0
next dimstyle 1
next object 4
followed 4
block \"PLATE-100\" 0,0
  part layer 0 polyline closed 0,0 100,0 100,60 0,60
  part layer 1 color #ffe04a scale 0.5 circle 50,30 12.5
  part layer 0 dimension level 0,0 100,0 50,-12 {style}
  part layer 0 text centre 50,48 3.5 0 \"\\\"A\\\" PLATE\"
block \"Hole.25\" 50,30
  part layer 1 color #ffe04a scale 0.5 circle 50,30 12.5
object 0 layer 0
  polyline closed 0,0 100,0 100,60 0,60
object 1 layer 1 color #ffe04a scale 0.5
  circle 50,30 12.5
object 2 layer 0
  dimension level 0,0 100,0 50,-12 {style}
  tie 0 0 corner 0 of 4
  tie 1 0 corner 1 of 4
  settled same
object 3 layer 0
  text centre 50,48 3.5 0 \"\\\"A\\\" PLATE\"
end 4
"
        );
        assert_eq!(app.drawing.file_text(), expected);
        assert_eq!(there_and_back(&app.drawing, "the blocks"), expected);
        // a drawing with nothing drawn and a block left is a file too
        let mut left = Drawing::from_file_text(&expected).unwrap();
        left.remove_all(&[0, 1, 2, 3]);
        assert!(there_and_back(&left, "only blocks").ends_with("  part layer 1 color #ffe04a scale 0.5 circle 50,30 12.5\nend 0\n"));
    }

    /// Every way the blocks of a file can fail to be blocks, each with
    /// the line it is told of and what is said.
    #[test]
    fn blocks_that_no_drawing_could_hold_are_refused_with_their_line_and_the_reason() {
        let good = with_blocks().drawing.file_text();
        assert!(Drawing::from_file_text(&good).is_ok());
        let fault = |text: &str| Drawing::from_file_text(text).err().map(|fault| (fault.line, fault.why));
        let said = |line: usize, why: &str| Some((line, why.to_string()));
        let kinds = "the kinds are line, circle, arc, polyline, dimension, radial, angular, text, hatch, leader, insert.";
        let hole = "part layer 1 color #ffe04a scale 0.5 circle 50,30 12.5";
        let mut wrong: Vec<String> = Vec::new();
        for (from, to, why) in [
            ("block \"Hole.25\"", "block Hole.25 50,30", "\"Hole.25\" is where the name of the block, between quotes, should be.".to_string()),
            ("block \"Hole.25\"", "block \"Hole.25\"", "the line ends where the base point should be.".to_string()),
            ("block \"Hole.25\"", "block \"Hole.25\" 50", "\"50\" is where the base point should be, and is not a point: two numbers with a comma between them.".to_string()),
            ("block \"Hole.25\"", "block \"Hole.25\" 50,inf", "\"50,inf\" is where the base point should be, and is not a point: two numbers with a comma between them.".to_string()),
            ("block \"Hole.25\"", "block \"Hole.25\" 50,30 2", "\"2\" is left over at the end of the line.".to_string()),
            ("block \"Hole.25\"", "block \"plate-100\" 50,30", "the file has a block \"plate-100\" already.".to_string()),
            ("block \"Hole.25\"", "block \"Hole 25\" 50,30", "The name of a block is made of letters, digits, - _ and . only; \"Hole 25\" has \" \" in it.".to_string()),
            ("block \"Hole.25\"", "block \"\" 50,30", "A block needs a name.".to_string()),
            ("block \"Hole.25\"", "block \"Hole.25\" 50,30\nblock \"Other\" 0,0", "the block \"Hole.25\" has no part: a block is made of one object at least, each on a \"part\" line after it.".to_string()),
            (hole, "part 1 circle 50,30 12.5", "\"1\" is where \"layer\" should be.".to_string()),
            (hole, "part layer 2 circle 50,30 12.5", "a part of the block \"PLATE-100\" is on layer 2, and the file has 2, counted from 0.".to_string()),
            (hole, "part layer one circle 50,30 12.5", "\"one\" is where the place of its layer should be, and is not a whole number it could be.".to_string()),
            (hole, "part layer 1 color #ffe04a color #ffe04a circle 50,30 12.5", "a part is given one of color, weight, type or scale twice.".to_string()),
            (hole, "part layer 1 color yellow circle 50,30 12.5", "\"yellow\" is where a colour should be, and is not one: a colour is written #rrggbb.".to_string()),
            (hole, "part layer 1 scale 0 circle 50,30 12.5", "0 cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2.".to_string()),
            (hole, "part layer 1 colour #ffe04a circle 50,30 12.5", format!("\"colour\" is no kind of object: {kinds}")),
            (hole, "part layer 1", "the line ends where the kind of an object should be.".to_string()),
            (hole, "part layer 1 circle 50,30 0", "a radius of 0 is none: it has to be more than 0.".to_string()),
            (hole, "part layer 1 circle 50,30 12.5 5", "\"5\" is left over at the end of the line.".to_string()),
            (hole, "part layer 1 polyline closed 50,30", "the polyline has 1 of its corners: it takes two at least.".to_string()),
            (hole, "part layer 1 \"circle\" 50,30 12.5", "the text \"circle\" is where the kind of an object should be.".to_string()),
            (hole, "circle 50,30 12.5", "a \"circle\" line follows the \"object\" line it belongs to, and the object before this one has its own already.".to_string()),
        ] {
            let (text, at) = with_line(&good, from, to);
            // a block with no part is told of where the next block begins
            let at = at + to.matches('\n').count();
            if fault(&text) != said(at, &why) {
                wrong.push(format!("{from} -> {to}\n   got {:?}\n   not {:?}", fault(&text), said(at, &why)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // the last block with no part is told of where the objects begin, or the file ends
        let no_part = "the block \"Hole.25\" has no part: a block is made of one object at least, each on a \"part\" line after it.";
        let text = good.replacen(&format!("50,30\n  {hole}\nobject 0 "), "50,30\nobject 0 ", 1);
        assert_eq!(fault(&text), said(text.lines().position(|line| line.starts_with("object 0 ")).unwrap() + 1, no_part));
        let text = format!("{}block \"Hole.25\" 50,30\nend 0\n", &good[..good.find("block \"Hole.25\"").unwrap()]);
        assert_eq!(fault(&text), said(text.lines().count(), no_part));
        // out of place: a part before any block, blocks among the objects or before what
        // comes first, and what comes first among the blocks
        let (text, at) = with_line(&good, "block \"PLATE-100\"", "");
        assert_eq!(fault(&text), said(at, "a \"part\" line belongs to a block, and none comes before this one."));
        let (text, at) = with_line(&good, "object 1 ", "block \"LATE\" 0,0");
        assert_eq!(fault(&text), said(at, "a \"block\" line comes before the objects, and this one is among them."));
        let (text, at) = with_line(&good, "object 1 ", hole);
        assert_eq!(fault(&text), said(at, "a \"part\" line comes before the objects, and this one is among them."));
        let (text, at) = with_line(&good, "block \"Hole.25\"", "ltscale 2");
        assert_eq!(fault(&text), said(at, "a \"ltscale\" line comes before the blocks, and this one is among them."));
        let (text, at) = with_line(&good, "followed", "");
        assert_eq!(fault(&text), said(at, "the file has no \"followed\" line, which comes before the objects."));
        // every place it could be cut is told of, in the blocks as anywhere
        for (cut, _) in good.char_indices().filter(|(cut, _)| *cut < good.len() - 1) {
            assert!(Drawing::from_file_text(&good[..cut]).is_err(), "cut after {cut} bytes:\n{}", &good[..cut]);
        }
        // and the blocks read the same with other line ends and spaces
        let d = Drawing::from_file_text(&good).unwrap();
        for text in [good.replace('\n', "\r\n"), good.replace("\n  ", "\n"), good.replace(" layer ", "   layer  "), good.replace("\nblock ", "\n\nblock ")] {
            assert_ne!(text, good);
            assert_eq!(whole(&Drawing::from_file_text(&text).unwrap()), whole(&d), "{text}");
        }
    }

    /// The first line of a file says format 2 when the drawing has a
    /// block and format 1 when it has none, and what a file may hold goes
    /// by what its first line says.
    #[test]
    fn a_file_is_format_2_when_it_has_a_block_and_format_1_when_it_has_none() {
        let fault = |text: &str| Drawing::from_file_text(text).err().map(|fault| (fault.line, fault.why));
        let said = |line: usize, why: &str| Some((line, why.to_string()));

        // one drawing before its first block and after: the first line and
        // the lines of the block are all that the block changes
        let mut app = App::new(1280, 800, 2);
        play(&mut app, &example("leader.cmd"));
        let plain = app.drawing.file_text();
        play(&mut app, "select all\nblock BRACKET 0,0\n");
        let blocked = app.drawing.file_text();
        assert_eq!(app.drawing.blocks().len(), 1);
        assert!(plain.starts_with("minicad drawing 1\nltscale "), "{plain}");
        assert!(blocked.starts_with("minicad drawing 2\nltscale "), "{blocked}");
        let of_block = |line: &&str| line.starts_with("block ") || line.starts_with("  part ");
        assert_eq!(blocked.lines().filter(of_block).count(), 1 + app.drawing.entities.len());
        let rest: Vec<&str> = blocked.lines().skip(1).filter(|line| !of_block(line)).collect();
        assert_eq!(rest, plain.lines().skip(1).collect::<Vec<_>>());
        assert_eq!(there_and_back(&app.drawing, "format 2"), blocked);

        // format 1 has no blocks: one in a file that says it is format 1 is refused
        let first_block = blocked.lines().position(|line| line.starts_with("block ")).unwrap() + 1;
        let as_1 = blocked.replacen("minicad drawing 2", "minicad drawing 1", 1);
        assert_eq!(fault(&as_1), said(first_block, "a \"block\" line belongs to format 2, and the first line says this file is format 1."));
        let (part_first, at) = with_line(&as_1, "block ", "");
        assert_eq!((at, fault(&part_first)), (first_block, said(first_block, "a \"part\" line belongs to format 2, and the first line says this file is format 1.")));

        // format 2 may have none: it is the same drawing, which is written as format 1
        let as_2 = plain.replacen("minicad drawing 1", "minicad drawing 2", 1);
        assert_ne!(as_2, plain);
        assert_eq!(Drawing::from_file_text(&as_2).unwrap().file_text(), plain);

        // the version is 1 or 2 written as a file has it, with nothing but spaces after
        let after_first = &blocked[blocked.find('\n').unwrap()..];
        for first in ["minicad drawing 2  ", "minicad drawing 2\r", "\u{feff}minicad drawing 2"] {
            assert_eq!(fault(&format!("{first}{after_first}")), None, "{first:?}");
        }
        let not_one = "the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing.";
        for first in ["minicad drawing", "minicad drawing ", "minicad drawing 0", "minicad drawing 02", "minicad drawing  2", "minicad drawing 2.0", "minicad drawing 1 2", "minicad drawing two", "minicad drawing -3", "minicad  drawing 2", "Minicad drawing 2"] {
            assert_eq!(fault(&format!("{first}{after_first}")), said(1, not_one), "{first:?}");
        }
        for later in ["3", "10", "4294967295"] {
            let why = format!("this is a drawing in format {later}, written by a later minicad; this one reads formats 1 and 2.");
            assert_eq!(fault(&format!("minicad drawing {later}{after_first}")), said(1, &why));
        }
    }

    /// An inserted block in a file: a line with the name of its block and
    /// the point it is put at, under the line of its object, and after
    /// the point, if it is turned, `turned` and the angle. Read, it is
    /// the block the file has under that name, and a file that has none,
    /// or has the insert where none can be, is refused.
    #[test]
    fn an_inserted_block_is_a_line_with_the_name_of_its_block_its_point_and_its_angle_if_it_is_turned() {
        let mut app = with_blocks();
        play(&mut app, "insert Hole.25 0.1,-7.5\nlayer set HOLES\ninsert plate-100 200,0\nselect last\nproperties color green\nselect none\ninsert Hole.25 5,5 -22.5\ninsert Hole.25 5,5 360\n");
        assert_eq!(app.commands.log.iter().filter(|line| line.kind == crate::commands::LogKind::Error).count(), 0);
        let text = app.drawing.file_text();
        assert!(
            text.ends_with(
                "object 4 layer 0\n  insert \"Hole.25\" 0.1,-7.5\nobject 5 layer 1 color #4cd964\n  insert \"PLATE-100\" 200,0\n\
                 object 6 layer 1\n  insert \"Hole.25\" 5,5 turned -22.5\nobject 7 layer 1\n  insert \"Hole.25\" 5,5\nend 8\n"
            ),
            "{text}"
        );
        assert_eq!(there_and_back(&app.drawing, "inserts"), text);
        // read, each is the block of the file itself, not a copy of it
        let back = Drawing::from_file_text(&text).unwrap();
        assert!(matches!(&back.entities[4], Entity::Insert { block, at, angle } if Rc::ptr_eq(block, &back.blocks[1]) && *at == Point::new(0.1, -7.5) && *angle == 0.0));
        assert!(matches!(&back.entities[5], Entity::Insert { block, .. } if Rc::ptr_eq(block, &back.blocks[0])));
        assert!(matches!(&back.entities[6], Entity::Insert { block, at, angle } if Rc::ptr_eq(block, &back.blocks[1]) && *at == Point::new(5.0, 5.0) && *angle == -22.5));
        assert!(matches!(&back.entities[7], Entity::Insert { angle, .. } if angle.to_bits() == 0));
        assert_eq!(back.entities, app.drawing.entities);
        // an angle is kept as the number it is, however long and however large
        for angle in ["0.30000000000000004", "-7.333333333333333", "450", "359.99999999999994", "-100000.5", "5e-324"] {
            let (turned, _) = with_line(&text, "insert \"Hole.25\" 5,5 turned", &format!("  insert \"Hole.25\" 5,5 turned {angle}"));
            let read = Drawing::from_file_text(&turned).unwrap();
            assert!(matches!(&read.entities[6], Entity::Insert { angle: kept, .. } if kept.to_bits() == angle.parse::<f64>().unwrap().to_bits()), "{angle}");
            assert_eq!(read.file_text(), turned, "{angle}");
        }

        let fault = |text: &str| Drawing::from_file_text(text).err().map(|fault| (fault.line, fault.why));
        let said = |line: usize, why: &str| Some((line, why.to_string()));
        let mut wrong: Vec<String> = Vec::new();
        let no_point = "is where the point the block is put at should be, and is not a point: two numbers with a comma between them.";
        for (from, to, why) in [
            ("insert \"Hole.25\"", "insert \"Hole.26\" 0.1,-7.5", "the file has no block \"Hole.26\": a block comes before the objects, on a \"block\" line.".to_string()),
            ("insert \"Hole.25\"", "insert \"hole.25\" 0.1,-7.5", "the file has no block \"hole.25\": a block comes before the objects, on a \"block\" line.".to_string()),
            ("insert \"Hole.25\"", "insert Hole.25 0.1,-7.5", "\"Hole.25\" is where the name of the block, between quotes, should be.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\"", "the line ends where the point the block is put at should be.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1", format!("\"0.1\" {no_point}")),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,NaN", format!("\"0.1,NaN\" {no_point}")),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 2", "\"2\" is left over at the end of the line.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned", "the line ends where the angle the block is turned by should be.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned left", "\"left\" is where the angle the block is turned by should be, and is not a number.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned inf", "\"inf\" is where the angle the block is turned by should be, and is not a number.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned 90 90", "\"90\" is left over at the end of the line.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 Turned 90", "\"Turned\" is left over at the end of the line.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" turned 90 0.1,-7.5", "\"turned\" is where the point the block is put at should be, and is not a point: two numbers with a comma between them.".to_string()),
            // a block that is not turned has nothing after its point
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned 0", "a block turned by 0 is not turned: a block that is as it was made has nothing after its point.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned -0", "a block turned by -0 is not turned: a block that is as it was made has nothing after its point.".to_string()),
            ("insert \"Hole.25\"", "insert \"Hole.25\" 0.1,-7.5 turned 720", "a block turned by 720 is not turned: a block that is as it was made has nothing after its point.".to_string()),
            ("insert \"Hole.25\"", "", "\"object\" is where the object of the line before should be: a line, a circle or another.".to_string()),
            ("object 4 ", "", "a \"insert\" line follows the \"object\" line it belongs to, and the object before this one has its own already.".to_string()),
            // a block is not made of inserted blocks, and nothing is kept beside an object as one
            ("part layer 0 text", "part layer 0 insert \"Hole.25\" 0,0", "an inserted block is an object of the drawing by itself: it is no part of a block, and nothing is kept beside another object as one.".to_string()),
            ("settled same", "settled insert \"Hole.25\" 0,0", "an inserted block is an object of the drawing by itself: it is no part of a block, and nothing is kept beside another object as one.".to_string()),
        ] {
            let (text, at) = with_line(&text, from, to);
            if fault(&text) != said(at, &why) {
                wrong.push(format!("{from} -> {to}\n   got {:?}\n   not {:?}", fault(&text), said(at, &why)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // the block of an insert has to be there before it: the blocks come before the objects
        let hole = text.find("block \"Hole.25\"").unwrap();
        let without = format!("{}{}", &text[..hole], &text[text.find("object 0 ").unwrap()..]);
        let at = without.lines().position(|line| line.trim_start().starts_with("insert \"Hole.25\"")).unwrap() + 1;
        assert_eq!(fault(&without), said(at, "the file has no block \"Hole.25\": a block comes before the objects, on a \"block\" line."));
        // format 1 has no inserted block either
        let (with_insert, at) = with_line(&bracket(), "circle ", "insert \"B\" 0,0");
        assert_eq!(fault(&with_insert), said(at, "a \"insert\" line belongs to format 2, and the first line says this file is format 1."));
        // cut anywhere, a file with inserts is no drawing
        for (cut, _) in text.char_indices().filter(|(cut, _)| *cut > hole && *cut < text.len() - 1) {
            assert!(Drawing::from_file_text(&text[..cut]).is_err(), "cut after {cut} bytes");
        }
    }

    /// The files in `tests/format-1` are what the minicad from before the
    /// blocks wrote at the end of each of its examples, kept as that
    /// program left them. Each is read, has no block, and is written again
    /// byte for byte: a file of format 1 is opened as the drawing it was,
    /// and a drawing without blocks is still the file it was.
    #[test]
    fn the_files_of_format_1_are_read_and_written_as_before_the_blocks() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/format-1");
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        assert_eq!(files.len(), 63, "the files in {dir}");
        let (mut objects, mut kinds) = (0, std::collections::BTreeSet::new());
        for path in files {
            let name = path.display();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.starts_with("minicad drawing 1\n"), "{name}");
            let d = Drawing::from_file_text(&text).unwrap_or_else(|fault| panic!("{name}: {fault}"));
            assert!(d.blocks().is_empty(), "{name}");
            assert!(d.file_text() == text, "{name} is not written as it was:\n{}", d.file_text());
            objects += d.entities.len();
            kinds.extend(text.lines().map(|line| line.split_whitespace().next().unwrap().to_string()));
        }
        // every kind of line format 1 has is in one of them or another
        assert_eq!((objects, kinds.len()), (990, 26), "{kinds:?}");
    }

    /// A settled copy that is equal to the entity and not the same, a zero
    /// against a negative zero, is written out and not as `same`.
    #[test]
    fn a_zero_and_a_negative_zero_are_not_the_same() {
        let mut d = Drawing::default();
        d.add(Entity::Line { a: Point::new(0.0, 5.0), b: Point::new(-0.0, 0.0) });
        d.holds[0].settled = Some(Entity::Line { a: Point::new(-0.0, 5.0), b: Point::new(-0.0, 0.0) });
        assert_eq!(d.holds[0].settled.as_ref(), Some(&d.entities[0]));
        let text = there_and_back(&d, "zeros");
        assert!(text.contains("  line 0,5 -0,0\n  settled line -0,5 -0,0\n"), "{text}");
        // and a bulge of negative zero is kept, where plain zero is left out
        d.add(Entity::Polyline { verts: vec![Vertex { p: Point::new(1.0, 2.0), bulge: -0.0 }, Vertex { p: Point::new(3.0, 4.0), bulge: 0.0 }], closed: false });
        assert!(there_and_back(&d, "bulges").contains("  polyline open 1,2,-0 3,4\n"));
    }

    /// Entities pushed straight onto the list have no number, no layer and
    /// nothing of their own written down yet. They are written with what
    /// they get the moment anything is asked of the drawing.
    #[test]
    fn entities_not_yet_numbered_are_written_as_they_will_be() {
        let line = Entity::Line { a: Point::new(0.0, 0.0), b: Point::new(10.0, 0.0) };
        let circle = Entity::Circle { center: Point::new(5.0, 5.0), radius: 2.0 };
        let mut d = Drawing::default();
        d.add(line.clone());
        d.remove_all(&[0]);
        d.add(line);
        d.entities.push(circle);
        assert!(!d.in_step_now());
        let text = d.file_text();
        assert!(text.contains("next object 3\nfollowed 0\nobject 1 layer 0\n  line 0,0 10,0\nobject 2 layer 0\n  circle 5,5 2\nend 2\n"), "{text}");
        d.in_step();
        assert_eq!(there_and_back(&d, "numbered"), text);
    }

    /// What a file does not hold: the notes of what became of hatches and
    /// leaders, which are for the history and are said or dropped.
    #[test]
    fn what_is_still_to_be_said_of_a_hatch_is_not_in_the_file() {
        let mut d = Drawing::default();
        d.add(Entity::Line { a: Point::new(0.0, 0.0), b: Point::new(10.0, 0.0) });
        let before = d.file_text();
        d.hatch_notes.push(super::super::HatchNote::Stays { hatch: 0 });
        d.leader_notes.push(super::super::LeaderNote::Loose { leader: 0, kind: "line" });
        assert_eq!(d.file_text(), before);
    }

    /// A file as `save` writes it with a little of everything in it: the
    /// bracket of `examples/leader.cmd`, with layers, a text, dimensions, a
    /// hatch tied to three objects and a leader on a hole.
    fn bracket() -> String {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, &example("leader.cmd"));
        app.drawing.file_text()
    }

    /// `good` with the one line that begins with `from` made `to` (or
    /// taken out, if `to` is empty), and the number of that line.
    fn with_line(good: &str, from: &str, to: &str) -> (String, usize) {
        let at = good.lines().position(|line| line.trim_start().starts_with(from)).unwrap_or_else(|| panic!("no line begins with {from}"));
        let lines: Vec<&str> = good.lines().enumerate().filter(|(nth, _)| *nth != at || !to.is_empty()).map(|(nth, line)| if nth == at { to } else { line }).collect();
        (lines.join("\n") + "\n", at + 1)
    }

    /// Every way a file can fail to be a drawing, each with the line it is
    /// told of and what is said. Nothing is made of any of them.
    #[test]
    fn a_file_that_is_not_a_whole_and_sound_drawing_is_refused_with_its_line_and_the_reason() {
        let good = bracket();
        assert!(Drawing::from_file_text(&good).is_ok());
        let fault = |text: &str| Drawing::from_file_text(text).err().map(|fault| (fault.line, fault.why));
        let said = |line: usize, why: &str| Some((line, why.to_string()));
        let count = good.lines().count();
        let mut wrong: Vec<String> = Vec::new();

        // not a drawing at all, or not one this minicad reads
        assert_eq!(fault(""), said(1, "the file is empty."));
        assert_eq!(fault("line 0,0 100,0\n"), said(1, "the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing."));
        assert_eq!(fault("\u{89}PNG\r\n"), said(1, "the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing."));
        assert_eq!(fault(&good.replacen("drawing 1", "drawing 3", 1)), said(1, "this is a drawing in format 3, written by a later minicad; this one reads formats 1 and 2."));
        assert_eq!(fault(&good.replacen("minicad", "Minicad", 1)), said(1, "the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing."));

        // cut short: at the end of a line, in the middle of one, and in the middle of a text
        let cut_short = "the file stops here, before its last line, \"end\" and the number of its objects: it was cut short.";
        assert_eq!(fault("minicad drawing 1\n"), said(1, cut_short));
        let (text, at) = with_line(&good, "end ", "");
        assert_eq!(fault(&text), said(at - 1, cut_short));
        let object_5 = good.find("\nobject 9 ").unwrap();
        assert_eq!(fault(&good[..object_5 + 1]), said(good[..object_5 + 1].lines().count(), cut_short));
        assert_eq!(
            fault(&good[..object_5 + 10]),
            said(good[..object_5 + 10].lines().count(), "the line ends where \"layer\" should be.")
        );
        let in_text = good.find("SLOT 4").unwrap();
        assert_eq!(fault(&good[..in_text + 4]), said(good[..in_text].lines().count(), "a text begins with a quote and has none to end it."));
        // every place it could be cut is told of: no part of the file is a drawing
        for (cut, _) in good.char_indices().filter(|(cut, _)| *cut < good.len() - 1) {
            assert!(Drawing::from_file_text(&good[..cut]).is_err(), "cut after {cut} bytes:\n{}", &good[..cut]);
        }
        // objects lost from the end, with the last line still there
        let (text, at) = with_line(&good, "end ", "end 12");
        assert_eq!(fault(&text), said(at, "the file says it has 12 objects and has 11: part of it is missing."));
        assert_eq!(fault(&format!("{good}object 99 layer 0\n")), said(count + 1, "\"object\" comes after the last line of the drawing, \"end\"."));

        // what comes before the objects
        for (from, to, why) in [
            ("ltscale", "", "the file has no \"ltscale\" line, which comes before the objects."),
            ("followed", "", "the file has no \"followed\" line, which comes before the objects."),
            ("next object", "", "the file has no \"next object\" line, which comes before the objects."),
            ("current layer", "", "the file has no \"current layer\" line, which comes before the objects."),
            ("dimstyle", "", "the file has no \"dimstyle\" line, which comes before the objects."),
            ("current layer", "current layer 4", "the current layer is layer 4, and the file has 4, counted from 0."),
            ("current dimstyle", "current dimstyle 1", "the current dimension style is style 1, and the file has 1, counted from 0."),
            ("next dimstyle", "next dimstyle 0", "the dimension style \"Standard\" has the number 0, and the next style is to get 0."),
            ("followed", "followed 16", "\"followed\" is more than \"next object\": no object has a number that high."),
            ("ltscale", "ltscale 0", "0 cannot be the line type scale: it has to be more than 0. Type a number such as 0.5 or 2."),
        ] {
            let (text, _) = with_line(&good, from, to);
            let first_object = text.lines().position(|line| line.starts_with("object ")).unwrap() + 1;
            assert_eq!(fault(&text), said(first_object, why), "{from} -> {to}");
        }
        for (from, to, why) in [
            ("ltscale", "ltscale 1 2", "\"2\" is left over at the end of the line."),
            ("ltscale", "ltscale", "the line ends where the line type scale should be."),
            ("ltscale", "ltscale two", "\"two\" is where the line type scale should be, and is not a number."),
            ("ltscale", "ltscale inf", "\"inf\" is where the line type scale should be, and is not a number."),
            ("ltscale", "ltscale 1e999", "\"1e999\" is where the line type scale should be, and is not a number."),
            ("ltscale", "ltscale \"1\"", "the text \"1\" is where the line type scale should be."),
            ("ltscale", "\"ltscale\" 1", "the text \"ltscale\" is where the line should begin with a word."),
            ("ltscale", "scale 1", "\"scale\" is not what a line of a drawing file begins with."),
            ("current layer", "current layer -1", "\"-1\" is where the place of the current layer should be, and is not a whole number it could be."),
            ("current layer", "current page 0", "\"page\" is where \"layer\" or \"dimstyle\" should be."),
            ("next object", "next object 1.5", "\"1.5\" is where the number the next object gets should be, and is not a whole number it could be."),
            ("layer \"DIMS\"", "layer DIMS color #4cd964 weight 0.18 type continuous on thawed unlocked", "\"DIMS\" is where the name of the layer, between quotes, should be."),
            ("layer \"DIMS\"", "layer \"DIMS\" #4cd964 weight 0.18 type continuous on thawed unlocked", "\"#4cd964\" is where \"color\" should be."),
            ("layer \"DIMS\"", "layer \"DIMS\" color green weight 0.18 type continuous on thawed unlocked", "\"green\" is where a colour should be, and is not one: a colour is written #rrggbb."),
            ("layer \"DIMS\"", "layer \"DIMS\" color #4cd9641 weight 0.18 type continuous on thawed unlocked", "\"#4cd9641\" is where a colour should be, and is not one: a colour is written #rrggbb."),
            (
                "layer \"DIMS\"",
                "layer \"DIMS\" color #4cd964 weight 0.19 type continuous on thawed unlocked",
                "\"0.19\" is where a lineweight should be, and is not one. 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11",
            ),
            ("layer \"DIMS\"", "layer \"DIMS\" color #4cd964 weight 0.18 type dotted on thawed unlocked", "\"dotted\" is where a line type should be, and is not one: continuous, hidden or center."),
            ("layer \"DIMS\"", "layer \"DIMS\" color #4cd964 weight 0.18 type continuous On thawed unlocked", "\"On\" is where \"on\" or \"off\" should be."),
            ("layer \"DIMS\"", "layer \"DIMS\" color #4cd964 weight 0.18 type continuous on thawed", "the line ends where \"locked\" or \"unlocked\" should be."),
            ("layer \"TEXT\"", "layer \"dims\" color #4cd964 weight 0.18 type continuous on thawed unlocked", "the file has a layer \"dims\" already."),
            ("layer \"DIMS\"", "layer \"DIM S\" color #4cd964 weight 0.18 type continuous on thawed unlocked", "A layer name is made of letters, digits, - _ and . only; \"DIM S\" has \" \" in it."),
            ("layer \"DIMS\"", "layer \"\" color #4cd964 weight 0.18 type continuous on thawed unlocked", "A layer needs a name."),
            ("ltscale", "ltscale 1\nltscale 1", "the file has a \"ltscale\" line already."),
            ("current layer", "current layer 0\ncurrent layer 1", "the file has a \"current layer\" line already."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 0 text 3.5 gap 1 decimals 9 mm decimal", "arrow 0 cannot be in a dimension style: it has to be more than 0."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap -1 decimals 9 mm decimal", "gap -1 cannot be in a dimension style: it cannot be less than 0."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 2000 gap 1 decimals 9 mm decimal", "text 2000 cannot be in a dimension style: the most it can be is 1000, in drawing units."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap 1 decimals 10 mm decimal", "decimals 10 cannot be in a dimension style: the most is 9."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap 1 decimals 300 mm decimal", "\"300\" is where the number of decimals should be, and is not a whole number it could be."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap 1 decimals 9 cm decimal", "\"cm\" is where \"mm\" or \"inch\" should be."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal\ndimstyle \"standard\" style 1 arrow 3 text 3.5 gap 1 decimals 9 mm decimal", "the file has a dimension style \"standard\" already."),
            ("dimstyle", "dimstyle \"Standard\" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal\ndimstyle \"B\" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal", "the file has a dimension style with the number 0 already."),
        ] {
            let (text, at) = with_line(&good, from, to);
            if fault(&text) != said(at + to.matches('\n').count(), why) {
                wrong.push(format!("{from} -> {to}\n   got {:?}\n   not {:?}", fault(&text), said(at + to.matches('\n').count(), why)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        let (text, _) = with_line(&good, "layer \"0\"", "layer \"ZERO\" color #f0f0f0 weight 0.25 type continuous on thawed unlocked");
        assert_eq!(fault(&text).map(|(_, why)| why), Some("the first layer is \"ZERO\": the first layer of a drawing is \"0\".".to_string()));
        let (text, _) = with_line(&good, "dimstyle", "dimstyle \"Plain\" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal");
        assert_eq!(fault(&text).map(|(_, why)| why), Some("the first dimension style is \"Plain\": the first of a drawing is \"Standard\".".to_string()));
        let (text, at) = with_line(&good, "object 1 ", "ltscale 2");
        assert_eq!(fault(&text), said(at, "a \"ltscale\" line comes before the objects, and this one is among them."));

        // the objects
        let kinds = "the kinds are line, circle, arc, polyline, dimension, radial, angular, text, hatch, leader, insert.";
        let lineweights = "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11";
        let style = "style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal";
        let no_font = "cannot be written: the font of the drawing has the letters A to Z and a to z, the digits, the signs of a keyboard, and \u{b0} \u{d8} \u{b1} (also typed %%d %%c %%p).";
        for (from, to, why) in [
            ("object 1 ", "object 1 layer 4", "object 1 is on layer 4, and the file has 4, counted from 0.".to_string()),
            ("object 1 ", "object 0 layer 0", "the file has an object 0 already: no two have one number.".to_string()),
            ("object 1 ", "object 14 layer 0", "object 14 has a number the next object is still to get: \"next object\" is 14.".to_string()),
            ("object 1 ", "object one layer 0", "\"one\" is where the number of the object should be, and is not a whole number it could be.".to_string()),
            ("object 1 ", "object 1 0", "\"0\" is where \"layer\" should be.".to_string()),
            ("object 1 ", "object 1 layer 0 colour #ff0000", "\"colour\" is where color, weight, type or scale should be.".to_string()),
            ("object 1 ", "object 1 layer 0 color #ff0000 color #00ff00", "object 1 is given one of color, weight, type or scale twice.".to_string()),
            ("object 1 ", "object 1 layer 0 weight 3", format!("\"3\" is where a lineweight should be, and is not one. {lineweights}")),
            ("object 1 ", "object 1 layer 0 scale 0", "0 cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2.".to_string()),
            ("object 1 ", "", "a \"circle\" line follows the \"object\" line it belongs to, and the object before this one has its own already.".to_string()),
            ("circle 46,0 4", "", "\"object\" is where the object of the line before should be: a line, a circle or another.".to_string()),
            ("circle 46,0 4", "circel 46,0 4", format!("\"circel\" is no kind of object: {kinds}")),
            ("circle 46,0 4", "circle 46,0", "the line ends where the radius should be.".to_string()),
            ("circle 46,0 4", "circle 46,0 4 5", "\"5\" is left over at the end of the line.".to_string()),
            ("circle 46,0 4", "circle 46 0 4", "\"46\" is where the centre should be, and is not a point: two numbers with a comma between them.".to_string()),
            ("circle 46,0 4", "circle 46,0,1 4", "\"46,0,1\" is where the centre should be, and is not a point: two numbers with a comma between them.".to_string()),
            ("circle 46,0 4", "circle 46,NaN 4", "\"46,NaN\" is where the centre should be, and is not a point: two numbers with a comma between them.".to_string()),
            ("circle 46,0 4", "circle 46,0 0", "a radius of 0 is none: it has to be more than 0.".to_string()),
            ("circle 46,0 4", "circle 46,0 -4", "a radius of -4 is none: it has to be more than 0.".to_string()),
            ("circle 46,0 4", "arc 46,0 0 0 90 50,0 46,4", "a radius of 0 is none: it has to be more than 0.".to_string()),
            ("circle 46,0 4", "polyline closed 46,0", "the polyline has 1 of its corners: it takes two at least.".to_string()),
            ("circle 46,0 4", "polyline 46,0 50,0", "\"46,0\" is where \"closed\" or \"open\" should be.".to_string()),
            ("circle 46,0 4", "polyline open 46,0 50,0,1,2", "\"50,0,1,2\" is where a corner should be, and is not one: x,y, or x,y,bulge where the side that leaves it is an arc.".to_string()),
            ("circle 46,0 4", "text left 46,0 0 0 \"A\"", "a height of 0: A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0.".to_string()),
            ("circle 46,0 4", "text left 46,0 3 0", "the text has no line: it has one at least, between quotes.".to_string()),
            ("circle 46,0 4", "text left 46,0 3 0 \"A\" \" \"", "the line \" \": There is nothing to write: a text with no characters could not be seen or pointed at.".to_string()),
            ("circle 46,0 4", "text left 46,0 3 0 \"caf\u{e9}\"", format!("the line \"caf\u{e9}\": \"\u{e9}\" {no_font}")),
            ("circle 46,0 4", "text left 46,0 3 0 A", "\"A\" is where a line of the text, between quotes, should be.".to_string()),
            ("circle 46,0 4", "text middle 46,0 3 0 \"A\"", "\"middle\" is where how the text is justified (left, centre or right) should be.".to_string()),
            ("circle 46,0 4", "hatch lines 45 0 0,0 loop 0,0 4,0 4,4", "a spacing of 0 is none: it has to be more than 0.".to_string()),
            ("circle 46,0 4", "hatch solid 0,0", "the hatch has no outline: it has one at least, each after \"loop\".".to_string()),
            ("circle 46,0 4", "hatch solid 0,0 loop 0,0 4,0 4,4 loop 1,1", "an outline of the hatch has 1 of its corners: it takes two at least.".to_string()),
            ("circle 46,0 4", "hatch solid 0,0 0,0 4,0 4,4", "\"0,0\" is where \"loop\" should be.".to_string()),
            ("circle 46,0 4", "hatch dots 0,0 loop 0,0 4,0 4,4", "\"dots\" is where \"solid\" or \"lines\" should be.".to_string()),
            ("circle 46,0 4", &format!("leader 46,0 {style} \"A\""), "the leader has 1 points: it has two or three.".to_string()),
            ("circle 46,0 4", &format!("leader 46,0 50,0 54,0 58,0 {style} \"A\""), "the leader has 4 points: it has two or three.".to_string()),
            ("circle 46,0 4", &format!("leader 46,0 50,0 {style} \"\""), "the note \"\": There is nothing to write: a text with no characters could not be seen or pointed at.".to_string()),
            ("circle 46,0 4", &format!("leader 46,0 50,0 {style}"), "the line ends where the note, between quotes, should be.".to_string()),
            ("circle 46,0 4", "leader 46,0 50,0 \"A\"", "the text \"A\" is where a point of the leader or \"style\" should be.".to_string()),
            ("circle 46,0 4", "dimension across 0,0 10,0 5,5 style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal", "\"across\" is where what the dimension measures (level, upright or aligned) should be.".to_string()),
            ("circle 46,0 4", "dimension level 0,0 10,0 5,5 style 0 arrow 3 text 0 gap 1 decimals 9 mm decimal", "text 0 cannot be in a dimension style: it has to be more than 0.".to_string()),
            ("circle 46,0 4", "radial radius 0,0 0 5,5 whole style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal", "a radius of 0 is none: it has to be more than 0.".to_string()),
            ("circle 46,0 4", "radial radius 0,0 4 5,5 half style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal", "\"half\" is where \"sweep\" or \"whole\" should be.".to_string()),
            ("circle 46,0 4", "angular 0,0 10,0 0,0 0,10 ahead sideways 5,5 style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal", "\"sideways\" is where \"back\" or \"ahead\" should be.".to_string()),
            // what an object is tied to
            ("tie 0 0 side 3 of 6", "tie 4 0 side 3 of 6", "a dimension has points 0 to 3 to attach, and no point 4.".to_string()),
            ("tie 0 0 side 3 of 6", "tie 0 0 side 3 of 6\n  tie 0 0 side 1 of 6", "point 0 of this dimension is attached already, on a line before.".to_string()),
            ("tie 0 0 side 3 of 6", "tie 0 0 middle", "\"middle\" is where what the point is on (end, corner, centre, round or side) should be.".to_string()),
            ("tie 0 0 side 3 of 6", "tie 0 0 side 3 6", "\"6\" is where \"of\" should be.".to_string()),
            ("tie 0 0 side 3 of 6", "tie 0 0 end third", "\"third\" is where \"second\" or \"first\" should be.".to_string()),
            ("settled same", "settled same\n  settled same", "the file has a \"settled\" line already.".to_string()),
            ("settled same", "settled circle 0,0 0", "a radius of 0 is none: it has to be more than 0.".to_string()),
            ("settled same", "settled", "the line ends where the kind of an object should be.".to_string()),
            ("settled same", "piece 0 0 forward", "a \"piece\" line follows the \"bound\" line of a hatch, and this object has none.".to_string()),
            ("settled same", "was 0 circle 46,0 4", "a \"was\" line follows the \"bound\" line of a hatch, and this object has none.".to_string()),
            ("bound 30,3 shut", "bound 30,3 shut\n  bound 30,3 shut", "the file has a \"bound\" line already.".to_string()),
            ("bound 30,3 shut", "bound 30,3 ajar", "\"ajar\" is where \"open\" or \"shut\" should be.".to_string()),
            ("piece 0 0 forward", "piece 0 0 sideways", "\"sideways\" is where \"forward\" or \"backward\" should be.".to_string()),
            ("was 1 circle 46,0 4", "was 1 circle 46,0", "the line ends where the radius should be.".to_string()),
            ("grip 1 0 0.875 circle 46,0 4", "grip 1 0 0.875 circle 46,0 4\n  grip 1 0 0.875 circle 46,0 4", "the file has a \"grip\" line already.".to_string()),
            ("grip 1 0 0.875 circle 46,0 4", "grip 1 0 circle 46,0 4", "\"circle\" is where how far along the side should be, and is not a number.".to_string()),
        ] {
            let (text, at) = with_line(&good, from, to);
            let at = if to.is_empty() { at } else { at + to.matches('\n').count() };
            if fault(&text) != said(at, &why) {
                wrong.push(format!("{from} -> {to}\n   got {:?}\n   not {:?}", fault(&text), said(at, &why)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // a line that belongs to an object, before there is one
        let (text, at) = with_line(&good, "object 0 ", "tie 0 0 end first");
        assert_eq!(fault(&text), said(at, "a \"tie\" line belongs to an object, and none comes before this one."));
        // the file itself has not been changed by all that, and still reads
        assert_eq!(bracket(), good);
    }

    /// What a file may have that `save` does not write, and reads the same
    /// with: line ends of another system, a mark at its beginning that
    /// some editors put there, spaces at the ends of lines and none at
    /// their beginnings, more than one space between words, empty lines.
    #[test]
    fn a_file_reads_the_same_with_other_line_ends_and_spaces() {
        let good = bracket();
        let d = Drawing::from_file_text(&good).unwrap();
        let other = [
            good.replace('\n', "\r\n"),
            format!("\u{feff}{good}"),
            good.replace('\n', "  \n"),
            good.replace("\n  ", "\n"),
            good.replace("\n  ", "\n      "),
            good.replace(" layer ", "   layer  "),
            good.replace("\nobject ", "\n\nobject "),
            format!("{good}\n\n   \n"),
            good.trim_end().to_string(),
        ];
        for text in other {
            assert_ne!(text, good);
            let read = Drawing::from_file_text(&text).unwrap_or_else(|fault| panic!("{fault}\n{text}"));
            assert_eq!(whole(&read), whole(&d), "{text}");
        }
    }

    /// Files damaged at random, 4000 of them: lines lost, doubled and out
    /// of order, the file cut anywhere, a word taken from elsewhere in it,
    /// a character changed, a number made another. Each is refused with a
    /// line and a reason or is a drawing, and never brings the program
    /// down; and one that is taken for a drawing is one the program can
    /// bring up to date, fit in the window, draw and save again.
    #[test]
    fn a_damaged_file_is_refused_or_is_a_drawing_that_can_be_drawn() {
        let mut bases = vec![bracket()];
        for name in ["dimstyle.cmd", "text.cmd", "properties.cmd", "dims-bracket.cmd", "hatch-scaled.cmd", "block-refused.cmd", "insert-refused.cmd"] {
            let script = example(name);
            let mut app = app_before(name, &script);
            play(&mut app, &script);
            bases.push(app.drawing.file_text());
        }
        let mut seed = 0x13198a2e03707344u64;
        let (mut refused, mut taken) = (0, 0);
        let mut canvas = Canvas::new(480, 320);
        for round in 0..4000 {
            let base = &bases[round % bases.len()];
            let mut lines: Vec<String> = base.lines().map(str::to_string).collect();
            let pick = |seed: &mut u64, below: usize| (random(seed) % below as u64) as usize;
            let at = pick(&mut seed, lines.len());
            let numbers = ["0", "-1", "1e300", "-0", "1e-300", "0.5", "7", "360", "NaN", "99999999999999999999"];
            match random(&mut seed) % 8 {
                0 => drop(lines.remove(at)),
                1 => lines.insert(at, lines[at].clone()),
                2 => {
                    let other = pick(&mut seed, lines.len());
                    lines.swap(at, other);
                }
                3 => {
                    // a word from somewhere else in the file in place of one here
                    let from = pick(&mut seed, lines.len());
                    let words: Vec<String> = lines[from].split(' ').map(str::to_string).collect();
                    let word = words[pick(&mut seed, words.len())].clone();
                    let mut here: Vec<String> = lines[at].split(' ').map(str::to_string).collect();
                    let nth = pick(&mut seed, here.len());
                    here[nth] = word;
                    lines[at] = here.join(" ");
                }
                4 => {
                    // one character made another
                    let chars: Vec<char> = lines[at].chars().collect();
                    if !chars.is_empty() {
                        let nth = pick(&mut seed, chars.len());
                        let to = ['0', '9', '-', ',', ' ', '"', '\\', 'e', '.', 'x', '#', '\u{d8}'][pick(&mut seed, 12)];
                        lines[at] = chars.iter().enumerate().map(|(i, c)| if i == nth { to } else { *c }).collect();
                    }
                }
                5 | 6 => {
                    // a number made another, whole or one coordinate of a point
                    let mut here: Vec<String> = lines[at].split(' ').map(str::to_string).collect();
                    let nth = pick(&mut seed, here.len());
                    let mut parts: Vec<String> = here[nth].split(',').map(str::to_string).collect();
                    let part = pick(&mut seed, parts.len());
                    parts[part] = numbers[pick(&mut seed, numbers.len())].to_string();
                    here[nth] = parts.join(",");
                    lines[at] = here.join(" ");
                }
                _ => {}
            }
            let mut text = lines.join("\n") + "\n";
            if random(&mut seed) % 8 == 0 {
                let mut cut = pick(&mut seed, text.len());
                while !text.is_char_boundary(cut) {
                    cut -= 1;
                }
                text.truncate(cut);
            }
            match Drawing::from_file_text(&text) {
                Err(fault) => {
                    assert!(fault.line >= 1 && fault.line <= text.lines().count().max(1), "{fault}\n{text}");
                    assert!(fault.why.ends_with('.') || fault.why.ends_with(lineweight_list()), "{fault}");
                    refused += 1;
                }
                Ok(read) => {
                    // What it is, it is to the letter: written again and read again it is the same.
                    let again = Drawing::from_file_text(&read.file_text()).unwrap_or_else(|fault| panic!("round {round}: {fault}\n{text}"));
                    assert_eq!(whole(&again), whole(&read), "round {round}");
                    let mut app = App::new(480, 320, 1);
                    app.drawing = read;
                    let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        for typed in ["zoom e", "select all", "list last", ""] {
                            app.handle(Event::Text(typed.to_string()));
                            app.handle(Event::Enter);
                        }
                        crate::render::render(&app, &mut canvas);
                    }));
                    assert!(drawn.is_ok(), "round {round}: this file was taken for a drawing, and could not be drawn:\n{text}");
                    assert!(Drawing::from_file_text(&app.drawing.file_text()).is_ok(), "round {round}:\n{text}");
                    taken += 1;
                }
            }
        }
        assert!(refused > 2000 && taken > 300, "{refused} refused, {taken} taken");
    }

    fn typed(app: &mut App, line: &str) {
        app.handle(Event::Text(line.to_string()));
        app.handle(Event::Enter);
    }

    fn errors(app: &App) -> Vec<&str> {
        app.commands.log.iter().filter(|line| line.kind == crate::commands::LogKind::Error).map(|line| line.text.as_str()).collect()
    }

    /// An empty folder under `target/` for the files of one test.
    fn folder(name: &str) -> String {
        let dir = format!("{}/target/tmp/unit-{name}", env!("CARGO_MANIFEST_DIR"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An opened drawing is not only the same to look at: it goes on as
    /// the one that was saved would have. Every example that is played
    /// after others is played twice, once straight on and once with the
    /// drawing saved and opened again in between, and after every line
    /// the two drawings are the same file and the two histories say the
    /// same: what follows a hole that is moved, what a dimension reads
    /// once its plate is stretched, what is refused.
    #[test]
    fn a_drawing_saved_and_opened_goes_on_as_the_one_that_was_not() {
        let dir = folder("goes-on");
        let mut followed = Vec::new();
        for (name, script) in examples() {
            if played_before(&name, &script).is_empty() {
                continue;
            }
            let mut straight = app_before(&name, &script);
            let mut opened = app_before(&name, &script);
            let path = format!("{dir}/{name}");
            typed(&mut opened, &format!("save {path}"));
            typed(&mut opened, &format!("open {path}"));
            assert_eq!(errors(&opened), errors(&straight), "{name}");
            assert_eq!(opened.drawing.file_text(), straight.drawing.file_text(), "{name}");
            // What is not in the file, and an `open` starts afresh: the
            // view goes back to where it was, and nothing is selected in
            // either.
            opened.view = straight.view;
            for app in [&mut straight, &mut opened] {
                app.handle(Event::Escape);
                app.handle(Event::Escape);
            }
            let said = (straight.commands.log.len(), opened.commands.log.len());
            for (number, line) in script.lines().enumerate() {
                for app in [&mut straight, &mut opened] {
                    for event in crate::script::parse_line(line).unwrap() {
                        app.handle(event);
                    }
                }
                assert_eq!(opened.drawing.file_text(), straight.drawing.file_text(), "{name}:{}", number + 1);
                let texts = |app: &App, from: usize| app.commands.log[from..].iter().map(|line| line.text.clone()).collect::<Vec<_>>();
                assert_eq!(texts(&opened, said.1), texts(&straight, said.0), "{name}:{}", number + 1);
            }
            followed.push(name);
        }
        assert!(followed.len() >= 18, "{followed:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Opened in a window that has seen nothing, a drawing is drawn as it
    /// was in the window it was saved from, to the pixel, with the panels
    /// its layers and styles bring; and it is seen whole in the area those
    /// panels leave, as `zoom extents` would show it.
    #[test]
    fn a_drawing_opened_in_a_new_window_is_drawn_as_it_was_and_seen_whole() {
        let dir = folder("drawn");
        for name in ["layers.cmd", "leader.cmd", "dimstyle.cmd", "text.cmd", "properties.cmd", "plate.cmd"] {
            let script = example(name);
            let mut was = app_before(name, &script);
            play(&mut was, &script);
            was.handle(Event::Escape);
            was.handle(Event::Escape);
            let path = format!("{dir}/{name}.mcad");
            save(&was.drawing, &path).unwrap();

            let mut now = App::new(1280, 800, 2);
            let empty = now.layout;
            typed(&mut now, &format!("open {path}"));
            assert!(errors(&now).is_empty(), "{name}: {:?}", errors(&now));
            assert_eq!(now.drawing.file_text(), was.drawing.file_text(), "{name}");
            assert_eq!(now.layout, was.layout, "{name}");
            // seen whole: what `zoom extents` shows, in the drawing area as it now is
            let fitted = (now.view.center, now.view.scale);
            let mut whole = now.view;
            whole.fit(now.drawing.bounds().unwrap(), crate::commands::FIT_MARGIN);
            assert_eq!(fitted, (whole.center, whole.scale), "{name}");
            typed(&mut now, "zoom e");
            assert_eq!(fitted, (now.view.center, now.view.scale), "{name}");
            assert_eq!(now.layout.drawing != empty.drawing, name != "plate.cmd", "{name}: a panel has taken some of the drawing area");

            // from where the other window looks at it, every pixel of the drawing area
            // and of the panels beside it is the same
            now.view = was.view;
            let (mut before, mut after) = (Canvas::new(1280, 800), Canvas::new(1280, 800));
            crate::render::render(&was, &mut before);
            crate::render::render(&now, &mut after);
            let rows = was.layout.drawing.y1 as usize * 1280;
            let differ = (0..rows).filter(|&i| before.px[i] != after.px[i]).count();
            assert_eq!(differ, 0, "{name}: {differ} pixels differ");
            assert!(before.px[..rows].iter().filter(|px| **px != before.px[0]).count() > 2000, "{name}: the picture is not blank");
        }
        // A line that goes on to move the view itself is left with the view it asked for.
        let path = format!("{dir}/layers.cmd.mcad");
        let mut app = App::new(1280, 800, 2);
        let mut wide = app.view;
        typed(&mut app, &format!("open {path} zoom 0.5"));
        wide.fit(app.drawing.bounds().unwrap(), crate::commands::FIT_MARGIN);
        assert_eq!(app.view.scale, wide.scale / 2.0);
        assert!(app.view.w < wide.w, "the layer panel has come");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn lineweight_list() -> &'static str {
        "2.11"
    }

    /// `save` and `open` on the disk: a file is written whole under its
    /// name with nothing left beside it, says whether it took the place of
    /// one, and comes back as the drawing it was; what cannot be written
    /// or read says why and leaves what was there.
    #[test]
    fn a_drawing_is_written_to_the_disk_whole_and_read_from_it() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/target/tmp/unit-file");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        let names = || {
            let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        };
        let d = Drawing::from_file_text(&bracket()).unwrap();
        let path = format!("{dir}/bracket.mcad");
        assert_eq!(save(&d, &path).unwrap(), false);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bracket());
        assert_eq!(names(), ["bracket.mcad"]);
        assert_eq!(whole(&open(&path).unwrap()), whole(&d));
        // over itself, and over a file with something else in it
        assert_eq!(save(&d, &path).unwrap(), true);
        let empty = Drawing::default();
        assert_eq!(save(&empty, &path).unwrap(), true);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), empty.file_text());
        assert_eq!(whole(&open(&path).unwrap()), whole(&{
            let mut stepped = Drawing::default();
            stepped.in_step();
            stepped
        }));
        assert_eq!(names(), ["bracket.mcad"]);
        // where it cannot be written: a folder that is not there, and a name a folder has
        assert!(save(&d, &format!("{dir}/none/bracket.mcad")).is_err());
        std::fs::create_dir(format!("{dir}/taken.mcad")).unwrap();
        assert!(save(&d, &format!("{dir}/taken.mcad")).is_err());
        assert_eq!(names(), ["bracket.mcad", "taken.mcad"]);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), empty.file_text());
        // what cannot be read: no such file, a folder, a file that is not text, one that is no drawing
        assert_eq!(open(&format!("{dir}/none.mcad")).err(), Some("No such file or directory (os error 2).".to_string()));
        assert!(open(&format!("{dir}/taken.mcad")).is_err());
        std::fs::write(format!("{dir}/picture.mcad"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        assert_eq!(open(&format!("{dir}/picture.mcad")).err(), Some("it is not text: a drawing file is text from its first line to its last.".to_string()));
        std::fs::write(format!("{dir}/script.mcad"), "line 0,0 100,0\n").unwrap();
        assert_eq!(
            open(&format!("{dir}/script.mcad")).err(),
            Some("line 1: the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing.".to_string())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
