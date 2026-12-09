//! Layers: what a group of objects is called, how it is drawn, and whether
//! it is shown, taken out of the drawing for now, or kept from being
//! changed.

use crate::linetype::LineType;
use crate::lineweight::Lineweight;

/// The name of the layer every drawing starts with. It is always there.
pub const FIRST: &str = "0";
/// The colour a new layer has: the white objects were always drawn in.
pub const WHITE: u32 = 0xf0f0f0;
/// The longest name a layer can have, in characters.
pub const NAME_MAX: usize = 16;

/// The colours that have names, as they are drawn on the dark background.
pub const COLORS: &[(&str, u32)] = &[
    ("white", WHITE),
    ("red", 0xff5050),
    ("yellow", 0xffe04a),
    ("green", 0x4cd964),
    ("cyan", 0x40e0e0),
    ("blue", 0x5a8cff),
    ("magenta", 0xe070e0),
    ("orange", 0xf07820),
    ("gray", 0x8c96a0),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    /// 0xRRGGBB.
    pub color: u32,
    /// How heavy the lines of its objects are, in millimetres.
    pub weight: Lineweight,
    /// How its objects' lines are broken into dashes, if they are.
    pub line_type: LineType,
    /// Shown. A layer that is off is not drawn and cannot be pointed at,
    /// but is still part of the drawing: `select all` and `zoom extents`
    /// count it.
    pub on: bool,
    /// Out of the drawing until it is thawed: not drawn, not pointed at,
    /// not selected by anything, not counted by `zoom extents`.
    pub frozen: bool,
    /// Seen and snapped to, but not selected or changed.
    pub locked: bool,
}

impl Layer {
    pub fn new(name: &str) -> Layer {
        Layer { name: name.to_string(), color: WHITE, weight: Lineweight::DEFAULT, line_type: LineType::Continuous, on: true, frozen: false, locked: false }
    }

    /// Whether its objects are on the screen.
    pub fn seen(&self) -> bool {
        self.on && !self.frozen
    }

    /// How it stands, as `layer` lists it: `on`, `off, frozen`, `on, locked`.
    pub fn state(&self) -> String {
        let mut text = if self.on { "on" } else { "off" }.to_string();
        if self.frozen {
            text += ", frozen";
        }
        if self.locked {
            text += ", locked";
        }
        text
    }
}

/// Why `name` cannot be the name of a layer, if it cannot.
pub fn name_fault(name: &str) -> Option<String> {
    let count = name.chars().count();
    if count > NAME_MAX {
        return Some(format!("\"{name}\" has {count} characters; a layer name has at most {NAME_MAX}."));
    }
    match name.chars().find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))) {
        Some(bad) => Some(format!("A layer name is made of letters, digits, - _ and . only; \"{name}\" has \"{bad}\" in it.")),
        None if name.is_empty() => Some("A layer needs a name.".to_string()),
        None => None,
    }
}

/// The colour a word names: one of `COLORS` (`grey` is `gray`), or
/// `#rrggbb`.
pub fn parse_color(word: &str) -> Option<u32> {
    let lower = word.to_ascii_lowercase();
    let lower = if lower == "grey" { "gray" } else { lower.as_str() };
    if let Some(&(_, rgb)) = COLORS.iter().find(|(name, _)| *name == lower) {
        return Some(rgb);
    }
    let hex = lower.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// A colour as it is listed: its name if it has one, else `#rrggbb`.
pub fn color_name(rgb: u32) -> String {
    match COLORS.iter().find(|(_, value)| *value == rgb) {
        Some((name, _)) => name.to_string(),
        None => format!("#{rgb:06x}"),
    }
}

/// Whether a colour would be lost against the background of the drawing
/// area: none of red, green and blue reaches a third of full.
pub fn too_dark(rgb: u32) -> bool {
    [rgb >> 16, rgb >> 8, rgb].iter().all(|channel| channel & 0xff < 0x55)
}

/// The names of the colours, for a prompt or a complaint.
pub fn color_names() -> String {
    COLORS.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_by_name_and_by_number() {
        assert_eq!(parse_color("white"), Some(WHITE));
        assert_eq!(parse_color("Yellow"), Some(0xffe04a));
        assert_eq!(parse_color("grey"), parse_color("gray"));
        assert_eq!(parse_color("#FF8000"), Some(0xff8000));
        assert_eq!(parse_color("#ff80"), None);
        assert_eq!(parse_color("#ff80zz"), None);
        assert_eq!(parse_color("ff8000"), None);
        assert_eq!(parse_color("puce"), None);
        assert_eq!(parse_color(""), None);
        // every named colour lists as its name and reads back; any other as its number
        for (name, rgb) in COLORS {
            assert_eq!(color_name(*rgb), *name);
            assert_eq!(parse_color(name), Some(*rgb));
            assert!(!too_dark(*rgb), "{name} would not show");
            assert!(color_names().contains(name));
        }
        assert_eq!(color_name(0x00ff80), "#00ff80");
        assert_eq!(parse_color(&color_name(0x0a0b0c)), Some(0x0a0b0c));
        // no two names for one colour, or the listing could not say which
        for (i, (_, a)) in COLORS.iter().enumerate() {
            assert!(COLORS[i + 1..].iter().all(|(_, b)| a != b));
        }
    }

    #[test]
    fn dark_colours_are_told_apart() {
        assert!(too_dark(0x000000));
        assert!(too_dark(0x15181c), "the background itself");
        assert!(too_dark(0x545454));
        assert!(!too_dark(0x550000));
        assert!(!too_dark(0x000055));
        assert!(!too_dark(0x005500));
    }

    #[test]
    fn names_are_checked() {
        for good in ["0", "OUTLINE", "hidden-2", "a_b.c", "ABCDEFGHIJKLMNOP"] {
            assert_eq!(name_fault(good), None, "{good}");
        }
        assert!(name_fault("").unwrap().contains("needs a name"));
        assert!(name_fault("*").unwrap().contains("\"*\""));
        assert!(name_fault("a,b").unwrap().contains("\",\""));
        assert!(name_fault("ABCDEFGHIJKLMNOPQ").unwrap().contains("17 characters"));
    }

    #[test]
    fn state_names_what_is_set() {
        let mut layer = Layer::new("A");
        assert_eq!((layer.state(), layer.seen()), ("on".to_string(), true));
        layer.locked = true;
        assert_eq!((layer.state(), layer.seen()), ("on, locked".to_string(), true));
        layer.frozen = true;
        assert_eq!((layer.state(), layer.seen()), ("on, frozen, locked".to_string(), false));
        layer.on = false;
        layer.frozen = false;
        layer.locked = false;
        assert_eq!((layer.state(), layer.seen()), ("off".to_string(), false));
    }
}
