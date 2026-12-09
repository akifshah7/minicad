//! The `leader` command, and what is said of a leader that could not
//! simply follow the shape its arrow is on.
//!
//! `leader` (`le`) asks for the shape the arrow is to point at, which is
//! pointed at: the arrow lands on the point of its outline nearest the
//! click or the typed point, or on the snap in reach if that is on the
//! shape. Then for the next point of the line, then for one more or Enter,
//! and then for the note, which is the rest of the typed line as it is:
//! `leader 48,3 58,12 62,12 HOLE 8 THRU`. With one point after the arrow,
//! the word `note` says the points are all given: `leader 48,3 58,12 note
//! HOLE 8 THRU`.
//!
//! The leader is drawn in the current dimension style, which gives it the
//! size of its arrowhead, the height of its note and the gap before it,
//! and its arrow is tied to the shape (`Drawing::tie_leader`).

use super::{Active, Commands, GIVEN_ALREADY, Once};
use crate::drawing::{Drawing, Entity, LeaderNote};
use crate::geom::{Point, fmt_exact, fmt_point, fmt_point_exact};
use crate::leader;
use crate::select;
use crate::text;
use crate::track::By;
use crate::view::View;

/// What an arrow can point at, for a refusal.
const SHAPES: &str = "The arrow of a leader points at a line, an arc, a circle or a polyline: click one, or type a point on it.";

