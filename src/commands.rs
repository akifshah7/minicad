//! The command line: what a typed line or a click means at each moment.
//!
//! A command is a small state machine that asks for one thing at a time (a
//! point, a radius, an option, a file name). A typed line is split at spaces
//! and each word is given to whatever is asking, so `line 0,0 10,0` on one
//! line and the same three words on three lines do the same thing. Clicks
//! answer a request for a point. Scripts go through exactly this path.
//!
//! A click near an end, a middle, a centre or a crossing of what is already
//! drawn is given that exact point (an object snap, `snap.rs`). A snap word
//! such as `end` before a point asks for one kind of snap for that point.
//! Failing a snap, a click is put on the grid, level or upright from the
//! last point, or on a polar guide, as far as those aids are on (`track.rs`).
//! A typed point is never moved by any of this, and a snap word before a
//! typed point finds the nearest of its kind without regard to the view, so
//! what is typed draws the same thing at any zoom.
//!
//! Nothing is added to the drawing until it is a real shape: an answer that
//! would make a circle with no radius, an arc through points in a line or a
//! rectangle with no area is refused with a message and asked for again.
//!
//! The selection is kept here too: the objects a click, a selection box or
//! `select` has chosen. `move`, `copy` and `delete` act on it, and ask for
//! it first if there is none. It stays until Escape at the empty prompt,
//! `select none`, or the objects are deleted.

use crate::coords::{number, parse_point};
use crate::drawing::{Drawing, Entity, Vertex};
use crate::geom::{
    Bounds, Point, arc_by_radius, arc_through, circle_through, fmt_exact, fmt_num, fmt_point, fmt_point_exact, fmt_sig,
    heading_at_end,
    tangent_bulge, through_bulge,
};
use crate::listing::describe;
use crate::select;
use crate::snap::{self, Mode, Modes, Snap};
use crate::track::{self, Aim, By, Step};
use crate::view::View;

/// Something a command asks the program around it to do.
#[derive(Debug, PartialEq)]
pub enum Effect {
    Quit,
    /// Save a picture of the window to this path.
    Snapshot(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LogKind {
    /// What was typed or clicked, after the prompt it answered.
    Echo,
    Info,
    Error,
}

#[derive(Debug)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cmd {
    Line,
    Polyline,
    Rectangle,
    Circle,
    Arc,
    List,
    Select,
    Move,
    Copy,
    Delete,
    Osnap,
    Snap,
    Ortho,
    Polar,
    Zoom,
    Pan,
    Snapshot,
    Help,
    Quit,
}

const COMMANDS: &[(&str, Cmd)] = &[
    ("line", Cmd::Line),
    ("l", Cmd::Line),
    ("polyline", Cmd::Polyline),
    ("pline", Cmd::Polyline),
    ("pl", Cmd::Polyline),
    ("rectangle", Cmd::Rectangle),
    ("rect", Cmd::Rectangle),
    ("rec", Cmd::Rectangle),
    ("circle", Cmd::Circle),
    ("c", Cmd::Circle),
    ("arc", Cmd::Arc),
    ("a", Cmd::Arc),
    ("list", Cmd::List),
    ("li", Cmd::List),
    ("select", Cmd::Select),
    ("sel", Cmd::Select),
    ("move", Cmd::Move),
    ("m", Cmd::Move),
    ("copy", Cmd::Copy),
    ("co", Cmd::Copy),
    ("cp", Cmd::Copy),
    ("delete", Cmd::Delete),
    ("del", Cmd::Delete),
    ("erase", Cmd::Delete),
    ("osnap", Cmd::Osnap),
    ("os", Cmd::Osnap),
    ("snap", Cmd::Snap),
    ("ortho", Cmd::Ortho),
    ("polar", Cmd::Polar),
    ("zoom", Cmd::Zoom),
    ("z", Cmd::Zoom),
    ("pan", Cmd::Pan),
    ("p", Cmd::Pan),
    ("snapshot", Cmd::Snapshot),
    ("shot", Cmd::Snapshot),
    ("help", Cmd::Help),
    ("?", Cmd::Help),
    ("quit", Cmd::Quit),
    ("exit", Cmd::Quit),
    ("q", Cmd::Quit),
];

fn lookup(word: &str) -> Option<Cmd> {
    let word = word.to_ascii_lowercase();
    COMMANDS.iter().find(|(name, _)| *name == word).map(|&(_, cmd)| cmd)
}

/// What an editing command does with the selection once there is one.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Edit {
    Move,
    Copy,
    Delete,
}

enum Active {
    Idle,
    /// Points given so far in this run of the command. Each point after the
    /// first has added one line to the drawing.
    Line { pts: Vec<Point> },
    /// Vertices given so far and how the next side is to be drawn. From the
    /// second vertex on, the polyline through them is the last entity of the
    /// drawing (`drawn`).
    Polyline { verts: Vec<Vertex>, drawn: bool, side: Side },
    Rectangle { first: Option<Point> },
    /// Centre, then a radius, or a diameter after `d`.
    Circle { center: Option<Point>, diameter: bool },
    /// Circle on a diameter between two points.
    Circle2 { first: Option<Point> },
    /// Circle through three points; holds those given so far.
    Circle3 { pts: Vec<Point> },
    /// Arc from a start point through a second point to an end point.
    Arc3 { pts: Vec<Point> },
    /// Arc about a centre, counterclockwise from a start point to the
    /// direction of an end point.
    ArcCenter { center: Option<Point>, start: Option<Point> },
    /// Arc from a start point to an end point with a given radius.
    ArcRadius { start: Point, end: Option<Point> },
    /// Describes each object picked; holds the place in the drawing of the
    /// one described last.
    List { shown: Option<usize> },
    /// Choosing objects: for their own sake, or for the edit in `then`,
    /// which was typed with nothing selected and goes on at Enter. With
    /// `remove`, what is picked is taken out of the selection.
    Select { then: Option<Edit>, remove: bool },
    /// The two corners of a selection box, typed or clicked after `w` or
    /// `c` in `Select`, which it goes back to.
    SelectBox { then: Option<Edit>, remove: bool, crossing: bool, first: Option<Point> },
    /// Move or copy of the selection: a base point, then the point that
    /// base point is to go to.
    Shift { copy: bool, base: Option<Point> },
    /// Chooses the object snaps that are always on. The first kind named
    /// starts the choice afresh; `named` says that has happened.
    Osnap { named: bool },
    /// Grid snap: on, off, the grid as shown, or a spacing.
    GridSnap,
    Ortho,
    /// Polar tracking: on, off, or the angle between guides.
    Polar,
    Zoom,
    ZoomWindow { first: Option<Point> },
    Pan,
    Snapshot,
}

/// How the next side of a polyline is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Line,
    /// An arc that leaves in the direction the last side arrived in.
    Tangent,
    /// An arc through a point on it, which is asked for first.
    ArcOn,
    /// An arc through this point; its end is asked for.
    ArcThrough(Point),
}

/// A snap typed before a point: it holds for that one point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Once {
    /// Only this kind, whether or not it is among those always on.
    Only(Mode),
    /// No snap: the point as clicked.
    Off,
}

pub struct Commands {
    active: Active,
    /// The point that `@` entries are measured from: the last point given to
    /// a drawing command.
    last_point: Point,
    /// Started again by Enter on an empty command line.
    repeat: Option<Cmd>,
    /// How near the mouse has to be to an object to pick it, in pixels.
    pub pick_px: f64,
    /// How near the mouse has to be to a snap point, or to the object a
    /// snap is worked out from, in pixels.
    pub snap_px: f64,
    /// The object snaps that act on every click, and whether they are on.
    pub osnap: Modes,
    pub osnap_on: bool,
    /// The snap typed for the next point only.
    once: Option<Once>,
    /// The objects selected, by their places in the drawing, in ascending
    /// order. Move, copy and delete act on these.
    selection: Vec<usize>,
    /// Grid snap: a click goes to the nearest point of a grid. With no
    /// spacing set, that grid is the one shown.
    pub grid_snap: bool,
    pub grid_step: Option<Step>,
    /// Ortho: from the last point a click goes level or upright.
    pub ortho: bool,
    /// Polar tracking: near a guide from the last point, a click goes onto
    /// it. Guides leave at 0 degrees and every `polar_step` after.
    pub polar: bool,
    pub polar_step: Step,
    /// Where the mouse is, if it is over the drawing: the direction a
    /// typed length goes in. Kept up to date by whoever owns the mouse.
    pub pointer: Option<Point>,
    /// The command a setting (osnap, snap, ortho, polar) was typed in the
    /// middle of; it carries on when the setting is done. Only ever set
    /// while a setting is asking.
    resume: Option<Active>,
    /// More words of the typed line follow the one being handled. A
    /// setting says how it stands only when it is left asking.
    more_words: bool,
    pub log: Vec<LogLine>,
    effects: Vec<Effect>,
}

