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
//!
//! For `trim` and `extend` the selection is the boundaries, asked for in
//! the same way; after that each object pointed at is cut back to them or
//! carried on to them (`trim.rs`), until Enter.
//!
//! `fillet` and `chamfer` ask for a size and then, until Enter, for two
//! objects at a time; the corner between them is rounded or cut off
//! (`corner.rs`).
//!
//! `break` asks for an object and then for one point on it, or two
//! (`split.rs`). `join` and `explode` act on the selection, as `delete`
//! does (`join.rs`).
//!
//! `array` asks, for the selection, either for rows and columns and how
//! far apart they are, or for a centre, how many in all and the angle they
//! fill (`array.rs`).
//!
//! `dim` asks for two points, or for a line, an arc or a side of a polyline
//! to take them from, and then for the place of the dimension line
//! (`dimension.rs`). Each of the two points is attached to the end, the
//! corner or the centre it is on, and after every word and every click the
//! dimensions are brought up to date with what they are attached to
//! (`Drawing::follow`), so one follows its object through any edit.
//!
//! `stretch` asks for a box, a base point and a second point, and moves
//! the ends, corners and centres that are in the box (`select::stretched`).
//!
//! `hatch` asks for a point and fills the area it is in, as far as what is
//! drawn shuts it in (`region.rs`, `commands/hatches.rs`). The hatch is
//! tied to the objects round it and, like the dimensions, is brought up
//! to date with them after every word and every click.
//!
//! `leader` asks for a shape to put its arrow on, one or two more points
//! and a note (`leader.rs`, `commands/leaders.rs`). The arrow is tied to
//! the shape, and the leader goes along with it in the same way.
//!
//! `block` keeps a copy of the selection under a name, with a base point
//! (`block.rs`, `commands/blocks.rs`).
//!
//! Every object is on a layer. New shapes land on the current one; what an
//! edit makes goes on the layer of what it was made from. An object on a
//! layer that is off or frozen cannot be pointed at, and one on a locked
//! layer can be snapped to and listed but is refused by everything that
//! would select or change it (`commands/layers.rs`, which also has the
//! `layer` command).

use crate::array;
use crate::block::Block;
use crate::coords::{number, parse_point};
use crate::corner::{self, Cut};
use crate::dimension::{self, Measure};
use crate::dimstyle::Style;
use crate::drawing::{Curve, Drawing, Entity, Filing, Tie, Vertex, dxf, file};
use crate::join;
use crate::hatch::{self, Fill};
use crate::geom::{
    Bounds, Point, arc_by_radius, arc_through, circle_through, fmt_exact, fmt_num, fmt_point, fmt_point_exact, fmt_sig,
    heading_at_end,
    tangent_bulge, through_bulge, turns_left,
};
use crate::linetype::{self, LineType};
use crate::lineweight::{self, Lineweight};
use crate::listing::{attached, describe};
use crate::offset::{self, Reach};
use crate::props::Own;
use crate::select;
use crate::snap::{self, Mode, Modes, Snap};
use crate::split;
use crate::text::Justify;
use crate::track::{self, Aim, By, Step};
use crate::trim;
use crate::view::View;
use std::rc::Rc;

mod blocks;
mod dims;
mod dimstyles;
mod hatches;
mod layers;
mod leaders;
mod matching;
mod props;
mod texts;
pub use dimstyles::{SettingClick, StyleButton};
pub use layers::{LayerButton, PanelClick};
pub use props::PropClick;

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
    /// A dimension that measures across or up, or as it is told.
    Dim,
    /// A dimension that measures along the line between its two points.
    DimAligned,
    /// The radius of a circle or an arc.
    DimRadius,
    DimDiameter,
    /// The angle between two lines.
    DimAngular,
    /// One line of text.
    Text,
    /// A note of several lines.
    MText,
    /// Changes a text that is there.
    TextEdit,
    /// Fills the area a point is in.
    Hatch,
    /// A line with an arrow on a shape and a note at its other end.
    Leader,
    List,
    Select,
    Move,
    Copy,
    Stretch,
    Rotate,
    Scale,
    Delete,
    Trim,
    Extend,
    Offset,
    Fillet,
    Chamfer,
    Break,
    Join,
    Explode,
    Array,
    /// Keeps a copy of the selection under a name, as a block.
    Block,
    /// Puts a block into the drawing at a point.
    Insert,
    Layer,
    DimStyle,
    Properties,
    /// Makes objects like another one in layer and properties.
    MatchProp,
    Osnap,
    Snap,
    Ortho,
    Polar,
    LtScale,
    LwDisplay,
    Zoom,
    Pan,
    Snapshot,
    /// Writes the drawing to a file of minicad's own format.
    Save,
    /// Reads a drawing from such a file, in place of the one there is.
    Open,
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
    ("dim", Cmd::Dim),
    ("dimlinear", Cmd::Dim),
    ("dli", Cmd::Dim),
    ("dimaligned", Cmd::DimAligned),
    ("dal", Cmd::DimAligned),
    ("dimradius", Cmd::DimRadius),
    ("dra", Cmd::DimRadius),
    ("dimdiameter", Cmd::DimDiameter),
    ("ddi", Cmd::DimDiameter),
    ("dimangular", Cmd::DimAngular),
    ("dan", Cmd::DimAngular),
    ("text", Cmd::Text),
    ("dt", Cmd::Text),
    ("mtext", Cmd::MText),
    ("mt", Cmd::MText),
    ("textedit", Cmd::TextEdit),
    ("ted", Cmd::TextEdit),
    ("ed", Cmd::TextEdit),
    ("hatch", Cmd::Hatch),
    ("h", Cmd::Hatch),
    ("bh", Cmd::Hatch),
    ("leader", Cmd::Leader),
    ("le", Cmd::Leader),
    ("list", Cmd::List),
    ("li", Cmd::List),
    ("select", Cmd::Select),
    ("sel", Cmd::Select),
    ("move", Cmd::Move),
    ("m", Cmd::Move),
    ("copy", Cmd::Copy),
    ("co", Cmd::Copy),
    ("cp", Cmd::Copy),
    ("stretch", Cmd::Stretch),
    ("str", Cmd::Stretch),
    ("rotate", Cmd::Rotate),
    ("ro", Cmd::Rotate),
    ("scale", Cmd::Scale),
    ("sc", Cmd::Scale),
    ("delete", Cmd::Delete),
    ("del", Cmd::Delete),
    ("erase", Cmd::Delete),
    ("trim", Cmd::Trim),
    ("tr", Cmd::Trim),
    ("extend", Cmd::Extend),
    ("ex", Cmd::Extend),
    ("offset", Cmd::Offset),
    ("o", Cmd::Offset),
    ("fillet", Cmd::Fillet),
    ("f", Cmd::Fillet),
    ("chamfer", Cmd::Chamfer),
    ("cha", Cmd::Chamfer),
    ("break", Cmd::Break),
    ("br", Cmd::Break),
    ("join", Cmd::Join),
    ("j", Cmd::Join),
    ("explode", Cmd::Explode),
    ("xp", Cmd::Explode),
    ("array", Cmd::Array),
    ("ar", Cmd::Array),
    ("block", Cmd::Block),
    ("b", Cmd::Block),
    ("insert", Cmd::Insert),
    ("i", Cmd::Insert),
    ("layer", Cmd::Layer),
    ("la", Cmd::Layer),
    ("dimstyle", Cmd::DimStyle),
    ("dst", Cmd::DimStyle),
    ("properties", Cmd::Properties),
    ("props", Cmd::Properties),
    ("pr", Cmd::Properties),
    ("match", Cmd::MatchProp),
    ("matchprop", Cmd::MatchProp),
    ("ma", Cmd::MatchProp),
    ("osnap", Cmd::Osnap),
    ("os", Cmd::Osnap),
    ("snap", Cmd::Snap),
    ("ortho", Cmd::Ortho),
    ("polar", Cmd::Polar),
    ("ltscale", Cmd::LtScale),
    ("lts", Cmd::LtScale),
    ("lwdisplay", Cmd::LwDisplay),
    ("lwt", Cmd::LwDisplay),
    ("zoom", Cmd::Zoom),
    ("z", Cmd::Zoom),
    ("pan", Cmd::Pan),
    ("p", Cmd::Pan),
    ("snapshot", Cmd::Snapshot),
    ("shot", Cmd::Snapshot),
    ("save", Cmd::Save),
    ("open", Cmd::Open),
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
    /// The selection turned about a point.
    Rotate,
    /// The selection made so many times the size, about a point.
    Scale,
    Delete,
    /// The selection is the boundaries; what is cut is pointed at after.
    Trim,
    Extend,
    /// The selection becomes one object.
    Join,
    /// Each polyline of the selection becomes its sides.
    Explode,
    /// Copies of the selection in rows and columns, or round a centre.
    Array,
    /// A copy of the selection kept under a name, as a block.
    Block,
    /// The layer of the selection, or a colour, a width or a line type of
    /// its own.
    Properties,
}

/// What `array` has been told so far.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Arrayed {
    /// Nothing yet: rows and columns, or round a centre?
    Kind,
    /// Rows and columns: how many rows, how many columns, then how far it
    /// is from row to row (`up`; not asked for a single row) and from
    /// column to column (not asked for a single column).
    Grid { rows: Option<usize>, cols: Option<usize>, up: Option<f64> },
    /// Round a centre: the centre, how many in all, the angle they fill,
    /// and whether the copies are turned. `loose`: they are not, which
    /// leaves the point that is carried round to ask for.
    Round { center: Option<Point>, count: Option<usize>, fill: Option<f64>, loose: bool },
}

impl Arrayed {
    /// Whether the next answer is a point of the drawing: the centre, or
    /// the point carried round. Everything else is a number or a letter.
    fn wants_point(self) -> bool {
        matches!(self, Arrayed::Round { center: None, .. } | Arrayed::Round { loose: true, .. })
    }
}

/// One object changed by trim, extend or break, kept so that `undo` can
/// put it back while the command still runs.
struct Fitted {
    /// Its place in the drawing.
    index: usize,
    was: Entity,
    /// It was cut in two: the piece beyond is the last object of the
    /// drawing.
    split: bool,
}

/// One corner made by fillet or chamfer, kept so that `undo` can take it
/// back while the command still runs.
struct Cornered {
    /// The objects it changed, as they were, with their places.
    was: Vec<(usize, Entity)>,
    /// The arc or the line in the corner is the last object of the drawing.
    added: bool,
}

/// What fillet or chamfer knows of the size of what goes in the corner.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Size {
    /// Still being asked for. `angle`: a chamfer by a distance and an
    /// angle, not by two distances. `first`: the first of its two numbers.
    Asked { angle: bool, first: Option<f64> },
    Known(Cut),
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
    /// Stretch: the two corners of a box, then a base point and the point
    /// that base point is to go to. What has an end, a corner or a centre
    /// in the box has those moved.
    Stretch { first: Option<Point>, area: Option<(Point, Point)>, base: Option<Point> },
    /// Dimension: two points, or with `picking` an object to take them
    /// from, then the place of the dimension line. `how` is what it
    /// measures if that has been said; left unsaid, where the dimension
    /// line is put decides between across and up. `ends` is the two points
    /// once both are known, with what they are attached to if they came
    /// from an object that was pointed at.
    Dim { how: Option<Measure>, picking: bool, first: Option<Point>, ends: Option<(Point, Point, Option<[Option<Tie>; 2]>)> },
    /// Radius dimension, or with `across` diameter: the circle, the arc or
    /// the arc side of a polyline to measure, which is pointed at, then the
    /// place of the text.
    DimRound { across: bool, curve: Option<(Tie, Curve)> },
    /// Leader: the shape its arrow is on, by its place in the drawing,
    /// and the points given so far, the arrow point first. With `note`
    /// the points are all given and the note is asked for.
    Leader { on: Option<usize>, points: Vec<Point>, note: bool },
    /// Angle dimension: two lines or straight sides, which are pointed at,
    /// each kept in `lines` with what its two ends are attached to; or with
    /// `by_points` the corner and a point on each side, kept in `points`.
    /// Then the place of the arc, which says which of the four angles.
    DimAngle { by_points: bool, lines: Vec<([Point; 2], [Option<Tie>; 2])>, points: Vec<Point> },
    /// Rotate the selection: a base point, then the angle, typed or given
    /// by a point in that direction from the base point.
    Turn { base: Option<Point> },
    /// Scale the selection: a base point, then the factor.
    Resize { base: Option<Point> },
    /// Trim, or with `extend` extend: the selection is the boundaries, and
    /// each object pointed at is cut back to them or carried on to them.
    /// `done` holds what this run of the command has changed, oldest first.
    Fit { extend: bool, done: Vec<Fitted> },
    /// Offset: how far, then for each copy the object, by its place in the
    /// drawing, and the side of it. `made` counts the copies this run of
    /// the command has added, which are the last objects of the drawing.
    Offset { how: Option<Reach>, picked: Option<usize>, made: usize },
    /// Fillet, or with `chamfer` chamfer: the size, then two objects at a
    /// time, each with the point it was pointed at with. `first` is the
    /// first of the two once it is given. `done` holds the corners this
    /// run of the command has made, oldest first.
    Corner { chamfer: bool, size: Size, first: Option<(usize, Point)>, done: Vec<Cornered> },
    /// Break: the object, by its place in the drawing (`round` if it is a
    /// circle), then the point to break it at, then a second point or
    /// Enter. `done` holds what this run of the command has broken, oldest
    /// first.
    Break { picked: Option<usize>, round: bool, first: Option<Point>, done: Vec<Fitted> },
    /// Array: copies of the selection, once enough has been said.
    Array(Arrayed),
    /// Block: the name the selection is to be kept under, then its base
    /// point.
    Block { name: Option<String> },
    /// Insert: the block to put into the drawing, then the point its
    /// base point goes on, then the angle it is turned by about that
    /// point.
    Insert { block: Option<Rc<Block>>, at: Option<Point> },
    /// Layer: one option, and what it needs.
    Layer(layers::Ask),
    Style(dimstyles::Ask),
    /// `text`, `mtext` or `textedit`: what it is asking for.
    Text(texts::Ask),
    /// `hatch`: what it is asking for, and how many hatches this run of
    /// the command has added, which are the last objects of the drawing.
    Hatch { ask: hatches::Ask, made: usize },
    /// Properties: which of them to change for the selection, and to what.
    Props(props::Ask),
    /// Match properties: the object to copy from, then the objects to make
    /// like it.
    Match(matching::Matching),
    /// Chooses the object snaps that are always on. The first kind named
    /// starts the choice afresh; `named` says that has happened.
    Osnap { named: bool },
    /// Grid snap: on, off, the grid as shown, or a spacing.
    GridSnap,
    Ortho,
    /// Polar tracking: on, off, or the angle between guides.
    Polar,
    /// The line type scale of the drawing.
    LtScale,
    /// Whether lines are drawn as wide as their lineweights say: on or off.
    LwDisplay,
    Zoom,
    ZoomWindow { first: Option<Point> },
    Pan,
    Snapshot,
    /// `save`: the name of the file.
    Save,
    /// `open`: the name of the file.
    Open,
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
    /// Lines are drawn as wide as their lineweights say. Off, every line
    /// is one pixel wide, whatever its lineweight is.
    pub lineweights: bool,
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
    /// The command just started could not go on with what is selected
    /// and has said so: the rest of the typed line is dropped, as after
    /// any word that is refused.
    balked: bool,
    /// The word of the typed line after the one being handled, if there
    /// is one.
    next_word: Option<String>,
    /// `insert` was given the name of its block by a word of the typed
    /// line being handled. A point that ends such a line puts the block
    /// in as it is: the line has said all it means to.
    named_here: bool,
    /// The word being handled is the first of its typed line. A word
    /// further along answers what the words before it asked: after
    /// `layer delete`, `HATCH` is the name of a layer, not the command.
    line_start: bool,
    /// Whether the layer panel is shown, if `layer panel` has said. Left
    /// to itself it is shown when the drawing has a layer besides `0`.
    pub layer_panel: Option<bool>,
    /// Whether the dimension style panel is shown: as `dimstyle panel` has
    /// set it, or `None` to show it whenever the drawing has a style
    /// besides `Standard`.
    pub style_panel: Option<bool>,
    /// The settings of the current dimension style when the running
    /// command began: what the dimension it is placing is shown in. No
    /// style can change while a command that draws a dimension runs.
    style_now: Style,
    /// The height of the last text written or changed: what Enter gives
    /// the next one.
    text_high: f64,
    /// How `hatch` fills the next area: solid, or with lines at an angle
    /// and a spacing.
    hatch_fill: Fill,
    /// The angle and the spacing of the lines while the fill is solid,
    /// for when lines are asked for again.
    hatch_lines: (f64, f64),
    /// The gaps the last point given to `hatch` was refused for.
    hatch_gaps: Vec<(Point, Point)>,
    /// The map `hatch` finds areas in, kept from one point to the next.
    hatch_mapped: std::cell::RefCell<Option<hatches::Mapped>>,
    /// How things stood before the typed line being handled began to
    /// change layers, properties or the line type scale. Only ever set
    /// while such a line is handled: a mistake further along it puts all
    /// of this back, so that a refused line changes nothing.
    kept: Option<Kept>,
    /// The word just handled opened a drawing.
    opened: bool,
    /// The centre and the scale `open` gave the view, until it is asked
    /// for (`take_fitted`).
    fitted: Option<(Point, f64)>,
    pub log: Vec<LogLine>,
    effects: Vec<Effect>,
}

/// What a line of `layer`, `properties`, `dimstyle` or `ltscale` goes back to if it is
/// refused part of the way along.
struct Kept {
    filing: Filing,
    selection: Vec<usize>,
    /// Whether the layer panel and the dimension style panel were shown.
    panel: (Option<bool>, Option<bool>),
    /// What was being asked when the line began.
    back: Back,
    /// How many lines the history had.
    log: usize,
}

/// What `layer` or `properties` was asking when a typed line began, if
/// either was.
#[derive(Clone, Copy)]
enum Back {
    Idle,
    Layer(layers::Ask),
    Style(dimstyles::Ask),
    Props(props::Ask),
}

/// The kind of file a name typed for `save` asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// minicad's own, which holds the whole drawing and is what `open` reads.
    Own,
    /// A DXF, for other programs.
    Dxf,
}

/// The file a name typed for `save` or `open` means, and of what kind it
/// is: the name itself if it ends in `.mcad`, or for `save` in `.dxf`,
/// else the name with `.mcad` after it. A name that says the file is of a
/// kind it would not be is refused.
fn drawing_path(word: &str, saving: bool) -> Result<(String, Kind), String> {
    let lower = word.to_ascii_lowercase();
    let ext = file::EXTENSION;
    if lower.ends_with(ext) {
        Ok((word.to_string(), Kind::Own))
    } else if lower.ends_with(dxf::EXTENSION) && saving {
        Ok((word.to_string(), Kind::Dxf))
    } else if lower.ends_with(dxf::EXTENSION) {
        Err(format!("\"{word}\" is a DXF file by its name, and open reads minicad's own format, {ext}: DXF is written, by save, but not read yet."))
    } else if lower.ends_with(".png") && saving {
        Err(format!("\"{word}\" would not be a picture: save writes the drawing itself, as {ext} or as .dxf. For a picture of the window, type snapshot."))
    } else if lower.ends_with(".png") {
        Err(format!("\"{word}\" is a picture by its name: open reads a drawing saved by save, as {ext}."))
    } else {
        Ok((format!("{word}{ext}"), Kind::Own))
    }
}

/// `2 texts`, `1 hatch`: so many objects of a kind, as `select::kind`
/// names it.
fn of_kind(kind: &str, many: usize) -> String {
    match (many, kind) {
        (1, _) => format!("1 {kind}"),
        (_, "hatch") => format!("{many} hatches"),
        _ => format!("{many} {kind}s"),
    }
}

/// What a DXF that was just saved has not got of the drawing, as a line
/// of the history; nothing if it has all of it.
fn dxf_losses(report: &dxf::Report) -> Option<String> {
    let mut parts = Vec::new();
    if !report.left_out.is_empty() {
        let kinds: Vec<String> = report.left_out.iter().map(|&(kind, many)| of_kind(kind, many)).collect();
        let list = match kinds.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => kinds.concat(),
        };
        parts.push(format!("{list} (dimensions, hatches, leaders and inserted blocks are not written yet)"));
    }
    if report.weights {
        parts.push("lineweights".to_string());
    }
    if report.scales > 0 {
        let whose = if report.scales == 1 { "has of its own" } else { "have of their own" };
        parts.push(format!("the line type scale {} {whose}", objects(report.scales)));
    }
    match report.blocks {
        0 => {}
        1 => parts.push("the 1 block".to_string()),
        blocks => parts.push(format!("the {blocks} blocks")),
    }
    let mut said = Vec::new();
    if !parts.is_empty() {
        said.push(format!("Not in the DXF: {}.", parts.join("; ")));
    }
    if report.notes > 0 {
        let notes = if report.notes == 1 { "1 text of several lines is" } else { &format!("{} texts of several lines are", report.notes) };
        said.push(format!("{notes} written as a text for each line."));
    }
    if report.nearest > 0 {
        let colours = if report.nearest == 1 { "1 colour is" } else { &format!("{} colours are", report.nearest) };
        said.push(format!("{colours} written as the nearest of the 255 a DXF of this kind has."));
    }
    Some(said.join(" ")).filter(|text| !text.is_empty())
}

/// Splits a typed line into words, first closing up spaces inside a point so
/// that `10, 20` and `@ 50 < 30` are one word each.
#[cfg(test)]
fn words(line: &str) -> Vec<String> {
    words_at(line).into_iter().map(|(_, word)| word).collect()
}

