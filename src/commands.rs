//! The command line: what a typed line or a click means at each moment.
//!
//! A command is a small state machine that asks for one thing at a time (a
//! point, a radius, an option, a file name). A typed line is split at spaces
//! and each word is given to whatever is asking, so `line 0,0 10,0` on one
//! line and the same three words on three lines do the same thing. Clicks
//! answer a request for a point. Scripts go through exactly this path.
//!
//! Nothing is added to the drawing until it is a real shape: an answer that
//! would make a circle with no radius, an arc through points in a line or a
//! rectangle with no area is refused with a message and asked for again.

use crate::coords::{number, parse_point};
use crate::drawing::{Drawing, Entity, Vertex};
use crate::geom::{
    Bounds, Point, arc_by_radius, arc_through, circle_through, fmt_num, fmt_point, heading_at_end, tangent_bulge,
    through_bulge,
};
use crate::listing::describe;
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

pub struct Commands {
    active: Active,
    /// The point that `@` entries are measured from: the last point given to
    /// a drawing command.
    last_point: Point,
    /// Started again by Enter on an empty command line.
    repeat: Option<Cmd>,
    /// How near the mouse has to be to an object to pick it, in pixels.
    pub pick_px: f64,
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

impl Commands {
    pub fn new() -> Commands {
        Commands {
            active: Active::Idle,
            last_point: Point::ORIGIN,
            repeat: None,
            pick_px: 8.0,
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
            Active::Rectangle { first } | Active::Circle2 { first } | Active::ZoomWindow { first } => *first,
            Active::Circle { center, .. } | Active::ArcCenter { center, .. } => *center,
            Active::Idle | Active::List { .. } | Active::Zoom | Active::Pan | Active::Snapshot => None,
        }
    }

    /// The objects to show marked, by their places in the drawing: while
    /// `list` is asking, the one it described last and the one a click at
    /// the mouse would pick.
    pub fn marked(&self, mouse: Option<Point>, drawing: &Drawing, view: &View) -> Vec<usize> {
        let Active::List { shown } = &self.active else { return Vec::new() };
        let under = mouse.and_then(|m| drawing.pick(m, self.pick_px / view.scale));
        shown.iter().copied().chain(under).filter(|&i| i < drawing.entities.len()).collect()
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
        let words = words(line);
        if words.is_empty() {
            self.enter();
        }
        for word in &words {
            // After a mistake the rest of the line would be answering the
            // wrong question, so it is dropped.
            if !self.word(word, drawing, view) {
                break;
            }
        }
        std::mem::take(&mut self.effects)
    }

    /// A click in the drawing area at a world point.
    pub fn click(&mut self, p: Point, drawing: &mut Drawing, view: &mut View) {
        let wants_point = !matches!(self.active, Active::Idle | Active::Zoom | Active::Pan | Active::Snapshot);
        if wants_point {
            self.echo(&fmt_point(p));
            self.point(p, drawing, view);
        }
    }

    /// Escape: stops the running command. What it has already drawn stays.
    pub fn cancel(&mut self) {
        if !matches!(self.active, Active::Idle) {
            self.info("*Cancel*");
            self.active = Active::Idle;
        }
    }

    fn enter(&mut self) {
        match self.active {
            Active::Idle => {
                if let Some(cmd) = self.repeat {
                    self.start(cmd);
                }
            }
            _ => self.active = Active::Idle,
        }
    }

    fn start(&mut self, cmd: Cmd) {
        self.repeat = match cmd {
            Cmd::Snapshot | Cmd::Help | Cmd::Quit => self.repeat,
            _ => Some(cmd),
        };
        self.active = match cmd {
            Cmd::Line => Active::Line { pts: Vec::new() },
            Cmd::Polyline => Active::Polyline { verts: Vec::new(), drawn: false, side: Side::Line },
            Cmd::Rectangle => Active::Rectangle { first: None },
            Cmd::Circle => Active::Circle { center: None, diameter: false },
            Cmd::Arc => Active::Arc3 { pts: Vec::new() },
            Cmd::List => Active::List { shown: None },
            Cmd::Zoom => Active::Zoom,
            Cmd::Pan => Active::Pan,
            Cmd::Snapshot => Active::Snapshot,
            Cmd::Help => {
                // Each line fits the default window, and all of them the panel.
                self.info("Draw: line (l)  polyline (pl)  rectangle (rect)  circle (c)  arc (a)    Check: list (li)");
                self.info("View: zoom (z)  pan (p)    Other: snapshot (shot)  help (?)  quit (q)");
                self.info("Points: 10,20   @5,0 from the last point   @50<30 length<angle   or click");
                self.info("Enter or right-click ends a command, Esc cancels. Wheel zooms, middle button drags.");
                self.info("Over this panel the wheel scrolls back through what was printed, as do PageUp and PageDown.");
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
                        self.start(cmd);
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
            Active::Zoom => return self.zoom_option(word, drawing, view),
            Active::Pan => {
                return match parse_point(word) {
                    Some(entry) => {
                        view.center.x -= entry.offset.x;
                        view.center.y -= entry.offset.y;
                        self.active = Active::Idle;
                        true
                    }
                    None => self.other_command_or(word, "is not a distance. Type dx,dy such as 100,0."),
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
        // Everything else that is asking wants a point.
        match parse_point(word) {
            Some(entry) => {
                let from = match self.active {
                    Active::ZoomWindow { first: Some(first) } => first,
                    _ => self.last_point,
                };
                self.point(entry.resolve(from), drawing, view)
            }
            None => {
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
                    _ => NOT_A_POINT,
                };
                self.other_command_or(word, complaint)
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
            Active::Idle | Active::Zoom | Active::Pan | Active::Snapshot => false,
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

    fn zoom_option(&mut self, word: &str, drawing: &Drawing, view: &mut View) -> bool {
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
                    );
                }
            },
        }
        true
    }

    /// A word the running command cannot use: if it names a command, that
    /// command takes over; otherwise it is a mistake and the command goes on.
    fn other_command_or(&mut self, word: &str, complaint: &str) -> bool {
        match lookup(word) {
            Some(cmd) => {
                self.start(cmd);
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
        for name in ["line", "polyline", "rectangle", "circle", "arc", "list", "zoom", "pan", "snapshot", "help", "quit"] {
            assert!(lookup(name).is_some());
            assert!(b.c.log.iter().any(|l| l.text.contains(name)), "help does not mention {name}");
        }
        // with the line that asked for it, help fills the six rows of the panel and no more,
        // and no line needs wrapping in the default window, 104 characters wide
        assert_eq!(b.c.log.len(), 6);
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
        assert!(b.c.marked(over_line, &b.d, &b.v).is_empty(), "nothing is marked outside list");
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
        b.run(&[""]);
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
}