/// Splits a typed line into words, first closing up spaces inside a point so
/// that `10, 20` and `@ 50 < 30` are one word each.
fn words(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in line.split_whitespace() {
        let joins = |c: char| c == ',' || c == '<';
        match out.last_mut() {
            Some(prev)
                if prev.ends_with(joins) || prev.ends_with('@') || word.starts_with(joins) =>
            {
                prev.push_str(word)
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

/// The four sides of the rectangle with opposite corners `a` and `b`, going
/// round from `a`.
fn rectangle(a: Point, b: Point) -> Entity {
    Entity::straight(vec![a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)], true)
}

/// The arc about `center` that starts at `start` and runs counterclockwise
/// to the direction of `toward`, or why there is no such arc.
fn arc_about(center: Point, start: Point, toward: Point) -> Result<Entity, &'static str> {
    if toward == center {
        return Err("That point is the center, so it gives no direction for the end of the arc.");
    }
    let (from, to) = (center.angle_to(start), center.angle_to(toward));
    if from == to {
        return Err("The end is in the same direction as the start. For a full circle use circle.");
    }
    Ok(Entity::Arc { center, radius: center.dist(start), start: from, end: to })
}

/// The bulge of the side from the last vertex of `verts` to `to`, drawn the
/// way `side` says, or why there is no such side.
fn next_bulge(verts: &[Vertex], side: Side, to: Point) -> Result<f64, &'static str> {
    let Some(last) = verts.last() else { return Err("Give the first point first.") };
    if to == last.p {
        return Err("That is the point this side starts from; nothing drawn.");
    }
    match (side, verts) {
        (Side::Line, _) => Ok(0.0),
        (Side::Tangent, [.., before, _]) => {
            let heading = heading_at_end(before.p, last.p, before.bulge);
            tangent_bulge(heading, last.p, to)
                .ok_or("That point is straight back along the last side; no arc from here reaches it.")
        }
        (Side::ArcThrough(on), _) => {
            through_bulge(last.p, on, to).ok_or("Those three points are in a line; no arc goes through them.")
        }
        (Side::Tangent | Side::ArcOn, _) => Err("Give a point on the arc first, or type l for a straight side."),
    }
}

/// One side of a polyline as a line or an arc.
fn side_shape(from: Point, to: Point, bulge: f64) -> Vec<Entity> {
    let side = Entity::Polyline { verts: vec![Vertex { p: from, bulge }, Vertex { p: to, bulge: 0.0 }], closed: false };
    side.sides()
}

/// The arc from `start` to `end` with the given radius, or why not.
fn arc_of_radius(start: Point, end: Point, radius: f64) -> Result<Entity, String> {
    arc_by_radius(start, end, radius)
        .map(|(center, radius, start, end)| Entity::Arc { center, radius, start, end })
        .ok_or_else(|| {
            let apart = start.dist(end);
            format!(
                "A radius of {} cannot reach between points {} apart; it needs at least {}.",
                fmt_num(radius.abs(), 6),
                fmt_num(apart, 6),
                fmt_num(apart / 2.0, 6)
            )
        })
}

const NO_OUTLINE: &str = "Close needs at least two sides that enclose something.";
const GIVEN_ALREADY: &str = "That point has been given already; pick a different one.";
const NOT_A_POINT: &str = "is not a point. Type 10,20 or @5,0 or @50<30, or click.";
const IN_A_LINE: &str = "Those three points are in a line";

/// `1 object`, `5 objects`.
fn objects(n: usize) -> String {
    if n == 1 { "1 object".to_string() } else { format!("{n} objects") }
}

impl Commands {
    pub fn new() -> Commands {
        Commands {
            active: Active::Idle,
            last_point: Point::ORIGIN,
            repeat: None,
            pick_px: 8.0,
            snap_px: 10.0,
            osnap: Modes::usual(),
            osnap_on: true,
            once: None,
            selection: Vec::new(),
            grid_snap: false,
            grid_step: None,
            ortho: false,
            polar: false,
            polar_step: Step::whole(15),
            pointer: None,
            resume: None,
            more_words: false,
            log: Vec::new(),
            effects: Vec::new(),
        }
    }

    pub fn prompt(&self) -> &'static str {
        match &self.active {
            Active::Idle => "Command:",
            Active::Line { pts } => match pts.len() {
                0 => "line - first point:",
                1 => "line - next point:",
                2 => "line - next point (or undo):",
                _ => "line - next point (or close, undo):",
            },
            Active::Polyline { verts, side, .. } => match (verts.len(), side) {
                (0, _) => "polyline - first point:",
                (_, Side::ArcOn) => "polyline arc - a point on the arc (or l for line, undo):",
                (_, Side::ArcThrough(_)) => "polyline arc - end point (or close, undo):",
                (_, Side::Tangent) => "polyline arc - end point (or s for second point, l for line, close, undo):",
                (1, Side::Line) => "polyline - next point (or a for arc, undo):",
                (_, Side::Line) => "polyline - next point (or a for arc, close, undo):",
            },
            Active::Rectangle { first: None } => "rectangle - first corner:",
            Active::Rectangle { first: Some(_) } => "rectangle - other corner:",
            Active::Circle { center: None, .. } => "circle - center point (or 2p, 3p for points on it):",
            Active::Circle { diameter: false, .. } => "circle - radius (or d for diameter):",
            Active::Circle { diameter: true, .. } => "circle - diameter:",
            Active::Circle2 { first: None } => "circle 2p - first end of the diameter:",
            Active::Circle2 { first: Some(_) } => "circle 2p - other end of the diameter:",
            Active::Circle3 { pts } => match pts.len() {
                0 => "circle 3p - first point:",
                1 => "circle 3p - second point:",
                _ => "circle 3p - third point:",
            },
            Active::Arc3 { pts } => match pts.len() {
                0 => "arc - start point (or c for center):",
                1 => "arc - second point (or e for end, then a radius):",
                _ => "arc - end point:",
            },
            Active::ArcRadius { end: None, .. } => "arc - end point:",
            Active::ArcRadius { end: Some(_), .. } => "arc - radius (negative for the long way round):",
            Active::ArcCenter { center: None, .. } => "arc - center point:",
            Active::ArcCenter { start: None, .. } => "arc - start point:",
            Active::ArcCenter { .. } => "arc - end point (counterclockwise from the start):",
            Active::List { .. } => "list - click an object (or type last, or a point on one):",
            Active::Select { then, remove } => match (then, remove) {
                (None, false) => "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends):",
                (None, true) => "select, removing - click, drag, or type w, c, all, last, a to add (Enter ends):",
                (Some(Edit::Move), false) => "move - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Move), true) => "move - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Copy), false) => "copy - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Copy), true) => "copy - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Delete), false) => "delete - select objects: click, drag, or type w, c, all, last, r (Enter deletes):",
                (Some(Edit::Delete), true) => "delete - remove objects: click, drag, or type w, c, all, last, a (Enter deletes):",
            },
            Active::SelectBox { crossing: false, first: None, .. } => "select window - first corner:",
            Active::SelectBox { crossing: false, first: Some(_), .. } => "select window - other corner:",
            Active::SelectBox { crossing: true, first: None, .. } => "select crossing - first corner:",
            Active::SelectBox { crossing: true, first: Some(_), .. } => "select crossing - other corner:",
            Active::Shift { copy: false, base: None } => "move - base point:",
            Active::Shift { copy: false, base: Some(_) } => "move - second point:",
            Active::Shift { copy: true, base: None } => "copy - base point:",
            Active::Shift { copy: true, base: Some(_) } => "copy - second point:",
            Active::Osnap { .. } => "osnap - snaps to keep on (end mid cen int per tan nea), or all, none, on, off:",
            Active::GridSnap => "snap - on, off, grid for the grid as shown, or a spacing such as 5:",
            Active::Ortho => "ortho - on or off:",
            Active::Polar => "polar - on, off, or the angle between guides such as 15:",
            Active::Zoom => "zoom - extents, window, in, out or a factor:",
            Active::ZoomWindow { first: None } => "zoom window - first corner:",
            Active::ZoomWindow { first: Some(_) } => "zoom window - other corner:",
            Active::Pan => "pan - move the drawing by dx,dy:",
            Active::Snapshot => "snapshot - png file name:",
        }
    }

    /// The last point given to the running command: where the rubber band
    /// starts and what the readout measures length and angle from.
    pub fn anchor(&self) -> Option<Point> {
        match &self.active {
            Active::Line { pts } | Active::Circle3 { pts } | Active::Arc3 { pts } => pts.last().copied(),
            Active::Polyline { side: Side::ArcThrough(on), .. } => Some(*on),
            Active::Polyline { verts, .. } => verts.last().map(|v| v.p),
            Active::ArcRadius { start, end } => end.or(Some(*start)),
            Active::Rectangle { first }
            | Active::Circle2 { first }
            | Active::ZoomWindow { first }
            | Active::SelectBox { first, .. } => *first,
            Active::Circle { center, .. } | Active::ArcCenter { center, .. } => *center,
            Active::Shift { base, .. } => *base,
            Active::Idle
            | Active::List { .. }
            | Active::Select { .. }
            | Active::Osnap { .. }
            | Active::GridSnap
            | Active::Ortho
            | Active::Polar
            | Active::Zoom
            | Active::Pan
            | Active::Snapshot => None,
        }
    }

    /// Whether the running command is asking for a point of the drawing,
    /// which a snap can supply. `list` and `select` pick objects and `zoom`
    /// looks around; none of them needs an exact point.
    fn takes_snaps(&self) -> bool {
        matches!(
            self.active,
            Active::Line { .. }
                | Active::Polyline { .. }
                | Active::Rectangle { .. }
                | Active::Circle { .. }
                | Active::Circle2 { .. }
                | Active::Circle3 { .. }
                | Active::Arc3 { .. }
                | Active::ArcCenter { .. }
                | Active::ArcRadius { .. }
                | Active::Shift { .. }
        )
    }

    /// The snap a click with the mouse at `cursor` would use: the point it
    /// would give in place of the one under the mouse. `None` when no
    /// command is asking for a point, snaps are off, or none is in reach.
    pub fn snap_at(&self, cursor: Point, drawing: &Drawing, view: &View) -> Option<Snap> {
        if !self.takes_snaps() {
            return None;
        }
        let modes = match self.once {
            Some(Once::Only(mode)) => Modes::only(mode),
            Some(Once::Off) => return None,
            None if self.osnap_on => self.osnap,
            None => return None,
        };
        snap::find(drawing, cursor, self.snap_px / view.scale, self.anchor(), modes)
    }

    /// The snap typed for the next point, as shown after the prompt.
    pub fn armed(&self) -> Option<&'static str> {
        Some(match self.once? {
            Once::Only(Mode::End) => "end of",
            Once::Only(Mode::Mid) => "mid of",
            Once::Only(Mode::Center) => "cen of",
            Once::Only(Mode::Intersection) => "int of",
            Once::Only(Mode::Perpendicular) => "per to",
            Once::Only(Mode::Tangent) => "tan to",
            Once::Only(Mode::Nearest) => "nea to",
            Once::Off => "no snap",
        })
    }

    /// Why a snap of kind `mode` could not be had: for a click at `at`,
    /// which reaches some pixels, or with no `at` for a typed point, which
    /// looks through the whole drawing.
    fn no_snap(&self, mode: Mode, at: Option<(Point, &View)>) -> String {
        let from = self.anchor().map(fmt_point).unwrap_or_default();
        let what = match mode {
            Mode::End => "No end of a line or arc and no corner of a polyline".to_string(),
            Mode::Mid => "No middle of a line, an arc or a side".to_string(),
            Mode::Center => "No circle or arc".to_string(),
            Mode::Intersection => "No place where two objects meet".to_string(),
            Mode::Perpendicular => format!("No object that a line from {from} meets squarely"),
            Mode::Tangent => format!("No circle or arc that a line from {from} touches"),
            Mode::Nearest => "No object".to_string(),
        };
        let place = match at {
            Some((at, view)) => format!(
                "within {} units ({} pixels at this zoom) of {}",
                fmt_sig(self.snap_px / view.scale, 3),
                fmt_num(self.snap_px, 1),
                fmt_point(at)
            ),
            None => "anywhere in the drawing".to_string(),
        };
        format!("{what} {place}; the point was not used.")
    }

    /// The point a click with the mouse at `cursor` would give the running
    /// command, and how it comes about. An object snap in reach comes
    /// first. Otherwise, from the last point of the command (but not from
    /// the first corner of a rectangle): ortho, or the polar guide the mouse
    /// is near. Otherwise the snap grid. Otherwise,
    /// and whenever no drawing command is asking or a snap word or `none`
    /// was typed for this point, the point under the mouse.
    pub fn aim_at(&self, cursor: Point, drawing: &Drawing, view: &View) -> Aim {
        if let Some(snap) = self.snap_at(cursor, drawing, view) {
            return Aim { point: snap.point, by: By::Object(snap.mode) };
        }
        if !self.takes_snaps() || self.once.is_some() || !(cursor.x.is_finite() && cursor.y.is_finite()) {
            return Aim { point: cursor, by: By::Mouse };
        }
        let placed = if self.grid_snap { track::grid_point(cursor, self.grid_step, view.grid_exp()) } else { cursor };
        // A rectangle's other corner level with the first would be no
        // rectangle, so ortho and the guides leave it alone.
        let from = self.anchor().filter(|_| !matches!(self.active, Active::Rectangle { .. }));
        if let Some(from) = from {
            if self.ortho {
                let (point, deg) = track::ortho(from, cursor, placed);
                return Aim { point, by: By::Ortho(deg) };
            }
            if self.polar {
                if let Some((point, deg)) = track::polar(from, cursor, self.polar_step, self.snap_px / view.scale) {
                    return Aim { point, by: By::Polar(deg) };
                }
            }
        }
        Aim { point: placed, by: if self.grid_snap { By::Grid } else { By::Mouse } }
    }

    fn grid_snap_status(&mut self) {
        let text = match (self.grid_snap, self.grid_step) {
            (false, _) => "Grid snap off.".to_string(),
            (true, Some(step)) => format!("Grid snap on: a click goes to the nearest point of a grid of {}.", fmt_exact(step.size())),
            (true, None) => "Grid snap on: a click goes to the nearest point of the grid as shown.".to_string(),
        };
        self.info(text);
    }

    fn ortho_status(&mut self) {
        self.info(if self.ortho { "Ortho on: from the last point a click goes level or upright." } else { "Ortho off." });
    }

    fn polar_status(&mut self) {
        let step = fmt_exact(self.polar_step.size());
        let text = if self.polar {
            format!("Polar tracking on: a guide every {step}\u{b0} from the last point.")
        } else {
            format!("Polar tracking off (guides every {step}\u{b0}).")
        };
        self.info(text);
    }

    /// A setting is done: the command it was typed in the middle of, if
    /// any, carries on.
    fn settle(&mut self) {
        self.active = self.resume.take().unwrap_or(Active::Idle);
    }

    fn osnap_status(&mut self) {
        let names = self.osnap.names();
        let text = match (self.osnap_on, self.osnap.is_empty()) {
            (_, true) => "Object snaps: none chosen. A snap typed before a point is still used.".to_string(),
            (true, false) => format!("Object snaps on: {names}"),
            (false, false) => format!("Object snaps off (chosen: {names}). A snap typed before a point is still used."),
        };
        self.info(text);
    }

    /// The objects to show marked, by their places in the drawing: while
    /// `list` is asking, the one it described last and the one a click at
    /// the mouse would pick; while a click selects, the one it would select.
    pub fn marked(&self, mouse: Option<Point>, drawing: &Drawing, view: &View) -> Vec<usize> {
        let under = || mouse.and_then(|m| drawing.pick(m, self.pick_px / view.scale));
        match &self.active {
            Active::List { shown } => shown.iter().copied().chain(under()).filter(|&i| i < drawing.entities.len()).collect(),
            Active::Idle | Active::Select { .. } => under().into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The objects selected, by their places in the drawing, in ascending
    /// order.
    pub fn selection(&self) -> &[usize] {
        &self.selection
    }

    /// Whether the mouse picks objects now: a click selects the object
    /// under it and a drag draws a selection box. So it is at the empty
    /// prompt and while `select` (or an edit with nothing selected) asks.
    pub fn picks(&self) -> bool {
        matches!(self.active, Active::Idle | Active::Select { .. })
    }

    /// Whether what is picked now is taken out of the selection: after `r`
    /// in `select`.
    pub fn removing(&self) -> bool {
        matches!(self.active, Active::Select { remove: true, .. } | Active::SelectBox { remove: true, .. })
    }

    /// The first corner of the selection box being given by two points
    /// after `w` or `c`, and whether it is a crossing box.
    pub fn box_from(&self) -> Option<(Point, bool)> {
        match self.active {
            Active::SelectBox { first: Some(first), crossing, .. } => Some((first, crossing)),
            _ => None,
        }
    }

    /// Forgets places in the selection that the drawing no longer has.
    fn tidy(&mut self, drawing: &Drawing) {
        self.selection.retain(|&i| i < drawing.entities.len());
    }

    /// Adds the objects at `found` (ascending) to the selection, or takes
    /// them out of it; returns how many that changed.
    fn take(&mut self, found: &[usize], remove: bool) -> usize {
        let before = self.selection.len();
        if remove {
            self.selection.retain(|i| found.binary_search(i).is_err());
            before - self.selection.len()
        } else {
            self.selection.extend_from_slice(found);
            self.selection.sort_unstable();
            self.selection.dedup();
            self.selection.len() - before
        }
    }

    /// Selects the object at place `index`, or drops it from the selection,
    /// and says so. `off` is the typed point it was found from and how far
    /// from that point it is.
    fn pick_one(&mut self, index: usize, off: Option<(Point, f64)>, remove: bool, drawing: &Drawing) {
        let mut what = format!("Object {} ({})", index + 1, select::kind(&drawing.entities[index]));
        if let Some((p, apart)) = off.filter(|(_, apart)| *apart > 0.0) {
            what += &format!(", {} from {},", fmt_sig(apart, 6), fmt_point(p));
        }
        let changed = self.take(&[index], remove) == 1;
        let text = match (remove, changed) {
            (false, true) => "selected",
            (false, false) => "is selected already",
            (true, true) => "dropped",
            (true, false) => "is not selected, so nothing is dropped",
        };
        self.info(format!("{what} {text}; {} in the selection.", self.selection.len()));
    }

    /// A click with the mouse at `p` while the mouse picks objects: the
    /// object under it joins the selection, or with `remove` (Shift held,
    /// or after `r` in `select`) leaves it.
    pub fn pick_at(&mut self, p: Point, remove: bool, drawing: &Drawing, view: &View) {
        if !self.picks() {
            return;
        }
        self.tidy(drawing);
        match drawing.pick(p, self.pick_px / view.scale) {
            Some(index) => self.pick_one(index, None, remove || self.removing(), drawing),
            // A stray click at the empty prompt is nothing to report.
            None if matches!(self.active, Active::Select { .. }) => self.info("Nothing there."),
            None => {}
        }
    }

    /// A selection box with opposite corners `a` and `b`: a window takes
    /// the objects wholly inside it, a crossing box those it touches. They
    /// join the selection, or with `remove` leave it.
    pub fn pick_box(&mut self, a: Point, b: Point, crossing: bool, remove: bool, drawing: &Drawing) {
        self.tidy(drawing);
        let remove = remove || self.removing();
        let found = select::in_box(drawing, a, b, crossing);
        let span = format!("{} {} to {}", if crossing { "Crossing" } else { "Window" }, fmt_point(a), fmt_point(b));
        if found.is_empty() {
            self.info(format!("{span}: {}.", if crossing { "nothing touches it" } else { "nothing is wholly inside it" }));
            return;
        }
        let changed = self.take(&found, remove);
        self.info(format!(
            "{span}: {} {}, {changed} {}; {} in the selection.",
            objects(found.len()),
            if crossing { "touched" } else { "inside" },
            if remove { "dropped" } else { "added" },
            self.selection.len()
        ));
    }

    /// Empties the selection.
    fn deselect(&mut self) {
        if self.selection.is_empty() {
            self.info("Nothing is selected.");
        } else {
            self.selection.clear();
            self.info("Selection cleared.");
        }
    }

    /// The state an editing command is in once there is a selection for it
    /// to act on, or the choosing of one. Delete has nothing more to ask.
    fn edit(&mut self, edit: Edit, drawing: &mut Drawing) -> Active {
        self.tidy(drawing);
        if self.selection.is_empty() {
            return Active::Select { then: Some(edit), remove: false };
        }
        match edit {
            Edit::Move | Edit::Copy => {
                self.info(format!("{} selected.", objects(self.selection.len())));
                Active::Shift { copy: edit == Edit::Copy, base: None }
            }
            Edit::Delete => {
                self.delete_selected(drawing);
                Active::Idle
            }
        }
    }

    /// Takes the selected objects out of the drawing. The objects after
    /// them move up, so nothing stays selected.
    fn delete_selected(&mut self, drawing: &mut Drawing) {
        self.tidy(drawing);
        let mut gone = self.selection.iter().copied().peekable();
        let mut place = 0;
        drawing.entities.retain(|_| {
            let hit = gone.peek() == Some(&place);
            if hit {
                gone.next();
            }
            place += 1;
            !hit
        });
        let count = std::mem::take(&mut self.selection).len();
        self.info(format!("Deleted {}; {} left.", objects(count), drawing.entities.len()));
    }

    /// The Delete key: at the empty prompt it deletes what is selected.
    pub fn delete_key(&mut self, drawing: &mut Drawing) {
        self.tidy(drawing);
        if matches!(self.active, Active::Idle) && !self.selection.is_empty() {
            self.delete_selected(drawing);
        }
    }

    /// Moves the selection, or adds a copy of it, so that the point `from`
    /// comes to lie on `to`, and ends the command.
    fn shift(&mut self, copy: bool, from: Point, to: Point, drawing: &mut Drawing) {
        self.tidy(drawing);
        let count = objects(self.selection.len());
        let by = fmt_point(Point::new(to.x - from.x, to.y - from.y));
        if copy {
            let first = drawing.entities.len() + 1;
            for &i in &self.selection {
                let copied = select::moved(&drawing.entities[i], from, to);
                drawing.entities.push(copied);
            }
            let last = drawing.entities.len();
            self.info(if first == last {
                format!("Copied {count} by {by}: the copy is object {last}.")
            } else {
                format!("Copied {count} by {by}: the copies are objects {first} to {last}.")
            });
        } else {
            for &i in &self.selection {
                drawing.entities[i] = select::moved(&drawing.entities[i], from, to);
            }
            self.info(format!("Moved {count} by {by}."));
        }
        self.active = Active::Idle;
    }

    /// Move or copy by a displacement that was typed as such (`@dx,dy`,
    /// `@length<angle`, or a length along ortho or a polar guide): every
    /// coordinate gets exactly that added, with no detour by way of the
    /// base point. `lands` is where that puts the base point.
    fn shift_by(&mut self, copy: bool, by: Point, lands: Point, drawing: &mut Drawing) -> bool {
        if by == Point::ORIGIN {
            return self.refuse("That is the base point again, so nothing would move; give a different second point.");
        }
        self.shift(copy, Point::ORIGIN, by, drawing);
        self.last_point = lands;
        true
    }

    /// The selection as it would lie if the mouse, at `mouse`, were clicked
    /// now for the second point of a move or copy: part of the rubber band.
    pub fn carried(&self, mouse: Point, drawing: &Drawing) -> Vec<Entity> {
        match self.active {
            Active::Shift { base: Some(from), .. } if from != mouse => {
                self.selection.iter().filter_map(|&i| drawing.entities.get(i)).map(|e| select::moved(e, from, mouse)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// What the running command would draw if the mouse, at `mouse`, were
    /// clicked now, together with any helper lines: the rubber band.
    pub fn preview(&self, mouse: Point) -> Vec<Entity> {
        let line = |a: Point, b: Point| Entity::Line { a, b };
        match &self.active {
            Active::Line { pts } => pts.last().map(|&p| line(p, mouse)).into_iter().collect(),
            Active::Polyline { verts, side, .. } => match (verts.last(), side) {
                (None, _) => Vec::new(),
                (Some(last), _) => match (next_bulge(verts, *side, mouse), side) {
                    (Ok(bulge), _) => side_shape(last.p, mouse, bulge),
                    // No arc yet: show the points it has to go through.
                    (Err(_), Side::ArcThrough(on)) => vec![line(last.p, *on), line(*on, mouse)],
                    (Err(_), _) => vec![line(last.p, mouse)],
                },
            },
            Active::Circle2 { first: Some(a) } => {
                let center = Point::new((a.x + mouse.x) / 2.0, (a.y + mouse.y) / 2.0);
                vec![Entity::Circle { center, radius: a.dist(mouse) / 2.0 }, line(*a, mouse)]
            }
            Active::ArcRadius { start, end: None } => vec![line(*start, mouse)],
            Active::Shift { base: Some(base), .. } => vec![line(*base, mouse)],
            Active::ArcRadius { start, end: Some(end) } => match arc_of_radius(*start, *end, end.dist(mouse)) {
                Ok(arc) => vec![arc, line(*end, mouse)],
                // The mouse is too close to the end for an arc that size to reach.
                Err(_) => vec![line(*start, *end), line(*end, mouse)],
            },
            Active::Rectangle { first: Some(a) } | Active::ZoomWindow { first: Some(a) } => {
                vec![rectangle(*a, mouse)]
            }
            Active::Circle { center: Some(c), diameter } => {
                let radius = if *diameter { c.dist(mouse) / 2.0 } else { c.dist(mouse) };
                vec![Entity::Circle { center: *c, radius }, line(*c, mouse)]
            }
            Active::Circle3 { pts } | Active::Arc3 { pts } => match pts[..] {
                [a] => vec![line(a, mouse)],
                [a, b] => {
                    let curve = if matches!(self.active, Active::Circle3 { .. }) {
                        circle_through(a, b, mouse).map(|(center, radius)| Entity::Circle { center, radius })
                    } else {
                        arc_through(a, b, mouse)
                            .map(|(center, radius, start, end)| Entity::Arc { center, radius, start, end })
                    };
                    // With the mouse in line with the two points there is no curve yet.
                    curve.map_or_else(|| vec![line(a, b), line(b, mouse)], |curve| vec![curve])
                }
                _ => Vec::new(),
            },
            Active::ArcCenter { center: Some(c), start } => {
                let mut shapes = vec![line(*c, mouse)];
                if let Some(start) = start {
                    shapes.extend(arc_about(*c, *start, mouse).ok());
                }
                shapes
            }
            _ => Vec::new(),
        }
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.log.push(LogLine { kind: LogKind::Info, text: text.into() });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.log.push(LogLine { kind: LogKind::Error, text: text.into() });
    }

    /// Reports a refused answer; the command keeps asking.
    fn refuse(&mut self, text: impl Into<String>) -> bool {
        self.error(text);
        false
    }

    fn echo(&mut self, answer: &str) {
        let text = format!("{} {}", self.prompt(), answer);
        self.log.push(LogLine { kind: LogKind::Echo, text: text.trim_end().to_string() });
    }

    /// A line typed at the prompt and entered. An empty line is a bare Enter.
    pub fn submit(&mut self, line: &str, drawing: &mut Drawing, view: &mut View) -> Vec<Effect> {
        self.echo(line.trim());
        self.tidy(drawing);
        let words = words(line);
        if words.is_empty() {
            self.enter(drawing);
        }
        for (i, word) in words.iter().enumerate() {
            self.more_words = i + 1 < words.len();
            // After a mistake the rest of the line would be answering the
            // wrong question, so it is dropped.
            if !self.word(word, drawing, view) {
                break;
            }
        }
        self.more_words = false;
        std::mem::take(&mut self.effects)
    }

    /// A click in the drawing area with the mouse at world point `p`. The
    /// point used is the one `aim_at` gives: an object snap in reach, exactly
    /// (the echo then names the snap), or the point ortho, a polar guide or
    /// the snap grid puts it on.
    pub fn click(&mut self, p: Point, drawing: &mut Drawing, view: &mut View) {
        let wants_point = !matches!(
            self.active,
            Active::Idle
                | Active::Zoom
                | Active::Pan
                | Active::Snapshot
                | Active::Osnap { .. }
                | Active::GridSnap
                | Active::Ortho
                | Active::Polar
                | Active::Select { .. }
        );
        if !wants_point {
            return;
        }
        let aim = self.aim_at(p, drawing, view);
        match (aim.by, self.once.take()) {
            (By::Object(mode), _) => {
                self.echo(&format!("{} {}", mode.name(), fmt_point_exact(aim.point)));
                self.point(aim.point, drawing, view);
            }
            // A snap that was asked for by name and is not there: the bare
            // point under the mouse is not what was wanted.
            (_, Some(Once::Only(mode))) => {
                self.echo(&fmt_point(p));
                let why = self.no_snap(mode, Some((p, view)));
                self.refuse(why);
            }
            _ => {
                self.echo(&fmt_point(aim.point));
                self.point(aim.point, drawing, view);
            }
        }
    }

    /// Escape: stops the running command. What it has already drawn stays,
    /// and so does the selection. With no command running, Escape lets go
    /// of the selection.
    pub fn cancel(&mut self) {
        self.once = None;
        if let Some(waiting) = self.resume.take() {
            // Out of a setting, back to the command it was typed during.
            self.info("*Cancel*");
            self.active = waiting;
        } else if !matches!(self.active, Active::Idle) {
            self.info("*Cancel*");
            self.active = Active::Idle;
        } else if !self.selection.is_empty() {
            self.deselect();
        }
    }

    /// Whether no command is running.
    pub fn idle(&self) -> bool {
        matches!(self.active, Active::Idle)
    }

    fn enter(&mut self, drawing: &mut Drawing) {
        self.once = None;
        match self.active {
            Active::Idle => {
                if let Some(cmd) = self.repeat {
                    self.start(cmd, drawing);
                }
            }
            // The objects are chosen: on with what they were chosen for.
            Active::Select { then: Some(edit), .. } => {
                self.tidy(drawing);
                if self.selection.is_empty() {
                    self.info("Nothing is selected.");
                    self.active = Active::Idle;
                } else {
                    self.active = self.edit(edit, drawing);
                }
            }
            // Out of the box that was begun, back to choosing.
            Active::SelectBox { then, remove, .. } => self.active = Active::Select { then, remove },
            Active::Osnap { named } => {
                if named {
                    self.osnap_status();
                }
                self.settle();
            }
            Active::GridSnap | Active::Ortho | Active::Polar => self.settle(),
            _ => self.active = Active::Idle,
        }
    }

    fn start(&mut self, cmd: Cmd, drawing: &mut Drawing) {
        self.once = None;
        // Another command taking over from osnap ends the choosing.
        if let Active::Osnap { named: true } = self.active {
            self.osnap_status();
        }
        // A setting typed while another command runs leaves that command
        // waiting, to carry on when the setting is done. Any other command
        // takes over for good.
        let setting = matches!(cmd, Cmd::Osnap | Cmd::Snap | Cmd::Ortho | Cmd::Polar);
        let in_setting =
            matches!(self.active, Active::Osnap { .. } | Active::GridSnap | Active::Ortho | Active::Polar);
        if !setting {
            self.resume = None;
        } else if !in_setting && !matches!(self.active, Active::Idle) {
            self.resume = Some(std::mem::replace(&mut self.active, Active::Idle));
        }
        self.repeat = match cmd {
            // Delete is not repeated: Enter with something selected would delete it unasked.
            Cmd::Osnap | Cmd::Snap | Cmd::Ortho | Cmd::Polar | Cmd::Snapshot | Cmd::Help | Cmd::Quit | Cmd::Delete => {
                self.repeat
            }
            _ => Some(cmd),
        };
        self.active = match cmd {
            Cmd::Line => Active::Line { pts: Vec::new() },
            Cmd::Polyline => Active::Polyline { verts: Vec::new(), drawn: false, side: Side::Line },
            Cmd::Rectangle => Active::Rectangle { first: None },
            Cmd::Circle => Active::Circle { center: None, diameter: false },
            Cmd::Arc => Active::Arc3 { pts: Vec::new() },
            Cmd::List => Active::List { shown: None },
            Cmd::Select => Active::Select { then: None, remove: false },
            Cmd::Move => self.edit(Edit::Move, drawing),
            Cmd::Copy => self.edit(Edit::Copy, drawing),
            Cmd::Delete => self.edit(Edit::Delete, drawing),
            // A setting typed alone says how things stand before it asks;
            // with its answer on the same line, only how they stand after.
            Cmd::Osnap => {
                if !self.more_words {
                    self.osnap_status();
                }
                Active::Osnap { named: false }
            }
            Cmd::Snap => {
                if !self.more_words {
                    self.grid_snap_status();
                }
                Active::GridSnap
            }
            Cmd::Ortho => {
                if !self.more_words {
                    self.ortho_status();
                }
                Active::Ortho
            }
            Cmd::Polar => {
                if !self.more_words {
                    self.polar_status();
                }
                Active::Polar
            }
            Cmd::Zoom => Active::Zoom,
            Cmd::Pan => Active::Pan,
            Cmd::Snapshot => Active::Snapshot,
            Cmd::Help => {
                // Each line fits the default window, and all of them the panel.
                self.info("Draw: line (l)  polyline (pl)  rectangle (rect)  circle (c)  arc (a)    Check: list (li)    help (?)");
                self.info("Edit: select (sel)  move (m)  copy (co)  delete (del)    View: zoom (z)  pan (p)    snapshot (shot)");
                self.info("Aids: osnap (os)  snap  ortho  polar    quit (q)    Enter or right-click ends a command, Esc cancels.");
                self.info("Points: 10,20   @5,0 from the last point   @50<30 length<angle   50 the way the mouse points   or click");
                self.info("Before a point or click, end mid cen int per tan nea takes that exact point of an object; none, no snap.");
                self.info("Click selects, drag right takes all inside, left all touched, Shift drops, Esc lets go. Wheel zooms.");
                Active::Idle
            }
            Cmd::Quit => {
                self.effects.push(Effect::Quit);
                Active::Idle
            }
        };
    }

    /// Handles one word; false means it could not be used.
    fn word(&mut self, word: &str, drawing: &mut Drawing, view: &mut View) -> bool {
        let lower = word.to_ascii_lowercase();
        let lower = lower.as_str();
        // Options and plain numbers first, each where it is asked for.
        match &mut self.active {
            Active::Idle => {
                return match lookup(word) {
                    Some(cmd) => {
                        self.start(cmd, drawing);
                        true
                    }
                    None => self.refuse(format!("Unknown command \"{word}\". Type help for the list.")),
                };
            }
            Active::Line { .. } => match lower {
                "u" | "undo" => return self.undo_point(drawing),
                "c" | "close" => return self.close(drawing),
                _ => {}
            },
            Active::Polyline { verts, side, .. } => match lower {
                "u" | "undo" => return self.polyline_undo(drawing),
                "c" | "close" => return self.polyline_close(drawing),
                "l" | "line" => {
                    *side = Side::Line;
                    return true;
                }
                // A tangent arc needs a side to be tangent to; before there
                // is one, the arc is given by a point on it.
                "a" | "arc" => {
                    *side = if verts.len() >= 2 { Side::Tangent } else { Side::ArcOn };
                    return true;
                }
                "s" | "second" if *side != Side::Line => {
                    *side = Side::ArcOn;
                    return true;
                }
                _ => {}
            },
            Active::Circle { center: None, .. } if lower == "2p" => {
                self.active = Active::Circle2 { first: None };
                return true;
            }
            Active::Circle { center: None, .. } if lower == "3p" => {
                self.active = Active::Circle3 { pts: Vec::new() };
                return true;
            }
            Active::Circle { center: Some(center), diameter } => {
                if !*diameter && matches!(lower, "d" | "diameter") {
                    *diameter = true;
                    return true;
                }
                if let Some(size) = number(word) {
                    let (center, radius) = (*center, if *diameter { size / 2.0 } else { size });
                    return self.circle(center, radius, drawing);
                }
            }
            Active::Arc3 { pts } if pts.is_empty() && matches!(lower, "c" | "center" | "centre") => {
                self.active = Active::ArcCenter { center: None, start: None };
                return true;
            }
            Active::Arc3 { pts } if pts.len() == 1 && matches!(lower, "e" | "end") => {
                self.active = Active::ArcRadius { start: pts[0], end: None };
                return true;
            }
            Active::ArcRadius { start, end: Some(end) } => {
                if let Some(radius) = number(word) {
                    let (start, end) = (*start, *end);
                    return self.arc_radius(start, end, radius, drawing);
                }
            }
            Active::List { .. } if lower == "last" => {
                match drawing.entities.len().checked_sub(1) {
                    Some(last) => self.list(last, drawing),
                    None => self.info("Nothing is drawn yet."),
                }
                return true;
            }
            Active::Select { then, remove } => {
                let (then, removing) = (*then, *remove);
                match lower {
                    "w" | "window" | "c" | "crossing" => {
                        self.active =
                            Active::SelectBox { then, remove: removing, crossing: lower.starts_with('c'), first: None };
                        return true;
                    }
                    "r" | "remove" => {
                        *remove = true;
                        return true;
                    }
                    "a" | "add" => {
                        *remove = false;
                        return true;
                    }
                    "all" => {
                        let all: Vec<usize> = (0..drawing.entities.len()).collect();
                        if all.is_empty() {
                            self.info("Nothing is drawn yet.");
                        } else {
                            let changed = self.take(&all, removing);
                            self.info(format!(
                                "All {}: {changed} {}; {} in the selection.",
                                objects(all.len()),
                                if removing { "dropped" } else { "added" },
                                self.selection.len()
                            ));
                        }
                        return true;
                    }
                    "last" => {
                        match drawing.entities.len().checked_sub(1) {
                            Some(last) => self.pick_one(last, None, removing, drawing),
                            None => self.info("Nothing is drawn yet."),
                        }
                        return true;
                    }
                    "none" => {
                        self.deselect();
                        return true;
                    }
                    _ => {}
                }
            }
            Active::Osnap { .. } => return self.osnap_word(word, drawing),
            Active::GridSnap => return self.grid_snap_word(word, drawing),
            Active::Ortho => return self.ortho_word(word, drawing),
            Active::Polar => return self.polar_word(word, drawing),
            Active::Zoom => return self.zoom_option(word, drawing, view),
            Active::Pan => {
                return match parse_point(word) {
                    Some(entry) => {
                        view.center.x -= entry.offset.x;
                        view.center.y -= entry.offset.y;
                        self.active = Active::Idle;
                        true
                    }
                    None => self.other_command_or(word, "is not a distance. Type dx,dy such as 100,0.", drawing),
                };
            }
            Active::Snapshot => {
                let path = if lower.ends_with(".png") { word.to_string() } else { format!("{word}.png") };
                self.effects.push(Effect::Snapshot(path));
                self.active = Active::Idle;
                return true;
            }
            _ => {}
        }
        // A snap for the next point, where a point of the drawing is wanted.
        if self.takes_snaps() {
            if matches!(lower, "non" | "none") {
                self.once = Some(Once::Off);
                return true;
            }
            if let Some(mode) = Mode::parse(lower) {
                if matches!(mode, Mode::Perpendicular | Mode::Tangent) && self.anchor().is_none() {
                    return self.refuse(format!(
                        "\"{word}\" needs a point to come from. Give the first point, then {} for the next.",
                        mode.name()
                    ));
                }
                self.once = Some(Once::Only(mode));
                return true;
            }
        }
        // Everything else that is asking wants a point.
        match parse_point(word) {
            Some(entry) => {
                let from = match self.active {
                    Active::ZoomWindow { first: Some(first) } | Active::SelectBox { first: Some(first), .. } => first,
                    _ => self.last_point,
                };
                let p = entry.resolve(from);
                // After a snap word a typed point says where to look: the
                // nearest point of that kind, however far off, so that the
                // zoom has no say. Without one it is taken as typed.
                match self.once.take() {
                    Some(Once::Only(mode)) => match snap::nearest_of(drawing, mode, p, self.anchor()) {
                        Some(point) => {
                            self.info(format!("  {} at {}", mode.name(), fmt_point_exact(point)));
                            self.point(point, drawing, view)
                        }
                        None => {
                            let why = self.no_snap(mode, None);
                            self.refuse(why)
                        }
                    },
                    _ => {
                        // A second point typed as a distance from the base
                        // point is the displacement itself.
                        if let Active::Shift { copy, base: Some(base) } = self.active {
                            if entry.relative && base == from {
                                return self.shift_by(copy, entry.offset, p, drawing);
                            }
                        }
                        self.point(p, drawing, view)
                    }
                }
            }
            None => {
                // A bare number where a next point is wanted is a length,
                // measured from the last point the way the mouse points.
                if let (Some(length), true, Some(from)) = (number(word), self.takes_snaps(), self.anchor()) {
                    return self.length(word, length, from, drawing, view);
                }
                let complaint = match self.active {
                    Active::Circle { center: Some(_), diameter: false } => {
                        "is not a radius. Type a number such as 12.5, d for diameter, or a point on the circle."
                    }
                    Active::Circle { center: Some(_), diameter: true } => {
                        "is not a diameter. Type a number such as 25, or a point."
                    }
                    Active::ArcRadius { end: Some(_), .. } => {
                        "is not a radius. Type a number such as 12.5 (negative for the long way round), or a point that far from the end."
                    }
                    Active::List { .. } => "is not an object. Click one, or type last, or a point on one such as 10,20.",
                    Active::Select { .. } => {
                        "does not select anything. Click or drag, or type w or c and two corners, a point on an object, all, last or none."
                    }
                    _ => NOT_A_POINT,
                };
                self.other_command_or(word, complaint, drawing)
            }
        }
    }

    /// A point, typed or clicked, for the command that is asking. Returns
    /// false if the point was refused.
    fn point(&mut self, p: Point, drawing: &mut Drawing, view: &mut View) -> bool {
        let made = match &mut self.active {
            Active::Line { pts } => {
                if let Some(&prev) = pts.last() {
                    if prev == p {
                        return self.refuse("That is the point the line starts from; nothing drawn.");
                    }
                    drawing.entities.push(Entity::Line { a: prev, b: p });
                }
                pts.push(p);
                true
            }
            Active::Polyline { verts, side, .. } => {
                if verts.is_empty() {
                    verts.push(Vertex { p, bulge: 0.0 });
                    // Arc asked for before there was anything to be tangent to.
                    if *side != Side::Line {
                        *side = Side::ArcOn;
                    }
                } else if *side == Side::ArcOn {
                    if verts.last().is_some_and(|last| last.p == p) {
                        return self.refuse(GIVEN_ALREADY);
                    }
                    *side = Side::ArcThrough(p);
                } else {
                    match next_bulge(verts, *side, p) {
                        Ok(bulge) => {
                            if let Some(last) = verts.last_mut() {
                                last.bulge = bulge;
                            }
                            verts.push(Vertex { p, bulge: 0.0 });
                            // Arcs go on until l is typed, each leaving the way the last arrived.
                            if *side != Side::Line {
                                *side = Side::Tangent;
                            }
                        }
                        Err(why) => return self.refuse(why),
                    }
                    self.polyline_changed(drawing, false);
                }
                true
            }
            Active::Circle2 { first } => match *first {
                None => {
                    *first = Some(p);
                    true
                }
                Some(a) => {
                    if a == p {
                        return self.refuse(GIVEN_ALREADY);
                    }
                    let center = Point::new((a.x + p.x) / 2.0, (a.y + p.y) / 2.0);
                    self.circle(center, a.dist(p) / 2.0, drawing)
                }
            },
            Active::ArcRadius { start, end } => match *end {
                None => {
                    if *start == p {
                        return self.refuse(GIVEN_ALREADY);
                    }
                    *end = Some(p);
                    true
                }
                Some(e) => {
                    let (start, radius) = (*start, e.dist(p));
                    self.arc_radius(start, e, radius, drawing)
                }
            },
            Active::Rectangle { first } => match *first {
                None => {
                    *first = Some(p);
                    true
                }
                Some(a) => {
                    if a.x == p.x || a.y == p.y {
                        return self.refuse(
                            "A rectangle needs a width and a height; that corner is level with the first.",
                        );
                    }
                    drawing.entities.push(rectangle(a, p));
                    self.active = Active::Idle;
                    true
                }
            },
            Active::Circle { center, diameter } => match *center {
                None => {
                    *center = Some(p);
                    true
                }
                Some(c) => {
                    let radius = if *diameter { c.dist(p) / 2.0 } else { c.dist(p) };
                    self.circle(c, radius, drawing)
                }
            },
            Active::Circle3 { pts } | Active::Arc3 { pts } => {
                if pts.contains(&p) {
                    return self.refuse(GIVEN_ALREADY);
                }
                if let [a, b] = pts[..] {
                    let shape = if matches!(self.active, Active::Circle3 { .. }) {
                        circle_through(a, b, p)
                            .map(|(center, radius)| Entity::Circle { center, radius })
                            .ok_or(format!("{IN_A_LINE}; no circle goes through them."))
                    } else {
                        arc_through(a, b, p)
                            .map(|(center, radius, start, end)| Entity::Arc { center, radius, start, end })
                            .ok_or(format!("{IN_A_LINE}; no arc goes through them."))
                    };
                    match shape {
                        Ok(shape) => drawing.entities.push(shape),
                        Err(why) => return self.refuse(why),
                    }
                    self.active = Active::Idle;
                } else {
                    pts.push(p);
                }
                true
            }
            Active::ArcCenter { center, start } => match (*center, *start) {
                (None, _) => {
                    *center = Some(p);
                    true
                }
                (Some(c), None) => {
                    if c == p {
                        return self.refuse("That point is the center; the arc would have no radius.");
                    }
                    *start = Some(p);
                    true
                }
                (Some(c), Some(s)) => match arc_about(c, s, p) {
                    Ok(arc) => {
                        drawing.entities.push(arc);
                        self.active = Active::Idle;
                        true
                    }
                    Err(why) => return self.refuse(why),
                },
            },
            Active::ZoomWindow { first } => {
                match *first {
                    None => *first = Some(p),
                    Some(a) => {
                        if a == p {
                            return self.refuse("Both corners are the same point.");
                        }
                        view.fit(Bounds::of(a, p), 0.0);
                        self.active = Active::Idle;
                    }
                }
                // Looking around does not move the point that @ starts from.
                return true;
            }
            Active::List { .. } => {
                match drawing.pick(p, self.pick_px / view.scale) {
                    Some(found) => self.list(found, drawing),
                    None => self.info("Nothing there."),
                }
                return true;
            }
            // A typed point means the object nearest to it, however far:
            // a reach in pixels would make it depend on the zoom.
            Active::Select { remove, .. } => {
                let remove = *remove;
                match select::nearest(drawing, p) {
                    Some((index, apart)) => self.pick_one(index, Some((p, apart)), remove, drawing),
                    None => self.info("Nothing is drawn yet."),
                }
                return true;
            }
            Active::SelectBox { then, remove, crossing, first } => {
                match *first {
                    None => *first = Some(p),
                    Some(a) => {
                        if a == p {
                            return self.refuse("Both corners are the same point.");
                        }
                        let crossing = *crossing;
                        self.active = Active::Select { then: *then, remove: *remove };
                        self.pick_box(a, p, crossing, false, drawing);
                    }
                }
                // Choosing does not move the point that @ starts from.
                return true;
            }
            Active::Shift { copy, base } => match *base {
                None => {
                    *base = Some(p);
                    true
                }
                Some(from) => {
                    if from == p {
                        return self.refuse("That is the base point again, so nothing would move; give a different second point.");
                    }
                    let copy = *copy;
                    self.shift(copy, from, p, drawing);
                    true
                }
            },
            Active::Idle
            | Active::Osnap { .. }
            | Active::GridSnap
            | Active::Ortho
            | Active::Polar
            | Active::Zoom
            | Active::Pan
            | Active::Snapshot => false,
        };
        if made {
            self.last_point = p;
        }
        made
    }

    /// Prints the geometry of the object at place `index` in the drawing
    /// and keeps it marked while `list` goes on asking.
    fn list(&mut self, index: usize, drawing: &Drawing) {
        for line in describe(&drawing.entities[index], index + 1, drawing.entities.len()) {
            self.info(line);
        }
        self.active = Active::List { shown: Some(index) };
    }

    /// Adds a circle and ends the command, or refuses a radius that is not
    /// a size.
    fn circle(&mut self, center: Point, radius: f64, drawing: &mut Drawing) -> bool {
        if !(radius > 0.0 && radius.is_finite()) {
            let what = if matches!(self.active, Active::Circle { diameter: true, .. }) { "diameter" } else { "radius" };
            return self.refuse(format!("The {what} must be more than zero; no circle drawn."));
        }
        drawing.entities.push(Entity::Circle { center, radius });
        self.active = Active::Idle;
        true
    }

    fn zoom_option(&mut self, word: &str, drawing: &mut Drawing, view: &mut View) -> bool {
        let middle = (view.w / 2.0, view.h / 2.0);
        self.active = Active::Idle;
        match word.to_ascii_lowercase().as_str() {
            "e" | "extents" => match drawing.bounds() {
                Some(b) => view.fit(b, 0.05),
                None => self.info("Nothing is drawn yet."),
            },
            "w" | "window" => self.active = Active::ZoomWindow { first: None },
            "in" => view.zoom_at(middle.0, middle.1, 2.0),
            "out" => view.zoom_at(middle.0, middle.1, 0.5),
            _ => match number(word) {
                Some(factor) if factor > 0.0 => view.zoom_at(middle.0, middle.1, factor),
                _ => {
                    self.active = Active::Zoom;
                    return self.other_command_or(
                        word,
                        "is not a zoom option. Type extents, window, in, out or a factor such as 2.",
                        drawing,
                    );
                }
            },
        }
        true
    }

    /// A word for `osnap`: a kind of snap to keep on, or all, none, on, off.
    fn osnap_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        let Active::Osnap { named } = &mut self.active else { return false };
        match word.to_ascii_lowercase().as_str() {
            "on" => self.osnap_on = true,
            "off" => self.osnap_on = false,
            "all" => {
                self.osnap = Modes::ALL;
                self.osnap_on = true;
            }
            "none" => self.osnap = Modes::NONE,
            other => {
                return match Mode::parse(other) {
                    Some(mode) => {
                        // The kinds named replace those chosen before.
                        if !*named {
                            self.osnap = Modes::NONE;
                            *named = true;
                        }
                        self.osnap = self.osnap.with(mode);
                        self.osnap_on = true;
                        true
                    }
                    None => self.other_command_or(
                        word,
                        "is not a snap. Type any of end mid cen int per tan nea, or all, none, on, off.",
                        drawing,
                    ),
                };
            }
        }
        self.osnap_status();
        self.settle();
        true
    }

    /// A word for `snap`: on, off, `grid` for the grid as shown, or a spacing.
    fn grid_snap_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        match word.to_ascii_lowercase().as_str() {
            "on" => self.grid_snap = true,
            "off" => self.grid_snap = false,
            "grid" => {
                self.grid_step = None;
                self.grid_snap = true;
            }
            _ => match (number(word), number(word).and_then(Step::new)) {
                (_, Some(step)) => {
                    self.grid_step = Some(step);
                    self.grid_snap = true;
                }
                (Some(_), None) => {
                    return self.refuse(format!(
                        "\"{word}\" cannot be a grid spacing: it has to be more than zero, with at most 9 decimals."
                    ));
                }
                (None, None) => {
                    return self.other_command_or(
                        word,
                        "is not a grid snap setting. Type on, off, grid, or a spacing such as 5 or 2.5.",
                        drawing,
                    );
                }
            },
        }
        self.grid_snap_status();
        self.settle();
        true
    }

    /// A word for `ortho`: on or off. Ortho and polar tracking both say
    /// which way a point goes from the last one, so turning one on turns
    /// the other off.
    fn ortho_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        match word.to_ascii_lowercase().as_str() {
            "on" => {
                self.ortho = true;
                if std::mem::take(&mut self.polar) {
                    self.polar_status();
                }
            }
            "off" => self.ortho = false,
            _ => return self.other_command_or(word, "is not on or off.", drawing),
        }
        self.ortho_status();
        self.settle();
        true
    }

    /// A word for `polar`: on, off, or the angle between guides, which
    /// also turns it on.
    fn polar_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        match word.to_ascii_lowercase().as_str() {
            "on" => self.polar = true,
            "off" => self.polar = false,
            _ => match (number(word), number(word).filter(|deg| *deg <= 180.0).and_then(Step::new)) {
                (_, Some(step)) => {
                    self.polar_step = step;
                    self.polar = true;
                }
                (Some(_), None) => {
                    return self.refuse(format!(
                        "\"{word}\" cannot be the angle between guides: it has to be more than 0 and at most 180 degrees, with at most 9 decimals."
                    ));
                }
                (None, None) => {
                    return self.other_command_or(
                        word,
                        "is not a polar tracking setting. Type on, off, or an angle such as 15 or 45.",
                        drawing,
                    );
                }
            },
        }
        if self.polar && std::mem::take(&mut self.ortho) {
            self.ortho_status();
        }
        self.polar_status();
        self.settle();
        true
    }

    /// A length typed where a next point is wanted: the point that far from
    /// `from`, the last point, in the direction the mouse gives. With ortho
    /// on or the mouse on a polar guide that direction is the exact angle,
    /// and the point is the one `@length<angle` would give. Otherwise it is
    /// the direction of the point a click would give.
    fn length(&mut self, word: &str, length: f64, from: Point, drawing: &mut Drawing, view: &mut View) -> bool {
        let Some(mouse) = self.pointer else {
            return self.refuse(format!(
                "\"{word}\" is a length, and a length needs the mouse over the drawing to say which way. Or type @{word}<30 for 30 degrees."
            ));
        };
        let aim = self.aim_at(mouse, drawing, view);
        self.once = None;
        let p = match aim.by {
            By::Ortho(deg) | By::Polar(deg) => {
                self.info(format!("  @{}<{}", fmt_exact(length), fmt_exact(deg)));
                if let Active::Shift { copy, base: Some(_) } = self.active {
                    return self.shift_by(copy, Point::ORIGIN.polar(length, deg), from.polar(length, deg), drawing);
                }
                from.polar(length, deg)
            }
            _ => {
                let (dx, dy) = (aim.point.x - from.x, aim.point.y - from.y);
                let apart = dx.hypot(dy);
                if !(apart > 0.0) {
                    return self.refuse("The mouse is on the last point, so it gives that length no direction.");
                }
                self.info(format!(
                    "  {} towards {}, at {}\u{b0}",
                    fmt_exact(length),
                    fmt_point(aim.point),
                    fmt_num(from.angle_to(aim.point), 6)
                ));
                Point::new(from.x + length * dx / apart, from.y + length * dy / apart)
            }
        };
        self.point(p, drawing, view)
    }

    /// A word the running command cannot use: if it names a command, that
    /// command takes over; otherwise it is a mistake and the command goes on.
    fn other_command_or(&mut self, word: &str, complaint: &str, drawing: &mut Drawing) -> bool {
        match lookup(word) {
            Some(cmd) => {
                self.start(cmd, drawing);
                true
            }
            None => self.refuse(format!("\"{word}\" {complaint}")),
        }
    }

    /// Adds the arc from `start` to `end` with the given radius and ends the
    /// command, or refuses a radius that cannot reach.
    fn arc_radius(&mut self, start: Point, end: Point, radius: f64, drawing: &mut Drawing) -> bool {
        match arc_of_radius(start, end, radius) {
            Ok(arc) => {
                drawing.entities.push(arc);
                self.active = Active::Idle;
                true
            }
            Err(why) => self.refuse(why),
        }
    }

    /// Puts the polyline being drawn into the drawing in its current state.
    /// Nothing else can add to the drawing while the command runs, so once
    /// drawn the polyline is the last entity. One point is not a polyline
    /// and is not kept.
    fn polyline_changed(&mut self, drawing: &mut Drawing, closed: bool) {
        let Active::Polyline { verts, drawn, .. } = &mut self.active else { return };
        if *drawn {
            drawing.entities.pop();
        }
        *drawn = verts.len() >= 2;
        if *drawn {
            drawing.entities.push(Entity::Polyline { verts: verts.clone(), closed });
        }
    }

    /// `undo` in polyline: takes back the last point given.
    fn polyline_undo(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Polyline { verts, side, .. } = &mut self.active else { return false };
        if let Side::ArcThrough(_) = side {
            // The last point given was the one on the arc.
            *side = Side::ArcOn;
        } else {
            if verts.pop().is_none() {
                return self.refuse("Nothing to undo.");
            }
            if let Some(last) = verts.last_mut() {
                last.bulge = 0.0;
            }
            if *side == Side::Tangent && verts.len() < 2 {
                *side = Side::ArcOn;
            }
        }
        let back_to = verts.last().map(|v| v.p);
        self.polyline_changed(drawing, false);
        if let Some(p) = back_to {
            self.last_point = p;
        }
        true
    }

    /// `close` in polyline: adds the side back to the first point, straight
    /// or an arc as the command stands, and ends the command.
    fn polyline_close(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Polyline { verts, side, .. } = &mut self.active else { return false };
        // Worked out on a copy, so a refusal leaves everything as it was.
        let mut outline = verts.clone();
        let Some(first) = outline.first().map(|v| v.p) else { return self.refuse(NO_OUTLINE) };
        if outline.len() > 1 && outline.last().is_some_and(|v| v.p == first) && !matches!(side, Side::ArcThrough(_)) {
            // Coming back to the first point by hand has already closed the
            // outline; the side that arrived there becomes the closing side.
            outline.pop();
        } else if outline.len() > 1 {
            match next_bulge(&outline, *side, first) {
                Ok(bulge) => {
                    if let Some(last) = outline.last_mut() {
                        last.bulge = bulge;
                    }
                }
                Err(why) => return self.refuse(why),
            }
        }
        // Two vertices enclose something only if the way back is a different curve.
        if outline.len() < 2 || (outline.len() == 2 && outline[0].bulge == -outline[1].bulge) {
            return self.refuse(NO_OUTLINE);
        }
        *verts = outline;
        self.polyline_changed(drawing, true);
        self.last_point = first;
        self.active = Active::Idle;
        true
    }

    /// `undo` in line: takes back the last point.
    fn undo_point(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Line { pts } = &mut self.active else { return false };
        if pts.pop().is_none() {
            return self.refuse("Nothing to undo.");
        }
        if let Some(&back_to) = pts.last() {
            // Every point after the first added one line, and nothing else
            // can add to the drawing while this command runs.
            drawing.entities.pop();
            self.last_point = back_to;
        }
        true
    }

    /// `close` in line: joins back to the first point and ends the command.
    fn close(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Line { pts } = &mut self.active else { return false };
        let (first, last) = (pts.first().copied(), pts.last().copied());
        // Coming back to the first point by hand has already closed the outline.
        let back_at_start = pts.len() > 1 && first == last;
        if pts.len() - (back_at_start as usize) < 3 {
            return self.refuse("Close needs two lines drawn first.");
        }
        let (Some(first), Some(last)) = (first, last) else { return false };
        if !back_at_start {
            drawing.entities.push(Entity::Line { a: last, b: first });
        }
        self.last_point = first;
        self.active = Active::Idle;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the mouse is for previews.
    const MOUSE: Point = Point { x: 30.0, y: 40.0 };

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    impl Bench {
        fn new() -> Bench {
            Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) }
        }

        fn run(&mut self, lines: &[&str]) -> Vec<Effect> {
            let mut effects = Vec::new();
            for line in lines {
                effects.extend(self.c.submit(line, &mut self.d, &mut self.v));
            }
            effects
        }

        fn click(&mut self, x: f64, y: f64) {
            self.c.click(Point::new(x, y), &mut self.d, &mut self.v);
        }

        fn lines(&self) -> Vec<(f64, f64, f64, f64)> {
            self.d
                .entities
                .iter()
                .filter_map(|e| match e {
                    Entity::Line { a, b } => Some((a.x, a.y, b.x, b.y)),
                    _ => None,
                })
                .collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }
    }

    #[test]
    fn words_keep_points_together() {
        assert_eq!(words("line 0,0  10,5"), ["line", "0,0", "10,5"]);
        assert_eq!(words("  10, 20 "), ["10,20"]);
        assert_eq!(words("10 ,20 @ 5 , 0"), ["10,20", "@5,0"]);
        assert_eq!(words("@ 50 < 30 c"), ["@50<30", "c"]);
        assert!(words("   ").is_empty());
    }

    #[test]
    fn line_takes_absolute_relative_and_polar_points() {
        let mut b = Bench::new();
        b.run(&["line", "10,20", "@5,0", "@50<90", ""]);
        assert_eq!(b.lines(), [(10.0, 20.0, 15.0, 20.0), (15.0, 20.0, 15.0, 70.0)]);
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn a_whole_command_fits_on_one_line() {
        let mut b = Bench::new();
        b.run(&["L 0,0 100,0 @0,50 c"]);
        assert_eq!(
            b.lines(),
            [(0.0, 0.0, 100.0, 0.0), (100.0, 0.0, 100.0, 50.0), (100.0, 50.0, 0.0, 0.0)]
        );
        assert_eq!(b.c.prompt(), "Command:");
    }

    #[test]
    fn prompts_follow_the_command() {
        let mut b = Bench::new();
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["line"]);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert_eq!(b.c.preview(MOUSE), []);
        assert_eq!(b.c.anchor(), None);
        b.run(&["1,1"]);
        assert_eq!(b.c.prompt(), "line - next point:");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: Point::new(1.0, 1.0), b: MOUSE }]);
        assert_eq!(b.c.anchor(), Some(Point::new(1.0, 1.0)));
        b.run(&["2,1"]);
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
        b.run(&["2,2"]);
        assert_eq!(b.c.prompt(), "line - next point (or close, undo):");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: Point::new(2.0, 2.0), b: MOUSE }]);
        let texts: Vec<&str> = b.c.log.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Command: line", "line - first point: 1,1", "line - next point: 2,1", "line - next point (or undo): 2,2"]
        );
    }

    #[test]
    fn clicks_give_points_and_are_echoed() {
        let mut b = Bench::new();
        b.click(1.0, 1.0); // nothing is asking for a point
        assert!(b.c.log.is_empty());
        b.run(&["line"]);
        b.click(2.5, 3.0);
        b.click(12.5, 3.0);
        b.run(&["@0,10"]);
        assert_eq!(b.lines(), [(2.5, 3.0, 12.5, 3.0), (12.5, 3.0, 12.5, 13.0)]);
        assert_eq!(b.c.log[1].text, "line - first point: 2.5,3");
        assert_eq!(b.c.log[2].text, "line - next point: 12.5,3");
    }

    #[test]
    fn relative_points_start_from_the_last_point_of_the_previous_command() {
        let mut b = Bench::new();
        b.run(&["line @5,5 @10,0", "", "line @0,10 @-10,0"]);
        assert_eq!(b.lines(), [(5.0, 5.0, 15.0, 5.0), (15.0, 15.0, 5.0, 15.0)]);
    }

    #[test]
    fn undo_steps_back_one_point_at_a_time() {
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0 10,10", "u"]);
        assert_eq!(b.lines(), [(0.0, 0.0, 10.0, 0.0)]);
        b.run(&["@0,5"]);
        assert_eq!(b.lines(), [(0.0, 0.0, 10.0, 0.0), (10.0, 0.0, 10.0, 5.0)]);
        b.run(&["undo", "undo"]);
        assert!(b.lines().is_empty());
        assert_eq!(b.c.prompt(), "line - next point:");
        b.run(&["u"]);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert!(b.errors().is_empty());
        b.run(&["u"]);
        assert_eq!(b.errors(), ["Nothing to undo."]);
        assert_eq!(b.c.prompt(), "line - first point:");
    }

    #[test]
    fn close_needs_two_lines() {
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0 c"]);
        assert_eq!(b.errors(), ["Close needs two lines drawn first."]);
        assert_eq!(b.lines().len(), 1);
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
        b.run(&["10,10", "close"]);
        assert_eq!(b.lines().len(), 3);
        assert_eq!(b.lines()[2], (10.0, 10.0, 0.0, 0.0));
        // the next relative point starts where the outline closed
        b.run(&["line @1,1 @1,0"]);
        assert_eq!(b.lines()[3], (1.0, 1.0, 2.0, 1.0));
    }

    #[test]
    fn mistakes_are_reported_and_the_command_keeps_asking() {
        let mut b = Bench::new();
        b.run(&["lne 0,0 5,5"]);
        assert_eq!(b.errors(), ["Unknown command \"lne\". Type help for the list."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.lines().is_empty());

        let mut b = Bench::new();
        b.run(&["line 0,0 5;5 9,9"]);
        assert_eq!(b.errors().len(), 1);
        assert!(b.errors()[0].starts_with("\"5;5\" is not a point"));
        assert!(b.lines().is_empty(), "the rest of a bad line is dropped");
        assert_eq!(b.c.prompt(), "line - next point:");
        b.run(&["0,0"]);
        assert_eq!(b.errors().len(), 2);
        b.run(&["5,5"]);
        assert_eq!(b.lines(), [(0.0, 0.0, 5.0, 5.0)]);
    }

    #[test]
    fn naming_another_command_ends_the_running_one() {
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0", "line 0,5 10,5", "zoom e"]);
        assert_eq!(b.lines(), [(0.0, 0.0, 10.0, 0.0), (0.0, 5.0, 10.0, 5.0)]);
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn escape_cancels_and_keeps_what_was_drawn() {
        let mut b = Bench::new();
        b.c.cancel();
        assert!(b.c.log.is_empty());
        b.run(&["line 0,0 10,0"]);
        b.c.cancel();
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.lines().len(), 1);
        assert_eq!(b.c.log.last().unwrap().text, "*Cancel*");
    }

    #[test]
    fn enter_repeats_the_last_drawing_or_view_command() {
        let mut b = Bench::new();
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["line 0,0 1,0", "", ""]);
        assert_eq!(b.c.prompt(), "line - first point:");
        b.run(&["", "help", ""]);
        assert_eq!(b.c.prompt(), "line - first point:", "help is not what gets repeated");
    }

    #[test]
    fn zoom_extents_window_and_factor() {
        let mut b = Bench::new();
        b.run(&["zoom e"]);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing is drawn yet.");
        assert_eq!(b.v, View::initial(800.0, 600.0));

        b.run(&["line 0,0 400,0 400,100", "", "z extents"]);
        assert_eq!(b.v.center, Point::new(200.0, 50.0));
        assert!((b.v.scale - 1.8).abs() < 1e-12);

        b.run(&["zoom 2"]);
        assert!((b.v.scale - 3.6).abs() < 1e-12);
        assert_eq!(b.v.center, Point::new(200.0, 50.0));
        b.run(&["zoom out", "zoom in", "zoom 0.5"]);
        assert!((b.v.scale - 1.8).abs() < 1e-12);

        b.run(&["zoom w 0,0 @80,60"]);
        assert_eq!(b.v.center, Point::new(40.0, 30.0));
        assert!((b.v.scale - 10.0).abs() < 1e-12);
        assert_eq!(b.c.prompt(), "Command:");

        b.run(&["zoom", "window"]);
        b.click(0.0, 0.0);
        assert_eq!(b.c.preview(MOUSE), [rectangle(Point::ORIGIN, MOUSE)]);
        b.click(800.0, 600.0);
        assert!((b.v.scale - 1.0).abs() < 1e-12);

        assert!(b.errors().is_empty());
        b.run(&["zoom 0"]);
        b.run(&["-3"]);
        b.run(&["sideways"]);
        assert_eq!(b.errors().len(), 3);
        assert_eq!(b.c.prompt(), "zoom - extents, window, in, out or a factor:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        assert!((b.v.scale - 1.0).abs() < 1e-12);
    }

    #[test]
    fn zoom_points_do_not_move_the_last_point() {
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0", "zoom w 50,50 90,90", "line @0,5 @5,0"]);
        assert_eq!(b.lines()[1], (10.0, 5.0, 15.0, 5.0));
    }

    #[test]
    fn pan_moves_the_drawing_by_a_distance() {
        let mut b = Bench::new();
        let before = b.v.to_screen(Point::ORIGIN);
        b.run(&["pan 10,-5"]);
        let after = b.v.to_screen(Point::ORIGIN);
        // 4 px per unit: 10 right is 40 px right, 5 down is 20 px down
        assert!((after.0 - before.0 - 40.0).abs() < 1e-9 && (after.1 - before.1 - 20.0).abs() < 1e-9);
        b.run(&["p", "@-10,5"]);
        let back = b.v.to_screen(Point::ORIGIN);
        assert!((back.0 - before.0).abs() < 1e-9 && (back.1 - before.1).abs() < 1e-9);
        b.run(&["pan"]);
        b.click(3.0, 3.0); // a click is not a distance
        assert_eq!(b.c.prompt(), "pan - move the drawing by dx,dy:");
    }

    #[test]
    fn snapshot_and_quit_are_passed_on() {
        let mut b = Bench::new();
        assert_eq!(b.run(&["snapshot out/a.png"]), [Effect::Snapshot("out/a.png".into())]);
        assert_eq!(b.run(&["shot", "b"]), [Effect::Snapshot("b.png".into())]);
        assert_eq!(b.run(&["shot C.PNG quit"]), [Effect::Snapshot("C.PNG".into()), Effect::Quit]);
        assert_eq!(b.run(&["line 0,0 1,1 exit"]), [Effect::Quit]);
        assert_eq!(b.lines().len(), 1);
    }

    #[test]
    fn help_lists_the_commands() {
        let mut b = Bench::new();
        b.run(&["help"]);
        assert!(b.c.log.iter().any(|l| l.kind == LogKind::Info && l.text.contains("line (l)")));
        for name in [
            "line", "polyline", "rectangle", "circle", "arc", "list", "select", "move", "copy", "delete", "osnap", "snap", "ortho", "polar",
            "zoom", "pan", "snapshot", "help", "quit",
        ] {
            assert!(lookup(name).is_some());
            assert!(b.c.log.iter().any(|l| l.text.contains(name)), "help does not mention {name}");
        }
        for snap in Mode::ALL {
            assert!(b.c.log.iter().any(|l| l.text.contains(snap.name())), "help does not mention {}", snap.name());
        }
        // help fills the six rows of the panel and no more (the line that asked for it scrolls
        // off), and no line needs wrapping in the default window, 104 characters wide
        assert_eq!(b.c.log.len(), 7);
        assert!(b.c.log.iter().all(|l| l.text.chars().count() <= 104));
    }
    #[test]
    fn circle_by_center_and_radius_or_diameter() {
        let mut b = Bench::new();
        b.run(&["circle 10,20 5", "c 0,0 d 30", "circle", "1,1", "D", "7"]);
        assert_eq!(
            b.d.entities,
            [
                Entity::Circle { center: p(10.0, 20.0), radius: 5.0 },
                Entity::Circle { center: p(0.0, 0.0), radius: 15.0 },
                Entity::Circle { center: p(1.0, 1.0), radius: 3.5 },
            ]
        );
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn circle_size_can_be_a_point() {
        let mut b = Bench::new();
        // a point on the circle, absolute or from the center
        b.run(&["circle 0,0 3,4", "circle 10,10 @5,0", "circle 0,0 d 6,8"]);
        b.run(&["circle"]);
        b.click(100.0, 100.0);
        b.click(100.0, 112.5);
        let radii: Vec<f64> = b
            .d
            .entities
            .iter()
            .map(|e| match e {
                Entity::Circle { radius, .. } => *radius,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(radii, [5.0, 5.0, 5.0, 12.5]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(10.0, 10.0), radius: 5.0 });
        assert_eq!(b.c.log.last().unwrap().text, "circle - radius (or d for diameter): 100,112.5");
    }

    #[test]
    fn circle_prompts_and_previews() {
        let mut b = Bench::new();
        b.run(&["circle"]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        assert_eq!(b.c.preview(MOUSE), []);
        b.run(&["0,0"]);
        assert_eq!(b.c.prompt(), "circle - radius (or d for diameter):");
        assert_eq!(b.c.anchor(), Some(Point::ORIGIN));
        // the circle through the mouse, and the radius as a line
        assert_eq!(
            b.c.preview(MOUSE),
            [Entity::Circle { center: Point::ORIGIN, radius: 50.0 }, Entity::Line { a: Point::ORIGIN, b: MOUSE }]
        );
        b.run(&["d"]);
        assert_eq!(b.c.prompt(), "circle - diameter:");
        assert_eq!(b.c.preview(MOUSE)[0], Entity::Circle { center: Point::ORIGIN, radius: 25.0 });
    }

    #[test]
    fn a_circle_with_no_size_is_refused_and_nothing_is_drawn() {
        let mut b = Bench::new();
        b.run(&["circle 5,5 0"]);
        assert_eq!(b.errors(), ["The radius must be more than zero; no circle drawn."]);
        assert_eq!(b.c.prompt(), "circle - radius (or d for diameter):", "it keeps asking");
        b.run(&["-3"]);
        b.run(&["5,5"]); // the center itself
        b.run(&["@0,0"]);
        b.click(5.0, 5.0);
        b.run(&["1e999"]);
        b.run(&["big"]);
        assert_eq!(b.errors().len(), 7);
        assert_eq!(b.errors()[5], "\"1e999\" is not a radius. Type a number such as 12.5, d for diameter, or a point on the circle.");
        b.run(&["d 0"]);
        assert_eq!(b.errors()[7], "The diameter must be more than zero; no circle drawn.");
        b.run(&["-2"]);
        assert_eq!(b.errors().len(), 9);
        assert!(b.d.entities.is_empty(), "{:?}", b.d.entities);
        // a real size is still accepted afterwards
        b.run(&["8"]);
        assert_eq!(b.d.entities, [Entity::Circle { center: p(5.0, 5.0), radius: 4.0 }]);
    }

    #[test]
    fn circle_through_three_points() {
        let mut b = Bench::new();
        b.run(&["circle 3p 10,0 0,10 -10,0"]);
        assert_eq!(b.d.entities, [Entity::Circle { center: Point::ORIGIN, radius: 10.0 }]);
        // the points clicked below are taken as they are; snapping has tests of its own
        b.c.osnap_on = false;
        b.run(&["circle", "3P"]);
        assert_eq!(b.c.prompt(), "circle 3p - first point:");
        b.click(1.0, 1.0);
        assert_eq!(b.c.prompt(), "circle 3p - second point:");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: p(1.0, 1.0), b: MOUSE }]);
        b.run(&["@3,0"]);
        assert_eq!(b.c.prompt(), "circle 3p - third point:");
        // the circle that a click at the mouse would make
        assert_eq!(b.c.preview(p(1.0, 5.0)), [Entity::Circle { center: p(2.5, 3.0), radius: 2.5 }]);
        // with the mouse in line with the two points there is no circle to show
        assert_eq!(
            b.c.preview(p(9.0, 1.0)),
            [Entity::Line { a: p(1.0, 1.0), b: p(4.0, 1.0) }, Entity::Line { a: p(4.0, 1.0), b: p(9.0, 1.0) }]
        );
        b.click(1.0, 5.0);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(2.5, 3.0), radius: 2.5 });
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn three_points_in_a_line_are_refused_and_nothing_is_drawn() {
        let mut b = Bench::new();
        b.run(&["circle 3p 0,0 5,5 10,10"]);
        assert_eq!(b.errors(), ["Those three points are in a line; no circle goes through them."]);
        assert_eq!(b.c.prompt(), "circle 3p - third point:", "it asks for the third point again");
        b.run(&["-7,-7"]);
        b.click(2.5, 2.5);
        assert_eq!(b.errors().len(), 3);
        b.run(&["5,5"]); // one of the points already given
        b.run(&["0,0"]);
        assert_eq!(b.errors()[3], "That point has been given already; pick a different one.");
        assert_eq!(b.errors().len(), 5);
        assert!(b.d.entities.is_empty());
        b.run(&["10,0"]);
        assert_eq!(b.d.entities, [Entity::Circle { center: p(5.0, 0.0), radius: 5.0 }]);

        let mut b = Bench::new();
        b.run(&["arc 0,0 50,0 100,0"]);
        assert_eq!(b.errors(), ["Those three points are in a line; no arc goes through them."]);
        assert_eq!(b.c.prompt(), "arc - end point:");
        b.run(&["arc 1,1 1,1"]);
        assert_eq!(b.errors().len(), 2);
        assert_eq!(b.c.prompt(), "arc - second point (or e for end, then a radius):");
        assert!(b.d.entities.is_empty());
        // @ still starts from the last point that was accepted
        b.run(&["@1,0 @0,1"]);
        match b.d.entities[..] {
            [Entity::Arc { center, start, end, .. }] => assert_eq!((center, start, end), (p(1.5, 1.5), 225.0, 45.0)),
            _ => panic!("{:?}", b.d.entities),
        }
    }

    #[test]
    fn arc_through_three_points() {
        let mut b = Bench::new();
        b.run(&["arc 10,0 0,10 -10,0"]);
        assert_eq!(b.d.entities, [Entity::Arc { center: Point::ORIGIN, radius: 10.0, start: 0.0, end: 180.0 }]);
        // picked the other way round it is the same arc
        b.run(&["a"]);
        assert_eq!(b.c.prompt(), "arc - start point (or c for center):");
        b.click(-10.0, 0.0);
        assert_eq!(b.c.prompt(), "arc - second point (or e for end, then a radius):");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: p(-10.0, 0.0), b: MOUSE }]);
        b.click(0.0, 10.0);
        assert_eq!(b.c.prompt(), "arc - end point:");
        assert_eq!(
            b.c.preview(p(10.0, 0.0)),
            [Entity::Arc { center: Point::ORIGIN, radius: 10.0, start: 0.0, end: 180.0 }]
        );
        b.click(10.0, 0.0);
        assert_eq!(b.d.entities[1], b.d.entities[0]);
        // through the bottom instead
        b.run(&["arc 10,0 0,-10 -10,0"]);
        assert_eq!(b.d.entities[2], Entity::Arc { center: Point::ORIGIN, radius: 10.0, start: 180.0, end: 0.0 });
        assert!(b.errors().is_empty());
    }

    #[test]
    fn arc_by_center_start_and_end_runs_counterclockwise() {
        let mut b = Bench::new();
        // the end point only gives the direction; the radius comes from the start
        b.run(&["arc c 0,0 10,0 0,5"]);
        assert_eq!(b.d.entities, [Entity::Arc { center: Point::ORIGIN, radius: 10.0, start: 0.0, end: 90.0 }]);
        // the same two points the other way round give the other three quarters
        b.run(&["arc center 0,0 0,10 10,0"]);
        assert_eq!(b.d.entities[1], Entity::Arc { center: Point::ORIGIN, radius: 10.0, start: 90.0, end: 0.0 });
        // a half circle on the right of 80,30, as at the end of a slot
        b.run(&["arc", "c", "80,30", "@0,-8", "@0,16"]);
        assert_eq!(b.d.entities[2], Entity::Arc { center: p(80.0, 30.0), radius: 8.0, start: 270.0, end: 90.0 });
        assert!(b.errors().is_empty());

        b.run(&["arc", "c"]);
        assert_eq!(b.c.prompt(), "arc - center point:");
        b.click(0.0, 0.0);
        assert_eq!(b.c.prompt(), "arc - start point:");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: Point::ORIGIN, b: MOUSE }]);
        b.click(0.0, -20.0);
        assert_eq!(b.c.prompt(), "arc - end point (counterclockwise from the start):");
        assert_eq!(b.c.anchor(), Some(Point::ORIGIN));
        assert_eq!(
            b.c.preview(p(7.0, 7.0)),
            [
                Entity::Line { a: Point::ORIGIN, b: p(7.0, 7.0) },
                Entity::Arc { center: Point::ORIGIN, radius: 20.0, start: 270.0, end: 45.0 },
            ]
        );
        b.click(7.0, 7.0);
        assert_eq!(b.d.entities.len(), 4);
    }

    #[test]
    fn an_arc_with_no_radius_or_no_turn_is_refused() {
        let mut b = Bench::new();
        b.run(&["arc c 5,5 5,5"]);
        assert_eq!(b.errors(), ["That point is the center; the arc would have no radius."]);
        assert_eq!(b.c.prompt(), "arc - start point:");
        b.run(&["@10,0"]);
        b.run(&["5,5"]);
        assert_eq!(b.errors()[1], "That point is the center, so it gives no direction for the end of the arc.");
        b.run(&["25,5"]);
        assert_eq!(b.errors()[2], "The end is in the same direction as the start. For a full circle use circle.");
        assert_eq!(b.c.prompt(), "arc - end point (counterclockwise from the start):");
        assert_eq!(b.c.preview(p(25.0, 5.0)), [Entity::Line { a: p(5.0, 5.0), b: p(25.0, 5.0) }], "no arc to show");
        assert!(b.d.entities.is_empty());
        b.run(&["5,6"]);
        assert_eq!(b.d.entities, [Entity::Arc { center: p(5.0, 5.0), radius: 10.0, start: 0.0, end: 90.0 }]);
    }

    #[test]
    fn rectangle_from_two_corners_is_one_closed_polyline() {
        let mut b = Bench::new();
        b.run(&["rectangle 10,10 @40,20"]);
        let want = Entity::straight(vec![p(10.0, 10.0), p(50.0, 10.0), p(50.0, 30.0), p(10.0, 30.0)], true);
        assert_eq!(b.d.entities, [want.clone()]);
        // absolute other corner, and corners given in any order
        b.run(&["rect 50,30 10,10"]);
        assert_eq!(b.d.entities[1].bounds(), want.bounds());
        b.run(&["rec"]);
        assert_eq!(b.c.prompt(), "rectangle - first corner:");
        b.click(0.0, 0.0);
        assert_eq!(b.c.prompt(), "rectangle - other corner:");
        assert_eq!(b.c.preview(MOUSE), [rectangle(Point::ORIGIN, MOUSE)]);
        b.click(-5.0, 8.0);
        assert_eq!(
            b.d.entities[2],
            Entity::straight(vec![p(0.0, 0.0), p(-5.0, 0.0), p(-5.0, 8.0), p(0.0, 8.0)], true)
        );
        assert_eq!(b.d.entities.len(), 3);
        assert!(b.errors().is_empty());
    }

    #[test]
    fn a_rectangle_with_no_width_or_height_is_refused() {
        let mut b = Bench::new();
        b.run(&["rect 10,10 @0,20"]);
        assert_eq!(b.errors(), ["A rectangle needs a width and a height; that corner is level with the first."]);
        assert_eq!(b.c.prompt(), "rectangle - other corner:");
        b.run(&["@30,0"]);
        b.run(&["10,10"]);
        b.click(10.0, 10.0);
        assert_eq!(b.errors().len(), 4);
        assert!(b.d.entities.is_empty());
        // @ is still measured from the first corner
        b.run(&["@30,20"]);
        assert_eq!(b.d.entities[0].bounds(), Bounds::of(p(10.0, 10.0), p(40.0, 30.0)));
    }

    #[test]
    fn polyline_is_one_object_however_many_points() {
        let mut b = Bench::new();
        b.run(&["polyline 0,0 10,0"]);
        assert_eq!(b.d.entities, [Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0)], false)]);
        b.run(&["@0,10"]);
        b.click(5.0, 15.0);
        assert_eq!(b.d.entities.len(), 1);
        assert_eq!(b.c.prompt(), "polyline - next point (or a for arc, close, undo):");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: p(5.0, 15.0), b: MOUSE }]);
        b.run(&[""]);
        let open = Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(5.0, 15.0)], false);
        assert_eq!(b.d.entities, [open.clone()]);
        assert_eq!(b.c.prompt(), "Command:");

        // close joins back to the start and ends the command
        b.run(&["pl 0,0 10,0 10,10 close"]);
        assert_eq!(b.d.entities[1], Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], true));
        assert_eq!(b.c.prompt(), "Command:");
        // coming back to the first point by hand and then closing does not double it
        b.run(&["pline 0,0 10,0 10,10 0,0 c"]);
        assert_eq!(b.d.entities[2], b.d.entities[1]);
        assert_eq!(b.d.entities.len(), 3);
        assert_eq!(b.d.entities[0], open, "earlier polylines are not disturbed");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn polyline_leaves_nothing_behind_unless_it_has_two_points() {
        let mut b = Bench::new();
        b.run(&["pl 3,3", ""]);
        assert!(b.d.entities.is_empty());
        b.run(&["pl 3,3"]);
        b.c.cancel();
        assert!(b.d.entities.is_empty());
        b.run(&["pl 3,3 3,3"]);
        assert_eq!(b.errors(), ["That is the point this side starts from; nothing drawn."]);
        b.run(&["4,3 c"]);
        assert_eq!(b.errors()[1], "Close needs at least two sides that enclose something.");
        b.run(&["3,3 c"]);
        assert_eq!(b.errors().len(), 3, "there and back is not an outline");
        b.run(&["u", "u", "u"]);
        assert!(b.d.entities.is_empty(), "undo back to nothing removes it");
        assert_eq!(b.c.prompt(), "polyline - first point:");
        b.run(&["u"]);
        assert_eq!(b.errors()[3], "Nothing to undo.");
    }

    #[test]
    fn polyline_undo_and_takeover_keep_the_drawing_straight() {
        let mut b = Bench::new();
        // a finished polyline, then a new one starting on the same points
        b.run(&["pl 0,0 10,0", ""]);
        b.run(&["pl 0,0"]);
        assert_eq!(b.d.entities.len(), 1, "the first polyline is still there");
        b.run(&["10,0 10,10"]);
        assert_eq!(b.d.entities.len(), 2);
        b.run(&["u", "u"]);
        assert_eq!(b.d.entities, [Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0)], false)]);
        b.run(&["@0,7 @7,0"]);
        assert_eq!(b.d.entities[1], Entity::straight(vec![p(0.0, 0.0), p(0.0, 7.0), p(7.0, 7.0)], false));
        // another command takes over; Escape keeps what was drawn
        b.run(&["circle 1,1 1"]);
        assert_eq!(b.d.entities.len(), 3);
        b.run(&["pl 20,0 30,0 30,5"]);
        b.c.cancel();
        assert_eq!(b.d.entities.len(), 4);
        assert_eq!(b.d.entities[3], Entity::straight(vec![p(20.0, 0.0), p(30.0, 0.0), p(30.0, 5.0)], false));
        assert!(b.errors().is_empty());
    }

    #[test]
    fn at_sign_follows_the_last_point_given_to_any_drawing_command() {
        let mut b = Bench::new();
        // a typed radius leaves the center as the last point
        b.run(&["circle 100,50 20", "circle @40,0 5"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(140.0, 50.0), radius: 5.0 });
        // a rectangle leaves its second corner
        b.run(&["rect 0,0 @10,5", "line @0,0 @5,0", ""]);
        assert_eq!(b.lines(), [(10.0, 5.0, 15.0, 5.0)]);
        // an arc leaves its end point, a closed polyline its start
        b.run(&["arc 0,0 5,5 10,0", "circle @0,0 1"]);
        assert_eq!(b.d.entities[5], Entity::Circle { center: p(10.0, 0.0), radius: 1.0 });
        b.run(&["pl 1,1 2,1 2,2 c", "circle @0,0 1"]);
        assert_eq!(b.d.entities[7], Entity::Circle { center: p(1.0, 1.0), radius: 1.0 });
    }

    #[test]
    fn the_same_letter_can_be_an_option_or_a_command() {
        let mut b = Bench::new();
        // c closes inside line and polyline, starts circle at the prompt, picks center in arc
        b.run(&["line 0,0 5,0 5,5 c", "c 0,0 1", "arc c 0,0 1,0 0,1", "pl 0,0 5,0 5,5 c"]);
        assert_eq!(b.lines().len(), 3);
        assert!(matches!(b.d.entities[3], Entity::Circle { .. }));
        assert!(matches!(b.d.entities[4], Entity::Arc { .. }));
        assert!(matches!(b.d.entities[5], Entity::Polyline { closed: true, .. }));
        // Enter repeats the last drawing command
        b.run(&["circle 0,0 2", "", "9,9 3"]);
        assert_eq!(b.d.entities[7], Entity::Circle { center: p(9.0, 9.0), radius: 3.0 });
        assert!(b.errors().is_empty());
    }
    fn v(x: f64, y: f64, bulge: f64) -> Vertex {
        Vertex { p: p(x, y), bulge }
    }

    #[test]
    fn circle_on_a_diameter_between_two_points() {
        let mut b = Bench::new();
        b.run(&["circle 2p 0,0 10,0"]);
        assert_eq!(b.d.entities, [Entity::Circle { center: p(5.0, 0.0), radius: 5.0 }]);
        // the points clicked below are taken as they are; snapping has tests of its own
        b.c.osnap_on = false;
        b.run(&["circle", "2P"]);
        assert_eq!(b.c.prompt(), "circle 2p - first end of the diameter:");
        assert_eq!(b.c.preview(MOUSE), []);
        b.click(1.0, 1.0);
        assert_eq!(b.c.prompt(), "circle 2p - other end of the diameter:");
        assert_eq!(b.c.anchor(), Some(p(1.0, 1.0)));
        // the circle a click at the mouse would make, and its diameter
        assert_eq!(
            b.c.preview(p(7.0, 9.0)),
            [Entity::Circle { center: p(4.0, 5.0), radius: 5.0 }, Entity::Line { a: p(1.0, 1.0), b: p(7.0, 9.0) }]
        );
        b.run(&["@6,8"]);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(4.0, 5.0), radius: 5.0 });
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());

        // the same point twice is no diameter
        b.run(&["circle 2p 3,3 3,3"]);
        b.click(3.0, 3.0);
        b.run(&["@0,0"]);
        assert_eq!(b.errors(), [GIVEN_ALREADY; 3]);
        assert_eq!(b.c.prompt(), "circle 2p - other end of the diameter:");
        assert_eq!(b.d.entities.len(), 2);
        b.run(&["3,7"]);
        assert_eq!(b.d.entities[2], Entity::Circle { center: p(3.0, 5.0), radius: 2.0 });
    }

    #[test]
    fn arc_by_start_end_and_radius() {
        let mut b = Bench::new();
        // the right-hand end of a slot: up 16 with radius 8 is half a circle
        b.run(&["arc 150,17 e 150,33 8"]);
        assert_eq!(b.d.entities, [Entity::Arc { center: p(150.0, 25.0), radius: 8.0, start: 270.0, end: 90.0 }]);
        // counterclockwise from start to end: the short way, centre to the left of the way there
        b.run(&["arc", "0,0", "end", "8,0", "5"]);
        assert_eq!(b.d.entities[1].bounds().min, p(0.0, -2.0));
        // a negative radius goes the long way round, over the top of 4,-3
        b.run(&["arc 0,0 e 8,0 -5"]);
        assert_eq!(b.d.entities[2].bounds(), Bounds::of(p(-1.0, -8.0), p(9.0, 0.0)));
        // the radius can be picked: as far as the point is from the end
        b.run(&["arc 0,0 e 8,0"]);
        b.click(8.0, 5.0);
        assert_eq!(b.d.entities[3], b.d.entities[1]);
        b.run(&["arc 0,0 e 8,0 @3,4"]);
        assert_eq!(b.d.entities[4], b.d.entities[1]);
        assert!(b.errors().is_empty());
        assert_eq!(b.c.prompt(), "Command:");
    }

    #[test]
    fn arc_by_radius_prompts_and_previews() {
        let mut b = Bench::new();
        b.run(&["arc 0,0"]);
        assert_eq!(b.c.prompt(), "arc - second point (or e for end, then a radius):");
        b.run(&["e"]);
        assert_eq!(b.c.prompt(), "arc - end point:");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: Point::ORIGIN, b: MOUSE }]);
        assert_eq!(b.c.anchor(), Some(Point::ORIGIN));
        b.click(30.0, 0.0);
        assert_eq!(b.c.prompt(), "arc - radius (negative for the long way round):");
        assert_eq!(b.c.anchor(), Some(p(30.0, 0.0)));
        // the mouse 15 from the end: the half circle, and the radius as a line
        assert_eq!(
            b.c.preview(p(30.0, 15.0)),
            [
                Entity::Arc { center: p(15.0, 0.0), radius: 15.0, start: 180.0, end: 0.0 },
                Entity::Line { a: p(30.0, 0.0), b: p(30.0, 15.0) },
            ]
        );
        // closer than that no arc reaches: just the two ends and the radius line
        assert_eq!(
            b.c.preview(p(30.0, 10.0)),
            [Entity::Line { a: Point::ORIGIN, b: p(30.0, 0.0) }, Entity::Line { a: p(30.0, 0.0), b: p(30.0, 10.0) }]
        );
    }

    #[test]
    fn a_radius_too_small_to_reach_is_refused_and_nothing_is_drawn() {
        let mut b = Bench::new();
        b.run(&["arc 0,0 e 30,0 5"]);
        assert_eq!(
            b.errors(),
            ["A radius of 5 cannot reach between points 30 apart; it needs at least 15."]
        );
        assert_eq!(b.c.prompt(), "arc - radius (negative for the long way round):", "it keeps asking");
        b.run(&["14.999"]);
        b.run(&["-5"]);
        b.run(&["0"]);
        b.click(30.0, 0.0); // the end itself: no radius at all
        b.click(30.0, 9.0);
        b.run(&["wide"]);
        assert_eq!(b.errors().len(), 7);
        assert_eq!(b.errors()[3], "A radius of 0 cannot reach between points 30 apart; it needs at least 15.");
        assert!(b.errors()[6].starts_with("\"wide\" is not a radius."));
        assert!(b.d.entities.is_empty(), "{:?}", b.d.entities);
        // exactly half the distance just reaches, as a half circle
        b.run(&["15"]);
        assert_eq!(b.d.entities, [Entity::Arc { center: p(15.0, 0.0), radius: 15.0, start: 180.0, end: 0.0 }]);
        assert_eq!(b.c.prompt(), "Command:");

        // the end cannot be the start
        let mut b = Bench::new();
        b.run(&["arc 4,4 e 4,4"]);
        assert_eq!(b.errors(), [GIVEN_ALREADY]);
        assert_eq!(b.c.prompt(), "arc - end point:");
        assert!(b.d.entities.is_empty());
    }

    #[test]
    fn a_slot_is_one_closed_polyline_of_lines_and_arcs() {
        let slot = Entity::Polyline {
            verts: vec![v(90.0, 17.0, 0.0), v(150.0, 17.0, 1.0), v(150.0, 33.0, 0.0), v(90.0, 33.0, 1.0)],
            closed: true,
        };
        let mut b = Bench::new();
        b.run(&["polyline 90,17 @60,0 a @0,16 l @-60,0 a close"]);
        assert_eq!(b.d.entities, [slot.clone()]);
        assert_eq!(b.c.prompt(), "Command:");
        // word by word, with the prompts
        b.run(&["pl", "90,17", "150,17"]);
        assert_eq!(b.c.prompt(), "polyline - next point (or a for arc, close, undo):");
        b.run(&["arc"]);
        assert_eq!(b.c.prompt(), "polyline arc - end point (or s for second point, l for line, close, undo):");
        b.click(150.0, 33.0);
        b.run(&["line"]);
        assert_eq!(b.c.prompt(), "polyline - next point (or a for arc, close, undo):");
        b.click(90.0, 33.0);
        b.run(&["a"]);
        // coming back to the first point and then closing is the same outline
        b.run(&["90,17", "c"]);
        assert_eq!(b.d.entities, [slot.clone(), slot.clone()]);
        assert_eq!(
            slot.sides()[1..],
            [
                Entity::Arc { center: p(150.0, 25.0), radius: 8.0, start: 270.0, end: 90.0 },
                Entity::Line { a: p(150.0, 33.0), b: p(90.0, 33.0) },
                Entity::Arc { center: p(90.0, 25.0), radius: 8.0, start: 90.0, end: 270.0 },
            ]
        );
        assert!(b.errors().is_empty());
        // @ after an arc side starts from where it ended; after close, from the first point
        b.run(&["circle @0,0 1"]);
        assert_eq!(b.d.entities[2], Entity::Circle { center: p(90.0, 17.0), radius: 1.0 });
    }

    #[test]
    fn polyline_arcs_follow_on_from_the_side_before() {
        let mut b = Bench::new();
        // each arc leaves the way the last side arrived: an S of two half circles
        b.run(&["pl 0,0 10,0 a 10,10 10,20", ""]);
        assert_eq!(
            b.d.entities,
            [Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, 1.0), v(10.0, 10.0, -1.0), v(10.0, 20.0, 0.0)], closed: false }]
        );
        // a point straight ahead in arc mode is a straight side
        b.run(&["pl 0,0 10,0 a 20,0", ""]);
        assert_eq!(b.d.entities[1], Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(20.0, 0.0)], false));
        assert!(b.errors().is_empty());
    }

    #[test]
    fn polyline_arc_through_a_point_on_it() {
        let mut b = Bench::new();
        // the first side has nothing to follow on from, so the arc is given by a point on it
        b.run(&["pl 0,0 a"]);
        assert_eq!(b.c.prompt(), "polyline arc - a point on the arc (or l for line, undo):");
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: Point::ORIGIN, b: MOUSE }]);
        b.run(&["5,5"]);
        assert_eq!(b.c.prompt(), "polyline arc - end point (or close, undo):");
        assert_eq!(b.c.anchor(), Some(p(5.0, 5.0)));
        assert!(b.d.entities.is_empty(), "nothing is drawn until the arc has its end");
        assert_eq!(
            b.c.preview(p(10.0, 0.0)),
            [Entity::Arc { center: p(5.0, 0.0), radius: 5.0, start: 0.0, end: 180.0 }]
        );
        // in line with the two points there is no arc to show yet
        assert_eq!(
            b.c.preview(p(10.0, 10.0)),
            [Entity::Line { a: Point::ORIGIN, b: p(5.0, 5.0) }, Entity::Line { a: p(5.0, 5.0), b: p(10.0, 10.0) }]
        );
        b.run(&["10,0"]);
        assert_eq!(b.d.entities, [Entity::Polyline { verts: vec![v(0.0, 0.0, -1.0), v(10.0, 0.0, 0.0)], closed: false }]);
        // after that, arcs follow on; s asks for a point on the arc again
        assert_eq!(b.c.prompt(), "polyline arc - end point (or s for second point, l for line, close, undo):");
        b.run(&["s", "15,5", "20,0", ""]);
        assert_eq!(
            b.d.entities,
            [Entity::Polyline { verts: vec![v(0.0, 0.0, -1.0), v(10.0, 0.0, -1.0), v(20.0, 0.0, 0.0)], closed: false }]
        );
        // arc can be asked for before the first point
        b.run(&["pl a 0,0 5,-5 10,0", ""]);
        assert_eq!(b.d.entities[1], Entity::Polyline { verts: vec![v(0.0, 0.0, 1.0), v(10.0, 0.0, 0.0)], closed: false });
        assert!(b.errors().is_empty());
    }

    #[test]
    fn polyline_arc_rubber_band_follows_on_from_the_last_side() {
        let mut b = Bench::new();
        b.run(&["pl 0,0 10,0 a"]);
        assert_eq!(b.c.anchor(), Some(p(10.0, 0.0)));
        // heading right, mouse straight above: half a circle
        assert_eq!(
            b.c.preview(p(10.0, 10.0)),
            [Entity::Arc { center: p(10.0, 5.0), radius: 5.0, start: 270.0, end: 90.0 }]
        );
        // mouse below: the mirror image, which is stored the other way round
        assert_eq!(
            b.c.preview(p(10.0, -10.0)),
            [Entity::Arc { center: p(10.0, -5.0), radius: 5.0, start: 270.0, end: 90.0 }]
        );
        // straight ahead it is a line; straight back there is no arc, only the line to the mouse
        assert_eq!(b.c.preview(p(30.0, 0.0)), [Entity::Line { a: p(10.0, 0.0), b: p(30.0, 0.0) }]);
        assert_eq!(b.c.preview(p(-30.0, 0.0)), [Entity::Line { a: p(10.0, 0.0), b: p(-30.0, 0.0) }]);
        assert_eq!(b.d.entities.len(), 1, "previews draw nothing");
    }

    #[test]
    fn polyline_arcs_that_cannot_exist_are_refused() {
        let mut b = Bench::new();
        b.run(&["pl 0,0 10,0 a -5,0"]);
        assert_eq!(b.errors(), ["That point is straight back along the last side; no arc from here reaches it."]);
        b.run(&["10,0"]);
        assert_eq!(b.errors()[1], "That is the point this side starts from; nothing drawn.");
        b.run(&["close"]);
        assert_eq!(b.errors().len(), 3, "the first point is straight back too");
        b.run(&["s", "10,0"]);
        assert_eq!(b.errors()[3], GIVEN_ALREADY);
        b.run(&["close"]);
        assert_eq!(b.errors()[4], "Give a point on the arc first, or type l for a straight side.");
        b.run(&["20,0", "30,0"]);
        assert_eq!(b.errors()[5], "Those three points are in a line; no arc goes through them.");
        assert_eq!(b.c.prompt(), "polyline arc - end point (or close, undo):", "it keeps asking for the end");
        // through all of that the polyline is still just its first side
        let first_side = Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0)], false);
        assert_eq!(b.d.entities, [first_side.clone()]);
        b.run(&["l", "close"]);
        assert_eq!(b.errors()[6], "Close needs at least two sides that enclose something.");
        assert_eq!(b.d.entities, [first_side]);
        assert_eq!(b.errors().len(), 7);

        let mut b = Bench::new();
        b.run(&["pl 0,0 a close"]);
        assert_eq!(b.errors(), ["Close needs at least two sides that enclose something."]);
        b.run(&["s"]);
        b.run(&["5,5 0,0"]);
        assert_eq!(b.errors()[1], "That is the point this side starts from; nothing drawn.");
        assert!(b.d.entities.is_empty());
        // s is only an option while drawing arcs
        b.run(&["l", "s"]);
        assert!(b.errors()[2].starts_with("\"s\" is not a point"));
    }

    #[test]
    fn two_arcs_can_close_an_outline_of_two_vertices() {
        let mut b = Bench::new();
        // a circle as two half circles: out over the top, back underneath
        b.run(&["pl 0,0 a 5,5 10,0 close"]);
        assert_eq!(b.d.entities, [Entity::Polyline { verts: vec![v(0.0, 0.0, -1.0), v(10.0, 0.0, -1.0)], closed: true }]);
        assert_eq!(b.d.entities[0].bounds(), Bounds::of(p(0.0, -5.0), p(10.0, 5.0)));
        // a D: a straight side and an arc back through a point
        b.run(&["pl 0,0 10,0 a s 5,5 close"]);
        assert_eq!(b.d.entities[1], Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, 1.0)], closed: true });
        // out and back along the very same arc encloses nothing
        b.run(&["pl 0,0 a 5,5 10,0 s 5,5 close"]);
        assert_eq!(b.errors(), ["Close needs at least two sides that enclose something."]);
        assert_eq!(b.d.entities.len(), 3);
        assert_eq!(b.d.entities[2], Entity::Polyline { verts: vec![v(0.0, 0.0, -1.0), v(10.0, 0.0, 0.0)], closed: false });
    }

    #[test]
    fn polyline_undo_steps_back_through_arcs() {
        let mut b = Bench::new();
        b.run(&["pl 0,0 10,0 a 10,10 s 5,15"]);
        assert_eq!(b.c.prompt(), "polyline arc - end point (or close, undo):");
        // first the point on the arc
        b.run(&["u"]);
        assert_eq!(b.c.prompt(), "polyline arc - a point on the arc (or l for line, undo):");
        assert_eq!(b.d.entities, [Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, 1.0), v(10.0, 10.0, 0.0)], closed: false }]);
        // then the arc side: the corner it left goes back to having nothing after it
        b.run(&["u"]);
        assert_eq!(b.d.entities, [Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0)], false)]);
        // @ starts from the corner that is now last
        b.run(&["a", "@0,-10"]);
        assert_eq!(
            b.d.entities,
            [Entity::Polyline { verts: vec![v(0.0, 0.0, 0.0), v(10.0, 0.0, -1.0), v(10.0, -10.0, 0.0)], closed: false }]
        );
        b.run(&["u", "u"]);
        assert!(b.d.entities.is_empty());
        // with one point left there is nothing for an arc to follow on from
        assert_eq!(b.c.prompt(), "polyline arc - a point on the arc (or l for line, undo):");
        b.run(&["u"]);
        assert_eq!(b.c.prompt(), "polyline - first point:");
        b.run(&["u"]);
        assert_eq!(b.errors(), ["Nothing to undo."]);
    }
    fn infos(b: &Bench) -> Vec<&str> {
        b.c.log.iter().filter(|l| l.kind == LogKind::Info).map(|l| l.text.as_str()).collect()
    }

    /// A line, a circle, an arc and a slot, well apart. The view shows 4
    /// pixels per unit, so the 8-pixel pick distance is 2 units.
    fn four_shapes() -> Bench {
        let mut b = Bench::new();
        b.run(&["line 0,0 30,40", "circle 100,0 25", "arc c 0,-50 20,-50 0,-30", "pl 90,17 @60,0 a @0,16 l @-60,0 a close"]);
        assert!(b.errors().is_empty());
        assert_eq!(b.d.entities.len(), 4);
        b.c.log.clear();
        b
    }

    #[test]
    fn list_prints_the_geometry_of_the_object_clicked() {
        let mut b = four_shapes();
        let before = b.d.entities.clone();
        b.run(&["list"]);
        assert_eq!(b.c.prompt(), "list - click an object (or type last, or a point on one):");
        // a click a little off the line still finds it
        b.click(15.5, 19.5);
        assert_eq!(infos(&b), ["object 1 of 4: line from 0,0 to 30,40   length 50   angle 53.130102354\u{b0}   delta 30,40"]);
        assert_eq!(b.c.log[1].text, "list - click an object (or type last, or a point on one): 15.5,19.5");
        // the command goes on asking, so several can be checked in a row
        assert_eq!(b.c.prompt(), "list - click an object (or type last, or a point on one):");
        b.c.log.clear();
        b.click(100.0, 26.0);
        assert_eq!(
            infos(&b),
            ["object 2 of 4: circle   center 100,0   radius 25   diameter 50   circumference 157.079632679   area 1963.495408494"]
        );
        b.c.log.clear();
        b.click(14.0, -36.0);
        assert_eq!(
            infos(&b),
            ["object 3 of 4: arc   center 0,-50   radius 20   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 31.415926536   from 20,-50 to 0,-30"]
        );
        b.c.log.clear();
        // on the round end of the slot
        b.click(158.5, 25.0);
        assert_eq!(
            infos(&b),
            [
                "object 4 of 4: polyline, closed, 4 vertices",
                "  1  90,17    line to 2   length 60   angle 0\u{b0}",
                "  2  150,17   arc to 3   center 150,25   radius 8   270\u{b0} to 90\u{b0} ccw   length 25.132741229   bulge 1",
                "  3  150,33   line to 4   length 60   angle 180\u{b0}",
                "  4  90,33    arc to 1   center 90,25   radius 8   90\u{b0} to 270\u{b0} ccw   length 25.132741229   bulge 1",
                "  total length 170.265482457   area 1161.06192983",
            ]
        );
        assert!(b.errors().is_empty());
        assert_eq!(b.d.entities, before, "looking changes nothing");
        // Enter ends it, and Enter again starts it again
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "list - click an object (or type last, or a point on one):");
        b.c.cancel();
        assert_eq!(b.c.prompt(), "Command:");
    }

    #[test]
    fn list_on_empty_space_says_nothing_there() {
        let mut b = four_shapes();
        b.run(&["list"]);
        // out in the open, in the middle of the circle, in the middle of the slot,
        // off the swept part of the arc, and just out of reach of the line
        for (x, y) in [(-60.0, 60.0), (100.0, 0.0), (120.0, 25.0), (-20.0, -50.0), (17.0, 17.0)] {
            b.c.log.clear();
            b.click(x, y);
            assert_eq!(infos(&b), ["Nothing there."], "at {x},{y}");
            assert_eq!(b.c.prompt(), "list - click an object (or type last, or a point on one):");
        }
        // it is a plain answer, not a mistake
        assert!(b.errors().is_empty());
    }

    #[test]
    fn list_takes_last_and_typed_points() {
        let mut b = four_shapes();
        b.run(&["list last"]);
        assert_eq!(infos(&b)[0], "object 4 of 4: polyline, closed, 4 vertices");
        assert_eq!(infos(&b).len(), 6);
        b.c.log.clear();
        b.run(&["LAST"]);
        assert_eq!(infos(&b).len(), 6);
        b.c.log.clear();
        // a point on an object picks it, as a click there would
        b.run(&["125,0"]);
        assert!(infos(&b)[0].starts_with("object 2 of 4: circle"));
        b.run(&["-200,-200"]);
        assert_eq!(*infos(&b).last().unwrap(), "Nothing there.");
        // several on one line, and @ still measures from the last point drawn (the slot's first corner)
        b.c.log.clear();
        b.run(&["30,40 @0,0"]);
        assert!(infos(&b)[0].starts_with("object 1 of 4: line"));
        assert_eq!(infos(&b)[1], "object 4 of 4: polyline, closed, 4 vertices");
        assert!(b.errors().is_empty());
        // listing leaves that point where it was
        b.run(&["line @10,0 @0,5", ""]);
        assert_eq!(b.lines().last().unwrap(), &(100.0, 17.0, 100.0, 22.0));

        let mut empty = Bench::new();
        empty.run(&["list last"]);
        assert_eq!(infos(&empty), ["Nothing is drawn yet."]);
        empty.run(&["5,5"]);
        assert_eq!(infos(&empty), ["Nothing is drawn yet.", "Nothing there."]);
        assert!(empty.errors().is_empty());
        assert_eq!(empty.c.prompt(), "list - click an object (or type last, or a point on one):");
    }

    #[test]
    fn list_refuses_other_words_and_gives_way_to_other_commands() {
        let mut b = four_shapes();
        b.run(&["li", "first"]);
        assert_eq!(b.errors(), ["\"first\" is not an object. Click one, or type last, or a point on one such as 10,20."]);
        assert_eq!(b.c.prompt(), "list - click an object (or type last, or a point on one):");
        b.run(&["circle"]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        // a click now is the circle's centre, not a pick
        b.click(100.0, 26.0);
        assert_eq!(b.c.prompt(), "circle - radius (or d for diameter):");
        assert!(infos(&b).is_empty());
    }

    #[test]
    fn list_marks_what_a_click_would_pick_and_what_it_listed() {
        let mut b = four_shapes();
        let over_line = Some(p(15.5, 19.5));
        assert_eq!(b.c.marked(over_line, &b.d, &b.v), [0], "at the empty prompt, the one a click would select");
        b.run(&["circle"]);
        assert!(b.c.marked(over_line, &b.d, &b.v).is_empty(), "nothing is marked while a point is asked for");
        b.run(&["list"]);
        assert_eq!(b.c.marked(over_line, &b.d, &b.v), [0]);
        assert!(b.c.marked(Some(p(-60.0, 60.0)), &b.d, &b.v).is_empty());
        assert!(b.c.marked(None, &b.d, &b.v).is_empty());
        b.click(100.0, 26.0);
        assert_eq!(b.c.marked(None, &b.d, &b.v), [1], "the one listed stays marked");
        assert_eq!(b.c.marked(over_line, &b.d, &b.v), [1, 0]);
        // a miss leaves the last one listed marked
        b.click(-60.0, 60.0);
        assert_eq!(b.c.marked(None, &b.d, &b.v), [1]);
        b.run(&["", "line"]);
        assert!(b.c.marked(over_line, &b.d, &b.v).is_empty());
    }

    #[test]
    fn the_pick_distance_is_in_pixels_so_it_follows_the_zoom() {
        let mut b = four_shapes();
        b.run(&["list"]);
        // 1.9 units from the line is inside 8 pixels at 4 pixels per unit ...
        let near = p(15.0 + 1.9 * 0.8, 20.0 - 1.9 * 0.6);
        assert_eq!(b.c.marked(Some(near), &b.d, &b.v), [0]);
        // ... and outside it at 8 pixels per unit
        b.v.zoom_at(400.0, 300.0, 2.0);
        assert!(b.c.marked(Some(near), &b.d, &b.v).is_empty());
        b.click(near.x, near.y);
        assert_eq!(infos(&b), ["Nothing there."]);
        b.c.pick_px = 16.0;
        assert_eq!(b.c.marked(Some(near), &b.d, &b.v), [0]);
    }

    fn echoes(b: &Bench) -> Vec<&str> {
        b.c.log.iter().filter(|l| l.kind == LogKind::Echo).map(|l| l.text.as_str()).collect()
    }

    // The view shows 4 pixels per unit, so the 10 pixels a snap reaches are 2.5 units.

    #[test]
    fn a_click_near_an_end_gives_the_end_itself() {
        let mut b = Bench::new();
        // ends with every digit a number can hold
        b.run(&["line 10.1,20.3 0.30000000000000004,-7.333333333333333", ""]);
        b.c.log.clear();
        b.run(&["line"]);
        b.click(11.9, 21.6);
        b.click(-0.9, -5.6);
        b.run(&[""]);
        let (first, second) = (p(10.1, 20.3), p(0.1 + 0.2, -7.333333333333333));
        assert_eq!(b.d.entities, [Entity::Line { a: first, b: second }, Entity::Line { a: first, b: second }]);
        // the echo names the snap and gives the point in full, not the mouse position
        assert_eq!(
            echoes(&b),
            [
                "Command: line",
                "line - first point: end 10.1,20.3",
                "line - next point: end 0.30000000000000004,-7.333333333333333",
                "line - next point (or undo):"
            ]
        );
        assert!(b.errors().is_empty());
    }

    #[test]
    fn the_snap_distance_is_in_pixels_so_it_follows_the_zoom() {
        let mut b = four_shapes();
        b.run(&["line"]);
        // 3 units from the end of the line at 30,40: 12 pixels, out of reach
        let near = p(33.0, 40.0);
        assert_eq!(b.c.snap_at(near, &b.d, &b.v), None);
        b.click(near.x, near.y);
        assert_eq!(echoes(&b), ["Command: line", "line - first point: 33,40"]);
        // at 2 pixels per unit it is 6 pixels away
        b.v.zoom_at(400.0, 300.0, 0.5);
        assert_eq!(b.c.snap_at(near, &b.d, &b.v), Some(Snap { mode: Mode::End, point: p(30.0, 40.0) }));
        b.click(near.x, near.y);
        b.run(&[""]);
        assert_eq!(b.lines()[1], (33.0, 40.0, 30.0, 40.0));
        // and a bigger reach gets it at any zoom
        b.v.zoom_at(400.0, 300.0, 4.0);
        b.run(&["line"]);
        let above = p(30.0, 43.0);
        assert_eq!(b.c.snap_at(above, &b.d, &b.v), None);
        b.c.snap_px = 30.0;
        assert_eq!(b.c.snap_at(above, &b.d, &b.v).map(|s| s.point), Some(p(30.0, 40.0)));
    }

    #[test]
    fn a_typed_point_is_taken_as_typed_however_near_a_snap_it_is() {
        let mut b = four_shapes();
        b.run(&["line 29.9,40.1 @0.5,0.5", ""]);
        assert_eq!(b.lines()[1], (29.9, 40.1, 29.9 + 0.5, 40.1 + 0.5));
        assert!(infos(&b).is_empty());
    }

    #[test]
    fn a_snap_word_before_a_typed_point_looks_there_for_that_kind_of_point() {
        let mut b = four_shapes();
        // the end and the middle of the line from 0,0 to 30,40, the centre of the circle about 100,0
        // and the top of it
        b.run(&["line end 29,41 mid 16,19 CEN 101,1 nearest 100,26", ""]);
        assert_eq!(b.lines()[1..], [(30.0, 40.0, 15.0, 20.0), (15.0, 20.0, 100.0, 0.0), (100.0, 0.0, 100.0, 25.0)]);
        assert_eq!(infos(&b), ["  end at 30,40", "  mid at 15,20", "  cen at 100,0", "  nea at 100,25"]);
        assert!(b.errors().is_empty());
        // a snap word on a line of its own waits for the point, typed or clicked
        b.run(&["line", "end"]);
        assert_eq!(b.c.armed(), Some("end of"));
        assert_eq!(b.c.prompt(), "line - first point:");
        b.run(&["@1,1"]);
        assert_eq!(b.c.armed(), None);
        b.run(&["cen"]);
        assert_eq!(b.c.armed(), Some("cen of"));
        // pointing at the outline of the circle is enough for its centre
        b.click(125.5, 1.0);
        b.run(&[""]);
        assert_eq!(b.lines()[4], (100.0, 25.0, 100.0, 0.0));
        assert_eq!(*echoes(&b).iter().rev().nth(1).unwrap(), "line - next point: cen 100,0");
    }

    #[test]
    fn intersection_perpendicular_and_tangent_give_exact_points() {
        let mut b = Bench::new();
        b.run(&["line 0,0 60,0", "", "line 20,-10 20,30", "", "circle 100,0 5"]);
        // where the two lines cross; square onto the level line from 40,25; touching the circle from 105,10
        b.run(&["line int 21,1 @0,5", "", "line 40,25 per 39,0.5", "", "line 105,10 tan 104.5,1", ""]);
        assert_eq!(b.lines()[2..], [(20.0, 0.0, 20.0, 5.0), (40.0, 25.0, 40.0, 0.0), (105.0, 10.0, 105.0, 0.0)]);
        // the other tangent from there touches at 97,4: 3-4-5 about the centre
        b.run(&["line 105,10 tan 96.5,4.5", ""]);
        assert_eq!(b.lines()[5], (105.0, 10.0, 97.0, 4.0));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_snap_that_is_not_there_is_refused_and_the_point_is_not_used() {
        let mut b = four_shapes();
        // asked for by name, a click has to find its kind of point within its 10 pixels
        b.run(&["line mid"]);
        b.click(50.0, 50.0);
        assert_eq!(
            b.errors(),
            ["No middle of a line, an arc or a side within 2.5 units (10 pixels at this zoom) of 50,50; the point was not used."]
        );
        assert_eq!(b.d.entities.len(), 4);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert_eq!(b.c.armed(), None, "the snap was for that one point");
        // a click after that is on its own again
        b.click(50.0, 50.0);
        assert_eq!(b.c.anchor(), Some(p(50.0, 50.0)));
        // A typed point is refused only when the drawing has no such point at all. The foot of the
        // perpendicular from 80,10 is past the end of the only line, and a line has no tangent.
        let mut b = Bench::new();
        b.run(&["line 0,0 60,0", "", "line 80,10 per 30,0.5 @1,1"]);
        assert_eq!(b.errors(), ["No object that a line from 80,10 meets squarely anywhere in the drawing; the point was not used."]);
        b.run(&["tan 30,0.5"]);
        assert_eq!(b.errors()[1], "No circle or arc that a line from 80,10 touches anywhere in the drawing; the point was not used.");
        assert_eq!(b.d.entities.len(), 1);
        assert_eq!(b.c.prompt(), "line - next point:", "still asking, and the rest of the line was dropped");
        let mut b = Bench::new();
        b.run(&["line end 0,0"]);
        assert_eq!(b.errors(), ["No end of a line or arc and no corner of a polyline anywhere in the drawing; the point was not used."]);
        assert_eq!(b.c.prompt(), "line - first point:");
    }

    #[test]
    fn a_snap_word_with_a_typed_point_finds_the_nearest_whatever_the_zoom() {
        // from a view where the whole drawing is a dot to one where a pixel is a five-thousandth of a unit
        for scale in [0.001, 4.0, 5000.0] {
            let mut b = four_shapes();
            b.v.scale = scale;
            // Points nowhere near anything, each taken as the first point of a line that is then given
            // up: the end of the line at 30,40; the middle of the arc about 0,-50; of the four
            // centres the slot's at 150,25; the bottom of the circle about 100,0; and of the places
            // where two sides or objects meet, the slot's corner at 150,33.
            let middle = p(0.0, -50.0).polar(20.0, 45.0);
            let asked = [
                ("end 45,55", p(30.0, 40.0)),
                ("mid -40,-40", middle),
                ("cen 300,300", p(150.0, 25.0)),
                ("nea 100,-80", p(100.0, -25.0)),
                ("int 160,40", p(150.0, 33.0)),
            ];
            for (typed, found) in asked {
                b.run(&["line", typed]);
                assert_eq!(b.c.anchor(), Some(found), "{typed} at {scale} pixels per unit");
                b.c.cancel();
            }
            assert!(b.errors().is_empty(), "{scale}: {:?}", b.errors());
            // from 120,60 the foot nearest 130,40 is straight below, on the top of the slot; from 158,60
            // a line touches the slot's right end at 158,25
            b.run(&["line 120,60 per 130,40", "", "line 158,60 tan 170,30", ""]);
            assert_eq!(b.lines()[1..], [(120.0, 60.0, 120.0, 33.0), (158.0, 60.0, 158.0, 25.0)], "at {scale} pixels per unit");
        }
    }

    #[test]
    fn perpendicular_and_tangent_need_a_point_to_come_from() {
        let mut b = four_shapes();
        b.run(&["line per 15,20"]);
        assert_eq!(b.errors(), ["\"per\" needs a point to come from. Give the first point, then per for the next."]);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert_eq!(b.c.armed(), None);
        b.run(&["Tangent"]);
        assert_eq!(b.errors()[1], "\"Tangent\" needs a point to come from. Give the first point, then tan for the next.");
        // with the first point given they are taken
        b.run(&["40,15 per"]);
        assert_eq!(b.c.armed(), Some("per to"));
        b.run(&["tan"]);
        assert_eq!(b.c.armed(), Some("tan to"), "the snap named last is the one used");
        assert_eq!(b.errors().len(), 2);
    }

    #[test]
    fn none_takes_the_next_click_as_it_is() {
        let mut b = four_shapes();
        b.run(&["line none"]);
        assert_eq!(b.c.armed(), Some("no snap"));
        assert_eq!(b.c.snap_at(p(30.5, 40.5), &b.d, &b.v), None);
        b.click(30.5, 40.5);
        // for that one click only
        assert_eq!(b.c.armed(), None);
        b.click(30.5, 40.5);
        b.run(&[""]);
        assert_eq!(b.lines()[1], (30.5, 40.5, 30.0, 40.0));
        // typed after none, a point is taken as typed, as always
        b.run(&["line non 29.5,40.5 @1,1", ""]);
        assert_eq!(b.lines()[2], (29.5, 40.5, 30.5, 41.5));
    }

    #[test]
    fn escape_and_a_new_command_drop_a_snap_that_was_waiting() {
        let mut b = four_shapes();
        b.run(&["line end"]);
        assert_eq!(b.c.armed(), Some("end of"));
        b.c.cancel();
        assert_eq!(b.c.armed(), None);
        b.run(&["line mid", "circle"]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        assert_eq!(b.c.armed(), None);
        b.run(&["nea", ""]);
        assert_eq!(b.c.armed(), None, "Enter ends the command and the snap with it");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn osnap_chooses_the_snaps_that_are_always_on() {
        let mut b = four_shapes();
        assert!(b.c.osnap_on);
        assert_eq!(b.c.osnap, Modes::usual());
        for name in ["osnap", "os"] {
            assert!(lookup(name).is_some());
        }
        b.run(&["osnap"]);
        assert_eq!(infos(&b), ["Object snaps on: end mid cen int"]);
        assert_eq!(b.c.prompt(), "osnap - snaps to keep on (end mid cen int per tan nea), or all, none, on, off:");
        assert_eq!(b.c.anchor(), None);
        // the kinds named replace the ones chosen before; the choice is reported when it is done
        b.run(&["nea END"]);
        assert_eq!(infos(&b).len(), 1);
        b.run(&[""]);
        assert_eq!(infos(&b)[1], "Object snaps on: end nea");
        assert_eq!(b.c.prompt(), "Command:");
        // Enter on the empty prompt repeats the last drawing command, not osnap
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "polyline - first point:");
        // the middle of the line is no longer a snap, a point on the circle now is
        let on_line = b.c.snap_at(p(16.0, 19.0), &b.d, &b.v).unwrap();
        assert_eq!(on_line.mode, Mode::Nearest);
        assert!(on_line.point.dist(p(14.88, 19.84)) < 1e-12, "{on_line:?}");
        assert_eq!(b.c.snap_at(p(126.0, 0.0), &b.d, &b.v), Some(Snap { mode: Mode::Nearest, point: p(125.0, 0.0) }));
        assert_eq!(b.c.snap_at(p(29.0, 41.0), &b.d, &b.v), Some(Snap { mode: Mode::End, point: p(30.0, 40.0) }));

        // off: clicks are taken as they are, but a snap asked for by name still works
        b.run(&["osnap off"]);
        assert_eq!(infos(&b)[2..], ["Object snaps off (chosen: end nea). A snap typed before a point is still used."]);
        assert_eq!(b.c.prompt(), "polyline - first point:", "the command osnap was typed during carries on");
        b.c.cancel();
        b.run(&["line"]);
        assert_eq!(b.c.snap_at(p(29.0, 41.0), &b.d, &b.v), None);
        b.click(29.0, 41.0);
        b.run(&["end"]);
        b.click(29.0, 41.0);
        b.run(&[""]);
        assert_eq!(b.lines()[1], (29.0, 41.0, 30.0, 40.0));
        b.run(&["osnap on"]);
        assert_eq!(*infos(&b).last().unwrap(), "Object snaps on: end nea");
        b.run(&["osnap all"]);
        assert_eq!(*infos(&b).last().unwrap(), "Object snaps on: end mid cen int per tan nea");
        assert_eq!(b.c.osnap, Modes::ALL);
        b.run(&["osnap none"]);
        assert_eq!(*infos(&b).last().unwrap(), "Object snaps: none chosen. A snap typed before a point is still used.");
        b.run(&["line"]);
        assert_eq!(b.c.snap_at(p(29.0, 41.0), &b.d, &b.v), None);
        // naming a kind turns snapping back on; another command ends the choosing
        b.run(&["osnap off", "osnap mid line 1,1"]);
        assert_eq!(*infos(&b).last().unwrap(), "Object snaps on: mid");
        assert!(b.c.osnap_on);
        assert_eq!(b.c.prompt(), "line - next point:");
        assert!(b.errors().is_empty());
        // anything else is a mistake, and osnap keeps asking
        b.run(&["osnap sideways"]);
        assert_eq!(b.errors(), ["\"sideways\" is not a snap. Type any of end mid cen int per tan nea, or all, none, on, off."]);
        assert_eq!(b.c.prompt(), "osnap - snaps to keep on (end mid cen int per tan nea), or all, none, on, off:");
        assert_eq!(b.c.osnap, Modes::only(Mode::Mid));
        // a click while it asks is nothing
        b.click(29.0, 41.0);
        assert_eq!(b.d.entities.len(), 5);
    }

    #[test]
    fn in_arc_end_is_the_commands_own_option_and_endp_the_snap() {
        let mut b = four_shapes();
        // after the start point "end" asks for the other end of the arc, as it always did
        b.run(&["arc 200,0 end 210,0 5"]);
        assert_eq!(b.d.entities[4], Entity::Arc { center: p(205.0, 0.0), radius: 5.0, start: 180.0, end: 0.0 });
        // before the start point it is the snap, and after it endp is
        b.run(&["arc end 29,41"]);
        assert_eq!(b.c.anchor(), Some(p(30.0, 40.0)));
        b.run(&["endp 1,1"]);
        assert_eq!(b.c.anchor(), Some(p(0.0, 0.0)));
        assert_eq!(b.c.prompt(), "arc - end point:");
        // likewise "center" before the start point is arc's own option, and cen the snap
        b.run(&["arc center"]);
        assert_eq!(b.c.prompt(), "arc - center point:");
        b.run(&["center 124,1"]);
        assert_eq!(b.c.anchor(), Some(p(100.0, 0.0)));
        assert!(b.errors().is_empty());
    }

    #[test]
    fn list_and_zoom_take_points_as_they_are() {
        let mut b = four_shapes();
        assert_eq!(b.c.snap_at(p(29.0, 41.0), &b.d, &b.v), None, "nothing is asking for a point");
        b.run(&["list"]);
        assert_eq!(b.c.snap_at(p(29.0, 41.0), &b.d, &b.v), None);
        b.click(29.0, 41.0);
        assert_eq!(echoes(&b)[1], "list - click an object (or type last, or a point on one): 29,41");
        assert!(infos(&b)[0].starts_with("object 1 of 4: line from 0,0 to 30,40"));
        b.run(&["end"]);
        assert_eq!(b.errors(), ["\"end\" is not an object. Click one, or type last, or a point on one such as 10,20."]);
        b.run(&["zoom w"]);
        assert_eq!(b.c.snap_at(p(29.0, 41.0), &b.d, &b.v), None);
        b.click(29.0, 41.0);
        b.click(60.0, 80.0);
        assert_eq!(b.v.center, p(44.5, 60.5));
    }

    #[test]
    fn a_second_click_on_the_point_just_given_is_refused_not_drawn_to() {
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0"]);
        // a slip of the finger a pixel or two away must not leave a line a hair long
        b.click(10.4, 0.3);
        assert_eq!(b.errors(), ["That is the point the line starts from; nothing drawn."]);
        assert_eq!(b.d.entities.len(), 1);
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
    }

    #[test]
    fn a_polyline_can_be_brought_back_onto_its_own_first_point() {
        let mut b = Bench::new();
        b.run(&["pl 0,0 10,0 10,10"]);
        b.click(0.5, 0.5);
        b.run(&["close"]);
        assert_eq!(b.d.entities, [Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], true)]);
        assert!(b.errors().is_empty());
    }

    #[test]
    fn a_line_snapped_onto_the_end_of_an_arc_lists_the_same_point_as_the_arc() {
        let mut b = Bench::new();
        // an arc between typed points: its ends are where its centre, radius and angles put them
        b.run(&["arc 12.7,-3.3 e 55.1,9.9 40", "line end 12.7,-3.3 @5,5", ""]);
        let Entity::Arc { center, radius, start, .. } = b.d.entities[0] else { panic!("{:?}", b.d.entities[0]) };
        let Entity::Line { a, .. } = b.d.entities[1] else { panic!("{:?}", b.d.entities[1]) };
        assert_eq!(a, center.polar(radius, start));
        assert!(a.dist(p(12.7, -3.3)) < 1e-13);
        // and list shows the two as the same text, every digit of it
        let arc = describe(&b.d.entities[0], 1, 2).remove(0);
        let line = describe(&b.d.entities[1], 2, 2).remove(0);
        let end_of_arc = arc.split("   from ").nth(1).and_then(|rest| rest.split(" to ").next()).unwrap();
        let start_of_line = line.strip_prefix("object 2 of 2: line from ").and_then(|rest| rest.split(" to ").next()).unwrap();
        assert_eq!(end_of_arc, start_of_line);
        assert_eq!(infos(&b), [format!("  end at {end_of_arc}")]);
    }

    // Grid snap, ortho and polar tracking. The view shows 4 pixels per unit: its grid is every 10
    // units, and the 10 pixels a guide reaches are 2.5 units.

    #[test]
    fn grid_snap_puts_a_click_on_the_nearest_grid_point() {
        let mut b = Bench::new();
        assert!(!b.c.grid_snap);
        b.run(&["snap"]);
        assert_eq!(infos(&b), ["Grid snap off."]);
        assert_eq!(b.c.prompt(), "snap - on, off, grid for the grid as shown, or a spacing such as 5:");
        b.run(&["5"]);
        assert_eq!(infos(&b)[1], "Grid snap on: a click goes to the nearest point of a grid of 5.");
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["line"]);
        assert_eq!(b.c.aim_at(p(12.4, 7.6), &b.d, &b.v), Aim { point: p(10.0, 10.0), by: By::Grid });
        b.click(12.4, 7.6);
        b.click(33.0, 21.0);
        b.run(&[""]);
        assert_eq!(b.lines(), [(10.0, 10.0, 35.0, 20.0)]);
        assert_eq!(echoes(&b)[3..5], ["line - first point: 10,10", "line - next point: 35,20"]);
        // a typed point is taken as typed
        b.run(&["line 12.4,7.6 @1.1,1.1", ""]);
        assert_eq!(b.lines()[1], (12.4, 7.6, 12.4 + 1.1, 7.6 + 1.1));
        // an object snap in reach comes before the grid: the end at 12.4,7.6, not the grid point 15,10
        b.run(&["line"]);
        assert_eq!(b.c.aim_at(p(11.6, 7.0), &b.d, &b.v), Aim { point: p(12.4, 7.6), by: By::Object(Mode::End) });
        // "none" takes the click as it is, grid or no grid
        b.run(&["none"]);
        assert_eq!(b.c.aim_at(p(11.6, 7.0), &b.d, &b.v), Aim { point: p(11.6, 7.0), by: By::Mouse });
        b.c.cancel();
        // nothing is asking for a point of the drawing: list and zoom window are left alone
        assert_eq!(b.c.aim_at(p(52.0, 52.0), &b.d, &b.v).by, By::Mouse);
        b.run(&["zoom w"]);
        assert_eq!(b.c.aim_at(p(52.0, 52.0), &b.d, &b.v), Aim { point: p(52.0, 52.0), by: By::Mouse });
        b.c.cancel();
    }

    #[test]
    fn grid_snap_follows_the_grid_as_shown_or_a_spacing_of_its_own() {
        let mut b = Bench::new();
        b.run(&["snap grid", "line"]);
        // with its answer on the same line a setting says only how things stand afterwards
        assert_eq!(infos(&b), ["Grid snap on: a click goes to the nearest point of the grid as shown."]);
        assert_eq!(b.c.grid_step, None);
        // 4 pixels per unit shows a grid of 10; 40 pixels per unit a grid of 1; 400 a grid of 0.1
        let at = p(57.26, 44.34);
        assert_eq!(b.c.aim_at(at, &b.d, &b.v).point, p(60.0, 40.0));
        b.v.scale = 40.0;
        assert_eq!(b.c.aim_at(at, &b.d, &b.v).point, p(57.0, 44.0));
        b.v.scale = 400.0;
        assert_eq!(b.c.aim_at(at, &b.d, &b.v).point, p(57.3, 44.3));
        // a spacing of its own holds at any zoom, and its multiples are exact decimals
        b.run(&["snap 0.1"]);
        assert_eq!(b.c.prompt(), "line - first point:", "line carries on");
        for scale in [4.0, 40.0, 400.0] {
            b.v.scale = scale;
            assert_eq!(b.c.aim_at(at, &b.d, &b.v).point, p(57.3, 44.3));
        }
        b.run(&["snap off"]);
        assert_eq!(*infos(&b).last().unwrap(), "Grid snap off.");
        assert_eq!(b.c.aim_at(at, &b.d, &b.v), Aim { point: at, by: By::Mouse });
        // on again keeps the spacing; mistakes are refused and snap keeps asking
        b.run(&["snap on"]);
        assert_eq!(*infos(&b).last().unwrap(), "Grid snap on: a click goes to the nearest point of a grid of 0.1.");
        b.run(&["snap 0"]);
        b.run(&["-2"]);
        b.run(&["sideways"]);
        assert_eq!(
            b.errors(),
            [
                "\"0\" cannot be a grid spacing: it has to be more than zero, with at most 9 decimals.",
                "\"-2\" cannot be a grid spacing: it has to be more than zero, with at most 9 decimals.",
                "\"sideways\" is not a grid snap setting. Type on, off, grid, or a spacing such as 5 or 2.5."
            ]
        );
        assert_eq!(b.c.prompt(), "snap - on, off, grid for the grid as shown, or a spacing such as 5:");
        assert_eq!(b.c.grid_step.map(Step::size), Some(0.1));
    }

    #[test]
    fn ortho_keeps_a_click_level_with_or_upright_from_the_last_point() {
        let mut b = Bench::new();
        b.run(&["ortho"]);
        assert_eq!(infos(&b), ["Ortho off."]);
        assert_eq!(b.c.prompt(), "ortho - on or off:");
        b.run(&["on"]);
        assert_eq!(infos(&b)[1], "Ortho on: from the last point a click goes level or upright.");
        b.run(&["line"]);
        // the first point has nothing to be level with
        b.click(10.3, 20.7);
        // further across than up, then further down than across
        b.click(47.3, 23.9);
        b.click(49.0, -60.0);
        b.run(&[""]);
        assert_eq!(b.lines(), [(10.3, 20.7, 47.3, 20.7), (47.3, 20.7, 47.3, -60.0)]);
        // a typed point goes where it says
        b.run(&["line 0,0 @7,3", ""]);
        assert_eq!(b.lines()[2], (0.0, 0.0, 7.0, 3.0));
        // with the grid snapping too, the free coordinate is a grid line and the other is the last point's
        b.run(&["snap 5", "line 3,3"]);
        assert_eq!(b.c.aim_at(p(17.0, 9.0), &b.d, &b.v), Aim { point: p(15.0, 3.0), by: By::Ortho(0.0) });
        assert_eq!(b.c.aim_at(p(-17.0, 9.0), &b.d, &b.v), Aim { point: p(-15.0, 3.0), by: By::Ortho(180.0) });
        assert_eq!(b.c.aim_at(p(4.0, -17.0), &b.d, &b.v), Aim { point: p(3.0, -15.0), by: By::Ortho(270.0) });
        // an object snap still comes first
        assert_eq!(b.c.aim_at(p(7.5, 3.5), &b.d, &b.v), Aim { point: p(7.0, 3.0), by: By::Object(Mode::End) });
        // the other corner of a rectangle is not held level with the first: that would be no rectangle
        b.run(&["", "rectangle 3,3"]);
        assert_eq!(b.c.aim_at(p(17.0, 9.0), &b.d, &b.v), Aim { point: p(15.0, 10.0), by: By::Grid });
        b.run(&["", "line 3,3"]);
        b.run(&["ortho off"]);
        assert_eq!(*infos(&b).last().unwrap(), "Ortho off.");
        assert_eq!(b.c.aim_at(p(17.0, 9.0), &b.d, &b.v), Aim { point: p(15.0, 10.0), by: By::Grid });
        b.run(&["ortho sideways"]);
        assert_eq!(b.errors(), ["\"sideways\" is not on or off."]);
    }

    #[test]
    fn polar_tracking_puts_a_click_on_the_guide_the_mouse_is_near() {
        let mut b = Bench::new();
        b.run(&["polar"]);
        assert_eq!(infos(&b), ["Polar tracking off (guides every 15\u{b0})."]);
        assert_eq!(b.c.prompt(), "polar - on, off, or the angle between guides such as 15:");
        b.run(&["45"]);
        assert_eq!(infos(&b)[1], "Polar tracking on: a guide every 45\u{b0} from the last point.");
        b.run(&["line 10,20"]);
        // 30 across and 31 up is all but 45 degrees, 0.7 units off that guide
        let aim = b.c.aim_at(p(40.0, 51.0), &b.d, &b.v);
        assert_eq!(aim.by, By::Polar(45.0));
        assert!(aim.point.dist(p(40.5, 50.5)) < 1e-12, "{aim:?}");
        b.click(40.0, 51.0);
        let Entity::Line { a, b: end } = b.d.entities[0] else { panic!() };
        assert_eq!(end.x - a.x, end.y - a.y, "exactly on the diagonal");
        assert_eq!(a.angle_to(end), 45.0);
        // between guides the click is where the mouse is; 2.4 units off one it is on it, 2.6 off it is not
        b.run(&["", "line 10,20"]);
        assert_eq!(b.c.aim_at(p(40.0, 35.0), &b.d, &b.v), Aim { point: p(40.0, 35.0), by: By::Mouse });
        assert_eq!(b.c.aim_at(p(60.0, 22.4), &b.d, &b.v), Aim { point: p(60.0, 20.0), by: By::Polar(0.0) });
        assert_eq!(b.c.aim_at(p(60.0, 22.6), &b.d, &b.v), Aim { point: p(60.0, 22.6), by: By::Mouse });
        assert_eq!(b.c.aim_at(p(8.0, -40.0), &b.d, &b.v), Aim { point: p(10.0, -40.0), by: By::Polar(270.0) });
        // the reach is in pixels: zoomed in to 8 pixels per unit it is 1.25 units
        b.v.zoom_at(400.0, 300.0, 2.0);
        assert_eq!(b.c.aim_at(p(60.0, 22.4), &b.d, &b.v).by, By::Mouse);
        assert_eq!(b.c.aim_at(p(60.0, 21.2), &b.d, &b.v).by, By::Polar(0.0));
        b.v.zoom_at(400.0, 300.0, 0.5);
        // away from a guide the grid has its say; near one the guide does
        b.run(&["snap 5"]);
        assert_eq!(b.c.aim_at(p(41.0, 36.0), &b.d, &b.v), Aim { point: p(40.0, 35.0), by: By::Grid });
        assert_eq!(b.c.aim_at(p(60.0, 22.4), &b.d, &b.v), Aim { point: p(60.0, 20.0), by: By::Polar(0.0) });
        // before the first point there is nothing for a guide to start from
        b.run(&["snap off", "", "line"]);
        assert_eq!(b.c.aim_at(p(60.0, 22.4), &b.d, &b.v).by, By::Mouse);
        // off, and on again with the step it had; a step of its own, refused if it cannot be one
        b.run(&["polar off"]);
        assert_eq!(*infos(&b).last().unwrap(), "Polar tracking off (guides every 45\u{b0}).");
        b.run(&["polar on"]);
        assert_eq!(*infos(&b).last().unwrap(), "Polar tracking on: a guide every 45\u{b0} from the last point.");
        b.run(&["polar 22.5"]);
        assert_eq!(b.c.polar_step.size(), 22.5);
        b.run(&["polar 0"]);
        b.run(&["200"]);
        b.run(&["sideways"]);
        assert_eq!(
            b.errors(),
            [
                "\"0\" cannot be the angle between guides: it has to be more than 0 and at most 180 degrees, with at most 9 decimals.",
                "\"200\" cannot be the angle between guides: it has to be more than 0 and at most 180 degrees, with at most 9 decimals.",
                "\"sideways\" is not a polar tracking setting. Type on, off, or an angle such as 15 or 45."
            ]
        );
        assert_eq!(b.c.polar_step.size(), 22.5);
    }

    #[test]
    fn ortho_and_polar_tracking_turn_each_other_off() {
        let mut b = Bench::new();
        b.run(&["ortho on", "polar 30"]);
        assert!(b.c.polar && !b.c.ortho);
        assert_eq!(
            infos(&b),
            [
                "Ortho on: from the last point a click goes level or upright.",
                "Ortho off.",
                "Polar tracking on: a guide every 30\u{b0} from the last point."
            ]
        );
        b.run(&["ortho on"]);
        assert!(b.c.ortho && !b.c.polar);
        assert_eq!(
            infos(&b)[3..],
            ["Polar tracking off (guides every 30\u{b0}).", "Ortho on: from the last point a click goes level or upright."]
        );
        // turning one off leaves the other as it was
        b.run(&["polar off"]);
        assert!(b.c.ortho && !b.c.polar);
    }

    #[test]
    fn a_length_typed_on_a_polar_guide_lands_exactly_on_its_angle() {
        // what typing the angle gives
        let mut typed = Bench::new();
        typed.run(&["line 10.3,20.7 @50<45 @33.3<165 @7<270", ""]);
        // the same lengths with the mouse 40 out along each guide and half a unit off it
        let mut b = Bench::new();
        b.run(&["polar 15", "line 10.3,20.7"]);
        for (length, guide) in [("50", 45.0), ("33.3", 165.0), ("7", 270.0)] {
            let on_guide = b.c.anchor().unwrap().polar(40.0, guide);
            b.c.pointer = Some(p(on_guide.x + 0.3, on_guide.y + 0.4));
            b.run(&[length]);
        }
        b.run(&[""]);
        assert_eq!(b.d.entities, typed.d.entities);
        assert_eq!(infos(&b)[1..], ["  @50<45", "  @33.3<165", "  @7<270"]);
        assert!(b.errors().is_empty());
        // 50 at 45 degrees is as far across as up, and the line says 45
        let Entity::Line { a, b: end } = b.d.entities[0] else { panic!() };
        assert_eq!(a.angle_to(end), 45.0);
        assert_eq!(end, p(10.3 + 50.0 * std::f64::consts::FRAC_1_SQRT_2, 20.7 + 50.0 * std::f64::consts::FRAC_1_SQRT_2));
        // a length the other way goes back along the guide
        b.run(&["line 0,0"]);
        b.c.pointer = Some(p(30.0, 0.5));
        b.run(&["-12", ""]);
        assert_eq!(b.lines()[3], (0.0, 0.0, -12.0, 0.0));
    }

    #[test]
    fn a_length_typed_with_ortho_on_goes_level_or_upright() {
        let mut b = Bench::new();
        b.run(&["ortho on", "line 10.3,20.7"]);
        b.c.pointer = Some(p(47.0, 26.0));
        b.run(&["25"]);
        b.c.pointer = Some(p(36.0, -90.0));
        b.run(&["12.5"]);
        b.c.pointer = Some(p(-80.0, 9.0));
        b.run(&["0.1", ""]);
        assert_eq!(b.lines(), [(10.3, 20.7, 10.3 + 25.0, 20.7), (10.3 + 25.0, 20.7, 10.3 + 25.0, 20.7 - 12.5), (10.3 + 25.0, 20.7 - 12.5, 10.3 + 25.0 - 0.1, 20.7 - 12.5)]);
        assert_eq!(infos(&b)[1..], ["  @25<0", "  @12.5<270", "  @0.1<180"]);
    }

    #[test]
    fn a_length_typed_away_from_any_guide_goes_towards_the_mouse() {
        let mut b = Bench::new();
        b.run(&["line 10,20"]);
        // the mouse 30 across and 40 up: 25 that way is 15 across and 20 up
        b.c.pointer = Some(p(40.0, 60.0));
        b.run(&["25"]);
        assert_eq!(b.lines(), [(10.0, 20.0, 25.0, 40.0)]);
        assert_eq!(infos(&b), ["  25 towards 40,60, at 53.130102\u{b0}"]);
        // with an object snap under the mouse, towards the snapped point
        b.run(&["", "line 10,-10"]);
        b.c.pointer = Some(p(10.5, 19.2));
        b.run(&["4"]);
        assert_eq!(b.lines()[1], (10.0, -10.0, 10.0, -6.0));
        // a number is a length only where a next point is wanted
        b.run(&["", "line 12"]);
        assert_eq!(b.errors(), ["\"12\" is not a point. Type 10,20 or @5,0 or @50<30, or click."]);
        // with the mouse off the drawing, or on the last point, there is no direction
        b.run(&["0,0"]);
        b.c.pointer = None;
        b.run(&["12"]);
        assert_eq!(
            b.errors()[1],
            "\"12\" is a length, and a length needs the mouse over the drawing to say which way. Or type @12<30 for 30 degrees."
        );
        b.c.pointer = Some(p(0.0, 0.0));
        b.run(&["12"]);
        assert_eq!(b.errors()[2], "The mouse is on the last point, so it gives that length no direction.");
        assert_eq!(b.d.entities.len(), 2);
        assert_eq!(b.c.prompt(), "line - next point:");
        // where a number already means something else it still does: a radius
        b.run(&["circle 0,0"]);
        b.c.pointer = Some(p(30.0, 0.0));
        b.run(&["12"]);
        assert_eq!(b.d.entities[2], Entity::Circle { center: p(0.0, 0.0), radius: 12.0 });
    }

    #[test]
    fn a_setting_typed_during_a_command_leaves_it_to_carry_on() {
        let mut b = Bench::new();
        b.run(&["pl 0,0 10,0 10,10"]);
        let asking = b.c.prompt();
        for setting in ["ortho on", "polar 30", "snap 2.5", "osnap end", "osnap off", "snap off", "polar off"] {
            b.run(&[setting]);
            if setting == "osnap end" {
                b.run(&[""]);
            }
            assert_eq!(b.c.prompt(), asking, "after {setting}");
            assert_eq!(b.c.anchor(), Some(p(10.0, 10.0)), "after {setting}");
        }
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // the polyline is still the one being drawn
        b.run(&["close"]);
        assert_eq!(b.d.entities, [Entity::straight(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], true)]);
        // Enter with no answer, and Escape, go back to the command too
        b.run(&["line 0,0 5,5", "ortho", ""]);
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
        b.run(&["polar"]);
        b.c.cancel();
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
        // one setting after another still goes back to it
        b.run(&["snap", "ortho", "polar", "osnap", ""]);
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
        // a command that is not a setting takes over for good
        b.run(&["snap", "circle 50,50 5"]);
        assert_eq!(b.c.prompt(), "Command:");
        // and from the empty prompt a setting comes back to the empty prompt; Enter does not repeat it
        b.run(&["ortho off"]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
    }

    /// The plate of examples/copy.cmd: outline, bore, two holes whose X is
    /// not a round number, and a slot.
    fn plate() -> Bench {
        let mut b = Bench::new();
        b.run(&[
            "rectangle -60,-40 @120,80",
            "circle 0,0 d 30",
            "circle 28<30 4",
            "circle 28<150 4",
            "polyline -20,-30 @40,0 a @0,10 l @-40,0 a close",
        ]);
        assert!(b.errors().is_empty());
        assert_eq!(b.d.entities.len(), 5);
        b.c.log.clear();
        b
    }

    const SELECT: &str = "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends):";

    #[test]
    fn a_typed_window_takes_what_is_inside_and_a_crossing_what_it_touches() {
        let mut b = plate();
        // the bore, the holes and the slot are inside; the outline is not
        b.run(&["select w -30,-35 30,20"]);
        assert_eq!(b.c.selection(), [1, 2, 3, 4]);
        assert_eq!(infos(&b), ["Window -30,-35 to 30,20: 4 objects inside, 4 added; 4 in the selection."]);
        assert_eq!(b.c.prompt(), SELECT, "select goes on asking");
        // the corners in the other order, the second measured from the first
        b.run(&["none", "w"]);
        assert_eq!(b.c.prompt(), "select window - first corner:");
        b.run(&["30,20"]);
        assert_eq!(b.c.prompt(), "select window - other corner:");
        assert_eq!(b.c.anchor(), Some(p(30.0, 20.0)));
        b.run(&["@-60,-55"]);
        assert_eq!(b.c.selection(), [1, 2, 3, 4]);
        // edges count as inside: the corners of the outline itself take everything
        b.run(&["none", "window -60,-40 60,40"]);
        assert_eq!(b.c.selection(), [0, 1, 2, 3, 4]);
        b.run(&["none", "w -60,-40 59.999,40"]);
        assert_eq!(b.c.selection(), [1, 2, 3, 4]);

        // a crossing box across the right side of the outline touches only that
        b.run(&["none", "c"]);
        assert_eq!(b.c.prompt(), "select crossing - first corner:");
        b.run(&["50,0 70,10"]);
        assert_eq!(b.c.selection(), [0]);
        assert_eq!(*infos(&b).last().unwrap(), "Crossing 50,0 to 70,10: 1 object touched, 1 added; 1 in the selection.");
        // one over the top of the slot and the edge of the bore takes both, and adds to what is selected
        b.run(&["crossing 10,-25 12,5"]);
        assert_eq!(b.c.selection(), [0, 1, 4]);
        assert_eq!(*infos(&b).last().unwrap(), "Crossing 10,-25 to 12,5: 2 objects touched, 2 added; 3 in the selection.");
        // the same box as a window holds nothing whole
        b.run(&["w 10,-25 12,5"]);
        assert_eq!(b.c.selection(), [0, 1, 4]);
        assert_eq!(*infos(&b).last().unwrap(), "Window 10,-25 to 12,5: nothing is wholly inside it.");
        b.run(&["c 200,200 210,210"]);
        assert_eq!(*infos(&b).last().unwrap(), "Crossing 200,200 to 210,210: nothing touches it.");
        // inside the bore, touching nothing: the space inside an outline is not the outline
        b.run(&["c -5,-5 5,5"]);
        assert_eq!(*infos(&b).last().unwrap(), "Crossing -5,-5 to 5,5: nothing touches it.");
        // what is selected already is not counted twice
        b.run(&["c 50,0 70,10"]);
        assert_eq!(*infos(&b).last().unwrap(), "Crossing 50,0 to 70,10: 1 object touched, 0 added; 3 in the selection.");
        assert!(b.errors().is_empty(), "{:?}", b.errors());

        // a box with no size is refused and asked for again
        b.run(&["w 5,5 5,5"]);
        assert_eq!(b.errors(), ["Both corners are the same point."]);
        assert_eq!(b.c.prompt(), "select window - other corner:");
        // Enter leaves the box and then select; the selection stays
        b.run(&[""]);
        assert_eq!(b.c.prompt(), SELECT);
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.c.selection(), [0, 1, 4]);
    }

    #[test]
    fn select_takes_all_last_none_and_r_to_remove() {
        let mut b = plate();
        b.run(&["select all"]);
        assert_eq!(b.c.selection(), [0, 1, 2, 3, 4]);
        // r: what is picked from now on leaves the selection
        b.run(&["r"]);
        assert_eq!(b.c.prompt(), "select, removing - click, drag, or type w, c, all, last, a to add (Enter ends):");
        assert!(b.c.removing());
        b.run(&["w -30,5 30,20", "last"]);
        assert_eq!(b.c.selection(), [0, 1]);
        b.run(&["last"]);
        // a: adding again
        b.run(&["a", "last", "last"]);
        assert_eq!(b.c.prompt(), SELECT);
        assert_eq!(b.c.selection(), [0, 1, 4]);
        b.run(&["remove", "all", "add", "none", "all", "none"]);
        assert!(b.c.selection().is_empty());
        assert_eq!(
            infos(&b),
            [
                "All 5 objects: 5 added; 5 in the selection.",
                "Window -30,5 to 30,20: 2 objects inside, 2 dropped; 3 in the selection.",
                "Object 5 (polyline) dropped; 2 in the selection.",
                "Object 5 (polyline) is not selected, so nothing is dropped; 2 in the selection.",
                "Object 5 (polyline) selected; 3 in the selection.",
                "Object 5 (polyline) is selected already; 3 in the selection.",
                "All 5 objects: 3 dropped; 0 in the selection.",
                "Nothing is selected.",
                "All 5 objects: 5 added; 5 in the selection.",
                "Selection cleared.",
            ]
        );
        assert!(b.errors().is_empty());
        // with nothing drawn there is nothing to take
        let mut empty = Bench::new();
        empty.run(&["select all last 5,5 w 0,0 9,9"]);
        assert_eq!(infos(&empty), ["Nothing is drawn yet.", "Nothing is drawn yet.", "Nothing is drawn yet.", "Window 0,0 to 9,9: nothing is wholly inside it."]);
        assert!(empty.errors().is_empty());
    }

    #[test]
    fn a_typed_point_selects_the_nearest_object_at_any_zoom() {
        for scale in [4.0, 0.001, 50000.0] {
            let mut b = plate();
            b.v.scale = scale;
            // a unit above the bore; on the outline; a long way off, nearest the outline's corner
            b.run(&["select 0,16 60,0 1000,1000 r 0,14"]);
            assert_eq!(b.c.selection(), [0], "at {scale} pixels per unit");
            assert_eq!(
                infos(&b),
                [
                    "Object 2 (circle), 1 from 0,16, selected; 1 in the selection.",
                    "Object 1 (polyline) selected; 2 in the selection.",
                    "Object 1 (polyline), 1343.58 from 1000,1000, is selected already; 2 in the selection.",
                    "Object 2 (circle), 1 from 0,14, dropped; 1 in the selection.",
                ]
            );
        }
        // what is not a way to select is a mistake, and a command name takes over
        let mut b = plate();
        b.run(&["select everything"]);
        assert_eq!(
            b.errors(),
            ["\"everything\" does not select anything. Click or drag, or type w or c and two corners, a point on an object, all, last or none."]
        );
        assert_eq!(b.c.prompt(), SELECT);
        b.run(&["w 0,0", "line"]);
        assert_eq!(b.c.prompt(), "line - first point:");
        // a point given to select does not move the point @ starts from
        b.run(&["5,5", "", "select 60,0 w 0,0 9,9", "line @1,0"]);
        assert_eq!(b.c.anchor(), Some(p(6.0, 5.0)));
    }

    #[test]
    fn the_mouse_picks_one_object_or_a_box_of_them() {
        let mut b = plate();
        assert!(b.c.picks());
        // half a unit off the bore, where a click reaches 2 units
        b.c.pick_at(p(15.5, 0.0), false, &b.d, &b.v);
        b.c.pick_at(p(15.5, 0.0), false, &b.d, &b.v);
        assert_eq!(b.c.selection(), [1]);
        // empty space says nothing at the empty prompt
        b.c.pick_at(p(40.0, 30.0), false, &b.d, &b.v);
        // with Shift, the object leaves the selection
        b.c.pick_at(p(60.5, 20.0), true, &b.d, &b.v);
        b.c.pick_at(p(15.5, 0.0), true, &b.d, &b.v);
        assert!(b.c.selection().is_empty());
        // a box: a window, a crossing, and a crossing that drops
        b.c.pick_box(p(-30.0, -35.0), p(30.0, 20.0), false, false, &b.d);
        b.c.pick_box(p(70.0, 10.0), p(50.0, 0.0), true, false, &b.d);
        b.c.pick_box(p(12.0, 5.0), p(10.0, -25.0), true, true, &b.d);
        assert_eq!(b.c.selection(), [0, 2, 3]);
        assert_eq!(
            infos(&b),
            [
                "Object 2 (circle) selected; 1 in the selection.",
                "Object 2 (circle) is selected already; 1 in the selection.",
                "Object 1 (polyline) is not selected, so nothing is dropped; 1 in the selection.",
                "Object 2 (circle) dropped; 0 in the selection.",
                "Window -30,-35 to 30,20: 4 objects inside, 4 added; 4 in the selection.",
                "Crossing 70,10 to 50,0: 1 object touched, 1 added; 5 in the selection.",
                "Crossing 12,5 to 10,-25: 2 objects touched, 2 dropped; 3 in the selection.",
            ]
        );
        // while select asks, the same; a miss is answered, and after r a plain click drops
        b.c.log.clear();
        b.run(&["select"]);
        assert!(b.c.picks());
        b.c.pick_at(p(40.0, 30.0), false, &b.d, &b.v);
        b.run(&["r"]);
        b.c.pick_at(p(60.5, 20.0), false, &b.d, &b.v);
        b.c.pick_box(p(-30.0, 5.0), p(30.0, 20.0), false, false, &b.d);
        assert!(b.c.selection().is_empty());
        assert_eq!(
            infos(&b),
            [
                "Nothing there.",
                "Object 1 (polyline) dropped; 2 in the selection.",
                "Window -30,5 to 30,20: 2 objects inside, 2 dropped; 0 in the selection.",
            ]
        );
        // while a command asks for a point the mouse does not pick, and a click is that point
        b.run(&["line"]);
        assert!(!b.c.picks());
        b.c.pick_at(p(15.5, 0.0), false, &b.d, &b.v);
        assert!(b.c.selection().is_empty());
        // the reach of a click is in pixels: zoomed out, 3 units off is near enough
        b.run(&[""]);
        b.c.pick_at(p(18.0, 0.0), false, &b.d, &b.v);
        assert!(b.c.selection().is_empty());
        b.v.scale = 2.0;
        b.c.pick_at(p(18.0, 0.0), false, &b.d, &b.v);
        assert_eq!(b.c.selection(), [1]);
    }

    #[test]
    fn the_object_a_click_would_select_is_marked() {
        let mut b = plate();
        let on_bore = Some(p(15.0, 0.5));
        assert_eq!(b.c.marked(on_bore, &b.d, &b.v), [1]);
        assert!(b.c.marked(Some(p(40.0, 30.0)), &b.d, &b.v).is_empty());
        b.run(&["select"]);
        assert_eq!(b.c.marked(on_bore, &b.d, &b.v), [1]);
        b.run(&["w"]);
        assert!(b.c.marked(on_bore, &b.d, &b.v).is_empty(), "a corner is asked for, not an object");
        assert_eq!(b.c.box_from(), None);
        b.run(&["-30,-35"]);
        assert_eq!(b.c.box_from(), Some((p(-30.0, -35.0), false)));
        b.run(&["", "c 3,4"]);
        assert_eq!(b.c.box_from(), Some((p(3.0, 4.0), true)));
        b.run(&["", "", "move"]);
        assert_eq!(b.c.marked(on_bore, &b.d, &b.v), [1], "move is asking what to move");
        b.run(&["last", "", "0,0"]);
        assert!(b.c.marked(on_bore, &b.d, &b.v).is_empty());
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::straight(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)], true)
    }

    #[test]
    fn move_takes_the_selection_from_a_base_point_to_a_second_point() {
        let mut b = plate();
        b.run(&["select w -60,-40 60,40", "move"]);
        assert_eq!(b.c.prompt(), "move - base point:");
        assert_eq!(b.c.anchor(), None);
        b.run(&["-60,-40"]);
        assert_eq!(b.c.prompt(), "move - second point:");
        assert_eq!(b.c.anchor(), Some(p(-60.0, -40.0)), "length and angle are read from the base point");
        b.run(&["0,0"]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.d.entities.len(), 5, "moved, not copied");
        assert_eq!(b.d.entities[0], rect(0.0, 0.0, 120.0, 80.0));
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(60.0, 40.0), radius: 15.0 });
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        assert_eq!(
            b.d.entities[4],
            Entity::Polyline { verts: vec![v(40.0, 10.0, 0.0), v(80.0, 10.0, 1.0), v(80.0, 20.0, 0.0), v(40.0, 20.0, 1.0)], closed: true }
        );
        assert_eq!(infos(&b)[1..], ["5 objects selected.", "Moved 5 objects by 60,40."]);
        // what was moved is still selected, and Enter on the empty prompt starts move again
        assert_eq!(b.c.selection(), [0, 1, 2, 3, 4]);
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "move - base point:");
        // @ starts from the second point
        b.run(&["", "line @1,2"]);
        assert_eq!(b.c.anchor(), Some(p(1.0, 2.0)));
        // only what is selected moves
        b.run(&["select none last", "move 0,0 @0,-5"]);
        assert_eq!(b.d.entities[0], rect(0.0, 0.0, 120.0, 80.0));
        assert_eq!(
            b.d.entities[4],
            Entity::Polyline { verts: vec![v(40.0, 5.0, 0.0), v(80.0, 5.0, 1.0), v(80.0, 15.0, 0.0), v(40.0, 15.0, 1.0)], closed: true }
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_copy_typed_as_a_distance_lies_exactly_that_far_from_the_original() {
        let original = plate().d.entities;
        let mut b = plate();
        // the base point by an end snap from a typed point near the corner
        b.run(&["select w -60,-40 60,40", "copy end -61,-41 @150,0"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(b.d.entities.len(), 10);
        assert_eq!(b.d.entities[..5], original[..], "the original is as it was");
        assert_eq!(b.d.entities[5], rect(90.0, -40.0, 210.0, 40.0));
        assert_eq!(b.d.entities[6], Entity::Circle { center: p(150.0, 0.0), radius: 15.0 });
        // the holes: X is 28 times the cosine of 30 degrees, which is no round number, plus 150
        let across = 28.0 * crate::geom::sin_cos_deg(30.0).1;
        assert_eq!(b.d.entities[2], Entity::Circle { center: p(across, 14.0), radius: 4.0 });
        assert_eq!(b.d.entities[7], Entity::Circle { center: p(across + 150.0, 14.0), radius: 4.0 });
        assert_eq!(b.d.entities[8], Entity::Circle { center: p(-across + 150.0, 14.0), radius: 4.0 });
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        assert_eq!(
            b.d.entities[9],
            Entity::Polyline { verts: vec![v(130.0, -30.0, 0.0), v(170.0, -30.0, 1.0), v(170.0, -20.0, 0.0), v(130.0, -20.0, 1.0)], closed: true }
        );
        assert_eq!(
            infos(&b)[1..],
            ["5 objects selected.", "  end at -60,-40", "Copied 5 objects by 150,0: the copies are objects 6 to 10."]
        );
        // the original stays selected, and @ now starts from where the base point went
        assert_eq!(b.c.selection(), [0, 1, 2, 3, 4]);
        b.run(&["line @0,0"]);
        assert_eq!(b.c.anchor(), Some(p(90.0, -40.0)));

        // the base point has no say in a typed distance: from the centre of a hole, whose X is
        // not round, the outline still goes exactly a tenth to the right
        let mut b = plate();
        b.run(&["select all", "copy cen 24,14 @0.1,0"]);
        assert_eq!(b.d.entities[5], rect(-60.0 + 0.1, -40.0, 60.0 + 0.1, 40.0));
        assert_ne!(across + 0.1 - across, 0.1, "by way of the base point it would not");
        // a length and an angle likewise: 40 at 30 degrees rises exactly 20
        b.run(&["select none 60.1,0", "copy -1.3,7.7 @40<30"]);
        assert_eq!(b.c.selection(), [5]);
        let rise = 40.0 * crate::geom::sin_cos_deg(30.0).1;
        assert_eq!(b.d.entities[10], rect(-60.0 + 0.1 + rise, -20.0, 60.0 + 0.1 + rise, 60.0));
        assert_eq!(*infos(&b).last().unwrap(), "Copied 1 object by 34.641016,20: the copy is object 11.");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn typed_selecting_and_copying_do_the_same_at_any_zoom() {
        let runs: Vec<Bench> = [4.0, 0.004, 4000.0]
            .iter()
            .map(|&scale| {
                let mut b = plate();
                b.v.scale = scale;
                b.run(&["select w -30,-35 30,20 c 50,0 70,10 r 0,16", "copy mid 0,-41 cen 25,15", "select none 150,0", "move 0,0 @-3.3<45", "select last", "delete"]);
                assert!(b.errors().is_empty(), "{:?}", b.errors());
                b
            })
            .collect();
        assert_eq!(runs[0].d.entities.len(), 7);
        for other in &runs[1..] {
            assert_eq!(other.d.entities, runs[0].d.entities);
            assert_eq!(infos(other), infos(&runs[0]));
        }
    }

    #[test]
    fn a_base_point_moved_onto_a_snapped_point_lands_on_it_exactly() {
        let mut b = plate();
        // a line from a point with awkward numbers, moved by that end onto the centre of a hole
        b.run(&["line 100.3,50.7 109.9,53.1", "", "select last", "move end 100,50 cen 24,14"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        let Entity::Circle { center, .. } = b.d.entities[2] else { panic!() };
        let Entity::Line { a, b: end } = b.d.entities[5] else { panic!() };
        assert_eq!(a, center, "the base point is on the centre to the last bit");
        assert!((end.x - (center.x + 9.6)).abs() < 1e-12 && (end.y - 16.4).abs() < 1e-12, "{end:?}");
        assert_ne!(100.3 + (center.x - 100.3), center.x, "adding the difference would have missed it");
        // straight up from the base point: X is left as it is, to the last bit
        let before = end;
        b.run(&["move end 24,14 @0,7"]);
        let Entity::Line { a, b: end } = b.d.entities[5] else { panic!() };
        assert_eq!((a.x, a.y), (center.x, 21.0));
        assert_eq!((end.x.to_bits(), end.y), (before.x.to_bits(), before.y + 7.0));
        // clicks: the base point snaps to the end under the mouse, and with ortho on the second
        // click goes level from it
        b.run(&["ortho on", "move"]);
        b.click(center.x + 1.0, 21.5);
        assert_eq!(b.c.anchor(), Some(p(center.x, 21.0)));
        assert_eq!(b.c.aim_at(p(80.0, 25.0), &b.d, &b.v), Aim { point: p(80.0, 21.0), by: By::Ortho(0.0) });
        b.click(80.0, 25.0);
        let Entity::Line { a, b: end } = b.d.entities[5] else { panic!() };
        assert_eq!(a, p(80.0, 21.0));
        assert_eq!(end.y.to_bits(), (before.y + 7.0).to_bits(), "level: the height is not touched");
        assert_eq!(echoes(&b)[echoes(&b).len() - 2..], [format!("move - base point: end {},21", center.x), "move - second point: 80,21".to_string()]);
    }

    #[test]
    fn a_length_typed_on_a_guide_moves_exactly_along_it() {
        // what typing the angle gives
        let mut typed = plate();
        typed.run(&["select all", "move 0,0 @40<30", "copy 5,5 @25<90"]);
        // the same with polar tracking, the mouse near the guide and only the length typed
        let mut b = plate();
        b.run(&["select all", "polar 15", "move 0,0"]);
        let near = Point::ORIGIN.polar(70.0, 30.0);
        b.c.pointer = Some(p(near.x + 0.4, near.y - 0.3));
        b.run(&["40"]);
        assert_eq!(b.c.prompt(), "Command:");
        // and with ortho on, the mouse up and a little to the right
        b.run(&["ortho on", "copy 5,5"]);
        b.c.pointer = Some(p(9.0, 60.0));
        b.run(&["25"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(b.d.entities, typed.d.entities);
        assert_eq!(b.d.entities.len(), 10);
        assert_eq!(b.d.entities[0], rect(-60.0 + 40.0 * crate::geom::sin_cos_deg(30.0).1, -20.0, 60.0 + 40.0 * crate::geom::sin_cos_deg(30.0).1, 60.0));
        assert!(infos(&b).contains(&"  @40<30") && infos(&b).contains(&"  @25<90"));
        // @ goes on from where the base point landed
        b.run(&["line @0,0"]);
        assert_eq!(b.c.anchor(), Some(p(5.0, 30.0)));
        // away from any guide the length goes towards the mouse
        b.run(&["", "ortho off", "select none last", "move 0,0"]);
        b.c.pointer = Some(p(30.0, 40.0));
        b.run(&["10"]);
        let Entity::Polyline { verts, .. } = &b.d.entities[9] else { panic!() };
        let Entity::Polyline { verts: before, .. } = &typed.d.entities[9] else { panic!() };
        assert!((verts[0].p.x - before[0].p.x - 6.0).abs() < 1e-12 && (verts[0].p.y - before[0].p.y - 8.0).abs() < 1e-12);
    }

    #[test]
    fn a_move_that_goes_nowhere_is_refused_and_nothing_changes() {
        let original = plate().d.entities;
        let mut b = plate();
        b.run(&["select all", "move 10,10 10,10"]);
        b.run(&["@0,0"]);
        b.run(&["@0<45"]);
        assert_eq!(b.errors(), ["That is the base point again, so nothing would move; give a different second point."; 3]);
        assert_eq!(b.c.prompt(), "move - second point:");
        assert_eq!(b.d.entities, original);
        // a word that is no point
        b.run(&["there"]);
        assert_eq!(b.errors()[3], format!("\"there\" {NOT_A_POINT}"));
        assert_eq!(b.c.prompt(), "move - second point:");
        // Enter gives up the move; Escape likewise; the selection stays for the next command
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["copy 0,0"]);
        b.c.cancel();
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.d.entities, original);
        assert_eq!(b.c.selection(), [0, 1, 2, 3, 4]);
        // Escape on the empty prompt lets go of the selection, once
        b.c.log.clear();
        b.c.cancel();
        assert!(b.c.selection().is_empty());
        b.c.cancel();
        assert_eq!(infos(&b), ["Selection cleared."]);
    }

    #[test]
    fn delete_takes_the_selection_out_of_the_drawing() {
        let original = plate().d.entities;
        let mut b = plate();
        b.run(&["select 0,15 28<150", "delete"]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.d.entities, [original[0].clone(), original[2].clone(), original[4].clone()]);
        assert!(b.c.selection().is_empty(), "what was selected is gone");
        assert_eq!(*infos(&b).last().unwrap(), "Deleted 2 objects; 3 left.");
        // Enter on the empty prompt does not start delete again, which with something selected
        // would delete it unasked; it starts the command before it
        b.run(&[""]);
        assert_eq!(b.c.prompt(), SELECT);
        b.run(&[""]);
        // with nothing selected, delete asks what to delete and acts at Enter
        b.run(&["erase"]);
        assert_eq!(b.c.prompt(), "delete - select objects: click, drag, or type w, c, all, last, r (Enter deletes):");
        b.run(&["last"]);
        assert_eq!(b.d.entities.len(), 3, "nothing is deleted before Enter");
        b.run(&["r"]);
        assert_eq!(b.c.prompt(), "delete - remove objects: click, drag, or type w, c, all, last, a (Enter deletes):");
        b.run(&["a", ""]);
        assert_eq!(b.d.entities, [original[0].clone(), original[2].clone()]);
        assert_eq!(*infos(&b).last().unwrap(), "Deleted 1 object; 2 left.");
        // nothing chosen, nothing deleted
        b.run(&["del", ""]);
        assert_eq!(*infos(&b).last().unwrap(), "Nothing is selected.");
        assert_eq!((b.d.entities.len(), b.c.prompt()), (2, "Command:"));
        // Escape while choosing deletes nothing
        b.run(&["delete all"]);
        b.c.cancel();
        assert_eq!(b.d.entities.len(), 2);
        // the Delete key: what is selected, at the empty prompt only
        b.run(&["line 0,0 5,5"]);
        b.c.delete_key(&mut b.d);
        assert_eq!(b.d.entities.len(), 3);
        b.run(&[""]);
        b.c.delete_key(&mut b.d);
        assert!(b.d.entities.len() == 1 && b.c.selection().is_empty());
        b.c.delete_key(&mut b.d);
        assert_eq!(b.d.entities, [Entity::Line { a: p(0.0, 0.0), b: p(5.0, 5.0) }]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn move_and_copy_ask_what_to_act_on_when_nothing_is_selected() {
        let mut b = plate();
        b.run(&["move"]);
        assert_eq!(b.c.prompt(), "move - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        assert!(b.c.picks());
        b.run(&["w -30,5 30,20"]);
        assert_eq!(b.c.prompt(), "move - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.c.pick_at(p(15.0, 0.0), false, &b.d, &b.v);
        b.run(&["r"]);
        assert_eq!(b.c.prompt(), "move - remove objects: click, drag, or type w, c, all, last, a (Enter when done):");
        b.run(&["28<150", ""]);
        assert_eq!(b.c.prompt(), "move - base point:");
        b.run(&["0,0 @0,100"]);
        let across = 28.0 * crate::geom::sin_cos_deg(30.0).1;
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(0.0, 100.0), radius: 15.0 });
        assert_eq!(b.d.entities[2], Entity::Circle { center: p(across, 114.0), radius: 4.0 });
        assert_eq!(b.d.entities[3], Entity::Circle { center: p(-across, 14.0), radius: 4.0 });
        // copy the same way; Enter with nothing chosen ends it
        b.run(&["select none", "", "copy"]);
        assert_eq!(b.c.prompt(), "copy - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(*infos(&b).last().unwrap(), "Nothing is selected.");
        b.run(&["co last", "", "0,0 @1,1"]);
        assert_eq!(b.d.entities.len(), 6);
        assert_eq!(*infos(&b).last().unwrap(), "Copied 1 object by 1,1: the copy is object 6.");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn move_shows_where_the_selection_would_go_and_takes_settings_on_the_way() {
        let mut b = plate();
        b.run(&["select 15,0", "move"]);
        assert!(b.c.preview(MOUSE).is_empty() && b.c.carried(MOUSE, &b.d).is_empty());
        b.run(&["0,0"]);
        assert_eq!(b.c.preview(MOUSE), [Entity::Line { a: p(0.0, 0.0), b: MOUSE }]);
        assert_eq!(b.c.carried(MOUSE, &b.d), [Entity::Circle { center: MOUSE, radius: 15.0 }]);
        assert!(b.c.carried(p(0.0, 0.0), &b.d).is_empty(), "on the base point there is nowhere to go yet");
        // a setting typed between the two points leaves move asking
        for setting in ["ortho on", "polar 30", "snap 5", "osnap off"] {
            b.run(&[setting]);
            assert_eq!(b.c.prompt(), "move - second point:", "after {setting}");
        }
        // grid snap acts on the second click
        b.run(&["polar off"]);
        b.click(21.0, 9.0);
        assert_eq!(b.d.entities[1], Entity::Circle { center: p(20.0, 10.0), radius: 15.0 });
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }
}
