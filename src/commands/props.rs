//! The `properties` command and the clicks of the properties panel: the
//! layer of the selected objects, a colour, a lineweight or a line type of
//! their own in place of their layer's, and a line type scale of their own
//! on top of the drawing's.
//!
//! `properties` acts on the selection, as `move` and `delete` do, and with
//! nothing selected asks for it first. It takes one thing to change and
//! its new value, then ends: `properties layer HIDDEN`, `properties color
//! red`, `properties lineweight bylayer`, `properties scale 0.5`. Typed alone it
//! says what the selection has of each and asks.

use super::{Active, Commands, objects};
use crate::coords::number;
use crate::drawing::Drawing;
use crate::geom::{fmt_exact, fmt_sig};
use crate::layer;
use crate::linetype::{self, LineType};
use crate::lineweight::{self, Fault, Lineweight};
use crate::props::{self, BYLAYER, Own, Prop, Summary, VARIES};
use crate::view::View;

/// What `properties` is asking for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask {
    /// Which of the five to change.
    Option,
    /// What it is to be.
    Value(Prop),
}

/// What a click in the properties panel is on, in the row of one property.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropClick {
    /// The arrowhead before the value: the choice before this one.
    Back,
    /// The arrowhead after it: the next choice.
    On,
    /// The value: ask for it at the command line.
    Value,
}

const OPTIONS: &str = "layer, color, type, lineweight, scale";

/// The value of the three that are a layer's unless an object has its
/// own, or a line type scale.
#[derive(Clone, Copy, PartialEq)]
enum Given {
    Color(Option<u32>),
    Type(Option<LineType>),
    Weight(Option<Lineweight>),
    Scale(f64),
}

