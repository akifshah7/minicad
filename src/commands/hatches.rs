//! `hatch`: fills the area a point is in.
//!
//! `hatch` (`h`, `bh`) asks for a point, clicked or typed, and hatches the
//! area that point is in: as far as the lines, arcs, circles and polylines
//! that can be seen shut it in, whether they cross, touch or meet end to
//! end, with whatever closed shapes lie inside it left clear
//! (`region.rs`). It goes on asking, for the next area, until Enter.
//!
//! `solid` fills the area in; `lines` rules it with lines, at the angle
//! `angle` gives and as far apart as `spacing` gives. What is set stays
//! set, for the next area and the next time the command is run.
//!
//! The hatch is tied to the objects its area lies between
//! (`Drawing::add_hatch`). `Commands::attach`, which runs after every word
//! and every click, brings it up to date with them, and says here what
//! became of a hatch that could not follow.
//!
//! A point with nothing closed round it is refused. If what is round it
//! would close but for a gap or two, those are said, and are kept to be
//! ringed in the drawing until the next point is given.

use super::{Active, Commands};
use crate::coords::number;
use crate::drawing::{Drawing, Entity, HatchNote};
use crate::geom::{Point, fmt_num, fmt_point_exact};
use crate::hatch::{self, Fill};
use crate::listing::objects_named;
use crate::region::{Gap, Map, Miss};
use crate::select::kind;
use std::rc::Rc;

/// What `hatch` is asking for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask {
    /// A point in the area to hatch, or an option.
    Point,
    /// The angle of the lines.
    Angle,
    /// How far apart the lines are.
    Spacing,
}

/// The map of what can bound a hatch, with the objects it was made of: it
/// is made once and kept for as long as those are what is in the drawing.
pub(super) struct Mapped {
    of: Vec<(usize, Entity)>,
    map: Rc<Map>,
}

pub(super) const HATCH_LINES: &str = "hatch - a point inside the area to rule with lines (or angle, spacing, solid, undo):";
pub(super) const HATCH_SOLID: &str = "hatch - a point inside the area to fill in (or lines, undo):";