/// The words of a typed line, as `words` has them, each with the place in
/// the line where it begins: from there on the line can be taken as it was
/// typed.
fn words_at(line: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for word in line.split_whitespace() {
        // A piece of `line` itself, so it knows where in the line it is.
        let at = word.as_ptr() as usize - line.as_ptr() as usize;
        let joins = |c: char| c == ',' || c == '<';
        match out.last_mut() {
            Some((_, prev)) if prev.ends_with(joins) || prev.ends_with('@') || word.starts_with(joins) => prev.push_str(word),
            _ => out.push((at, word.to_string())),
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
/// to the direction of `toward`, or why there is no such arc. It starts on
/// `start` itself, and ends on `toward` itself when that is on its circle
/// (to the rounding of numbers that size); otherwise where its radius and
/// the direction of `toward` put the end.
fn arc_about(center: Point, start: Point, toward: Point) -> Result<Entity, &'static str> {
    if toward == center {
        return Err("That point is the center, so it gives no direction for the end of the arc.");
    }
    let (from, to) = (center.angle_to(start), center.angle_to(toward));
    if from == to {
        return Err("The end is in the same direction as the start. For a full circle use circle.");
    }
    let radius = center.dist(start);
    let rounding = 4.0 * f64::EPSILON * (center.x.abs() + center.y.abs() + radius);
    let end = if (center.dist(toward) - radius).abs() <= rounding { toward } else { center.polar(radius, to) };
    Ok(Entity::Arc { center, radius, start: from, end: to, from: start, to: end })
}

/// The arc from `a` through `b` to `c`, which ends on `a` and `c`
/// themselves; `None` when the three are in a line.
fn arc_by_points(a: Point, b: Point, c: Point) -> Option<Entity> {
    let (center, radius, start, end) = arc_through(a, b, c)?;
    // Kept counterclockwise: picked clockwise, its ends are swapped.
    let (from, to) = if turns_left(a, b, c) { (a, c) } else { (c, a) };
    Some(Entity::Arc { center, radius, start, end, from, to })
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

/// The arc from `start` to `end` with the given radius, which ends on
/// those two points themselves, or why not.
fn arc_of_radius(start: Point, end: Point, radius: f64) -> Result<Entity, String> {
    arc_by_radius(start, end, radius)
        .map(|(center, radius, from, to)| Entity::Arc { center, radius, start: from, end: to, from: start, to: end })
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

/// How much of the width or the height of the drawing area is left clear
/// on each side of a drawing that is fitted into it.
pub const FIT_MARGIN: f64 = 0.05;

/// `1 object`, `5 objects`.
fn objects(n: usize) -> String {
    if n == 1 { "1 object".to_string() } else { format!("{n} objects") }
}

/// What a file of `drawing` holds: `5 objects`, and `5 objects and 2
/// blocks` when it has blocks.
fn holding(drawing: &Drawing) -> String {
    let all = objects(drawing.entities.len());
    match drawing.blocks().len() {
        0 => all,
        1 => format!("{all} and 1 block"),
        blocks => format!("{all} and {blocks} blocks"),
    }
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
            lineweights: true,
            polar_step: Step::whole(15),
            pointer: None,
            resume: None,
            more_words: false,
            balked: false,
            next_word: None,
            named_here: false,
            line_start: true,
            layer_panel: None,
            style_panel: None,
            style_now: Style::STANDARD,
            text_high: crate::text::HEIGHT,
            hatch_fill: Fill::Lines { angle: hatch::ANGLE, spacing: hatch::SPACING },
            hatch_lines: (hatch::ANGLE, hatch::SPACING),
            hatch_gaps: Vec::new(),
            opened: false,
            fitted: None,
            hatch_mapped: std::cell::RefCell::new(None),
            kept: None,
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
                (Some(Edit::Rotate), false) => "rotate - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Rotate), true) => "rotate - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Scale), false) => "scale - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Scale), true) => "scale - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Delete), false) => "delete - select objects: click, drag, or type w, c, all, last, r (Enter deletes):",
                (Some(Edit::Delete), true) => "delete - remove objects: click, drag, or type w, c, all, last, a (Enter deletes):",
                (Some(Edit::Trim), false) => "trim - select boundaries: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Trim), true) => "trim - remove boundaries: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Extend), false) => "extend - select boundaries: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Extend), true) => "extend - remove boundaries: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Join), false) => "join - select objects: click, drag, or type w, c, all, last, r (Enter joins):",
                (Some(Edit::Join), true) => "join - remove objects: click, drag, or type w, c, all, last, a (Enter joins):",
                (Some(Edit::Explode), false) => "explode - select objects: click, drag, or type w, c, all, last, r (Enter explodes):",
                (Some(Edit::Explode), true) => "explode - remove objects: click, drag, or type w, c, all, last, a (Enter explodes):",
                (Some(Edit::Array), false) => "array - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Array), true) => "array - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Block), false) => "block - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Block), true) => "block - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
                (Some(Edit::Properties), false) => "properties - select objects: click, drag, or type w, c, all, last, r (Enter when done):",
                (Some(Edit::Properties), true) => "properties - remove objects: click, drag, or type w, c, all, last, a (Enter when done):",
            },
            Active::SelectBox { crossing: false, first: None, .. } => "select window - first corner:",
            Active::SelectBox { crossing: false, first: Some(_), .. } => "select window - other corner:",
            Active::SelectBox { crossing: true, first: None, .. } => "select crossing - first corner:",
            Active::SelectBox { crossing: true, first: Some(_), .. } => "select crossing - other corner:",
            Active::Shift { copy: false, base: None } => "move - base point:",
            Active::Shift { copy: false, base: Some(_) } => "move - second point:",
            Active::Shift { copy: true, base: None } => "copy - base point:",
            Active::Shift { copy: true, base: Some(_) } => "copy - second point:",
            Active::Stretch { first: None, .. } => "stretch - first corner of a box round the ends, corners and centers to move:",
            Active::Stretch { area: None, .. } => "stretch - other corner:",
            Active::Stretch { base: None, .. } => "stretch - base point:",
            Active::Stretch { .. } => "stretch - second point:",
            Active::Dim { picking: true, .. } => "dim - click the line, the arc or the side of a polyline to measure (or type a point on it):",
            Active::Dim { ends: Some(_), how: None, .. } => {
                "dim - where the dimension line goes: above or below for across, beside for up (or h, v, a):"
            }
            Active::Dim { ends: Some(_), how: Some(Measure::Level), .. } => "dim, level - where the dimension line goes (or v, a for aligned):",
            Active::Dim { ends: Some(_), how: Some(Measure::Upright), .. } => "dim, upright - where the dimension line goes (or h, a for aligned):",
            Active::Dim { ends: Some(_), how: Some(Measure::Aligned), .. } => "dim, aligned - where the dimension line goes (or h, v):",
            Active::Dim { first: None, how: Some(Measure::Aligned), .. } => "dim, aligned - first point (Enter to point at a line or a side instead):",
            Active::Dim { first: None, .. } => "dim - first point (Enter to point at a line or a side instead; a for aligned):",
            Active::Dim { .. } => "dim - second point:",
            Active::DimRound { across: false, curve: None } => "dimradius - click the arc or the circle to measure (or type a point on it):",
            Active::DimRound { across: true, curve: None } => "dimdiameter - click the circle or the arc to measure (or type a point on it):",
            Active::DimRound { across: false, .. } => "dimradius - where the text goes:",
            Active::DimRound { across: true, .. } => "dimdiameter - where the text goes:",
            Active::DimAngle { by_points: false, lines, .. } => match lines.len() {
                0 => "dimangular - click the first line (or type a point on it; Enter for a corner and two points):",
                1 => "dimangular - click the second line (or type a point on it):",
                _ => "dimangular - where the arc goes: a point inside the one of the four angles to measure:",
            },
            Active::DimAngle { by_points: true, points, .. } => match points.len() {
                0 => "dimangular - the corner of the angle:",
                1 => "dimangular - a point on its first side:",
                2 => "dimangular - a point on its second side:",
                _ => "dimangular - where the arc goes: a point inside the one of the four angles to measure:",
            },
            Active::Turn { base: None } => "rotate - base point:",
            Active::Turn { .. } => "rotate - angle in degrees, counterclockwise (or a point that way from the base point):",
            Active::Resize { base: None } => "scale - base point:",
            Active::Resize { .. } => "scale - factor, a number more than 0 such as 2 or 0.5:",
            Active::Fit { extend: false, done } if done.is_empty() => "trim - click the piece to cut off (or type a point on it; Enter ends):",
            Active::Fit { extend: false, .. } => "trim - click the piece to cut off (or type a point on it, undo; Enter ends):",
            Active::Fit { extend: true, done } if done.is_empty() => "extend - click near the end to carry on (or type a point near it; Enter ends):",
            Active::Fit { extend: true, .. } => "extend - click near the end to carry on (or type a point near it, undo; Enter ends):",
            Active::Offset { how: None, .. } => "offset - distance (or t for through a point):",
            Active::Offset { picked: None, made: 0, .. } => "offset - click the object to offset (or type a point on it; Enter ends):",
            Active::Offset { picked: None, .. } => "offset - click the object to offset (or type a point on it, undo; Enter ends):",
            Active::Offset { how: Some(Reach::By(_)), .. } => "offset - click the side to put the copy on (or type a point on that side):",
            Active::Offset { how: Some(Reach::Through), .. } => "offset - point the copy goes through:",
            Active::Corner { chamfer: false, size: Size::Asked { .. }, .. } => "fillet - radius (0 for a sharp corner):",
            Active::Corner { size: Size::Asked { angle: false, first: None }, .. } => "chamfer - first distance (or a for a distance and an angle):",
            Active::Corner { size: Size::Asked { angle: false, first: Some(_) }, .. } => "chamfer - second distance:",
            Active::Corner { size: Size::Asked { angle: true, first: None }, .. } => "chamfer - distance along the first line:",
            Active::Corner { size: Size::Asked { angle: true, first: Some(_) }, .. } => "chamfer - angle of the cut from the first line, in degrees:",
            Active::Corner { chamfer: false, first: None, done, .. } if done.is_empty() => {
                "fillet - click the first line or arc, on the piece to keep (or type a point on it; Enter ends):"
            }
            Active::Corner { chamfer: false, first: None, .. } => {
                "fillet - click the first line or arc, on the piece to keep (or type a point on it, undo; Enter ends):"
            }
            Active::Corner { chamfer: false, .. } => "fillet - click the second, on the piece to keep (or type a point on it):",
            Active::Corner { chamfer: true, first: None, done, .. } if done.is_empty() => {
                "chamfer - click the first line, on the piece to keep (or type a point on it; Enter ends):"
            }
            Active::Corner { chamfer: true, first: None, .. } => {
                "chamfer - click the first line, on the piece to keep (or type a point on it, undo; Enter ends):"
            }
            Active::Corner { chamfer: true, .. } => "chamfer - click the second line, on the piece to keep (or type a point on it):",
            Active::Break { picked: None, done, .. } if done.is_empty() => "break - click the object to break (or type a point on it; Enter ends):",
            Active::Break { picked: None, .. } => "break - click the object to break (or type a point on it, undo; Enter ends):",
            Active::Break { first: None, .. } => "break - the point to break it at:",
            Active::Break { round: false, .. } => "break - second point, to take out the piece between (Enter breaks at the first point only):",
            Active::Break { round: true, .. } => "break - second point; the piece counterclockwise from the first to it is taken out:",
            Active::Array(Arrayed::Kind) => "array - r for rows and columns, or p for round a center:",
            Active::Array(Arrayed::Grid { rows: None, .. }) => "array - number of rows, counting the one the objects are in:",
            Active::Array(Arrayed::Grid { cols: None, .. }) => "array - number of columns, counting the one the objects are in:",
            Active::Array(Arrayed::Grid { rows: Some(rows), up: None, .. }) if *rows > 1 => {
                "array - distance from each row to the next one up (negative for down):"
            }
            Active::Array(Arrayed::Grid { .. }) => "array - distance from each column to the next one to the right (negative for left):",
            Active::Array(Arrayed::Round { center: None, .. }) => "array - center point to go round:",
            Active::Array(Arrayed::Round { count: None, .. }) => "array - how many in all, counting the original:",
            Active::Array(Arrayed::Round { fill: None, .. }) => {
                "array - angle to fill, in degrees counterclockwise (negative for clockwise; Enter for 360):"
            }
            Active::Array(Arrayed::Round { loose: false, .. }) => "array - turn the copies as they go round? y or n (Enter for y):",
            Active::Array(Arrayed::Round { loose: true, .. }) => {
                "array - point of the objects that is carried round (Enter for the middle of them):"
            }
            Active::Block { name } => Commands::block_prompt(name.is_some()),
            Active::Insert { block, at } => Commands::insert_prompt(block.is_some(), at.is_some()),
            Active::Layer(ask) => self.layer_prompt(*ask),
            Active::Style(ask) => self.style_prompt(*ask),
            Active::Props(ask) => self.props_prompt(*ask),
            Active::Text(ask) => self.text_prompt(*ask),
            Active::Hatch { ask, .. } => self.hatch_prompt(*ask),
            Active::Leader { points, note, .. } => Commands::leader_prompt(points.len(), *note),
            Active::Match(matching) => matching.prompt(),
            Active::Osnap { .. } => "osnap - snaps to keep on (end mid cen int per tan nea), or all, none, on, off:",
            Active::GridSnap => "snap - on, off, grid for the grid as shown, or a spacing such as 5:",
            Active::Ortho => "ortho - on or off:",
            Active::Polar => "polar - on, off, or the angle between guides such as 15:",
            Active::LtScale => "ltscale - line type scale of the drawing, a number more than 0 such as 0.5 or 2:",
            Active::LwDisplay => "lwdisplay - on to draw lines as wide as their lineweights say, off to draw them all thin:",
            Active::Zoom => "zoom - extents, window, in, out or a factor:",
            Active::ZoomWindow { first: None } => "zoom window - first corner:",
            Active::ZoomWindow { first: Some(_) } => "zoom window - other corner:",
            Active::Pan => "pan - move the drawing by dx,dy:",
            Active::Snapshot => "snapshot - png file name:",
            Active::Save => "save - name of the drawing file (.mcad, or .dxf for other programs):",
            Active::Open => "open - name of the drawing file (.mcad):",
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
            Active::Shift { base, .. } | Active::Stretch { base, .. } | Active::Turn { base } | Active::Resize { base } => *base,
            Active::Dim { first, ends: None, picking: false, .. } => *first,
            Active::Dim { .. } | Active::DimRound { .. } => None,
            Active::DimAngle { by_points: true, points, .. } if points.len() < 3 => points.last().copied(),
            Active::DimAngle { .. } => None,
            Active::Text(ask) => Commands::text_anchor(*ask),
            Active::Insert { at, .. } => *at,
            Active::Leader { points, note: false, .. } => points.last().copied(),
            Active::Idle
            | Active::Leader { .. }
            | Active::Hatch { .. }
            | Active::List { .. }
            | Active::Select { .. }
            | Active::Fit { .. }
            | Active::Offset { .. }
            | Active::Corner { .. }
            | Active::Break { .. }
            | Active::Array(_)
            | Active::Block { .. }
            | Active::Layer(_)
            | Active::Style(_)
            | Active::Props(_)
            | Active::Match(_)
            | Active::Osnap { .. }
            | Active::GridSnap
            | Active::Ortho
            | Active::Polar
            | Active::LtScale
            | Active::LwDisplay
            | Active::Zoom
            | Active::Pan
            | Active::Snapshot
            | Active::Save
            | Active::Open => None,
        }
    }

    /// Whether the running command is asking for a point of the drawing,
    /// which a snap can supply. `list` and `select` pick objects and `zoom`
    /// looks around; none of them needs an exact point. `break` does once
    /// it has its object: the place to break it at. `dim` does for the two
    /// points it measures between, not for where its line goes, and
    /// `stretch` for its base and second points, not for its box.
    /// `dimangular` does for a corner and the two points, `rotate` for its
    /// base point and a point that gives its angle, `scale` for its base
    /// point. `text` does for the point it is written from and for a point
    /// that gives its height or its angle, `leader` for its arrow point
    /// and the points after it, `block` for its base point, `insert` for
    /// the point the block is put at and a point that gives its angle.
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
                | Active::Stretch { area: Some(_), .. }
                | Active::Dim { picking: false, ends: None, .. }
                | Active::Turn { .. }
                | Active::Resize { base: None }
                | Active::Offset { how: Some(Reach::Through), picked: Some(_), .. }
                | Active::Break { picked: Some(_), .. }
        ) || matches!(self.active, Active::Array(asked) if asked.wants_point())
            || matches!(&self.active, Active::DimAngle { by_points: true, points, .. } if points.len() < 3)
            || matches!(self.active, Active::Text(ask) if Commands::text_takes_point(ask))
            || matches!(self.active, Active::Leader { note: false, .. })
            || matches!(self.active, Active::Block { name: Some(_) } | Active::Insert { block: Some(_), .. })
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
            // Pointing at a circle or an arc gives its centre when nothing
            // nearer is in reach, and a centre is no place to break the
            // circle at: for break, `cen` is used only when asked for.
            None if self.osnap_on && matches!(self.active, Active::Break { .. }) => self.osnap.without(Mode::Center),
            // Nor is it on the circle, where the arrow of a leader lands.
            None if self.osnap_on && self.leader_aims() => self.osnap.without(Mode::Center),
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
    /// the mouse would pick; while a click selects, the one it would
    /// select; while `offset` asks for an object, the one a click would
    /// take, and after that the one taken; while `fillet` or `chamfer`
    /// asks, the first of the two once it is given and the one a click
    /// would take; while `break` asks for an object, the one a click would
    /// take, and while it asks where to break it, the one taken.
    pub fn marked(&self, mouse: Option<Point>, drawing: &Drawing, view: &View) -> Vec<usize> {
        let seen = || mouse.and_then(|m| drawing.pick(m, self.pick_px / view.scale));
        let measured = || mouse.and_then(|m| drawing.pick_to_measure(m, self.pick_px / view.scale));
        // A click on an object of a locked layer does nothing to it, so it
        // is not marked, except for `list`, which only reads.
        let under = || seen().filter(|&i| drawing.open(i));
        match &self.active {
            Active::List { shown } => shown.iter().copied().chain(seen()).filter(|&i| i < drawing.entities.len()).collect(),
            // `layer set` only reads the object too: its layer.
            Active::Layer(_) if self.layer_by_object() => seen().into_iter().collect(),
            // And `dim`, which reads the two ends of what it is pointed at.
            Active::Dim { picking: true, .. } | Active::DimRound { curve: None, .. } => measured().into_iter().collect(),
            Active::DimAngle { by_points: false, lines, .. } if lines.len() < 2 => measured().into_iter().collect(),
            // And `leader`, with the shape its arrow would land on, and
            // then the one it is on.
            Active::Leader { on: None, .. } => measured().filter(|&i| !drawing.entities[i].annotates()).into_iter().collect(),
            Active::Leader { on: Some(index), .. } => Some(*index).filter(|&i| i < drawing.entities.len()).into_iter().collect(),
            // So does `match` with the object it copies from; after
            // that one it marks that one, and the one a click would change.
            Active::Match(matching) => match matching.source().filter(|&i| i < drawing.entities.len()) {
                None => seen().into_iter().collect(),
                Some(source) => std::iter::once(source).chain(under().filter(|&i| i != source)).collect(),
            },
            Active::Idle | Active::Select { .. } | Active::Offset { how: Some(_), picked: None, .. } | Active::Break { picked: None, .. } => {
                under().into_iter().collect()
            }
            Active::Offset { picked: Some(index), .. } | Active::Break { picked: Some(index), first: None, .. } => {
                Some(*index).filter(|&i| i < drawing.entities.len()).into_iter().collect()
            }
            Active::Corner { size: Size::Known(_), first, .. } => {
                let first = first.map(|(index, _)| index).filter(|&i| i < drawing.entities.len());
                first.into_iter().chain(under().filter(|&i| Some(i) != first)).collect()
            }
            // `textedit` marks the text a click would take, and then the
            // one it is changing.
            Active::Text(texts::Ask::Pick) => {
                let text = mouse.and_then(|m| drawing.pick_text(m, self.pick_px / view.scale));
                text.filter(|&i| drawing.open(i)).into_iter().collect()
            }
            Active::Text(ask) => Commands::text_marked(*ask).filter(|&i| i < drawing.entities.len()).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The objects selected, by their places in the drawing, in ascending
    /// order.
    pub fn selection(&self) -> &[usize] {
        &self.selection
    }

    /// The selection as the next command will find it: without what has
    /// since gone from the drawing or onto a locked or frozen layer.
    pub fn chosen(&self, drawing: &Drawing) -> Vec<usize> {
        let stays = |i: &usize| *i < drawing.entities.len() && !drawing.layer(*i).locked && !drawing.layer(*i).frozen;
        self.selection.iter().copied().filter(stays).collect()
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

    /// Forgets places in the selection that the drawing no longer has,
    /// and objects whose layer has been locked or frozen since they were
    /// selected: nothing that acts on the selection may change those.
    fn tidy(&mut self, drawing: &Drawing) {
        self.selection = self.chosen(drawing);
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
        if self.barred(index, drawing) {
            return;
        }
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
        // What the box would have taken but for the lock on its layer.
        let locked = match select::locked_in_box(drawing, a, b, crossing).len() {
            0 => String::new(),
            n => format!(" {} on locked layers {} left alone.", objects(n), if n == 1 { "is" } else { "are" }),
        };
        if found.is_empty() {
            let nothing = match (crossing, locked.is_empty()) {
                (true, true) => "nothing touches it",
                (false, true) => "nothing is wholly inside it",
                (true, false) => "nothing that can be selected touches it",
                (false, false) => "nothing that can be selected is wholly inside it",
            };
            self.info(format!("{span}: {nothing}.{locked}"));
            return;
        }
        let changed = self.take(&found, remove);
        self.info(format!(
            "{span}: {} {}, {changed} {}; {} in the selection.{locked}",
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
            Edit::Rotate | Edit::Scale => {
                if self.has_inserts(if edit == Edit::Rotate { "rotated" } else { "scaled" }, "Leave inserted blocks out of the selection, or explode them first.", drawing) {
                    self.balked = true;
                    return Active::Idle;
                }
                self.info(format!("{} selected.", objects(self.selection.len())));
                if edit == Edit::Rotate { Active::Turn { base: None } } else { Active::Resize { base: None } }
            }
            Edit::Delete => {
                self.delete_selected(drawing);
                Active::Idle
            }
            Edit::Trim | Edit::Extend => {
                self.info(format!("Boundaries: the {} selected.", objects(self.selection.len())));
                Active::Fit { extend: edit == Edit::Extend, done: Vec::new() }
            }
            Edit::Join => {
                self.join_selected(drawing);
                Active::Idle
            }
            Edit::Explode => {
                self.explode_selected(drawing);
                Active::Idle
            }
            Edit::Array => {
                self.info(format!("{} selected.", objects(self.selection.len())));
                Active::Array(Arrayed::Kind)
            }
            Edit::Block => {
                if self.has_inserts("made part of a block", "Leave inserted blocks out of the selection, or explode them first.", drawing) {
                    self.balked = true;
                    return Active::Idle;
                }
                self.info(format!("{} selected.", objects(self.selection.len())));
                Active::Block { name: None }
            }
            Edit::Properties => self.props_start(drawing),
        }
    }

    /// The object at place `index` and what trim or extend, whichever is
    /// asking, would make of it for a click or a typed point at `pick`.
    fn fitting(&self, index: usize, pick: Point, drawing: &Drawing) -> Option<Result<trim::Change, trim::Why>> {
        let Active::Fit { extend, .. } = self.active else { return None };
        drawing.entities.get(index)?;
        Some(if extend {
            trim::extend(drawing, index, pick, &self.selection)
        } else {
            trim::trim(drawing, index, pick, &self.selection)
        })
    }

    /// While trim or extend asks: the piece a click with the mouse at
    /// `mouse` would cut off, or with `true` the piece it would add. While
    /// fillet or chamfer asks for the second object: the arc or the line a
    /// click would put in the corner, which is added too. While break asks
    /// for its second point: the piece a click would take out, between the
    /// first point and the point the click would give.
    pub fn piece(&self, mouse: Point, drawing: &Drawing, view: &View) -> Option<(Entity, bool)> {
        if let Active::Break { picked: Some(index), first: Some(first), .. } = self.active {
            let second = self.aim_at(mouse, drawing, view).point;
            return split::split(drawing.entities.get(index)?, first, Some(second)).ok()?.gone.map(|gone| (gone, false));
        }
        if let Active::Corner { size: Size::Known(cut), first: Some(first), .. } = self.active {
            let index = drawing.pick(mouse, self.pick_px / view.scale).filter(|&i| drawing.open(i))?;
            drawing.entities.get(first.0)?;
            return corner::fit(drawing, first, (index, mouse), cut).ok()?.piece.map(|piece| (piece, true));
        }
        let Active::Fit { extend, .. } = self.active else { return None };
        let index = drawing.pick(mouse, self.pick_px / view.scale).filter(|&i| drawing.open(i))?;
        Some((self.fitting(index, mouse, drawing)?.ok()?.piece, extend))
    }

    /// Trims or extends the object at place `index`, pointed at with
    /// `pick`, and says what was done, or refuses and says why. A piece
    /// left beyond a gap goes to the end of the drawing, so that every
    /// other object keeps its place; it is a boundary if the object was.
    fn fit(&mut self, index: usize, pick: Point, drawing: &mut Drawing) -> bool {
        self.tidy(drawing);
        if self.barred(index, drawing) {
            return false;
        }
        let Some(result) = self.fitting(index, pick, drawing) else { return false };
        let what = format!("Object {} ({})", index + 1, select::kind(&drawing.entities[index]));
        let change = match result {
            Ok(change) => change,
            Err(why) => return self.refuse(why.text(&what)),
        };
        let became_arc = matches!(drawing.entities[index], Entity::Circle { .. });
        let was = std::mem::replace(&mut drawing.entities[index], change.kept);
        let split = change.far.is_some();
        if let Some(far) = change.far {
            drawing.add_like(far, index);
            if self.selection.contains(&index) {
                self.selection.push(drawing.entities.len() - 1);
            }
        }
        let extend = match &mut self.active {
            Active::Fit { extend, done } => {
                done.push(Fitted { index, was, split });
                *extend
            }
            _ => false,
        };
        let text = match (&change.at[..], extend) {
            (&[at], true) => format!("{what} extended to {}", fmt_point_exact(at)),
            (&[at], false) => format!("{what} trimmed at {}", fmt_point_exact(at)),
            (&[from, to], _) => format!(
                "{what} trimmed between {} and {}; {}",
                fmt_point_exact(from),
                fmt_point_exact(to),
                if became_arc { "it is now an arc".to_string() } else { format!("the piece beyond is object {}", drawing.entities.len()) }
            ),
            _ => format!("{what} changed"),
        };
        self.info(text + ".");
        true
    }

    /// `undo` in trim, extend and break: the object changed last is as it
    /// was before, and a piece that was left beyond a gap or a break is
    /// gone again.
    fn fit_undo(&mut self, drawing: &mut Drawing) -> bool {
        let (done, verb) = match &mut self.active {
            Active::Fit { extend, done } => (done, if *extend { "extended" } else { "trimmed" }),
            Active::Break { picked, first, done, .. } => {
                (*picked, *first) = (None, None);
                (done, "broken")
            }
            _ => return false,
        };
        let Some(last) = done.pop() else {
            return self.refuse(format!("Nothing to undo: nothing has been {verb} since the command began."));
        };
        // Nothing else adds to the drawing while this command runs, so the
        // piece beyond is still the last object.
        let gone = last.split.then(|| drawing.entities.len());
        if last.split {
            drawing.pop();
        }
        let what = format!("Object {} ({})", last.index + 1, select::kind(&last.was));
        if let Some(place) = drawing.entities.get_mut(last.index) {
            *place = last.was;
        }
        self.tidy(drawing);
        match gone.filter(|_| verb == "broken") {
            Some(gone) => self.info(format!("{what} is as it was, and object {gone} is gone again.")),
            None => self.info(format!("{what} is as it was.")),
        }
        true
    }

    /// The object at place `index` is the one `break` is to break, unless
    /// it is one that cannot be broken.
    fn break_pick(&mut self, index: usize, drawing: &Drawing) -> bool {
        if self.barred(index, drawing) || self.only_measures(index, "broken", drawing) {
            return false;
        }
        let Some(entity) = drawing.entities.get(index) else { return false };
        if matches!(entity, Entity::Polyline { .. }) {
            return self.refuse(split::Why::Outline.text(index + 1, select::kind(entity)));
        }
        let round = matches!(entity, Entity::Circle { .. });
        if let Active::Break { picked, round: is_round, first, .. } = &mut self.active {
            (*picked, *is_round, *first) = (Some(index), round, None);
        }
        true
    }

    /// Breaks the object at place `index` at `first`, or with `second`
    /// takes the piece between the two out of it, and says what was done,
    /// or refuses and says why. The piece beyond a break goes to the end of
    /// the drawing, so that every other object keeps its place; it is
    /// selected if the object was. Either way `break` goes back to asking
    /// for an object.
    fn break_at(&mut self, index: usize, first: Point, second: Option<Point>, drawing: &mut Drawing) -> bool {
        self.tidy(drawing);
        if let Active::Break { picked, first, .. } = &mut self.active {
            (*picked, *first) = (None, None);
        }
        let Some(entity) = drawing.entities.get(index) else { return false };
        let kind = select::kind(entity);
        let what = format!("Object {} ({kind})", index + 1);
        let whole = matches!(entity, Entity::Circle { .. });
        let change = match split::split(entity, first, second) {
            Ok(change) => change,
            Err(why) => return self.refuse(why.text(index + 1, kind)),
        };
        let ends = |shape: &Entity| match shape {
            Entity::Line { a, b } => format!("from {} to {}", fmt_point_exact(*a), fmt_point_exact(*b)),
            Entity::Arc { from, to, .. } => format!("from {} round to {}", fmt_point_exact(*from), fmt_point_exact(*to)),
            _ => String::new(),
        };
        let place = drawing.entities.len() + 1;
        let on: Vec<String> = change.at.iter().map(|spot| fmt_point_exact(spot.on)).collect();
        let mut text = match (&on[..], &change.far) {
            ([at], Some(far)) => {
                format!("{what} broken at {at}: it now runs {}, and the piece beyond, {}, is object {place}.", ends(&change.kept), ends(far))
            }
            ([from, to], _) if whole => format!(
                "{what} broken between {from} and {to}: the piece counterclockwise from the first to the second is taken out, and it is now an arc {}.",
                ends(&change.kept)
            ),
            ([from, to], Some(far)) => format!(
                "{what} broken between {from} and {to}: it now runs {}, and the piece beyond, {}, is object {place}.",
                ends(&change.kept),
                ends(far)
            ),
            ([from, to], None) => format!("{what} broken between {from} and {to}, which takes that end of it off: it now runs {}.", ends(&change.kept)),
            _ => format!("{what} broken."),
        };
        for spot in change.at.iter().filter(|spot| spot.given != spot.on) {
            text += &format!(
                " {} is not on it, so the point of it nearest that is used, {}.",
                fmt_point_exact(spot.given),
                fmt_point_exact(spot.on)
            );
        }
        let was = std::mem::replace(&mut drawing.entities[index], change.kept);
        let split = change.far.is_some();
        if let Some(far) = change.far {
            drawing.add_like(far, index);
            if self.selection.contains(&index) {
                self.selection.push(drawing.entities.len() - 1);
            }
        }
        if let Active::Break { done, .. } = &mut self.active {
            done.push(Fitted { index, was, split });
        }
        self.info(text);
        true
    }

    /// Makes one object of the selection, in the place of the first of
    /// them, and says what it is, or refuses and says why. The objects
    /// after the others move up; the new object is what is selected.
    fn join_selected(&mut self, drawing: &mut Drawing) {
        self.tidy(drawing);
        let joined = match join::join(drawing, &self.selection) {
            Ok(joined) => joined,
            Err(why) => {
                self.error(join::explain(&why, drawing));
                return;
            }
        };
        let places = std::mem::take(&mut self.selection);
        let what = match &joined.shape {
            Entity::Line { a, b } => format!("one line from {} to {}", fmt_point_exact(*a), fmt_point_exact(*b)),
            Entity::Arc { center, from, to, .. } => {
                format!("one arc from {} round to {}, about {}", fmt_point_exact(*from), fmt_point_exact(*to), fmt_point_exact(*center))
            }
            shape => {
                let sides = shape.sides().len();
                let closed = matches!(shape, Entity::Polyline { closed: true, .. });
                format!("one {} polyline of {sides} sides", if closed { "closed" } else { "open" })
            }
        };
        let who = if places.len() <= 8 { format!("Objects {}", join::listed(&places)) } else { format!("{} objects", places.len()) };
        let first = places[0];
        drawing.entities[first] = joined.shape;
        drawing.remove_all(&places[1..]);
        self.selection = vec![first];
        self.info(format!("{who} joined into {what}: it is object {} of {}.", first + 1, drawing.entities.len()));
    }

    /// Takes each polyline of the selection apart into its sides, and each
    /// inserted block into its parts, and says which objects they are.
    /// The first side takes the place of the polyline and the others go to
    /// the end of the drawing, so that every other object keeps its
    /// place; the sides are what is selected. So with the parts of a block.
    fn explode_selected(&mut self, drawing: &mut Drawing) {
        self.tidy(drawing);
        let places = std::mem::take(&mut self.selection);
        let (mut chosen, mut whole, mut reports) = (Vec::new(), Vec::new(), Vec::new());
        for &place in &places {
            chosen.push(place);
            if let Some((report, made)) = self.insert_exploded(place, drawing) {
                reports.push(report);
                chosen.extend(made);
                continue;
            }
            let Some(sides) = join::explode(&drawing.entities[place]) else {
                whole.push(place);
                continue;
            };
            let closed = matches!(drawing.entities[place], Entity::Polyline { closed: true, .. });
            let lines = sides.iter().filter(|side| matches!(side, Entity::Line { .. })).count();
            let counted = |n: usize, one: &str| match n {
                0 => None,
                1 => Some(format!("1 {one}")),
                n => Some(format!("{n} {one}s")),
            };
            let made: Vec<String> = [counted(lines, "line"), counted(sides.len() - lines, "arc")].into_iter().flatten().collect();
            let count = sides.len();
            let mut sides = sides.into_iter();
            if let Some(first) = sides.next() {
                drawing.entities[place] = first;
            }
            let from = drawing.entities.len() + 1;
            for side in sides {
                chosen.push(drawing.entities.len());
                drawing.add_like(side, place);
            }
            let to = drawing.entities.len();
            let where_now = match count {
                1 => format!("it is still object {}", place + 1),
                2 => format!("side 1 is still object {}, and side 2 is object {to}", place + 1),
                3 => format!("side 1 is still object {}, and sides 2 and 3 are objects {from} and {to}", place + 1),
                _ => format!("side 1 is still object {}, and sides 2 to {count} are objects {from} to {to}", place + 1),
            };
            reports.push(format!(
                "Object {} (polyline, {}) exploded into {}: {where_now}.",
                place + 1,
                if closed { "closed" } else { "open" },
                made.join(" and ")
            ));
        }
        chosen.sort_unstable();
        self.selection = chosen;
        let kind_of = |place: usize| select::kind(&drawing.entities[place]);
        if reports.is_empty() {
            self.error(match whole[..] {
                [only] => format!("Object {} ({}) is one piece already; explode takes polylines and inserted blocks apart. Nothing changed.", only + 1, kind_of(only)),
                _ => format!("None of the {} selected is a polyline or an inserted block; explode takes those apart. Nothing changed.", objects(whole.len())),
            });
            return;
        }
        for report in reports {
            self.info(report);
        }
        match whole[..] {
            [] => {}
            [only] => self.info(format!("Object {} ({}) is one piece already and stays as it is.", only + 1, kind_of(only))),
            _ => self.info(format!("Objects {} are one piece each already and stay as they are.", join::listed(&whole))),
        }
    }

    /// The copy of the object at place `index` on the side of it that `to`
    /// is on, `how` far from it or through `to`: added to the end of the
    /// drawing and said, or refused with the reason. Either way `offset`
    /// goes back to asking for an object.
    fn offset_to(&mut self, index: usize, how: Reach, to: Point, drawing: &mut Drawing) -> bool {
        if let Active::Offset { picked, .. } = &mut self.active {
            *picked = None;
        }
        let Some(entity) = drawing.entities.get(index) else { return false };
        let what = format!("Object {} ({})", index + 1, select::kind(entity));
        let made = match offset::offset(entity, how, to) {
            Ok(made) => made,
            Err(why) => return self.refuse(why.text(&what)),
        };
        let kind = select::kind(&made.shape);
        // The copy is on the layer of the object it was made from, and has
        // what that has of its own.
        drawing.add_like(made.shape, index);
        if let Active::Offset { made, .. } = &mut self.active {
            *made += 1;
        }
        let place = drawing.entities.len();
        let mut text = match how {
            Reach::By(d) => format!("{what} offset by {}: the new {kind} is object {place}.", fmt_exact(d)),
            Reach::Through => {
                format!("{what} offset through {}, {} from it: the new {kind} is object {place}.", fmt_point_exact(to), fmt_num(made.distance, 9))
            }
        };
        let numbers: Vec<String> = made.gone.iter().map(usize::to_string).collect();
        match &numbers[..] {
            [] => {}
            [one] => text += &format!(" Side {one} closed up at that distance and is left out."),
            [most @ .., last] => text += &format!(" Sides {} and {last} closed up at that distance and are left out.", most.join(", ")),
        }
        match made.rounded {
            0 => {}
            1 => text += " One corner is rounded: the sides either side of it, carried on, no longer meet.",
            n => text += &format!(" {n} corners are rounded: the sides either side of them, carried on, no longer meet."),
        }
        self.info(text);
        true
    }

    /// `undo` in offset: the copy made last is gone again.
    fn offset_undo(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Offset { picked, made, .. } = &mut self.active else { return false };
        if *made == 0 {
            return self.refuse("Nothing to undo: nothing has been offset since the command began.");
        }
        // Nothing else adds to the drawing while this command runs, so the
        // copy made last is still the last object.
        (*made, *picked) = (*made - 1, None);
        let place = drawing.entities.len();
        drawing.pop();
        self.tidy(drawing);
        self.info(format!("Object {place} is gone again."));
        true
    }

    /// An object pointed at for fillet or chamfer, with the point it was
    /// pointed at with. The first of two is kept. With the second, the
    /// corner between them is made and said, or refused with the reason;
    /// either way the command goes back to asking for a first.
    fn corner_at(&mut self, index: usize, at: Point, drawing: &mut Drawing) -> bool {
        self.tidy(drawing);
        let verb = if matches!(self.active, Active::Corner { chamfer: true, .. }) { "chamfered" } else { "filleted" };
        if self.barred(index, drawing) || self.only_measures(index, verb, drawing) {
            return false;
        }
        let Active::Corner { size: Size::Known(cut), first, .. } = &mut self.active else { return false };
        let cut = *cut;
        let Some(one) = first.take().filter(|one| one.0 < drawing.entities.len()) else {
            *first = Some((index, at));
            return true;
        };
        let two = (index, at);
        let change = match corner::fit(drawing, one, two, cut) {
            Ok(change) => change,
            Err(why) => return self.refuse(corner::explain(&why, drawing, one, two, cut)),
        };
        let name = |place: usize| format!("{} ({})", place + 1, select::kind(&drawing.entities[place]));
        let what = match change.kept[..] {
            [(only, _)] => format!("Object {}", name(only)),
            _ => format!("Objects {} and {}", name(one.0), name(two.0)),
        };
        let was: Vec<(usize, Entity)> =
            change.kept.into_iter().map(|(place, shape)| (place, std::mem::replace(&mut drawing.entities[place], shape))).collect();
        let added = change.own && change.piece.is_some();
        if let (true, Some(piece)) = (change.own, change.piece) {
            // Between two objects of one layer the arc or the line is on
            // that layer; between two layers it is on the current one. It
            // has a colour, a width or a line type of its own only where
            // the two objects have the same one.
            let (a, b) = (drawing.filed(one.0), drawing.filed(two.0));
            drawing.add_filed(piece, (if a.0 == b.0 { a.0 } else { drawing.current }, a.1.shared_with(b.1)));
        }
        if let Active::Corner { done, .. } = &mut self.active {
            done.push(Cornered { was, added });
        }
        let (from, to) = (fmt_point_exact(change.ends.0), fmt_point_exact(change.ends.1));
        let about = change.center.map_or(String::new(), |center| format!(", about {},", fmt_point_exact(center)));
        let (done, thing) = if cut.round() { ("filleted", "arc") } else { ("chamfered", "line") };
        let how = cut.how();
        let text = match (&change.sides, added) {
            (Some(sides), _) => {
                let thing = if cut.round() { "arc" } else { "cut" };
                let mut text = format!(
                    "{what} {done} {how} between sides {} and {}: the {thing} from {from} to {to}{about} is now side {} of {}.",
                    sides.between.0, sides.between.1, sides.new, sides.count
                );
                match sides.gone[..] {
                    [] => {}
                    [one] => text += &format!(" Side {one} is used up whole."),
                    [one, other, ..] => text += &format!(" Sides {one} and {other} are used up whole."),
                }
                text
            }
            (None, true) => format!(
                "{what} {done} {how}: they now end at {from} and {to}, and the {thing} between those points{about} is object {}.",
                drawing.entities.len()
            ),
            (None, false) => format!("{what} now end in a sharp corner at {}.", fmt_point_exact(change.corner)),
        };
        self.info(text);
        true
    }

    /// `undo` in fillet and chamfer: the corner made last is as it was.
    fn corner_undo(&mut self, drawing: &mut Drawing) -> bool {
        let Active::Corner { chamfer, first, done, .. } = &mut self.active else { return false };
        *first = None;
        let Some(last) = done.pop() else {
            let verb = if *chamfer { "chamfered" } else { "filleted" };
            return self.refuse(format!("Nothing to undo: nothing has been {verb} since the command began."));
        };
        // Nothing else adds to the drawing while this command runs, so the
        // arc or the line in the corner is still the last object.
        let gone = last.added.then(|| drawing.entities.len());
        if last.added {
            drawing.pop();
        }
        let places: Vec<String> = last.was.iter().map(|(place, _)| (place + 1).to_string()).collect();
        for (place, was) in last.was {
            if let Some(shape) = drawing.entities.get_mut(place) {
                *shape = was;
            }
        }
        self.tidy(drawing);
        let mut text = match &places[..] {
            [only] => format!("Object {only} is as it was"),
            _ => format!("Objects {} are as they were", places.join(" and ")),
        };
        if let Some(gone) = gone {
            text += &format!(", and object {gone} is gone again");
        }
        self.info(text + ".");
        true
    }

    /// A count typed for `array`: a whole number, `least` or more.
    /// Anything else is dealt with here, another command taking over or
    /// the word being refused, and how that went is the error.
    fn array_count(&mut self, word: &str, of: &str, least: usize, drawing: &mut Drawing) -> Result<usize, bool> {
        match number(word) {
            Some(v) if v.fract() != 0.0 => {
                Err(self.refuse(format!("\"{word}\" is not a whole number, and {of} are counted. Type one such as 4.")))
            }
            Some(v) if v >= least as f64 => Ok(v.min(1e9) as usize),
            Some(_) if least > 1 => Err(self.refuse(format!(
                "An array round a center needs {least} or more in all, counting the original; {word} would add nothing."
            ))),
            Some(_) => Err(self.refuse(format!("The number of {of} has to be 1 or more; the objects are in the first."))),
            None => Err(self.other_command_or(word, &format!("is not a number of {of}. Type a whole number such as 4."), drawing)),
        }
    }

    /// Whether an array of `places` places, the originals' among them, is
    /// within what one array may add; refused if not.
    fn array_room(&mut self, places: usize) -> bool {
        let adds = (places - 1).saturating_mul(self.selection.len());
        adds <= array::MOST
            || self.refuse(format!(
                "{places} places of {} would add {adds} objects; the most one array may add is {}.",
                objects(self.selection.len()),
                array::MOST
            ))
    }

    /// An answer to `array` that is a number or a letter; the points it
    /// asks for go the way of all points.
    fn array_word(&mut self, asked: Arrayed, word: &str, drawing: &mut Drawing) -> bool {
        let lower = word.to_ascii_lowercase();
        let next = match asked {
            Arrayed::Kind => match lower.as_str() {
                "r" | "rows" | "rect" | "rectangular" => Arrayed::Grid { rows: None, cols: None, up: None },
                "p" | "polar" | "round" => Arrayed::Round { center: None, count: None, fill: None, loose: false },
                _ => {
                    let complaint = "is not a kind of array. Type r for rows and columns, or p for round a center.";
                    return self.other_command_or(word, complaint, drawing);
                }
            },
            Arrayed::Grid { rows: None, .. } => match self.array_count(word, "rows", 1, drawing) {
                Ok(rows) if self.array_room(rows) => Arrayed::Grid { rows: Some(rows), cols: None, up: None },
                Ok(_) => return false,
                Err(went) => return went,
            },
            Arrayed::Grid { rows: Some(rows), cols: None, .. } => match self.array_count(word, "columns", 1, drawing) {
                Ok(1) if rows == 1 => {
                    return self.refuse("One row of one column is the objects as they are and would add nothing; give 2 columns or more.");
                }
                Ok(cols) if self.array_room(rows.saturating_mul(cols)) => Arrayed::Grid { rows: Some(rows), cols: Some(cols), up: None },
                Ok(_) => return false,
                Err(went) => return went,
            },
            Arrayed::Grid { rows: Some(rows), cols: Some(cols), up } => {
                let gap = match number(word) {
                    Some(gap) if gap != 0.0 => gap,
                    Some(_) => return self.refuse("The distance cannot be zero; the copies would lie on top of the originals."),
                    None => return self.other_command_or(word, "is not a distance. Type a number such as 25.", drawing),
                };
                match up {
                    None if rows > 1 && cols > 1 => Arrayed::Grid { rows: Some(rows), cols: Some(cols), up: Some(gap) },
                    None if rows > 1 => return self.array_grid(rows, cols, gap, 0.0, drawing),
                    None => return self.array_grid(rows, cols, 0.0, gap, drawing),
                    Some(up) => return self.array_grid(rows, cols, up, gap, drawing),
                }
            }
            Arrayed::Round { center, count: None, fill, loose } => match self.array_count(word, "objects", 2, drawing) {
                Ok(count) if self.array_room(count) => Arrayed::Round { center, count: Some(count), fill, loose },
                Ok(_) => return false,
                Err(went) => return went,
            },
            Arrayed::Round { center, count, fill: None, loose } => match number(word) {
                Some(fill) if fill == 0.0 => {
                    return self.refuse("The angle to fill cannot be zero; the copies would lie on top of the originals.");
                }
                Some(fill) if fill.abs() > 360.0 => {
                    return self.refuse("The angle to fill cannot be more than 360 degrees, which is all the way round.");
                }
                Some(fill) => Arrayed::Round { center, count, fill: Some(fill), loose },
                None => {
                    let complaint = "is not an angle. Type a number of degrees such as 90, or press Enter for 360.";
                    return self.other_command_or(word, complaint, drawing);
                }
            },
            Arrayed::Round { center: Some(center), count: Some(count), fill: Some(fill), loose: false } => match lower.as_str() {
                "y" | "yes" => return self.array_round(center, count, fill, None, drawing),
                "n" | "no" => Arrayed::Round { center: Some(center), count: Some(count), fill: Some(fill), loose: true },
                _ => {
                    let complaint = "is not an answer. Type y to turn the copies as they go round, or n to leave them as they stand.";
                    return self.other_command_or(word, complaint, drawing);
                }
            },
            Arrayed::Round { .. } => return false,
        };
        self.active = Active::Array(next);
        true
    }

    /// The selection as it stands, for `array` to copy.
    fn array_of(&mut self, drawing: &Drawing) -> Vec<Entity> {
        self.tidy(drawing);
        self.selection.iter().map(|&i| drawing.entities[i].clone()).collect()
    }

    /// Adds the copies of the selection that make it into rows and
    /// columns, and ends the command.
    fn array_grid(&mut self, rows: usize, cols: usize, up: f64, across: f64, drawing: &mut Drawing) -> bool {
        let chosen = self.array_of(drawing);
        let made = match array::grid(&chosen, rows, cols, up, across) {
            Ok(made) => made,
            Err(why) => return self.array_refused(why, None, drawing),
        };
        let upwards = format!("{}, {} apart", if up < 0.0 { "downwards" } else { "upwards" }, fmt_exact(up.abs()));
        let sideways = format!("to the {}, {} apart", if across < 0.0 { "left" } else { "right" }, fmt_exact(across.abs()));
        let shape = match (rows, cols) {
            (1, _) => format!("a row of {cols} {sideways}"),
            (_, 1) => format!("a column of {rows} {upwards}"),
            _ => format!("{rows} rows {upwards}, and {cols} columns {sideways}"),
        };
        self.array_done(format!("Arrayed {} in {shape}", objects(chosen.len())), made, drawing)
    }

    /// Adds the copies of the selection that make it into `count` round
    /// `center`, and ends the command. With a point in `loose` the copies
    /// are not turned, and that point of them is carried round.
    fn array_round(&mut self, center: Point, count: usize, fill: f64, loose: Option<Point>, drawing: &mut Drawing) -> bool {
        let chosen = self.array_of(drawing);
        if loose.is_none() && self.has_inserts("turned as it goes round", "Type n to carry the copies round as they stand.", drawing) {
            return false;
        }
        let made = match array::round(&chosen, center, count, fill, loose) {
            Ok(made) => made,
            Err(why) => return self.array_refused(why, Some(center), drawing),
        };
        let through = if fill.abs() == 360.0 { "a full turn".to_string() } else { format!("{}°", fmt_exact(fill.abs())) };
        let way = if fill < 0.0 { "clockwise" } else { "counterclockwise" };
        let turned = match loose {
            None => "each turned as it goes".to_string(),
            Some(point) => format!("not turned, carried by {}", fmt_point_exact(point)),
        };
        let apart = fmt_num(array::step(count, fill).abs(), 9);
        let said = format!(
            "Arrayed {} round {}, {count} in all through {through} {way}, {apart}° apart, {turned}",
            objects(chosen.len()),
            fmt_point_exact(center)
        );
        self.array_done(said, made, drawing)
    }

    /// Puts the copies an array has made at the end of the drawing, says
    /// which objects they are and ends the command. The originals stay
    /// selected.
    fn array_done(&mut self, said: String, made: Vec<Entity>, drawing: &mut Drawing) -> bool {
        let first = drawing.entities.len() + 1;
        let count = made.len();
        // Each run of copies is the selection over again, in its order,
        // and each copy is on the layer of its original, with what that
        // has of its own.
        let filed: Vec<(usize, Own)> = self.selection.iter().map(|&i| drawing.filed(i)).collect();
        for (nth, copy) in made.into_iter().enumerate() {
            match filed.is_empty() {
                true => drawing.add(copy),
                false => drawing.add_filed(copy, filed[nth % filed.len()]),
            }
        }
        // A dimension arrayed with what it measures measures each copy.
        drawing.tie_copies(&self.selection, first - 1);
        let last = drawing.entities.len();
        self.info(if count == 1 {
            format!("{said}: the copy is object {last}.")
        } else {
            format!("{said}: the {count} copies are objects {first} to {last}.")
        });
        self.active = Active::Idle;
        true
    }

    /// Says why an array cannot be made. One that fails for an object of
    /// the selection ends the command, since only another selection would
    /// help; one that fails for the point carried round asks for it again.
    fn array_refused(&mut self, why: array::Why, center: Option<Point>, drawing: &Drawing) -> bool {
        match why {
            array::Why::Still(nth) => {
                self.active = Active::Idle;
                let object = match self.selection.get(nth).and_then(|&i| Some((i, drawing.entities.get(i)?))) {
                    Some((i, entity)) => format!("Object {} ({})", i + 1, select::kind(entity)),
                    None => "An object".to_string(),
                };
                match center {
                    Some(center) => self.refuse(format!(
                        "{object} turned about {} comes to lie exactly where it is, so a copy of it would be on top of it. \
                         Take it out of the selection first. Nothing changed.",
                        fmt_point_exact(center)
                    )),
                    None => self.refuse(format!(
                        "{object} would have a copy exactly on top of it: the distance is too small to tell from none. Nothing changed."
                    )),
                }
            }
            array::Why::Centered => self.refuse(
                "That point is the center itself, so carried round it no copy would move. Give another point of the objects. Nothing changed.",
            ),
        }
    }

    /// Takes the selected objects out of the drawing. The objects after
    /// them move up, so nothing stays selected.
    fn delete_selected(&mut self, drawing: &mut Drawing) {
        self.tidy(drawing);
        drawing.remove_all(&self.selection);
        let count = std::mem::take(&mut self.selection).len();
        self.info(format!("Deleted {}; {} left.", objects(count), drawing.entities.len()));
    }

    /// The Delete key: at the empty prompt it deletes what is selected.
    pub fn delete_key(&mut self, drawing: &mut Drawing) {
        self.tidy(drawing);
        if matches!(self.active, Active::Idle) && !self.selection.is_empty() {
            self.delete_selected(drawing);
            self.attach(drawing);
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
                drawing.add_like(copied, i);
            }
            // A dimension copied with what it measures measures the copy.
            drawing.tie_copies(&self.selection, first - 1);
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

    /// What a click with the mouse at `mouse` would make of objects of the
    /// drawing, as part of the rubber band: the selection as it would lie
    /// after the second point of a move or copy, what a stretch would make
    /// of the objects that have a point in its box, the copy `offset` would
    /// make of the object it has been given, or the copies `array` would
    /// make round its centre with the mouse on the point that is carried.
    /// While `hatch` asks, the outline of the area a click would hatch.
    pub fn carried(&self, mouse: Point, drawing: &Drawing) -> Vec<Entity> {
        match self.active {
            Active::Offset { how: Some(how), picked: Some(index), .. } => {
                let made = drawing.entities.get(index).and_then(|e| offset::offset(e, how, mouse).ok());
                made.map(|made| made.shape).into_iter().collect()
            }
            Active::Shift { base: Some(from), .. } if from != mouse => {
                self.selection.iter().filter_map(|&i| drawing.entities.get(i)).map(|e| select::moved(e, from, mouse)).collect()
            }
            Active::Stretch { area: Some((c1, c2)), base: Some(from), .. } if from != mouse => {
                self.stretching(c1, c2, from, mouse, drawing).0.into_iter().map(|(_, made, _)| made).collect()
            }
            Active::Turn { base: Some(from) } if from != mouse => {
                let chosen: Vec<Entity> = self.selection.iter().filter_map(|&i| drawing.entities.get(i)).cloned().collect();
                array::turned(&chosen, from, from.angle_to(mouse))
            }
            Active::Array(Arrayed::Round { center: Some(center), count: Some(count), fill: Some(fill), loose: true }) => {
                let chosen: Vec<Entity> = self.selection.iter().filter_map(|&i| drawing.entities.get(i)).cloned().collect();
                array::round(&chosen, center, count, fill, Some(mouse)).unwrap_or_default()
            }
            // The area a click would hatch, by its outline.
            Active::Hatch { .. } => self.hatch_shown(mouse, drawing).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// What the running command would draw if the mouse, at `mouse`, were
    /// clicked now, together with any helper lines: the rubber band.
    pub fn preview(&self, mouse: Point) -> Vec<Entity> {
        let line = |a: Point, b: Point| Entity::Line { a, b };
        let style = self.style_now;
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
            Active::Shift { base: Some(base), .. } | Active::Stretch { base: Some(base), .. } | Active::Turn { base: Some(base) } => {
                vec![line(*base, mouse)]
            }
            Active::Stretch { first: Some(a), area: None, .. } => vec![rectangle(*a, mouse)],
            // From the point of a text to the mouse: how high, or which way.
            Active::Text(ask) => Commands::text_anchor(*ask).map(|at| line(at, mouse)).into_iter().collect(),
            Active::Dim { first: Some(a), ends: None, picking: false, .. } => vec![line(*a, mouse)],
            // The dimension as a click here would place it, if it would be one.
            Active::Dim { ends: Some((a, b, _)), how, .. } => {
                let kind = how.unwrap_or_else(|| dimension::across_or_up(*a, *b, mouse));
                let reads = dimension::measure(*a, *b, kind) != 0.0;
                reads.then(|| Entity::Dimension { a: *a, b: *b, at: mouse, kind, style }).into_iter().collect()
            }
            // The leader with its next point where a click would put it.
            Active::Leader { .. } => self.leader_shown(mouse).into_iter().collect(),
            // The block with its base point where a click would put it.
            Active::Insert { block: Some(block), at: None } => vec![Entity::Insert { block: block.clone(), at: mouse, angle: 0.0 }],
            // The block turned the way a click would turn it, and the
            // line from its point that says which way that is.
            Active::Insert { block: Some(block), at: Some(at) } if *at != mouse => {
                vec![Entity::Insert { block: block.clone(), at: *at, angle: at.angle_to(mouse) }, line(*at, mouse)]
            }
            Active::Insert { block: Some(block), at: Some(at) } => vec![Entity::Insert { block: block.clone(), at: *at, angle: 0.0 }],
            Active::DimRound { across, curve: Some((_, curve)) } if curve.center != mouse => {
                vec![Entity::Radial { center: curve.center, radius: curve.radius, at: mouse, across: *across, sweep: curve.sweep, style }]
            }
            // The angle a click here would measure, of the four there are.
            Active::DimAngle { .. } => match (self.angle_asked(), &self.active) {
                (Some((legs, _)), _) => {
                    dimension::sector(legs, mouse).map(|back| Entity::Angular { legs, back, at: mouse, style }).into_iter().collect()
                }
                (None, Active::DimAngle { by_points: true, points, .. }) => match points[..] {
                    [corner] => vec![line(corner, mouse)],
                    [corner, first] => vec![line(corner, first), line(corner, mouse)],
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            },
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
                        arc_by_points(a, b, mouse)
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
        let (starts, words): (Vec<usize>, Vec<String>) = words_at(line).into_iter().unzip();
        if words.is_empty() {
            self.enter(drawing);
            self.attach(drawing);
        }
        self.kept = match self.active {
            Active::Layer(ask) => Some(self.keep(Back::Layer(ask), drawing)),
            Active::Style(ask) => Some(self.keep(Back::Style(ask), drawing)),
            Active::Props(ask) => Some(self.keep(Back::Props(ask), drawing)),
            _ => None,
        };
        for (i, word) in words.iter().enumerate() {
            // The words of a text are the rest of the line as it was
            // typed, spaces and all: none of them is an option, a point or
            // the name of a command.
            if self.text_takes_line() {
                self.more_words = false;
                self.next_word = None;
                self.text_line(&line[starts[i]..], drawing);
                break;
            }
            // So is the note of a leader.
            if self.leader_takes_line() {
                self.more_words = false;
                self.next_word = None;
                self.leader_note(&line[starts[i]..], drawing);
                self.attach(drawing);
                break;
            }
            self.more_words = i + 1 < words.len();
            self.next_word = words.get(i + 1).cloned();
            self.line_start = i == 0;
            // A command that could not start with what is selected has said
            // so: the words after it on the line were meant for it.
            let taken = self.word(word, drawing, view) && !std::mem::take(&mut self.balked);
            // Whatever the word did to the drawing, the dimensions follow.
            // A drawing just opened is left as its file has it: what was
            // waiting to be brought up to date when it was saved waits for
            // the next word, as it did then.
            if !std::mem::take(&mut self.opened) {
                self.attach(drawing);
            }
            // A word left over when `layer`, `properties` or `ltscale` has
            // had all it takes, and that is not another command, is a
            // mistake in the line as much as a wrong word in the middle.
            let over = taken
                && self.kept.is_some()
                && self.idle()
                && self.resume.is_none()
                && words.get(i + 1).is_some_and(|next| lookup(next).is_none());
            if taken && !over {
                continue;
            }
            // A line with a mistake in it changes nothing: what the words
            // before the mistake did to layers and properties is put back.
            let undone = self.kept.take().and_then(|kept| self.put_back(kept, drawing));
            match (over, undone) {
                // Nothing was changed, so the word is refused in its turn.
                (true, None) => continue,
                (true, Some(undone)) => {
                    self.error(format!(
                        "\"{}\" is one word too many: the command ends before it, and it is not the name of another. \
                         The line is refused as a whole: {undone}.",
                        words[i + 1]
                    ));
                }
                (false, Some(undone)) => {
                    let whole = format!(" The line is refused as a whole: {undone}.");
                    match self.log.last_mut().filter(|line| line.kind == LogKind::Error) {
                        Some(line) => line.text += &whole,
                        None => self.error(whole.trim_start()),
                    }
                }
                (false, None) => {}
            }
            // After a mistake the rest of the line would be answering the
            // wrong question, so it is dropped.
            break;
        }
        self.more_words = false;
        self.next_word = None;
        self.named_here = false;
        self.kept = None;
        std::mem::take(&mut self.effects)
    }

    /// How things stand now, for a line of `layer` or `properties` that is
    /// about to be handled to go back to.
    fn keep(&self, back: Back, drawing: &Drawing) -> Kept {
        Kept { filing: drawing.filing(), selection: self.selection.clone(), panel: (self.layer_panel, self.style_panel), back, log: self.log.len() }
    }

    /// Puts layers, properties, the line type scale and the selection back
    /// as `kept` has them, takes back what was said of the changes, and
    /// says in a few words what was undone, to end a complaint with. None
    /// if nothing had been changed.
    fn put_back(&mut self, kept: Kept, drawing: &mut Drawing) -> Option<String> {
        if drawing.filing() == kept.filing && (self.layer_panel, self.style_panel) == kept.panel {
            return None;
        }
        let made: Vec<String> = kept.filing.made_since(drawing).into_iter().map(str::to_string).collect();
        let styles: Vec<String> = kept.filing.styles_made_since(drawing).into_iter().map(str::to_string).collect();
        if !drawing.refile(kept.filing) {
            return None;
        }
        self.selection = kept.selection;
        (self.layer_panel, self.style_panel) = kept.panel;
        self.active = match kept.back {
            Back::Idle => Active::Idle,
            Back::Layer(ask) => Active::Layer(ask),
            Back::Style(ask) => Active::Style(ask),
            Back::Props(ask) => Active::Props(ask),
        };
        let mut nth = 0;
        self.log.retain(|line| {
            nth += 1;
            nth <= kept.log || line.kind != LogKind::Info
        });
        Some(match made.as_slice() {
            [] => match styles.as_slice() {
                [] => "nothing was changed".to_string(),
                [name] => format!("no style {name} was made"),
                names => format!("none of the styles {} was made", names.join(", ")),
            },
            [name] => format!("no layer {name} was made"),
            names => format!("none of the layers {} was made", names.join(", ")),
        })
    }

    /// A click in the drawing area with the mouse at world point `p`. The
    /// point used is the one `aim_at` gives: an object snap in reach, exactly
    /// (the echo then names the snap), or the point ortho, a polar guide or
    /// the snap grid puts it on.
    pub fn click(&mut self, p: Point, drawing: &mut Drawing, view: &mut View) {
        self.clicked(p, drawing, view);
        // Whatever the click did to the drawing, the dimensions follow.
        self.attach(drawing);
    }

    fn clicked(&mut self, p: Point, drawing: &mut Drawing, view: &mut View) {
        let wants_point = !matches!(
            self.active,
            Active::Idle
                | Active::Zoom
                | Active::Pan
                | Active::Snapshot
                | Active::Save
                | Active::Open
                | Active::Osnap { .. }
                | Active::GridSnap
                | Active::Ortho
                | Active::Polar
                | Active::LtScale
                | Active::LwDisplay
                | Active::Layer(_)
                | Active::Style(_)
                | Active::Props(_)
                | Active::Select { .. }
                | Active::Offset { how: None, .. }
                | Active::Corner { size: Size::Asked { .. }, .. }
                | Active::Resize { base: Some(_) }
                | Active::Block { name: None }
                | Active::Insert { block: None, .. }
        ) && !matches!(self.active, Active::Array(asked) if !asked.wants_point())
            && !matches!(self.active, Active::Text(ask) if ask != texts::Ask::Pick && !Commands::text_takes_point(ask))
            && !matches!(self.active, Active::Hatch { ask: hatches::Ask::Angle | hatches::Ask::Spacing, .. })
            && !matches!(self.active, Active::Leader { note: true, .. });
        // `match` is pointed at objects, one after another.
        if matches!(self.active, Active::Match(_)) {
            self.match_click(p, self.pick_px / view.scale, drawing);
            return;
        }
        // `layer set` takes the layer of the object under the mouse.
        if self.layer_by_object() {
            self.echo(&fmt_point(p));
            match drawing.pick(p, self.pick_px / view.scale) {
                Some(index) => {
                    self.layer_of_object(index, None, drawing);
                }
                None => self.info("Nothing there."),
            }
            return;
        }
        if !wants_point {
            return;
        }
        // `textedit` is pointed at the text to change.
        if matches!(self.active, Active::Text(texts::Ask::Pick)) {
            self.echo(&fmt_point(p));
            self.text_click(p, self.pick_px / view.scale, drawing);
            return;
        }
        // `dim` after Enter is pointed at the object to measure.
        if matches!(self.active, Active::Dim { picking: true, .. }) {
            self.echo(&fmt_point(p));
            match drawing.pick_to_measure(p, self.pick_px / view.scale) {
                Some(index) => {
                    self.dim_pick(index, p, drawing);
                }
                None => self.info("Nothing there."),
            }
            return;
        }
        // So are the dimensions of a radius, a diameter and an angle.
        let round = matches!(self.active, Active::DimRound { curve: None, .. });
        if round || matches!(&self.active, Active::DimAngle { by_points: false, lines, .. } if lines.len() < 2) {
            self.echo(&fmt_point(p));
            match drawing.pick_to_measure(p, self.pick_px / view.scale) {
                Some(index) if round => {
                    self.round_pick(index, p, drawing);
                }
                Some(index) => {
                    self.angle_pick(index, p, drawing);
                }
                None => self.info("Nothing there."),
            }
            return;
        }
        // `leader` is pointed at the shape its arrow is to be on.
        if self.leader_aims() {
            self.leader_click(p, drawing, view);
            return;
        }
        // Fillet and chamfer are pointed at objects, as trim is: the one
        // under the mouse, and where on it the mouse is.
        if matches!(self.active, Active::Corner { .. }) {
            self.echo(&fmt_point(p));
            match drawing.pick(p, self.pick_px / view.scale) {
                Some(index) => {
                    self.corner_at(index, p, drawing);
                }
                None => self.info("Nothing there."),
            }
            return;
        }
        // Break is pointed at its object first; the points to break it at
        // come after, with snaps, like any other point of the drawing.
        if let Active::Break { picked: None, .. } = self.active {
            self.echo(&fmt_point(p));
            match drawing.pick(p, self.pick_px / view.scale) {
                Some(index) => {
                    self.break_pick(index, drawing);
                }
                None => self.info("Nothing there."),
            }
            return;
        }
        // Offset is pointed at an object too, and then at a side of it:
        // the place under the mouse as it is, with no snap. Only the point
        // a copy is to go through is a point of the drawing.
        if let Active::Offset { how: Some(how), picked, .. } = self.active {
            match (picked, how) {
                (None, _) => {
                    self.echo(&fmt_point(p));
                    match drawing.pick(p, self.pick_px / view.scale) {
                        Some(index) if self.barred(index, drawing) || self.only_measures(index, "offset", drawing) => {}
                        Some(index) => self.active = Active::Offset { how: Some(how), picked: Some(index), made: self.offsets() },
                        None => self.info("Nothing there."),
                    }
                    return;
                }
                (Some(index), Reach::By(_)) => {
                    self.echo(&fmt_point(p));
                    self.offset_to(index, how, p, drawing);
                    return;
                }
                (Some(_), Reach::Through) => {}
            }
        }
        // Trim and extend are pointed at an object, as `list` is: the one
        // under the mouse, and where on it the mouse is.
        if matches!(self.active, Active::Fit { .. }) {
            self.echo(&fmt_point(p));
            match drawing.pick(p, self.pick_px / view.scale) {
                Some(index) => {
                    self.fit(index, p, drawing);
                }
                None => self.info("Nothing there."),
            }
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

    /// How many copies the running `offset` has made.
    fn offsets(&self) -> usize {
        match self.active {
            Active::Offset { made, .. } => made,
            _ => 0,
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
            Active::GridSnap | Active::Ortho | Active::Polar | Active::LtScale | Active::LwDisplay => self.settle(),
            Active::Layer(ask) => self.layer_enter(ask, drawing),
            Active::Style(ask) => self.style_enter(ask, drawing),
            Active::Text(ask) => self.text_enter(ask, drawing),
            Active::Hatch { ask, .. } => self.hatch_enter(ask),
            Active::Leader { .. } => self.leader_enter(),
            Active::Props(_) => self.active = Active::Idle,
            Active::Match(_) => self.match_enter(),
            // No first point: the object to measure is pointed at instead.
            Active::Dim { how, picking: false, first: None, ends: None } => {
                self.active = Active::Dim { how, picking: true, first: None, ends: None };
            }
            // No first line: the corner and a point on each side are given instead.
            Active::DimAngle { by_points: false, ref lines, .. } if lines.is_empty() => {
                self.active = Active::DimAngle { by_points: true, lines: Vec::new(), points: Vec::new() };
            }
            // No second point: the break is at the first.
            Active::Break { picked: Some(index), first: Some(first), .. } => {
                self.break_at(index, first, None, drawing);
            }
            // No angle: the block is not turned.
            Active::Insert { block: Some(ref block), at: Some(at) } => {
                let block = block.clone();
                self.insert_at(&block, at, 0.0, drawing);
            }
            // No angle: all the way round. No answer: the copies are
            // turned. No point: the middle of the objects is carried.
            Active::Array(Arrayed::Round { center: Some(center), count: Some(count), fill, loose }) => match (fill, loose) {
                (None, _) => self.active = Active::Array(Arrayed::Round { center: Some(center), count: Some(count), fill: Some(360.0), loose }),
                (Some(fill), false) => {
                    self.array_round(center, count, fill, None, drawing);
                }
                (Some(fill), true) => {
                    self.tidy(drawing);
                    let chosen: Vec<Entity> = self.selection.iter().map(|&i| drawing.entities[i].clone()).collect();
                    match array::middle(&chosen) {
                        Some(middle) => {
                            self.info(format!("  the middle, {}", fmt_point_exact(middle)));
                            self.array_round(center, count, fill, Some(middle), drawing);
                        }
                        None => self.active = Active::Idle,
                    }
                }
            },
            _ => self.active = Active::Idle,
        }
    }

    fn start(&mut self, cmd: Cmd, drawing: &mut Drawing) {
        self.once = None;
        self.balked = false;
        self.named_here = false;
        self.style_now = drawing.style_now();
        // Another command taking over from osnap ends the choosing.
        if let Active::Osnap { named: true } = self.active {
            self.osnap_status();
        }
        // A setting typed while another command runs leaves that command
        // waiting, to carry on when the setting is done. Any other command
        // takes over for good.
        let setting = matches!(cmd, Cmd::Osnap | Cmd::Snap | Cmd::Ortho | Cmd::Polar | Cmd::LtScale | Cmd::LwDisplay);
        let in_setting = matches!(
            self.active,
            Active::Osnap { .. } | Active::GridSnap | Active::Ortho | Active::Polar | Active::LtScale | Active::LwDisplay
        );
        // A line that changes layers, properties or the line type scale can
        // be taken back as a whole, from where the first of these began.
        let kept = match cmd {
            Cmd::Layer | Cmd::Properties | Cmd::DimStyle => true,
            Cmd::LtScale => matches!(self.active, Active::Idle | Active::Layer(_) | Active::Props(_) | Active::Style(_)),
            _ => false,
        };
        if !kept {
            self.kept = None;
        } else if self.kept.is_none() {
            self.kept = Some(self.keep(Back::Idle, drawing));
        }
        if !setting {
            self.resume = None;
        } else if !in_setting && !matches!(self.active, Active::Idle) {
            self.resume = Some(std::mem::replace(&mut self.active, Active::Idle));
        }
        self.repeat = match cmd {
            // Delete, join and explode are not repeated: Enter with something selected would
            // act on it unasked.
            Cmd::Osnap
            | Cmd::Snap
            | Cmd::Ortho
            | Cmd::Polar
            | Cmd::LtScale
            | Cmd::LwDisplay
            | Cmd::Layer
            | Cmd::DimStyle
            | Cmd::Properties
            | Cmd::Snapshot
            | Cmd::Save
            | Cmd::Open
            | Cmd::Help
            | Cmd::Quit
            | Cmd::Delete
            | Cmd::Join
            | Cmd::Explode => self.repeat,
            _ => Some(cmd),
        };
        self.active = match cmd {
            Cmd::Line => Active::Line { pts: Vec::new() },
            Cmd::Polyline => Active::Polyline { verts: Vec::new(), drawn: false, side: Side::Line },
            Cmd::Rectangle => Active::Rectangle { first: None },
            Cmd::Circle => Active::Circle { center: None, diameter: false },
            Cmd::Arc => Active::Arc3 { pts: Vec::new() },
            Cmd::Dim => Active::Dim { how: None, picking: false, first: None, ends: None },
            Cmd::DimAligned => Active::Dim { how: Some(Measure::Aligned), picking: false, first: None, ends: None },
            Cmd::DimRadius => Active::DimRound { across: false, curve: None },
            Cmd::DimDiameter => Active::DimRound { across: true, curve: None },
            Cmd::DimAngular => Active::DimAngle { by_points: false, lines: Vec::new(), points: Vec::new() },
            Cmd::Text => Active::Text(texts::Ask::Place { note: false, justify: Justify::Left }),
            Cmd::MText => Active::Text(texts::Ask::Place { note: true, justify: Justify::Left }),
            Cmd::TextEdit => self.textedit_start(drawing),
            Cmd::Hatch => {
                self.hatch_gaps.clear();
                Active::Hatch { ask: hatches::Ask::Point, made: 0 }
            }
            Cmd::Leader => Active::Leader { on: None, points: Vec::new(), note: false },
            Cmd::Stretch => Active::Stretch { first: None, area: None, base: None },
            Cmd::Rotate => self.edit(Edit::Rotate, drawing),
            Cmd::Scale => self.edit(Edit::Scale, drawing),
            Cmd::List => Active::List { shown: None },
            Cmd::Select => Active::Select { then: None, remove: false },
            Cmd::Move => self.edit(Edit::Move, drawing),
            Cmd::Copy => self.edit(Edit::Copy, drawing),
            Cmd::Delete => self.edit(Edit::Delete, drawing),
            Cmd::Trim => self.edit(Edit::Trim, drawing),
            Cmd::Extend => self.edit(Edit::Extend, drawing),
            Cmd::Join => self.edit(Edit::Join, drawing),
            Cmd::Explode => self.edit(Edit::Explode, drawing),
            Cmd::Array => self.edit(Edit::Array, drawing),
            Cmd::Block => self.edit(Edit::Block, drawing),
            Cmd::Insert => self.insert_start(drawing),
            Cmd::Properties => self.edit(Edit::Properties, drawing),
            Cmd::Break => Active::Break { picked: None, round: false, first: None, done: Vec::new() },
            Cmd::Offset => Active::Offset { how: None, picked: None, made: 0 },
            Cmd::Fillet | Cmd::Chamfer => Active::Corner {
                chamfer: cmd == Cmd::Chamfer,
                size: Size::Asked { angle: false, first: None },
                first: None,
                done: Vec::new(),
            },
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
            Cmd::LtScale => {
                if !self.more_words {
                    self.ltscale_status(drawing, None);
                }
                Active::LtScale
            }
            Cmd::LwDisplay => {
                if !self.more_words {
                    self.lwdisplay_status();
                }
                Active::LwDisplay
            }
            Cmd::Layer => self.layer_start(drawing),
            Cmd::DimStyle => self.style_start(drawing),
            Cmd::MatchProp => Active::Match(matching::Matching::new()),
            Cmd::Zoom => Active::Zoom,
            Cmd::Pan => Active::Pan,
            Cmd::Snapshot => Active::Snapshot,
            Cmd::Save => Active::Save,
            Cmd::Open => Active::Open,
            Cmd::Help => {
                // Each line fits the default window, and all of them the panel.
                self.info("line (l) polyline rectangle circle arc text mtext hatch leader dim dra ddi dan See: list zoom pan shot");
                self.info("textedit move (m) copy rotate scale stretch delete trim extend offset fillet chamfer break join explode");
                self.info("array block insert layer dimstyle properties match ltscale lwt osnap snap ortho polar save open quit");
                self.info("Points: 10,20   @5,0 from the last point   @50<30 length<angle   50 the way the mouse points   or click");
                self.info("Before a point or click, end mid cen int per tan nea takes that exact point of an object; none, no snap.");
                self.info("select (sel), click, drag right: inside, left: touched; Shift drops. Enter/right-click ends, Esc cancels");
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
            Active::Dim { how, picking, first, ends } => match lower {
                "h" | "level" | "horizontal" => {
                    *how = Some(Measure::Level);
                    return true;
                }
                "v" | "upright" | "vertical" => {
                    *how = Some(Measure::Upright);
                    return true;
                }
                "a" | "aligned" => {
                    *how = Some(Measure::Aligned);
                    return true;
                }
                "o" | "object" if first.is_none() && ends.is_none() => {
                    *picking = true;
                    return true;
                }
                _ => {}
            },
            Active::DimAngle { by_points, lines, points } if lines.is_empty() && points.is_empty() && matches!(lower, "c" | "corner" | "p" | "points") => {
                *by_points = true;
                return true;
            }
            Active::Turn { base: Some(base) } => {
                if let Some(degrees) = number(word) {
                    let base = *base;
                    return self.turn(base, degrees, drawing);
                }
            }
            Active::Insert { block: Some(block), at: Some(at) } => {
                if let Some(degrees) = number(word) {
                    let (block, at) = (block.clone(), *at);
                    return self.insert_at(&block, at, degrees, drawing);
                }
            }
            Active::Text(ask) => {
                let ask = *ask;
                if let Some(taken) = self.text_word(ask, word, drawing) {
                    return taken;
                }
            }
            Active::Hatch { ask, .. } => {
                let ask = *ask;
                if let Some(taken) = self.hatch_word(ask, word, drawing) {
                    return taken;
                }
            }
            Active::Leader { .. } => {
                if let Some(taken) = self.leader_word(word) {
                    return taken;
                }
            }
            Active::Resize { base: Some(base) } => {
                if let Some(factor) = number(word) {
                    let base = *base;
                    return self.resize(base, factor, drawing);
                }
            }
            Active::List { .. } if lower == "last" => {
                match drawing.last_seen() {
                    Some(last) => self.list(last, drawing),
                    None if drawing.entities.is_empty() => self.info("Nothing is drawn yet."),
                    None => self.info("Nothing that is drawn can be seen: every object is on a layer that is off or frozen."),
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
                        // Everything but what is on a locked or frozen
                        // layer; a layer that is only off still counts.
                        let free = |i: &usize| !drawing.layer(*i).locked && !drawing.layer(*i).frozen;
                        let all: Vec<usize> = (0..drawing.entities.len()).filter(free).collect();
                        let kept_out = drawing.entities.len() - all.len();
                        let hidden = all.iter().filter(|&&i| !drawing.layer(i).on).count();
                        let mut more = String::new();
                        if hidden > 0 {
                            more += &format!(" {hidden} of them {} on layers that are off, and cannot be seen.", if hidden == 1 { "is" } else { "are" });
                        }
                        if kept_out > 0 {
                            more += &format!(" {} on locked or frozen layers {} left out.", objects(kept_out), if kept_out == 1 { "is" } else { "are" });
                        }
                        if drawing.entities.is_empty() {
                            self.info("Nothing is drawn yet.");
                        } else if all.is_empty() {
                            self.info("Nothing can be selected: every object is on a locked or frozen layer.");
                        } else {
                            let changed = self.take(&all, removing);
                            let which = match kept_out {
                                0 => format!("All {}", objects(all.len())),
                                _ => format!("{} of the {}", all.len(), objects(drawing.entities.len())),
                            };
                            self.info(format!(
                                "{which}: {changed} {}; {} in the selection.{more}",
                                if removing { "dropped" } else { "added" },
                                self.selection.len()
                            ));
                        }
                        return true;
                    }
                    "last" => {
                        match drawing.last_seen() {
                            Some(last) => self.pick_one(last, None, removing, drawing),
                            None if drawing.entities.is_empty() => self.info("Nothing is drawn yet."),
                            None => self.info("Nothing that is drawn can be seen: every object is on a layer that is off or frozen."),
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
            Active::Fit { .. } | Active::Break { .. } if matches!(lower, "u" | "undo") => return self.fit_undo(drawing),
            Active::Offset { how: how @ None, .. } => {
                if matches!(lower, "t" | "through") {
                    *how = Some(Reach::Through);
                    return true;
                }
                return match number(word) {
                    Some(d) if d > 0.0 && d.is_finite() => {
                        *how = Some(Reach::By(d));
                        true
                    }
                    Some(_) => self.refuse("The distance must be more than zero."),
                    None => self.other_command_or(
                        word,
                        "is not a distance. Type a number such as 5, or t to give a point the copy goes through.",
                        drawing,
                    ),
                };
            }
            Active::Offset { .. } if matches!(lower, "u" | "undo") => return self.offset_undo(drawing),
            Active::Corner { chamfer, size: size @ Size::Asked { .. }, .. } => {
                let (chamfer, Size::Asked { angle, first }) = (*chamfer, *size) else { return false };
                if chamfer && !angle && first.is_none() && matches!(lower, "a" | "angle") {
                    *size = Size::Asked { angle: true, first: None };
                    return true;
                }
                let Some(v) = number(word).filter(|v| v.is_finite()) else {
                    let complaint = match (chamfer, angle, first) {
                        (false, ..) => "is not a radius. Type a number such as 5, or 0 for a sharp corner.",
                        (true, false, None) => "is not a distance. Type a number such as 5, or a to give a distance and an angle.",
                        (true, true, Some(_)) => "is not an angle. Type a number of degrees such as 45.",
                        (true, ..) => "is not a distance. Type a number such as 5.",
                    };
                    return self.other_command_or(word, complaint, drawing);
                };
                let next = match (chamfer, angle, first) {
                    (false, ..) if v >= 0.0 => Ok(Size::Known(Cut::Round(v))),
                    (false, ..) => Err("The radius cannot be less than zero."),
                    (true, false, _) if v < 0.0 => Err("A distance cannot be less than zero."),
                    (true, false, None) => Ok(Size::Asked { angle, first: Some(v) }),
                    (true, true, None) if v > 0.0 => Ok(Size::Asked { angle, first: Some(v) }),
                    (true, true, None) => Err("The distance must be more than zero."),
                    (true, false, Some(d)) if (d == 0.0) != (v == 0.0) => {
                        Err("One distance is zero and the other is not. Give both as 0 for a sharp corner, or both as more than zero.")
                    }
                    (true, false, Some(d)) => Ok(Size::Known(Cut::Bevel(d, v))),
                    (true, true, Some(d)) if v > 0.0 && v < 180.0 => Ok(Size::Known(Cut::Slant(d, v))),
                    (true, true, Some(_)) => Err("The angle must be more than 0 and less than 180 degrees."),
                };
                return match next {
                    Ok(next) => {
                        *size = next;
                        true
                    }
                    Err(why) => self.refuse(why),
                };
            }
            Active::Corner { .. } if matches!(lower, "u" | "undo") => return self.corner_undo(drawing),
            Active::Array(asked) if !asked.wants_point() => {
                let asked = *asked;
                return self.array_word(asked, word, drawing);
            }
            Active::Block { name: None } => return self.block_name(word, drawing),
            Active::Insert { block: None, .. } => return self.insert_name(word, drawing),
            Active::Layer(ask) => {
                let ask = *ask;
                return self.layer_word(ask, word, drawing);
            }
            Active::Style(ask) => {
                let ask = *ask;
                return self.style_word(ask, word, drawing);
            }
            Active::Props(ask) => {
                let ask = *ask;
                return self.props_word(ask, word, drawing);
            }
            Active::Match(_) => return self.match_word(word, drawing),
            Active::Osnap { .. } => return self.osnap_word(word, drawing),
            Active::GridSnap => return self.grid_snap_word(word, drawing),
            Active::Ortho => return self.ortho_word(word, drawing),
            Active::Polar => return self.polar_word(word, drawing),
            Active::LtScale => return self.ltscale_word(word, drawing),
            Active::LwDisplay => return self.lwdisplay_word(word, drawing),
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
            Active::Save => return self.save_as(word, drawing),
            Active::Open => return self.open_from(word, drawing, view),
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
                    Active::ZoomWindow { first: Some(first) }
                    | Active::SelectBox { first: Some(first), .. }
                    | Active::Stretch { first: Some(first), area: None, .. } => first,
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
                        if let Active::Stretch { area: Some((c1, c2)), base: Some(base), .. } = self.active {
                            if entry.relative && base == from {
                                if entry.offset == Point::ORIGIN {
                                    return self.refuse("That is the base point again, so nothing would move; give a different second point.");
                                }
                                let done = self.stretch(c1, c2, Point::ORIGIN, entry.offset, drawing);
                                if done {
                                    self.last_point = p;
                                }
                                return done;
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
                    Active::Fit { extend: false, .. } => {
                        "is not a piece to cut off. Click one, or type a point on it such as 10,20, or undo."
                    }
                    Active::Fit { extend: true, .. } => {
                        "is not an end to carry on. Click near one, or type a point near it such as 10,20, or undo."
                    }
                    Active::Offset { picked: None, .. } => {
                        "is not an object. Click one, or type a point on it such as 10,20, or undo."
                    }
                    Active::Offset { how: Some(Reach::By(_)), .. } => {
                        "is not a side. Click on the side the copy is to be on, or type a point there such as 10,20."
                    }
                    Active::Corner { .. } | Active::Break { picked: None, .. } => {
                        "is not an object. Click one, or type a point on it such as 10,20, or undo."
                    }
                    Active::Dim { picking: true, .. } => "is not an object. Click a line, an arc or a side of a polyline, or type a point on it such as 10,20.",
                    Active::Dim { ends: Some(_), .. } => {
                        "is not a place for the dimension line. Click, or type a point such as 10,20 or @0,-20, or h, v or a."
                    }
                    Active::DimRound { curve: None, .. } => "is not an object. Click a circle, an arc or an arc side of a polyline, or type a point on it such as 10,20.",
                    Active::DimRound { .. } => "is not a place for the text. Click, or type a point such as 10,20 or @15,10.",
                    Active::DimAngle { by_points: false, ref lines, .. } if lines.len() < 2 => {
                        "is not an object. Click a line or a straight side of a polyline, or type a point on it such as 10,20."
                    }
                    Active::DimAngle { by_points: true, ref points, .. } if points.len() < 3 => NOT_A_POINT,
                    Active::DimAngle { .. } => "is not a place for the arc. Click inside the angle to measure, or type a point such as 10,20 or @30<15.",
                    Active::Turn { base: Some(_) } => {
                        "is not an angle. Type a number of degrees such as 30 or -90, or a point in that direction from the base point."
                    }
                    Active::Resize { base: Some(_) } => "is not a scale factor. Type a number more than 0, such as 2 or 0.5.",
                    Active::Insert { at: Some(_), .. } => {
                        "is not an angle. Type a number of degrees such as 90 or -45, or a point in that direction from the point the block is put on, or press Enter for 0."
                    }
                    Active::Text(ask) => Commands::text_complaint(ask),
                    Active::Hatch { ask, .. } => Commands::hatch_complaint(ask),
                    Active::Leader { ref points, .. } => Commands::leader_complaint(points.len()),
                    Active::Break { .. } => "is not a point. Type 10,20 or @5,0, or click; a snap word such as int or mid may come first.",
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
                    drawing.add(Entity::Line { a: prev, b: p });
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
                    drawing.add(rectangle(a, p));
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
                        arc_by_points(a, b, p).ok_or(format!("{IN_A_LINE}; no arc goes through them."))
                    };
                    match shape {
                        Ok(shape) => drawing.add(shape),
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
                        drawing.add(arc);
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
            // A typed point means the object nearest to it, however far, as
            // in `select`, and the place on it that is nearest the point.
            Active::Fit { .. } => {
                return match select::nearest(drawing, p) {
                    Some((index, _)) => self.fit(index, p, drawing),
                    None => {
                        self.info("Nothing is drawn yet.");
                        true
                    }
                };
            }
            // A typed point means the object nearest to it, as for trim, and
            // then the side of that object the next point is on.
            Active::Offset { how, picked, .. } => {
                return match (*how, *picked) {
                    (Some(how), Some(index)) => self.offset_to(index, how, p, drawing),
                    (Some(how), None) => {
                        match select::nearest(drawing, p) {
                            Some((index, _)) if self.barred(index, drawing) || self.only_measures(index, "offset", drawing) => return false,
                            Some((index, _)) => self.active = Active::Offset { how: Some(how), picked: Some(index), made: self.offsets() },
                            None => self.info("Nothing is drawn yet."),
                        }
                        true
                    }
                    (None, _) => false,
                };
            }
            // A typed point means the object nearest to it, as for trim,
            // and the place on it nearest the point.
            Active::Corner { .. } => {
                return match select::nearest(drawing, p) {
                    Some((index, _)) => self.corner_at(index, p, drawing),
                    None => {
                        self.info("Nothing is drawn yet.");
                        true
                    }
                };
            }
            // The object is the one nearest a typed point, as for trim. The
            // points to break it at are taken as they are given.
            Active::Break { picked, first, .. } => match (*picked, *first) {
                (None, _) => {
                    return match select::nearest(drawing, p) {
                        Some((index, _)) => self.break_pick(index, drawing),
                        None => {
                            self.info("Nothing is drawn yet.");
                            true
                        }
                    };
                }
                (Some(index), None) => {
                    let Some(entity) = drawing.entities.get(index) else { return false };
                    if let Err(why @ split::Why::Center(_)) = split::split(entity, p, None) {
                        let text = why.text(index + 1, select::kind(entity));
                        return self.refuse(text);
                    }
                    *first = Some(p);
                    true
                }
                (Some(index), Some(first)) => self.break_at(index, first, Some(p), drawing),
            },
            Active::Array(asked) => match *asked {
                Arrayed::Round { center: None, count, fill, loose } => {
                    *asked = Arrayed::Round { center: Some(p), count, fill, loose };
                    true
                }
                Arrayed::Round { center: Some(center), count: Some(count), fill: Some(fill), loose: true } => {
                    self.array_round(center, count, fill, Some(p), drawing)
                }
                _ => false,
            },
            Active::Dim { how, picking, first, ends } => {
                let (how, picking, begun, known) = (*how, *picking, *first, *ends);
                match (picking, begun, known) {
                    // A typed point means the object nearest to it, however
                    // far, as it does for `select`.
                    (true, ..) => {
                        return match select::nearest_to_measure(drawing, p) {
                            Some((index, _)) => self.dim_pick(index, p, drawing),
                            None => {
                                self.info("Nothing is drawn yet.");
                                true
                            }
                        };
                    }
                    (false, _, Some((a, b, ties))) => self.dim_place(a, b, ties, how, p, drawing),
                    (false, None, None) => {
                        *first = Some(p);
                        true
                    }
                    (false, Some(a), None) => {
                        if a == p {
                            return self.refuse(GIVEN_ALREADY);
                        }
                        *ends = Some((a, p, None));
                        true
                    }
                }
            }
            Active::DimRound { across, curve } => {
                let (across, curve) = (*across, *curve);
                return match curve {
                    Some((tie, curve)) => self.round_place(tie, curve, across, p, drawing),
                    // A typed point means the object nearest to it, however far.
                    None => match select::nearest_to_measure(drawing, p) {
                        Some((index, _)) => self.round_pick(index, p, drawing),
                        None => {
                            self.info("Nothing is drawn yet.");
                            true
                        }
                    },
                };
            }
            Active::DimAngle { by_points, .. } => {
                let by_points = *by_points;
                return match self.angle_asked() {
                    Some((legs, ties)) => self.angle_place(legs, ties, p, drawing),
                    None if by_points => self.angle_point(p),
                    None => match select::nearest_to_measure(drawing, p) {
                        Some((index, _)) => self.angle_pick(index, p, drawing),
                        None => {
                            self.info("Nothing is drawn yet.");
                            true
                        }
                    },
                };
            }
            Active::Text(ask) => {
                let ask = *ask;
                return self.text_point(ask, p, drawing);
            }
            Active::Hatch { .. } => return self.hatch_point(p, drawing),
            Active::Leader { .. } => return self.leader_point(p, drawing),
            Active::Turn { base } => match *base {
                None => {
                    *base = Some(p);
                    true
                }
                Some(from) => {
                    if from == p {
                        return self.refuse("That is the base point itself, which gives no direction; give another point, or type the angle.");
                    }
                    return self.turn(from, from.angle_to(p), drawing);
                }
            },
            Active::Resize { base } => match *base {
                None => {
                    *base = Some(p);
                    true
                }
                Some(_) => return self.refuse("A scale factor is a number, such as 2 or 0.5, not a point."),
            },
            Active::Stretch { first, area, base } => {
                let (corner, span, from) = (*first, *area, *base);
                match (corner, span, from) {
                    (None, ..) => {
                        *first = Some(p);
                        // A corner of the box is no point of the drawing:
                        // it does not move the point that @ starts from.
                        return true;
                    }
                    (Some(a), None, _) => {
                        if a == p {
                            return self.refuse("Both corners are the same point.");
                        }
                        // What would move if the box were moved at all.
                        let (changed, held, locked) = self.stretching(a, p, Point::ORIGIN, Point::new(1.0, 1.0), drawing);
                        let span = format!("Box {} to {}", fmt_point(a), fmt_point(p));
                        if changed.is_empty() {
                            let why = match (held.is_empty(), locked) {
                                (true, 0) => "no end, corner or center of an object is in it, so there is nothing to stretch".to_string(),
                                (false, _) => "only one end of an arc is in it, and an arc is not stretched".to_string(),
                                (true, locked) => format!("what is in it is on locked layers ({}), and is left alone", objects(locked)),
                            };
                            return self.refuse(format!("{span}: {why}. Give the other corner again."));
                        }
                        self.info(format!("{span}: {} with an end, a corner or a center in it.", objects(changed.len())));
                        self.active = Active::Stretch { first: Some(a), area: Some((a, p)), base: None };
                        return true;
                    }
                    (Some(_), Some(_), None) => {
                        *base = Some(p);
                        true
                    }
                    (Some(_), Some((c1, c2)), Some(from)) => {
                        if from == p {
                            return self.refuse("That is the base point again, so nothing would move; give a different second point.");
                        }
                        self.stretch(c1, c2, from, p, drawing)
                    }
                }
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
            Active::Block { name } => {
                let Some(name) = name.clone() else { return false };
                self.block_make(&name, p, drawing)
            }
            Active::Insert { block, at } => {
                let (Some(block), at) = (block.clone(), *at) else { return false };
                match at {
                    // A typed line that stops at the point has no angle
                    // to give: the block goes in as it is.
                    None if self.insert_line_ends() => self.insert_at(&block, p, 0.0, drawing),
                    None => {
                        self.active = Active::Insert { block: Some(block), at: Some(p) };
                        true
                    }
                    Some(at) => {
                        if at == p {
                            return self.refuse("That is the point the block is put on itself, which gives no direction; give another point, or type the angle.");
                        }
                        // @ goes on being measured from the point the
                        // block is on, however its angle was given.
                        return self.insert_at(&block, at, at.angle_to(p), drawing);
                    }
                }
            }
            Active::Idle
            | Active::Layer(_)
            | Active::Style(_)
            | Active::Props(_)
            | Active::Match(_)
            | Active::Osnap { .. }
            | Active::GridSnap
            | Active::Ortho
            | Active::Polar
            | Active::LtScale
            | Active::LwDisplay
            | Active::Zoom
            | Active::Pan
            | Active::Snapshot
            | Active::Save
            | Active::Open => false,
        };
        if made {
            self.last_point = p;
        }
        made
    }

    /// Prints the geometry of the object at place `index` in the drawing
    /// and keeps it marked while `list` goes on asking.
    fn list(&mut self, index: usize, drawing: &Drawing) {
        let mut lines = describe(&drawing.entities[index], index + 1, drawing.entities.len());
        // In a drawing with layers the heading names the object's own, and
        // in any drawing what the object has in place of its layer's.
        if let Some(head) = lines.first_mut() {
            let mut more = String::new();
            if drawing.layered() {
                let layer = drawing.layer(index);
                more = format!(", on layer {}{}", layer.name, if layer.locked { ", which is locked" } else { "" });
            }
            let own = drawing.own(index);
            if own.any() {
                more += &format!(", with its own {}", own.text());
            }
            // And once there are styles, the one a dimension is drawn in.
            if let Some(style) = drawing.style_of(index).filter(|_| drawing.styled()) {
                more += &format!(", in style {}", drawing.dim_styles()[style].name);
            }
            *head = head.replacen(':', &format!("{more}:"), 1);
        }
        // Of a broken line, how its dashes lie: they are the same at any zoom.
        let look = drawing.look(index);
        // A dimension or a text is drawn whole whatever its line type is.
        if look.line_type != LineType::Continuous && !drawing.entities[index].annotates() {
            let entity = &drawing.entities[index];
            let how = match look.line_type.laid(entity.length(), entity.comes_round(), look.scale, self.drawn_width(look.weight)) {
                Some(laid) => laid.text(),
                None => "too short for a round of it, so drawn unbroken".to_string(),
            };
            lines.push(format!("  line type {} at scale {}: {how}", look.line_type.name(), fmt_sig(look.scale, 6)));
        }
        lines.extend(attached(drawing, index));
        for line in lines {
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
        drawing.add(Entity::Circle { center, radius });
        self.active = Active::Idle;
        true
    }

    fn zoom_option(&mut self, word: &str, drawing: &mut Drawing, view: &mut View) -> bool {
        let middle = (view.w / 2.0, view.h / 2.0);
        self.active = Active::Idle;
        match word.to_ascii_lowercase().as_str() {
            "e" | "extents" => match drawing.bounds() {
                Some(b) => view.fit(b, FIT_MARGIN),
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

    /// How wide, in pixels, a line of this lineweight is drawn now: what
    /// the lineweight says, or thin while lineweights are not shown.
    pub fn drawn_width(&self, weight: Lineweight) -> f64 {
        if self.lineweights { weight.pixels() } else { lineweight::THIN }
    }

    /// A word given where the name of a file is asked for that is typed by
    /// itself and names a command: the command takes over, so that after
    /// a name was refused `open plate` typed again is `open` and a name,
    /// not a file called `open`. On the line of `save` or `open` the word
    /// is the name, whatever else it could be, as the name of a layer is.
    fn command_for_name(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        match lookup(word).filter(|_| self.line_start) {
            Some(cmd) => {
                self.start(cmd, drawing);
                true
            }
            None => false,
        }
    }

    /// The name typed for `save`: the drawing as it stands at this word is
    /// written to the file of that name, there and then.
    fn save_as(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        if self.command_for_name(word, drawing) {
            return true;
        }
        let (path, kind) = match drawing_path(word, true) {
            Ok(found) => found,
            Err(why) => return self.refuse(why),
        };
        let all = drawing.entities.len();
        let saved = match kind {
            Kind::Own => file::save(drawing, &path).map(|replaced| (replaced, None)),
            Kind::Dxf => dxf::save(drawing, &path).map(|(replaced, report)| (replaced, Some(report))),
        };
        match saved {
            Ok((replaced, report)) => {
                let over = if replaced { ", in place of the file that was there" } else { "" };
                match &report {
                    None => self.info(format!("Saved {path} ({}){over}", holding(drawing))),
                    Some(report) if report.written == all => self.info(format!("Saved {path} as DXF ({}){over}", objects(all))),
                    Some(report) => self.info(format!("Saved {path} as DXF ({} of {}){over}", report.written, objects(all))),
                }
                if let Some(losses) = report.as_ref().and_then(dxf_losses) {
                    self.info(losses);
                }
                self.active = Active::Idle;
                true
            }
            Err(e) => self.refuse(format!("Cannot save {path}: {e}. Nothing is saved, and a file of that name is as it was.")),
        }
    }

    /// The name typed for `open`: the drawing in the file of that name
    /// takes the place of the one there is, seen whole. A file that
    /// cannot be read, or is not a drawing from its first line to its
    /// last, is refused and changes nothing.
    fn open_from(&mut self, word: &str, drawing: &mut Drawing, view: &mut View) -> bool {
        if self.command_for_name(word, drawing) {
            return true;
        }
        let path = match drawing_path(word, false) {
            Ok((path, _)) => path,
            Err(why) => return self.refuse(why),
        };
        let opened = match file::open(&path) {
            Ok(opened) => opened,
            Err(why) => return self.refuse(format!("Cannot open {path}: {why} Nothing changed.")),
        };
        let had = drawing.entities.len();
        *drawing = opened;
        // What was selected, and the point `@` is measured from, were the
        // other drawing's.
        self.selection.clear();
        self.last_point = Point::ORIGIN;
        self.hatch_gaps.clear();
        self.active = Active::Idle;
        if let Some(bounds) = drawing.bounds() {
            view.fit(bounds, FIT_MARGIN);
        }
        self.fitted = Some((view.center, view.scale));
        self.opened = true;
        let over = if had > 0 { format!(", in place of the {} that {} drawn", objects(had), if had == 1 { "was" } else { "were" }) } else { String::new() };
        self.info(format!("Opened {path} ({}){over}", holding(drawing)));
        true
    }

    /// The view an `open` in the typed line just handled fitted to its
    /// drawing, for whoever lays the window out: if the panels beside the
    /// drawing area come or go with the new drawing, the fit is for an
    /// area of the wrong width.
    pub fn take_fitted(&mut self) -> Option<(Point, f64)> {
        self.fitted.take()
    }

    fn lwdisplay_status(&mut self) {
        self.info(if self.lineweights {
            "Lineweights shown: a line is drawn 4 pixels wide for each millimetre of its lineweight, and never under 1."
        } else {
            "Lineweights not shown: every line is drawn 1 pixel wide, whatever its lineweight is."
        });
    }

    /// The word typed for `lwdisplay`: on or off.
    fn lwdisplay_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        match word.to_ascii_lowercase().as_str() {
            "on" => self.lineweights = true,
            "off" => self.lineweights = false,
            _ => return self.other_command_or(word, "is not on or off.", drawing),
        }
        self.lwdisplay_status();
        self.settle();
        true
    }

    /// How the line type scale of the drawing stands, by what it makes of
    /// a hidden line; `was` is what it has just been changed from.
    fn ltscale_status(&mut self, drawing: &Drawing, was: Option<f64>) {
        let scale = drawing.ltscale;
        let [dash, gap] = [0, 1].map(|part| fmt_sig(LineType::Hidden.pattern()[part] * scale, 6));
        let was = match was {
            Some(was) if was != scale => format!(" (it was {})", fmt_exact(was)),
            Some(_) => " as before".to_string(),
            None => String::new(),
        };
        self.info(format!(
            "Line type scale {}{was}: the dashes of a hidden line are about {dash} drawing units long and its gaps about {gap}.",
            fmt_exact(scale)
        ));
    }

    /// The word typed for `ltscale`: the new line type scale of the drawing.
    fn ltscale_word(&mut self, word: &str, drawing: &mut Drawing) -> bool {
        match number(word) {
            Some(scale) if linetype::scale_allowed(scale) => {
                let was = std::mem::replace(&mut drawing.ltscale, scale);
                self.ltscale_status(drawing, Some(was));
                self.settle();
                true
            }
            Some(scale) => self.refuse(format!("\"{word}\" cannot be the line type scale: {}", linetype::scale_rule(scale))),
            None => self.other_command_or(word, "is not a line type scale. Type a number more than 0, such as 0.5 or 2.", drawing),
        }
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
                drawing.add(arc);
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
            drawing.pop();
        }
        *drawn = verts.len() >= 2;
        if *drawn {
            drawing.add(Entity::Polyline { verts: verts.clone(), closed });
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
            drawing.pop();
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
            drawing.add(Entity::Line { a: last, b: first });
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

        // a point that is none after sides that were drawn: it is said to be none and
        // asked for again, on the line and at the prompt, and the sides stay
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0 10,10 nowhere 0,10"]);
        assert_eq!(b.errors(), ["\"nowhere\" is not a point. Type 10,20 or @5,0 or @50<30, or click."]);
        assert_eq!(b.lines(), [(0.0, 0.0, 10.0, 0.0), (10.0, 0.0, 10.0, 10.0)]);
        assert_eq!(b.c.prompt(), "line - next point (or close, undo):");
        b.run(&["0,1O"]);
        assert_eq!(b.errors()[1], "\"0,1O\" is not a point. Type 10,20 or @5,0 or @50<30, or click.");
        assert_eq!((b.lines().len(), b.c.prompt()), (2, "line - next point (or close, undo):"));
        b.run(&["0,10", ""]);
        assert_eq!(b.lines()[2], (10.0, 10.0, 0.0, 10.0));
        assert_eq!((b.errors().len(), b.c.prompt()), (2, "Command:"));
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

    /// An empty folder under `target/` for the files of one test.
    fn folder(name: &str) -> String {
        let dir = format!("{}/target/tmp/unit-{name}", env!("CARGO_MANIFEST_DIR"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn files_in(dir: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    const SAVE_ASKS: &str = "save - name of the drawing file (.mcad, or .dxf for other programs):";
    const OPEN_ASKS: &str = "open - name of the drawing file (.mcad):";

    #[test]
    fn save_writes_the_drawing_as_it_stands_when_it_is_named() {
        let dir = folder("save");
        let read = |name: &str| std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0"]);
        let one_line = b.d.file_text();
        // the name gets .mcad after it unless it has it, in either case
        assert_eq!(b.run(&[&format!("save {dir}/plate")]), []);
        assert_eq!(b.run(&["save", &format!("{dir}/Plate.MCAD")]), []);
        assert_eq!(b.run(&[&format!("save {dir}/plate.v2")]), []);
        assert_eq!(files_in(&dir), ["Plate.MCAD", "plate.mcad", "plate.v2.mcad"]);
        assert_eq!((read("plate.mcad"), read("Plate.MCAD"), read("plate.v2.mcad")), (one_line.clone(), one_line.clone(), one_line.clone()));
        assert_eq!(infos(&b), [format!("Saved {dir}/plate.mcad (1 object)"), format!("Saved {dir}/Plate.MCAD (1 object)"), format!("Saved {dir}/plate.v2.mcad (1 object)")]);
        // what the line drew before the word is in the file, and what it draws after is not
        assert_eq!(b.run(&[&format!("circle 5,5 2 save {dir}/a line 0,10 100,10 quit")]), [Effect::Quit]);
        assert!(read("a.mcad").contains("circle 5,5 2") && !read("a.mcad").contains("line 0,10 100,10"), "{}", read("a.mcad"));
        assert!(read("a.mcad").ends_with("\nend 2\n"));
        assert_eq!(b.d.entities.len(), 3);
        // under the same name again: the file is replaced, and that is said
        b.run(&[&format!("save {dir}/a")]);
        assert_eq!(infos(&b).last(), Some(&format!("Saved {dir}/a.mcad (3 objects), in place of the file that was there").as_str()));
        assert_eq!(read("a.mcad"), b.d.file_text());
        // it ends the command it is typed in, and leaves the drawing and the selection alone
        b.run(&["select all", "line 0,20 50,20"]);
        let before = b.d.file_text();
        b.run(&[&format!("save {dir}/b")]);
        assert!(b.c.idle());
        assert_eq!((b.d.file_text(), read("b.mcad"), b.c.selection().len()), (before.clone(), before, 3));
        // Enter does not save again, and Enter where the name is asked for gives it up
        b.run(&["", "save"]);
        assert_eq!(b.c.prompt(), SAVE_ASKS);
        b.click(3.0, 3.0); // a click is not a name
        assert_eq!(b.c.prompt(), SAVE_ASKS);
        b.run(&[""]);
        assert!(b.c.idle());
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(files_in(&dir), ["Plate.MCAD", "a.mcad", "b.mcad", "plate.mcad", "plate.v2.mcad"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A name that ends in `.dxf` is saved as a DXF: the shapes, with what
    /// was left out said after it. The drawing is as it was, and `open`
    /// does not take the file.
    #[test]
    fn save_under_a_name_ending_in_dxf_writes_a_dxf_and_says_what_is_not_in_it() {
        let dir = folder("save-dxf");
        let read = |name: &str| std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
        let mut b = Bench::new();
        // nothing but shapes on layer 0: all of it is in the file, and one line says so
        b.run(&["line 0,0 100,0", "circle 50,20 10", &format!("save {dir}/plate.dxf")]);
        assert!(b.c.idle());
        assert_eq!(infos(&b).last().unwrap(), &format!("Saved {dir}/plate.dxf as DXF (2 objects)"));
        assert_eq!(read("plate.dxf"), b.d.dxf_text().0);
        assert!(read("plate.dxf").starts_with("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n") && read("plate.dxf").ends_with("0\nENDSEC\n0\nEOF\n"));
        // the name is taken as it is typed, whatever the case of its ending, on the line or asked for
        b.run(&["save", &format!("{dir}/Plate.DXF")]);
        assert_eq!(infos(&b).last().unwrap(), &format!("Saved {dir}/Plate.DXF as DXF (2 objects)"));
        // what a DXF from here has not got, or has otherwise, is said in a line after: objects
        // of other kinds, lineweights, a line type scale of an object's own, a note that is a
        // text for each of its lines there, and a colour that is not one of 255
        b.run(&["text 0,40 4 0 PLATE", "mtext 0,60 4 0", "A", "B", "", "dim 0,0 100,0 @0,-10", "layer new Edge #40a0ff 0.5", "select 50,0", "", "properties scale 2", "select none"]);
        let before = (b.d.entities.clone(), b.c.selection().len());
        b.run(&[&format!("save {dir}/plate.dxf line 0,5 100,5")]);
        let said = infos(&b);
        assert_eq!(
            said[said.len() - 2..],
            [
                format!("Saved {dir}/plate.dxf as DXF (4 of 5 objects), in place of the file that was there"),
                "Not in the DXF: 1 dimension (dimensions, hatches, leaders and inserted blocks are not written yet); lineweights; the line type scale 1 object has of its own. 1 text of several lines is written as a text for each line. 1 colour is written as the nearest of the 255 a DXF of this kind has.".to_string(),
            ]
        );
        // it was written at its word, before the line after it on the typed line was drawn,
        // and it changed nothing
        assert_eq!(b.d.entities.len(), 6);
        assert!(!read("plate.dxf").contains("\n5.0\n"));
        assert!(read("plate.dxf").contains("0\nTEXT\n8\n0\n10\n0.0\n20\n40.0\n30\n0.0\n40\n4.0\n1\nPLATE\n50\n0.0\n"));
        assert!(read("plate.dxf").contains("0\nTEXT\n8\n0\n10\n0.0\n20\n53.6\n30\n0.0\n40\n4.0\n1\nB\n50\n0.0\n"));
        b.run(&["undo"]);
        assert_eq!((b.d.entities.clone(), b.c.selection().len()), before);
        // a colour alone is a line of its own
        let mut c = Bench::new();
        c.run(&["layer new Edge #40a0ff", "line 0,0 100,0", &format!("save {dir}/edge.dxf")]);
        let said = infos(&c);
        assert_eq!(
            said[said.len() - 2..],
            [format!("Saved {dir}/edge.dxf as DXF (1 object)"), "1 colour is written as the nearest of the 255 a DXF of this kind has.".to_string()]
        );
        // a DXF that cannot be written is refused as any save is, and nothing is left behind
        assert_eq!(b.run(&[&format!("save {dir}/none/plate.dxf quit")]), []);
        assert_eq!(b.errors(), [format!("Cannot save {dir}/none/plate.dxf: No such file or directory (os error 2). Nothing is saved, and a file of that name is as it was.")]);
        b.run(&[""]);
        // and open does not take one
        b.run(&[&format!("open {dir}/plate.dxf"), ""]);
        assert_eq!(b.errors().len(), 2);
        assert_eq!(b.d.entities.len(), 5);
        assert_eq!(files_in(&dir), ["Plate.DXF", "edge.dxf", "plate.dxf"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_save_that_is_refused_writes_nothing_and_the_rest_of_its_line_is_dropped() {
        let dir = folder("save-refused");
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", &format!("save {dir}/kept"), "line 0,5 100,5"]);
        let kept = std::fs::read_to_string(format!("{dir}/kept.mcad")).unwrap();
        // a name that says another kind of file: refused, still asking, and nothing quits
        assert_eq!(b.run(&[&format!("save {dir}/plate.png quit")]), []);
        assert_eq!(b.c.prompt(), SAVE_ASKS);
        // typed again in full it is the command and a name, not a file called "save"
        assert_eq!(b.run(&[&format!("save {dir}/Plate.PNG")]), []);
        // a folder that is not there, and a name a folder has
        std::fs::create_dir(format!("{dir}/taken.mcad")).unwrap();
        assert_eq!(b.run(&[&format!("{dir}/none/plate quit")]), []);
        assert_eq!(b.run(&[&format!("{dir}/taken quit")]), []);
        assert_eq!(b.c.prompt(), SAVE_ASKS);
        let errors = b.errors();
        assert_eq!(
            errors[..3],
            [
                format!("\"{dir}/plate.png\" would not be a picture: save writes the drawing itself, as .mcad or as .dxf. For a picture of the window, type snapshot."),
                format!("\"{dir}/Plate.PNG\" would not be a picture: save writes the drawing itself, as .mcad or as .dxf. For a picture of the window, type snapshot."),
                format!("Cannot save {dir}/none/plate.mcad: No such file or directory (os error 2). Nothing is saved, and a file of that name is as it was."),
            ]
        );
        assert!(errors[3].starts_with(&format!("Cannot save {dir}/taken.mcad: ")) && errors[3].ends_with(". Nothing is saved, and a file of that name is as it was."), "{}", errors[3]);
        assert_eq!(errors.len(), 4);
        // nothing is left behind, the folder is a folder, and the file saved before is as it was
        assert_eq!(files_in(&dir), ["kept.mcad", "taken.mcad"]);
        assert_eq!(std::fs::read_to_string(format!("{dir}/kept.mcad")).unwrap(), kept);
        // a name it can be saved under is still taken
        assert_eq!(b.run(&[&format!("{dir}/plate")]), []);
        assert_eq!(std::fs::read_to_string(format!("{dir}/plate.mcad")).unwrap(), b.d.file_text());
        // a word that is a command, typed by itself where the name is asked for, is the command
        b.run(&["save", "list"]);
        assert_eq!(b.c.prompt(), "list - click an object (or type last, or a point on one):");
        assert_eq!(files_in(&dir), ["kept.mcad", "plate.mcad", "taken.mcad"]);
        assert_eq!(b.errors().len(), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn open_puts_the_drawing_of_a_file_in_the_place_of_the_one_there_is() {
        let dir = folder("open");
        let mut a = Bench::new();
        a.run(&["layer new DIMS green 0.18", "rectangle 0,0 100,60", "circle 30,30 10", "layer set DIMS", "dim 0,0 100,0 50,-12", "dra 37,37 60,50", "layer set 0"]);
        a.run(&[&format!("save {dir}/plate")]);
        assert!(a.errors().is_empty(), "{:?}", a.errors());
        let saved = std::fs::read_to_string(format!("{dir}/plate.mcad")).unwrap();
        assert_eq!(saved, a.d.file_text());

        // another drawing, with two of its three lines selected and a command running
        let mut b = Bench::new();
        b.run(&["line 500,500 510,500", "line 500,510 510,510", "select all", "line 700,700 705,705"]);
        assert_eq!(b.run(&[&format!("open {dir}/plate")]), []);
        assert_eq!(b.d.file_text(), saved);
        assert!(b.c.idle() && b.c.selection().is_empty());
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(infos(&b).last(), Some(&format!("Opened {dir}/plate.mcad (4 objects), in place of the 3 objects that were drawn").as_str()));
        // it is seen whole: every corner of what is drawn is in the drawing area, clear of its edges
        let bounds = b.d.bounds().unwrap();
        for corner in [bounds.min, bounds.max] {
            let (x, y) = b.v.to_screen(corner);
            assert!(x > 0.04 * b.v.w && x < 0.96 * b.v.w && y > 0.04 * b.v.h && y < 0.96 * b.v.h, "{x},{y}");
        }
        let mut whole = b.v;
        whole.fit(bounds, FIT_MARGIN);
        assert_eq!((b.v.center, b.v.scale), (whole.center, whole.scale));
        assert_eq!(b.c.take_fitted(), Some((whole.center, whole.scale)));
        // `@` is measured from the origin again, not from the last point of the other drawing
        b.run(&["line @10,0 @0,5", ""]);
        assert_eq!(b.lines(), [(10.0, 0.0, 10.0, 5.0)]);
        b.run(&["select last", "delete"]);

        // it is the drawing that was saved in what it does next, too: the plate moved takes
        // its dimension along, the hole scaled is read by its radius, in both alike
        for bench in [&mut a, &mut b] {
            bench.run(&["select 0,30", "move 0,0 @0,10", "select none", "select 30,50", "scale 30,40 2", "select none"]);
            assert!(bench.errors().is_empty(), "{:?}", bench.errors());
        }
        assert!(a.d.file_text().contains("  dimension level 0,10 100,10 50,-2 ") && a.d.file_text().contains("  radial radius 30,20 20 "), "{}", a.d.file_text());
        // (the line drawn and deleted in between has used up numbers in the one)
        let but_numbers = |d: &Drawing| d.file_text().lines().filter(|line| !line.starts_with("next object ") && !line.starts_with("followed ")).collect::<Vec<_>>().join("\n");
        assert_eq!(but_numbers(&b.d), but_numbers(&a.d));

        // opened again, the same file is the same drawing; saved from that, the same file
        let mut c = Bench::new();
        c.run(&[&format!("open {dir}/plate"), &format!("save {dir}/again"), &format!("open {dir}/again")]);
        assert_eq!(std::fs::read_to_string(format!("{dir}/again.mcad")).unwrap(), saved);
        assert_eq!(c.d.file_text(), saved);
        assert_eq!(infos(&c)[0], format!("Opened {dir}/plate.mcad (4 objects)"));
        assert_eq!(infos(&c)[2], format!("Opened {dir}/again.mcad (4 objects), in place of the 4 objects that were drawn"));
        // the rest of the line is about the drawing that was opened, and a save before
        // an open on one line is on the disk before it is read
        let mut c = Bench::new();
        c.run(&["line 1,1 2,2", &format!("save {dir}/one open {dir}/plate circle 0,0 1 save {dir}/more open {dir}/one")]);
        assert!(c.errors().is_empty(), "{:?}", c.errors());
        assert!(std::fs::read_to_string(format!("{dir}/more.mcad")).unwrap().ends_with("  circle 0,0 1\nend 5\n"));
        assert!(c.d.file_text().ends_with("object 0 layer 0\n  line 1,1 2,2\nend 1\n"));
        assert_eq!(infos(&c).last(), Some(&format!("Opened {dir}/one.mcad (1 object), in place of the 5 objects that were drawn").as_str()));
        // Enter does not open again, and Enter where the name is asked for gives it up
        c.run(&["", "open"]);
        assert_eq!(c.c.prompt(), OPEN_ASKS);
        c.click(3.0, 3.0);
        assert_eq!(c.c.prompt(), OPEN_ASKS);
        c.run(&[""]);
        assert!(c.c.idle() && c.d.entities.len() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_opened_is_refused_and_the_drawing_is_as_it_was() {
        let dir = folder("open-refused");
        let mut a = Bench::new();
        a.run(&["rectangle 0,0 100,60", "circle 30,30 10", "dim 0,0 100,0 50,-12", &format!("save {dir}/plate")]);
        let good = std::fs::read_to_string(format!("{dir}/plate.mcad")).unwrap();
        let write = |name: &str, text: &str| std::fs::write(format!("{dir}/{name}.mcad"), text).unwrap();
        // cut short in the middle of the circle, cut at the end of a line, with a line that
        // is no line of a drawing, with a radius of nothing, a script, a picture, and a folder
        write("cut", &good[..good.find("circle 30,30").unwrap() + 10]);
        write("short", &good[..good.find("object 2 ").unwrap()]);
        write("word", &good.replace("  circle 30,30 10\n", "  circel 30,30 10\n"));
        write("flat", &good.replace("  circle 30,30 10\n", "  circle 30,30 0\n"));
        write("script", "rectangle 0,0 100,60\ncircle 30,30 10\n");
        std::fs::write(format!("{dir}/picture.mcad"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\xff\xfe").unwrap();
        std::fs::create_dir(format!("{dir}/folder.mcad")).unwrap();

        // a drawing of its own on the screen, part of it selected, the view moved
        let mut b = Bench::new();
        b.run(&["line 500,500 510,500", "line 500,510 510,510", "select last", "zoom 3", "pan 7,-3"]);
        let before = (b.d.file_text(), b.c.selection().to_vec(), b.v.center, b.v.scale);
        let kinds = "the kinds are line, circle, arc, polyline, dimension, radial, angular, text, hatch, leader, insert.";
        let cut_short = "the file stops here, before its last line, \"end\" and the number of its objects: it was cut short.";
        for (name, why) in [
            ("none", "No such file or directory (os error 2).".to_string()),
            ("cut", "line 13: \"30,\" is where the centre should be, and is not a point: two numbers with a comma between them.".to_string()),
            ("short", format!("line 13: {cut_short}")),
            ("word", format!("line 13: \"circel\" is no kind of object: {kinds}")),
            ("flat", "line 13: a radius of 0 is none: it has to be more than 0.".to_string()),
            ("script", "line 1: the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing.".to_string()),
            ("picture", "it is not text: a drawing file is text from its first line to its last.".to_string()),
        ] {
            // the words after the name are not carried out, the quit among them
            let said = b.errors().len();
            assert_eq!(b.run(&[&format!("open {dir}/{name} line 0,0 9,9 quit")]), [], "{name}");
            assert_eq!(b.errors()[said..], [format!("Cannot open {dir}/{name}.mcad: {why} Nothing changed.")], "{name}");
            assert_eq!((b.d.file_text(), b.c.selection().to_vec(), b.v.center, b.v.scale), before, "{name}");
            assert_eq!(b.c.prompt(), OPEN_ASKS, "{name}");
            assert_eq!(b.c.take_fitted(), None);
        }
        let said = b.errors().len();
        b.run(&[&format!("{dir}/folder"), &format!("{dir}/plate.dxf"), &format!("{dir}/plate.PNG")]);
        let errors = b.errors();
        assert!(errors[said].starts_with(&format!("Cannot open {dir}/folder.mcad: ")) && errors[said].ends_with(" Nothing changed."), "{}", errors[said]);
        assert_eq!(
            errors[said + 1..],
            [
                format!("\"{dir}/plate.dxf\" is a DXF file by its name, and open reads minicad's own format, .mcad: DXF is written, by save, but not read yet."),
                format!("\"{dir}/plate.PNG\" is a picture by its name: open reads a drawing saved by save, as .mcad."),
            ]
        );
        assert_eq!((b.d.file_text(), b.c.selection().to_vec(), b.v.center, b.v.scale), before);
        // and the one that is whole is opened by the next answer
        b.run(&[&format!("{dir}/plate")]);
        assert_eq!(b.d.file_text(), good);
        assert!(b.c.idle());
        // a broken file leaves the files it was given as they were
        assert_eq!(std::fs::read_to_string(format!("{dir}/plate.mcad")).unwrap(), good);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn help_lists_the_commands() {
        let mut b = Bench::new();
        b.run(&["help"]);
        assert!(b.c.log.iter().any(|l| l.kind == LogKind::Info && l.text.contains("line (l)")));
        for name in [
            "line", "polyline", "rectangle", "circle", "arc", "text", "mtext", "textedit", "hatch", "leader", "dim", "list", "select", "move", "copy", "stretch", "delete", "trim", "extend", "offset", "fillet",
            "chamfer", "break", "join", "explode", "array", "block", "insert", "layer", "dimstyle", "properties", "match", "ltscale", "lwt", "osnap", "snap", "ortho", "polar", "zoom", "pan", "shot", "save", "open", "help", "quit",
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
        assert_eq!(b.d.entities, [Entity::arc(Point::ORIGIN, 10.0, 0.0, 180.0)]);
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
            [Entity::arc(Point::ORIGIN, 10.0, 0.0, 180.0)]
        );
        b.click(10.0, 0.0);
        assert_eq!(b.d.entities[1], b.d.entities[0]);
        // through the bottom instead
        b.run(&["arc 10,0 0,-10 -10,0"]);
        assert_eq!(b.d.entities[2], Entity::arc(Point::ORIGIN, 10.0, 180.0, 0.0));
        assert!(b.errors().is_empty());
    }

    #[test]
    fn arc_by_center_start_and_end_runs_counterclockwise() {
        let mut b = Bench::new();
        // the end point only gives the direction; the radius comes from the start
        b.run(&["arc c 0,0 10,0 0,5"]);
        assert_eq!(b.d.entities, [Entity::arc(Point::ORIGIN, 10.0, 0.0, 90.0)]);
        // the same two points the other way round give the other three quarters
        b.run(&["arc center 0,0 0,10 10,0"]);
        assert_eq!(b.d.entities[1], Entity::arc(Point::ORIGIN, 10.0, 90.0, 0.0));
        // a half circle on the right of 80,30, as at the end of a slot
        b.run(&["arc", "c", "80,30", "@0,-8", "@0,16"]);
        assert_eq!(b.d.entities[2], Entity::arc(p(80.0, 30.0), 8.0, 270.0, 90.0));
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
                Entity::arc(Point::ORIGIN, 20.0, 270.0, 45.0),
            ]
        );
        b.click(7.0, 7.0);
        assert_eq!(b.d.entities.len(), 4);
    }

    #[test]
    fn an_arc_ends_on_the_points_it_was_given() {
        let ends = |e: &Entity| match e {
            Entity::Arc { from, to, .. } => (*from, *to),
            other => panic!("{other:?}"),
        };
        let mut b = Bench::new();
        // through three points: on the first and the last, swapped when picked clockwise
        b.run(&["arc 12.7,-3.3 31.9,20.1 55.1,9.9", "arc 55.1,9.9 31.9,20.1 12.7,-3.3"]);
        assert_eq!(ends(&b.d.entities[0]), (p(55.1, 9.9), p(12.7, -3.3)));
        assert_eq!(ends(&b.d.entities[1]), (p(55.1, 9.9), p(12.7, -3.3)));
        // start, end and radius: on the start and the end, the short way and the long way round
        b.run(&["arc 12.7,-3.3 e 55.1,9.9 40", "arc 12.7,-3.3 e 55.1,9.9 -40"]);
        assert_eq!(ends(&b.d.entities[2]), (p(12.7, -3.3), p(55.1, 9.9)));
        assert_eq!(ends(&b.d.entities[3]), (p(12.7, -3.3), p(55.1, 9.9)));
        // about a centre: on the start; on the end point too when that is on the circle ...
        b.run(&["arc c 0.1,0.2 30.1,40.2 -39.9,30.2"]);
        assert_eq!(ends(&b.d.entities[4]), (p(30.1, 40.2), p(-39.9, 30.2)));
        // ... and where it only gives the direction, at the radius that way
        b.run(&["arc c 0,0 30,40 -4,3"]);
        let (from, to) = ends(&b.d.entities[5]);
        assert_eq!(from, p(30.0, 40.0));
        assert!(to.dist(p(-40.0, 30.0)) < 1e-13 && to != p(-4.0, 3.0), "{to:?}");
        // none of these is where the angles alone put it, and every angle points at its end
        for e in &b.d.entities {
            let Entity::Arc { center, radius, start, end, from, to } = e else { panic!("{e:?}") };
            assert!(center.polar(*radius, *start).dist(*from) < 1e-12 && center.polar(*radius, *end).dist(*to) < 1e-12, "{e:?}");
        }
        assert!(b.errors().is_empty());
        // the rubber band is the arc a click would draw, ends and all
        b.run(&["arc 12.7,-3.3 31.9,20.1"]);
        assert_eq!(b.c.preview(p(55.1, 9.9)), [b.d.entities[0].clone()]);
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
        assert_eq!(b.d.entities, [Entity::arc(p(5.0, 5.0), 10.0, 0.0, 90.0)]);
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
        assert_eq!(b.d.entities, [Entity::arc(p(150.0, 25.0), 8.0, 270.0, 90.0)]);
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
                Entity::arc(p(15.0, 0.0), 15.0, 180.0, 0.0),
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
        assert_eq!(b.d.entities, [Entity::arc(p(15.0, 0.0), 15.0, 180.0, 0.0)]);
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
                Entity::arc(p(150.0, 25.0), 8.0, 270.0, 90.0),
                Entity::Line { a: p(150.0, 33.0), b: p(90.0, 33.0) },
                Entity::arc(p(90.0, 25.0), 8.0, 90.0, 270.0),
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
            [Entity::arc(p(5.0, 0.0), 5.0, 0.0, 180.0)]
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
            [Entity::arc(p(10.0, 5.0), 5.0, 270.0, 90.0)]
        );
        // mouse below: the mirror image, which is stored the other way round
        assert_eq!(
            b.c.preview(p(10.0, -10.0)),
            [Entity::arc(p(10.0, -5.0), 5.0, 270.0, 90.0)]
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
        assert_eq!(b.d.entities[4], Entity::arc(p(205.0, 0.0), 5.0, 180.0, 0.0));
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
        // an arc between typed points ends on those points themselves, where its centre, radius
        // and angle alone would put the end a few digits off
        b.run(&["arc 12.7,-3.3 e 55.1,9.9 40", "line end 12.7,-3.3 @5,5", ""]);
        let Entity::Arc { center, radius, start, from, to, .. } = b.d.entities[0] else { panic!("{:?}", b.d.entities[0]) };
        let Entity::Line { a, .. } = b.d.entities[1] else { panic!("{:?}", b.d.entities[1]) };
        assert_eq!((from, to), (p(12.7, -3.3), p(55.1, 9.9)));
        assert_ne!(center.polar(radius, start), from);
        assert_eq!(a, p(12.7, -3.3));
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

    /// A level line, two uprights across it at x = 30 and x = 70, and
    /// nothing selected.
    fn crossed() -> Bench {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "line 30,-20 30,20", "line 70,-20 70,20", ""]);
        assert!(b.errors().is_empty());
        assert_eq!(b.d.entities.len(), 3);
        b.c.log.clear();
        b
    }

    fn a_line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: p(x0, y0), b: p(x1, y1) }
    }

    const TRIM: &str = "trim - click the piece to cut off (or type a point on it; Enter ends):";
    const TRIM_MORE: &str = "trim - click the piece to cut off (or type a point on it, undo; Enter ends):";
    const EXTEND: &str = "extend - click near the end to carry on (or type a point near it; Enter ends):";
    const EXTEND_MORE: &str = "extend - click near the end to carry on (or type a point near it, undo; Enter ends):";

    #[test]
    fn trim_asks_for_the_boundaries_and_then_for_each_piece() {
        let mut b = crossed();
        b.run(&["trim"]);
        assert_eq!(b.c.prompt(), "trim - select boundaries: click, drag, or type w, c, all, last, r (Enter when done):");
        assert!(b.c.picks(), "the mouse selects, as in select");
        // the two uprights, each by a point on it; r and a as in select
        b.run(&["30,10 70,10", "r"]);
        assert_eq!(b.c.prompt(), "trim - remove boundaries: click, drag, or type w, c, all, last, a (Enter when done):");
        b.run(&["a"]);
        assert_eq!(b.c.selection(), [1, 2]);
        b.run(&[""]);
        assert_eq!(b.c.prompt(), TRIM);
        assert!(!b.c.picks(), "a click is now a piece to cut off");
        assert_eq!(*infos(&b).last().unwrap(), "Boundaries: the 2 objects selected.");
        // a point on the level line between the uprights: that piece goes, the piece beyond it
        // is added at the end of the drawing, and the uprights keep their places
        b.run(&["50,0"]);
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 30.0, 0.0), a_line(30.0, -20.0, 30.0, 20.0), a_line(70.0, -20.0, 70.0, 20.0), a_line(70.0, 0.0, 100.0, 0.0)]);
        assert_eq!(*infos(&b).last().unwrap(), "Object 1 (line) trimmed between 30,0 and 70,0; the piece beyond is object 4.");
        assert_eq!(b.c.prompt(), TRIM_MORE);
        assert_eq!(b.c.selection(), [1, 2], "the piece beyond is no boundary, as the line was none");
        // a click within 8 pixels of the first upright, above the line: nothing crosses it
        // between its ends, since the level line is no boundary
        let before = b.d.entities.clone();
        b.click(31.5, 10.0);
        assert_eq!(
            b.errors(),
            ["Object 2 (line) is not crossed by a boundary between its ends, so there is no piece to cut off. Nothing changed."]
        );
        assert_eq!(b.d.entities, before);
        // a click on nothing is no mistake
        b.click(50.0, 30.0);
        assert_eq!(*infos(&b).last().unwrap(), "Nothing there.");
        assert_eq!((b.errors().len(), b.c.prompt()), (1, TRIM_MORE));
        // Enter ends it; the boundaries stay selected, so Enter again goes straight on with them
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), TRIM);
        b.run(&["10,0"]);
        assert_eq!(b.errors().len(), 2, "the piece left of the first upright ends on it");
        b.c.cancel();
        assert_eq!((b.c.prompt(), b.c.selection()), ("Command:", &[1, 2][..]));
    }

    #[test]
    fn trim_takes_what_is_selected_as_the_boundaries() {
        let mut b = Bench::new();
        b.run(&["circle 0,0 50", "line 30,-70 30,70", "", "select last", "trim 50,0"]);
        assert_eq!(
            infos(&b)[1..],
            [
                "Boundaries: the 1 object selected.",
                "Object 1 (circle) trimmed between 30,-40 and 30,40; it is now an arc.",
            ]
        );
        let Entity::Arc { center, radius, from, to, .. } = b.d.entities[0] else { panic!("{:?}", b.d.entities[0]) };
        assert_eq!((center, radius, b.d.entities.len()), (p(0.0, 0.0), 50.0, 2));
        assert_eq!((from, to), (p(30.0, 40.0), p(30.0, -40.0)));
        // the line against the arc that is left: all of both are boundaries now
        b.run(&["select all", "trim 30,0"]);
        assert_eq!(b.d.entities[1], a_line(30.0, -70.0, 30.0, -40.0));
        assert_eq!(b.d.entities[2], a_line(30.0, 40.0, 30.0, 70.0));
        assert_eq!(b.c.selection(), [0, 1, 2], "the piece beyond is a boundary, as the line was");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn undo_in_trim_puts_back_one_object_at_a_time() {
        let mut b = crossed();
        let original = b.d.entities.clone();
        b.run(&["select all", "trim 50,0 30,10 70,-10"]);
        // the level line lost its middle; its two pieces then cut the uprights, each at its end
        assert_eq!(
            b.d.entities,
            [a_line(0.0, 0.0, 30.0, 0.0), a_line(30.0, -20.0, 30.0, 0.0), a_line(70.0, 0.0, 70.0, 20.0), a_line(70.0, 0.0, 100.0, 0.0)]
        );
        assert_eq!(b.c.selection(), [0, 1, 2, 3]);
        b.c.log.clear();
        b.run(&["u"]);
        assert_eq!(b.d.entities[2], original[2]);
        b.run(&["undo"]);
        assert_eq!(b.d.entities[1], original[1]);
        assert_eq!((b.d.entities.len(), b.c.prompt()), (4, TRIM_MORE));
        b.run(&["u"]);
        assert_eq!(b.d.entities, original);
        assert_eq!(b.c.selection(), [0, 1, 2], "the piece that is gone again is no longer selected");
        assert_eq!(infos(&b), ["Object 3 (line) is as it was.", "Object 2 (line) is as it was.", "Object 1 (line) is as it was."]);
        assert_eq!(b.c.prompt(), TRIM);
        b.run(&["u"]);
        assert_eq!(b.errors(), ["Nothing to undo: nothing has been trimmed since the command began."]);
        // what an earlier run of the command did is not undone by a later one
        b.run(&["50,0", "", "trim u"]);
        assert_eq!(b.errors().len(), 2);
        assert_eq!(b.d.entities.len(), 4);
    }

    #[test]
    fn extend_carries_an_end_on_and_says_so_when_it_meets_nothing() {
        let mut b = Bench::new();
        b.run(&["line 380,-60 395,-45", "circle 450,0 50", "line 380,90 400,90", "", "extend"]);
        assert_eq!(b.c.prompt(), "extend - select boundaries: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&["500,0", ""]);
        assert_eq!(b.c.prompt(), EXTEND);
        // the line carried on meets the circle at 410,-30 and again at 480,40: the first of them
        b.c.log.clear();
        b.run(&["394,-46"]);
        assert_eq!(b.d.entities[0], a_line(380.0, -60.0, 410.0, -30.0));
        assert_eq!(infos(&b), ["Object 1 (line) extended to 410,-30."]);
        assert_eq!(b.c.prompt(), EXTEND_MORE);
        // from there, on to the second
        b.run(&["409,-31"]);
        assert_eq!(b.d.entities[0], a_line(380.0, -60.0, 480.0, 40.0));
        // and from there, nothing: said in red, the drawing as it was, the command still asking,
        // and the rest of the typed line dropped
        let before = b.d.entities.clone();
        b.run(&["479,39 381,-59"]);
        assert_eq!(b.errors(), ["Object 1 (line) carried on from its end at 480,40 never meets a boundary. Nothing changed."]);
        // the other end points away from the circle; the level line passes above it; the circle
        // itself has no end
        b.run(&["381,-59"]);
        b.run(&["399,90"]);
        b.run(&["450,50"]);
        assert_eq!(
            b.errors()[1..],
            [
                "Object 1 (line) carried on from its end at 380,-60 never meets a boundary. Nothing changed.",
                "Object 3 (line) carried on from its end at 400,90 never meets a boundary. Nothing changed.",
                "Object 2 (circle) has no end to carry on. Nothing changed.",
            ]
        );
        assert_eq!(b.d.entities, before);
        assert_eq!(b.c.prompt(), EXTEND_MORE);
        // undo steps back through the two that worked
        b.run(&["u"]);
        assert_eq!(b.d.entities[0], a_line(380.0, -60.0, 410.0, -30.0));
        b.run(&["u", "u"]);
        assert_eq!(b.d.entities[0], a_line(380.0, -60.0, 395.0, -45.0));
        assert_eq!(*b.errors().last().unwrap(), "Nothing to undo: nothing has been extended since the command began.");
    }

    #[test]
    fn an_arc_is_extended_round_to_the_boundary_from_the_end_pointed_at() {
        let mut b = Bench::new();
        b.run(&["arc c 600,0 600,50 550,0", "line 630,-70 630,70", "", "select last", "extend 601,50 551,1"]);
        assert_eq!(infos(&b)[2..], ["Object 1 (arc) extended to 630,40.", "Object 1 (arc) extended to 630,-40."]);
        let Entity::Arc { from, to, .. } = b.d.entities[0] else { panic!("{:?}", b.d.entities[0]) };
        assert_eq!((from, to), (p(630.0, 40.0), p(630.0, -40.0)));
        // both ends are on the boundary now, and beyond it the circle meets nothing else
        b.run(&["629,41"]);
        assert_eq!(b.errors().len(), 1);
        assert!(b.errors()[0].starts_with("Object 1 (arc) carried on round from its end at 630,40 meets no boundary before it is back at its other end."));
    }

    #[test]
    fn trim_and_extend_refuse_what_they_cannot_change_and_words_that_are_no_points() {
        let mut b = Bench::new();
        b.run(&["rect 0,0 @100,60", "line -20,30 120,30", "", "select all", "trim 0,10"]);
        assert_eq!(b.errors(), ["Object 1 (polyline) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed."]);
        // the rectangle is a boundary all the same: the line is cut where it enters and leaves it
        b.run(&["50,30"]);
        assert_eq!((&b.d.entities[1], &b.d.entities[2]), (&a_line(-20.0, 30.0, 0.0, 30.0), &a_line(100.0, 30.0, 120.0, 30.0)));
        b.run(&["there"]);
        assert_eq!(b.errors()[1], "\"there\" is not a piece to cut off. Click one, or type a point on it such as 10,20, or undo.");
        assert_eq!(b.c.prompt(), TRIM_MORE);
        // extend, with the same boundaries: the rectangle has no end to carry on either
        b.run(&["extend 0,10"]);
        assert_eq!(b.errors()[2], "Object 1 (polyline) cannot be extended: extend carries on lines and arcs. Nothing changed.");
        b.run(&["there"]);
        assert_eq!(b.errors()[3], "\"there\" is not an end to carry on. Click near one, or type a point near it such as 10,20, or undo.");
        // another command takes over, as from any other
        b.run(&["circle"]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        // with nothing drawn there is nothing to select, and nothing to trim
        let mut b = Bench::new();
        b.run(&["trim", ""]);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), ("Command:", "Nothing is selected."));
    }

    #[test]
    fn a_typed_point_trims_the_nearest_object_at_any_zoom_and_a_click_only_within_reach() {
        let mut results = Vec::new();
        for zoom in ["zoom 0.01", "zoom 1", "zoom 250"] {
            let mut b = crossed();
            b.run(&[zoom, "", "select all", "trim 49,3 30,12", "", "extend 71,-14"]);
            assert_eq!(b.errors(), ["Object 3 (line) carried on from its end at 70,-20 never meets a boundary. Nothing changed."]);
            results.push(b.d.entities);
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[1], results[2]);
        assert_eq!(results[0][..2], [a_line(0.0, 0.0, 30.0, 0.0), a_line(30.0, -20.0, 30.0, 0.0)]);
        // a click 3 units off the line is 12 pixels off at 4 pixels a unit
        let mut b = crossed();
        b.run(&["select all", "trim"]);
        b.click(50.0, 3.0);
        assert_eq!((b.d.entities.len(), *infos(&b).last().unwrap()), (3, "Nothing there."));
        b.click(50.0, 1.5);
        assert_eq!(b.d.entities.len(), 4);
    }

    #[test]
    fn the_piece_a_click_would_cut_off_or_add_is_known_beforehand() {
        let mut b = crossed();
        assert_eq!(b.c.piece(p(50.0, 0.5), &b.d, &b.v), None, "no trim is asking");
        b.run(&["select all", "trim"]);
        assert_eq!(b.c.piece(p(50.0, 0.5), &b.d, &b.v), Some((a_line(30.0, 0.0, 70.0, 0.0), false)));
        assert_eq!(b.c.piece(p(90.0, -0.5), &b.d, &b.v), Some((a_line(70.0, 0.0, 100.0, 0.0), false)));
        assert_eq!(b.c.piece(p(30.5, 10.0), &b.d, &b.v), Some((a_line(30.0, 0.0, 30.0, 20.0), false)));
        assert_eq!(b.c.piece(p(50.0, 10.0), &b.d, &b.v), None, "nothing under the mouse");
        assert!(b.c.marked(Some(p(50.0, 0.5)), &b.d, &b.v).is_empty(), "the piece is shown, not the whole object");
        // extend: what would be added, and nothing where no boundary is ahead
        b.run(&["", "line 40,10 60,10", "", "extend"]);
        assert_eq!(b.c.piece(p(58.0, 10.0), &b.d, &b.v), Some((a_line(60.0, 10.0, 70.0, 10.0), true)));
        assert_eq!(b.c.piece(p(42.0, 10.0), &b.d, &b.v), Some((a_line(40.0, 10.0, 30.0, 10.0), true)));
        assert_eq!(b.c.piece(p(30.0, 19.0), &b.d, &b.v), None);
        // looking changes nothing
        assert_eq!(b.d.entities.len(), 4);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    // Offset.

    const OFFSET_HOW: &str = "offset - distance (or t for through a point):";
    const OFFSET_WHAT: &str = "offset - click the object to offset (or type a point on it; Enter ends):";
    const OFFSET_MORE: &str = "offset - click the object to offset (or type a point on it, undo; Enter ends):";
    const OFFSET_SIDE: &str = "offset - click the side to put the copy on (or type a point on that side):";
    const OFFSET_THROUGH: &str = "offset - point the copy goes through:";

    #[test]
    fn offset_asks_for_a_distance_then_for_each_copy_an_object_and_a_side() {
        let mut b = Bench::new();
        b.run(&["line 0,0 40,30", "", "offset"]);
        assert_eq!(b.c.prompt(), OFFSET_HOW);
        b.run(&["5"]);
        assert_eq!(b.c.prompt(), OFFSET_WHAT);
        b.run(&["20,15"]);
        assert_eq!(b.c.prompt(), OFFSET_SIDE);
        assert_eq!(b.d.entities.len(), 1);
        b.run(&["0,30"]);
        assert_eq!(b.c.prompt(), OFFSET_MORE);
        assert_eq!(b.d.entities[1], a_line(-3.0, 4.0, 37.0, 34.0));
        assert_eq!(*infos(&b).last().unwrap(), "Object 1 (line) offset by 5: the new line is object 2.");
        // the next copy, both answers on one line: the other side
        b.run(&["20,15 40,0"]);
        assert_eq!(b.d.entities[2], a_line(3.0, -4.0, 43.0, 26.0));
        // a typed point takes the nearest object, which may be a copy
        b.run(&["-3,5 -30,30"]);
        assert_eq!(b.d.entities[3], a_line(-6.0, 8.0, 34.0, 38.0));
        assert_eq!(*infos(&b).last().unwrap(), "Object 2 (line) offset by 5: the new line is object 4.");
        // Enter ends the command, and Enter again starts it afresh
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), OFFSET_HOW);
        // all of it on one line, by its short name; the original is left as it was
        b.run(&["", "o 2.5 20,15 0,30", ""]);
        assert_eq!(b.d.entities[4], a_line(-1.5, 2.0, 38.5, 32.0));
        assert_eq!(b.d.entities[0], a_line(0.0, 0.0, 40.0, 30.0));
        // pointing at objects and sides does not move the point that @ starts from
        b.run(&["line @0,0 @10,0", ""]);
        assert_eq!(b.d.entities[5], a_line(40.0, 30.0, 50.0, 30.0));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn offset_by_the_same_typed_points_makes_the_same_copy_at_any_zoom() {
        let mut results = Vec::new();
        for zoom in ["zoom 0.01", "zoom 1", "zoom 250"] {
            let mut b = Bench::new();
            b.run(&[zoom, "", "polyline 0,0 92,0 100,6 100,60 0,60 close", "circle 200,0 25", "offset 6 50,3 50,30 228,0 300,0", ""]);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
            results.push(b.d.entities);
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[1], results[2]);
        assert_eq!(results[0][2], Entity::straight(vec![p(6.0, 6.0), p(90.0, 6.0), p(94.0, 9.0), p(94.0, 54.0), p(6.0, 54.0)], true));
        assert_eq!(results[0][3], Entity::Circle { center: p(200.0, 0.0), radius: 31.0 });
    }

    #[test]
    fn offset_wants_a_distance_first_and_points_after() {
        let mut b = Bench::new();
        b.run(&["circle 0,0 5", "offset 0"]);
        b.run(&["-3"]);
        b.run(&["far"]);
        b.run(&["10,20"]);
        assert_eq!(
            b.errors(),
            [
                "The distance must be more than zero.",
                "The distance must be more than zero.",
                "\"far\" is not a distance. Type a number such as 5, or t to give a point the copy goes through.",
                "\"10,20\" is not a distance. Type a number such as 5, or t to give a point the copy goes through.",
            ]
        );
        assert_eq!(b.c.prompt(), OFFSET_HOW);
        // a click says nothing about a distance
        b.click(5.0, 0.0);
        assert_eq!(b.c.prompt(), OFFSET_HOW);
        b.run(&["2"]);
        b.run(&["there"]);
        assert_eq!(b.errors()[4], "\"there\" is not an object. Click one, or type a point on it such as 10,20, or undo.");
        assert_eq!(b.c.prompt(), OFFSET_WHAT);
        b.run(&["5,0"]);
        b.run(&["there"]);
        assert_eq!(b.errors()[5], "\"there\" is not a side. Click on the side the copy is to be on, or type a point there such as 10,20.");
        assert_eq!(b.c.prompt(), OFFSET_SIDE);
        // Escape gives up; nothing was made
        b.c.cancel();
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 1));
        // another command takes over, as from any other
        b.run(&["offset 2", "circle"]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        // with nothing drawn there is nothing to offset
        let mut b = Bench::new();
        b.run(&["offset 5 1,1"]);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), (OFFSET_WHAT, "Nothing is drawn yet."));
    }

    #[test]
    fn an_offset_that_cannot_be_made_is_refused_and_the_drawing_is_left_alone() {
        let mut b = Bench::new();
        b.run(&["circle 0,0 5", "rectangle 60,-30 @100,60", "arc c 40,0 45,0 40,5"]);
        let before = b.d.entities.clone();
        // a circle and an arc inward by more than the radius; a plate until nothing is left; a
        // point that is on the object; a copy through the centre
        b.run(&["offset 8 5,0 1,0"]);
        b.run(&["45,0 41,1"]);
        b.run(&["", "offset 30 60,0 110,0"]);
        b.run(&["60,0 60,10"]);
        b.run(&["", "offset t 5,0 0,0"]);
        assert_eq!(
            b.errors(),
            [
                "Object 1 (circle) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.",
                "Object 3 (arc) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.",
                "Object 2 (polyline) offset by 30 to that side leaves nothing: every side of it has closed up by then. Nothing changed.",
                "Object 2 (polyline) passes through that point, 60,10, so it names no side of it; give a point to one side. Nothing changed.",
                "Object 1 (circle) has its center at that point, 0,0, and nothing round a center goes through it. Nothing changed.",
            ]
        );
        assert_eq!(b.d.entities, before);
        // after a refusal the command asks for an object again, and goes on working
        assert_eq!(b.c.prompt(), OFFSET_WHAT);
        b.run(&["5,0 0,9"]);
        assert_eq!(b.d.entities[3], Entity::Circle { center: Point::ORIGIN, radius: 9.0 });
        assert_eq!(*infos(&b).last().unwrap(), "Object 1 (circle) offset through 0,9, 4 from it: the new circle is object 4.");
        assert_eq!(b.c.prompt(), OFFSET_MORE);
    }

    #[test]
    fn offset_says_which_sides_of_a_polyline_closed_up() {
        let mut b = Bench::new();
        b.run(&["polyline 0,0 92,0 100,6 100,60 0,60 close", "offset 15 50,0 50,30", ""]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 1 (polyline) offset by 15: the new polyline is object 2. Side 2 closed up at that distance and is left out."
        );
        assert_eq!(b.d.entities[1], rectangle(p(15.0, 15.0), p(85.0, 45.0)));
        // a round bite out of a side: 6 outside it, the sides at its corners no longer meet
        b.run(&["polyline 0,100 40,100 a s 50,110 60,100 l 100,100 100,160 0,160 close", "offset 6 20,100 20,80", ""]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 3 (polyline) offset by 6: the new polyline is object 4. 2 corners are rounded: the sides either side of them, carried on, no longer meet."
        );
        // a tab 4 wide on a plate: its three sides go together
        b.run(&["polyline 200,0 300,0 300,60 260,60 260,70 256,70 256,60 200,60 close", "offset 3 250,0 250,30", ""]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 5 (polyline) offset by 3: the new polyline is object 6. Sides 4, 5 and 6 closed up at that distance and are left out."
        );
        assert_eq!(b.d.entities[5], rectangle(p(203.0, 3.0), p(297.0, 57.0)));
        assert!(b.errors().is_empty());
    }

    #[test]
    fn offset_undo_takes_back_the_copy_made_last() {
        let mut b = Bench::new();
        b.run(&["line 0,0 40,30", "", "offset 5 20,15 0,30 20,15 40,0"]);
        assert_eq!(b.d.entities.len(), 3);
        b.run(&["undo"]);
        assert_eq!((b.d.entities.len(), *infos(&b).last().unwrap()), (2, "Object 3 is gone again."));
        assert_eq!(b.c.prompt(), OFFSET_MORE);
        // with an object picked, undo lets go of it as well
        b.run(&["20,15"]);
        assert_eq!(b.c.prompt(), OFFSET_SIDE);
        b.run(&["u"]);
        assert_eq!((b.d.entities.len(), b.c.prompt()), (1, OFFSET_WHAT));
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 40.0, 30.0)]);
        b.run(&["u"]);
        assert_eq!(b.errors(), ["Nothing to undo: nothing has been offset since the command began."]);
        // what an earlier run of the command made is not this run's to take back
        b.run(&["20,15 0,30", "", "offset 5", "undo"]);
        assert_eq!((b.d.entities.len(), b.errors().len()), (2, 2));
    }

    #[test]
    fn offset_through_a_point_takes_a_snap_for_that_point() {
        let mut b = Bench::new();
        b.run(&["circle 50,0 20", "line 0,60 100,60", "", "offset t"]);
        assert_eq!(b.c.prompt(), OFFSET_WHAT);
        b.run(&["50,60"]);
        assert_eq!(b.c.prompt(), OFFSET_THROUGH);
        // typed: the centre of the circle nearest 70,0
        b.run(&["cen 70,0"]);
        assert_eq!(b.d.entities[2], a_line(0.0, 0.0, 100.0, 0.0));
        assert_eq!(infos(&b)[infos(&b).len() - 2..], ["  cen at 50,0", "Object 2 (line) offset through 50,0, 60 from it: the new line is object 3."]);
        // clicked: the object under the mouse, then a click near the top of the circle, which
        // the snaps that are always on take to the end of nothing and the middle of nothing,
        // so it is used as clicked
        b.click(50.0, 60.5);
        assert_eq!(b.c.prompt(), OFFSET_THROUGH);
        b.click(50.0, 30.0);
        assert_eq!(b.d.entities[3], a_line(0.0, 30.0, 100.0, 30.0));
        // near the end of the copy just made, the click snaps onto that end
        b.click(50.0, 60.5);
        assert_eq!(b.c.snap_at(p(99.0, 30.5), &b.d, &b.v).map(|s| s.point), Some(p(100.0, 30.0)));
        b.c.cancel();
        // the side of a copy at a distance is not a point of the drawing: no snap is offered
        b.run(&["offset 5"]);
        b.click(50.0, 60.5);
        assert_eq!(b.c.prompt(), OFFSET_SIDE);
        assert_eq!(b.c.snap_at(p(99.0, 30.5), &b.d, &b.v).map(|s| s.point), None);
        b.click(99.0, 30.5);
        assert_eq!(b.d.entities[4], a_line(0.0, 55.0, 100.0, 55.0));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_click_offsets_the_object_under_the_mouse_and_the_copy_is_known_beforehand() {
        let mut b = Bench::new();
        b.run(&["rectangle 0,0 @100,60", "offset 5"]);
        // while it asks for an object, the one a click would take is marked
        assert_eq!(b.c.marked(Some(p(50.0, 0.5)), &b.d, &b.v), [0]);
        assert!(b.c.marked(Some(p(50.0, 10.0)), &b.d, &b.v).is_empty());
        assert!(b.c.carried(p(50.0, 20.0), &b.d).is_empty());
        // a click on nothing takes nothing
        b.click(50.0, 10.0);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), (OFFSET_WHAT, "Nothing there."));
        b.click(50.0, 0.5);
        assert_eq!(b.c.prompt(), OFFSET_SIDE);
        // the object taken stays marked wherever the mouse is, and the copy follows the mouse
        // from one side to the other
        assert_eq!(b.c.marked(Some(p(300.0, 300.0)), &b.d, &b.v), [0]);
        assert_eq!(b.c.carried(p(50.0, 20.0), &b.d), [rectangle(p(5.0, 5.0), p(95.0, 55.0))]);
        assert_eq!(b.c.carried(p(50.0, -20.0), &b.d), [rectangle(p(-5.0, -5.0), p(105.0, 65.0))]);
        assert!(b.c.carried(p(50.0, 0.0), &b.d).is_empty(), "on the object there is no side");
        assert_eq!(b.d.entities.len(), 1, "looking changes nothing");
        b.click(50.0, 20.0);
        assert_eq!(b.d.entities[1], rectangle(p(5.0, 5.0), p(95.0, 55.0)));
        assert_eq!(b.c.prompt(), OFFSET_MORE);
        assert!(b.c.carried(p(50.0, 20.0), &b.d).is_empty());
        // through a point: the copy goes through the mouse
        b.run(&["", "offset t"]);
        b.click(50.0, 0.5);
        assert_eq!(b.c.carried(p(50.0, -7.5), &b.d), [rectangle(p(-7.5, -7.5), p(107.5, 67.5))]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    const FILLET_SIZE: &str = "fillet - radius (0 for a sharp corner):";
    const FILLET: &str = "fillet - click the first line or arc, on the piece to keep (or type a point on it; Enter ends):";
    const FILLET_MORE: &str = "fillet - click the first line or arc, on the piece to keep (or type a point on it, undo; Enter ends):";
    const FILLET_SECOND: &str = "fillet - click the second, on the piece to keep (or type a point on it):";
    const CHAMFER_SIZE: &str = "chamfer - first distance (or a for a distance and an angle):";
    const CHAMFER: &str = "chamfer - click the first line, on the piece to keep (or type a point on it; Enter ends):";
    const CHAMFER_MORE: &str = "chamfer - click the first line, on the piece to keep (or type a point on it, undo; Enter ends):";
    const CHAMFER_SECOND: &str = "chamfer - click the second line, on the piece to keep (or type a point on it):";

    fn an_arc(center: Point, radius: f64, from: Point, to: Point) -> Entity {
        Entity::Arc { center, radius, start: center.angle_to(from), end: center.angle_to(to), from, to }
    }

    #[test]
    fn fillet_asks_for_a_radius_then_for_two_objects_at_a_time() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "line 100,0 100,60", "fillet"]);
        assert_eq!(b.c.prompt(), FILLET_SIZE);
        b.run(&["10"]);
        assert_eq!(b.c.prompt(), FILLET);
        b.run(&["50,0"]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), (FILLET_SECOND, 2));
        b.run(&["100,30"]);
        assert_eq!(b.c.prompt(), FILLET_MORE);
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 90.0, 0.0), a_line(100.0, 10.0, 100.0, 60.0), an_arc(p(90.0, 10.0), 10.0, p(90.0, 0.0), p(100.0, 10.0))]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Objects 1 (line) and 2 (line) filleted with a radius of 10: they now end at 90,0 and 100,10, and the arc between those points, about 90,10, is object 3."
        );
        // Enter ends the command, and Enter again starts it afresh
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), FILLET_SIZE);
        // all of it on one line, by its short name: a line and an arc, and then two more lines
        // with a radius of 0, which adds nothing
        b.run(&["", "arc c 200,0 250,0 200,50", "line 210,37 280,37", "f 15 260,37 214,48", ""]);
        assert_eq!(b.d.entities[3], an_arc(p(200.0, 0.0), 50.0, p(230.0, 40.0), p(200.0, 50.0)));
        assert_eq!(b.d.entities[4], a_line(239.0, 37.0, 280.0, 37.0));
        assert_eq!(b.d.entities[5], an_arc(p(239.0, 52.0), 15.0, p(230.0, 40.0), p(239.0, 37.0)));
        b.run(&["line 0,-200 40,-170", "line 100,-200 90,-170", "fillet 0 20,-185 95,-185", ""]);
        assert_eq!(b.d.entities[6..], [a_line(0.0, -200.0, 80.0, -140.0), a_line(100.0, -200.0, 80.0, -140.0)]);
        assert_eq!(*infos(&b).last().unwrap(), "Objects 7 (line) and 8 (line) now end in a sharp corner at 80,-140.");
        // pointing at objects does not move the point that @ starts from
        b.run(&["line @0,0 @10,0", ""]);
        assert_eq!(b.d.entities[8], a_line(90.0, -170.0, 100.0, -170.0));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_corner_of_a_polyline_is_filleted_and_chamfered_in_place() {
        let mut b = Bench::new();
        b.run(&["rectangle 200,-260 @100,60", "fillet 10 250,-260 300,-230", "300,-230 250,-200"]);
        assert_eq!(
            infos(&b),
            [
                "Object 1 (polyline) filleted with a radius of 10 between sides 1 and 2: the arc from 290,-260 to 300,-250, about 290,-250, is now side 2 of 5.",
                "Object 1 (polyline) filleted with a radius of 10 between sides 3 and 4: the arc from 300,-210 to 290,-200, about 290,-210, is now side 4 of 6.",
            ]
        );
        b.run(&["chamfer 5 3 250,-200 200,-230", "", "chamfer a 10 45 200,-230 250,-260", ""]);
        assert_eq!(
            infos(&b)[2..],
            [
                "Object 1 (polyline) chamfered by 5 and 3 between sides 5 and 6: the cut from 205,-200 to 200,-203 is now side 6 of 7.",
                "Object 1 (polyline) chamfered by 10 at 45 degrees between sides 7 and 1: the cut from 200,-250 to 210,-260 is now side 1 of 8.",
            ]
        );
        let quarter = 0.41421356237309503;
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: p(x, y), bulge };
        let verts = vec![
            v(200.0, -250.0, 0.0),
            v(210.0, -260.0, 0.0),
            v(290.0, -260.0, quarter),
            v(300.0, -250.0, 0.0),
            v(300.0, -210.0, quarter),
            v(290.0, -200.0, 0.0),
            v(205.0, -200.0, 0.0),
            v(200.0, -203.0, 0.0),
        ];
        assert_eq!(b.d.entities, [Entity::Polyline { verts, closed: true }]);
        // a side used up to its far end is said
        b.run(&["rectangle 0,0 @100,16", "fillet 8 50,0 100,4 100,12 50,16", ""]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 2 (polyline) filleted with a radius of 8 between sides 3 and 4: the arc from 100,8 to 92,16, about 92,8, is now side 3 of 5. Side 3 is used up whole."
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn chamfer_asks_for_two_distances_or_a_distance_and_an_angle() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "line 100,0 100,60", "chamfer"]);
        assert_eq!(b.c.prompt(), CHAMFER_SIZE);
        b.run(&["5"]);
        assert_eq!(b.c.prompt(), "chamfer - second distance:");
        b.run(&["3"]);
        assert_eq!(b.c.prompt(), CHAMFER);
        b.run(&["50,0"]);
        assert_eq!(b.c.prompt(), CHAMFER_SECOND);
        b.run(&["100,30"]);
        assert_eq!(b.c.prompt(), CHAMFER_MORE);
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 95.0, 0.0), a_line(100.0, 3.0, 100.0, 60.0), a_line(95.0, 0.0, 100.0, 3.0)]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Objects 1 (line) and 2 (line) chamfered by 5 and 3: they now end at 95,0 and 100,3, and the line between those points is object 3."
        );
        // the first distance goes with the one pointed at first
        b.run(&["", "line 0,100 100,100", "line 100,100 100,160", "cha 5 3 100,130 50,100", ""]);
        assert_eq!(b.d.entities[3..], [a_line(0.0, 100.0, 97.0, 100.0), a_line(100.0, 105.0, 100.0, 160.0), a_line(100.0, 105.0, 97.0, 100.0)]);
        // a distance and an angle
        b.run(&["line 330,-300 420,-300", "line 400,-320 400,-240", "chamfer a"]);
        assert_eq!(b.c.prompt(), "chamfer - distance along the first line:");
        b.run(&["12"]);
        assert_eq!(b.c.prompt(), "chamfer - angle of the cut from the first line, in degrees:");
        b.run(&["45", "350,-300 400,-260", ""]);
        assert_eq!(b.d.entities[6..], [a_line(330.0, -300.0, 388.0, -300.0), a_line(400.0, -288.0, 400.0, -240.0), a_line(388.0, -300.0, 400.0, -288.0)]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Objects 7 (line) and 8 (line) chamfered by 12 at 45 degrees: they now end at 388,-300 and 400,-288, and the line between those points is object 9."
        );
        // 0 and 0 is a sharp corner
        b.run(&["line 0,-200 40,-170", "line 100,-200 90,-170", "chamfer 0 0 20,-185 95,-185", ""]);
        assert_eq!(b.d.entities[9..], [a_line(0.0, -200.0, 80.0, -140.0), a_line(100.0, -200.0, 80.0, -140.0)]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn fillet_and_chamfer_want_their_sizes_first_and_points_after() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "line 100,0 100,60", "fillet -1"]);
        b.run(&["big"]);
        b.run(&["10,20"]);
        // a click says nothing about a radius
        b.click(50.0, 0.0);
        assert_eq!(b.c.prompt(), FILLET_SIZE);
        b.run(&["chamfer -5"]);
        b.run(&["5 -3"]);
        b.run(&["0"]);
        b.run(&["x"]);
        assert_eq!(b.c.prompt(), "chamfer - second distance:");
        b.run(&["chamfer 0 5"]);
        b.run(&["chamfer a 0"]);
        b.run(&["10 0"]);
        b.run(&["180"]);
        b.run(&["steep"]);
        assert_eq!(b.c.prompt(), "chamfer - angle of the cut from the first line, in degrees:");
        b.run(&["30", "there"]);
        assert_eq!(b.c.prompt(), CHAMFER);
        assert_eq!(
            b.errors(),
            [
                "The radius cannot be less than zero.",
                "\"big\" is not a radius. Type a number such as 5, or 0 for a sharp corner.",
                "\"10,20\" is not a radius. Type a number such as 5, or 0 for a sharp corner.",
                "A distance cannot be less than zero.",
                "A distance cannot be less than zero.",
                "One distance is zero and the other is not. Give both as 0 for a sharp corner, or both as more than zero.",
                "\"x\" is not a distance. Type a number such as 5.",
                "One distance is zero and the other is not. Give both as 0 for a sharp corner, or both as more than zero.",
                "The distance must be more than zero.",
                "The angle must be more than 0 and less than 180 degrees.",
                "The angle must be more than 0 and less than 180 degrees.",
                "\"steep\" is not an angle. Type a number of degrees such as 45.",
                "\"there\" is not an object. Click one, or type a point on it such as 10,20, or undo.",
            ]
        );
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 100.0, 0.0), a_line(100.0, 0.0, 100.0, 60.0)]);
        // Escape gives up; another command takes over, as from any other
        b.c.cancel();
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["fillet 5 50,0", "circle"]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        b.run(&["", "chamfer", "line"]);
        assert_eq!(b.c.prompt(), "line - first point:");
        // with nothing drawn there is nothing to point at
        let mut b = Bench::new();
        b.run(&["fillet 5 1,1"]);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), (FILLET, "Nothing is drawn yet."));
    }

    #[test]
    fn a_corner_that_cannot_be_made_is_refused_and_the_drawing_is_left_alone() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "line 0,20 100,20", "line 200,0 300,0", "line 300,0 300,60"]);
        b.run(&["arc c 0,-100 50,-100 -50,-100", "line -40,-50 40,-50", "circle 200,-100 20", "rectangle 300,-130 @100,60"]);
        let before = b.d.entities.clone();
        // parallel lines; a radius too big for the upright; a line that only touches the arc; a
        // circle; the same line twice; two sides of the plate that share no corner; a side of
        // the plate and a line
        b.run(&["fillet 80 50,0 50,20"]);
        b.run(&["250,0 300,30"]);
        b.run(&["", "fillet 5 -20,-50 30,-60"]);
        b.run(&["250,0 220,-100"]);
        b.run(&["250,0 210,0"]);
        b.run(&["350,-130 350,-70"]);
        b.run(&["350,-130 300,30"]);
        // a chamfer too long for the upright; of an arc; at an angle that never reaches
        b.run(&["", "chamfer 5 70 250,0 300,30"]);
        b.run(&["-20,-50 30,-60"]);
        b.run(&["", "chamfer a 10 90 250,0 300,30"]);
        assert_eq!(
            b.errors(),
            [
                "Objects 1 (line) and 2 (line) are parallel: carried on they never meet, so there is no corner to round. Nothing changed.",
                "Objects 3 (line) and 4 (line) cannot be filleted with a radius of 80: the arc would touch object 4 (line) 80 from the corner at 300,0, and it ends 60 from there. Nothing changed.",
                "Objects 6 (line) and 5 (arc) meet at 0,-50 running along each other, not at an angle: there is no corner there to round. Nothing changed.",
                "Object 7 (circle) has no end to cut back or carry on: fillet works on lines, arcs and the corners of polylines. Nothing changed.",
                "That is object 3 (line) again: fillet takes two different objects, or two sides of one polyline. Nothing changed.",
                "Sides 1 and 3 of object 8 (polyline) do not share a corner: point at two sides that follow each other. Nothing changed.",
                "Objects 8 (polyline) and 4 (line) cannot be filleted together: a side of a polyline goes with the side next to it in the same polyline only. Nothing changed.",
                "Objects 3 (line) and 4 (line) cannot be chamfered by 5 and 70: the cut would reach object 4 (line) 70 from the corner at 300,0, and it ends 60 from there. Nothing changed.",
                "Object 5 (arc) is not straight: chamfer cuts the corner between two lines, or two straight sides of a polyline. Nothing changed.",
                "Objects 3 (line) and 4 (line) cannot be chamfered by 10 at 90 degrees: a cut that leaves object 3 (line) at that angle never reaches object 4 (line). Nothing changed.",
            ]
        );
        assert_eq!(b.d.entities, before);
        // after a refusal the command asks for a first object again, and goes on working
        assert_eq!(b.c.prompt(), CHAMFER);
        b.run(&["", "fillet 20 250,0 300,30"]);
        assert_eq!(b.c.prompt(), FILLET_MORE);
        assert_eq!(b.d.entities[2..4], [a_line(200.0, 0.0, 280.0, 0.0), a_line(300.0, 20.0, 300.0, 60.0)]);
        assert_eq!(b.d.entities.len(), before.len() + 1);
    }

    #[test]
    fn undo_in_fillet_and_chamfer_takes_back_the_corner_made_last() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "line 100,0 100,60", "rectangle 200,0 @100,60"]);
        let before = b.d.entities.clone();
        b.run(&["fillet 10 50,0 100,30 250,0 300,30"]);
        assert_eq!(b.d.entities.len(), 4);
        b.run(&["undo"]);
        assert_eq!(*infos(&b).last().unwrap(), "Object 3 is as it was.");
        assert_eq!(b.d.entities[2], before[2]);
        // with a first object pointed at, undo lets go of it as well
        b.run(&["250,0"]);
        assert_eq!(b.c.prompt(), FILLET_SECOND);
        b.run(&["u"]);
        assert_eq!(*infos(&b).last().unwrap(), "Objects 1 and 2 are as they were, and object 4 is gone again.");
        assert_eq!((b.c.prompt(), &b.d.entities), (FILLET, &before));
        b.run(&["u"]);
        assert_eq!(b.errors(), ["Nothing to undo: nothing has been filleted since the command began."]);
        // a sharp corner added nothing, so nothing is taken away with it
        b.run(&["", "line 0,-200 40,-170", "line 100,-200 90,-170", "chamfer 0 0 20,-185 95,-185", "undo"]);
        assert_eq!(*infos(&b).last().unwrap(), "Objects 4 and 5 are as they were.");
        assert_eq!(b.d.entities[3..], [a_line(0.0, -200.0, 40.0, -170.0), a_line(100.0, -200.0, 90.0, -170.0)]);
        // what an earlier run of the command made is not this run's to take back
        b.run(&["20,-185 95,-185", "", "chamfer 2 2", "undo"]);
        assert_eq!(b.errors()[1], "Nothing to undo: nothing has been chamfered since the command began.");
        assert_eq!(b.d.entities[3..], [a_line(0.0, -200.0, 80.0, -140.0), a_line(100.0, -200.0, 80.0, -140.0)]);
    }

    #[test]
    fn fillet_by_the_same_typed_points_makes_the_same_corner_at_any_zoom() {
        let mut results = Vec::new();
        for zoom in ["zoom 0.01", "zoom 1", "zoom 250"] {
            let mut b = Bench::new();
            b.run(&[zoom, "", "line 20,100 100,100", "line 30,140 60,180", "rectangle 200,0 @100,60"]);
            b.run(&["fillet 5 50,100 45,160 250,0 300,30", "", "chamfer 5 3 300,30 250,60", ""]);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
            results.push(b.d.entities);
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[1], results[2]);
        assert_eq!(results[0][..2], [a_line(10.0, 100.0, 100.0, 100.0), a_line(6.0, 108.0, 60.0, 180.0)]);
        assert_eq!(results[0][3], an_arc(p(10.0, 105.0), 5.0, p(6.0, 108.0), p(10.0, 100.0)));
    }

    #[test]
    fn a_click_fillets_the_objects_under_the_mouse_and_the_arc_is_known_beforehand() {
        let mut b = Bench::new();
        b.run(&["line -50,0 50,0", "line 0,-50 0,50", "rectangle 100,0 @100,60", "fillet 10"]);
        // while it asks for the first, the one a click would take is marked
        assert_eq!(b.c.marked(Some(p(30.0, 0.5)), &b.d, &b.v), [0]);
        assert!(b.c.marked(Some(p(30.0, 20.0)), &b.d, &b.v).is_empty());
        assert_eq!(b.c.piece(p(30.0, 0.5), &b.d, &b.v), None);
        // a click on nothing takes nothing
        b.click(30.0, 20.0);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), (FILLET, "Nothing there."));
        b.click(30.0, 0.5);
        assert_eq!(b.c.prompt(), FILLET_SECOND);
        // the first stays marked, with the one under the mouse, and the arc a click there
        // would make is known: in the corner on the side of each that was pointed at
        assert_eq!(b.c.marked(Some(p(300.0, 300.0)), &b.d, &b.v), [0]);
        assert_eq!(b.c.marked(Some(p(0.5, 30.0)), &b.d, &b.v), [0, 1]);
        assert_eq!(b.c.piece(p(0.5, 30.0), &b.d, &b.v), Some((an_arc(p(10.0, 10.0), 10.0, p(0.0, 10.0), p(10.0, 0.0)), true)));
        assert_eq!(b.c.piece(p(0.5, -30.0), &b.d, &b.v), Some((an_arc(p(10.0, -10.0), 10.0, p(10.0, 0.0), p(0.0, -10.0)), true)));
        assert_eq!(b.c.piece(p(300.0, 300.0), &b.d, &b.v), None);
        assert_eq!(b.c.piece(p(150.0, 0.5), &b.d, &b.v), None, "a line and a side of a polyline make no corner");
        assert_eq!(b.d.entities.len(), 3, "looking changes nothing");
        b.click(0.5, 30.0);
        assert_eq!(b.d.entities[..2], [a_line(10.0, 0.0, 50.0, 0.0), a_line(0.0, 10.0, 0.0, 50.0)]);
        assert_eq!(b.d.entities[3], an_arc(p(10.0, 10.0), 10.0, p(0.0, 10.0), p(10.0, 0.0)));
        assert_eq!(b.c.prompt(), FILLET_MORE);
        // two sides of the plate: the arc that would become a side of it
        b.click(150.0, 0.5);
        assert_eq!(b.c.marked(Some(p(199.5, 30.0)), &b.d, &b.v), [2]);
        assert_eq!(b.c.piece(p(199.5, 30.0), &b.d, &b.v), Some((an_arc(p(190.0, 10.0), 10.0, p(190.0, 0.0), p(200.0, 10.0)), true)));
        b.click(199.5, 30.0);
        assert_eq!(b.d.entities.len(), 4);
        // chamfer shows its cut the same way
        b.run(&["", "chamfer 5 3"]);
        b.click(150.0, 59.5);
        assert_eq!(b.c.piece(p(100.5, 30.0), &b.d, &b.v), Some((a_line(105.0, 60.0, 100.0, 57.0), true)));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    // Break, join and explode.

    const BREAK: &str = "break - click the object to break (or type a point on it; Enter ends):";
    const BREAK_MORE: &str = "break - click the object to break (or type a point on it, undo; Enter ends):";
    const BREAK_AT: &str = "break - the point to break it at:";
    const BREAK_SECOND: &str = "break - second point, to take out the piece between (Enter breaks at the first point only):";
    const BREAK_ROUND: &str = "break - second point; the piece counterclockwise from the first to it is taken out:";

    #[test]
    fn break_asks_for_an_object_then_a_point_and_a_second_point_or_enter() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "break"]);
        assert_eq!(b.c.prompt(), BREAK);
        b.run(&["50,3"]);
        assert_eq!(b.c.prompt(), BREAK_AT);
        b.run(&["40,0"]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), (BREAK_SECOND, 1));
        // Enter with no second point breaks at the first
        b.run(&[""]);
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 40.0, 0.0), a_line(40.0, 0.0, 100.0, 0.0)]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 1 (line) broken at 40,0: it now runs from 0,0 to 40,0, and the piece beyond, from 40,0 to 100,0, is object 2."
        );
        // the command goes on with the next object; a second point takes out the piece between
        assert_eq!(b.c.prompt(), BREAK_MORE);
        b.run(&["70,0 60,0 80,0"]);
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 40.0, 0.0), a_line(40.0, 0.0, 60.0, 0.0), a_line(80.0, 0.0, 100.0, 0.0)]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 2 (line) broken between 60,0 and 80,0: it now runs from 40,0 to 60,0, and the piece beyond, from 80,0 to 100,0, is object 3."
        );
        // Enter ends the command, and Enter again starts it afresh
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), BREAK);
        // by its short name, with a second point measured from the first; a second point past
        // the end takes the piece out up to the end
        b.run(&["", "br 20,0 10,0 @5,0", "90,0 95,0 120,0"]);
        assert_eq!(b.d.entities[0], a_line(0.0, 0.0, 10.0, 0.0));
        assert_eq!(b.d.entities[2..], [a_line(80.0, 0.0, 95.0, 0.0), a_line(15.0, 0.0, 40.0, 0.0)]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 3 (line) broken between 95,0 and 100,0, which takes that end of it off: it now runs from 80,0 to 95,0. 120,0 is not on it, so the point of it nearest that is used, 100,0."
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn break_lands_on_the_object_and_takes_snaps_for_its_points() {
        let mut b = Bench::new();
        // a line on a 3-4-5 slope, crossed by a level line at 15,20
        b.run(&["line 0,0 30,40", "line 0,20 40,20", ""]);
        // a typed point off the line stands for the nearest point of the line, and the report says so
        b.run(&["break 3,4 15,20.5", ""]);
        assert_eq!(b.d.entities[0], a_line(0.0, 0.0, 15.24, 20.32));
        assert_eq!(b.d.entities[2], a_line(15.24, 20.32, 30.0, 40.0));
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 1 (line) broken at 15.24,20.32: it now runs from 0,0 to 15.24,20.32, and the piece beyond, from 15.24,20.32 to 30,40, is object 3. 15,20.5 is not on it, so the point of it nearest that is used, 15.24,20.32."
        );
        // undo, and the same line broken where the level line crosses it, by a snap word
        b.run(&["u", "3,4 int 14,19", ""]);
        assert_eq!(b.d.entities, [a_line(0.0, 0.0, 15.0, 20.0), a_line(0.0, 20.0, 40.0, 20.0), a_line(15.0, 20.0, 30.0, 40.0)]);
        // and the level line at its middle, and between a point and the end of the other line
        b.run(&["30,20 mid 30,20", "", "30,20 25,20 end 45,20", ""]);
        assert_eq!(b.d.entities[1], a_line(0.0, 20.0, 20.0, 20.0));
        assert_eq!(b.d.entities[3..], [a_line(20.0, 20.0, 25.0, 20.0)]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // an arc: its two pieces keep its centre and radius; a circle becomes an arc
        let mut b = Bench::new();
        b.run(&["arc c 0,100 50,100 0,150", "circle 200,0 50", "break 40,130 80,160", ""]);
        assert_eq!(b.d.entities[0], an_arc(p(0.0, 100.0), 50.0, p(50.0, 100.0), p(40.0, 130.0)));
        assert_eq!(b.d.entities[2], an_arc(p(0.0, 100.0), 50.0, p(40.0, 130.0), p(0.0, 150.0)));
        b.run(&["250,0 250,0"]);
        assert_eq!(b.c.prompt(), BREAK_ROUND);
        b.run(&["200,50"]);
        assert_eq!(b.d.entities[1], an_arc(p(200.0, 0.0), 50.0, p(200.0, 50.0), p(250.0, 0.0)));
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Object 2 (circle) broken between 250,0 and 200,50: the piece counterclockwise from the first to the second is taken out, and it is now an arc from 200,50 round to 250,0."
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_break_that_cannot_be_made_is_refused_and_the_drawing_is_left_alone() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "circle 200,0 50", "rectangle 300,0 @100,60", "arc c 0,100 50,100 0,150"]);
        let original = b.d.entities.clone();
        b.run(&["break 50,0 100,0", ""]);
        assert_eq!(b.errors(), ["100,0 is an end of object 1 (line), and a break there cuts nothing off. Nothing changed."]);
        assert_eq!(b.c.prompt(), BREAK, "back to asking for an object");
        b.c.log.clear();
        b.run(&["50,0 -10,0 110,0"]);
        assert_eq!(b.errors(), ["Those two points take in the whole of object 1 (line), from end to end; delete takes an object out whole. Nothing changed."]);
        b.c.log.clear();
        // a circle at one point, at its centre, and between two points that are one
        b.run(&["250,0 250,0", ""]);
        assert!(b.errors()[0].starts_with("Object 2 (circle) cannot be broken at one point: it would still be the whole circle."));
        b.run(&["250,0 200,0"]);
        assert_eq!(b.errors()[1], "200,0 is the center of object 2 (circle), as near one point of it as another; give a point on it. Nothing changed.");
        assert_eq!(b.c.prompt(), BREAK_AT, "the point is asked for again");
        b.run(&["250,0 300,0"]);
        assert!(b.errors()[2].starts_with("Both points are at 250,0 on object 2 (circle);"));
        // a polyline is refused when it is pointed at
        b.run(&["350,0"]);
        assert_eq!(b.errors()[3], "Object 3 (polyline) cannot be broken: break cuts lines, arcs and circles. Explode it first, then break the side. Nothing changed.");
        assert_eq!(b.c.prompt(), BREAK);
        // off the end of an arc
        b.run(&["40,130 -40,130", ""]);
        assert_eq!(b.errors()[4], "The point of object 4 (arc) nearest -40,130 is its end at 0,150, and a break there cuts nothing off. Nothing changed.");
        // words that are no points, and nothing to undo
        b.run(&["here"]);
        assert_eq!(b.errors()[5], "\"here\" is not an object. Click one, or type a point on it such as 10,20, or undo.");
        b.run(&["50,0 there"]);
        assert_eq!(b.errors()[6], "\"there\" is not a point. Type 10,20 or @5,0, or click; a snap word such as int or mid may come first.");
        b.run(&["u"]);
        assert_eq!(b.errors()[7], "Nothing to undo: nothing has been broken since the command began.");
        assert_eq!(b.d.entities, original);
        // Escape in the middle leaves everything as it was
        b.run(&["50,0 40,0"]);
        b.c.cancel();
        assert_eq!((b.c.prompt(), &b.d.entities), ("Command:", &original));
    }

    #[test]
    fn undo_in_break_puts_the_object_back_and_takes_the_piece_beyond_away() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "circle 200,0 50", "select all", ""]);
        let original = b.d.entities.clone();
        b.run(&["break 50,0 40,0 60,0", "250,0 250,0 200,50"]);
        assert_eq!(b.d.entities.len(), 3);
        assert_eq!(b.c.selection(), [0, 1, 2], "the piece beyond is selected as the line was");
        b.c.log.clear();
        b.run(&["u"]);
        assert_eq!(b.d.entities[1], original[1]);
        b.run(&["undo"]);
        assert_eq!(b.d.entities, original);
        assert_eq!(b.c.selection(), [0, 1]);
        assert_eq!(infos(&b), ["Object 2 (circle) is as it was.", "Object 1 (line) is as it was, and object 3 is gone again."]);
        assert_eq!(b.c.prompt(), BREAK);
        // undo while a point is being asked for goes back to asking for an object
        b.run(&["50,0 40,0", "", "50,0 45,0"]);
        assert_eq!(b.c.prompt(), BREAK_SECOND);
        b.run(&["u"]);
        assert_eq!((b.c.prompt(), &b.d.entities), (BREAK, &original));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_click_breaks_the_object_under_the_mouse_and_the_piece_is_known_beforehand() {
        let mut b = crossed();
        b.run(&["break"]);
        // while it asks for the object, the one a click would take is marked
        assert_eq!(b.c.marked(Some(p(50.0, 0.5)), &b.d, &b.v), [0]);
        b.click(50.0, 10.0);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), (BREAK, "Nothing there."));
        b.click(50.0, 0.5);
        assert_eq!(b.c.prompt(), BREAK_AT);
        // the object taken stays marked, wherever the mouse is, while its point is asked for
        assert_eq!(b.c.marked(Some(p(30.5, 10.0)), &b.d, &b.v), [0]);
        assert_eq!(b.c.piece(p(50.0, 0.5), &b.d, &b.v), None);
        // a click near where an upright crosses it gives that very point, which is the middle
        // of the upright too
        b.click(30.5, 0.5);
        assert_eq!(echoes(&b).last().unwrap(), &"break - the point to break it at: mid 30,0");
        assert_eq!(b.c.prompt(), BREAK_SECOND);
        // the piece a second click would take out is known: from the first point to the point
        // the click would give, which near the other crossing is that crossing
        assert_eq!(b.c.piece(p(50.0, 3.0), &b.d, &b.v), Some((a_line(30.0, 0.0, 50.0, 0.0), false)));
        assert_eq!(b.c.piece(p(69.5, -0.5), &b.d, &b.v), Some((a_line(30.0, 0.0, 70.0, 0.0), false)));
        assert!(b.c.marked(Some(p(50.0, 0.5)), &b.d, &b.v).is_empty(), "the piece is shown, not the whole object");
        assert_eq!(b.d.entities.len(), 3, "looking changes nothing");
        b.click(69.5, -0.5);
        assert_eq!(b.d.entities[0], a_line(0.0, 0.0, 30.0, 0.0));
        assert_eq!(b.d.entities[3], a_line(70.0, 0.0, 100.0, 0.0));
        assert_eq!(b.c.prompt(), BREAK_MORE);
        // a click on a circle is the point of the circle under the mouse, not its centre, which
        // a click on a circle gives any other command; the centre is still there for the asking
        b.run(&["", "circle 60,60 20", "break"]);
        b.click(40.0, 60.0);
        assert_eq!(b.c.snap_at(p(60.25, 80.0), &b.d, &b.v), None);
        b.click(60.0, 80.0);
        assert_eq!(b.c.piece(p(40.0, 60.0), &b.d, &b.v), Some((an_arc(p(60.0, 60.0), 20.0, p(60.0, 80.0), p(40.0, 60.0)), false)));
        b.click(40.0, 60.0);
        assert_eq!(b.d.entities[4], an_arc(p(60.0, 60.0), 20.0, p(40.0, 60.0), p(60.0, 80.0)));
        b.run(&["", "circle 60,60 30", "break 60,90 cen"]);
        assert_eq!(b.c.snap_at(p(60.0, 80.25), &b.d, &b.v).map(|snap| snap.point), Some(p(60.0, 60.0)));
        b.run(&["", "line 0,0 5,5"]);
        assert_eq!(b.c.snap_at(p(60.0, 90.25), &b.d, &b.v).map(|snap| snap.point), Some(p(60.0, 60.0)));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn break_by_the_same_typed_points_makes_the_same_pieces_at_any_zoom() {
        let run = |zoom: &str| {
            let mut b = Bench::new();
            b.run(&["line 0,0 30,40", "circle 200,0 50", "arc c 0,100 50,100 0,150", zoom]);
            b.run(&["break 3,4 15,20.5", "", "250,0 300,0 215,20", "40,130 30,140 40,130", ""]);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
            b.d.entities
        };
        assert_eq!(run("zoom 0.01"), run("zoom 50"));
        assert_eq!(run("zoom 1").len(), 5);
    }

    const JOIN_SELECT: &str = "join - select objects: click, drag, or type w, c, all, last, r (Enter joins):";
    const EXPLODE_SELECT: &str = "explode - select objects: click, drag, or type w, c, all, last, r (Enter explodes):";

    /// A plate 100 x 60 with its bottom right corner rounded at radius 10, as four lines and
    /// an arc drawn in no particular order, and a circle that is no part of it.
    fn loose_plate() -> Bench {
        let mut b = Bench::new();
        b.run(&["line 100,10 100,60", "", "line 0,0 90,0", "", "circle 50,30 10", "arc c 90,10 90,0 100,10"]);
        b.run(&["line 0,60 100,60", "", "line 0,60 0,0", ""]);
        assert!(b.errors().is_empty());
        b.c.log.clear();
        b
    }

    fn outline(corners: &[(f64, f64, f64)], closed: bool) -> Entity {
        Entity::Polyline { verts: corners.iter().map(|&(x, y, bulge)| v(x, y, bulge)).collect(), closed }
    }

    const QUARTER: f64 = 0.41421356237309503;

    #[test]
    fn join_makes_one_object_of_the_selection() {
        let mut b = loose_plate();
        let circle = b.d.entities[2].clone();
        // with nothing selected it asks what to join, and joins at Enter
        b.run(&["join"]);
        assert_eq!(b.c.prompt(), JOIN_SELECT);
        b.run(&["w -5,-5 105,65", "r 50,20"]);
        assert_eq!(b.d.entities.len(), 6, "nothing is joined before Enter");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        // one closed polyline in the place of the first of them, which runs the way that one
        // did; the circle moves up behind it
        let plate = outline(&[(100.0, 10.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0), (0.0, 0.0, 0.0), (90.0, 0.0, QUARTER)], true);
        assert_eq!(b.d.entities, [plate, circle]);
        assert_eq!(*infos(&b).last().unwrap(), "Objects 1, 2, 4, 5 and 6 joined into one closed polyline of 5 sides: it is object 1 of 2.");
        assert_eq!(b.c.selection(), [0], "what was made is what is selected");
        // Enter on the empty prompt does not join again
        b.run(&[""]);
        assert_ne!(b.c.prompt(), "Command:");
        b.run(&[""]);
        // with a selection it acts at once: two lines in one line become one line
        b.run(&["line 200,0 240,0", "", "line 300,0 240,0", "", "select none w 190,-5 310,5", "", "j"]);
        assert_eq!(b.d.entities[2..], [a_line(200.0, 0.0, 300.0, 0.0)]);
        assert_eq!(*infos(&b).last().unwrap(), "Objects 3 and 4 joined into one line from 200,0 to 300,0: it is object 3 of 3.");
        // and two arcs of one circle one arc
        b.run(&["arc c 0,100 50,100 40,130", "arc c 0,100 40,130 0,150", "select none last 45,110", "", "join"]);
        assert_eq!(b.d.entities[3..], [an_arc(p(0.0, 100.0), 50.0, p(50.0, 100.0), p(0.0, 150.0))]);
        assert_eq!(*infos(&b).last().unwrap(), "Objects 4 and 5 joined into one arc from 50,100 round to 0,150, about 0,100: it is object 4 of 4.");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_join_that_cannot_be_made_is_refused_and_the_drawing_is_left_alone() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "", "line 100.001,0 100,60", "", "line 40,-50 160,-50", "", "circle 50,30 10", "line 0,-50 100,-50", ""]);
        let original = b.d.entities.clone();
        b.run(&["select 50,0 100,30", "", "join"]);
        assert_eq!(
            b.errors(),
            ["Object 1 (line) ends at 100,0 and object 2 (line) at 100.001,0: those ends are 0.001 apart and do not touch. Ends are joined only where they are the same point. Nothing changed."]
        );
        assert_eq!((b.c.prompt(), b.c.selection()), ("Command:", &[0, 1][..]), "what was selected still is");
        b.run(&["select none 20,-50 150,-50", "", "join"]);
        assert_eq!(b.errors()[1], "Object 3 (line) and object 5 (line) overlap: both run from 40,-50 to 100,-50. Pieces that lie over each other are not joined. Nothing changed.");
        b.run(&["select none 50,0 60,30", "", "join"]);
        assert_eq!(b.errors()[2], "Object 4 (circle) has no end to join anything to. Nothing changed.");
        b.run(&["select none 50,0", "", "join"]);
        assert_eq!(b.errors()[3], "Join needs two or more objects that meet end to end, and one is selected. Nothing changed.");
        // nothing chosen, nothing joined
        b.run(&["select none", "", "join", ""]);
        assert_eq!((*infos(&b).last().unwrap(), b.errors().len()), ("Nothing is selected.", 4));
        assert_eq!(b.d.entities, original);
    }

    #[test]
    fn explode_takes_the_polylines_of_the_selection_apart() {
        let mut b = Bench::new();
        b.run(&["line 0,-50 100,-50", "", "rectangle 0,0 @100,60", "fillet 10 50,0 100,30", "", "circle 50,30 10"]);
        b.c.log.clear();
        // with nothing selected it asks what to explode, and explodes at Enter
        b.run(&["explode"]);
        assert_eq!(b.c.prompt(), EXPLODE_SELECT);
        b.run(&["50,0"]);
        assert_eq!(b.d.entities.len(), 3, "nothing is exploded before Enter");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        // the first side in the place of the polyline and the others after everything else, so
        // that the line and the circle keep their places; the arc is about 90,10 to the last bit
        assert_eq!(
            b.d.entities,
            [
                a_line(0.0, -50.0, 100.0, -50.0),
                a_line(0.0, 0.0, 90.0, 0.0),
                Entity::Circle { center: p(50.0, 30.0), radius: 10.0 },
                an_arc(p(90.0, 10.0), 10.0, p(90.0, 0.0), p(100.0, 10.0)),
                a_line(100.0, 10.0, 100.0, 60.0),
                a_line(100.0, 60.0, 0.0, 60.0),
                a_line(0.0, 60.0, 0.0, 0.0),
            ]
        );
        assert_eq!(
            infos(&b),
            ["Object 2 (polyline) selected; 1 in the selection.", "Object 2 (polyline, closed) exploded into 4 lines and 1 arc: side 1 is still object 2, and sides 2 to 5 are objects 4 to 7."]
        );
        assert_eq!(b.c.selection(), [1, 3, 4, 5, 6], "the sides are what is selected");
        // so that join, straight after, makes the polyline again, vertex for vertex
        b.run(&["join"]);
        assert_eq!(b.d.entities.len(), 3);
        assert_eq!(b.d.entities[1], outline(&[(0.0, 0.0, 0.0), (90.0, 0.0, QUARTER), (100.0, 10.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)], true));
        // with a selection it acts at once; what is one piece already stays and is named
        b.run(&["polyline 200,0 240,0 a 240,30", "", "select all", "", "xp"]);
        assert_eq!(b.d.entities.len(), 9);
        assert_eq!(b.d.entities[3], a_line(200.0, 0.0, 240.0, 0.0));
        assert_eq!(b.d.entities[8], an_arc(p(240.0, 15.0), 15.0, p(240.0, 0.0), p(240.0, 30.0)));
        let said = infos(&b);
        assert_eq!(
            said[said.len() - 3..],
            [
                "Object 2 (polyline, closed) exploded into 4 lines and 1 arc: side 1 is still object 2, and sides 2 to 5 are objects 5 to 8.",
                "Object 4 (polyline, open) exploded into 1 line and 1 arc: side 1 is still object 4, and side 2 is object 9.",
                "Objects 1 and 3 are one piece each already and stay as they are.",
            ]
        );
        assert_eq!(b.c.selection(), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // nothing but single pieces: refused, and Enter does not explode again
        let before = b.d.entities.clone();
        b.run(&["select none 50,-50", "", "explode"]);
        assert_eq!(b.errors(), ["Object 1 (line) is one piece already; explode takes polylines and inserted blocks apart. Nothing changed."]);
        b.run(&["select all", "", "explode"]);
        assert_eq!(b.errors()[1], "None of the 9 objects selected is a polyline or an inserted block; explode takes those apart. Nothing changed.");
        b.run(&[""]);
        assert_ne!(b.c.prompt(), "Command:");
        assert_eq!(b.d.entities, before);
    }

    const ARRAY_KIND: &str = "array - r for rows and columns, or p for round a center:";
    const ARRAY_ROWS: &str = "array - number of rows, counting the one the objects are in:";
    const ARRAY_COLS: &str = "array - number of columns, counting the one the objects are in:";
    const ARRAY_UP: &str = "array - distance from each row to the next one up (negative for down):";
    const ARRAY_ACROSS: &str = "array - distance from each column to the next one to the right (negative for left):";
    const ARRAY_CENTER: &str = "array - center point to go round:";
    const ARRAY_COUNT: &str = "array - how many in all, counting the original:";
    const ARRAY_FILL: &str = "array - angle to fill, in degrees counterclockwise (negative for clockwise; Enter for 360):";
    const ARRAY_TURN: &str = "array - turn the copies as they go round? y or n (Enter for y):";
    const ARRAY_CARRIED: &str = "array - point of the objects that is carried round (Enter for the middle of them):";

    fn circles(b: &Bench) -> Vec<(f64, f64, f64)> {
        b.d.entities
            .iter()
            .filter_map(|e| match e {
                Entity::Circle { center, radius } => Some((center.x, center.y, *radius)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn array_asks_for_rows_and_columns_and_how_far_apart_they_are() {
        let mut b = Bench::new();
        b.run(&["circle 10.1,5 2", "select last", "", "array"]);
        assert_eq!(*infos(&b).last().unwrap(), "1 object selected.");
        assert_eq!(b.c.prompt(), ARRAY_KIND);
        b.run(&["r"]);
        assert_eq!(b.c.prompt(), ARRAY_ROWS);
        b.run(&["2"]);
        assert_eq!(b.c.prompt(), ARRAY_COLS);
        b.run(&["4"]);
        assert_eq!(b.c.prompt(), ARRAY_UP);
        b.run(&["12.7"]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), (ARRAY_ACROSS, 1));
        b.run(&["25.4"]);
        assert_eq!(b.c.prompt(), "Command:");
        // the rest of the first row, then the row above; every one an exact number of spacings on
        assert_eq!(
            circles(&b),
            [(10.1, 5.0, 2.0), (35.5, 5.0, 2.0), (60.9, 5.0, 2.0), (86.3, 5.0, 2.0), (10.1, 17.7, 2.0), (35.5, 17.7, 2.0), (60.9, 17.7, 2.0), (86.3, 17.7, 2.0)]
        );
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Arrayed 1 object in 2 rows upwards, 12.7 apart, and 4 columns to the right, 25.4 apart: the 7 copies are objects 2 to 8."
        );
        // the original stays selected, so the next array starts from it again
        assert_eq!(b.c.selection(), [0]);
        // one row asks for one distance only, and so does one column; all on one line, by
        // the short name, leftwards and downwards
        b.run(&["ar r 1 3 -0.1"]);
        assert_eq!(circles(&b)[8..], [(10.0, 5.0, 2.0), (9.9, 5.0, 2.0)]);
        assert_eq!(*infos(&b).last().unwrap(), "Arrayed 1 object in a row of 3 to the left, 0.1 apart: the 2 copies are objects 9 to 10.");
        b.run(&["array rows 2 1 -7.5"]);
        assert_eq!(circles(&b)[10..], [(10.1, -2.5, 2.0)]);
        assert_eq!(*infos(&b).last().unwrap(), "Arrayed 1 object in a column of 2 downwards, 7.5 apart: the copy is object 11.");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // with nothing selected it asks what to copy first; several objects go together
        let mut b = Bench::new();
        b.run(&["line 0,0 10,0", "", "circle 5,5 1", "array"]);
        assert_eq!(b.c.prompt(), "array - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        b.run(&["all", "", "r 2 2 20 30"]);
        assert_eq!(b.d.entities.len(), 8);
        assert_eq!(b.d.entities[2..4], [a_line(30.0, 0.0, 40.0, 0.0), Entity::Circle { center: p(35.0, 5.0), radius: 1.0 }]);
        assert_eq!(b.d.entities[4..6], [a_line(0.0, 20.0, 10.0, 20.0), Entity::Circle { center: p(5.0, 25.0), radius: 1.0 }]);
        assert_eq!(b.d.entities[6..], [a_line(30.0, 20.0, 40.0, 20.0), Entity::Circle { center: p(35.0, 25.0), radius: 1.0 }]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Arrayed 2 objects in 2 rows upwards, 20 apart, and 2 columns to the right, 30 apart: the 6 copies are objects 3 to 8."
        );
        // Enter with nothing chosen gives up, and Enter at a question ends the command
        b.run(&["select none", "", "array", ""]);
        assert_eq!((b.c.prompt(), *infos(&b).last().unwrap()), ("Command:", "Nothing is selected."));
        b.run(&["array last", "", "r 3", ""]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 8));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn array_round_a_center_asks_how_many_and_the_angle_they_fill() {
        let rise = 1875f64.sqrt();
        let mut b = Bench::new();
        b.run(&["circle 50,0 5", "select last", "", "array p"]);
        assert_eq!(b.c.prompt(), ARRAY_CENTER);
        b.run(&["0,0"]);
        assert_eq!(b.c.prompt(), ARRAY_COUNT);
        b.run(&["6"]);
        assert_eq!(b.c.prompt(), ARRAY_FILL);
        b.run(&["360"]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), (ARRAY_TURN, 1));
        b.run(&["y"]);
        assert_eq!(b.c.prompt(), "Command:");
        // six in all: the sixth is one step short of the first, not on top of it
        assert_eq!(
            circles(&b),
            [(50.0, 0.0, 5.0), (25.0, rise, 5.0), (-25.0, rise, 5.0), (-50.0, 0.0, 5.0), (-25.0, -rise, 5.0), (25.0, -rise, 5.0)]
        );
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Arrayed 1 object round 0,0, 6 in all through a full turn counterclockwise, 60° apart, each turned as it goes: the 5 copies are objects 2 to 6."
        );
        assert_eq!(b.c.selection(), [0]);
        // Enter for the angle is 360 and Enter for the last question is yes
        let all_round = b.d.entities.clone();
        let mut b = Bench::new();
        b.run(&["circle 50,0 5", "array last", "", "polar 0,0 6", "", ""]);
        assert_eq!(b.d.entities, all_round);
        // less than a full turn ends on the angle: 4 through 90 are 30 apart; negative is clockwise
        b.run(&["array p 0,0 4 -90 y"]);
        assert_eq!(circles(&b)[6..], [(rise, -25.0, 5.0), (25.0, -rise, 5.0), (0.0, -50.0, 5.0)]);
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Arrayed 1 object round 0,0, 4 in all through 90° clockwise, 30° apart, each turned as it goes: the 3 copies are objects 7 to 9."
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());

        // turned, a rectangle points along the radius; not turned, it stays as it stands and
        // the point given is carried round
        let mut b = Bench::new();
        b.run(&["rectangle 40,-2 @10,4", "select last", "", "array p 0,0 4 360 y"]);
        assert_eq!(b.d.entities[1], Entity::straight(vec![p(2.0, 40.0), p(2.0, 50.0), p(-2.0, 50.0), p(-2.0, 40.0)], true));
        b.run(&["array p 0,0 4 360 n"]);
        assert_eq!((b.c.prompt(), b.d.entities.len()), (ARRAY_CARRIED, 4));
        // its corner at 40,-2 goes to 2,40, then to -40,2 and to -2,-40
        b.run(&["40,-2"]);
        assert_eq!(b.d.entities[4], rect(2.0, 40.0, 12.0, 44.0));
        assert_eq!(b.d.entities[5], rect(-40.0, 2.0, -30.0, 6.0));
        assert_eq!(b.d.entities[6], rect(-2.0, -40.0, 8.0, -36.0));
        assert_eq!(
            *infos(&b).last().unwrap(),
            "Arrayed 1 object round 0,0, 4 in all through a full turn counterclockwise, 90° apart, not turned, carried by 40,-2: the 3 copies are objects 5 to 7."
        );
        // Enter carries it by the middle of what is selected, and says where that is
        b.run(&["array p 0,0 2 180 n", ""]);
        assert_eq!(b.d.entities[7], rect(-50.0, -2.0, -40.0, 2.0));
        let said = infos(&b);
        assert_eq!(
            said[said.len() - 2..],
            [
                "  the middle, 45,0",
                "Arrayed 1 object round 0,0, 2 in all through 180° counterclockwise, 180° apart, not turned, carried by 45,0: the copy is object 8."
            ]
        );
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn the_center_of_an_array_takes_snaps_and_clicks() {
        // the centre of the big circle by name from a typed point, and by a click on it
        let rise = 1875f64.sqrt();
        for clicked in [false, true] {
            let mut b = Bench::new();
            b.run(&["circle 100.1,50.2 70", "circle 150.1,50.2 4", "select last", "", "array p"]);
            assert!(b.c.snap_at(p(100.5, 50.0), &b.d, &b.v).is_some());
            if clicked {
                b.click(100.5, 50.0);
                assert_eq!(*echoes(&b).last().unwrap(), format!("{ARRAY_CENTER} cen 100.1,50.2"));
            } else {
                b.run(&["cen 31,50"]);
                assert_eq!(*infos(&b).last().unwrap(), "  cen at 100.1,50.2");
            }
            assert_eq!(b.c.prompt(), ARRAY_COUNT);
            // the numbers are typed: a click answers none of them
            b.click(0.0, 0.0);
            assert_eq!(b.c.prompt(), ARRAY_COUNT);
            b.run(&["3", "", ""]);
            // 50.2 and 25 times the root of 3 make 93.5012701892219323..., and 50.2 less it
            // 6.8987298107780676...: the stored numbers nearest those, which adding and taking
            // away the numbers as they are stored does not reach
            assert_eq!(circles(&b)[2..], [(75.1, 93.50127018922193, 4.0), (75.1, 6.898729810778067, 4.0)]);
            assert_ne!(50.2 + rise, 93.50127018922193);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
            // the point carried round takes a snap too; the centre of the hole takes it where
            // a turn would
            b.run(&["array p 100.1,50.2 3 360 n cen 150,54"]);
            assert_eq!(circles(&b)[4..], circles(&b)[2..4]);
            assert!(b.errors().is_empty(), "{:?}", b.errors());
        }
    }

    #[test]
    fn an_array_that_cannot_be_made_is_refused_and_the_drawing_is_left_alone() {
        let mut b = Bench::new();
        b.run(&["circle 50,0 5", "circle 0,0 20", "select 55,0", ""]);
        let before = b.d.entities.clone();
        // a count under 2 round a centre, at whatever the angle; the question is asked again
        for count in ["1", "0", "-3"] {
            b.run(&["array p 0,0", count]);
            assert_eq!(
                *b.errors().last().unwrap(),
                format!("An array round a center needs 2 or more in all, counting the original; {count} would add nothing.")
            );
            assert_eq!(b.c.prompt(), ARRAY_COUNT);
            b.c.cancel();
        }
        b.run(&["array p 0,0 2.5"]);
        assert_eq!(*b.errors().last().unwrap(), "\"2.5\" is not a whole number, and objects are counted. Type one such as 4.");
        b.run(&["six"]);
        assert_eq!(*b.errors().last().unwrap(), "\"six\" is not a number of objects. Type a whole number such as 4.");
        // the angle: not zero, not more than all the way round
        b.run(&["6 0"]);
        assert_eq!(*b.errors().last().unwrap(), "The angle to fill cannot be zero; the copies would lie on top of the originals.");
        b.run(&["360.5"]);
        assert_eq!(*b.errors().last().unwrap(), "The angle to fill cannot be more than 360 degrees, which is all the way round.");
        b.run(&["-400"]);
        assert_eq!(b.errors().len(), 8);
        b.run(&["wide"]);
        assert_eq!(*b.errors().last().unwrap(), "\"wide\" is not an angle. Type a number of degrees such as 90, or press Enter for 360.");
        assert_eq!(b.c.prompt(), ARRAY_FILL);
        b.run(&["360 maybe"]);
        assert_eq!(
            *b.errors().last().unwrap(),
            "\"maybe\" is not an answer. Type y to turn the copies as they go round, or n to leave them as they stand."
        );
        // carried by the centre itself nothing would move; another point is asked for
        b.run(&["n 0,0"]);
        assert_eq!(
            *b.errors().last().unwrap(),
            "That point is the center itself, so carried round it no copy would move. Give another point of the objects. Nothing changed."
        );
        assert_eq!(b.c.prompt(), ARRAY_CARRIED);
        b.c.cancel();
        // rows and columns: whole numbers of 1 or more, not one of each, distances not zero
        b.run(&["array r 0"]);
        assert_eq!(*b.errors().last().unwrap(), "The number of rows has to be 1 or more; the objects are in the first.");
        b.run(&["1.5"]);
        assert_eq!(*b.errors().last().unwrap(), "\"1.5\" is not a whole number, and rows are counted. Type one such as 4.");
        b.run(&["1 1"]);
        assert_eq!(
            *b.errors().last().unwrap(),
            "One row of one column is the objects as they are and would add nothing; give 2 columns or more."
        );
        assert_eq!(b.c.prompt(), ARRAY_COLS);
        b.run(&["-2"]);
        assert_eq!(*b.errors().last().unwrap(), "The number of columns has to be 1 or more; the objects are in the first.");
        b.run(&["3 0"]);
        assert_eq!(*b.errors().last().unwrap(), "The distance cannot be zero; the copies would lie on top of the originals.");
        b.run(&["far"]);
        assert_eq!(*b.errors().last().unwrap(), "\"far\" is not a distance. Type a number such as 25.");
        assert_eq!(b.c.prompt(), ARRAY_ACROSS);
        b.c.cancel();
        b.run(&["array sideways"]);
        assert_eq!(
            *b.errors().last().unwrap(),
            "\"sideways\" is not a kind of array. Type r for rows and columns, or p for round a center."
        );
        b.c.cancel();
        // more than one array may add
        b.run(&["array r 101 100"]);
        assert_eq!(
            *b.errors().last().unwrap(),
            "10100 places of 1 object would add 10099 objects; the most one array may add is 10000."
        );
        assert_eq!(b.c.prompt(), ARRAY_COLS);
        b.run(&["99 1 1"]);
        assert_eq!(b.d.entities.len(), 2 + 101 * 99 - 1);
        b.d.entities.truncate(2);
        b.run(&["array p 0,0 20000"]);
        assert_eq!(
            *b.errors().last().unwrap(),
            "20000 places of 1 object would add 19999 objects; the most one array may add is 10000."
        );
        b.c.cancel();
        assert_eq!(b.d.entities, before);
        // a circle about the very centre it would be turned round: every copy would be on it
        let errors = b.errors().len();
        b.run(&["select all", "", "array p cen 20,0 6 360 y"]);
        assert_eq!(
            b.errors()[errors..],
            ["Object 2 (circle) turned about 0,0 comes to lie exactly where it is, so a copy of it would be on top of it. \
              Take it out of the selection first. Nothing changed."]
        );
        assert_eq!((b.c.prompt(), &b.d.entities), ("Command:", &before));
        // a word that is another command takes over
        b.run(&["array line"]);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert_eq!(b.d.entities, before);
    }

    #[test]
    fn array_by_the_same_typed_numbers_makes_the_same_copies_at_any_zoom() {
        let mut seen: Vec<Vec<Entity>> = Vec::new();
        for zoom in ["zoom 0.05", "zoom 1", "zoom 40"] {
            let mut b = plate();
            b.run(&[zoom, "", "select 24,14", "", "array p cen 1,1 6", "", "", "select none last", "", "array r 2 3 7.5 -0.1"]);
            assert!(b.errors().is_empty(), "{zoom}: {:?}", b.errors());
            assert_eq!(b.d.entities.len(), 5 + 5 + 5);
            seen.push(b.d.entities);
        }
        assert!(seen[1..].iter().all(|made| *made == seen[0]));
    }
}