impl Commands {
    pub(super) fn props_prompt(&self, ask: Ask) -> &'static str {
        match ask {
            Ask::Option => "properties - layer, color, type, lineweight or scale to change (Enter ends):",
            Ask::Value(Prop::Layer) => "properties layer - name of the layer the selected objects go on:",
            Ask::Value(Prop::Color) => {
                "properties color - bylayer, white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb:"
            }
            Ask::Value(Prop::Type) => "properties type - bylayer, continuous, hidden or center:",
            Ask::Value(Prop::Weight) => "properties lineweight - bylayer, or millimetres from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:",
            Ask::Value(Prop::Scale) => "properties scale - line type scale of the selected objects, more than 0 (1 for none of their own):",
        }
    }

    /// `properties` with something selected: alone it says what the
    /// selection has before it asks.
    pub(super) fn props_start(&mut self, drawing: &Drawing) -> Active {
        if !self.more_words {
            self.props_list(drawing);
        }
        Active::Props(Ask::Option)
    }

    /// What the selection has of each of the five: the one value, or how
    /// many objects have which.
    fn props_list(&mut self, drawing: &Drawing) {
        let summary = Summary::of(drawing, &self.selection);
        self.info(format!("Properties of the {} selected:", objects(summary.count)));
        for prop in Prop::ALL {
            let value = summary.value(prop, drawing);
            let more = if value == VARIES {
                // Each value there is, with how many objects have it, in the
                // order the objects are in.
                let mut seen: Vec<(String, usize)> = Vec::new();
                for &i in &self.selection {
                    let one = Summary::of(drawing, &[i]).value(prop, drawing);
                    match seen.iter_mut().find(|(text, _)| *text == one) {
                        Some((_, count)) => *count += 1,
                        None => seen.push((one, 1)),
                    }
                }
                let parts: Vec<String> = seen.iter().map(|(text, count)| format!("{text} on {count}")).collect();
                format!(" ({})", parts.join(", "))
            } else if prop == Prop::Scale {
                // What the dashes of the objects come to, with the drawing's scale.
                match (drawing.ltscale, number(&value)) {
                    (all, Some(own)) if all != 1.0 => {
                        format!(" (times the drawing's {}: {})", fmt_exact(all), fmt_sig(all * own, 6))
                    }
                    _ => String::new(),
                }
            } else {
                match summary.from_layer(prop) {
                    Some(given) => format!(" ({given})"),
                    None => String::new(),
                }
            };
            self.info(format!("  {}: {value}{more}", prop.name()));
        }
    }

    /// A click in the properties panel: the same as the line it stands
    /// for, typed at the empty prompt, as a click in the layer panel is. A
    /// command that was running is ended. With nothing selected there is
    /// nothing to change, and nothing happens.
    pub fn prop_click(&mut self, prop: Prop, click: PropClick, drawing: &mut Drawing, view: &mut View) {
        self.tidy(drawing);
        if self.selection.is_empty() {
            return;
        }
        let line = match click {
            PropClick::Value => format!("properties {}", prop.name()),
            // A step of a line type scale halves or doubles it.
            PropClick::Back | PropClick::On if prop == Prop::Scale => {
                let now = Summary::of(drawing, &self.selection).scale;
                let Some(next) = props::step_scale(now, click == PropClick::On) else { return };
                format!("properties scale {}", fmt_exact(next))
            }
            PropClick::Back | PropClick::On => {
                let forward = click == PropClick::On;
                let now = Summary::of(drawing, &self.selection).value(prop, drawing);
                // A lineweight is shown with its unit and typed without.
                let now = now.strip_suffix(" mm").unwrap_or(&now).to_string();
                let choices = props::choices(prop, drawing);
                let Some(next) = props::step(&choices, &now, forward) else { return };
                format!("properties {} {next}", prop.name())
            }
        };
        self.once = None;
        self.resume = None;
        if !matches!(self.active, Active::Idle) {
            self.info("*Cancel*");
            self.active = Active::Idle;
        }
        self.submit(&line, drawing, view);
    }

    /// One word for `properties`; false means it could not be used.
    pub(super) fn props_word(&mut self, ask: Ask, word: &str, drawing: &mut Drawing) -> bool {
        let lower = word.to_ascii_lowercase();
        let prop = match ask {
            Ask::Option => {
                let prop = match (Prop::named(word), lower.as_str()) {
                    (Some(prop), _) => prop,
                    (None, "list" | "ls" | "?") => {
                        self.props_list(drawing);
                        self.active = Active::Idle;
                        return true;
                    }
                    (None, _) => {
                        let complaint = format!("is not something properties changes. Type one of {OPTIONS}.");
                        return self.other_command_or(word, &complaint, drawing);
                    }
                };
                self.active = Active::Props(Ask::Value(prop));
                return true;
            }
            Ask::Value(prop) => prop,
        };
        self.tidy(drawing);
        if self.selection.is_empty() {
            self.active = Active::Idle;
            return self.refuse("Nothing is selected any more, so there is nothing to change.");
        }
        let by_layer = props::by_layer(word);
        let given = match prop {
            Prop::Layer => {
                let Some(place) = drawing.find_layer(word) else {
                    let names: Vec<&str> = drawing.layers.iter().map(|layer| layer.name.as_str()).collect();
                    let complaint = format!("is not the name of a layer. The layers are: {}.", names.join(", "));
                    return self.other_command_or(word, &complaint, drawing);
                };
                return self.put_selection(place, drawing);
            }
            Prop::Color if by_layer => Given::Color(None),
            Prop::Color => {
                let Some(rgb) = layer::parse_color(word) else {
                    let complaint =
                        format!("is not a color. Type {BYLAYER}, one of {}, or a number such as #ff8000.", layer::color_names());
                    return self.other_command_or(word, &complaint, drawing);
                };
                if layer::too_dark(rgb) {
                    return self.refuse(format!(
                        "{} would not show against the dark background of the drawing: one of its red, green and blue has to be 55 or more.",
                        layer::color_name(rgb)
                    ));
                }
                Given::Color(Some(rgb))
            }
            Prop::Type if by_layer => Given::Type(None),
            Prop::Type => match LineType::named(word) {
                Some(kind) => Given::Type(Some(kind)),
                None => {
                    let complaint = format!("is not a line type. Type {BYLAYER} or one of {}.", linetype::names());
                    return self.other_command_or(word, &complaint, drawing);
                }
            },
            Prop::Weight if by_layer => Given::Weight(None),
            Prop::Weight => match Lineweight::named(word) {
                Ok(weight) => Given::Weight(Some(weight)),
                Err(Fault::NotANumber) => {
                    let complaint =
                        format!("is not a lineweight. Type {BYLAYER} or one of these, in millimetres: {}.", lineweight::listed());
                    return self.other_command_or(word, &complaint, drawing);
                }
                Err(fault) => return self.refuse(lineweight::complaint(word, fault)),
            },
            Prop::Scale => match number(word) {
                Some(scale) if linetype::scale_allowed(scale) => Given::Scale(scale),
                Some(scale) => {
                    return self.refuse(format!(
                        "\"{word}\" cannot be the line type scale of an object: {}",
                        linetype::scale_rule(scale)
                    ));
                }
                None => {
                    let complaint = "is not a line type scale. Type a number more than 0, such as 0.5 or 2; 1 is the drawing's scale as it is.";
                    return self.other_command_or(word, complaint, drawing);
                }
            },
        };
        self.give(given, drawing);
        true
    }

    /// Gives every selected object `given` as its own, or with `None` in
    /// it hands that back to the layer (a line type scale of 1, to the
    /// drawing), says so and ends the command.
    fn give(&mut self, given: Given, drawing: &mut Drawing) {
        let count = self.selection.len();
        let mut had = 0;
        for &i in &self.selection {
            let was = drawing.own(i);
            let now = match given {
                Given::Color(color) => Own { color, ..was },
                Given::Type(line_type) => Own { line_type, ..was },
                Given::Weight(weight) => Own { weight, ..was },
                Given::Scale(scale) => was.scaled(scale),
            };
            had += (now == was) as usize;
            drawing.set_own(i, now);
        }
        let (what, value) = match given {
            Given::Color(color) => ("color", color.map(layer::color_name)),
            Given::Type(kind) => ("line type", kind.map(|kind| kind.name().to_string())),
            Given::Weight(weight) => ("lineweight", weight.map(Lineweight::text)),
            Given::Scale(scale) => ("line type scale", Some(scale).filter(|scale| *scale != 1.0).map(fmt_exact)),
        };
        let one = count == 1;
        let (its, layers) = if one { ("its", "its layer") } else { ("their", "their layers") };
        // A line type scale is not the layer's to give or to take back.
        let scale = matches!(given, Given::Scale(_));
        let whatever = if scale { format!("on top of the drawing's {}", fmt_exact(drawing.ltscale)) } else { format!("whatever {layers} {}", if one { "has" } else { "have" }) };
        let mut text = match (value, had == count) {
            (Some(value), true) => {
                format!("The {} selected {} {value} as {its} own {what} already.", objects(count), if one { "has" } else { "have" })
            }
            (Some(value), false) => {
                format!("{} now {} {value} as {its} own {what}, {whatever}.", objects(count), if one { "has" } else { "have" })
            }
            (None, true) if scale => {
                format!("The {} selected {} no {what} of {its} own already.", objects(count), if one { "has" } else { "have" })
            }
            (None, false) if scale => {
                format!("{} now {} no {what} of {its} own: only the drawing's.", objects(count), if one { "has" } else { "have" })
            }
            (None, true) => {
                format!("The {} selected {} {its} {what} from {layers} already.", objects(count), if one { "takes" } else { "take" })
            }
            (None, false) => format!("{} now {} {its} {what} from {layers} again.", objects(count), if one { "takes" } else { "take" }),
        };
        if had > 0 && had < count {
            text += &format!(" {had} of them did already.");
        }
        // A scale changes nothing that can be seen in a line that is not broken.
        if scale && self.selection.iter().all(|&i| drawing.look(i).line_type == LineType::Continuous) {
            text += if one { " Its line type is continuous, so it looks as it did." } else { " Their line types are continuous, so they look as they did." };
        }
        self.active = Active::Idle;
        self.info(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineweight::lw;
    use crate::commands::LogKind;
    use crate::props::Shared;

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    impl Bench {
        /// Layers A (red, 1 wide), B (green, 2 wide, hidden) and C (blue,
        /// locked), with level lines 1 and 2 on A at y = 0 and 10, 3 on B
        /// at y = 20 and 4 on C at y = 30, each from x = 0 to 50. A is the
        /// current layer and nothing is selected.
        fn new() -> Bench {
            let mut b = Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) };
            b.run(&["layer new A red 0.25", "layer new B green 0.5 hidden", "layer new C blue 0.25"]);
            b.run(&["layer set A", "line 0,0 50,0", "", "line 0,10 50,10", "", "layer set B", "line 0,20 50,20", ""]);
            b.run(&["layer set C", "line 0,30 50,30", "", "layer set A", "layer lock C"]);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
            b.c.log.clear();
            b
        }

        fn run(&mut self, lines: &[&str]) {
            for line in lines {
                self.c.submit(line, &mut self.d, &mut self.v);
                assert!(self.d.in_step_now(), "after {line}");
            }
        }

        /// What the lines print, without the echo of what was typed.
        fn answer(&mut self, lines: &[&str]) -> Vec<String> {
            let from = self.c.log.len();
            self.run(lines);
            self.c.log.iter().skip(from).filter(|l| l.kind != LogKind::Echo).map(|l| l.text.clone()).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }

        fn click(&mut self, prop: Prop, click: PropClick) -> Vec<String> {
            let from = self.c.log.len();
            self.c.prop_click(prop, click, &mut self.d, &mut self.v);
            self.c.log.iter().skip(from).map(|l| l.text.clone()).collect()
        }

        /// The layer of each object, and what it has of its own.
        fn filed(&self) -> Vec<(&str, String)> {
            (0..self.d.entities.len()).map(|i| (self.d.layer(i).name.as_str(), self.d.own(i).text())).collect()
        }
    }

    const RED: u32 = 0xff5050;

    #[test]
    fn properties_alone_says_what_the_selection_has() {
        let mut b = Bench::new();
        b.run(&["select 25,0"]);
        b.run(&[""]);
        assert_eq!(
            b.answer(&["properties"]),
            ["Properties of the 1 object selected:", "  layer: A", "  color: bylayer (red)", "  type: bylayer (continuous)", "  lineweight: bylayer (0.25 mm)", "  scale: 1"]
        );
        assert_eq!(b.c.prompt(), "properties - layer, color, type, lineweight or scale to change (Enter ends):");
        assert!(b.answer(&[""]).is_empty());
        assert_eq!(b.c.prompt(), "Command:");
        // Enter at the empty prompt does not bring it back
        b.run(&[""]);
        assert_ne!(b.c.prompt(), "properties - layer, color, type, lineweight or scale to change (Enter ends):");
        b.c.cancel();
        // two layers: what differs is listed with how many objects have it
        b.run(&["select 25,20", ""]);
        assert_eq!(
            b.answer(&["pr list"]),
            [
                "Properties of the 2 objects selected:",
                "  layer: varies (A on 1, B on 1)",
                "  color: bylayer",
                "  type: bylayer",
                "  lineweight: bylayer",
                "  scale: 1"
            ]
        );
        assert_eq!(b.c.prompt(), "Command:");
        // with its answer on the line, nothing is listed first
        assert_eq!(b.answer(&["properties lineweight 0.7"]), ["2 objects now have 0.70 mm as their own lineweight, whatever their layers have."]);
        assert_eq!(b.answer(&["props ?"])[4], "  lineweight: 0.70 mm");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn with_nothing_selected_properties_asks_what_to_change_first() {
        let mut b = Bench::new();
        b.run(&["properties"]);
        assert_eq!(b.c.prompt(), "properties - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        // a point on an object of a locked layer is refused, as in every other command
        assert_eq!(
            b.answer(&["25,30"]),
            ["Object 4 (line) is on layer C, which is locked: it can be seen and snapped to, but not selected or changed. \
              To change it, type layer unlock C first."]
        );
        assert_eq!(b.c.prompt(), "properties - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&["25,0", "r"]);
        assert_eq!(b.c.prompt(), "properties - remove objects: click, drag, or type w, c, all, last, a (Enter when done):");
        b.run(&["a", "w -1,-1 51,31"]);
        assert_eq!(b.c.selection(), [0, 1, 2], "the box leaves the locked line out");
        let said = b.answer(&[""]);
        assert_eq!(said[0], "Properties of the 3 objects selected:");
        assert_eq!(b.c.prompt(), "properties - layer, color, type, lineweight or scale to change (Enter ends):");
        assert_eq!(b.answer(&["color", "yellow"]), ["3 objects now have yellow as their own color, whatever their layers have."]);
        assert_eq!(b.c.prompt(), "Command:");
        // Enter with nothing chosen ends it
        b.run(&["select none", "properties"]);
        assert_eq!(b.answer(&[""]), ["Nothing is selected."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.errors().len(), 1);
    }

    #[test]
    fn an_object_gets_a_colour_a_line_type_and_a_lineweight_of_its_own_and_gives_them_back() {
        let mut b = Bench::new();
        b.run(&["select 25,0", ""]);
        // its own colour, the same as its layer's: it is its own all the same
        assert_eq!(b.answer(&["properties color red"]), ["1 object now has red as its own color, whatever its layer has."]);
        assert_eq!(b.d.own(0), Own { color: Some(RED), ..Own::default() });
        assert_eq!(b.answer(&["properties color red"]), ["The 1 object selected has red as its own color already."]);
        assert_eq!(b.answer(&["pr c #FF8000"]), ["1 object now has #ff8000 as its own color, whatever its layer has."]);
        assert_eq!(b.answer(&["pr colour grey"]), ["1 object now has gray as its own color, whatever its layer has."]);
        assert_eq!(b.answer(&["properties type hidden"]), ["1 object now has hidden as its own line type, whatever its layer has."]);
        assert_eq!(b.answer(&["properties linetype centre"]), ["1 object now has center as its own line type, whatever its layer has."]);
        assert_eq!(b.answer(&["properties lineweight 0.6"]), ["1 object now has 0.60 mm as its own lineweight, whatever its layer has."]);
        assert_eq!(b.answer(&["pr lw 0.60mm"]), ["The 1 object selected has 0.60 mm as its own lineweight already."]);
        assert_eq!(b.answer(&["properties width 0.6"]), ["The 1 object selected has 0.60 mm as its own lineweight already."]);
        assert_eq!(b.filed()[0], ("A", "color gray, lineweight 0.60 mm and line type center".to_string()));
        assert_eq!(b.d.look(0), crate::props::Look { color: 0x8c96a0, weight: lw(0.6), line_type: LineType::Center, scale: 1.0 });
        // the layer changes: the object does not
        b.run(&["layer color A cyan", "layer lineweight A 1.0", "layer type A hidden"]);
        assert_eq!(b.d.look(0), crate::props::Look { color: 0x8c96a0, weight: lw(0.6), line_type: LineType::Center, scale: 1.0 });
        assert_eq!(b.d.look(1), crate::props::Look { color: 0x40e0e0, weight: lw(1.0), line_type: LineType::Hidden, scale: 1.0 });
        // and back, one at a time
        assert_eq!(b.answer(&["properties color bylayer"]), ["1 object now takes its color from its layer again."]);
        assert_eq!(b.answer(&["properties color ByLayer"]), ["The 1 object selected takes its color from its layer already."]);
        assert_eq!(b.d.look(0).color, 0x40e0e0);
        assert_eq!(b.answer(&["properties type bylayer"]), ["1 object now takes its line type from its layer again."]);
        assert_eq!(b.answer(&["properties lineweight bylayer"]), ["1 object now takes its lineweight from its layer again."]);
        assert_eq!(b.d.own(0), Own::default());
        assert_eq!(b.d.look(0), b.d.look(1));
        // several at once, some of which have it already
        b.run(&["properties lineweight 0.7", "select 25,10", "select 25,20", ""]);
        assert_eq!(
            b.answer(&["properties lineweight 0.7"]),
            ["3 objects now have 0.70 mm as their own lineweight, whatever their layers have. 1 of them did already."]
        );
        b.run(&["select r 25,20", ""]);
        b.run(&["properties lineweight bylayer"]);
        assert_eq!(
            b.answer(&["properties lineweight bylayer"]),
            ["The 2 objects selected take their lineweight from their layers already."]
        );
        b.run(&["select 25,20", ""]);
        assert_eq!(
            b.answer(&["properties lineweight bylayer"]),
            ["3 objects now take their lineweight from their layers again. 2 of them did already."]
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(b.c.selection(), [0, 1, 2], "the selection is kept through it all");
    }

    #[test]
    fn a_value_that_is_none_is_refused_and_asked_for_again() {
        let mut b = Bench::new();
        b.run(&["select 25,0", ""]);
        let before = (b.d.filed(0), b.d.look(0));
        assert_eq!(
            b.answer(&["properties color puce"]),
            ["\"puce\" is not a color. Type bylayer, one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000."]
        );
        assert_eq!(b.c.prompt(), "properties color - bylayer, white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb:");
        assert_eq!(
            b.answer(&["#101010"]),
            ["#101010 would not show against the dark background of the drawing: one of its red, green and blue has to be 55 or more."]
        );
        assert_eq!(b.answer(&["#ff80"])[0], "\"#ff80\" is not a color. Type bylayer, one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000.");
        b.c.cancel();
        assert_eq!(
            b.answer(&["properties type dotted"]),
            ["\"dotted\" is not a line type. Type bylayer or one of continuous, hidden, center."]
        );
        assert_eq!(b.c.prompt(), "properties type - bylayer, continuous, hidden or center:");
        b.c.cancel();
        // a lineweight that is not on the list, a width in pixels as it used to be typed,
        // and a word
        let list = "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11";
        let not_listed = |word: &str| format!("\"{word}\" is not a lineweight. The lineweights are, in millimetres: {list}.");
        let pixels = |word: &str| format!("\"{word}\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}.");
        assert_eq!(b.answer(&["properties lineweight 0"]), [not_listed("0")]);
        assert_eq!(b.answer(&["9"]), [not_listed("9")]);
        assert_eq!(b.answer(&["-2"]), [not_listed("-2")]);
        assert_eq!(b.answer(&["0.45"]), [not_listed("0.45")]);
        assert_eq!(b.answer(&["3"]), [pixels("3")]);
        assert_eq!(b.answer(&["2"]), [format!("{} For 2 mm, type 2.00 or 2mm.", pixels("2"))]);
        assert_eq!(b.answer(&["properties width 1"]), [format!("{} For 1 mm, type 1.00 or 1mm.", pixels("1"))]);
        assert_eq!(
            b.answer(&["wide"]),
            [format!("\"wide\" is not a lineweight. Type bylayer or one of these, in millimetres: {list}.")]
        );
        assert_eq!(b.c.prompt(), "properties lineweight - bylayer, or millimetres from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:");
        b.c.cancel();
        assert_eq!(
            b.answer(&["properties paint red"]),
            ["\"paint\" is not something properties changes. Type one of layer, color, type, lineweight, scale."]
        );
        assert_eq!(b.c.prompt(), "properties - layer, color, type, lineweight or scale to change (Enter ends):");
        b.c.cancel();
        assert_eq!(b.answer(&["properties layer D"]), ["\"D\" is not the name of a layer. The layers are: 0, A, B, C."]);
        assert_eq!(b.c.prompt(), "properties layer - name of the layer the selected objects go on:");
        b.c.cancel();
        // nothing of it changed the object, and each was an error for a script to stop at
        assert_eq!((b.d.filed(0), b.d.look(0)), before);
        assert_eq!(b.errors().len(), 14);
        assert_eq!(b.c.selection(), [0]);
    }

    #[test]
    fn the_selection_goes_on_another_layer_but_not_on_a_locked_one() {
        let mut b = Bench::new();
        b.run(&["select 25,0", "25,10", ""]);
        // onto a locked layer: refused, and everything is as it was
        let refusal = "Layer C is locked, so nothing can be put on it. Unlock it first: layer unlock C.";
        assert_eq!(b.answer(&["properties layer C"]), [refusal]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["layer put C"]), [refusal], "layer put is the same thing");
        assert_eq!(b.filed().iter().map(|f| f.0).collect::<Vec<_>>(), ["A", "A", "B", "C"]);
        assert_eq!(b.c.selection(), [0, 1]);
        assert_eq!(b.errors().len(), 2);
        // onto another: they are drawn as that layer is
        assert_eq!(b.answer(&["properties layer B"]), ["2 objects put on layer B."]);
        assert_eq!(b.filed().iter().map(|f| f.0).collect::<Vec<_>>(), ["B", "B", "B", "C"]);
        assert_eq!(b.d.look(0), crate::props::Look { color: 0x4cd964, weight: lw(0.5), line_type: LineType::Hidden, scale: 1.0 });
        assert_eq!(b.answer(&["pr la b"]), ["The 2 objects selected are on layer B already."]);
        b.run(&["select 25,20", ""]);
        assert_eq!(b.answer(&["properties", "layer", "A"]).last().unwrap(), "3 objects put on layer A.");
        // what is an object's own goes with it
        b.run(&["properties color yellow", "properties layer 0"]);
        assert_eq!(b.filed()[0], ("0", "color yellow".to_string()));
        // unlocked, the layer takes them, and the one that was on it can be changed
        b.run(&["layer unlock C"]);
        assert_eq!(b.answer(&["properties layer C"]), ["3 objects put on layer C."]);
        b.run(&["select 25,30", ""]);
        assert_eq!(b.answer(&["properties layer C"]), ["The 4 objects selected are on layer C already."]);
        assert_eq!(b.answer(&["properties layer A", "select r 25,30", "", "properties layer B", "select 25,30", ""]).len(), 4);
        assert_eq!(b.answer(&["properties layer A"]), ["4 objects put on layer A; 1 of them was on it already."]);
        b.run(&["properties layer C"]);
        // locked again with them selected: they are let go of, and there is nothing to change
        b.run(&["layer lock C"]);
        assert_eq!(b.c.selection(), [] as [usize; 0]);
        b.run(&["properties"]);
        assert_eq!(b.c.prompt(), "properties - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
    }

    #[test]
    fn an_object_gets_a_line_type_scale_of_its_own_and_gives_it_back() {
        let mut b = Bench::new();
        // the line on B, which is hidden
        b.run(&["select 25,20", ""]);
        assert_eq!(b.answer(&["properties scale 0.5"]), ["1 object now has 0.5 as its own line type scale, on top of the drawing's 1."]);
        assert_eq!((b.d.own(2).scale, b.d.look(2).scale), (Some(0.5), 0.5));
        assert_eq!(b.filed()[2], ("B", "line type scale 0.5".to_string()));
        assert_eq!(b.answer(&["pr s 0.5"]), ["The 1 object selected has 0.5 as its own line type scale already."]);
        // on top of the drawing's: the two multiply
        b.run(&["ltscale 4"]);
        assert_eq!(b.d.look(2).scale, 2.0);
        assert_eq!(b.answer(&["pr sc 3"]), ["1 object now has 3 as its own line type scale, on top of the drawing's 4."]);
        assert_eq!(b.answer(&["properties"])[5], "  scale: 3 (times the drawing's 4: 12)");
        b.run(&[""]);
        // 1 is none of its own
        assert_eq!(b.answer(&["properties scale 1"]), ["1 object now has no line type scale of its own: only the drawing's."]);
        assert_eq!((b.d.own(2), b.d.look(2).scale), (Own::default(), 4.0));
        assert_eq!(b.answer(&["properties scale 1"]), ["The 1 object selected has no line type scale of its own already."]);
        // asked for: the prompt says what is wanted
        b.run(&["properties scale"]);
        assert_eq!(b.c.prompt(), "properties scale - line type scale of the selected objects, more than 0 (1 for none of their own):");
        b.run(&["2"]);
        assert_eq!((b.c.prompt(), b.d.own(2).scale), ("Command:", Some(2.0)));
        // several, one of which has it already; lines that are not broken look as they did
        b.run(&["select 25,0", ""]);
        assert_eq!(
            b.answer(&["properties scale 2"]),
            ["2 objects now have 2 as their own line type scale, on top of the drawing's 4. 1 of them did already."]
        );
        b.run(&["select r 25,20", ""]);
        assert_eq!(
            b.answer(&["properties scale 0.25"]),
            ["1 object now has 0.25 as its own line type scale, on top of the drawing's 4. Its line type is continuous, so it looks as it did."]
        );
        assert_eq!(b.answer(&["properties list"])[5], "  scale: 0.25 (times the drawing's 4: 1)");
        // a copy takes it along
        b.run(&["copy 0,0 0,5"]);
        assert_eq!(b.d.own(4).scale, Some(0.25));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_line_type_scale_of_nothing_or_less_is_refused() {
        let mut b = Bench::new();
        b.run(&["select 25,20", "", "properties scale 0.5"]);
        let asking = "properties scale - line type scale of the selected objects, more than 0 (1 for none of their own):";
        for (word, why) in [
            ("0", "\"0\" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2."),
            ("-2", "\"-2\" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2."),
            ("-0", "\"-0\" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2."),
            ("1e-7", "\"1e-7\" cannot be the line type scale of an object: it has to be from 0.000001 to 1000000."),
            ("2000000", "\"2000000\" cannot be the line type scale of an object: it has to be from 0.000001 to 1000000."),
            ("big", "\"big\" is not a line type scale. Type a number more than 0, such as 0.5 or 2; 1 is the drawing's scale as it is."),
            ("bylayer", "\"bylayer\" is not a line type scale. Type a number more than 0, such as 0.5 or 2; 1 is the drawing's scale as it is."),
        ] {
            assert_eq!(b.answer(&[&format!("properties scale {word}")]), [why]);
            assert_eq!(b.c.prompt(), asking, "asked again after {word}");
            b.c.cancel();
            assert_eq!(b.d.own(2).scale, Some(0.5), "as it was after {word}");
        }
        assert_eq!(b.errors().len(), 7);
        // the same for the drawing's
        let asking = "ltscale - line type scale of the drawing, a number more than 0 such as 0.5 or 2:";
        b.run(&["ltscale 3"]);
        for (word, why) in [
            ("0", "\"0\" cannot be the line type scale: it has to be more than 0. Type a number such as 0.5 or 2."),
            ("-1", "\"-1\" cannot be the line type scale: it has to be more than 0. Type a number such as 0.5 or 2."),
            ("1e9", "\"1e9\" cannot be the line type scale: it has to be from 0.000001 to 1000000."),
            ("twice", "\"twice\" is not a line type scale. Type a number more than 0, such as 0.5 or 2."),
            ("on", "\"on\" is not a line type scale. Type a number more than 0, such as 0.5 or 2."),
        ] {
            assert_eq!(b.answer(&[&format!("ltscale {word}")]), [why]);
            assert_eq!(b.c.prompt(), asking, "asked again after {word}");
            b.c.cancel();
            assert_eq!(b.d.ltscale, 3.0, "as it was after {word}");
        }
        assert_eq!(b.errors().len(), 12);
    }

    #[test]
    fn ltscale_sets_the_line_type_scale_of_the_drawing() {
        let mut b = Bench::new();
        assert_eq!(b.d.ltscale, 1.0);
        // alone it says how it stands, and asks
        assert_eq!(
            b.answer(&["ltscale"]),
            ["Line type scale 1: the dashes of a hidden line are about 6 drawing units long and its gaps about 3."]
        );
        assert_eq!(b.c.prompt(), "ltscale - line type scale of the drawing, a number more than 0 such as 0.5 or 2:");
        assert_eq!(
            b.answer(&["2"]),
            ["Line type scale 2 (it was 1): the dashes of a hidden line are about 12 drawing units long and its gaps about 6."]
        );
        assert_eq!((b.d.ltscale, b.c.prompt()), (2.0, "Command:"));
        // Enter keeps it; with its answer on the line, only how it stands after
        assert_eq!(b.answer(&["ltscale", ""]).len(), 1);
        assert_eq!(b.d.ltscale, 2.0);
        assert_eq!(
            b.answer(&["lts 0.25"]),
            ["Line type scale 0.25 (it was 2): the dashes of a hidden line are about 1.5 drawing units long and its gaps about 0.75."]
        );
        assert_eq!(
            b.answer(&["ltscale 0.25"]),
            ["Line type scale 0.25 as before: the dashes of a hidden line are about 1.5 drawing units long and its gaps about 0.75."]
        );
        // every object is drawn at it, on whatever layer, and a new one too
        b.run(&["line 0,40 50,40", ""]);
        assert!((0..5).all(|i| b.d.look(i).scale == 0.25));
        // typed while another command runs, that command carries on; Enter does not repeat it
        b.run(&["line 0,50 50,50", "ltscale 1"]);
        assert_eq!((b.d.ltscale, b.c.prompt()), (1.0, "line - next point (or undo):"));
        b.run(&["", ""]);
        assert_eq!(b.c.prompt(), "line - first point:");
        b.c.cancel();
        // list says how the dashes of a broken line lie, and nothing of one that is whole
        assert_eq!(
            b.answer(&["list 25,20", ""])[1],
            "  line type hidden at scale 1: 6 dashes of 5.88, gaps of 2.94; drawn unbroken when zoomed out below 0.68 px/unit"
        );
        assert_eq!(b.answer(&["list 25,0", ""]).len(), 1);
        b.run(&["ltscale 20"]);
        assert_eq!(b.answer(&["list 25,20", ""])[1], "  line type hidden at scale 20: too short for a round of it, so drawn unbroken");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn lwdisplay_shows_lineweights_or_draws_every_line_thin() {
        let mut b = Bench::new();
        let shown = "Lineweights shown: a line is drawn 4 pixels wide for each millimetre of its lineweight, and never under 1.";
        let thin = "Lineweights not shown: every line is drawn 1 pixel wide, whatever its lineweight is.";
        // shown in a new drawing: four pixels to the millimetre, and nothing under one
        assert!(b.c.lineweights);
        assert_eq!([0.13, 0.25, 0.5, 2.0].map(|mm| b.c.drawn_width(lw(mm))), [1.0, 1.0, 2.0, 8.0]);
        // alone it says how it stands, and asks
        assert_eq!(b.answer(&["lwdisplay"]), [shown]);
        assert_eq!(b.c.prompt(), "lwdisplay - on to draw lines as wide as their lineweights say, off to draw them all thin:");
        assert_eq!(b.answer(&["off"]), [thin]);
        assert_eq!((b.c.lineweights, b.c.prompt()), (false, "Command:"));
        assert_eq!([0.13, 0.25, 0.5, 2.0].map(|mm| b.c.drawn_width(lw(mm))), [1.0; 4]);
        // nothing of the drawing is changed by it
        assert_eq!((b.d.layers[1].weight, b.d.layers[2].weight), (lw(0.25), lw(0.5)));
        assert_eq!(b.answer(&["layer list"])[3], "  B: green, 0.50 mm, hidden, on, 1 object");
        assert_eq!(b.answer(&["lwt on"]), [shown]);
        assert_eq!(b.answer(&["lwdisplay on"]), [shown]);
        // Enter keeps it; a word that is neither is refused and asked for again
        assert_eq!(b.answer(&["lwdisplay", ""]), [shown]);
        assert_eq!(b.answer(&["lwdisplay thin"]), ["\"thin\" is not on or off."]);
        assert_eq!(b.c.prompt(), "lwdisplay - on to draw lines as wide as their lineweights say, off to draw them all thin:");
        b.c.cancel();
        assert!(b.c.lineweights);
        // typed while another command runs, that command carries on
        b.run(&["line 0,50 50,50", "lwdisplay off"]);
        assert_eq!((b.c.lineweights, b.c.prompt()), (false, "line - next point (or undo):"));
        b.c.cancel();
        b.run(&["lwdisplay on"]);
        // a heavy dashed line is drawn whole from nearer than a light one, as wide as it is
        // drawn: 2 mm is 8 pixels, and its gaps have to be 4
        b.run(&["layer lineweight B 2.0"]);
        assert!(b.answer(&["list 25,20", ""])[1].ends_with("drawn unbroken when zoomed out below 1.36 px/unit"));
        b.run(&["lwdisplay off"]);
        assert!(b.answer(&["list 25,20", ""])[1].ends_with("drawn unbroken when zoomed out below 0.68 px/unit"));
        assert_eq!(b.errors().len(), 1);
    }

    #[test]
    fn a_layer_locked_while_properties_asks_leaves_nothing_to_change() {
        let mut b = Bench::new();
        b.run(&["select 25,0", "", "properties color"]);
        assert_eq!(b.c.prompt(), "properties color - bylayer, white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb:");
        // the panel can lock a layer under a command; the typed line `layer lock` ends this one,
        // so the way to get here is a layer changed straight in the drawing
        b.d.layers[1].locked = true;
        assert_eq!(b.answer(&["red"]), ["Nothing is selected any more, so there is nothing to change."]);
        assert_eq!(b.d.own(0), Own::default());
        assert_eq!(b.c.prompt(), "Command:");
    }

    #[test]
    fn a_click_in_the_panel_is_the_line_it_stands_for() {
        let mut b = Bench::new();
        // nothing selected: nothing happens
        assert!(b.click(Prop::Color, PropClick::On).is_empty());
        assert!(b.click(Prop::Layer, PropClick::Value).is_empty());
        b.run(&["select 25,0", ""]);
        b.c.log.clear();
        // on from bylayer: the first colour; back from it: bylayer; back again: the last
        assert_eq!(
            b.click(Prop::Color, PropClick::On),
            ["Command: properties color white", "1 object now has white as its own color, whatever its layer has."]
        );
        assert_eq!(b.click(Prop::Color, PropClick::On)[0], "Command: properties color red");
        assert_eq!(b.click(Prop::Color, PropClick::Back)[0], "Command: properties color white");
        assert_eq!(b.click(Prop::Color, PropClick::Back)[0], "Command: properties color bylayer");
        assert_eq!(b.click(Prop::Color, PropClick::Back)[0], "Command: properties color gray");
        assert_eq!(b.click(Prop::Color, PropClick::On)[0], "Command: properties color bylayer");
        assert_eq!(b.click(Prop::Type, PropClick::On)[0], "Command: properties type continuous");
        assert_eq!(b.click(Prop::Type, PropClick::On)[0], "Command: properties type hidden");
        assert_eq!(b.click(Prop::Type, PropClick::Back)[0], "Command: properties type continuous");
        assert_eq!(b.click(Prop::Weight, PropClick::Back)[0], "Command: properties lineweight 2.11");
        assert_eq!(b.click(Prop::Weight, PropClick::On)[0], "Command: properties lineweight bylayer");
        assert_eq!(
            b.click(Prop::Weight, PropClick::On),
            ["Command: properties lineweight 0.13", "1 object now has 0.13 mm as its own lineweight, whatever its layer has."]
        );
        assert_eq!(b.click(Prop::Weight, PropClick::On)[0], "Command: properties lineweight 0.15");
        // a line type scale is doubled and halved, and stops at the most it can be
        assert_eq!(b.click(Prop::Scale, PropClick::On)[0], "Command: properties scale 2");
        assert_eq!(b.click(Prop::Scale, PropClick::On)[0], "Command: properties scale 4");
        assert_eq!(b.click(Prop::Scale, PropClick::Back)[0], "Command: properties scale 2");
        assert_eq!(b.click(Prop::Scale, PropClick::Back)[0], "Command: properties scale 1");
        assert_eq!(b.click(Prop::Scale, PropClick::Back)[0], "Command: properties scale 0.5");
        assert_eq!(b.d.own(0).scale, Some(0.5));
        b.run(&["properties scale 1000000"]);
        assert!(b.click(Prop::Scale, PropClick::On).is_empty());
        assert_eq!(b.click(Prop::Scale, PropClick::Back)[0], "Command: properties scale 500000");
        b.run(&["properties scale 1"]);
        // from a lineweight in the middle of the list: the next heavier, the next lighter
        b.run(&["properties lineweight 0.6"]);
        assert_eq!(b.click(Prop::Weight, PropClick::On)[0], "Command: properties lineweight 0.70");
        b.run(&["properties lineweight 0.6"]);
        assert_eq!(b.click(Prop::Weight, PropClick::Back)[0], "Command: properties lineweight 0.53");
        // layers: round those an object can be put on, which passes over the locked C
        assert_eq!(b.click(Prop::Layer, PropClick::On), ["Command: properties layer B", "1 object put on layer B."]);
        assert_eq!(b.click(Prop::Layer, PropClick::On)[0], "Command: properties layer 0");
        assert_eq!(b.click(Prop::Layer, PropClick::On)[0], "Command: properties layer A");
        assert_eq!(b.click(Prop::Layer, PropClick::Back)[0], "Command: properties layer 0");
        assert_eq!(b.d.layer(0).name, "0");
        // from what varies: the first of the choices, or the last
        b.run(&["select 25,10", ""]);
        assert_eq!(Summary::of(&b.d, b.c.selection()).layer, Shared::Varies);
        assert_eq!(b.click(Prop::Layer, PropClick::Back)[0], "Command: properties layer B");
        b.run(&["properties color red", "select r 25,10", "", "properties color bylayer", "select 25,10", ""]);
        assert_eq!(b.click(Prop::Color, PropClick::On)[0], "Command: properties color bylayer");
        // the value itself: the question is asked at the command line
        assert_eq!(b.click(Prop::Weight, PropClick::Value), ["Command: properties lineweight"]);
        assert_eq!(b.c.prompt(), "properties lineweight - bylayer, or millimetres from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:");
        // a click while a command runs ends it first, as Escape does
        assert_eq!(b.click(Prop::Type, PropClick::Value), ["*Cancel*", "Command: properties type"]);
        assert_eq!(b.c.prompt(), "properties type - bylayer, continuous, hidden or center:");
        b.run(&["center"]);
        assert_eq!(b.c.selection(), [0, 1]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn what_an_edit_makes_has_what_its_original_has_of_its_own() {
        let mut b = Bench::new();
        b.run(&["select 25,0", "", "properties color yellow", "properties lineweight 0.7"]);
        let own = Own { color: Some(0xffe04a), weight: Some(lw(0.7)), ..Own::default() };
        // a copy, an array, an offset
        b.run(&["copy 0,0 0,100"]);
        assert_eq!(b.d.filed(4), (1, own));
        b.run(&["array r 1 2 200"]);
        assert_eq!(b.d.filed(5), (1, own));
        b.run(&["select none", "offset 5 25,0 25,-9", ""]);
        assert_eq!(b.d.filed(6), (1, own));
        // the piece beyond a break
        b.run(&["break 25,0 20,0 30,0", ""]);
        assert_eq!((b.d.filed(0), b.d.filed(7)), ((1, own), (1, own)));
        // the object beside it on the same layer has nothing of its own, and nor has its copy
        b.run(&["select 25,10", "", "copy 0,0 0,200"]);
        assert_eq!(b.d.filed(8), (1, Own::default()));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // a corner between two objects: what both have the same
        let mut b = Bench::new();
        b.run(&["layer set A", "line 100,0 150,0", "", "line 150,5 150,50", ""]);
        b.run(&["select 125,0", "", "properties color yellow", "properties lineweight 0.7"]);
        b.run(&["select 150,25", "", "select r 125,0", "", "properties color yellow", "select none"]);
        b.run(&["fillet 5 125,0 150,25", ""]);
        assert_eq!(b.d.filed(6), (1, Own { color: Some(0xffe04a), ..Own::default() }));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }
}