impl Commands {
    pub(super) fn hatch_prompt(&self, ask: Ask) -> &'static str {
        match (ask, self.hatch_fill) {
            (Ask::Point, Fill::Lines { .. }) => HATCH_LINES,
            (Ask::Point, Fill::Solid) => HATCH_SOLID,
            (Ask::Angle, _) => "hatch - angle of the lines, in degrees counterclockwise from level, such as 45:",
            (Ask::Spacing, _) => "hatch - how far apart the lines are, a number more than 0 such as 3:",
        }
    }

    pub(super) fn hatch_complaint(ask: Ask) -> &'static str {
        match ask {
            Ask::Point => "is not a point. Click inside the area, or type a point in it such as 10,20; or solid, lines, angle, spacing, undo.",
            Ask::Angle => "is not an angle. Type a number of degrees such as 45 or 135.",
            Ask::Spacing => "is not a spacing. Type a number more than 0, such as 3 or 0.5.",
        }
    }

    /// How the next hatch will be filled, as `hatch` says it.
    fn hatch_set(&mut self) {
        // In the middle of a typed line the next word says more.
        if !self.more_words {
            self.info(format!("Hatching with {}.", self.hatch_fill.said()));
        }
    }

    /// The angle and the spacing of the lines, which a solid fill keeps
    /// for when lines are asked for again.
    fn hatch_ruling(&self) -> (f64, f64) {
        match self.hatch_fill {
            Fill::Lines { angle, spacing } => (angle, spacing),
            Fill::Solid => self.hatch_lines,
        }
    }

    /// A word typed while `hatch` asks. `None` if it is not one of its
    /// own: it may be a point.
    pub(super) fn hatch_word(&mut self, ask: Ask, word: &str, drawing: &mut Drawing) -> Option<bool> {
        let Active::Hatch { made, .. } = self.active else { return None };
        let lower = word.to_ascii_lowercase();
        let asks = |ask: Ask| Active::Hatch { ask, made };
        match (ask, lower.as_str()) {
            (Ask::Point, "s" | "solid") => {
                self.hatch_lines = self.hatch_ruling();
                self.hatch_fill = Fill::Solid;
                self.hatch_set();
                Some(true)
            }
            (Ask::Point, "l" | "lines") => {
                let (angle, spacing) = self.hatch_ruling();
                self.hatch_fill = Fill::Lines { angle, spacing };
                self.hatch_set();
                Some(true)
            }
            (Ask::Point, "a" | "angle") => {
                self.active = asks(Ask::Angle);
                Some(true)
            }
            (Ask::Point, "sp" | "spacing") => {
                self.active = asks(Ask::Spacing);
                Some(true)
            }
            (Ask::Point, "u" | "undo") => Some(self.hatch_undo(drawing)),
            (Ask::Point, _) => None,
            (Ask::Angle, _) => {
                let Some(degrees) = number(word) else {
                    return Some(self.refuse(format!("\"{word}\" {}", Commands::hatch_complaint(ask))));
                };
                // Lines at 180 degrees run the way lines at 0 do.
                let angle = degrees.rem_euclid(180.0);
                let angle = if angle >= 180.0 { 0.0 } else { angle };
                self.hatch_fill = Fill::Lines { angle, spacing: self.hatch_ruling().1 };
                self.active = asks(Ask::Point);
                self.hatch_set();
                Some(true)
            }
            (Ask::Spacing, _) => {
                let Some(spacing) = number(word) else {
                    return Some(self.refuse(format!("\"{word}\" {}", Commands::hatch_complaint(ask))));
                };
                if !(spacing > 0.0) {
                    return Some(self.refuse(format!(
                        "Lines {} apart would lie on top of each other: the spacing has to be more than 0. Type one such as 3, or solid at the next prompt to fill the area in.",
                        fmt_num(spacing, 9)
                    )));
                }
                self.hatch_fill = Fill::Lines { angle: self.hatch_ruling().0, spacing };
                self.active = asks(Ask::Point);
                self.hatch_set();
                Some(true)
            }
        }
    }

    /// The map of what can bound a hatch now: the one kept, if the drawing
    /// still has in it what that was made of.
    fn hatch_map(&self, drawing: &Drawing) -> Rc<Map> {
        let outlines = drawing.outlines();
        let mut kept = self.hatch_mapped.borrow_mut();
        if let Some(mapped) = kept.as_ref() {
            let same = mapped.of.len() == outlines.len() && mapped.of.iter().zip(&outlines).all(|(was, now)| was.0 == now.0 && was.1 == *now.1);
            if same {
                return Rc::clone(&mapped.map);
            }
        }
        let map = Rc::new(Map::of(&outlines));
        *kept = Some(Mapped { of: outlines.iter().map(|&(place, entity)| (place, entity.clone())).collect(), map: Rc::clone(&map) });
        map
    }

    /// What a click at `mouse` would hatch: the hatch itself, to be shown
    /// by its outline. Nothing where the mouse is in no closed area.
    pub(super) fn hatch_shown(&self, mouse: Point, drawing: &Drawing) -> Option<Entity> {
        let Active::Hatch { ask: Ask::Point, .. } = self.active else { return None };
        let map = self.hatch_map(drawing);
        let area = map.area_at(mouse).ok()?;
        Some(Entity::Hatch { loops: hatch::outline(area), fill: self.hatch_fill, origin: Point::ORIGIN })
    }

    /// The gaps the last point given to `hatch` was refused for, each from
    /// one side of it to the other, for as long as the command goes on
    /// asking.
    pub fn hatch_gaps(&self) -> &[(Point, Point)] {
        match self.active {
            Active::Hatch { .. } => &self.hatch_gaps,
            _ => &[],
        }
    }

    /// One gap as it is said: what is on either side of it, and how wide.
    fn gap_said(gap: &Gap, drawing: &Drawing) -> String {
        let object = |place: usize| drawing.entities.get(place).map_or(String::new(), |entity| format!("object {} ({})", place + 1, kind(entity)));
        let onto = if gap.onto_end {
            format!("the end of {} at {}", object(gap.onto.object), fmt_point_exact(gap.to))
        } else {
            format!("{} at {}", object(gap.onto.object), fmt_point_exact(gap.to))
        };
        format!("{} wide, from the end of {} at {} to {onto}", fmt_num(gap.width(), 9), object(gap.end_of.object), fmt_point_exact(gap.from))
    }

    /// A point given to `hatch`: the area it is in is hatched, or the
    /// point is refused with the reason and the command goes on asking.
    pub(super) fn hatch_point(&mut self, p: Point, drawing: &mut Drawing) -> bool {
        let Active::Hatch { made, .. } = self.active else { return false };
        self.hatch_gaps.clear();
        let at = fmt_point_exact(p);
        let map = self.hatch_map(drawing);
        let area = match map.area_at(p) {
            Ok(area) => area,
            Err(Miss::On(source)) => {
                let on = drawing.entities.get(source.object).map_or("an object".to_string(), |entity| format!("object {} ({})", source.object + 1, kind(entity)));
                return self.refuse(format!("{at} is on {on}, not inside an area. Give a point inside the area to hatch."));
            }
            Err(Miss::Open) => {
                let outlines = drawing.outlines();
                let gaps = map.gaps(&outlines, p);
                let said = match &gaps[..] {
                    [] if outlines.is_empty() => format!("Nothing is drawn that could shut an area in round {at}. Draw its outline first."),
                    [] => format!("Nothing shuts an area in round {at}: no outline goes round it, and no gaps closed would make one. Nothing was hatched."),
                    [gap] => format!(
                        "The area round {at} is not closed. There is a gap {}. It is ringed in the drawing; close it and hatch again. Nothing was hatched.",
                        Commands::gap_said(gap, drawing)
                    ),
                    [..] => {
                        let listed: Vec<String> = gaps.iter().take(4).enumerate().map(|(nth, gap)| format!("{}: {}", nth + 1, Commands::gap_said(gap, drawing))).collect();
                        let more = if gaps.len() > 4 { format!(" and {} more", gaps.len() - 4) } else { String::new() };
                        format!(
                            "The area round {at} is not closed. There are {} gaps. {}{more}. They are ringed in the drawing; close them and hatch again. Nothing was hatched.",
                            gaps.len(),
                            listed.join("; ")
                        )
                    }
                };
                self.hatch_gaps = gaps.iter().map(|gap| (gap.from, gap.to)).collect();
                return self.refuse(said);
            }
        };
        let (fill, origin) = (self.hatch_fill, Point::ORIGIN);
        let loops = hatch::outline(area);
        let already = drawing.entities.iter().position(|entity| matches!(entity, Entity::Hatch { loops: there, fill: with, .. } if *there == loops && *with == fill));
        if let Some(place) = already {
            return self.refuse(format!("The area round {at} is hatched already, with {}: object {}. Nothing was hatched.", fill.said(), place + 1));
        }
        if let Fill::Lines { angle, spacing } = fill {
            let lines = hatch::lines_across(&loops, origin, angle, spacing);
            if lines > hatch::MOST_LINES {
                return self.refuse(format!(
                    "Lines {} apart would be {} lines across the area round {at}, and a hatch is ruled with {} at most. Give a wider spacing. Nothing was hatched.",
                    fmt_num(spacing, 9),
                    fmt_num(lines, 0),
                    fmt_num(hatch::MOST_LINES, 0)
                ));
            }
        }
        let (outside, holes) = area.objects();
        let clear = match holes.len() {
            0 => String::new(),
            _ => format!(", clear of {}", objects_named(drawing, &holes)),
        };
        let said = format!("Hatch, {}: area {} inside {}{clear}", fill.said(), fmt_num(area.size(), 9), objects_named(drawing, &outside));
        let place = drawing.add_hatch(area, fill, origin, p);
        self.info(format!("{said}: object {}.", place + 1));
        self.active = Active::Hatch { ask: Ask::Point, made: made + 1 };
        self.last_point = p;
        true
    }

    fn hatch_undo(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Hatch { made, .. } = &mut self.active else { return false };
        if *made == 0 {
            return self.refuse("Nothing to undo: nothing has been hatched since the command began.");
        }
        // Nothing else adds to the drawing while this command runs, so the
        // hatch made last is still the last object.
        *made -= 1;
        let place = drawing.entities.len();
        drawing.pop();
        self.hatch_gaps.clear();
        self.tidy(drawing);
        self.info(format!("Object {place} is gone again."));
        true
    }

    /// Enter: out of a question about the lines back to asking for a
    /// point, and from there out of the command.
    pub(super) fn hatch_enter(&mut self, ask: Ask) {
        let Active::Hatch { made, .. } = self.active else { return };
        self.hatch_gaps.clear();
        self.active = match ask {
            Ask::Point => Active::Idle,
            Ask::Angle | Ask::Spacing => Active::Hatch { ask: Ask::Point, made },
        };
    }

    /// Says what became of the hatches that could not simply follow their
    /// boundaries when the drawing was last brought up to date.
    pub(super) fn hatches_say(&mut self, drawing: &mut Drawing) {
        for note in drawing.hatch_notes() {
            match note {
                HatchNote::Stays { hatch } => {
                    let places = drawing.boundary_of(hatch).unwrap_or_default();
                    let (tied, they, them) = (objects_named(drawing, &places), if places.len() == 1 { "that shuts" } else { "they shut" }, if places.len() == 1 { "it" } else { "them" });
                    let lines = match drawing.entities.get(hatch) {
                        Some(Entity::Hatch { fill: fill @ Fill::Lines { .. }, .. }) => format!(" Only its lines went along: {}.", fill.said()),
                        _ => String::new(),
                    };
                    self.info(format!("Hatch {} is tied to {tied} and stays in the area {they} in; change {them} and it follows.{lines}", hatch + 1));
                }
                HatchNote::Loose { hatch, gone } => {
                    let why = match gone {
                        1 => "an object of its boundary is gone, and what is left does not shut its area in".to_string(),
                        n => format!("{n} objects of its boundary are gone, and what is left does not shut its area in"),
                    };
                    self.info(format!("Hatch {} is no longer tied to a boundary: {why}. It stays as it is drawn and follows nothing from now on.", hatch + 1));
                }
                HatchNote::Open { hatch } => {
                    let places = drawing.boundary_of(hatch).unwrap_or_default();
                    let (tied, they) = (objects_named(drawing, &places), if places.len() == 1 { "it does" } else { "they do" });
                    self.info(format!(
                        "Hatch {} cannot follow: {tied} no longer shut{} its area in. It stays as it is drawn, tied to them still, and follows again once {they}.",
                        hatch + 1,
                        if places.len() == 1 { "s" } else { "" }
                    ));
                }
                HatchNote::Closed { hatch } => {
                    let places = drawing.boundary_of(hatch).unwrap_or_default();
                    self.info(format!("Hatch {} follows again: {} shut{} its area in once more.", hatch + 1, objects_named(drawing, &places), if places.len() == 1 { "s" } else { "" }));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::LogKind;
    use crate::view::View;

    const PI: f64 = std::f64::consts::PI;

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * (1.0 + b.abs())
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

        /// The plate, hatched with lines at 45 degrees 5 apart: object 3.
        fn hatched() -> Bench {
            let mut b = Bench::plate();
            b.run(&["hatch spacing 5 10,10", ""]);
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

        fn fill(&self, place: usize) -> Fill {
            match &self.d.entities[place] {
                Entity::Hatch { fill, .. } => *fill,
                other => panic!("{other:?}"),
            }
        }

        fn size(&self, place: usize) -> f64 {
            self.d.entities[place].area().unwrap()
        }
    }

    #[test]
    fn a_point_in_a_closed_area_hatches_it_and_leaves_the_hole_clear() {
        let mut b = Bench::plate();
        b.run(&["hatch"]);
        assert_eq!(b.c.prompt(), HATCH_LINES);
        b.run(&["10,10"]);
        assert_eq!(b.last(), "Hatch, lines at 45\u{b0}, 3 apart: area 2321.46018366 inside object 1 (polyline), clear of object 2 (circle): object 3.");
        assert_eq!(b.fill(2), Fill::Lines { angle: 45.0, spacing: 3.0 });
        assert!(near(b.size(2), 2400.0 - PI * 25.0));
        assert_eq!(b.d.boundary_of(2), Some(vec![0, 1]));
        // it goes on asking: inside the hole is an area of its own
        assert_eq!(b.c.prompt(), HATCH_LINES);
        b.run(&["solid"]);
        assert_eq!((b.last(), b.c.prompt()), ("Hatching with solid.", HATCH_SOLID));
        b.run(&["40,20"]);
        assert_eq!(b.last(), "Hatch, solid: area 78.53981634 inside object 2 (circle): object 4.");
        assert!(near(b.size(3), PI * 25.0));
        b.run(&[""]);
        assert!(b.c.idle() && b.errors().is_empty());
        assert_eq!(b.d.entities.len(), 4);
        // on the layer that is current, like anything drawn
        b.run(&["layer new HATCH", "layer set HATCH", "h a 90 59,39", ""]);
        assert_eq!((b.d.entities.len(), b.d.layer_of(4), b.d.layer_of(3)), (5, 1, 0));
    }

    #[test]
    fn the_angle_and_the_spacing_are_set_before_the_point_and_stay_set() {
        let mut b = Bench::plate();
        b.run(&["hatch angle 135 spacing 2 10,10"]);
        assert_eq!(b.fill(2), Fill::Lines { angle: 135.0, spacing: 2.0 });
        // in the middle of a line nothing is said of each setting; alone, how it stands now
        assert_eq!(b.infos().len(), 1);
        b.run(&["angle"]);
        assert_eq!(b.c.prompt(), "hatch - angle of the lines, in degrees counterclockwise from level, such as 45:");
        b.run(&["-30"]);
        assert_eq!((b.last(), b.c.prompt()), ("Hatching with lines at 150\u{b0}, 2 apart.", HATCH_LINES));
        b.run(&["sp", "0.5"]);
        assert_eq!(b.last(), "Hatching with lines at 150\u{b0}, 0.5 apart.");
        // solid, and lines again: the angle and the spacing are remembered
        b.run(&["solid", "lines"]);
        assert_eq!(b.last(), "Hatching with lines at 150\u{b0}, 0.5 apart.");
        // 180 is level, as 0 is
        b.run(&["a 180"]);
        assert_eq!(b.last(), "Hatching with lines at 0\u{b0}, 0.5 apart.");
        // Enter at a question about the lines goes back to the point, and then out
        b.run(&["angle", ""]);
        assert_eq!(b.c.prompt(), HATCH_LINES);
        b.run(&[""]);
        assert!(b.c.idle());
        // the next run of the command starts with what was set
        b.run(&["hatch 40,20", ""]);
        assert_eq!(b.fill(3), Fill::Lines { angle: 0.0, spacing: 0.5 });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_click_hatches_the_area_under_the_mouse_and_shows_it_first() {
        let mut b = Bench::plate();
        b.run(&["hatch"]);
        // what a click would hatch: its outline, the hole with it
        let shown = b.c.carried(p(10.0, 10.0), &b.d);
        assert!(matches!(&shown[..], [Entity::Hatch { loops, .. }] if loops.len() == 2), "{shown:?}");
        // outside the plate and on its edge a click would hatch nothing
        assert!(b.c.carried(p(70.0, 10.0), &b.d).is_empty() && b.c.carried(p(60.0, 10.0), &b.d).is_empty());
        b.click(10.0, 10.0);
        assert_eq!(b.d.entities.len(), 3);
        assert_eq!(b.d.entities[2], Entity::Hatch { loops: match &shown[0] { Entity::Hatch { loops, .. } => loops.clone(), _ => panic!() }, fill: Fill::Lines { angle: 45.0, spacing: 3.0 }, origin: p(0.0, 0.0) });
        // a click is taken as it is: no snap, though the centre of the hole is within reach
        b.click(40.5, 20.5);
        assert!(near(b.size(3), PI * 25.0));
        assert!(b.said(LogKind::Echo).last().unwrap().ends_with("40.5,20.5"));
        // while it asks for a number a click is nothing
        b.run(&["angle"]);
        b.click(59.0, 39.0);
        assert_eq!(b.d.entities.len(), 4);
        // out of the command nothing is shown
        b.run(&["", ""]);
        assert!(b.c.idle() && b.c.carried(p(10.0, 10.0), &b.d).is_empty());
    }

    #[test]
    fn undo_takes_the_last_hatch_of_this_run_back() {
        let mut b = Bench::plate();
        b.run(&["hatch 10,10 40,20"]);
        assert_eq!(b.d.entities.len(), 4);
        b.run(&["undo"]);
        assert_eq!((b.d.entities.len(), b.last()), (3, "Object 4 is gone again."));
        b.run(&["u", "u"]);
        assert_eq!((b.d.entities.len(), b.errors()), (2, vec!["Nothing to undo: nothing has been hatched since the command began."]));
        assert_eq!(b.c.prompt(), HATCH_LINES);
        // what an earlier run made is not this run's to take back
        b.run(&["10,10", "", "hatch undo"]);
        assert_eq!((b.d.entities.len(), b.errors().len()), (3, 2));
    }

    #[test]
    fn an_area_that_is_not_closed_is_refused_and_its_gap_is_given() {
        let mut b = Bench::new();
        // round a rectangle, the last line stopping 1.5 short of where the first began
        b.run(&["line 0,0 60,0 60,40 0,40 0,1.5", "", "circle 20,20 6"]);
        let before = b.d.entities.clone();
        b.run(&["hatch 40,20"]);
        assert_eq!(
            b.errors(),
            ["The area round 40,20 is not closed. There is a gap 1.5 wide, from the end of object 1 (line) at 0,0 to the end of object 4 (line) at 0,1.5. \
              It is ringed in the drawing; close it and hatch again. Nothing was hatched."]
        );
        assert_eq!(b.c.hatch_gaps(), [(p(0.0, 0.0), p(0.0, 1.5))]);
        assert_eq!((b.d.entities.clone(), b.c.prompt()), (before.clone(), HATCH_LINES));
        // the circle in it is closed, and hatching it takes the ring away
        b.run(&["20,20"]);
        assert_eq!((b.d.entities.len(), b.c.hatch_gaps().len()), (6, 0));
        // the ring is gone with the command, too
        b.run(&["40,20"]);
        assert_eq!(b.c.hatch_gaps().len(), 1);
        b.c.cancel();
        assert!(b.c.hatch_gaps().is_empty());
        // the gap closed, the same point is in an area
        b.run(&["line 0,1.5 0,0", "", "hatch 40,20", ""]);
        assert_eq!(b.errors().len(), 2);
        assert!(near(b.size(7), 2400.0 - PI * 36.0));
    }

    #[test]
    fn two_gaps_and_a_line_that_stops_short_of_another_are_each_said() {
        let mut b = Bench::new();
        // the bottom stops 2 short of the right side, which runs on past it; the top left corner is open by 1
        b.run(&["line 0,0 58,0", "", "line 60,-10 60,40 1,40", "", "line 0,40 0,0", "", "hatch 30,20"]);
        assert_eq!(
            b.errors(),
            ["The area round 30,20 is not closed. There are 2 gaps. 1: 1 wide, from the end of object 3 (line) at 1,40 to the end of object 4 (line) at 0,40; \
              2: 2 wide, from the end of object 1 (line) at 58,0 to object 2 (line) at 60,0. They are ringed in the drawing; close them and hatch again. Nothing was hatched."]
        );
        assert_eq!(b.c.hatch_gaps(), [(p(1.0, 40.0), p(0.0, 40.0)), (p(58.0, 0.0), p(60.0, 0.0))]);
    }

    #[test]
    fn points_with_no_area_round_them_and_rulings_that_cannot_be_are_refused() {
        let mut b = Bench::new();
        b.run(&["hatch 10,10"]);
        assert_eq!(b.errors(), ["Nothing is drawn that could shut an area in round 10,10. Draw its outline first."]);
        let mut b = Bench::hatched();
        let before = b.d.entities.clone();
        b.run(&["hatch"]);
        let refused = |b: &mut Bench, line: &str, why: &str| {
            b.c.log.clear();
            b.run(&[line]);
            assert_eq!(b.errors(), [why], "{line}");
            assert_eq!(b.d.entities, before, "{line}");
        };
        refused(&mut b, "100,10", "Nothing shuts an area in round 100,10: no outline goes round it, and no gaps closed would make one. Nothing was hatched.");
        refused(&mut b, "60,10", "60,10 is on object 1 (polyline), not inside an area. Give a point inside the area to hatch.");
        refused(&mut b, "45,20", "45,20 is on object 2 (circle), not inside an area. Give a point inside the area to hatch.");
        refused(&mut b, "10,10", "The area round 10,10 is hatched already, with lines at 45\u{b0}, 5 apart: object 3. Nothing was hatched.");
        refused(&mut b, "spacing 0", "Lines 0 apart would lie on top of each other: the spacing has to be more than 0. Type one such as 3, or solid at the next prompt to fill the area in.");
        refused(&mut b, "-2", "Lines -2 apart would lie on top of each other: the spacing has to be more than 0. Type one such as 3, or solid at the next prompt to fill the area in.");
        refused(&mut b, "wide", "\"wide\" is not a spacing. Type a number more than 0, such as 3 or 0.5.");
        refused(&mut b, "0.001 10,10", "Lines 0.001 apart would be 70711 lines across the area round 10,10, and a hatch is ruled with 5000 at most. Give a wider spacing. Nothing was hatched.");
        refused(&mut b, "angle steep", "\"steep\" is not an angle. Type a number of degrees such as 45 or 135.");
        b.run(&[""]);
        refused(&mut b, "inside", "\"inside\" is not a point. Click inside the area, or type a point in it such as 10,20; or solid, lines, angle, spacing, undo.");
        // the same area with another fill is another hatch
        b.c.log.clear();
        b.run(&["solid 10,10", ""]);
        assert!(b.errors().is_empty() && b.d.entities.len() == 4);
    }

    #[test]
    fn text_dimensions_hatches_and_hidden_layers_bound_nothing() {
        let mut b = Bench::plate();
        // a note in the plate, a dimension across it, and a line across it on a layer that is off
        b.run(&["text 5,30 4 0 PLATE", "dim 0,0 60,0 30,10", "layer new AID", "layer set AID", "line 30,0 30,40", "", "layer set 0", "layer off AID"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        b.run(&["hatch 10,10", ""]);
        assert!(near(b.size(5), 2400.0 - PI * 25.0), "{}", b.size(5));
        assert_eq!(b.d.boundary_of(5), Some(vec![0, 1]));
        // seen again, the line divides the plate for the next hatch; the first is as it was
        b.run(&["layer on AID", "hatch solid 10,10", ""]);
        assert!(near(b.size(6), 1200.0), "{}", b.size(6));
        assert!(near(b.size(5), 2400.0 - PI * 25.0));
        assert_eq!(b.d.boundary_of(6), Some(vec![0, 4]));
    }

    #[test]
    fn a_hatch_follows_a_scaled_hole_and_a_stretched_outline() {
        let mut b = Bench::hatched();
        // the hole 1.6 times the size, about its own centre
        b.run(&["select 45,20", "scale 40,20 1.6", "select none"]);
        assert!(near(b.size(2), 2400.0 - PI * 64.0), "{}", b.size(2));
        // the right end of the plate pulled out by 20: the box holds its two right corners
        b.run(&["stretch 55,-5 65,45 0,0 @20,0"]);
        assert!(near(b.size(2), 3200.0 - PI * 64.0), "{}", b.size(2));
        // a box round all of it moves all of it, the hatch with its boundary
        b.run(&["stretch -5,-5 85,45 0,0 @0,100"]);
        assert!(near(b.size(2), 3200.0 - PI * 64.0));
        assert_eq!(b.d.entities[2].bounds().min, p(0.0, 100.0));
        assert_eq!(b.d.boundary_of(2), Some(vec![0, 1]));
        // nothing was said of the hatch in all that: it simply followed
        assert!(b.errors().is_empty() && !b.infos().iter().any(|line| line.contains("Hatch")), "{:?}", b.infos());
    }

    #[test]
    fn a_hatch_is_moved_turned_and_scaled_with_its_boundary() {
        let mut b = Bench::hatched();
        b.run(&["select all", "move 0,0 @100,0"]);
        let Entity::Hatch { loops, origin, .. } = &b.d.entities[2] else { panic!() };
        assert_eq!((loops[0][0].p, *origin), (p(100.0, 0.0), p(100.0, 0.0)));
        // turned a quarter round: lines at 45 degrees are at 135
        b.run(&["rotate 100,0 90"]);
        assert_eq!(b.fill(2), Fill::Lines { angle: 135.0, spacing: 5.0 });
        assert_eq!(b.d.entities[2].bounds().min, p(60.0, 0.0));
        // twice the size: the lines twice as far apart, the area four times
        b.run(&["scale 100,0 2"]);
        assert_eq!(b.fill(2), Fill::Lines { angle: 135.0, spacing: 10.0 });
        assert!(near(b.size(2), 4.0 * (2400.0 - PI * 25.0)));
        assert_eq!(b.d.boundary_of(2), Some(vec![0, 1]));
        assert!(b.errors().is_empty() && !b.infos().iter().any(|line| line.contains("Hatch")), "{:?}", b.infos());
    }

    #[test]
    fn a_hatch_moved_without_its_boundary_stays_in_it_and_says_so() {
        let mut b = Bench::hatched();
        let was = b.d.entities[2].clone();
        b.run(&["select 10,10", "move 0,0 @100,0"]);
        assert_eq!(
            b.last(),
            "Hatch 3 is tied to objects 1 (polyline) and 2 (circle) and stays in the area they shut in; change them and it follows. Only its lines went along: lines at 45\u{b0}, 5 apart."
        );
        let Entity::Hatch { loops, origin, .. } = &b.d.entities[2] else { panic!() };
        assert_eq!((b.d.entities[2].bounds(), *origin), (was.bounds(), p(100.0, 0.0)));
        assert_eq!(loops.len(), 2);
        // turned alone, its lines turn and it stays
        b.run(&["rotate 0,0 30"]);
        assert_eq!(b.fill(2), Fill::Lines { angle: 75.0, spacing: 5.0 });
        assert_eq!(b.d.entities[2].bounds(), was.bounds());
        assert!(b.last().ends_with("Only its lines went along: lines at 75\u{b0}, 5 apart."));
    }

    #[test]
    fn a_deleted_hole_is_filled_and_a_deleted_outline_leaves_the_hatch_loose() {
        let mut b = Bench::hatched();
        b.run(&["select 45,20", "delete"]);
        assert!(near(b.size(1), 2400.0));
        assert_eq!(b.d.boundary_of(1), Some(vec![0]));
        let was = b.d.entities[1].clone();
        b.run(&["select 0,20", "delete"]);
        assert_eq!(
            b.last(),
            "Hatch 1 is no longer tied to a boundary: an object of its boundary is gone, and what is left does not shut its area in. \
             It stays as it is drawn and follows nothing from now on."
        );
        assert_eq!((b.d.entities.clone(), b.d.boundary_of(0)), (vec![was], None));
        // loose, it is moved like any object, and list says what it is
        b.run(&["select all", "move 0,0 @10,10", "select none", "list last", ""]);
        assert_eq!(b.d.entities[0].bounds().min, p(10.0, 10.0));
        assert_eq!(
            b.infos().iter().rev().take(2).rev().copied().collect::<Vec<_>>(),
            [
                "object 1 of 1: hatch, lines at 45\u{b0}, 5 apart   area 2400   outline of 4 sides   drawn as 14 lines, laid out from 10,10",
                "  free: it is tied to no boundary and stays as it is drawn"
            ]
        );
    }

    #[test]
    fn a_copy_of_a_hatch_with_its_boundary_is_tied_to_the_copies() {
        let mut b = Bench::hatched();
        b.run(&["select all", "copy 0,0 @100,0", "select none"]);
        assert_eq!(b.d.entities.len(), 6);
        assert_eq!((b.d.boundary_of(2), b.d.boundary_of(5)), (Some(vec![0, 1]), Some(vec![3, 4])));
        // the copy of the hole made larger: only the copy of the hatch follows
        b.run(&["select 145,20", "scale 140,20 2", "select none"]);
        assert!(near(b.size(5), 2400.0 - PI * 100.0) && near(b.size(2), 2400.0 - PI * 25.0));
        // copied alone, a hatch is free and stays where it is put
        b.run(&["select 10,10", "copy 0,0 @0,100", "select none"]);
        assert_eq!((b.d.boundary_of(6), b.d.entities[6].bounds().min), (None, p(0.0, 100.0)));
        // round a centre: each copy turned, its lines with it, and tied to its own plate
        b.run(&["select w -1,-1 61,41", "array p 0,-100 4 360", ""]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let turned: Vec<usize> = (7..b.d.entities.len()).filter(|&i| b.d.entities[i].is_hatch()).collect();
        assert_eq!(turned.len(), 3);
        assert_eq!(turned.iter().map(|&i| b.fill(i)).collect::<Vec<_>>(), [135.0, 45.0, 135.0].map(|angle| Fill::Lines { angle, spacing: 5.0 }));
        for &i in &turned {
            assert_eq!(b.d.boundary_of(i), Some(vec![i - 2, i - 1]));
            assert!(near(b.size(i), 2400.0 - PI * 25.0));
        }
    }

    #[test]
    fn a_boundary_that_is_exploded_filleted_broken_or_joined_keeps_its_hatch() {
        let mut b = Bench::hatched();
        let whole = 2400.0 - PI * 25.0;
        // exploded: the hatch is tied to the four lines
        b.run(&["select 0,20", "explode", "select none"]);
        assert_eq!(b.d.entities.iter().filter(|e| matches!(e, Entity::Line { .. })).count(), 4);
        let hatch = b.d.entities.iter().position(Entity::is_hatch).unwrap();
        assert!(near(b.size(hatch), whole));
        assert_eq!(b.d.boundary_of(hatch).map(|tied| tied.len()), Some(5));
        // a corner rounded: the two lines are cut back, the arc is part of the boundary
        b.run(&["fillet 10 55,0 60,5", ""]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let hatch = b.d.entities.iter().position(Entity::is_hatch).unwrap();
        assert!(near(b.size(hatch), whole - (100.0 - PI * 25.0)), "{}", b.size(hatch));
        assert_eq!(b.d.boundary_of(hatch).map(|tied| tied.len()), Some(6));
        // a side broken in two at a point: both pieces bound it
        b.run(&["break 30,40 30,40", "", ""]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let hatch = b.d.entities.iter().position(Entity::is_hatch).unwrap();
        assert!(near(b.size(hatch), whole - (100.0 - PI * 25.0)));
        assert_eq!(b.d.boundary_of(hatch).map(|tied| tied.len()), Some(7));
        // joined up again into one outline: it is tied to that
        b.run(&["select all", "select r 45,20", "select r 10,10", "join", "select none"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let hatch = b.d.entities.iter().position(Entity::is_hatch).unwrap();
        assert!(near(b.size(hatch), whole - (100.0 - PI * 25.0)));
        assert_eq!(b.d.boundary_of(hatch).map(|tied| tied.len()), Some(2));
        assert!(!b.infos().iter().any(|line| line.contains("no longer tied")), "{:?}", b.infos());
    }

    #[test]
    fn a_hatch_is_not_an_outline_for_the_commands_that_cut_and_measure() {
        let mut b = Bench::hatched();
        b.run(&["line -10,10 70,10", "", "select -10,10"]);
        let before = b.d.entities.clone();
        let refused = |b: &mut Bench, lines: &[&str], why: &str| {
            b.c.log.clear();
            b.run(lines);
            assert!(b.errors().iter().any(|said| said.contains(why)), "{lines:?}: {:?}", b.errors());
            assert_eq!(b.d.entities, before, "{lines:?}");
            b.c.cancel();
        };
        // 20,20 is on the line of the hatch through 0,0, away from everything else
        let cannot = "Object 3 is a hatch and cannot be";
        refused(&mut b, &["trim 20,20"], "Object 3 (hatch) cannot be trimmed: trim cuts lines, arcs and circles.");
        refused(&mut b, &["extend 20,20"], "Object 3 (hatch) cannot be extended");
        b.run(&["select none"]);
        refused(&mut b, &["offset 2 20,20"], cannot);
        refused(&mut b, &["break 20,20"], cannot);
        refused(&mut b, &["fillet 2 20,20"], cannot);
        refused(&mut b, &["dim", "", "20,20"], "Object 3 (hatch) fills an area and has no ends to measure between.");
        refused(&mut b, &["dimradius 20,20"], "bject 3 (hatch) fills an area and has no radius of its own.");
        refused(&mut b, &["dimangular 20,20"], "bject 3 (hatch) fills an area, and an angle is measured between two lines.");
        // it gives no snap: the end of one of its lines is not an end
        b.run(&["line end 5,1 @0,-10", ""]);
        assert_eq!(b.d.entities.last(), Some(&Entity::Line { a: p(0.0, 0.0), b: p(0.0, -10.0) }));
    }

    #[test]
    fn list_says_how_a_hatch_is_filled_and_what_it_is_tied_to() {
        let mut b = Bench::hatched();
        b.run(&["list 20,20", ""]);
        assert_eq!(
            b.infos(),
            [
                "object 3 of 3: hatch, lines at 45\u{b0}, 5 apart   area 2321.46018366   outline of 6 sides, 1 hole left clear   drawn as 16 lines, laid out from 0,0",
                "  tied to objects 1 (polyline) and 2 (circle): it fills what they shut in, and follows when they change"
            ]
        );
    }

    #[test]
    fn a_hatch_whose_boundary_is_opened_waits_and_follows_again_when_it_is_closed() {
        // four lines laid like a #, and the square between them hatched: object 5
        let mut b = Bench::new();
        b.run(&["line 0,10 40,10", "", "line 0,30 40,30", "", "line 10,0 10,40", "", "line 30,0 30,40", "", "hatch 20,20", ""]);
        assert!(near(b.size(4), 400.0));
        // an end that sticks out trimmed off: the square is as it was, and nothing is said
        b.c.log.clear();
        b.run(&["select 0,10 30,0", "trim 35,10"]);
        assert!(near(b.size(4), 400.0) && !b.infos().iter().any(|line| line.contains("Hatch")), "{:?}", b.infos());
        // the top of the square trimmed away: the hatch stays as it is drawn and is tied still
        let was = b.d.entities[4].clone();
        b.run(&["20,30"]);
        assert_eq!(
            b.last(),
            "Hatch 5 cannot follow: objects 1 (line), 2 (line), 3 (line) and 4 (line) no longer shut its area in. \
             It stays as it is drawn, tied to them still, and follows again once they do."
        );
        assert_eq!(b.d.entities[4], was);
        b.run(&["", "list 20,20", ""]);
        assert_eq!(
            b.infos().last().copied(),
            Some("  tied to objects 1 (line), 2 (line), 3 (line) and 4 (line), which do not shut its area in as things stand: it stays as it is drawn until they do again")
        );
        // what is left of the top line carried on to the far side of the square: closed again
        b.run(&["select 10,0", "extend 31,30", "", "select none"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert!(b.infos().contains(&"Hatch 5 follows again: objects 1 (line), 2 (line), 3 (line) and 4 (line) shut its area in once more."), "{:?}", b.infos());
        assert!(near(b.size(4), 400.0) && !b.d.hatch_waits(4));
        // undo inside trim gives it back as well
        b.run(&["select 0,10 30,0", "trim 20,30"]);
        assert!(b.d.hatch_waits(4));
        b.run(&["undo", ""]);
        assert!(!b.d.hatch_waits(4) && near(b.size(4), 400.0));
    }
}