impl Commands {
    pub(super) fn leader_prompt(points: usize, note: bool) -> &'static str {
        match (points, note) {
            (_, true) => "leader - the note:",
            (0, _) => "leader - click the shape the arrow is to point at (or type a point on it):",
            (1, _) => "leader - the next point of the line (or undo):",
            _ => "leader - one more point, or Enter to write the note here (or note, undo):",
        }
    }

    /// What to say of a word that is neither a point nor anything else
    /// `leader` takes.
    pub(super) fn leader_complaint(points: usize) -> &'static str {
        match points {
            0 => "is not a shape. Click a line, an arc, a circle or a polyline, or type a point on it such as 10,20.",
            1 => "is not a point. Type 10,20 or @5,0 or @50<30, or click; undo takes the arrow point back.",
            _ => "is not a point. Type 10,20 or @5,0, or click; note or Enter goes on to the note, undo takes the last point back.",
        }
    }

    /// Whether `leader` is asking for its arrow point: a shape to point at.
    pub(super) fn leader_aims(&self) -> bool {
        matches!(&self.active, Active::Leader { points, note: false, .. } if points.is_empty())
    }

    /// Whether the rest of the typed line is the note of a leader.
    pub(super) fn leader_takes_line(&self) -> bool {
        matches!(self.active, Active::Leader { note: true, .. })
    }

    /// The leader as it stands while its points are given, with one more
    /// at `mouse`: what a click there would make of it, with no note yet.
    pub(super) fn leader_shown(&self, mouse: Point) -> Option<Entity> {
        let Active::Leader { points, note: false, .. } = &self.active else { return None };
        let mut points = points.clone();
        if points.last().is_some_and(|last| *last != mouse) {
            points.push(mouse);
        }
        (points.len() > 1).then(|| Entity::Leader { points, text: String::new(), style: self.style_now })
    }

    /// The leader whose note is being typed, with what is typed so far.
    pub(super) fn leader_writing(&self, typed: &str) -> Option<Entity> {
        let Active::Leader { points, note: true, .. } = &self.active else { return None };
        Some(Entity::Leader { points: points.clone(), text: text::typed(typed), style: self.style_now })
    }

    /// `leader` pointed at the object at place `index`, with `p`: the
    /// arrow lands on the point of its outline nearest `p`.
    pub(super) fn leader_arrow(&mut self, index: usize, p: Point, drawing: &Drawing) -> bool {
        let Some(entity) = drawing.entities.get(index) else { return false };
        let what = format!("Object {} ({})", index + 1, select::kind(entity));
        let Some((tip, _)) = leader::nearest(entity, p) else {
            let why = match entity {
                Entity::Text { .. } => "is written, not a shape with an outline",
                Entity::Hatch { .. } => "fills an area and has no outline of its own",
                Entity::Leader { .. } => "is a leader itself",
                _ => "measures other objects and is not a shape itself",
            };
            return self.refuse(format!("{what} {why}. {SHAPES} Nothing is drawn yet."));
        };
        self.info(format!("{what}: the arrow is on it at {}.", fmt_point_exact(tip)));
        self.active = Active::Leader { on: Some(index), points: vec![tip], note: false };
        self.last_point = tip;
        true
    }

    /// A click while `leader` asks for its arrow: the shape under the
    /// mouse, within reach. A snap in reach that is on a shape is the
    /// arrow point itself, to the bit.
    pub(super) fn leader_click(&mut self, p: Point, drawing: &Drawing, view: &View) {
        let aim = self.aim_at(p, drawing, view);
        let asked = self.once.take();
        if let By::Object(mode) = aim.by {
            let on = |i: &usize| drawing.seen(*i) && !drawing.entities[*i].annotates() && drawing.entities[*i].distance_to(aim.point) <= leader::near(&drawing.entities[*i]);
            // Of several shapes that have the point, the one a click would take.
            let shape = (0..drawing.entities.len()).filter(on).max_by_key(|&i| (drawing.open(i), i));
            self.echo(&format!("{} {}", mode.name(), fmt_point_exact(aim.point)));
            match shape {
                Some(index) => {
                    self.leader_arrow(index, aim.point, drawing);
                }
                None => {
                    self.refuse(format!("{} is on the outline of no shape. {SHAPES}", fmt_point_exact(aim.point)));
                }
            }
            return;
        }
        self.echo(&fmt_point(p));
        if let Some(Once::Only(mode)) = asked {
            let why = self.no_snap(mode, Some((p, view)));
            self.refuse(why);
            return;
        }
        match drawing.pick_to_measure(p, self.pick_px / view.scale) {
            Some(index) => {
                self.leader_arrow(index, p, drawing);
            }
            None => self.info("Nothing there."),
        }
    }

    /// A point, typed or clicked, while `leader` asks.
    pub(super) fn leader_point(&mut self, p: Point, drawing: &Drawing) -> bool {
        let Active::Leader { points, note, .. } = &mut self.active else { return false };
        if *note {
            return self.refuse("A point is not what is asked for here: type the note.");
        }
        // A typed point for the arrow means the shape nearest to it,
        // however far, as it does for a dimension. What is written on the
        // drawing or fills it is passed over: a point beside a hole in a
        // hatched plate means the hole. Of two shapes equally near, the
        // one that is not locked, and then the one drawn later.
        if points.is_empty() {
            let shapes = (0..drawing.entities.len()).filter(|&i| drawing.seen(i) && !drawing.entities[i].annotates());
            let nearest = shapes.min_by(|&i, &j| {
                let (di, dj) = (drawing.entities[i].distance_to(p), drawing.entities[j].distance_to(p));
                di.total_cmp(&dj).then((!drawing.open(i)).cmp(&!drawing.open(j))).then(j.cmp(&i))
            });
            return match nearest {
                Some(index) => self.leader_arrow(index, p, drawing),
                None => self.refuse(format!("There is no shape in the drawing for an arrow to point at. {SHAPES}")),
            };
        }
        if points.last() == Some(&p) {
            return self.refuse(GIVEN_ALREADY);
        }
        points.push(p);
        // An arrow point and two more are all a leader takes.
        *note = points.len() == 3;
        self.last_point = p;
        true
    }

    /// A word typed while `leader` asks. `None` if it is for the command
    /// line at large: a point, a snap, another command.
    pub(super) fn leader_word(&mut self, word: &str) -> Option<bool> {
        let Active::Leader { on, points, note } = &mut self.active else { return None };
        if *note {
            return None;
        }
        match word.to_ascii_lowercase().as_str() {
            "u" | "undo" => {
                let Some(taken) = points.pop() else {
                    return Some(self.refuse("There is no point of the leader to take back yet."));
                };
                let said = if points.is_empty() {
                    *on = None;
                    format!("The arrow point {} is taken back: point at the shape again.", fmt_point_exact(taken))
                } else {
                    format!("The point {} is taken back.", fmt_point_exact(taken))
                };
                if let Some(last) = points.last() {
                    self.last_point = *last;
                }
                self.info(said);
                Some(true)
            }
            "note" | "n" | "text" | "t" if !points.is_empty() => {
                if let Some(why) = leader::fault(points) {
                    return Some(self.refuse(format!("{why} Give the next point first.")));
                }
                *note = true;
                Some(true)
            }
            _ => None,
        }
    }

    /// Enter on an empty line while `leader` asks.
    pub(super) fn leader_enter(&mut self) {
        let Active::Leader { points, note, .. } = &mut self.active else { return };
        if points.is_empty() {
            self.active = Active::Idle;
        } else if let Some(why) = leader::fault(points) {
            self.error(format!("{why} Give the next point, or press Esc to leave the command. Nothing is drawn yet."));
        } else if !*note {
            *note = true;
        } else {
            self.error(
                "A leader needs a note: a line with an arrow and nothing written at its end says nothing. \
                 Type the note, or press Esc to leave the command. Nothing is drawn yet.",
            );
        }
    }

    /// The rest of a typed line, `raw`, as the note of the leader: the
    /// leader is drawn, tied to its shape, and the command ends.
    pub(super) fn leader_note(&mut self, raw: &str, drawing: &mut Drawing) -> bool {
        let Active::Leader { on, points, note: true } = &self.active else { return false };
        let (on, points) = (*on, points.clone());
        let line = text::typed(raw);
        if let Some(why) = text::fault(&line) {
            return self.refuse(format!("{why} Nothing is drawn yet: type the note again."));
        }
        // The shape is still there, with the arrow point on it.
        let shape = on.filter(|&place| {
            let held = drawing.entities.get(place).and_then(|shape| leader::nearest(shape, points[0]));
            held.is_some_and(|(tip, _)| tip == points[0])
        });
        let Some(place) = shape else {
            self.active = Active::Idle;
            return self.refuse("The shape the arrow was on is no longer there. Nothing is drawn: start leader again.");
        };
        let style = drawing.style_now();
        let index = drawing.entities.len();
        let through: Vec<String> = points.iter().skip(1).map(|p| fmt_point_exact(*p)).collect();
        self.info(format!(
            "Leader \"{line}\" from {} on object {} ({}) to {}, arrowhead {}, note {} high: object {}.",
            fmt_point_exact(points[0]),
            place + 1,
            select::kind(&drawing.entities[place]),
            through.join(" and "),
            fmt_exact(style.arrow),
            fmt_exact(style.height),
            index + 1
        ));
        self.last_point = points[points.len() - 1];
        drawing.add(Entity::Leader { points, text: line, style });
        drawing.tie_leader(index, place);
        self.active = Active::Idle;
        true
    }

    /// Says what became of the leaders that could not simply go along
    /// with their shapes when the drawing was last brought up to date.
    pub(super) fn leaders_say(&mut self, drawing: &mut Drawing) {
        for note in drawing.leader_notes() {
            match note {
                LeaderNote::Stays { leader, at } => {
                    let on = match drawing.leader_on(leader) {
                        Some(place) => format!("object {} ({})", place + 1, select::kind(&drawing.entities[place])),
                        None => "its shape".to_string(),
                    };
                    self.info(format!(
                        "Leader {} is tied to {on} and keeps its arrow on it, at {}: the rest of it is where it was put. Change the shape and the whole leader goes along.",
                        leader + 1,
                        fmt_point_exact(at)
                    ));
                }
                LeaderNote::Loose { leader, kind } => {
                    self.info(format!(
                        "Leader {} is no longer tied to anything: the {kind} its arrow was on is gone. It stays as it is drawn and follows nothing from now on.",
                        leader + 1
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::LogKind;
    use crate::dimstyle::Style;

    const DIA: &str = "\u{d8}";

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn leader(points: &[(f64, f64)], text: &str) -> Entity {
        Entity::Leader { points: points.iter().map(|&(x, y)| p(x, y)).collect(), text: text.to_string(), style: Style::STANDARD }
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

        /// The plate with a leader from the top of the hole, 40,25, by way
        /// of 50,35 to 56,35, that says HOLE 10: object 3.
        fn led() -> Bench {
            let mut b = Bench::plate();
            b.run(&["leader 40,30 50,35 56,35 HOLE 10"]);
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

        fn said(&self, kind: LogKind) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == kind).map(|l| l.text.as_str()).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.said(LogKind::Error)
        }

        fn infos(&self) -> Vec<&str> {
            self.said(LogKind::Info)
        }

        fn last(&self) -> &str {
            self.c.log.last().map_or("", |l| l.text.as_str())
        }

        /// The points of the leader at `place`.
        fn points(&self, place: usize) -> Vec<Point> {
            match &self.d.entities[place] {
                Entity::Leader { points, .. } => points.clone(),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn an_arrow_point_one_or_two_more_and_a_note_make_a_leader_tied_to_its_shape() {
        // all on one line: the arrow lands on the point of the hole nearest 40,30
        let mut b = Bench::plate();
        b.run(&["leader 40,30 50,35 56,35 HOLE 10"]);
        assert_eq!(
            b.infos(),
            [
                "Object 2 (circle): the arrow is on it at 40,25.",
                "Leader \"HOLE 10\" from 40,25 on object 2 (circle) to 50,35 and 56,35, arrowhead 3, note 3.5 high: object 3.",
            ]
        );
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE 10"));
        assert_eq!(b.d.leader_on(2), Some(1));
        assert!(b.c.idle());
        // a thing at a time, with Enter after the second point: the note is asked for there
        let mut b = Bench::plate();
        b.run(&["le"]);
        assert_eq!(b.c.prompt(), "leader - click the shape the arrow is to point at (or type a point on it):");
        b.run(&["63,10"]);
        assert_eq!(b.c.prompt(), "leader - the next point of the line (or undo):");
        b.run(&["@10,10"]);
        assert_eq!(b.c.prompt(), "leader - one more point, or Enter to write the note here (or note, undo):");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "leader - the note:");
        assert_eq!(b.d.entities.len(), 2);
        b.run(&["RIGHT EDGE"]);
        assert_eq!(b.d.entities[2], leader(&[(60.0, 10.0), (70.0, 20.0)], "RIGHT EDGE"));
        assert_eq!(b.d.leader_on(2), Some(0));
        // on one line the word note says that the points are all given
        b.run(&["leader 30,-5 @5,-10 note BOTTOM EDGE"]);
        assert_eq!(b.d.entities[3], leader(&[(30.0, 0.0), (35.0, -10.0)], "BOTTOM EDGE"));
        // after a third point the note follows without it; @ goes on from the last point of the leader
        b.run(&["leader 10,45 @0,10 @5,0 TOP", "line @0,0 @1,1", ""]);
        assert_eq!(b.d.entities[4], leader(&[(10.0, 40.0), (10.0, 50.0), (15.0, 50.0)], "TOP"));
        assert_eq!(b.d.entities[5], Entity::Line { a: p(15.0, 50.0), b: p(16.0, 51.0) });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // a point that is on the shape already is the arrow point, to the bit
        b.run(&["leader 0.3,40 @5,5 note T"]);
        assert_eq!(b.points(6)[0], p(0.3, 40.0));
    }

    #[test]
    fn no_word_of_the_note_is_an_option_a_point_or_a_command() {
        let mut b = Bench::plate();
        b.run(&["leader 40,30 50,35 56,35   line 10,20  undo %%c8 note"]);
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], &format!("line 10,20  undo {DIA}8 note")));
        assert_eq!(b.d.entities.len(), 3);
        // typed by itself at the prompt it is the same
        b.run(&["leader 40,10 50,5", "", &format!("{DIA}10 THRU 2 PLACES")]);
        assert_eq!(b.d.entities[3], leader(&[(40.0, 15.0), (50.0, 5.0)], &format!("{DIA}10 THRU 2 PLACES")));
        assert!(b.errors().is_empty() && b.c.idle(), "{:?}", b.errors());
    }

    #[test]
    fn a_click_puts_the_arrow_on_the_shape_under_the_mouse_and_a_snap_on_it_is_taken() {
        let mut b = Bench::plate();
        b.run(&["leader"]);
        // the shape a click would take is marked
        assert_eq!(b.c.marked(Some(p(40.0, 25.5)), &b.d, &b.v), [1]);
        assert_eq!(b.c.marked(Some(p(30.0, 30.0)), &b.d, &b.v), Vec::<usize>::new());
        // what is written is not marked: a click on it would be refused
        b.run(&["text 70,20 3.5 0 PLATE", "leader"]);
        assert_eq!(b.c.marked(Some(p(75.0, 21.0)), &b.d, &b.v), Vec::<usize>::new());
        b.run(&["select last", "delete", "leader"]);
        // off any shape: nothing, and it still asks
        b.click(30.0, 30.0);
        assert_eq!(b.last(), "Nothing there.");
        // near the hole: the nearest point of it
        b.click(40.0, 25.5);
        assert_eq!(b.last(), "Object 2 (circle): the arrow is on it at 40,25.");
        assert_eq!(b.c.marked(None, &b.d, &b.v), [1]);
        // the leader so far is shown with its next point at the mouse
        assert_eq!(b.c.preview(p(50.0, 35.0)), [leader(&[(40.0, 25.0), (50.0, 35.0)], "")]);
        b.click(50.0, 35.0);
        assert_eq!(b.c.preview(p(56.0, 35.0)), [leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "")]);
        b.click(56.0, 35.0);
        // the note is shown where it will be written as it is typed, and before
        assert_eq!(b.c.prompt(), "leader - the note:");
        assert_eq!(b.c.writing("", &b.d), Some(leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "")));
        assert_eq!(b.c.writing("HOLE %%c1", &b.d), Some(leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], &format!("HOLE {DIA}1"))));
        // a click now is not an answer
        b.click(70.0, 35.0);
        assert_eq!(b.c.prompt(), "leader - the note:");
        b.run(&["HOLE 10"]);
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE 10"));
        // a click near a corner takes the corner itself, by the end snap
        b.run(&["leader"]);
        b.click(59.4, 0.5);
        assert!(b.said(LogKind::Echo).last().unwrap().ends_with(": end 60,0"), "{:?}", b.said(LogKind::Echo).last());
        b.click(70.0, -10.0);
        b.run(&["", "CORNER"]);
        assert_eq!(b.d.entities[3], leader(&[(60.0, 0.0), (70.0, -10.0)], "CORNER"));
        assert_eq!(b.d.leader_on(3), Some(0));
        // the centre of the hole is no point of its outline: with the mouse
        // near it there is no snap to it, and nothing to point at
        b.run(&["leader"]);
        assert_eq!(b.c.snap_at(p(40.2, 20.2), &b.d, &b.v), None);
        b.click(40.2, 20.2);
        assert_eq!(b.last(), "Nothing there.");
        // asked for by name it is refused, with the reason
        b.run(&["cen"]);
        b.click(40.0, 25.2);
        assert_eq!(b.errors().last().copied(), Some("40,20 is on the outline of no shape. The arrow of a leader points at a line, an arc, a circle or a polyline: click one, or type a point on it."));
        assert_eq!(b.d.entities.len(), 4);
    }

    #[test]
    fn a_leader_with_no_second_point_or_no_note_is_refused_with_the_reason() {
        let mut b = Bench::plate();
        let was = b.d.entities.clone();
        // Enter after the arrow point alone
        b.run(&["leader 40,30", ""]);
        assert_eq!(
            b.errors(),
            ["A leader needs a second point: the arrow point alone gives no line to draw and no place for the note. Give the next point, or press Esc to leave the command. Nothing is drawn yet."]
        );
        assert_eq!(b.c.prompt(), "leader - the next point of the line (or undo):");
        // and the word note there
        b.c.log.clear();
        b.run(&["note HOLE"]);
        assert_eq!(b.errors(), ["A leader needs a second point: the arrow point alone gives no line to draw and no place for the note. Give the next point first."]);
        // the arrow point again is no second point
        b.c.log.clear();
        b.run(&["40,25"]);
        assert_eq!(b.errors(), [GIVEN_ALREADY]);
        // Enter with no note
        b.c.log.clear();
        b.run(&["50,35", "", ""]);
        assert_eq!(
            b.errors(),
            ["A leader needs a note: a line with an arrow and nothing written at its end says nothing. Type the note, or press Esc to leave the command. Nothing is drawn yet."]
        );
        assert_eq!(b.c.prompt(), "leader - the note:");
        // a note the font cannot write
        b.c.log.clear();
        b.run(&["caf\u{e9}"]);
        assert!(b.errors()[0].starts_with("\"\u{e9}\" cannot be written:") && b.errors()[0].ends_with("Nothing is drawn yet: type the note again."), "{:?}", b.errors());
        assert_eq!(b.c.prompt(), "leader - the note:");
        assert_eq!(b.d.entities, was);
        // Escape leaves the command with nothing drawn
        b.c.cancel();
        assert!(b.c.idle());
        assert_eq!(b.d.entities, was);
        // a word that is no point
        for (lines, why) in [
            (&["leader", "here"][..], "\"here\" is not a shape. Click a line, an arc, a circle or a polyline, or type a point on it such as 10,20."),
            (&["leader 40,30 there"][..], "\"there\" is not a point. Type 10,20 or @5,0 or @50<30, or click; undo takes the arrow point back."),
            (&["leader 40,30 50,35 HOLE"][..], "\"HOLE\" is not a point. Type 10,20 or @5,0, or click; note or Enter goes on to the note, undo takes the last point back."),
        ] {
            b.c.cancel();
            b.c.log.clear();
            b.run(lines);
            assert_eq!(b.errors(), [why], "{lines:?}");
            assert_eq!(b.d.entities, was, "{lines:?}");
        }
        // undo takes the points back one at a time, the arrow point last
        b.c.cancel();
        b.c.log.clear();
        b.run(&["leader 40,30 50,35 undo"]);
        assert_eq!(b.last(), "The point 50,35 is taken back.");
        assert_eq!(b.c.prompt(), "leader - the next point of the line (or undo):");
        b.run(&["undo"]);
        assert_eq!(b.last(), "The arrow point 40,25 is taken back: point at the shape again.");
        assert_eq!(b.c.prompt(), "leader - click the shape the arrow is to point at (or type a point on it):");
        b.run(&["undo"]);
        assert_eq!(b.errors(), ["There is no point of the leader to take back yet."]);
        // Enter with no arrow point ends the command
        b.run(&[""]);
        assert!(b.c.idle());
        // with nothing drawn there is nothing to point at
        let mut empty = Bench::new();
        empty.run(&["leader 0,0"]);
        assert_eq!(
            empty.errors(),
            ["There is no shape in the drawing for an arrow to point at. The arrow of a leader points at a line, an arc, a circle or a polyline: click one, or type a point on it."]
        );
    }

    #[test]
    fn the_arrow_points_at_a_shape_and_not_at_what_is_written_or_measured() {
        let mut b = Bench::plate();
        b.run(&["text 70,20 3.5 0 PLATE", "dimdiameter 40,25 @-30,30", "hatch 10,10", "", "leader 40,30 50,35 56,35 HOLE 10"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let was = b.d.entities.clone();
        // a click on each of them, with no shape in reach
        for (at, why) in [
            ((75.0, 21.0), "Object 3 (text) is written, not a shape with an outline."),
            ((15.0, 45.0), "Object 4 (dimension) measures other objects and is not a shape itself."),
            ((15.0, 15.0), "Object 5 (hatch) fills an area and has no outline of its own."),
            ((53.0, 35.0), "Object 6 (leader) is a leader itself."),
        ] {
            b.c.log.clear();
            b.run(&["leader"]);
            b.click(at.0, at.1);
            assert_eq!(b.errors(), [format!("{why} The arrow of a leader points at a line, an arc, a circle or a polyline: click one, or type a point on it. Nothing is drawn yet.")], "{at:?}");
            assert_eq!(b.c.prompt(), "leader - click the shape the arrow is to point at (or type a point on it):");
        }
        // a typed point means the nearest shape, past whatever is written
        // or ruled nearer to it: here the hole, from inside the hatching
        b.c.log.clear();
        b.run(&["leader 47,20 @10,-10 note SIDE"]);
        assert_eq!(b.infos()[0], "Object 2 (circle): the arrow is on it at 45,20.");
        assert_eq!(b.d.entities[..6], was[..]);
        // a shape on a layer that is off cannot be pointed at; one on a locked layer can
        b.run(&["layer new HOLES", "select 35,20", "properties layer HOLES", "select none", "layer lock HOLES"]);
        b.c.log.clear();
        b.run(&["leader 40,14 @10,-20 note LOCKED"]);
        assert_eq!(b.infos()[0], "Object 2 (circle): the arrow is on it at 40,15.");
        b.run(&["layer unlock HOLES", "layer off HOLES"]);
        b.c.log.clear();
        b.run(&["leader 40,14 @10,-20 note HIDDEN"]);
        assert_eq!(b.infos()[0], "Object 1 (polyline): the arrow is on it at 40,0.");
    }

    #[test]
    fn a_leader_goes_along_when_its_shape_is_moved_scaled_or_stretched() {
        // the hole moved: every point of the leader goes by as much, to the bit
        let mut b = Bench::led();
        b.run(&["select 40,15", "move 0,0 @-12.5,3", "select none"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(27.5, 23.0), radius: 5.0 });
        assert_eq!(b.d.entities[2], leader(&[(27.5, 28.0), (37.5, 38.0), (43.5, 38.0)], "HOLE 10"));
        assert_eq!(b.d.leader_on(2), Some(1));
        // scaled about its centre: the arrow is as far round, on the larger hole
        b.run(&["select 27.5,18", "scale 27.5,23 2", "select none"]);
        assert_eq!(b.d.entities[2], leader(&[(27.5, 33.0), (37.5, 43.0), (43.5, 43.0)], "HOLE 10"));
        // rotated about the corner of the plate: the arrow is on the hole where it is now
        b.run(&["select 27.5,13", "rotate 0,0 -90", "select none"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(23.0, -27.5), radius: 10.0 });
        assert_eq!(b.d.entities[2], leader(&[(23.0, -17.5), (33.0, -7.5), (39.0, -7.5)], "HOLE 10"));
        assert!(b.infos().iter().all(|said| !said.starts_with("Leader")), "{:?}", b.infos());
        // an arrow on a side of the plate goes with that side when the plate is stretched
        let mut b = Bench::plate();
        b.run(&["leader 65,10 @10,10 note RIGHT", "leader -5,10 @-10,10 note LEFT", "stretch 55,-5 62,45 0,0 @12,0"]);
        assert_eq!(b.d.entities[2], leader(&[(72.0, 10.0), (82.0, 20.0)], "RIGHT"));
        assert_eq!(b.d.entities[3], leader(&[(0.0, 10.0), (-10.0, 20.0)], "LEFT"));
        // and with the plate when all of that is moved, selected or not
        b.run(&["select 30,0", "move 0,0 @0,-7", "select none"]);
        assert_eq!(b.d.entities[2], leader(&[(72.0, 3.0), (82.0, 13.0)], "RIGHT"));
        assert_eq!(b.d.entities[3], leader(&[(0.0, 3.0), (-10.0, 13.0)], "LEFT"));
        b.run(&["select all", "move 0,0 @1,1", "select none"]);
        assert_eq!(b.d.entities[2], leader(&[(73.0, 4.0), (83.0, 14.0)], "RIGHT"));
        assert_eq!((b.d.leader_on(2), b.d.leader_on(3)), (Some(0), Some(0)));
    }

    #[test]
    fn a_leader_moved_alone_keeps_its_arrow_on_the_shape_and_says_so() {
        let mut b = Bench::led();
        b.run(&["select 53,35", "move 0,0 @10,-2", "select none"]);
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (60.0, 33.0), (66.0, 33.0)], "HOLE 10"));
        assert_eq!(
            b.infos().into_iter().filter(|said| said.starts_with("Leader")).collect::<Vec<_>>(),
            ["Leader 3 is tied to object 2 (circle) and keeps its arrow on it, at 40,25: the rest of it is where it was put. Change the shape and the whole leader goes along."]
        );
        assert_eq!(b.d.leader_on(2), Some(1));
        // once said, it is not said again, and the leader still follows the hole
        b.c.log.clear();
        b.run(&["select 40,15", "move 0,0 @5,0", "select none"]);
        assert_eq!(b.d.entities[2], leader(&[(45.0, 25.0), (65.0, 33.0), (71.0, 33.0)], "HOLE 10"));
        assert!(b.infos().iter().all(|said| !said.starts_with("Leader")), "{:?}", b.infos());
        // moved along with its shape it has gone where the shape has
        b.run(&["select 45,15 68,33", "move 0,0 @0,10", "select none"]);
        assert_eq!(b.d.entities[2], leader(&[(45.0, 35.0), (65.0, 43.0), (71.0, 43.0)], "HOLE 10"));
        assert!(b.infos().iter().all(|said| !said.starts_with("Leader")), "{:?}", b.infos());
        // and turned and scaled with it: a quarter turn about the origin, then half the size
        b.run(&["select all", "rotate 0,0 90", "scale 0,0 0.5", "select none"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(-15.0, 22.5), radius: 2.5 });
        assert_eq!(b.d.entities[2], leader(&[(-17.5, 22.5), (-21.5, 32.5), (-21.5, 35.5)], "HOLE 10"));
        assert_eq!(b.d.leader_on(2), Some(1));
        assert!(b.infos().iter().all(|said| !said.starts_with("Leader")), "{:?}", b.infos());
    }

    #[test]
    fn a_copy_of_a_leader_with_its_shape_is_tied_to_the_copy() {
        let mut b = Bench::led();
        b.run(&["select all", "copy 0,0 @100,0", "select none"]);
        assert_eq!(b.d.entities[5], leader(&[(140.0, 25.0), (150.0, 35.0), (156.0, 35.0)], "HOLE 10"));
        assert_eq!(b.d.leader_on(5), Some(4));
        b.run(&["select 140,15", "move 0,0 @0,-5", "select none"]);
        assert_eq!(b.d.entities[5], leader(&[(140.0, 20.0), (150.0, 30.0), (156.0, 30.0)], "HOLE 10"));
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE 10"));
        // copied alone it is tied to nothing, and stays when the hole goes
        b.run(&["select 53,35", "copy 0,0 @0,20", "select none"]);
        assert_eq!(b.d.entities[6], leader(&[(40.0, 45.0), (50.0, 55.0), (56.0, 55.0)], "HOLE 10"));
        assert_eq!(b.d.leader_on(6), None);
        // in an array each copy is tied to the copy of the hole beside it
        let mut b = Bench::led();
        b.run(&["select 40,15 53,35", "array r 1 3 50", "select none"]);
        assert_eq!((b.d.leader_on(4), b.d.leader_on(6)), (Some(3), Some(5)));
        b.run(&["select 140,15", "scale 140,20 0.5", "select none"]);
        assert_eq!(b.d.entities[6], leader(&[(140.0, 22.5), (150.0, 32.5), (156.0, 32.5)], "HOLE 10"));
    }

    #[test]
    fn a_leader_whose_shape_is_deleted_stays_and_says_that_it_is_tied_to_nothing() {
        let mut b = Bench::led();
        b.run(&["select 40,15", "delete"]);
        assert_eq!(b.d.entities[1], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE 10"));
        assert_eq!(
            b.infos().last().copied(),
            Some("Leader 2 is no longer tied to anything: the circle its arrow was on is gone. It stays as it is drawn and follows nothing from now on.")
        );
        assert_eq!(b.d.leader_on(1), None);
        b.c.log.clear();
        b.run(&["list 53,35", ""]);
        assert_eq!(
            b.infos(),
            [
                "object 2 of 2: leader \"HOLE 10\"   arrow at 40,25   then to 50,35 and 56,35   length 20.142135624   arrowhead 3   text height 3.5",
                "  free: its arrow is on no object, and it stays where it is",
            ]
        );
        // deleted with its shape there is nothing to say
        let mut b = Bench::led();
        b.run(&["select 40,15 53,35", "delete"]);
        assert_eq!(b.d.entities.len(), 1);
        assert!(b.infos().iter().all(|said| !said.starts_with("Leader")), "{:?}", b.infos());
    }

    #[test]
    fn a_shape_that_is_cut_exploded_joined_or_rounded_keeps_its_leader() {
        // on the top side of the plate at 20,40
        let mut b = Bench::plate();
        b.run(&["leader 20,45 @5,10 note TOP", "line 30,30 30,50", "line 10,30 10,50"]);
        let was = leader(&[(20.0, 40.0), (25.0, 50.0)], "TOP");
        assert_eq!(b.d.entities[2], was);
        // exploded: the side that has the arrow point takes over
        b.run(&["select 0,20", "explode"]);
        assert_eq!(b.d.entities[2], was);
        let on = b.d.leader_on(2).unwrap();
        assert_eq!(b.d.entities[on], Entity::Line { a: p(60.0, 40.0), b: p(0.0, 40.0) });
        // trimmed beyond the line at 30: the arrow is on what is left
        b.run(&["select 30,45", "trim 50,40", ""]);
        assert_eq!(b.d.entities[on], Entity::Line { a: p(30.0, 40.0), b: p(0.0, 40.0) });
        assert_eq!(b.d.entities[2], was);
        // broken between 12 and 16: it stays on the piece that has the point
        b.run(&["select none", "break 14,40 12,40 16,40"]);
        assert_eq!(b.d.entities[2], was);
        let on = b.d.leader_on(2).unwrap();
        assert!(matches!(b.d.entities[on], Entity::Line { a, b } if a.y == 40.0 && a.x.min(b.x) <= 20.0 && a.x.max(b.x) >= 20.0), "{:?}", b.d.entities[on]);
        // trimmed from under the arrow, back to the line at 30... the arrow goes to the new end
        let mut b = Bench::plate();
        b.run(&["select 0,20", "explode", "select none", "leader 20,45 @5,10 note TOP", "line 30,30 30,50", "select last", "trim 15,40", ""]);
        let top = b.d.leader_on(5).unwrap();
        assert_eq!(b.d.entities[top], Entity::Line { a: p(60.0, 40.0), b: p(30.0, 40.0) });
        assert_eq!(b.d.entities[5], leader(&[(30.0, 40.0), (35.0, 50.0)], "TOP"));
        // the lines joined into a polyline again: the leader is on that
        let mut b = Bench::plate();
        b.run(&["select 0,20", "explode", "select none", "leader 20,45 @5,10 note TOP", "select 0,20 30,0 60,20 30,40", "join"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let place = b.d.entities.iter().position(Entity::is_leader).unwrap();
        assert_eq!(b.d.entities[place], was);
        let on = b.d.leader_on(place).unwrap();
        assert!(matches!(b.d.entities[on], Entity::Polyline { .. }), "{:?}", b.d.entities[on]);
        // a corner rounded away from under an arrow that was on it: the arrow lands on the arc
        let mut b = Bench::plate();
        b.run(&["leader 60,40 @10,10 note CORNER", "fillet 10", "55,40 60,35", ""]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let tip = b.points(2)[0];
        let far = p(50.0, 30.0).dist(tip);
        assert!((far - 10.0).abs() < 1e-9 && (tip.x - tip.y - 20.0).abs() < 1e-9, "{tip:?}");
        assert_eq!(b.d.leader_on(2), Some(0));
    }

    #[test]
    fn a_leader_is_drawn_in_the_current_dimension_style_and_changes_with_it() {
        let mut b = Bench::plate();
        b.run(&["dimstyle new BIG", "dimstyle set BIG", "dimstyle arrow BIG 5", "dimstyle text BIG 7", "leader 40,30 50,35 56,35 HOLE 10"]);
        let Entity::Leader { style, .. } = &b.d.entities[2] else { panic!() };
        assert_eq!((style.arrow, style.height), (5.0, 7.0));
        assert!(b.infos().last().unwrap().ends_with("arrowhead 5, note 7 high: object 3."), "{:?}", b.infos().last());
        // the note is as high as the style says: its strokes reach 3.5 above and below the end of the line
        let bounds = b.d.entities[2].bounds();
        assert!((bounds.max.y - 38.5).abs() < 1e-9 && bounds.min == p(40.0, 25.0), "{bounds:?}");
        // a change to the style is given to the leader at once, and it is counted
        b.c.log.clear();
        b.run(&["dimstyle arrow BIG 2"]);
        assert_eq!(b.infos(), ["Style BIG: arrow 2 (it was 5); its 1 leader is redrawn."]);
        let Entity::Leader { style, .. } = &b.d.entities[2] else { panic!() };
        assert_eq!(style.arrow, 2.0);
        assert_eq!(b.d.leader_on(2), Some(1));
        // it is put in another style like a dimension, and a style is not deleted from under it
        b.run(&["dimdiameter 40,25 @-30,30"]);
        b.c.log.clear();
        b.run(&["dimstyle list"]);
        assert_eq!(b.infos()[2], "  BIG: arrow 2, text 7, gap 1, 9 decimals, mm decimal, 1 dimension and 1 leader, current");
        b.run(&["dimstyle set Standard"]);
        b.c.log.clear();
        b.run(&["dimstyle delete BIG"]);
        assert!(b.errors()[0].starts_with("Style BIG has 1 dimension and 1 leader drawn in it, and a style is not deleted from under its dimensions."), "{:?}", b.errors());
        b.c.log.clear();
        b.run(&["dimstyle delete BIG Standard"]);
        assert_eq!(b.infos(), ["Style BIG deleted: its 1 dimension and 1 leader are drawn in Standard now: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. 1 style left."]);
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE 10"));
        b.run(&["dimstyle new SMALL", "dimstyle text SMALL 2", "select 53,35"]);
        b.c.log.clear();
        b.run(&["dimstyle put SMALL", "select none"]);
        assert_eq!(b.infos()[0], "1 leader put in style SMALL: arrow 3, text 2, gap 1, 9 decimals, mm decimal.");
        // list names its style once there are styles
        b.c.log.clear();
        b.run(&["list 53,35", ""]);
        assert_eq!(
            b.infos(),
            [
                "object 3 of 4, in style SMALL: leader \"HOLE 10\"   arrow at 40,25   then to 50,35 and 56,35   length 20.142135624   arrowhead 3   text height 2",
                "  its arrow is on object 2 (circle): moved or changed, that takes the leader and its note along",
            ]
        );
    }

    #[test]
    fn a_leader_is_not_cut_carried_on_copied_beside_broken_rounded_or_measured() {
        let mut b = Bench::led();
        b.run(&["line 45,20 45,50"]);
        let was = b.d.entities.clone();
        for (lines, why) in [
            (&["offset 2 53,35"][..], "Object 3 is a leader and cannot be offset"),
            (&["break 53,35"][..], "Object 3 is a leader and cannot be broken"),
            (&["fillet 2 53,35"][..], "Object 3 is a leader and cannot be filleted"),
            (&["chamfer 2 2 53,35"][..], "Object 3 is a leader and cannot be chamfered"),
            (&["select 45,40", "trim 43,28"][..], "Object 3 (leader) cannot be trimmed"),
            (&["select 45,40", "extend 56,35"][..], "Object 3 (leader) cannot be extended"),
            (&["select 53,35", "explode"][..], "Object 3 (leader) is one piece already"),
            (&["dimradius 53,35"][..], "Object 3 (leader) points at a shape and has no radius of its own."),
            (&["dim", "", "53,35"][..], "Object 3 (leader) points at a shape and is not measured itself."),
            (&["dimangular 53,35"][..], "Object 3 (leader) points at a shape and is not measured itself."),
        ] {
            b.c.cancel();
            b.run(&["select none"]);
            b.c.log.clear();
            b.run(lines);
            assert!(b.errors().len() == 1 && b.errors()[0].starts_with(why), "{lines:?}: {:?}", b.errors());
            assert_eq!(b.d.entities, was, "{lines:?}");
        }
        // it bounds no hatch and gives no snap
        b.c.cancel();
        b.run(&["select none", "line"]);
        assert_eq!(b.c.snap_at(p(50.2, 35.2), &b.d, &b.v), None);
        assert_eq!(b.c.snap_at(p(45.2, 20.2), &b.d, &b.v).map(|snap| snap.point), Some(p(45.0, 20.0)));
        b.c.log.clear();
        b.run(&["hatch 52,36", ""]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let filled = b.d.entities.last().and_then(Entity::area).unwrap();
        assert!((filled - (2400.0 - 25.0 * std::f64::consts::PI)).abs() < 1e-6, "{filled}");
    }

    #[test]
    fn textedit_changes_the_note_of_a_leader() {
        let mut b = Bench::led();
        b.run(&["textedit 53,35"]);
        assert_eq!(b.last(), "Object 3 (leader) reads \"HOLE 10\", 3.5 high.");
        assert_eq!(b.c.prompt(), "textedit - the new words of the line (Enter leaves it):");
        // the new words are shown in place as they are typed
        assert_eq!(b.c.writing("HOLE 12", &b.d), Some(leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], "HOLE 12")));
        b.run(&[&format!("{DIA}10 THRU 2 PLACES")]);
        assert_eq!(b.last(), format!("Object 3 (leader): its note now reads \"{DIA}10 THRU 2 PLACES\" (it read \"HOLE 10\")."));
        assert_eq!(b.d.entities[2], leader(&[(40.0, 25.0), (50.0, 35.0), (56.0, 35.0)], &format!("{DIA}10 THRU 2 PLACES")));
        assert!(b.c.idle());
        // it is still tied to its hole
        b.run(&["select 40,15", "move 0,0 @0,-5", "select none"]);
        assert_eq!(b.points(2), [p(40.0, 20.0), p(50.0, 30.0), p(56.0, 30.0)]);
        // selected, it is the one textedit takes; what it reads already and Enter change nothing
        b.run(&["select 53,30", "textedit", &format!("{DIA}10 THRU 2 PLACES")]);
        assert_eq!(b.errors(), [format!("The note of object 3 reads \"{DIA}10 THRU 2 PLACES\" already. Nothing changed.")]);
        b.run(&[""]);
        assert_eq!(b.last(), "Nothing typed: the note is as it was.");
        assert!(b.c.idle());
    }
}
