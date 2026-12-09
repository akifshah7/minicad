//! The `block` and `insert` commands, and what is said when a layer or a dimension
//! style cannot be deleted because a block has objects on it or in it.
//!
//! `block` (`b`) acts on the selection, as `copy` does, and asks for it
//! first if there is none. Then it asks for a name and for a base point,
//! which takes snaps like any point of the drawing: `block BOLT cen
//! 50,30`. The block is a copy of the selected objects as they stand
//! (`Drawing::add_block`, `block.rs`); the objects themselves stay in the
//! drawing as they are, and stay selected.
//!
//! `insert` (`i`) asks for the name of a block, for a point and for an
//! angle, and puts the block into the drawing with its base point on
//! that point, turned about it by that angle, as one object
//! (`Entity::Insert`): `insert BOLT 120,40 90`. A typed line that stops
//! at the point, `insert BOLT 120,40`, is the block unturned. `explode`
//! makes objects of its parts again.

use super::{Active, Commands, objects, of_kind};
use crate::block::{self, Block};
use crate::drawing::{Drawing, Entity};
use crate::props::Own;
use crate::geom::{Point, fmt_exact, fmt_point_exact};
use crate::select;

/// How many names of blocks are listed where one that is not there is
/// asked for.
const NAMES_SHOWN: usize = 8;

const NO_BLOCKS: &str = "The drawing has no block to insert. Select some objects and type block to make one of them.";

