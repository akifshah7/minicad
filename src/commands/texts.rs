//! The `text`, `mtext` and `textedit` commands.
//!
//! `text` asks for the point the text is written from, its height, the
//! angle it reads at, and then the text: `text 10,20 3.5 45 SLOT 4 WIDE`.
//! Once the angle is known, the rest of the typed line is the text, as it
//! is, spaces and all; no word of it is an option or the name of a
//! command. `mtext` asks the same and then takes one line of a note after
//! another until Enter on an empty line. `left`, `centre` or `right`
//! before the point says which point of the baseline it is.
//!
//! `textedit` is pointed at a text and then changes one thing of it at a
//! time until Enter: the words of a line, a line more or less, the height,
//! the angle or the justification. The point of the text stays where it
//! is through all of them. Pointed at a leader it asks for the new words
//! of its note, which is all of a leader that is written, and ends.

use super::{Active, Commands};
use crate::coords::number;
use crate::drawing::{Drawing, Entity};
use crate::geom::{Point, fmt_exact, fmt_point_exact};
use crate::text::{self, Justify};

/// What `text`, `mtext` or `textedit` is asking for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask {
    /// `text`, or with `note` `mtext`: the point it is written from.
    Place { note: bool, justify: Justify },
    /// The height of a capital.
    Height { note: bool, justify: Justify, at: Point },
    /// The angle it reads at.
    Angle { note: bool, justify: Justify, at: Point, height: f64 },
    /// The text itself: the rest of the typed line. `made` is the place in
    /// the drawing of a note that has its first line, which is the last
    /// object drawn; each further line is added to it.
    Words { note: bool, justify: Justify, at: Point, height: f64, angle: f64, made: Option<usize> },
    /// `textedit`: the text to change.
    Pick,
    /// What to change of the text at place `index` in the drawing.
    Change { index: usize },
    /// The words of its line `line`, counted from 0, or of a line to add:
    /// the rest of the typed line.
    Line { index: usize, line: Option<usize> },
    /// The number of the line to give new words, or without `replace` to
    /// take out.
    Which { index: usize, replace: bool },
    NewHeight { index: usize },
    /// Its new angle: a number, or a point that way from `at`, its point.
    NewAngle { index: usize, at: Point },
    NewJustify { index: usize },
}

const DEG: &str = "\u{b0}";

/// The lines of the text at place `index`, if that is still a text.
fn lines_of(drawing: &Drawing, index: usize) -> Option<&Vec<String>> {
    match drawing.entities.get(index) {
        Some(Entity::Text { lines, .. }) => Some(lines),
        _ => None,
    }
}

/// How a text is written, for a report: `3.5 high at 45°, justified left`.
fn written(height: f64, angle: f64, justify: Justify) -> String {
    format!("{} high at {}{DEG}, justified {}", fmt_exact(height), fmt_exact(angle), justify.name())
}

