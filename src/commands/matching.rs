//! The `match` command (`matchprop`, `ma`): one object's layer, and what it has of its
//! own in place of its layer's, given to other objects.
//!
//! The first object pointed at is the source, and each one after it takes
//! the source's layer, colour, line type, lineweight and line type scale
//! as the source has them: `bylayer` where the source takes its layer's.
//! `only` and the names of some of the five leaves the rest of each object
//! as it is. The source is only read, so it can be on a locked layer; an
//! object that is to be changed cannot.

use super::{Active, Commands};
use crate::coords::parse_point;
use crate::drawing::Drawing;
use crate::geom::{Point, fmt_point, fmt_sig};
use crate::props::{Own, Prop, Summary};
use crate::select;

/// Which of the five an object takes from the source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Which([bool; 5]);

impl Which {
    pub(super) const ALL: Which = Which([true; 5]);
    const NONE: Which = Which([false; 5]);

    fn has(self, prop: Prop) -> bool {
        self.0[prop as usize]
    }

    fn with(mut self, prop: Prop) -> Which {
        self.0[prop as usize] = true;
        self
    }

    /// Those it has, in the order they are always listed in.
    fn props(self) -> impl Iterator<Item = Prop> {
        Prop::ALL.into_iter().filter(move |&prop| self.has(prop))
    }

    /// `color, line type`.
    fn names(self) -> String {
        self.props().map(called).collect::<Vec<_>>().join(", ")
    }
}

/// What a property is called in a sentence.
fn called(prop: Prop) -> &'static str {
    match prop {
        Prop::Layer => "layer",
        Prop::Color => "color",
        Prop::Type => "line type",
        Prop::Weight => "lineweight",
        Prop::Scale => "line type scale",
    }
}

/// How far `match` has got.
#[derive(Debug, PartialEq)]
pub(super) struct Matching {
    /// The object the others are made like, by its place in the drawing.
    source: Option<usize>,
    /// What they take from it.
    which: Which,
    /// After `only`: what has been named so far, while more may follow.
    /// With `asked`, `only` was typed alone and the names are asked for,
    /// on as many lines as it takes, until Enter; without, they are the
    /// words that follow it on its line.
    naming: Option<(Which, bool)>,
    /// The objects this run of the command has changed, oldest first, each
    /// with its layer and what it had of its own before.
    done: Vec<(usize, (usize, Own))>,
}

impl Matching {
    pub(super) fn new() -> Matching {
        Matching { source: None, which: Which::ALL, naming: None, done: Vec::new() }
    }

    pub(super) fn prompt(&self) -> &'static str {
        match (self.naming, self.source, self.done.is_empty()) {
            (Some(_), ..) => "match only - what to copy: layer, color, type, lineweight, scale (Enter when done):",
            (None, None, _) => "match - click the object to copy from (or type a point on it; only and what to copy):",
            (None, Some(_), true) => "match - click an object to make like it (or type a point on it; only and what to copy, all; Enter ends):",
            (None, Some(_), false) => {
                "match - click an object to make like it (or type a point on it; only and what to copy, all, undo; Enter ends):"
            }
        }
    }

    /// The source, to show marked while the others are pointed at.
    pub(super) fn source(&self) -> Option<usize> {
        self.source
    }
}

impl Commands {
    /// What `match` has so far of the three things that are asked for
    /// in words: the source, what is copied, and what `only` has named.
    fn matching(&self) -> Option<(Option<usize>, Which, Option<(Which, bool)>)> {
        match &self.active {
            Active::Match(matching) => Some((matching.source, matching.which, matching.naming)),
            _ => None,
        }
    }

    fn matching_mut(&mut self) -> Option<&mut Matching> {
        match &mut self.active {
            Active::Match(matching) => Some(matching),
            _ => None,
        }
    }

    /// The end of the list after `only`: from now on those are copied.
    fn match_named(&mut self, named: Which) {
        if let Some(matching) = self.matching_mut() {
            matching.which = named;
            matching.naming = None;
        }
        self.info(if named == Which::ALL {
            format!("Copying everything: {}.", named.names())
        } else {
            format!("Copying only: {}. The rest of each object stays as it is.", named.names())
        });
    }