/// `a`, `a and b`, `a, b and c`.
fn listed(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

impl Commands {
    pub(super) fn block_prompt(named: bool) -> &'static str {
        if named { "block - base point:" } else { "block - name of the block:" }
    }

    /// The name typed for `block`. Typed by itself, a word that names a
    /// command is that command, as where the name of a file is asked for;
    /// on the line of `block` it is the name.
    pub(super) fn block_name(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        if self.command_for_name(word, drawing) {
            return true;
        }
        if let Some(fault) = block::name_fault(word) {
            return self.refuse(fault);
        }
        if let Some(other) = drawing.find_block(word) {
            let there = &drawing.blocks()[other];
            return self.refuse(format!(
                "There is a block {} already, of {}. Give another name: a block cannot be made again or deleted yet.",
                there.name,
                objects(there.parts.len())
            ));
        }
        self.active = Active::Block { name: Some(word.to_string()) };
        true
    }

    /// Makes the block called `name` of the selection, with `base` as its
    /// base point, and says what is in it.
    pub(super) fn block_make(&mut self, name: &str, base: Point, drawing: &mut Drawing) -> bool {
        self.tidy(drawing);
        self.active = Active::Idle;
        if drawing.add_block(name, base, &self.selection).is_none() {
            return self.refuse(format!("Nothing is selected any more, so no block {name} is made."));
        }
        let many = self.selection.len();
        // How many of each kind, in the order they first come.
        let mut kinds: Vec<(&str, usize)> = Vec::new();
        for &place in &self.selection {
            let kind = select::kind(&drawing.entities[place]);
            match kinds.iter_mut().find(|(known, _)| *known == kind) {
                Some((_, count)) => *count += 1,
                None => kinds.push((kind, 1)),
            }
        }
        let kinds: Vec<String> = kinds.into_iter().map(|(kind, count)| of_kind(kind, count)).collect();
        let held = if kinds.len() == 1 { kinds.concat() } else { format!("{} ({})", objects(many), listed(&kinds)) };
        let one = many == 1;
        let mut text = format!(
            "Block {name}: {held}, base point {}. {} in the drawing as {}.",
            fmt_point_exact(base),
            if one { "It stays" } else { "They stay" },
            if one { "it is" } else { "they are" }
        );
        // A dimension, a hatch or a leader follows what it is attached
        // to in the drawing. Its copy in the block has nothing to follow.
        match self.selection.iter().filter(|&&place| drawing.is_tied(place)).count() {
            0 => {}
            1 if one => text += " In the block it is as it stands now, attached to nothing.",
            1 => text += " 1 of them is attached to an object; in the block it is as it stands now, attached to nothing.",
            tied => text += &format!(" {tied} of them are attached to objects; in the block they are as they stand now, attached to nothing."),
        }
        let blocks = drawing.blocks().len();
        text += &format!(" The drawing has {blocks} {}.", if blocks == 1 { "block" } else { "blocks" });
        self.info(text);
        true
    }

    pub(super) fn insert_prompt(named: bool, put: bool) -> &'static str {
        match (named, put) {
            (false, _) => "insert - name of the block:",
            (true, false) => "insert - point to put the base point of the block on:",
            (true, true) => "insert - angle in degrees, counterclockwise (or a point that way from the point it is on; Enter for 0):",
        }
    }

    /// `insert` begins by asking which block, if the drawing has any.
    pub(super) fn insert_start(&mut self, drawing: &Drawing) -> Active {
        // With a name on the line it is the name that is refused, so that
        // the rest of the line is dropped with it.
        if drawing.blocks().is_empty() && !self.more_words {
            self.error(NO_BLOCKS);
            return Active::Idle;
        }
        Active::Insert { block: None, at: None }
    }

    /// The name typed for `insert`: a block of the drawing, whatever the
    /// case of its letters. Typed by itself, a word that names a command
    /// is that command; on the line of `insert` it is the name.
    pub(super) fn insert_name(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        if self.command_for_name(word, drawing) {
            return true;
        }
        if drawing.blocks().is_empty() {
            self.active = Active::Idle;
            return self.refuse(NO_BLOCKS);
        }
        let Some(place) = drawing.find_block(word) else {
            let names: Vec<String> = drawing.blocks().iter().map(|block| block.name.clone()).collect();
            // A long list is cut off: the history has a few lines.
            let (shown, more) = (&names[..names.len().min(NAMES_SHOWN)], names.len().saturating_sub(NAMES_SHOWN));
            let has = match (names.len(), more) {
                (1, _) => format!("the block {}", names[0]),
                (_, 0) => format!("the blocks {}", listed(shown)),
                _ => format!("{} blocks, among them {}", names.len(), listed(shown)),
            };
            return self.refuse(format!("There is no block {word}. The drawing has {has}."));
        };
        self.active = Active::Insert { block: Some(drawing.blocks()[place].clone()), at: None };
        self.named_here = true;
        true
    }

    /// Whether the point being handled is the last word of a typed line
    /// that has the name of the block on it too, or the last before
    /// another command: `insert BOLT 120,40` is all there is to say of a
    /// block that is not turned. A point that is clicked, or typed where
    /// `insert` asked for it, is followed by the angle.
    pub(super) fn insert_line_ends(&self) -> bool {
        self.named_here && self.next_word.as_deref().is_none_or(|next| super::lookup(next).is_some())
    }

    /// Puts `block` into the drawing with its base point on `at`, turned
    /// about that point by `angle` degrees, counterclockwise, as one
    /// object on the current layer, and says where it is.
    pub(super) fn insert_at(&mut self, block: &Block, at: Point, angle: f64, drawing: &mut Drawing) -> bool {
        self.tidy(drawing);
        self.active = Active::Idle;
        if !drawing.find_block(&block.name).is_some_and(|place| drawing.insert(place, at, angle)) {
            return self.refuse(format!("The drawing has no block {} any more, so nothing is inserted.", block.name));
        }
        let (place, count) = (drawing.entities.len() - 1, block.parts.len());
        // As `rotate` says how far it turned, and which way.
        let turned = match block::turn(angle) {
            angle if angle == 0.0 => String::new(),
            angle => format!(", turned {}\u{b0} {} about that point", fmt_exact(angle.abs()), if angle < 0.0 { "clockwise" } else { "counterclockwise" }),
        };
        let mut text = format!(
            "Block {} inserted with its base point {} on {}{turned}: it is object {} of {}, one object of {count} {}, on layer {}.",
            block.name,
            fmt_point_exact(block.base),
            fmt_point_exact(at),
            place + 1,
            drawing.entities.len(),
            if count == 1 { "part" } else { "parts" },
            drawing.layer(place).name,
        );
        text += &match drawing.find_block(&block.name).map_or(0, |place| drawing.inserts_of(place)) {
            1 => " The drawing has the block in it once.".to_string(),
            times => format!(" The drawing has the block in it {times} times."),
        };
        // A part is seen when its own layer is: one that is off or frozen
        // hides its parts wherever the block is put.
        let hidden = block.parts.iter().filter(|part| !drawing.layers.get(part.layer).is_some_and(|layer| layer.seen())).count();
        match (hidden, count) {
            (0, _) => {}
            (1, 1) => text += " Its part is on a layer that is off or frozen, so nothing of it is seen.",
            (hidden, count) if hidden == count => text += " Its parts are on layers that are off or frozen, so nothing of it is seen.",
            (1, _) => text += " 1 of its parts is on a layer that is off or frozen and is not seen.",
            (hidden, _) => text += &format!(" {hidden} of its parts are on layers that are off or frozen and are not seen."),
        }
        self.info(text);
        true
    }

    /// Says that `verb` cannot be done to the selection if an inserted
    /// block is in it, and which; false, with nothing said, if none is.
    pub(super) fn has_inserts(&mut self, verb: &str, instead: &str, drawing: &Drawing) -> bool {
        let inserts: Vec<usize> = self.selection.iter().copied().filter(|&place| drawing.entities[place].is_insert()).collect();
        let Some(&first) = inserts.first() else { return false };
        let which = match inserts.len() {
            1 => format!("Object {} is an inserted block", first + 1),
            many => format!("{many} of the {} selected are inserted blocks", objects(self.selection.len())),
        };
        self.error(format!(
            "{which}, and an inserted block cannot be {verb} yet. {instead} Nothing changed."
        ));
        true
    }

    /// Makes objects of the parts of the inserted block at `place`: the
    /// first takes its place and the others go to the end of the drawing,
    /// each on the layer of its part and with what the part has of its
    /// own, or what the insert had in place of that. Gives what to say
    /// and the places of the others; nothing if the object is no insert.
    pub(super) fn insert_exploded(&mut self, place: usize, drawing: &mut Drawing) -> Option<(String, Vec<usize>)> {
        let Entity::Insert { block, at, angle } = &drawing.entities[place] else { return None };
        let (name, at, angle, over) = (block.name.clone(), *at, *angle, drawing.own(place));
        let parts = drawing.entities[place].placed();
        let count = parts.len();
        let mut kinds: Vec<(&str, usize)> = Vec::new();
        for part in &parts {
            let kind = select::kind(&part.entity);
            match kinds.iter_mut().find(|(known, _)| *known == kind) {
                Some((_, many)) => *many += 1,
                None => kinds.push((kind, 1)),
            }
        }
        let kinds: Vec<String> = kinds.into_iter().map(|(kind, many)| of_kind(kind, many)).collect();
        let from = drawing.entities.len() + 1;
        let mut made = Vec::new();
        for (nth, part) in parts.into_iter().enumerate() {
            // Drawn as it was in the insert: what the insert had of its
            // own went before what the part has.
            let own = Own {
                color: over.color.or(part.own.color),
                weight: over.weight.or(part.own.weight),
                line_type: over.line_type.or(part.own.line_type),
                scale: None,
            }
            .scaled(over.scale() * part.own.scale());
            if nth == 0 {
                drawing.entities[place] = part.entity;
                drawing.put_on(place, part.layer);
                drawing.set_own(place, own);
            } else {
                made.push(drawing.entities.len());
                drawing.add_filed(part.entity, (part.layer, own));
            }
        }
        let to = drawing.entities.len();
        let where_now = match count {
            1 => format!("it is still object {}", place + 1),
            2 => format!("part 1 is still object {}, and part 2 is object {to}", place + 1),
            3 => format!("part 1 is still object {}, and parts 2 and 3 are objects {from} and {to}", place + 1),
            _ => format!("part 1 is still object {}, and parts 2 to {count} are objects {from} to {to}", place + 1),
        };
        let what = if kinds.len() == 1 { kinds.concat() } else { format!("{} ({})", objects(count), listed(&kinds)) };
        let turned = if angle == 0.0 { String::new() } else { format!(", turned {}\u{b0}", fmt_exact(angle)) };
        Some((format!("Object {} (insert of block {name} at {}{turned}) exploded into {what}: {where_now}.", place + 1, fmt_point_exact(at)), made))
    }

    /// Whose objects keep a layer or a dimension style from being
    /// deleted: `2 objects of the block BOLT`, for the blocks at the
    /// places `held` names, each with how many of its objects.
    pub(super) fn of_blocks(held: &[(usize, usize)], drawing: &Drawing) -> String {
        let names: Vec<String> = held.iter().map(|&(place, _)| drawing.blocks()[place].name.clone()).collect();
        let many = held.iter().map(|&(_, count)| count).sum();
        format!("{} of the {} {}", objects(many), if names.len() == 1 { "block" } else { "blocks" }, listed(&names))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Part;
    use crate::commands::LogKind;
        use crate::view::View;

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    impl Bench {
        fn new() -> Bench {
            Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) }
        }

        /// A plate 60 by 40 (object 1) with a hole of radius 5 at 40,20 (object 2).
        fn plate() -> Bench {
            let mut b = Bench::new();
            b.run(&["rectangle 0,0 60,40", "circle 40,20 5"]);
            b.c.log.clear();
            b
        }

        fn run(&mut self, lines: &[&str]) {
            for line in lines {
                self.c.submit(line, &mut self.d, &mut self.v);
                assert!(self.d.in_step_now(), "after {line}");
            }
        }

        /// What these lines say, with nothing of what was said before.
        fn answer(&mut self, lines: &[&str]) -> Vec<String> {
            self.c.log.clear();
            self.run(lines);
            self.c.log.iter().filter(|l| l.kind != LogKind::Echo).map(|l| l.text.clone()).collect()
        }

        fn click(&mut self, x: f64, y: f64) {
            self.c.click(p(x, y), &mut self.d, &mut self.v);
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }

        /// The blocks of the drawing, each by itself.
        fn blocks(&self) -> Vec<Block> {
            self.d.blocks().iter().map(|block| Block::clone(block)).collect()
        }

        fn names(&self) -> Vec<&str> {
            self.d.blocks().iter().map(|block| block.name.as_str()).collect()
        }

        /// The objects at these places, counted from 1, as parts on layer `0`.
        fn parts(&self, numbers: &[usize]) -> Vec<Part> {
            numbers.iter().map(|&n| Part { entity: self.d.entities[n - 1].clone(), layer: 0, own: Own::default() }).collect()
        }
    }

    #[test]
    fn block_keeps_a_copy_of_the_selection_under_a_name_with_a_base_point() {
        let mut b = Bench::plate();
        b.run(&["select all"]);
        let before = b.d.file_text();
        assert_eq!(
            b.answer(&["block PLATE 0,0"]),
            ["2 objects selected.", "Block PLATE: 2 objects (1 polyline and 1 circle), base point 0,0. They stay in the drawing as they are. The drawing has 1 block."]
        );
        assert_eq!(b.blocks(), [Block { name: "PLATE".to_string(), base: p(0.0, 0.0), parts: b.parts(&[1, 2]) }]);
        // the objects are as they were and still selected, and the command has ended
        assert_eq!((b.d.entities.len(), b.c.selection(), b.c.prompt()), (2, &[0usize, 1][..], "Command:"));
        // the file is the one it was but for the lines of the block and the format that has blocks
        let lines = "block \"PLATE\" 0,0\n  part layer 0 polyline closed 0,0 60,0 60,40 0,40\n  part layer 0 circle 40,20 5\n";
        assert!(before.starts_with("minicad drawing 1\n"));
        assert_eq!(b.d.file_text().replace(lines, "").replacen("minicad drawing 2\n", "minicad drawing 1\n", 1), before);
        // so another block can be made of them at once, of one kind this time
        b.run(&["select r 1,0"]);
        assert_eq!(b.answer(&["block HOLE 40,20"]), ["1 object selected.", "Block HOLE: 1 circle, base point 40,20. It stays in the drawing as it is. The drawing has 2 blocks."]);
        assert_eq!(b.blocks()[1], Block { name: "HOLE".to_string(), base: p(40.0, 20.0), parts: b.parts(&[2]) });
        // @ is measured from the base point, as after the base point of a move
        b.run(&["line @10,0 @0,5", ""]);
        assert_eq!(b.d.entities[2], Entity::Line { a: p(50.0, 20.0), b: p(50.0, 25.0) });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn block_asks_for_the_objects_first_then_for_a_name_and_a_base_point() {
        let mut b = Bench::plate();
        b.run(&["block"]);
        assert_eq!(b.c.prompt(), "block - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&["all", "r"]);
        assert_eq!(b.c.prompt(), "block - remove objects: click, drag, or type w, c, all, last, a (Enter when done):");
        b.run(&["1,0"]);
        assert_eq!(b.answer(&[""]), ["1 object selected."]);
        assert_eq!(b.c.prompt(), "block - name of the block:");
        // a click is no name
        b.click(40.0, 20.0);
        assert_eq!((b.c.prompt(), b.c.log.len()), ("block - name of the block:", 2));
        b.run(&["HOLE-10"]);
        assert_eq!(b.c.prompt(), "block - base point:");
        // a click near the centre of the hole is the centre itself
        b.c.log.clear();
        b.click(40.4, 20.3);
        let said: Vec<&str> = b.c.log.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(said, ["block - base point: cen 40,20", "Block HOLE-10: 1 circle, base point 40,20. It stays in the drawing as it is. The drawing has 1 block."]);
        assert_eq!(b.blocks(), [Block { name: "HOLE-10".to_string(), base: p(40.0, 20.0), parts: b.parts(&[2]) }]);
        assert_eq!((b.c.prompt(), b.c.selection()), ("Command:", &[1usize][..]));

        // Enter where the name or the base point is asked for, and Escape, make nothing
        for lines in [&["block", ""][..], &["block SECOND", ""]] {
            b.run(lines);
            assert_eq!((b.c.prompt(), b.names()), ("Command:", vec!["HOLE-10"]));
        }
        b.run(&["block SECOND"]);
        b.c.cancel();
        assert_eq!((b.c.prompt(), b.names()), ("Command:", vec!["HOLE-10"]));
        // and with nothing selected and nothing chosen there is nothing to make one of
        b.run(&["select none"]);
        assert_eq!(b.answer(&["block", ""]), ["Nothing is selected."]);
        assert_eq!((b.c.prompt(), b.names()), ("Command:", vec!["HOLE-10"]));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn the_base_point_takes_a_snap_word_and_a_typed_point_is_taken_as_typed() {
        let mut b = Bench::plate();
        b.run(&["select all"]);
        assert_eq!(b.answer(&["block A cen 41,21"])[1], "  cen at 40,20");
        assert_eq!(b.answer(&["block B 41,21"]).len(), 2);
        assert_eq!(b.answer(&["block C end 59,1"])[1], "  end at 60,0");
        // a point with every digit a number can hold is the base point to the last of them
        b.run(&["block D 0.30000000000000004,-7.333333333333333"]);
        assert!(b.c.log.last().unwrap().text.contains("base point 0.30000000000000004,-7.333333333333333."));
        let bases: Vec<Point> = b.d.blocks().iter().map(|block| block.base).collect();
        assert_eq!(bases, [p(40.0, 20.0), p(41.0, 21.0), p(60.0, 0.0), p(0.1 + 0.2, -7.333333333333333)]);
        // a snap that is not there is refused, and the base point is asked for again
        b.run(&["select none", "select 40,25"]);
        assert_eq!(b.answer(&["block E end 0,0"])[1], "  end at 0,0");
        b.run(&["select all", "delete", "circle 0,0 5", "select last"]);
        assert_eq!(b.answer(&["block F end 0,0"]).len(), 2);
        assert_eq!((b.errors().len(), b.c.prompt(), b.names().len()), (1, "block - base point:", 5));
        b.run(&["cen 0,0"]);
        assert_eq!(b.names(), ["A", "B", "C", "D", "E", "F"]);
    }

    #[test]
    fn a_block_is_as_its_objects_stood_and_does_not_follow_them() {
        let mut b = Bench::plate();
        b.run(&["dim 0,0 60,0 30,-10", "select all"]);
        assert_eq!(
            b.answer(&["block PLATE 0,0"])[1],
            "Block PLATE: 3 objects (1 polyline, 1 circle and 1 dimension), base point 0,0. They stay in the drawing as they are. \
             1 of them is attached to an object; in the block it is as it stands now, attached to nothing. The drawing has 1 block."
        );
        let made = b.d.blocks().to_vec();
        assert_eq!(made[0].parts, b.parts(&[1, 2, 3]));
        // a dimension by itself, and two of them
        b.run(&["dim 0,40 60,40 30,50", "select none", "select last"]);
        assert_eq!(
            b.answer(&["block WIDTH 0,0"])[1],
            "Block WIDTH: 1 dimension, base point 0,0. It stays in the drawing as it is. In the block it is as it stands now, attached to nothing. The drawing has 2 blocks."
        );
        b.run(&["select 30,-10"]);
        assert_eq!(
            b.answer(&["block WIDTHS 0,0"])[1],
            "Block WIDTHS: 2 dimensions, base point 0,0. They stay in the drawing as they are. \
             2 of them are attached to objects; in the block they are as they stand now, attached to nothing. The drawing has 3 blocks."
        );
        let made = b.d.blocks().to_vec();
        // moved, stretched and deleted, the objects leave the blocks as they were made
        b.run(&["select all", "move 0,0 @100,0", "stretch 150,-5 170,45 0,0 @20,0"]);
        assert_ne!(b.parts(&[1, 2, 3]), made[0].parts);
        assert_eq!(b.d.blocks(), made);
        b.run(&["select all", "delete"]);
        assert!(b.d.entities.is_empty());
        assert_eq!(b.d.blocks(), made);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_name_that_cannot_be_or_is_taken_is_refused_and_the_command_goes_on_asking() {
        let mut b = Bench::plate();
        b.run(&["select all", "block PLATE 0,0"]);
        let before = b.d.file_text();
        let long = "A".repeat(32);
        for (name, why) in [
            ("PLATE", "There is a block PLATE already, of 2 objects. Give another name: a block cannot be made again or deleted yet.".to_string()),
            ("plate", "There is a block PLATE already, of 2 objects. Give another name: a block cannot be made again or deleted yet.".to_string()),
            ("PL/ATE", "The name of a block is made of letters, digits, - _ and . only; \"PL/ATE\" has \"/\" in it.".to_string()),
            ("5,5", "The name of a block is made of letters, digits, - _ and . only; \"5,5\" has \",\" in it.".to_string()),
            ("?", "The name of a block is made of letters, digits, - _ and . only; \"?\" has \"?\" in it.".to_string()),
            (long.as_str(), format!("\"{long}\" has 32 characters; the name of a block has at most 31.")),
        ] {
            // the rest of the line is dropped: its point is not taken for anything
            assert_eq!(b.answer(&[&format!("block {name} 7,7")]), ["2 objects selected.".to_string(), why], "{name}");
            assert_eq!((b.c.prompt(), b.d.file_text() == before), ("block - name of the block:", true), "{name}");
        }
        // the question still stands, and takes a name by itself
        b.run(&["PLATE-2"]);
        assert_eq!(b.c.prompt(), "block - base point:");
        // a word that is no point is refused there, and a number is no length from anywhere
        for word in ["here", "5"] {
            assert_eq!(b.answer(&[word]), [format!("\"{word}\" is not a point. Type 10,20 or @5,0 or @50<30, or click.")]);
            assert_eq!(b.c.prompt(), "block - base point:");
        }
        b.run(&["7,7"]);
        assert_eq!(b.names(), ["PLATE", "PLATE-2"]);
        // where the name is asked for, a word typed by itself that names a command is the command
        b.run(&["block", "line"]);
        assert_eq!((b.c.prompt(), b.names().len()), ("line - first point:", 2));
        // and on the line of block it is the name, whatever else it could be
        b.run(&["block line 1,1", "block b 2,2"]);
        assert_eq!(b.names(), ["PLATE", "PLATE-2", "line", "b"]);
    }

    #[test]
    fn what_cannot_be_selected_is_in_no_block() {
        let mut b = Bench::plate();
        b.run(&["layer new HOLES", "select 40,25", "layer put HOLES", "select all", "layer lock HOLES"]);
        // the hole was let go of when its layer was locked
        assert_eq!(b.answer(&["block PLATE 0,0"])[1], "Block PLATE: 1 polyline, base point 0,0. It stays in the drawing as it is. The drawing has 1 block.");
        b.run(&["layer lock 0"]);
        assert_eq!(
            b.answer(&["block BOTH 0,0"]),
            ["\"BOTH\" does not select anything. Click or drag, or type w or c and two corners, a point on an object, all, last or none."]
        );
        assert_eq!((b.c.prompt(), b.names()), ("block - select objects: click, drag, or type w, c, all, last, r (Enter when done):", vec!["PLATE"]));
    }

    /// A hole on the layer HOLES and a dimension in the style ISO, kept
    /// as the block B and then deleted; SPARE is a layer made before
    /// HOLES, with nothing on it.
    fn kept() -> Bench {
        let mut b = Bench::new();
        b.run(&["layer new SPARE", "layer new HOLES red", "layer set HOLES", "circle 40,20 5", "layer set 0"]);
        b.run(&["dimstyle new ISO", "dimstyle set ISO", "dim 0,0 60,0 30,-10", "dimstyle set Standard"]);
        b.run(&["select all", "block B 0,0", "delete"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert!(b.d.entities.is_empty());
        b
    }

    /// The names of the layers the parts of the first block are on, and
    /// the size of the arrowheads of its dimension.
    fn filed(b: &Bench) -> (Vec<&str>, f64) {
        let parts = &b.d.blocks()[0].parts;
        (parts.iter().map(|part| b.d.layers[part.layer].name.as_str()).collect(), parts[1].entity.style().unwrap().arrow)
    }

    #[test]
    fn a_layer_or_a_style_that_a_block_uses_cannot_be_deleted() {
        let mut b = kept();
        assert_eq!(filed(&b), (vec!["HOLES", "0"], 3.0));
        let before = (b.d.filing(), b.d.file_text());
        let layer = "Layer HOLES has 1 object of the block B on it, and a block cannot be changed or deleted yet, so the layer cannot be deleted.";
        let style = "Style ISO has 1 object of the block B drawn in it, and a block cannot be changed or deleted yet, so the style cannot be deleted.";
        for (line, why) in [("layer delete HOLES", layer), ("layer delete HOLES 0", layer), ("dimstyle delete ISO", style), ("dimstyle delete ISO Standard", style)] {
            assert_eq!(b.answer(&[line]), [why], "{line}");
            assert!(b.d.filing() == before.0 && b.d.file_text() == before.1, "{line}");
            assert_eq!(b.c.prompt(), "Command:", "{line}");
        }
        // several blocks are named, with what they have on the layer between them
        b.run(&["layer set HOLES", "circle 0,0 1", "circle 5,0 1", "layer set 0", "select all", "block C 0,0", "delete"]);
        assert_eq!(
            b.answer(&["layer delete HOLES"]),
            ["Layer HOLES has 3 objects of the blocks B and C on it, and a block cannot be changed or deleted yet, so the layer cannot be deleted."]
        );
    }

    #[test]
    fn the_parts_of_a_block_keep_their_layers_and_follow_their_style() {
        let mut b = kept();
        let before = (b.d.filing(), b.d.file_text());
        // a line that deletes a layer and changes the style, and then goes wrong, changes nothing
        let said = b.answer(&["layer delete SPARE dimstyle arrow ISO 5 layer color HOLES nocolor"]);
        assert!(said.last().unwrap().ends_with("The line is refused as a whole: nothing was changed."), "{said:?}");
        assert!(b.d.filing() == before.0 && b.d.file_text() == before.1);
        assert_eq!((filed(&b), b.d.blocks()[0].parts[0].layer), ((vec!["HOLES", "0"], 3.0), 2));
        b.c.log.clear();
        // a layer before it deleted, the part is on the layer it was on, which has moved up
        b.run(&["layer delete SPARE"]);
        assert_eq!((filed(&b), b.d.blocks()[0].parts[0].layer), ((vec!["HOLES", "0"], 3.0), 1));
        // renamed, the layer and the style are still the part's
        b.run(&["layer rename HOLES BORES", "dimstyle rename ISO ISO-25"]);
        assert_eq!(filed(&b).0, ["BORES", "0"]);
        // and the dimension in the block is drawn as its style is, as one in the drawing is
        b.run(&["dimstyle arrow ISO-25 5"]);
        assert_eq!(filed(&b), (vec!["BORES", "0"], 5.0));
        assert_eq!(b.d.blocks()[0].parts[1].entity.style(), Some(b.d.dim_styles()[1].style));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn blocks_are_saved_and_opened_with_the_drawing_and_left_out_of_a_dxf() {
        let dir = format!("{}/target/tmp/unit-blocks", env!("CARGO_MANIFEST_DIR"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = Bench::plate();
        b.run(&["select all", "block PLATE 0,0", "select r 1,0", "block HOLE cen 40,20", "select none"]);
        let (blocks, text) = (b.d.blocks().to_vec(), b.d.file_text());
        assert_eq!(b.answer(&[&format!("save {dir}/plate")]), [format!("Saved {dir}/plate.mcad (2 objects and 2 blocks)")]);
        assert_eq!(std::fs::read_to_string(format!("{dir}/plate.mcad")).unwrap(), text);
        assert_eq!(
            b.answer(&[&format!("save {dir}/plate.dxf")]),
            [format!("Saved {dir}/plate.dxf as DXF (2 objects)"), "Not in the DXF: the 2 blocks.".to_string()]
        );
        // into a window that has another drawing, with a block of the same name
        let mut other = Bench::new();
        other.run(&["line 0,0 5,5", "", "select all", "block HOLE 0,0"]);
        assert_eq!(other.answer(&[&format!("open {dir}/plate")]), [format!("Opened {dir}/plate.mcad (2 objects and 2 blocks), in place of the 1 object that was drawn")]);
        assert_eq!(other.d.blocks(), blocks);
        assert_eq!(other.d.file_text(), text);
        // one block is one block
        let mut one = Bench::plate();
        one.run(&["select all", "block PLATE 0,0"]);
        assert_eq!(one.answer(&[&format!("save {dir}/one")]), [format!("Saved {dir}/one.mcad (2 objects and 1 block)")]);
        assert_eq!(
            one.answer(&[&format!("save {dir}/one.dxf")]),
            [format!("Saved {dir}/one.dxf as DXF (2 objects)"), "Not in the DXF: the 1 block.".to_string()]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A plate with its hole (objects 1 and 2), kept as the block PLATE
    /// with the corner 0,0 as its base point; nothing selected.
    fn with_plate() -> Bench {
        let mut b = Bench::plate();
        b.run(&["select all", "block PLATE 0,0", "select none"]);
        b.c.log.clear();
        b
    }

    /// The insert at place `index`: its block and where it is put.
    fn insert(b: &Bench, index: usize) -> (std::rc::Rc<Block>, Point) {
        match &b.d.entities[index] {
            Entity::Insert { block, at, .. } => (block.clone(), *at),
            other => panic!("object {} is {other:?}", index + 1),
        }
    }

    /// The angle the insert at place `index` is turned by.
    fn turn_of(b: &Bench, index: usize) -> f64 {
        match &b.d.entities[index] {
            Entity::Insert { angle, .. } => *angle,
            other => panic!("object {} is {other:?}", index + 1),
        }
    }

    const POINT: &str = "insert - point to put the base point of the block on:";
    const ANGLE: &str = "insert - angle in degrees, counterclockwise (or a point that way from the point it is on; Enter for 0):";

    #[test]
    fn insert_puts_a_block_into_the_drawing_as_one_object_at_a_point() {
        let mut b = with_plate();
        let before = b.d.entities.clone();
        assert_eq!(
            b.answer(&["insert PLATE 100,50"]),
            ["Block PLATE inserted with its base point 0,0 on 100,50: it is object 3 of 3, one object of 2 parts, on layer 0. The drawing has the block in it once."]
        );
        // one object more, the block itself and the point; what was drawn is as it was
        assert_eq!((b.d.entities.len(), &b.d.entities[..2]), (3, &before[..]));
        let (block, at) = insert(&b, 2);
        assert!(std::rc::Rc::ptr_eq(&block, &b.d.blocks()[0]) && at == p(100.0, 50.0));
        // its parts are where the block has them, 100,50 further on, on their layers
        let placed = b.d.entities[2].placed();
        assert_eq!(placed[0].entity, Entity::straight(vec![p(100.0, 50.0), p(160.0, 50.0), p(160.0, 90.0), p(100.0, 90.0)], true));
        assert_eq!(placed[1].entity, Entity::Circle { center: p(140.0, 70.0), radius: 5.0 });
        assert!(placed.iter().all(|part| part.layer == 0 && part.own == Own::default()));
        // the command has ended with nothing selected, and the block is as it was
        assert_eq!((b.c.prompt(), b.c.selection().len(), b.blocks()[0].parts.clone()), ("Command:", 0, b.parts(&[1, 2])));
        // @ is measured from the point the block was put at
        b.run(&["line @10,0 @0,5", ""]);
        assert_eq!(b.d.entities[3], Entity::Line { a: p(110.0, 50.0), b: p(110.0, 55.0) });
        // the name is taken whatever its capitals, and i is insert
        b.run(&["layer new PARTS", "layer set PARTS"]);
        assert_eq!(
            b.answer(&["i plate -20,-20"]),
            ["Block PLATE inserted with its base point 0,0 on -20,-20: it is object 5 of 5, one object of 2 parts, on layer PARTS. The drawing has the block in it 2 times."]
        );
        assert_eq!((b.d.layer_of(4), insert(&b, 4).1), (1, p(-20.0, -20.0)));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn insert_asks_for_the_name_the_point_and_the_angle() {
        let mut b = with_plate();
        b.run(&["insert"]);
        assert_eq!(b.c.prompt(), "insert - name of the block:");
        // a click is no name, and nothing is shown at the mouse yet
        b.click(40.0, 20.0);
        assert_eq!((b.c.prompt(), b.c.log.len(), b.c.preview(p(5.0, 5.0)).len()), ("insert - name of the block:", 1, 0));
        b.run(&["Plate"]);
        assert_eq!(b.c.prompt(), POINT);
        // the block is shown at the mouse as a click would put it
        let block = b.d.blocks()[0].clone();
        assert_eq!(b.c.preview(p(7.0, 9.0)), [Entity::Insert { block: block.clone(), at: p(7.0, 9.0), angle: 0.0 }]);
        // a click near the far corner of the plate is the corner itself; nothing is put in yet
        b.c.log.clear();
        b.click(60.3, 39.8);
        let said: Vec<&str> = b.c.log.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(said, ["insert - point to put the base point of the block on: end 60,40"]);
        assert_eq!((b.c.prompt(), b.d.entities.len(), b.c.anchor()), (ANGLE, 2, Some(p(60.0, 40.0))));
        // the block is shown on its point, turned the way the mouse is from it, with the line that says which way
        assert_eq!(
            b.c.preview(p(60.0, 55.0)),
            [Entity::Insert { block: block.clone(), at: p(60.0, 40.0), angle: 90.0 }, Entity::Line { a: p(60.0, 40.0), b: p(60.0, 55.0) }]
        );
        assert_eq!(b.c.preview(p(60.0, 40.0)), [Entity::Insert { block: block.clone(), at: p(60.0, 40.0), angle: 0.0 }]);
        // Enter is no turn
        assert_eq!(
            b.answer(&[""]),
            ["Block PLATE inserted with its base point 0,0 on 60,40: it is object 3 of 3, one object of 2 parts, on layer 0. The drawing has the block in it once."]
        );
        assert_eq!((insert(&b, 2).1, turn_of(&b, 2), b.c.prompt()), (p(60.0, 40.0), 0.0, "Command:"));
        // a point typed where it is asked for is followed by the angle too: a number of degrees
        b.run(&["insert PLATE", "cen 101,61"]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), (ANGLE, 3));
        assert_eq!(
            b.answer(&["90"]),
            ["Block PLATE inserted with its base point 0,0 on 100,60, turned 90\u{b0} counterclockwise about that point: it is object 4 of 4, one object of 2 parts, on layer 0. The drawing has the block in it 2 times."]
        );
        assert_eq!((insert(&b, 3).1, turn_of(&b, 3), b.c.prompt()), (p(100.0, 60.0), 90.0, "Command:"));
        // or a point that way from the point the block is on, clicked or typed; @ is still
        // measured from the point the block is on
        b.run(&["insert PLATE", "300,100"]);
        b.click(300.0, 70.0);
        assert!(b.c.log.last().unwrap().text.starts_with("Block PLATE inserted with its base point 0,0 on 300,100, turned 270\u{b0} counterclockwise about that point: it is object 5 of 5,"));
        assert_eq!((insert(&b, 4).1, turn_of(&b, 4)), (p(300.0, 100.0), 270.0));
        b.run(&["line @10,0 @0,5", "", "insert PLATE", "300,300", "@-5,5"]);
        assert_eq!(b.d.entities[5], Entity::Line { a: p(310.0, 100.0), b: p(310.0, 105.0) });
        assert_eq!((insert(&b, 6).1, turn_of(&b, 6)), (p(300.0, 300.0), 135.0));
        // the point itself gives no direction, and a word that is neither is no angle
        b.run(&["insert PLATE", "0,300"]);
        assert_eq!(b.answer(&["0,300"]), ["That is the point the block is put on itself, which gives no direction; give another point, or type the angle."]);
        assert_eq!(
            b.answer(&["sideways"]),
            ["\"sideways\" is not an angle. Type a number of degrees such as 90 or -45, or a point in that direction from the point the block is put on, or press Enter for 0."]
        );
        assert_eq!((b.c.prompt(), b.d.entities.len()), (ANGLE, 7));
        // Escape there puts nothing in, and neither does another command
        b.c.cancel();
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 7));
        b.run(&["insert PLATE", "0,300", "circle 0,300 1"]);
        assert_eq!((b.c.prompt(), b.d.entities.len(), &b.d.entities[7]), ("Command:", 8, &Entity::Circle { center: p(0.0, 300.0), radius: 1.0 }));
        b.c.log.clear();
        // Enter at the empty prompt is insert again; Enter where it asks for the name or the point puts nothing in
        b.run(&["insert PLATE 400,0", ""]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("insert - name of the block:", 9));
        b.run(&["", "insert PLATE", ""]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 9));
        b.run(&["insert PLATE"]);
        b.c.cancel();
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 9));
        // typed by itself where the name is asked for, a word that names a command is that
        // command; on the line of insert it is the name
        b.run(&["insert", "circle 0,0 1"]);
        assert_eq!((b.d.entities.len(), &b.d.entities[9]), (10, &Entity::Circle { center: p(0.0, 0.0), radius: 1.0 }));
        b.run(&["select last", "block circle 0,0", "select none", "insert circle 9,9"]);
        assert_eq!((insert(&b, 10).0.name.as_str(), insert(&b, 10).1), ("circle", p(9.0, 9.0)));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_typed_line_that_stops_at_the_point_puts_the_block_in_unturned_and_one_that_goes_on_gives_the_angle() {
        let mut b = with_plate();
        let at = |b: &Bench| (b.d.entities.len(), insert(b, b.d.entities.len() - 1).1, turn_of(b, b.d.entities.len() - 1), b.c.prompt());
        // the name and the point on one line, and nothing after: the block as it is, at once
        b.run(&["insert PLATE 100,50"]);
        assert_eq!(at(&b), (3, p(100.0, 50.0), 0.0, "Command:"));
        b.run(&["insert", "plate end 161,91"]);
        assert_eq!(at(&b), (4, p(160.0, 90.0), 0.0, "Command:"));
        // or nothing but another command
        assert_eq!(b.answer(&["insert PLATE 0,100 list last"])[1], "object 5 of 5: insert of block PLATE   at 0,100   angle 0\u{b0}   base point 0,0   2 parts");
        b.c.cancel();
        // with the angle after the point, the block is turned by it; a point there is the way it is turned
        // the way to the centre of the hole that was drawn, which a snap word finds
        let to_hole = p(0.0, 200.0).angle_to(p(40.0, 20.0));
        for (line, angle, said) in [
            ("insert PLATE 0,200 90", 90.0, "turned 90\u{b0} counterclockwise".to_string()),
            ("insert PLATE 0,200 180", 180.0, "turned 180\u{b0} counterclockwise".to_string()),
            ("insert PLATE 0,200 -90", -90.0, "turned 90\u{b0} clockwise".to_string()),
            ("insert PLATE 0,200 22.5", 22.5, "turned 22.5\u{b0} counterclockwise".to_string()),
            ("insert PLATE 0,200 450", 450.0, "turned 450\u{b0} counterclockwise".to_string()),
            ("i plate 0,200 0,150", 270.0, "turned 270\u{b0} counterclockwise".to_string()),
            ("insert PLATE 0,200 @-7,7", 135.0, "turned 135\u{b0} counterclockwise".to_string()),
            ("insert PLATE 0,200 cen 41,21", to_hole, format!("turned {}\u{b0} counterclockwise", fmt_exact(to_hole))),
        ] {
            let count = b.d.entities.len();
            let last = b.answer(&[line]).pop().unwrap();
            assert!(last.contains(&format!("on 0,200, {said} about that point: it is object")), "{line}: {last}");
            assert_eq!(at(&b), (count + 1, p(0.0, 200.0), angle, "Command:"), "{line}");
        }
        assert!(to_hole > 270.0 && to_hole < 360.0);
        // any number of whole turns is no turn
        for whole in ["0", "360", "-720", "-0"] {
            let last = b.answer(&[&format!("insert PLATE 500,0 {whole}")]).pop().unwrap();
            assert!(last.starts_with("Block PLATE inserted with its base point 0,0 on 500,0: it is object"), "{whole}: {last}");
            assert!(turn_of(&b, b.d.entities.len() - 1).to_bits() == 0, "{whole}");
        }
        // the point on a line by itself is followed by the angle on the same line or the next
        b.run(&["insert PLATE", "0,-100 180"]);
        assert_eq!(at(&b).2, 180.0);
        b.run(&["insert PLATE", "0,-100"]);
        assert_eq!(b.c.prompt(), ANGLE);
        b.run(&["-45"]);
        assert_eq!(at(&b).2, -45.0);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    /// The base point of the block lands on the point it is put at to
    /// the last bit, whatever the two are, and every other point of the
    /// block is that point plus how far it is from the base point.
    #[test]
    fn an_inserted_block_has_its_base_point_on_the_point_and_the_rest_as_far_from_it() {
        let mut b = Bench::new();
        b.run(&["circle 0.1,0.7 2", "line 0.1,0.7 3.3,-1.9", "", "polyline 0.1,5 7.7,0.7 a 9.9,3.1 l 0.30000000000000004,0.7", ""]);
        b.run(&["select all", "block ODD 0.1,0.7", "select none"]);
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut any = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 2_000_001) as f64 / 7.0 - 100_000.0
        };
        let mut points = vec![p(0.30000000000000004, -7.333333333333333), p(0.1, 0.7), p(0.1, 123.456), p(0.0, 1e-9), p(1e15, 0.7)];
        points.extend((0..200).map(|_| p(any(), any())));
        let base = p(0.1, 0.7);
        for (nth, at) in points.into_iter().enumerate() {
            b.run(&[&format!("insert ODD {},{}", fmt_exact(at.x), fmt_exact(at.y))]);
            let index = 3 + nth;
            assert_eq!(insert(&b, index).1.x.to_bits(), at.x.to_bits(), "{at:?}");
            assert_eq!(insert(&b, index).1.y.to_bits(), at.y.to_bits(), "{at:?}");
            let placed = b.d.entities[index].placed();
            // what is on the base point in the block is on the point, exactly
            let (Entity::Circle { center, radius }, Entity::Line { a, b: far }) = (&placed[0].entity, &placed[1].entity) else { panic!("{placed:?}") };
            assert_eq!((center.x.to_bits(), center.y.to_bits(), *radius), (at.x.to_bits(), at.y.to_bits(), 2.0), "{at:?}");
            assert_eq!((a.x.to_bits(), a.y.to_bits()), (at.x.to_bits(), at.y.to_bits()), "{at:?}");
            // every other point is the point plus its distance from the base point, rounded once;
            // a coordinate the insert does not move is the one the block has
            let on = |q: Point| p(if at.x == base.x { q.x } else { at.x + (q.x - base.x) }, if at.y == base.y { q.y } else { at.y + (q.y - base.y) });
            assert_eq!(*far, on(p(3.3, -1.9)), "{at:?}");
            let Entity::Polyline { verts, closed: false } = &placed[2].entity else { panic!("{placed:?}") };
            let corners: Vec<Point> = verts.iter().map(|v| v.p).collect();
            assert_eq!(corners, [on(p(0.1, 5.0)), on(p(7.7, 0.7)), on(p(9.9, 3.1)), on(p(0.1 + 0.2, 0.7))], "{at:?}");
            // and the bulges are the block's: an arc side is the arc it was
            let Entity::Polyline { verts: drawn, .. } = &b.d.entities[2] else { panic!() };
            assert!(drawn[1].bulge != 0.0 && verts.iter().map(|v| v.bulge.to_bits()).eq(drawn.iter().map(|v| v.bulge.to_bits())));
        }
        // put on its own base point, the block is where it was drawn, to the bit
        let own = b.d.entities[4].placed();
        assert_eq!(own.iter().map(|part| &part.entity).collect::<Vec<_>>(), b.d.entities[..3].iter().collect::<Vec<_>>());
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    /// The numbers of these objects to the last bit: what `{:?}` writes
    /// of a number tells any two apart, and 0 from -0.
    fn bits(entities: &[Entity]) -> Vec<String> {
        entities.iter().map(|entity| format!("{entity:?}")).collect()
    }

    #[test]
    fn a_quarter_and_a_half_turn_put_every_point_of_the_block_where_rotate_puts_it() {
        let mut b = with_plate();
        // the plate 60 by 40 with its hole at 40,20, put on 100,50 by its corner 0,0
        for (angle, corners, hole) in [
            ("90", [(100.0, 50.0), (100.0, 110.0), (60.0, 110.0), (60.0, 50.0)], (80.0, 90.0)),
            ("180", [(100.0, 50.0), (40.0, 50.0), (40.0, 10.0), (100.0, 10.0)], (60.0, 30.0)),
            ("270", [(100.0, 50.0), (100.0, -10.0), (140.0, -10.0), (140.0, 50.0)], (120.0, 10.0)),
            ("-90", [(100.0, 50.0), (100.0, -10.0), (140.0, -10.0), (140.0, 50.0)], (120.0, 10.0)),
            ("-180", [(100.0, 50.0), (40.0, 50.0), (40.0, 10.0), (100.0, 10.0)], (60.0, 30.0)),
            ("450", [(100.0, 50.0), (100.0, 110.0), (60.0, 110.0), (60.0, 50.0)], (80.0, 90.0)),
        ] {
            b.run(&[&format!("insert PLATE 100,50 {angle}")]);
            let placed: Vec<Entity> = b.d.entities.last().unwrap().placed().into_iter().map(|part| part.entity).collect();
            let wanted = [Entity::straight(corners.iter().map(|&(x, y)| p(x, y)).collect(), true), Entity::Circle { center: p(hole.0, hole.1), radius: 5.0 }];
            // to the bit, and with no -0 where a coordinate comes to nothing
            assert_eq!(bits(&placed), bits(&wanted), "{angle}");
        }
        // a base point and a point with digits to them, and a part that is a text: the point
        // of the block that is on the base point is on the point, and the text reads turned
        let mut b = Bench::new();
        b.run(&["circle 0.5,0.25 2", "line 0.5,0.25 3.5,-1.75", "", "text 1.5,1.25 2 15 M6", "select all", "block ODD 0.5,0.25", "select none"]);
        b.run(&["insert ODD 100.5,0.75 90", "insert ODD 100.5,0.75 180"]);
        let quarter: Vec<Entity> = b.d.entities[3].placed().into_iter().map(|part| part.entity).collect();
        assert_eq!(bits(&quarter[..2]), bits(&[Entity::Circle { center: p(100.5, 0.75), radius: 2.0 }, Entity::Line { a: p(100.5, 0.75), b: p(102.5, 3.75) }]));
        assert!(matches!(&quarter[2], Entity::Text { at, angle, height, .. } if *at == p(99.5, 1.75) && *angle == 105.0 && *height == 2.0), "{quarter:?}");
        let half: Vec<Entity> = b.d.entities[4].placed().into_iter().map(|part| part.entity).collect();
        assert_eq!(bits(&half[..2]), bits(&[Entity::Circle { center: p(100.5, 0.75), radius: 2.0 }, Entity::Line { a: p(100.5, 0.75), b: p(97.5, 2.75) }]));
        assert!(matches!(&half[2], Entity::Text { at, angle, .. } if *at == p(99.5, -0.25) && *angle == 195.0), "{half:?}");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    /// A block put in at an angle is the block put in as it is, taken
    /// apart and rotated about its point by that angle: every number of
    /// every part the same to the last bit, whatever the parts, the
    /// point and the angle are. The blocks are the drawings the examples
    /// made before there were blocks, each kept whole as one.
    #[test]
    fn a_block_put_in_at_an_angle_is_what_rotate_makes_of_it_put_in_as_it_is() {
        let dir = format!("{}/tests/format-1", env!("CARGO_MANIFEST_DIR"));
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        let angles = ["90", "180", "270", "-90", "45", "30", "-30.1", "0.1", "359.99", "3690", "0.000000001", "123.456"];
        let places = [("0,0", "100,50"), ("7.3,-2.1", "1003.7,250.9"), ("0.1,0.7", "0.30000000000000004,-7.333333333333333"), ("12.5,40", "12.5,40")];
        let (mut blocks, mut parts, mut kinds) = (0, 0, std::collections::BTreeSet::new());
        for (nth, name) in names.iter().enumerate() {
            let mut b = Bench::new();
            b.run(&[&format!("open {dir}/{name}"), "select all"]);
            if b.c.selection().is_empty() {
                continue;
            }
            // each drawing with a base point and a point of its own, and every angle in its turn
            let (base, at) = places[nth % places.len()];
            b.run(&[&format!("block ALL {base}"), "select none"]);
            let count = b.d.blocks()[0].parts.len();
            blocks += 1;
            for angle in angles {
                // as it is, taken apart, and rotated: the first part where the insert was, the rest after it
                let first = b.d.entities.len();
                b.run(&[&format!("insert ALL {at}"), "select last", "explode", &format!("rotate {at} {angle}"), "select none"]);
                let rotated = bits(&b.d.entities[first..]);
                assert_eq!(rotated.len(), count, "{name}");
                // put in at the angle: its parts where they are, and the objects it is taken apart into
                let turned = b.d.entities.len();
                b.run(&[&format!("insert ALL {at} {angle}")]);
                assert_eq!(b.d.entities.len(), turned + 1, "{name} {angle}");
                let placed: Vec<Entity> = b.d.entities[turned].placed().into_iter().map(|part| part.entity).collect();
                assert_eq!(bits(&placed), rotated, "{name} at {at} turned {angle}");
                b.run(&["select last", "explode", "select none"]);
                assert_eq!(bits(&b.d.entities[turned..]), rotated, "{name} at {at} turned {angle}, exploded");
                parts += count;
                kinds.extend(placed.iter().map(|part| format!("{part:?}").split(' ').next().unwrap().to_string()));
            }
            assert!(b.errors().is_empty(), "{name}: {:?}", b.errors());
        }
        assert_eq!((names.len(), blocks), (63, 63));
        assert_eq!(parts, 10_272);
        assert_eq!(kinds.into_iter().collect::<Vec<_>>(), ["Angular", "Arc", "Circle", "Dimension", "Hatch", "Leader", "Line", "Polyline", "Radial", "Text"]);
    }

    #[test]
    fn a_turned_block_is_listed_pointed_at_snapped_to_moved_saved_and_taken_apart_as_it_is_turned() {
        let dir = format!("{}/target/tmp/unit-turned", env!("CARGO_MANIFEST_DIR"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = with_plate();
        // the plate stood on end to the left of 200,0, with its hole at 180,40
        b.run(&["insert PLATE 200,0 90"]);
        assert_eq!(
            b.answer(&["list last"]),
            [
                "object 3 of 3: insert of block PLATE   at 200,0   angle 90\u{b0}   base point 0,0   2 parts",
                "  part 1 of 2: polyline, closed, 4 vertices",
                "  1  200,0    line to 2   length 60   angle 90\u{b0}",
                "  2  200,60   line to 3   length 40   angle 180\u{b0}",
                "  3  160,60   line to 4   length 60   angle 270\u{b0}",
                "  4  160,0    line to 1   length 40   angle 0\u{b0}",
                "  total length 200   area 2400",
                "  part 2 of 2: circle   center 180,40   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            ]
        );
        b.c.cancel();
        // it is pointed at, boxed and snapped to where it is turned to, not where it would lie unturned
        let reach = 2.0;
        assert_eq!((b.d.pick(p(180.0, 45.0), reach), b.d.pick(p(245.0, 20.0), reach), b.d.pick(p(230.0, 0.0), reach)), (Some(2), None, None));
        assert_eq!(select::in_box(&b.d, p(155.0, -5.0), p(205.0, 65.0), true), [2]);
        assert_eq!(select::in_box(&b.d, p(205.0, -5.0), p(265.0, 45.0), true), Vec::<usize>::new());
        assert_eq!(crate::snap::nearest_of(&b.d, crate::snap::Mode::Center, p(181.0, 41.0), None), Some(p(180.0, 40.0)));
        assert_eq!(crate::snap::nearest_of(&b.d, crate::snap::Mode::End, p(161.0, 61.0), None), Some(p(160.0, 60.0)));
        assert_eq!(crate::snap::nearest_of(&b.d, crate::snap::Mode::Mid, p(181.0, 61.0), None), Some(p(180.0, 60.0)));
        let bounds = b.d.entities[2].bounds();
        assert_eq!((bounds.min, bounds.max), (p(160.0, 0.0), p(200.0, 60.0)));
        // moved, copied and put in rows it is turned as it was
        b.run(&["select 180,45", "move 200,0 300,0.5", "copy 0,0 @0,100", "array r 2 1 -100"]);
        assert_eq!((b.d.entities.len(), b.c.selection()), (5, &[2usize][..]));
        assert_eq!([insert(&b, 2).1, insert(&b, 3).1, insert(&b, 4).1], [p(300.0, 0.5), p(300.0, 100.5), p(300.0, -99.5)]);
        assert!((2..5).all(|i| turn_of(&b, i) == 90.0));
        assert_eq!(b.d.entities[3].placed()[1].entity, Entity::Circle { center: p(280.0, 140.5), radius: 5.0 });
        // a stretch takes it by its point
        b.run(&["select none", "stretch 295,95 305,105 0,0 0,1"]);
        assert_eq!((insert(&b, 3).1, turn_of(&b, 3)), (p(300.0, 101.5), 90.0));
        // rotate still leaves an inserted block alone
        b.run(&["select 280,146.5"]);
        assert_eq!(
            b.answer(&["rotate 0,0 90"]),
            ["Object 4 (insert) selected; 1 in the selection.", "Object 4 is an inserted block, and an inserted block cannot be rotated yet. Leave inserted blocks out of the selection, or explode them first. Nothing changed."][1..]
        );
        // saved with its angle after its point, and opened as it was
        b.run(&["insert PLATE 0,-100 -22.5", "select none"]);
        let text = b.d.file_text();
        assert!(
            text.ends_with("object 2 layer 0\n  insert \"PLATE\" 300,0.5 turned 90\nobject 3 layer 0\n  insert \"PLATE\" 300,101.5 turned 90\nobject 4 layer 0\n  insert \"PLATE\" 300,-99.5 turned 90\nobject 5 layer 0\n  insert \"PLATE\" 0,-100 turned -22.5\nend 6\n"),
            "{text}"
        );
        assert_eq!(b.answer(&[&format!("save {dir}/turned")]), [format!("Saved {dir}/turned.mcad (6 objects and 1 block)")]);
        let mut other = Bench::new();
        other.run(&[&format!("open {dir}/turned")]);
        assert_eq!((other.d.file_text(), bits(&other.d.entities)), (text, bits(&b.d.entities)));
        assert!((2..6).all(|i| std::rc::Rc::ptr_eq(&insert(&other, i).0, &other.d.blocks()[0])));
        // taken apart, its parts are objects where it had them
        b.run(&["select 280,146.5"]);
        assert_eq!(
            b.answer(&["explode"]),
            ["Object 4 (insert of block PLATE at 300,101.5, turned 90\u{b0}) exploded into 2 objects (1 polyline and 1 circle): part 1 is still object 4, and part 2 is object 7."]
        );
        assert_eq!(b.d.entities[3], Entity::straight(vec![p(300.0, 101.5), p(300.0, 161.5), p(260.0, 161.5), p(260.0, 101.5)], true));
        assert_eq!(b.d.entities[6], Entity::Circle { center: p(280.0, 141.5), radius: 5.0 });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_block_that_is_not_there_is_refused_by_its_name() {
        // no block at all: insert says so and ends; with a name on the line the name is refused
        let mut b = Bench::plate();
        let none = "The drawing has no block to insert. Select some objects and type block to make one of them.";
        assert_eq!(b.answer(&["insert"]), [none]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["insert PLATE 10,10"]), [none]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 2));
        // a name no block has: the blocks there are, are named, and insert goes on asking
        b.run(&["select all", "block PLATE 0,0", "select r 1,0", "block HOLE cen 40,20", "select none"]);
        assert_eq!(b.answer(&["insert NUT 10,10"]), ["There is no block NUT. The drawing has the blocks PLATE and HOLE."]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("insert - name of the block:", 2));
        // a word that is no point where the point is asked for
        assert_eq!(b.answer(&["hole here"]), ["\"here\" is not a point. Type 10,20 or @5,0 or @50<30, or click."]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("insert - point to put the base point of the block on:", 2));
        // the point typed by itself is followed by the angle, and Enter there is no turn
        b.run(&["5,5", ""]);
        assert_eq!((b.d.entities.len(), insert(&b, 2).0.name.as_str(), b.c.prompt()), (3, "HOLE", "Command:"));
        // one block is named by itself, and of many the first eight
        let mut one = with_plate();
        assert_eq!(one.answer(&["insert X 0,0"]), ["There is no block X. The drawing has the block PLATE."]);
        one.c.cancel();
        one.run(&["select all"]);
        for n in 1..=9 {
            one.run(&[&format!("block B{n} 0,0")]);
        }
        assert_eq!(one.answer(&["insert X 0,0"]), ["There is no block X. The drawing has 10 blocks, among them PLATE, B1, B2, B3, B4, B5, B6 and B7."]);
    }

    #[test]
    fn an_inserted_block_is_selected_moved_copied_and_deleted_as_one_object() {
        let mut b = with_plate();
        b.run(&["insert PLATE 100,0", "insert PLATE 100,100"]);
        // a click on its outline, a typed point on its hole and a window round it take all of it
        b.c.pick_at(p(130.0, 0.0), false, &b.d, &b.v);
        assert_eq!(b.c.selection(), [2]);
        b.run(&["select none"]);
        assert_eq!(b.answer(&["select 145,20"])[0], "Object 3 (insert) selected; 1 in the selection.");
        b.run(&["select none", "select w 95,95 165,145"]);
        assert_eq!(b.c.selection(), [3]);
        // a window with only the hole in it has not all of the block; a crossing box has
        b.run(&["select none", "select w 130,110 150,130"]);
        assert_eq!(b.c.selection().len(), 0);
        b.run(&["select c 130,110 150,130"]);
        assert_eq!(b.c.selection(), [3]);
        // moved, it is the same block at another point; copied, another object of it
        assert_eq!(b.answer(&["move 100,100 100.5,120.25"]), ["1 object selected.", "Moved 1 object by 0.5,20.25."]);
        assert_eq!(insert(&b, 3).1, p(100.5, 120.25));
        assert_eq!(b.d.entities[3].placed()[1].entity, Entity::Circle { center: p(140.5, 140.25), radius: 5.0 });
        b.run(&["copy 0,0 @0,-200"]);
        assert_eq!((b.d.entities.len(), insert(&b, 4).1), (5, p(100.5, -79.75)));
        assert!(std::rc::Rc::ptr_eq(&insert(&b, 4).0, &b.d.blocks()[0]));
        // an array in rows, and one round a centre that carries its copies as they stand
        b.run(&["array r 1 3 70"]);
        assert_eq!((insert(&b, 5).1, insert(&b, 6).1), (p(170.5, 120.25), p(240.5, 120.25)));
        // a stretch takes it whole when the point it is put at is in the box, and not otherwise
        b.run(&["select none", "stretch 95,-5 105,5 0,0 1,2"]);
        assert_eq!(insert(&b, 2).1, p(101.0, 2.0));
        assert_eq!(
            b.answer(&["stretch 150,-5 170,45"]),
            ["Box 150,-5 to 170,45: no end, corner or center of an object is in it, so there is nothing to stretch. Give the other corner again."]
        );
        b.c.cancel();
        b.c.log.clear();
        assert_eq!(insert(&b, 2).1, p(101.0, 2.0));
        // deleted, it is gone and the block is still there to put in again
        b.run(&["select all", "delete"]);
        assert_eq!((b.d.entities.len(), b.names()), (0, vec!["PLATE"]));
        b.run(&["insert PLATE 0,0"]);
        assert_eq!(b.d.entities[0].placed().iter().map(|part| part.entity.clone()).collect::<Vec<_>>(), b.blocks()[0].parts.iter().map(|part| part.entity.clone()).collect::<Vec<_>>());
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn what_would_turn_resize_or_cut_an_inserted_block_is_refused() {
        let mut b = with_plate();
        b.run(&["insert PLATE 100,0", "line 90,20 200,20", "", "select 130,0"]);
        let before = (b.d.file_text(), b.c.selection().to_vec());
        let whole = "it is its block, whole, put at a point. It can be moved, copied and deleted, and explode makes objects of its parts. Nothing changed.";
        let leave = "Leave inserted blocks out of the selection, or explode them first. Nothing changed.";
        for (lines, why) in [
            (&["rotate 100,0 90"][..], format!("Object 3 is an inserted block, and an inserted block cannot be rotated yet. {leave}")),
            (&["scale 100,0 2"], format!("Object 3 is an inserted block, and an inserted block cannot be scaled yet. {leave}")),
            (&["block TWICE 0,0"], format!("Object 3 is an inserted block, and an inserted block cannot be made part of a block yet. {leave}")),
            (&["array p 0,0 4 360 y"], "Object 3 is an inserted block, and an inserted block cannot be turned as it goes round yet. Type n to carry the copies round as they stand. Nothing changed.".to_string()),
            (&["select none", "offset 5 130,0 130,-20"], format!("Object 3 is an inserted block and cannot be offset: {whole}")),
            (&["select none", "break 130,0 140,0"], format!("Object 3 is an inserted block and cannot be broken: {whole}")),
            (&["select none", "fillet 2 130,0 150,20"], format!("Object 3 is an inserted block and cannot be filleted: {whole}")),
            (&["select none", "select 150,20", "trim 160,10"], "Object 3 (insert) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed.".to_string()),
            (&["select none", "dim", "", "130,0"], "Object 3 (insert) is a block, and a dimension is not attached to a part of one. Give the two points themselves: a snap finds the ends and corners of its parts.".to_string()),
            (&["select none", "dra 140,25"], "Object 3 (insert) is a block, and a radius is not measured of a part of one. Point at a circle, an arc or an arc side of a polyline.".to_string()),
        ] {
            b.c.log.clear();
            b.run(lines);
            assert_eq!(b.errors(), [why.as_str()], "{lines:?}");
            b.c.cancel();
            assert_eq!(b.d.file_text(), before.0, "{lines:?}");
            b.run(&["select none", "select 130,0"]);
            assert_eq!(b.c.selection(), before.1);
        }
        // with other objects selected beside it the refusal counts the inserts
        b.run(&["insert PLATE 300,0", "select all"]);
        assert_eq!(
            b.answer(&["rotate 0,0 90"]),
            ["3 of the 5 objects selected are inserted blocks, and an inserted block cannot be rotated yet. Leave inserted blocks out of the selection, or explode them first. Nothing changed."]
                .iter()
                .map(|line| line.replace("3 of the 5", "2 of the 5"))
                .collect::<Vec<_>>()
        );
        // the array that was refused goes on asking, and n carries the block round as it stands
        b.run(&["select none", "select 130,0", "array p 0,0 4 360 y"]);
        assert_eq!(b.c.prompt(), "array - turn the copies as they go round? y or n (Enter for y):");
        b.run(&["n", "100,0"]);
        assert_eq!(b.d.entities.len(), 8);
        assert_eq!([insert(&b, 5).1, insert(&b, 6).1, insert(&b, 7).1], [p(0.0, 100.0), p(-100.0, 0.0), p(0.0, -100.0)]);
    }

    #[test]
    fn explode_makes_objects_of_the_parts_of_an_inserted_block() {
        let mut b = Bench::new();
        b.run(&["layer new HOLES red 0.35 center", "rectangle 0,0 60,40", "layer set HOLES", "circle 40,20 5", "select last", "properties scale 0.5"]);
        b.run(&["layer set 0", "text 5,5 3 0 PLATE", "select all", "block PLATE 0,0", "select none"]);
        b.run(&["layer new PARTS", "layer set PARTS", "line -5,-5 -1,-1", "", "insert PLATE 100,0", "insert PLATE 200,0", "line -9,-9 -8,-8", ""]);
        // the second has a colour and a line type scale of its own
        b.run(&["select 230,0", "properties color yellow", "properties scale 3", "select 130,0"]);
        b.c.log.clear();
        b.run(&["explode"]);
        let said: Vec<&str> = b.c.log.iter().filter(|l| l.kind == LogKind::Info).map(|l| l.text.as_str()).collect();
        assert_eq!(
            said,
            [
                "Object 5 (insert of block PLATE at 100,0) exploded into 3 objects (1 polyline, 1 circle and 1 text): part 1 is still object 5, and parts 2 and 3 are objects 8 and 9.",
                "Object 6 (insert of block PLATE at 200,0) exploded into 3 objects (1 polyline, 1 circle and 1 text): part 1 is still object 6, and parts 2 and 3 are objects 10 and 11.",
            ]
        );
        // the parts are objects where the inserts had them, the first of each in its place
        assert_eq!(b.d.entities.len(), 11);
        assert_eq!(b.d.entities[4], Entity::straight(vec![p(100.0, 0.0), p(160.0, 0.0), p(160.0, 40.0), p(100.0, 40.0)], true));
        assert_eq!(b.d.entities[7], Entity::Circle { center: p(140.0, 20.0), radius: 5.0 });
        assert!(matches!(&b.d.entities[8], Entity::Text { at, lines, .. } if *at == p(105.0, 5.0) && lines == &["PLATE"]));
        assert_eq!(b.d.entities[9], Entity::Circle { center: p(240.0, 20.0), radius: 5.0 });
        // each on the layer of its part and with what the part had of its own
        let filed: Vec<(usize, Own)> = [4, 7, 8].iter().map(|&i| b.d.filed(i)).collect();
        assert_eq!(filed, [(0, Own::default()), (1, Own::default().scaled(0.5)), (0, Own::default())]);
        // or, where the insert had something of its own, with that: it was drawn so
        let yellow = b.d.own(5).color;
        assert!(yellow.is_some());
        let filed: Vec<(usize, Own)> = [5, 9, 10].iter().map(|&i| b.d.filed(i)).collect();
        assert_eq!(filed, [(0, Own { color: yellow, ..Own::default() }.scaled(3.0)), (1, Own { color: yellow, ..Own::default() }.scaled(1.5)), (0, Own { color: yellow, ..Own::default() }.scaled(3.0))]);
        // the lines before and after are where they were, and the parts are what is selected
        assert!(matches!(b.d.entities[3], Entity::Line { .. }) && matches!(b.d.entities[6], Entity::Line { .. }));
        assert_eq!(b.c.selection(), [4, 5, 7, 8, 9, 10]);
        // the block is still there, and what is no polyline and no insert is one piece
        assert_eq!(b.names(), ["PLATE"]);
        b.run(&["select none", "select 140,25"]);
        assert_eq!(b.answer(&["explode"]), ["Object 8 (circle) is one piece already; explode takes polylines and inserted blocks apart. Nothing changed."]);
    }

    #[test]
    fn the_parts_of_an_inserted_block_are_seen_as_their_layers_are_and_follow_the_block() {
        let mut b = Bench::new();
        b.run(&["layer new SPARE", "layer new HOLES red 0.35 center", "rectangle 0,0 60,40", "layer set HOLES", "circle 40,20 5"]);
        b.run(&["dimstyle new ISO", "dimstyle set ISO", "layer set 0", "dim 0,0 60,0 30,-10", "dimstyle set Standard"]);
        b.run(&["select all", "block PLATE 0,0", "select none", "insert PLATE 100,0"]);
        let shares = |b: &Bench| std::rc::Rc::ptr_eq(&insert(b, 3).0, &b.d.blocks()[0]);
        assert!(shares(&b));
        // each part is drawn as its layer has it, whatever layer the insert is on
        let looks = |b: &Bench| b.d.entities[3].placed().iter().map(|part| b.d.part_look(3, part)).collect::<Vec<_>>();
        let (plain, hole) = (b.d.look(0), b.d.look(1));
        assert_eq!(looks(&b), [plain, hole, plain]);
        assert_ne!(plain, hole);
        // with its hole's layer off, the insert is its outline and its dimension: nothing is
        // pointed at where the hole was, no snap finds its centre, and a box round it is empty
        b.run(&["layer off HOLES"]);
        let reach = 2.0;
        assert_eq!((b.d.pick(p(145.0, 20.0), reach), b.d.pick(p(130.0, 0.0), reach)), (None, Some(3)));
        assert_eq!(crate::snap::nearest_of(&b.d, crate::snap::Mode::Center, p(141.0, 21.0), None), None);
        assert_eq!(crate::snap::nearest_of(&b.d, crate::snap::Mode::End, p(161.0, 41.0), None), Some(p(160.0, 40.0)));
        assert_eq!(select::in_box(&b.d, p(130.0, 10.0), p(150.0, 30.0), true), Vec::<usize>::new());
        assert_eq!(
            b.answer(&["insert PLATE 0,100"]),
            ["Block PLATE inserted with its base point 0,0 on 0,100: it is object 5 of 5, one object of 3 parts, on layer 0. The drawing has the block in it 2 times. \
              1 of its parts is on a layer that is off or frozen and is not seen."]
        );
        // with the layer of the insert itself off, nothing of it is
        b.run(&["layer on HOLES", "layer new PARTS", "select 130,0", "properties layer PARTS", "select none", "layer off PARTS"]);
        assert_eq!((b.d.pick(p(145.0, 20.0), reach), b.d.pick(p(130.0, 0.0), reach)), (None, None));
        b.run(&["layer on PARTS"]);
        assert_eq!(b.d.pick(p(145.0, 20.0), reach), Some(3));
        // a layer deleted before the hole's, a style changed and a refused line that put both back:
        // the insert has the block as it is now each time
        let arrow = |b: &Bench| b.d.entities[3].placed()[2].entity.style().unwrap().arrow;
        let said = b.answer(&["layer delete SPARE dimstyle arrow ISO 5 layer color HOLES nocolor"]);
        assert!(said.last().unwrap().ends_with("The line is refused as a whole: nothing was changed."), "{said:?}");
        assert!(shares(&b) && looks(&b) == [plain, hole, plain] && arrow(&b) == 3.0);
        b.run(&["layer delete SPARE", "dimstyle arrow ISO 5"]);
        assert!(shares(&b) && looks(&b) == [plain, hole, plain] && arrow(&b) == 5.0);
        assert_eq!(b.d.entities[3].placed()[1].layer, 1);
        // what the insert has of its own goes before what its parts have
        b.run(&["select 130,0", "properties color yellow", "select none"]);
        let yellow = b.d.own(3).color.unwrap();
        assert!(looks(&b).iter().all(|look| look.color == yellow) && looks(&b)[1].line_type == hole.line_type);
        assert!(b.errors().len() == 1, "{:?}", b.errors());
    }

    #[test]
    fn inserted_blocks_are_listed_saved_and_opened_and_left_out_of_a_dxf() {
        let dir = format!("{}/target/tmp/unit-inserts", env!("CARGO_MANIFEST_DIR"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = with_plate();
        b.run(&["insert PLATE 100.1,0.3", "insert PLATE 0,-50"]);
        assert_eq!(
            b.answer(&["list 130,0.3"]),
            [
                "object 3 of 4: insert of block PLATE   at 100.1,0.3   angle 0\u{b0}   base point 0,0   2 parts",
                "  part 1 of 2: polyline, closed, 4 vertices",
                "  1  100.1,0.3    line to 2   length 60   angle 0°",
                "  2  160.1,0.3    line to 3   length 40   angle 90°",
                "  3  160.1,40.3   line to 4   length 60   angle 180°",
                "  4  100.1,40.3   line to 1   length 40   angle 270°",
                "  total length 200   area 2400",
                "  part 2 of 2: circle   center 140.1,20.3   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            ]
        );
        b.c.cancel();
        let text = b.d.file_text();
        assert!(text.starts_with("minicad drawing 2\n") && text.ends_with("object 2 layer 0\n  insert \"PLATE\" 100.1,0.3\nobject 3 layer 0\n  insert \"PLATE\" 0,-50\nend 4\n"), "{text}");
        assert_eq!(b.answer(&[&format!("save {dir}/plates")]), [format!("Saved {dir}/plates.mcad (4 objects and 1 block)")]);
        assert_eq!(
            b.answer(&[&format!("save {dir}/plates.dxf")]),
            [
                format!("Saved {dir}/plates.dxf as DXF (2 of 4 objects)"),
                "Not in the DXF: 2 inserts (dimensions, hatches, leaders and inserted blocks are not written yet); the 1 block.".to_string()
            ]
        );
        // opened, the inserts are the block of the file, and go on as those that were saved
        let mut other = Bench::new();
        other.run(&[&format!("open {dir}/plates")]);
        assert_eq!(other.d.file_text(), text);
        assert!((2..4).all(|i| std::rc::Rc::ptr_eq(&insert(&other, i).0, &other.d.blocks()[0])));
        assert_eq!(other.d.entities, b.d.entities);
        for bench in [&mut b, &mut other] {
            bench.run(&["select 130,0.3", "move 0,0 @1,1", "select none", "insert PLATE 7,7"]);
        }
        assert_eq!(other.d.file_text(), b.d.file_text());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