impl Commands {
    pub(super) fn text_prompt(&self, ask: Ask) -> &'static str {
        match ask {
            Ask::Place { note: false, justify: Justify::Left } => "text - where it starts: the left end of its baseline (or centre, right):",
            Ask::Place { note: false, justify: Justify::Centre } => "text - where its middle is: the middle of its baseline (or left, right):",
            Ask::Place { note: false, justify: Justify::Right } => "text - where it ends: the right end of its baseline (or left, centre):",
            Ask::Place { note: true, justify: Justify::Left } => "mtext - where it starts: the left end of its first baseline (or centre, right):",
            Ask::Place { note: true, justify: Justify::Centre } => "mtext - where its middle is: the middle of its first baseline (or left, right):",
            Ask::Place { note: true, justify: Justify::Right } => "mtext - where it ends: the right end of its first baseline (or left, centre):",
            Ask::Height { note: false, .. } => "text - height (or a point that far off; Enter for the last height):",
            Ask::Height { note: true, .. } => "mtext - height (or a point that far off; Enter for the last height):",
            Ask::Angle { note: false, .. } => "text - angle in degrees (or a point that way; Enter for 0):",
            Ask::Angle { note: true, .. } => "mtext - angle in degrees (or a point that way; Enter for 0):",
            Ask::Words { note: false, .. } => "text - the text:",
            Ask::Words { note: true, made: None, .. } => "mtext - the first line of the note:",
            Ask::Words { note: true, .. } => "mtext - the next line (Enter alone ends the note):",
            Ask::Pick => "textedit - click the text to change (or type a point on it):",
            Ask::Change { .. } => "textedit - text, line, add, remove, height, angle, justify (Enter ends):",
            Ask::Line { line: Some(_), .. } => "textedit - the new words of the line (Enter leaves it):",
            Ask::Line { line: None, .. } => "textedit - the line to add (Enter adds none):",
            Ask::Which { replace: true, .. } => "textedit - the number of the line to change:",
            Ask::Which { replace: false, .. } => "textedit - the number of the line to take out:",
            Ask::NewHeight { .. } => "textedit - new height, a number more than 0:",
            Ask::NewAngle { .. } => "textedit - new angle in degrees (or a point that way):",
            Ask::NewJustify { .. } => "textedit - left, centre or right:",
        }
    }

    /// `textedit` begins: with the one text or leader that is selected,
    /// if just one object is and it is one, or else by asking which.
    pub(super) fn textedit_start(&mut self, drawing: &Drawing) -> Active {
        self.tidy(drawing);
        match self.selection[..] {
            [index] if drawing.entities[index].is_text() => {
                self.text_chosen(index, drawing);
                Active::Text(Ask::Change { index })
            }
            [index] if drawing.entities[index].is_leader() => {
                self.text_chosen(index, drawing);
                Active::Text(Ask::Line { index, line: Some(0) })
            }
            _ => Active::Text(Ask::Pick),
        }
    }

    /// Whether the rest of the typed line is the words of a text, to be
    /// taken as they are and not word by word.
    pub(super) fn text_takes_line(&self) -> bool {
        matches!(self.active, Active::Text(Ask::Words { .. } | Ask::Line { .. }))
    }

    /// The point the rubber band of `text` starts from.
    pub(super) fn text_anchor(ask: Ask) -> Option<Point> {
        match ask {
            Ask::Height { at, .. } | Ask::Angle { at, .. } | Ask::NewAngle { at, .. } => Some(at),
            _ => None,
        }
    }

    /// Whether `text` or `textedit` is asking for a point of the drawing.
    pub(super) fn text_takes_point(ask: Ask) -> bool {
        matches!(ask, Ask::Place { .. } | Ask::Height { .. } | Ask::Angle { .. } | Ask::NewAngle { .. })
    }

    /// The text `textedit` is changing, to keep marked.
    pub(super) fn text_marked(ask: Ask) -> Option<usize> {
        match ask {
            Ask::Change { index } | Ask::Line { index, .. } | Ask::Which { index, .. } | Ask::NewHeight { index } | Ask::NewAngle { index, .. } | Ask::NewJustify { index } => {
                Some(index)
            }
            _ => None,
        }
    }

    /// What is being typed at the prompt, `typed`, as it would be written
    /// in the drawing if it were entered now: the line of a text that is
    /// asked for, in its place. Nothing when no words are asked for or
    /// none are typed.
    pub fn writing(&self, typed: &str, drawing: &Drawing) -> Option<Entity> {
        // The note of a leader, at the end of the leader it is typed for.
        if let Some(leader) = self.leader_writing(typed) {
            return Some(leader);
        }
        let line = text::typed(typed);
        if line.is_empty() {
            return None;
        }
        let Active::Text(ask) = self.active else { return None };
        let (at, height, angle, justify, nth) = match ask {
            Ask::Words { justify, at, height, angle, made, .. } => {
                (at, height, angle, justify, made.and_then(|index| lines_of(drawing, index)).map_or(0, Vec::len))
            }
            Ask::Line { index, line: nth } => match drawing.entities.get(index) {
                Some(Entity::Text { at, height, angle, justify, lines }) => (*at, *height, *angle, *justify, nth.unwrap_or(lines.len())),
                // The new note of a leader, where the note it has is.
                Some(Entity::Leader { points, style, .. }) => return Some(Entity::Leader { points: points.clone(), text: line, style: *style }),
                _ => return None,
            },
            _ => return None,
        };
        Some(Entity::Text { at: text::line_point(at, height, angle, nth), height, angle, justify, lines: vec![line] })
    }

    /// Says which text `textedit` has, and what it reads.
    fn text_chosen(&mut self, index: usize, drawing: &Drawing) {
        if let Some(Entity::Leader { text, style, .. }) = drawing.entities.get(index) {
            self.info(format!("Object {} (leader) reads \"{text}\", {} high.", index + 1, fmt_exact(style.height)));
            return;
        }
        let Some(Entity::Text { height, angle, justify, lines, .. }) = drawing.entities.get(index) else { return };
        let how = written(*height, *angle, *justify);
        match &lines[..] {
            [line] => self.info(format!("Object {} (text) reads \"{line}\", {how}.", index + 1)),
            _ => {
                self.info(format!("Object {} (text) is a note of {} lines, {how}:", index + 1, lines.len()));
                for (nth, line) in lines.iter().enumerate() {
                    self.info(format!("  line {}: \"{line}\"", nth + 1));
                }
            }
        }
    }

    /// `textedit` is pointed at the object at place `index`.
    pub(super) fn text_pick(&mut self, index: usize, drawing: &Drawing) -> bool {
        if self.barred(index, drawing) {
            return false;
        }
        // A leader has one thing that is written: its note.
        if drawing.entities[index].is_leader() {
            self.text_chosen(index, drawing);
            self.active = Active::Text(Ask::Line { index, line: Some(0) });
            return true;
        }
        if !drawing.entities[index].is_text() {
            return self.refuse(format!(
                "Object {} is a {}, not a text: textedit changes what text and mtext have written, and the note of a leader. Point at a text.",
                index + 1,
                crate::select::kind(&drawing.entities[index])
            ));
        }
        self.text_chosen(index, drawing);
        self.active = Active::Text(Ask::Change { index });
        true
    }

    /// A word typed while `text`, `mtext` or `textedit` asks. `None` if it
    /// is for the command line at large: a point, a snap, another command.
    pub(super) fn text_word(&mut self, ask: Ask, word: &str, drawing: &mut Drawing) -> Option<bool> {
        let lower = word.to_ascii_lowercase();
        match ask {
            Ask::Place { note, .. } => {
                let justify = Justify::named(word)?;
                self.active = Active::Text(Ask::Place { note, justify });
                Some(true)
            }
            Ask::Height { note, justify, at } => {
                let height = number(word)?;
                Some(self.text_height(note, justify, at, height))
            }
            Ask::Angle { note, justify, at, height } => {
                let angle = text::turned(number(word)?);
                self.active = Active::Text(Ask::Words { note, justify, at, height, angle, made: None });
                Some(true)
            }
            // The words themselves are taken a line at a time, not here.
            Ask::Words { .. } | Ask::Line { .. } | Ask::Pick => None,
            Ask::Change { index } => {
                let Some(lines) = lines_of(drawing, index) else {
                    self.active = Active::Idle;
                    return None;
                };
                let next = match lower.as_str() {
                    "text" | "t" if lines.len() == 1 => Ask::Line { index, line: Some(0) },
                    "text" | "t" => {
                        return Some(self.refuse(format!(
                            "Object {} has {} lines: say which to change with line and its number, such as line 2.",
                            index + 1,
                            lines.len()
                        )));
                    }
                    "line" => Ask::Which { index, replace: true },
                    "add" | "a" => Ask::Line { index, line: None },
                    "remove" | "rem" => Ask::Which { index, replace: false },
                    "height" | "h" => Ask::NewHeight { index },
                    "angle" | "an" => match drawing.entities[index] {
                        Entity::Text { at, .. } => Ask::NewAngle { index, at },
                        _ => return None,
                    },
                    "justify" | "j" => Ask::NewJustify { index },
                    _ => match Justify::named(word) {
                        Some(justify) => return Some(self.text_justify(index, justify, drawing)),
                        None => {
                            return Some(self.other_command_or(
                                word,
                                "is not something of a text to change. Type text, line, add, remove, height, angle, left, centre or right; Enter ends.",
                                drawing,
                            ));
                        }
                    },
                };
                self.active = Active::Text(next);
                Some(true)
            }
            Ask::Which { index, replace } => {
                let count = lines_of(drawing, index).map_or(0, Vec::len);
                let nth = match word.parse::<usize>() {
                    Ok(nth) if (1..=count).contains(&nth) => nth - 1,
                    _ => {
                        let has = if count == 1 { "one line, number 1".to_string() } else { format!("{count} lines, numbered 1 to {count}") };
                        return Some(self.other_command_or(word, &format!("is not the number of a line: the text has {has}."), drawing));
                    }
                };
                if replace {
                    self.active = Active::Text(Ask::Line { index, line: Some(nth) });
                    return Some(true);
                }
                Some(self.text_remove(index, nth, drawing))
            }
            Ask::NewHeight { index } => match number(word) {
                Some(height) => Some(self.text_resize(index, height, drawing)),
                None => Some(self.other_command_or(word, "is not a height. Type a number more than 0, such as 3.5.", drawing)),
            },
            Ask::NewAngle { index, .. } => {
                let angle = number(word)?;
                Some(self.text_turn(index, angle, drawing))
            }
            Ask::NewJustify { index } => match Justify::named(word) {
                Some(justify) => Some(self.text_justify(index, justify, drawing)),
                None => Some(self.other_command_or(word, "is not a justification. Type left, centre or right.", drawing)),
            },
        }
    }

    /// What to say of a word that is neither a point nor anything else
    /// the command takes.
    pub(super) fn text_complaint(ask: Ask) -> &'static str {
        match ask {
            Ask::Place { .. } => "is not a point. Type 10,20 or @5,0, or click; left, centre or right may come first.",
            Ask::Height { .. } => "is not a height. Type a number more than 0, such as 3.5, or a point that far from the point of the text.",
            Ask::Angle { .. } | Ask::NewAngle { .. } => {
                "is not an angle. Type a number of degrees such as 30 or -90, or a point in that direction from the point of the text."
            }
            Ask::Pick => "is not a text. Click one, or type a point on it such as 10,20.",
            _ => super::NOT_A_POINT,
        }
    }

    /// The height of a text that is being placed, typed or pointed out.
    fn text_height(&mut self, note: bool, justify: Justify, at: Point, height: f64) -> bool {
        if let Some(why) = text::height_fault(height) {
            return self.refuse(format!("{why} Nothing is written yet."));
        }
        self.active = Active::Text(Ask::Angle { note, justify, at, height });
        true
    }

    /// A point, typed or clicked, while `text`, `mtext` or `textedit` asks.
    pub(super) fn text_point(&mut self, ask: Ask, p: Point, drawing: &mut Drawing) -> bool {
        match ask {
            Ask::Place { note, justify } => {
                self.active = Active::Text(Ask::Height { note, justify, at: p });
                self.last_point = p;
                true
            }
            Ask::Height { note, justify, at } => {
                let height = at.dist(p);
                if height == 0.0 {
                    return self.refuse("That is the point of the text again, which is no distance from it: give a point as far from it as a capital is to be high, or type the height.");
                }
                self.info(format!("  height {}", crate::geom::fmt_num(height, 9)));
                self.text_height(note, justify, at, height)
            }
            Ask::Angle { note, justify, at, height } => {
                if p == at {
                    return self.refuse("That is the point of the text again, which gives no direction: give a point the way the text is to read, or type the angle.");
                }
                let angle = text::turned(at.angle_to(p));
                self.info(format!("  angle {}{DEG}", crate::geom::fmt_num(angle, 9)));
                self.active = Active::Text(Ask::Words { note, justify, at, height, angle, made: None });
                true
            }
            Ask::NewAngle { index, at } => {
                if p == at {
                    return self.refuse("That is the point of the text itself, which gives no direction: give a point the way the text is to read, or type the angle.");
                }
                self.text_turn(index, at.angle_to(p), drawing)
            }
            // A typed point means the text nearest to it, however far: a
            // reach in pixels would make it depend on the zoom.
            Ask::Pick => {
                let texts = (0..drawing.entities.len()).filter(|&i| drawing.seen(i) && (drawing.entities[i].is_text() || drawing.entities[i].is_leader()));
                let nearest = texts.min_by(|&i, &j| {
                    let (di, dj) = (drawing.entities[i].distance_to(p), drawing.entities[j].distance_to(p));
                    // Of two equally near, one that is not locked, then the one drawn later.
                    di.total_cmp(&dj).then((!drawing.open(i)).cmp(&!drawing.open(j))).then(j.cmp(&i))
                });
                match nearest {
                    Some(index) => self.text_pick(index, drawing),
                    None => self.refuse("There is no text in the drawing to change: text and mtext write one."),
                }
            }
            _ => self.refuse("A point is not what is asked for here."),
        }
    }

    /// A click while `textedit` asks which text: the one under the mouse,
    /// within `reach`.
    pub(super) fn text_click(&mut self, p: Point, reach: f64, drawing: &Drawing) {
        match drawing.pick_text(p, reach).or_else(|| drawing.pick(p, reach)) {
            Some(index) => {
                self.text_pick(index, drawing);
            }
            None => self.info("Nothing there."),
        }
    }

    /// The rest of a typed line, `raw`, as the words that are asked for.
    pub(super) fn text_line(&mut self, raw: &str, drawing: &mut Drawing) -> bool {
        let Active::Text(ask) = self.active else { return false };
        let line = text::typed(raw);
        if let Some(why) = text::fault(&line) {
            return self.refuse(format!("{why} Nothing changed."));
        }
        match ask {
            Ask::Words { note: false, justify, at, height, angle, .. } => {
                let how = written(height, angle, justify);
                self.info(format!("Text \"{line}\", {how}: object {}.", drawing.entities.len() + 1));
                drawing.add(Entity::Text { at, height, angle, justify, lines: vec![line] });
                self.text_done(at, height);
            }
            Ask::Words { note: true, justify, at, height, angle, made } => match made.filter(|&index| lines_of(drawing, index).is_some()) {
                None => {
                    let index = drawing.entities.len();
                    self.info(format!("Note, {}: object {}.", written(height, angle, justify), index + 1));
                    self.info(format!("  line 1: \"{line}\""));
                    drawing.add(Entity::Text { at, height, angle, justify, lines: vec![line] });
                    self.last_point = at;
                    self.text_high = height;
                    self.active = Active::Text(Ask::Words { note: true, justify, at, height, angle, made: Some(index) });
                }
                Some(index) => {
                    let Some(Entity::Text { lines, .. }) = drawing.entities.get_mut(index) else { return false };
                    lines.push(line.clone());
                    let nth = lines.len();
                    self.info(format!("  line {nth}: \"{line}\""));
                }
            },
            Ask::Line { index, .. } if drawing.entities.get(index).is_some_and(Entity::is_leader) => {
                let Some(Entity::Leader { text, .. }) = drawing.entities.get_mut(index) else { return false };
                if *text == line {
                    return self.refuse(format!("The note of object {} reads \"{line}\" already. Nothing changed.", index + 1));
                }
                let was = std::mem::replace(text, line.clone());
                self.info(format!("Object {} (leader): its note now reads \"{line}\" (it read \"{was}\").", index + 1));
                self.active = Active::Idle;
            }
            Ask::Line { index, line: nth } => {
                let Some(Entity::Text { lines, .. }) = drawing.entities.get_mut(index) else {
                    self.active = Active::Idle;
                    return false;
                };
                match nth {
                    Some(nth) if lines.get(nth) == Some(&line) => {
                        return self.refuse(format!("Line {} of object {} reads \"{line}\" already. Nothing changed.", nth + 1, index + 1));
                    }
                    Some(nth) if nth < lines.len() => {
                        let was = std::mem::replace(&mut lines[nth], line.clone());
                        let which = if lines.len() == 1 { "it".to_string() } else { format!("line {}", nth + 1) };
                        self.info(format!("Object {} (text): {which} now reads \"{line}\" (it read \"{was}\").", index + 1));
                    }
                    _ => {
                        lines.push(line.clone());
                        let count = lines.len();
                        self.info(format!("Object {} (text): line {count} added, \"{line}\". It is a note of {count} lines.", index + 1));
                    }
                }
                self.active = Active::Text(Ask::Change { index });
            }
            _ => return false,
        }
        true
    }

    /// A text is written: the command ends, `@` starts from its point and
    /// its height is the one Enter gives the next.
    fn text_done(&mut self, at: Point, height: f64) {
        self.last_point = at;
        self.text_high = height;
        self.active = Active::Idle;
    }

    /// Enter on an empty line while `text`, `mtext` or `textedit` asks.
    pub(super) fn text_enter(&mut self, ask: Ask, drawing: &Drawing) {
        self.active = match ask {
            Ask::Place { .. } | Ask::Pick | Ask::Change { .. } => Active::Idle,
            Ask::Height { note, justify, at } => {
                let height = self.text_high;
                self.info(format!("  height {}, that of the last text", fmt_exact(height)));
                Active::Text(Ask::Angle { note, justify, at, height })
            }
            Ask::Angle { note, justify, at, height } => {
                self.info(format!("  angle 0{DEG}"));
                Active::Text(Ask::Words { note, justify, at, height, angle: 0.0, made: None })
            }
            // The note has its lines: it is done.
            Ask::Words { note: true, justify, height, angle, made: Some(index), .. } if lines_of(drawing, index).is_some() => {
                let count = lines_of(drawing, index).map_or(0, Vec::len);
                let lines = if count == 1 { "1 line".to_string() } else { format!("{count} lines") };
                self.info(format!("Note of {lines}, {}: object {}.", written(height, angle, justify), index + 1));
                Active::Idle
            }
            Ask::Words { note, .. } => {
                let (what, it) = if note { ("a note with no lines", "its first line") } else { ("a text with no characters", "it") };
                self.error(format!(
                    "There is nothing to write: {what} could not be seen or pointed at. Type {it}, or press Esc to leave the command. Nothing is written yet."
                ));
                Active::Text(ask)
            }
            Ask::Line { index, .. } if drawing.entities.get(index).is_some_and(Entity::is_leader) => {
                self.info("Nothing typed: the note is as it was.");
                Active::Idle
            }
            Ask::Line { index, line: Some(_) } => {
                self.info("Nothing typed: the line is as it was.");
                Active::Text(Ask::Change { index })
            }
            Ask::Line { index, line: None } => {
                self.info("Nothing typed: no line is added.");
                Active::Text(Ask::Change { index })
            }
            Ask::Which { index, .. } | Ask::NewHeight { index } | Ask::NewAngle { index, .. } | Ask::NewJustify { index } => Active::Text(Ask::Change { index }),
        };
    }

    /// `textedit`: line `nth`, counted from 0, of the text at `index` is
    /// taken out, unless it is the only one.
    fn text_remove(&mut self, index: usize, nth: usize, drawing: &mut Drawing) -> bool {
        let Some(Entity::Text { lines, .. }) = drawing.entities.get_mut(index) else { return false };
        if lines.len() == 1 {
            return self.refuse(format!(
                "Object {} has one line, and a text with none could not be seen or pointed at: delete takes the whole text out. Nothing changed.",
                index + 1
            ));
        }
        let was = lines.remove(nth);
        let left = if lines.len() == 1 { "1 line is left".to_string() } else { format!("{} lines are left", lines.len()) };
        self.info(format!("Object {} (text): line {} taken out (it read \"{was}\"); {left}.", index + 1, nth + 1));
        self.active = Active::Text(Ask::Change { index });
        true
    }

    /// `textedit`: the text at `index` is made `to` high.
    fn text_resize(&mut self, index: usize, to: f64, drawing: &mut Drawing) -> bool {
        if let Some(why) = text::height_fault(to) {
            return self.refuse(format!("{why} Nothing changed."));
        }
        let Some(Entity::Text { height, .. }) = drawing.entities.get_mut(index) else { return false };
        if *height == to {
            return self.refuse(format!("Object {} is {} high already. Nothing changed.", index + 1, fmt_exact(to)));
        }
        let was = std::mem::replace(height, to);
        self.info(format!("Object {} (text): height {} (it was {}).", index + 1, fmt_exact(to), fmt_exact(was)));
        self.text_high = to;
        self.active = Active::Text(Ask::Change { index });
        true
    }

    /// `textedit`: the text at `index` is made to read at `to` degrees.
    fn text_turn(&mut self, index: usize, to: f64, drawing: &mut Drawing) -> bool {
        let to = text::turned(to);
        let Some(Entity::Text { angle, .. }) = drawing.entities.get_mut(index) else { return false };
        if *angle == to {
            return self.refuse(format!("Object {} reads at {}{DEG} already. Nothing changed.", index + 1, fmt_exact(to)));
        }
        let was = std::mem::replace(angle, to);
        self.info(format!("Object {} (text): angle {}{DEG} (it was {}{DEG}).", index + 1, fmt_exact(to), fmt_exact(was)));
        self.active = Active::Text(Ask::Change { index });
        true
    }

    /// `textedit`: the text at `index` is justified as `to` says, about
    /// the point it has.
    fn text_justify(&mut self, index: usize, to: Justify, drawing: &mut Drawing) -> bool {
        let Some(Entity::Text { justify, at, .. }) = drawing.entities.get_mut(index) else { return false };
        if *justify == to {
            return self.refuse(format!("Object {} is justified {} already. Nothing changed.", index + 1, to.name()));
        }
        let was = std::mem::replace(justify, to);
        let at = *at;
        self.info(format!(
            "Object {} (text): justified {} (it was {}); its point, {}, is now {}.",
            index + 1,
            to.name(),
            was.name(),
            fmt_point_exact(at),
            to.point()
        ));
        self.active = Active::Text(Ask::Change { index });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn text(at: Point, height: f64, angle: f64, justify: Justify, lines: &[&str]) -> Entity {
        Entity::Text { at, height, angle, justify, lines: lines.iter().map(|line| line.to_string()).collect() }
    }

    impl Bench {
        fn new() -> Bench {
            Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) }
        }

        /// A label (object 1) and a note of three lines (object 2).
        fn written() -> Bench {
            let mut b = Bench::new();
            b.run(&["text 10,20 3.5 0 SLOT 4 WIDE", "mtext 100,50 3 0", "NOTES", "1. Break all edges", "2. Zinc plated", ""]);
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

        fn click(&mut self, x: f64, y: f64) {
            self.c.click(p(x, y), &mut self.d, &mut self.v);
        }

        fn of(&self, kind: LogKind) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == kind).map(|l| l.text.as_str()).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.of(LogKind::Error)
        }

        fn infos(&self) -> Vec<&str> {
            self.of(LogKind::Info)
        }
    }

    #[test]
    fn a_text_is_a_point_a_height_an_angle_and_then_the_rest_of_the_line() {
        let mut b = Bench::new();
        b.run(&["text 10,20 3.5 45 SLOT 4 WIDE"]);
        assert_eq!(b.d.entities, [text(p(10.0, 20.0), 3.5, 45.0, Justify::Left, &["SLOT 4 WIDE"])]);
        assert_eq!(b.infos(), [format!("Text \"SLOT 4 WIDE\", 3.5 high at 45{DEG}, justified left: object 1.")]);
        assert!(b.c.idle() && b.errors().is_empty());
        // asked for one thing at a time, Enter takes the height of the last text and no angle
        b.run(&["text"]);
        assert_eq!(b.c.prompt(), "text - where it starts: the left end of its baseline (or centre, right):");
        b.run(&["right"]);
        assert_eq!(b.c.prompt(), "text - where it ends: the right end of its baseline (or left, centre):");
        b.run(&["c"]);
        assert_eq!(b.c.prompt(), "text - where its middle is: the middle of its baseline (or left, right):");
        b.run(&["@0,-10"]);
        assert!(b.c.prompt().starts_with("text - height (or a point"));
        b.run(&[""]);
        assert!(b.c.prompt().starts_with("text - angle in degrees"));
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "text - the text:");
        b.run(&["  24 LONG  "]);
        assert_eq!(b.d.entities[1], text(p(10.0, 10.0), 3.5, 0.0, Justify::Centre, &["24 LONG"]));
        assert!(b.infos().contains(&"  height 3.5, that of the last text") && b.infos().contains(&format!("  angle 0{DEG}").as_str()));
        // the height given is the one Enter gives next time, and an angle is kept under a full turn
        b.run(&["text 0,0 5 -90 A", "text 0,0", "", "450", "B"]);
        assert_eq!(b.d.entities[2..], [text(p(0.0, 0.0), 5.0, 270.0, Justify::Left, &["A"]), text(p(0.0, 0.0), 5.0, 90.0, Justify::Left, &["B"])]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn no_word_of_the_text_is_an_option_a_point_or_a_command() {
        let mut b = Bench::new();
        b.run(&["text 0,0 3 0 line 0,0  to 10, 5 @ c", "text 0,10 3 0", "circle 5,5 2", "text r 0,20 3 0 left"]);
        let lines: Vec<&str> = b.d.entities.iter().map(|e| match e {
            Entity::Text { lines, .. } => lines[0].as_str(),
            other => panic!("{other:?}"),
        }).collect();
        // as typed, with the spaces inside it; only those round it are dropped
        assert_eq!(lines, ["line 0,0  to 10, 5 @ c", "circle 5,5 2", "left"]);
        assert!(b.c.idle() && b.errors().is_empty());
        // the three signs, by their codes in either case or as themselves
        b.run(&["text 0,30 3 0 %%c8 %%P0.1 45%%d 100%%%", "text 0,40 3 0 \u{d8}8 \u{b1}0.1 45\u{b0}"]);
        assert_eq!(b.d.entities[3], text(p(0.0, 30.0), 3.0, 0.0, Justify::Left, &["\u{d8}8 \u{b1}0.1 45\u{b0} 100%"]));
        assert_eq!(b.d.entities[4], text(p(0.0, 40.0), 3.0, 0.0, Justify::Left, &["\u{d8}8 \u{b1}0.1 45\u{b0}"]));
    }

    #[test]
    fn the_height_and_the_angle_can_be_pointed_out() {
        let mut b = Bench::new();
        // a line to lay a label along, from 0,0 to 30,40
        b.run(&["line 0,0 30,40", "", "text 0,0"]);
        assert_eq!(b.c.anchor(), Some(p(0.0, 0.0)));
        assert_eq!(b.c.preview(p(5.0, 5.0)), [Entity::Line { a: p(0.0, 0.0), b: p(5.0, 5.0) }]);
        // a typed point as far off as a capital is high
        b.run(&["@0,4"]);
        assert!(b.infos().contains(&"  height 4"));
        // a click near the far end of the line snaps to it: the text reads along the line
        b.click(30.2, 39.9);
        assert!(b.infos().iter().any(|l| l.starts_with(&format!("  angle 53.130102354{DEG}"))), "{:?}", b.infos());
        b.run(&["ALONG"]);
        let Entity::Text { at, height, angle, .. } = b.d.entities[1] else { panic!() };
        assert_eq!((at, height), (p(0.0, 0.0), 4.0));
        assert_eq!(angle, p(0.0, 0.0).angle_to(p(30.0, 40.0)));
        // the point of the text again is no height and no direction
        b.run(&["text 10,10 10,10"]);
        assert!(b.errors()[0].starts_with("That is the point of the text again, which is no distance from it"));
        b.run(&["3", "10,10"]);
        assert!(b.errors()[1].starts_with("That is the point of the text again, which gives no direction"));
        assert!(b.c.prompt().starts_with("text - angle"));
        assert_eq!(b.d.entities.len(), 2);
    }

    #[test]
    fn a_note_takes_a_line_at_a_time_until_enter_on_an_empty_one() {
        let mut b = Bench::new();
        b.run(&["mtext centre 50,60 3 0"]);
        assert_eq!(b.c.prompt(), "mtext - the first line of the note:");
        b.run(&["NOTES"]);
        // it is in the drawing from its first line on
        assert_eq!(b.d.entities, [text(p(50.0, 60.0), 3.0, 0.0, Justify::Centre, &["NOTES"])]);
        assert_eq!(b.c.prompt(), "mtext - the next line (Enter alone ends the note):");
        b.run(&["1. Break all edges", "mtext is a word like any other here"]);
        assert_eq!(b.d.entities, [text(p(50.0, 60.0), 3.0, 0.0, Justify::Centre, &["NOTES", "1. Break all edges", "mtext is a word like any other here"])]);
        b.run(&[""]);
        assert!(b.c.idle());
        assert_eq!(
            b.infos(),
            [
                format!("Note, 3 high at 0{DEG}, justified centre: object 1."),
                "  line 1: \"NOTES\"".to_string(),
                "  line 2: \"1. Break all edges\"".to_string(),
                "  line 3: \"mtext is a word like any other here\"".to_string(),
                format!("Note of 3 lines, 3 high at 0{DEG}, justified centre: object 1."),
            ]
        );
        // Escape leaves what has been typed so far
        b.run(&["mtext 0,0 3 0", "ONE"]);
        b.c.cancel();
        assert!(b.c.idle());
        assert_eq!(b.d.entities[1], text(p(0.0, 0.0), 3.0, 0.0, Justify::Left, &["ONE"]));
        assert!(b.errors().is_empty());
    }

    #[test]
    fn no_height_no_text_and_a_character_the_font_has_not_are_refused_with_the_reason() {
        let mut b = Bench::new();
        b.run(&["text 0,0 0 0 NOTHING"]);
        assert_eq!(b.errors(), ["A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0. Nothing is written yet."]);
        // the command is still asking for the height, and the rest of the line was dropped
        assert!(b.c.prompt().starts_with("text - height"));
        b.run(&["-2"]);
        assert_eq!(b.errors()[1], "The height is that of a capital, in drawing units, and must be more than 0. Nothing is written yet.");
        b.run(&["high"]);
        assert!(b.errors()[2].starts_with("\"high\" is not a height."));
        b.run(&["2 0"]);
        assert_eq!(b.c.prompt(), "text - the text:");
        // Enter with nothing typed, and a line of nothing but spaces
        b.run(&["", "   "]);
        let empty = "There is nothing to write: a text with no characters could not be seen or pointed at. Type it, or press Esc to leave the command. Nothing is written yet.";
        assert_eq!(b.errors()[3..], [empty, empty]);
        assert_eq!(b.c.prompt(), "text - the text:");
        b.run(&["caf\u{e9}"]);
        assert!(b.errors()[5].starts_with("\"\u{e9}\" cannot be written: the font of the drawing has the letters A to Z and a to z"));
        assert!(b.d.entities.is_empty());
        // it is still asking, and takes what can be written
        b.run(&["cafe"]);
        assert_eq!(b.d.entities, [text(p(0.0, 0.0), 2.0, 0.0, Justify::Left, &["cafe"])]);
        // a note with no line
        b.run(&["mtext 0,10 2 0", ""]);
        assert_eq!(
            b.errors()[6],
            "There is nothing to write: a note with no lines could not be seen or pointed at. Type its first line, or press Esc to leave the command. Nothing is written yet."
        );
        assert_eq!(b.c.prompt(), "mtext - the first line of the note:");
        b.run(&["ONE", "\u{20ac}5"]);
        assert!(b.errors()[7].starts_with("\"\u{20ac}\" cannot be written"));
        assert_eq!(b.d.entities[1], text(p(0.0, 10.0), 2.0, 0.0, Justify::Left, &["ONE"]));
        assert_eq!(b.errors().len(), 8);
    }

    #[test]
    fn textedit_changes_the_words_the_lines_the_height_the_angle_and_the_justification() {
        let mut b = Bench::written();
        // a typed point means the nearest text, however far
        b.run(&["textedit 0,0"]);
        assert_eq!(b.infos(), [format!("Object 1 (text) reads \"SLOT 4 WIDE\", 3.5 high at 0{DEG}, justified left.")]);
        assert_eq!(b.c.prompt(), "textedit - text, line, add, remove, height, angle, justify (Enter ends):");
        assert_eq!(b.c.marked(None, &b.d, &b.v), [0]);
        b.run(&["text SLOT 6 WIDE, 24 LONG", "height 5", "angle 30", "centre"]);
        assert_eq!(b.d.entities[0], text(p(10.0, 20.0), 5.0, 30.0, Justify::Centre, &["SLOT 6 WIDE, 24 LONG"]));
        assert_eq!(
            b.infos()[1..],
            [
                "Object 1 (text): it now reads \"SLOT 6 WIDE, 24 LONG\" (it read \"SLOT 4 WIDE\").".to_string(),
                "Object 1 (text): height 5 (it was 3.5).".to_string(),
                format!("Object 1 (text): angle 30{DEG} (it was 0{DEG})."),
                "Object 1 (text): justified centre (it was left); its point, 10,20, is now the middle of its baseline.".to_string(),
            ]
        );
        // asked for one at a time; a point gives the angle, from the point of the text
        b.run(&["text"]);
        assert_eq!(b.c.prompt(), "textedit - the new words of the line (Enter leaves it):");
        b.run(&["", "angle"]);
        assert_eq!(b.c.anchor(), Some(p(10.0, 20.0)));
        b.run(&["10,30", "justify", "right", "h", "2.5", ""]);
        assert_eq!(b.d.entities[0], text(p(10.0, 20.0), 2.5, 90.0, Justify::Right, &["SLOT 6 WIDE, 24 LONG"]));
        assert!(b.c.idle() && b.errors().is_empty(), "{:?}", b.errors());

        // the note: a line changed, one added, one taken out, all on one line each
        b.c.log.clear();
        b.run(&["textedit 101,51"]);
        assert_eq!(
            b.infos(),
            [
                format!("Object 2 (text) is a note of 3 lines, 3 high at 0{DEG}, justified left:"),
                "  line 1: \"NOTES\"".to_string(),
                "  line 2: \"1. Break all edges\"".to_string(),
                "  line 3: \"2. Zinc plated\"".to_string(),
            ]
        );
        b.run(&["line 2 1. Break all edges 0.5 max", "add 3. Mark part number", "remove 3", "line", "1", "NOTES:", ""]);
        assert_eq!(b.d.entities[1], text(p(100.0, 50.0), 3.0, 0.0, Justify::Left, &["NOTES:", "1. Break all edges 0.5 max", "3. Mark part number"]));
        assert_eq!(
            b.infos()[4..],
            [
                "Object 2 (text): line 2 now reads \"1. Break all edges 0.5 max\" (it read \"1. Break all edges\").",
                "Object 2 (text): line 4 added, \"3. Mark part number\". It is a note of 4 lines.",
                "Object 2 (text): line 3 taken out (it read \"2. Zinc plated\"); 3 lines are left.",
                "Object 2 (text): line 1 now reads \"NOTES:\" (it read \"NOTES\").",
            ]
        );
        // a line added to a text of one line makes a note of it
        b.run(&["textedit 0,0 add SECOND LINE", ""]);
        assert_eq!(b.d.entities[0], text(p(10.0, 20.0), 2.5, 90.0, Justify::Right, &["SLOT 6 WIDE, 24 LONG", "SECOND LINE"]));
        assert!(b.c.idle() && b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn textedit_takes_the_text_that_is_selected_or_clicked_and_gives_way_to_other_commands() {
        let mut b = Bench::written();
        // the one object selected is a text: it is the one
        b.run(&["select 101,51", "textedit height 6"]);
        assert!(matches!(b.d.entities[1], Entity::Text { height, .. } if height == 6.0));
        // a click picks the text under the mouse, and marks the one it would pick
        b.run(&["select none", "textedit"]);
        assert_eq!(b.c.prompt(), "textedit - click the text to change (or type a point on it):");
        assert_eq!(b.c.marked(Some(p(15.0, 21.0)), &b.d, &b.v), [0]);
        b.click(300.0, 300.0);
        assert_eq!(b.infos().last(), Some(&"Nothing there."));
        b.click(15.0, 21.0);
        assert_eq!(b.c.prompt(), "textedit - text, line, add, remove, height, angle, justify (Enter ends):");
        // a click while it asks what to change does nothing
        b.click(100.0, 50.0);
        assert_eq!(b.c.prompt(), "textedit - text, line, add, remove, height, angle, justify (Enter ends):");
        // the name of another command ends it
        b.run(&["height 4 circle 0,0 5"]);
        assert!(matches!(b.d.entities[0], Entity::Text { height, .. } if height == 4.0));
        assert_eq!(b.d.entities[2], Entity::Circle { center: p(0.0, 0.0), radius: 5.0 });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn textedit_refuses_what_changes_nothing_or_cannot_be() {
        let mut b = Bench::written();
        b.run(&["line 0,0 50,0", "", "textedit"]);
        b.click(25.0, 0.0);
        assert_eq!(b.errors(), ["Object 3 is a line, not a text: textedit changes what text and mtext have written, and the note of a leader. Point at a text."]);
        assert_eq!(b.c.prompt(), "textedit - click the text to change (or type a point on it):");
        let was = b.d.entities.clone();
        b.run(&["12,21", "text SLOT 4 WIDE"]);
        assert_eq!(b.errors()[1], "Line 1 of object 1 reads \"SLOT 4 WIDE\" already. Nothing changed.");
        b.c.cancel();
        for (line, why) in [
            ("textedit 12,21 height 3.5", "Object 1 is 3.5 high already. Nothing changed."),
            ("textedit 12,21 height 0", "A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0. Nothing changed."),
            ("textedit 12,21 height tall", "\"tall\" is not a height. Type a number more than 0, such as 3.5."),
            ("textedit 12,21 angle 360", "Object 1 reads at 0\u{b0} already. Nothing changed."),
            ("textedit 12,21 angle 10,20", "That is the point of the text itself, which gives no direction: give a point the way the text is to read, or type the angle."),
            ("textedit 12,21 left", "Object 1 is justified left already. Nothing changed."),
            ("textedit 12,21 justify up", "\"up\" is not a justification. Type left, centre or right."),
            ("textedit 12,21 remove 1", "Object 1 has one line, and a text with none could not be seen or pointed at: delete takes the whole text out. Nothing changed."),
            ("textedit 12,21 line 2 MORE", "\"2\" is not the number of a line: the text has one line, number 1."),
            ("textedit 12,21 bold", "\"bold\" is not something of a text to change. Type text, line, add, remove, height, angle, left, centre or right; Enter ends."),
            ("textedit 12,21 text caf\u{e9}", "\"\u{e9}\" cannot be written: the font of the drawing has the letters A to Z and a to z, the digits, the signs of a keyboard, and \u{b0} \u{d8} \u{b1} (also typed %%d %%c %%p). Nothing changed."),
            ("textedit 101,51 text NEW", "Object 2 has 3 lines: say which to change with line and its number, such as line 2."),
            ("textedit 101,51 line 0 NEW", "\"0\" is not the number of a line: the text has 3 lines, numbered 1 to 3."),
            ("textedit 101,51 remove 4", "\"4\" is not the number of a line: the text has 3 lines, numbered 1 to 3."),
        ] {
            b.c.log.clear();
            b.run(&[line]);
            assert_eq!(b.errors(), [why], "{line}");
            assert_eq!(b.d.entities, was, "{line}");
            b.c.cancel();
        }
        // a text on a locked layer is not changed
        b.run(&["layer new FIXED", "select 12,21", "properties layer FIXED", "select none", "layer lock FIXED"]);
        b.c.log.clear();
        b.run(&["textedit 12,21"]);
        assert!(b.errors()[0].starts_with("Object 1 (text) is on layer FIXED, which is locked"), "{:?}", b.errors());
        assert_eq!(b.c.prompt(), "textedit - click the text to change (or type a point on it):");
        // and with no text in the drawing there is nothing to point at
        let mut empty = Bench::new();
        empty.run(&["textedit 0,0"]);
        assert_eq!(empty.errors(), ["There is no text in the drawing to change: text and mtext write one."]);
    }

    #[test]
    fn a_text_is_moved_copied_turned_scaled_stretched_arrayed_and_deleted_like_any_object() {
        let mut b = Bench::written();
        b.run(&["select 12,21", "move 0,0 @5,-5"]);
        assert_eq!(b.d.entities[0], text(p(15.0, 15.0), 3.5, 0.0, Justify::Left, &["SLOT 4 WIDE"]));
        b.run(&["copy 0,0 @0,30"]);
        assert_eq!(b.d.entities[2], text(p(15.0, 45.0), 3.5, 0.0, Justify::Left, &["SLOT 4 WIDE"]));
        // turned about the origin by a quarter: its point goes round and it reads upwards
        b.run(&["rotate 0,0 90"]);
        assert_eq!(b.d.entities[0], text(p(-15.0, 15.0), 3.5, 90.0, Justify::Left, &["SLOT 4 WIDE"]));
        // and by 45 more
        b.run(&["rotate -15,15 45"]);
        assert_eq!(b.d.entities[0], text(p(-15.0, 15.0), 3.5, 135.0, Justify::Left, &["SLOT 4 WIDE"]));
        // twice the size about the origin: its point is twice as far off and it is twice as high
        b.run(&["scale 0,0 2"]);
        assert_eq!(b.d.entities[0], text(p(-30.0, 30.0), 7.0, 135.0, Justify::Left, &["SLOT 4 WIDE"]));
        // 12.7 scaled by 3 is 38.1, in decimal, as for a radius
        b.run(&["select none", "text 0,-50 12.7 0 X", "select last", "scale 0,-50 3"]);
        assert!(matches!(b.d.entities[3], Entity::Text { height, .. } if height == 38.1));
        // a stretch box that holds the point of the note moves all of it
        b.run(&["select none", "stretch 95,45 105,55 0,0 @10,0"]);
        assert_eq!(b.d.entities[1], text(p(110.0, 50.0), 3.0, 0.0, Justify::Left, &["NOTES", "1. Break all edges", "2. Zinc plated"]));
        // four round a centre, each turned a quarter further
        b.run(&["select 16,46", "array polar 0,0 4 360", ""]);
        let angles: Vec<f64> = b.d.entities[4..].iter().map(|e| match e {
            Entity::Text { angle, .. } => *angle,
            other => panic!("{other:?}"),
        }).collect();
        assert_eq!(angles, [90.0, 180.0, 270.0]);
        assert_eq!(b.d.entities[4], text(p(-45.0, 15.0), 3.5, 90.0, Justify::Left, &["SLOT 4 WIDE"]));
        let count = b.d.entities.len();
        b.run(&["select none", "select last", "delete"]);
        assert_eq!(b.d.entities.len(), count - 1);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_text_is_not_cut_carried_on_copied_beside_broken_rounded_or_measured() {
        let mut b = Bench::written();
        b.run(&["line 0,0 0,40", "", "line 60,0 60,40", ""]);
        let was = b.d.entities.clone();
        for (lines, why) in [
            (&["select 0,20 60,20", "trim 12,21"][..], "Object 1 (text) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed."),
            (&["select 0,20 60,20", "extend 12,21"][..], "Object 1 (text) cannot be extended: extend carries on lines and arcs. Nothing changed."),
            (&["offset 5 12,21"][..], "Object 1 is a text and cannot be offset: it is written, not an outline. It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed."),
            (&["break 12,21"][..], "Object 1 is a text and cannot be broken: it is written, not an outline. It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed."),
            (&["fillet 2 12,21"][..], "Object 1 is a text and cannot be filleted: it is written, not an outline. It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed."),
            (&["dim", "", "12,21"][..], "Object 1 (text) is written, not an outline, and has no ends to measure between. Point at a line, an arc or a side of a polyline."),
            (&["dimradius 12,21"][..], "Object 1 (text) is written, not an outline, so it has no radius. Point at a circle, an arc or an arc side of a polyline."),
            (&["dimangular 12,21"][..], "Object 1 (text) is written, not an outline, and an angle is measured between two lines. Point at a line or a straight side of a polyline."),
        ] {
            b.c.log.clear();
            b.run(lines);
            assert_eq!(b.errors(), [why], "{lines:?}");
            assert_eq!(b.d.entities, was, "{lines:?}");
            b.c.cancel();
            b.run(&["select none"]);
        }
        // it gives a snap nothing to find: the start of its first stroke is not an end
        b.run(&["line end 10,20"]);
        assert_eq!(b.d.entities, was);
        b.c.cancel();
        // and it is listed with what it says
        b.c.log.clear();
        b.run(&["list 12,21 101,51", ""]);
        assert_eq!(
            b.infos(),
            [
                format!("object 1 of 4: text \"SLOT 4 WIDE\"   at 10,20   justified left   height 3.5   angle 0{DEG}   width 30.916666667"),
                format!("object 2 of 4: note of 3 lines   at 100,50   justified left   height 3   angle 0{DEG}   width 39.75"),
                "  line 1: \"NOTES\"".to_string(),
                "  line 2: \"1. Break all edges\"".to_string(),
                "  line 3: \"2. Zinc plated\"".to_string(),
            ]
        );
    }

    #[test]
    fn what_is_typed_shows_where_it_will_be_written() {
        let mut b = Bench::new();
        b.run(&["text 10,20 3 30"]);
        assert_eq!(b.c.writing("", &b.d), None);
        assert_eq!(b.c.writing("SLOT %%c4 ", &b.d), Some(text(p(10.0, 20.0), 3.0, 30.0, Justify::Left, &["SLOT \u{d8}4"])));
        b.run(&["SLOT"]);
        assert_eq!(b.c.writing("more", &b.d), None);
        // the next line of a note, a line lower: 1.6 heights
        b.run(&["mtext c 50,50 5 0", "ONE"]);
        assert_eq!(b.c.writing("TWO", &b.d), Some(text(p(50.0, 42.0), 5.0, 0.0, Justify::Centre, &["TWO"])));
        b.run(&["TWO", ""]);
        // the line of a text that is being given new words, and a line that is being added
        b.run(&["textedit 50,51 line 2"]);
        assert_eq!(b.c.writing("2", &b.d), Some(text(p(50.0, 42.0), 5.0, 0.0, Justify::Centre, &["2"])));
        b.run(&["", "add"]);
        assert_eq!(b.c.writing("3", &b.d), Some(text(p(50.0, 34.0), 5.0, 0.0, Justify::Centre, &["3"])));
        // nothing while a point or a number is asked for
        b.run(&["", "height"]);
        assert_eq!(b.c.writing("7", &b.d), None);
    }
}