    /// Enter while `match` asks: the end of a list after `only`, or
    /// of the command.
    pub(super) fn match_enter(&mut self) {
        match self.matching() {
            Some((_, which, Some((named, _)))) => {
                if named == Which::NONE {
                    if let Some(matching) = self.matching_mut() {
                        matching.naming = None;
                    }
                    self.info(format!("Nothing was named, so what is copied is as it was: {}.", which.names()));
                } else {
                    self.match_named(named);
                }
            }
            _ => self.active = Active::Idle,
        }
    }

    /// One word for `match`; false means it could not be used.
    pub(super) fn match_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        let Some((source, _, naming)) = self.matching() else { return false };
        let lower = word.to_ascii_lowercase();
        if let Some((named, asked)) = naming {
            match Prop::named(word) {
                Some(prop) => {
                    let named = named.with(prop);
                    if let Some(matching) = self.matching_mut() {
                        matching.naming = Some((named, asked));
                    }
                    // Typed after `only` on its line, the list ends with the line.
                    if !asked && !self.more_words {
                        self.match_named(named);
                    }
                    return true;
                }
                None if named == Which::NONE && matches!(lower.as_str(), "all" | "everything") => {
                    self.match_named(Which::ALL);
                    return true;
                }
                None if named == Which::NONE => {
                    let complaint = "is not something to copy. After only, type one or more of layer, color, type, lineweight, scale.";
                    return self.other_command_or(word, complaint, drawing);
                }
                // The first word that names none of the five ends the list
                // and is read for what it is.
                None => self.match_named(named),
            }
        }
        match lower.as_str() {
            "only" | "o" => {
                let asked = !self.more_words;
                if let Some(matching) = self.matching_mut() {
                    matching.naming = Some((Which::NONE, asked));
                }
                true
            }
            "all" | "everything" => {
                self.match_named(Which::ALL);
                true
            }
            "u" | "undo" if source.is_some() => self.match_undo(drawing),
            _ => match parse_point(word) {
                // A typed point means the object nearest to it, however
                // far, as it does for `select`.
                Some(entry) => {
                    let p = entry.resolve(self.last_point);
                    match select::nearest(drawing, p) {
                        Some((index, apart)) => self.match_object(index, Some((p, apart)), drawing),
                        None => self.refuse("Nothing that is drawn can be seen, so there is no object there."),
                    }
                }
                None => {
                    let complaint = match source {
                        None => "is not an object to copy from. Click one, or type a point on it such as 10,20, or only and what to copy.",
                        Some(_) => "is not an object to make like it. Click one, or type a point on it such as 10,20, or only, all or undo.",
                    };
                    self.other_command_or(word, complaint, drawing)
                }
            },
        }
    }

    /// A click with the mouse at `p` while `match` asks for an object.
    pub(super) fn match_click(&mut self, p: Point, reach: f64, drawing: &mut Drawing) {
        // A click in the middle of a list after `only` ends the list.
        if let Some((_, _, Some((named, _)))) = self.matching() {
            if named == Which::NONE {
                if let Some(matching) = self.matching_mut() {
                    matching.naming = None;
                }
            } else {
                self.match_named(named);
            }
        }
        self.echo(&fmt_point(p));
        match drawing.pick(p, reach) {
            Some(index) => {
                self.match_object(index, None, drawing);
            }
            None => self.info("Nothing there."),
        }
    }

    /// `Object 3 (line)`, or for a typed point that is off it by `apart`,
    /// `Object 3 (line), 2 from 25,18,`.
    fn match_names(index: usize, off: Option<(Point, f64)>, drawing: &Drawing) -> String {
        let mut what = format!("Object {} ({})", index + 1, select::kind(&drawing.entities[index]));
        if let Some((p, apart)) = off.filter(|(_, apart)| *apart > 0.0) {
            what += &format!(", {} from {},", fmt_sig(apart, 6), fmt_point(p));
        }
        what
    }

    /// An object pointed at: the source if there is none yet, and after
    /// that one to make like it.
    fn match_object(&mut self, index: usize, off: Option<(Point, f64)>, drawing: &mut Drawing) -> bool {
        let Some((source, which, _)) = self.matching() else { return false };
        let what = Commands::match_names(index, off, drawing);
        let Some(source) = source else {
            // Everything it has, whatever is copied: `bylayer` with what
            // the layer gives where it has nothing of its own.
            let summary = Summary::of(drawing, &[index]);
            let has: Vec<String> = Prop::ALL
                .iter()
                .map(|&prop| match summary.from_layer(prop) {
                    Some(given) => format!("{} {} ({given})", called(prop), summary.value(prop, drawing)),
                    None => format!("{} {}", called(prop), summary.value(prop, drawing)),
                })
                .collect();
            let layer = drawing.layer(index);
            let mut text = format!("{what} is the one to copy from: {}.", has.join(", "));
            if layer.locked && which.has(Prop::Layer) {
                text += &format!(
                    " Layer {} is locked: what is put on it cannot be selected or changed until layer unlock {}.",
                    layer.name, layer.name
                );
            }
            self.info(text);
            if let Some(matching) = self.matching_mut() {
                matching.source = Some(index);
            }
            return true;
        };
        if index == source {
            return self.refuse(format!("{what} is the one being copied from. Point at another object."));
        }
        if self.barred(index, drawing) {
            return false;
        }
        let (was, from) = (drawing.filed(index), drawing.filed(source));
        let now = (
            if which.has(Prop::Layer) { from.0 } else { was.0 },
            Own {
                color: if which.has(Prop::Color) { from.1.color } else { was.1.color },
                line_type: if which.has(Prop::Type) { from.1.line_type } else { was.1.line_type },
                weight: if which.has(Prop::Weight) { from.1.weight } else { was.1.weight },
                scale: if which.has(Prop::Scale) { from.1.scale } else { was.1.scale },
            },
        );
        drawing.put_on(index, now.0);
        drawing.set_own(index, now.1);
        if let Some(matching) = self.matching_mut() {
            matching.done.push((index, was));
        }
        // What it took, as the source has it. `bylayer` on another layer
        // than the source's is not what the source is drawn with, so what
        // it comes to there is said.
        let (summary, own) = (Summary::of(drawing, &[source]), Summary::of(drawing, &[index]));
        let elsewhere = now.0 != from.0;
        let layer = drawing.layer(index);
        let took: Vec<String> = which
            .props()
            .map(|prop| match own.from_layer(prop).filter(|_| elsewhere) {
                Some(given) => format!("{} {} ({given} on {})", called(prop), summary.value(prop, drawing), layer.name),
                None => format!("{} {}", called(prop), summary.value(prop, drawing)),
            })
            .collect();
        let mut text = if now == was {
            format!("{what} has the same as object {} already: {}.", source + 1, took.join(", "))
        } else {
            format!("{what} is made like object {}: {}.", source + 1, took.join(", "))
        };
        if layer.locked && now.0 != was.0 {
            text += &format!(" It is on a locked layer now, and cannot be selected or changed until layer unlock {}.", layer.name);
        }
        self.tidy(drawing);
        self.info(text);
        true
    }

    /// Takes back the last object made like the source.
    fn match_undo(&mut self, drawing: &mut Drawing) -> bool {
        let Some((index, was)) = self.matching_mut().and_then(|matching| matching.done.pop()) else {
            return self.refuse("Nothing has been made like it yet, so there is nothing to undo.");
        };
        drawing.put_on(index, was.0);
        drawing.set_own(index, was.1);
        self.info(format!("{} is as it was.", Commands::match_names(index, None, drawing)));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::LogKind;
    use crate::linetype::LineType;
    use crate::lineweight::lw;
    use crate::view::View;

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    impl Bench {
        /// Layers A (red, 0.25), B (green, 0.5, hidden) and C (blue,
        /// locked), with level lines from x = 0 to 50: 1 and 2 on A at y =
        /// 0 and 10, 3 on B at y = 20, 4 on C at y = 30 and 5 on layer 0
        /// at y = 40. Line 3 has a colour, a lineweight and a line type
        /// scale of its own: yellow, 0.7 mm and a half. A is the current
        /// layer and nothing is selected.
        fn new() -> Bench {
            let mut b = Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) };
            b.run(&["layer new A red 0.25", "layer new B green 0.5 hidden", "layer new C blue 0.25"]);
            b.run(&["layer set A", "line 0,0 50,0", "", "line 0,10 50,10", "", "layer set B", "line 0,20 50,20", ""]);
            b.run(&["layer set C", "line 0,30 50,30", "", "layer set 0", "line 0,40 50,40", "", "layer set A", "layer lock C"]);
            b.run(&["select 25,20", "", "properties color yellow", "properties lineweight 0.7", "properties scale 0.5", "select none", ""]);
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

        /// What the last of `lines` printed.
        fn answer(&mut self, lines: &[&str]) -> Vec<String> {
            let (last, before) = lines.split_last().unwrap();
            self.run(before);
            let from = self.c.log.len();
            self.run(&[last]);
            self.c.log[from..].iter().filter(|l| l.kind != LogKind::Echo).map(|l| l.text.clone()).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }

        fn last(&self) -> &str {
            &self.c.log.last().unwrap().text
        }

        /// The layer of the object numbered `number` and what it has of
        /// its own: its colour, lineweight, line type and line type scale.
        fn has(&self, number: usize) -> (&str, Option<u32>, Option<f64>, Option<LineType>, f64) {
            let own = self.d.own(number - 1);
            (self.d.layer(number - 1).name.as_str(), own.color, own.weight.map(|weight| weight.mm()), own.line_type, own.scale())
        }

        fn click(&mut self, x: f64, y: f64) {
            self.c.click(Point::new(x, y), &mut self.d, &mut self.v);
            assert!(self.d.in_step_now());
        }

        fn marked(&self, x: f64, y: f64) -> Vec<usize> {
            self.c.marked(Some(Point::new(x, y)), &self.d, &self.v)
        }
    }

    const SOURCE: &str = "match - click the object to copy from (or type a point on it; only and what to copy):";
    const FIRST: &str = "match - click an object to make like it (or type a point on it; only and what to copy, all; Enter ends):";
    const NEXT: &str = "match - click an object to make like it (or type a point on it; only and what to copy, all, undo; Enter ends):";
    const ONLY: &str = "match only - what to copy: layer, color, type, lineweight, scale (Enter when done):";
    const YELLOW: u32 = 0xffe04a;

    fn locked_text(number: usize, kind: &str, layer: &str) -> String {
        format!(
            "Object {number} ({kind}) is on layer {layer}, which is locked: it can be seen and snapped to, but not selected or changed. \
             To change it, type layer unlock {layer} first."
        )
    }

    #[test]
    fn the_objects_pointed_at_after_the_first_take_its_layer_and_all_it_has_of_its_own() {
        let mut b = Bench::new();
        assert_eq!(b.has(3), ("B", Some(YELLOW), Some(0.7), None, 0.5));
        assert_eq!(b.has(1), ("A", None, None, None, 1.0));
        // the command asks for the one to copy from, and says what that one has
        assert!(b.answer(&["match"]).is_empty());
        assert_eq!(b.c.prompt(), SOURCE);
        assert_eq!(
            b.answer(&["25,20"]),
            ["Object 3 (line) is the one to copy from: layer B, color yellow, line type bylayer (hidden), lineweight 0.70 mm, line type scale 0.5."]
        );
        assert_eq!(b.c.prompt(), FIRST);
        // then for the others, one after another until Enter
        assert_eq!(
            b.answer(&["25,0"]),
            ["Object 1 (line) is made like object 3: layer B, color yellow, line type bylayer, lineweight 0.70 mm, line type scale 0.5."]
        );
        assert_eq!(b.c.prompt(), NEXT);
        assert_eq!(b.has(1), b.has(3));
        assert_eq!(b.d.look(0), b.d.look(2), "and so it is drawn the same");
        // a point off an object means the nearest, and says how far off it is
        assert_eq!(
            b.answer(&["25,42"]),
            ["Object 5 (line), 2 from 25,42, is made like object 3: layer B, color yellow, line type bylayer, lineweight 0.70 mm, line type scale 0.5."]
        );
        assert_eq!(b.has(5), b.has(3));
        // one that is like it already is told so
        assert_eq!(
            b.answer(&["25,0"]),
            ["Object 1 (line) has the same as object 3 already: layer B, color yellow, line type bylayer, lineweight 0.70 mm, line type scale 0.5."]
        );
        assert!(b.answer(&[""]).is_empty());
        assert_eq!(b.c.prompt(), "Command:");
        // the one copied from is as it was, and so is the one that was not pointed at
        assert_eq!(b.has(3), ("B", Some(YELLOW), Some(0.7), None, 0.5));
        assert_eq!(b.has(2), ("A", None, None, None, 1.0));
        // all on one line, by either of its other names; Enter at the empty prompt runs it again
        b.run(&["ma 25,20 25,10", ""]);
        assert_eq!(b.has(2), b.has(3));
        b.run(&[""]);
        assert_eq!(b.c.prompt(), SOURCE);
        b.run(&["matchprop"]);
        assert_eq!(b.c.prompt(), SOURCE);
        b.c.cancel();
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert!(b.c.selection().is_empty(), "nothing is selected by pointing");
    }

    #[test]
    fn only_some_of_what_it_has_is_copied_when_they_are_named() {
        let mut b = Bench::new();
        // named after only, on the line: the list ends where the names do
        assert_eq!(
            b.answer(&["match 25,20 only color scale 25,0"]),
            [
                "Object 3 (line) is the one to copy from: layer B, color yellow, line type bylayer (hidden), lineweight 0.70 mm, line type scale 0.5.",
                "Copying only: color, line type scale. The rest of each object stays as it is.",
                "Object 1 (line) is made like object 3: color yellow, line type scale 0.5.",
            ]
        );
        assert_eq!(b.has(1), ("A", Some(YELLOW), None, None, 0.5));
        // it holds for the objects that follow, until all gives the rest back
        b.run(&["25,10"]);
        assert_eq!(b.has(2), ("A", Some(YELLOW), None, None, 0.5));
        assert_eq!(b.answer(&["all"]), ["Copying everything: layer, color, line type, lineweight, line type scale."]);
        b.run(&["25,10"]);
        assert_eq!(b.has(2), b.has(3));
        // a list that is the end of its line ends with the line
        assert_eq!(b.answer(&["only layer"]), ["Copying only: layer. The rest of each object stays as it is."]);
        assert_eq!(b.c.prompt(), NEXT);
        b.run(&["25,40"]);
        assert_eq!(b.has(5), ("B", None, None, None, 1.0));
        // only alone asks, on as many lines as it takes; the short names are read, and one
        // named twice is named once
        b.run(&["", "match", "only"]);
        assert_eq!(b.c.prompt(), ONLY);
        assert!(b.answer(&["lw"]).is_empty());
        assert!(b.answer(&["type colour lw"]).is_empty());
        assert_eq!(b.c.prompt(), ONLY);
        assert_eq!(b.answer(&[""]), ["Copying only: color, line type, lineweight. The rest of each object stays as it is."]);
        // what is copied can be said before the object to copy from is given
        assert_eq!(b.c.prompt(), SOURCE);
        b.run(&["25,20", "25,40", ""]);
        assert_eq!(b.has(5), ("B", Some(YELLOW), Some(0.7), None, 1.0));
        // a word that names none of the five, where the first name is wanted
        b.run(&["match only"]);
        assert_eq!(
            b.answer(&["thickness"]),
            ["\"thickness\" is not something to copy. After only, type one or more of layer, color, type, lineweight, scale."]
        );
        assert_eq!(b.c.prompt(), ONLY);
        // Enter with nothing named leaves what is copied as it was, and only all is everything
        assert_eq!(b.answer(&[""]), ["Nothing was named, so what is copied is as it was: layer, color, line type, lineweight, line type scale."]);
        assert_eq!(b.answer(&["only all"]), ["Copying everything: layer, color, line type, lineweight, line type scale."]);
        assert_eq!(b.c.prompt(), SOURCE);
        // after the names, the first word that is not one is read for what it is: here the
        // point on the object to copy from, and a word that is nothing
        assert_eq!(b.answer(&["only type 25,20"]).len(), 2);
        assert_eq!(b.c.prompt(), FIRST);
        assert_eq!(
            b.answer(&["only color nonsense"]),
            [
                "Copying only: color. The rest of each object stays as it is.",
                "\"nonsense\" is not an object to make like it. Click one, or type a point on it such as 10,20, or only, all or undo."
            ]
        );
        assert_eq!(b.errors().len(), 2);
    }

    #[test]
    fn what_is_copied_is_what_the_object_has_and_not_what_it_looks_like() {
        let mut b = Bench::new();
        // line 1 takes its colour from its layer, A, which is red. Its colour alone, given
        // to line 3 on B: line 3 loses its yellow and takes the colour of its own layer
        assert_eq!(
            b.answer(&["match 25,0 only color 25,20"]),
            [
                "Object 1 (line) is the one to copy from: layer A, color bylayer (red), line type bylayer (continuous), lineweight bylayer (0.25 mm), line type scale 1.",
                "Copying only: color. The rest of each object stays as it is.",
                "Object 3 (line) is made like object 1: color bylayer (green on B).",
            ]
        );
        assert_eq!(b.has(3), ("B", None, Some(0.7), None, 0.5));
        assert_eq!(b.d.look(2).color, 0x4cd964, "green, as B is");
        // with its layer as well it is red, as line 1 is
        b.run(&["only layer color 25,20", ""]);
        assert_eq!((b.has(3), b.d.look(2).color), (("A", None, Some(0.7), None, 0.5), 0xff5050));
    }

    #[test]
    fn an_object_on_a_locked_layer_is_read_but_not_changed() {
        let mut b = Bench::new();
        let before = b.d.filing();
        // line 4 is on C, which is locked: as the one to make like line 3 it is refused,
        // by a typed point and by a click, and the command goes on asking
        assert_eq!(b.answer(&["match 25,20 25,30"])[1], locked_text(4, "line", "C"));
        assert_eq!(b.c.prompt(), FIRST);
        b.click(25.0, 30.2);
        assert_eq!(b.last(), locked_text(4, "line", "C"));
        assert!(b.d.filing() == before);
        assert_eq!(b.errors().len(), 2);
        // the mouse over it marks only the one copied from; over one that can be changed, both
        assert_eq!(b.marked(25.0, 30.2), [2]);
        assert_eq!(b.marked(25.0, 10.2), [2, 1]);
        b.run(&[""]);
        // as the one to copy from it is read like any other, and the mouse over it marks it
        b.run(&["match"]);
        assert_eq!(b.marked(25.0, 30.2), [3]);
        b.click(25.0, 30.2);
        assert_eq!(
            b.last(),
            "Object 4 (line) is the one to copy from: layer C, color bylayer (blue), line type bylayer (continuous), lineweight bylayer (0.25 mm), \
             line type scale 1. Layer C is locked: what is put on it cannot be selected or changed until layer unlock C."
        );
        // its colour and line type given to line 3, which stays where it is
        b.run(&["only color type lineweight scale", "25,20"]);
        assert_eq!(
            b.last(),
            "Object 3 (line) is made like object 4: color bylayer (green on B), line type bylayer (hidden on B), lineweight bylayer (0.50 mm on B), line type scale 1."
        );
        assert_eq!(b.has(3), ("B", None, None, None, 1.0));
        // and with its layer, line 5 goes onto the locked layer and is locked with it
        b.run(&["", "select 25,40", "", "match 25,30 25,40"]);
        assert_eq!(
            b.last(),
            "Object 5 (line) is made like object 4: layer C, color bylayer, line type bylayer, lineweight bylayer, line type scale 1. \
             It is on a locked layer now, and cannot be selected or changed until layer unlock C."
        );
        assert_eq!(b.has(5), ("C", None, None, None, 1.0));
        assert!(b.c.selection().is_empty(), "it was selected, and a locked object is not");
        // nothing more can be done to it, by this command either
        b.run(&[""]);
        assert_eq!(b.answer(&["match 25,20 25,40"])[1], locked_text(5, "line", "C"));
        // with what is copied named before the locked object is read, and the layer not
        // among it, nothing is said of the lock
        b.run(&["", "match only color 25,30"]);
        assert!(b.last().ends_with("line type scale 1."), "{}", b.last());
    }

    #[test]
    fn the_last_object_changed_is_put_back_by_undo() {
        let mut b = Bench::new();
        assert_eq!(b.answer(&["match 25,20 undo"])[1], "Nothing has been made like it yet, so there is nothing to undo.");
        b.run(&["25,0", "25,10", "only layer", "25,0"]);
        assert_eq!((b.has(1), b.has(2)), (b.has(3), b.has(3)));
        // one at a time, the last first, each to what it was before that time
        assert_eq!(b.answer(&["undo"]), ["Object 1 (line) is as it was."]);
        assert_eq!(b.has(1), b.has(3));
        assert_eq!(b.answer(&["u"]), ["Object 2 (line) is as it was."]);
        assert_eq!(b.has(2), ("A", None, None, None, 1.0));
        assert_eq!(b.answer(&["u"]), ["Object 1 (line) is as it was."]);
        assert_eq!(b.has(1), ("A", None, None, None, 1.0));
        assert_eq!(b.c.prompt(), FIRST);
        assert_eq!(b.answer(&["u"]), ["Nothing has been made like it yet, so there is nothing to undo."]);
        // before there is an object to copy from, undo is not a word the command knows
        b.run(&["", "match"]);
        assert!(b.answer(&["undo"])[0].starts_with("\"undo\" is not an object to copy from."));
        assert_eq!(b.errors().len(), 3);
    }

    #[test]
    fn clicks_give_the_object_to_copy_from_and_then_the_others() {
        let mut b = Bench::new();
        b.run(&["match"]);
        // a click on nothing leaves the question standing; the object under the mouse is marked
        b.click(25.0, 5.0);
        assert_eq!((b.last(), b.c.prompt()), ("Nothing there.", SOURCE));
        assert_eq!(b.marked(25.0, 20.2), [2]);
        b.click(25.0, 20.2);
        assert!(b.last().starts_with("Object 3 (line) is the one to copy from: layer B,"));
        assert_eq!(b.c.prompt(), FIRST);
        // the one copied from stays marked, with the one a click would change beside it
        assert_eq!(b.marked(25.0, 5.0), [2]);
        assert_eq!(b.marked(25.0, 0.2), [2, 0]);
        b.click(25.0, 0.2);
        assert_eq!(b.last(), "Object 1 (line) is made like object 3: layer B, color yellow, line type bylayer, lineweight 0.70 mm, line type scale 0.5.");
        assert_eq!(b.has(1), b.has(3));
        // the one copied from, clicked again, is refused; nothing is said of how far off a click was
        b.click(25.0, 20.2);
        assert_eq!(b.last(), "Object 3 (line) is the one being copied from. Point at another object.");
        assert_eq!(b.marked(25.0, 20.2), [2]);
        // a click while the names after only are asked for ends the list, and is the next object
        b.run(&["only", "color"]);
        assert_eq!(b.c.prompt(), ONLY);
        b.click(25.0, 10.2);
        let said: Vec<&str> = b.c.log[b.c.log.len() - 3..].iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            said,
            [
                "Copying only: color. The rest of each object stays as it is.",
                "match - click an object to make like it (or type a point on it; only and what to copy, all, undo; Enter ends): 25,10.2",
                "Object 2 (line) is made like object 3: color yellow.",
            ]
        );
        assert_eq!(b.has(2), ("A", Some(YELLOW), None, None, 1.0));
        b.c.cancel();
        assert_eq!((b.c.prompt(), b.last()), ("Command:", "*Cancel*"));
        assert_eq!(b.has(2), ("A", Some(YELLOW), None, None, 1.0), "Escape keeps what was done");
        assert_eq!(b.errors().len(), 1);
    }

    #[test]
    fn a_wrong_word_is_refused_and_what_was_done_before_it_stays() {
        let mut b = Bench::new();
        // like a line that has drawn two sides before a point that is none
        assert_eq!(
            b.answer(&["match 25,20 25,0 nowhere 25,10"])[2],
            "\"nowhere\" is not an object to make like it. Click one, or type a point on it such as 10,20, or only, all or undo."
        );
        assert_eq!(b.has(1), b.has(3));
        assert_eq!(b.has(2), ("A", None, None, None, 1.0), "the rest of the line is dropped");
        assert_eq!(b.c.prompt(), NEXT);
        // a setting typed in the middle gives the command back
        b.run(&["ltscale 2"]);
        assert_eq!(b.c.prompt(), NEXT);
        b.run(&["25,10"]);
        assert_eq!(b.has(2), b.has(3));
        // another command takes over
        b.run(&["line 0,50 50,50", ""]);
        assert_eq!((b.d.entities.len(), b.c.prompt()), (6, "Command:"));
        // with nothing to be seen there is no object at a typed point
        let mut empty = Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) };
        assert_eq!(empty.answer(&["match 5,5"]), ["Nothing that is drawn can be seen, so there is no object there."]);
        assert_eq!(b.errors().len(), 1);
    }

    #[test]
    fn which_names_what_it_has_in_the_order_of_the_panel() {
        let which = Which::NONE.with(Prop::Scale).with(Prop::Color).with(Prop::Color);
        assert_eq!(which.names(), "color, line type scale");
        assert!(which.has(Prop::Color) && !which.has(Prop::Layer));
        assert_eq!(Which::ALL.names(), "layer, color, line type, lineweight, line type scale");
        assert_eq!(Prop::ALL.into_iter().fold(Which::NONE, Which::with), Which::ALL);
        assert_eq!(lw(0.7).mm(), 0.7);
    }
}
