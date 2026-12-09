//! The program without its window: the drawing, the view, the command line
//! and what each key press and mouse movement does to them. The window turns
//! real input into `Event`s, a script makes the same `Event`s from a file.

use crate::canvas::Rect;
use crate::commands::{Commands, Effect};
use crate::drawing::{Drawing, Entity};
use crate::font;
use crate::geom::Point;
use crate::history::{Row, last_rows};
use crate::select;
#[cfg(test)]
use crate::snap::Snap;
use crate::track::Aim;
#[cfg(test)]
use crate::track::By;
use crate::view::View;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// Input, with mouse positions in window pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Text(String),
    Enter,
    Backspace,
    Escape,
    /// The Delete key.
    Delete,
    /// Scroll the command history back by a page, or forward again.
    PageUp,
    PageDown,
    MouseMove { x: i32, y: i32 },
    /// `shift` says whether a Shift key was held as the button went down.
    MouseDown { button: Button, x: i32, y: i32, shift: bool },
    MouseUp { button: Button },
    /// Wheel movement in notches, positive away from the user (zoom in).
    Wheel { notches: f64 },
    MouseLeave,
    Resize { w: usize, h: usize },
}

/// Zoom change for one notch of the wheel.
pub const WHEEL_STEP: f64 = 1.25;
/// Rows of command history shown above the prompt.
pub const LOG_LINES: i32 = 6;
/// Rows the history moves for one notch of the wheel.
pub const WHEEL_ROWS: f64 = 2.0;
/// How far the mouse has to move with the left button down before that is
/// a drag and not a click, in pixels, times the text scale.
pub const DRAG_PX: i32 = 2;

/// The left button held down where the mouse picks objects: a click on
/// one, or a selection box being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    /// Where the button went down, and where the mouse has got to since.
    from: (i32, i32),
    to: (i32, i32),
    /// Shift was held: what is picked leaves the selection.
    shift: bool,
    /// The mouse has moved far enough for this to be a box.
    dragging: bool,
}

/// A selection box as it stands, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionBox {
    /// Where it was begun, and the corner at the mouse.
    pub from: Point,
    pub to: Point,
    /// It takes what it touches; otherwise only what is wholly inside.
    pub crossing: bool,
    /// What it takes leaves the selection.
    pub remove: bool,
}

/// Where the parts of the window are, for a window size and text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub drawing: Rect,
    pub panel: Rect,
    pub status: Rect,
    /// Screen pixels per font pixel.
    pub scale: i32,
    pub line_h: i32,
    pub pad: i32,
}

/// The command history as the panel is to show it.
pub struct History {
    /// The rows to show, oldest first, at most `LOG_LINES` of them.
    pub rows: Vec<Row>,
    /// There are older rows above these.
    pub above: bool,
    /// There are newer rows below these: the history is scrolled back.
    pub below: bool,
}

impl Layout {
    pub fn new(w: usize, h: usize, scale: i32) -> Layout {
        let (w, h) = (w as i32, h as i32);
        let line_h = 11 * scale;
        let pad = 3 * scale;
        let status_h = line_h + pad;
        let panel_h = (LOG_LINES + 1) * line_h + pad;
        let drawing_h = (h - status_h - panel_h).max(0);
        Layout {
            drawing: Rect::new(0, 0, w, drawing_h),
            panel: Rect::new(0, drawing_h, w, panel_h),
            status: Rect::new(0, drawing_h + panel_h, w, status_h),
            scale,
            line_h,
            pad,
        }
    }
}

pub struct App {
    pub drawing: Drawing,
    pub view: View,
    pub commands: Commands,
    /// Text typed at the prompt and not yet entered.
    pub input: String,
    /// Mouse position in window pixels, when it is over the window.
    pub mouse: Option<(i32, i32)>,
    /// Where the mouse was at the last step of a middle-button drag.
    drag: Option<(i32, i32)>,
    /// The left button, held down to pick an object or drag a selection box.
    press: Option<Press>,
    /// Rows the history is scrolled back by, and how long the history was
    /// when it was scrolled: anything printed since brings the end back
    /// into view.
    scroll: usize,
    scroll_at: usize,
    pub layout: Layout,
}

impl App {
    pub fn new(w: usize, h: usize, ui_scale: i32) -> App {
        let layout = Layout::new(w, h, ui_scale);
        let mut commands = Commands::new();
        commands.pick_px = 4.0 * ui_scale as f64;
        commands.snap_px = 5.0 * ui_scale as f64;
        App {
            drawing: Drawing::default(),
            view: View::initial(layout.drawing.w() as f64, layout.drawing.h() as f64),
            commands,
            input: String::new(),
            mouse: None,
            drag: None,
            press: None,
            scroll: 0,
            scroll_at: 0,
            layout,
        }
    }

    /// How many characters fit on a row of the history. One character's
    /// width at the right is kept for the marks that show there is more.
    pub fn history_cols(&self) -> usize {
        let advance = font::ADVANCE as i32 * self.layout.scale;
        ((self.layout.panel.w() - 2 * self.layout.pad - advance) / advance).max(1) as usize
    }

    fn scrolled_back(&self) -> usize {
        if self.commands.log.len() == self.scroll_at { self.scroll } else { 0 }
    }

    /// The part of the command history in view.
    pub fn history(&self) -> History {
        let shown = LOG_LINES as usize;
        let back = self.scrolled_back();
        let mut rows = last_rows(&self.commands.log, self.history_cols(), shown + back + 1);
        // After the window is made wider there may be fewer rows than before.
        let back = back.min(rows.len().saturating_sub(shown));
        rows.truncate(rows.len() - back);
        let above = rows.len() > shown;
        rows.drain(..rows.len().saturating_sub(shown));
        History { rows, above, below: back > 0 }
    }

    /// Scrolls the history `rows` rows back (older), or forward if negative,
    /// stopping at either end.
    fn scroll_history(&mut self, rows: i64) {
        let shown = LOG_LINES as usize;
        let wanted = (self.scrolled_back() as i64 + rows).max(0) as usize;
        let have = last_rows(&self.commands.log, self.history_cols(), shown + wanted).len();
        self.scroll = wanted.min(have.saturating_sub(shown));
        self.scroll_at = self.commands.log.len();
    }

    /// The mouse position in the view's continuous pixels (the middle of the
    /// pixel it is on), when it is over the drawing area.
    pub fn mouse_in_drawing(&self) -> Option<(f64, f64)> {
        let (x, y) = self.mouse?;
        let area = self.layout.drawing;
        area.contains(x, y).then(|| ((x - area.x0) as f64 + 0.5, (y - area.y0) as f64 + 0.5))
    }

    /// The world point under the mouse.
    pub fn mouse_world(&self) -> Option<Point> {
        self.mouse_in_drawing().map(|(x, y)| self.view.to_world(x, y))
    }

    /// The world point under the middle of window pixel `x`, `y`.
    fn world_at(&self, (x, y): (i32, i32)) -> Point {
        let area = self.layout.drawing;
        self.view.to_world((x - area.x0) as f64 + 0.5, (y - area.y0) as f64 + 0.5)
    }

    /// The selection box on screen, if there is one: the one being dragged
    /// with the left button, a window if the mouse has gone to the right of
    /// where it started and a crossing box if to the left; or the one whose
    /// first corner was given after `w` or `c` in `select`, out to the mouse.
    pub fn selection_box(&self) -> Option<SelectionBox> {
        if let Some(press) = self.press.filter(|press| press.dragging) {
            return Some(SelectionBox {
                from: self.world_at(press.from),
                to: self.world_at(press.to),
                crossing: press.to.0 < press.from.0,
                remove: press.shift || self.commands.removing(),
            });
        }
        let (from, crossing) = self.commands.box_from()?;
        Some(SelectionBox { from, to: self.mouse_world()?, crossing, remove: self.commands.removing() })
    }

    /// The objects to show marked, by their places in the drawing: those
    /// the selection box on screen would take, or else the one a click
    /// would pick or `list` has described.
    pub fn marked(&self) -> Vec<usize> {
        match self.selection_box() {
            Some(area) => select::in_box(&self.drawing, area.from, area.to, area.crossing),
            None => self.commands.marked(self.mouse_world(), &self.drawing, &self.view),
        }
    }

    /// While trim or extend asks: the piece a click at the mouse would cut
    /// off, or with `true` the piece it would add.
    pub fn piece(&self) -> Option<(Entity, bool)> {
        self.commands.piece(self.mouse_world()?, &self.drawing, &self.view)
    }

    /// The point a click at the mouse would give the running command, and
    /// how it comes about: an object snap, ortho, a polar guide, the snap
    /// grid, or simply the point under the mouse. The rubber band and the
    /// readout follow this point.
    pub fn aim(&self) -> Option<Aim> {
        Some(self.commands.aim_at(self.mouse_world()?, &self.drawing, &self.view))
    }

    /// The object snap a click at the mouse would use, if one is in reach.
    #[cfg(test)]
    pub fn snap(&self) -> Option<Snap> {
        match self.aim()? {
            Aim { point, by: By::Object(mode) } => Some(Snap { mode, point }),
            _ => None,
        }
    }

    pub fn handle(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Text(text) => self.input.extend(text.chars().filter(|c| !c.is_control())),
            Event::Enter => return self.enter(),
            Event::Backspace => {
                self.input.pop();
            }
            Event::Escape => {
                // Escape undoes the nearest thing to hand: a box being
                // dragged; else what is typed, with the running command;
                // else, at the empty prompt, the selection.
                let typed = !std::mem::take(&mut self.input).is_empty();
                let dragging = self.press.take().is_some_and(|press| press.dragging);
                if !dragging && !(typed && self.commands.idle()) {
                    self.commands.cancel();
                }
            }
            Event::Delete => {
                if self.input.is_empty() {
                    self.commands.delete_key(&mut self.drawing);
                }
            }
            Event::PageUp => self.scroll_history(LOG_LINES as i64 - 1),
            Event::PageDown => self.scroll_history(1 - LOG_LINES as i64),
            Event::MouseMove { x, y } => {
                if let Some((px, py)) = self.drag {
                    self.view.pan_px((x - px) as f64, (y - py) as f64);
                    self.drag = Some((x, y));
                }
                if let Some(press) = &mut self.press {
                    press.to = (x, y);
                    let far = DRAG_PX * self.layout.scale;
                    press.dragging |= (x - press.from.0).abs() >= far || (y - press.from.1).abs() >= far;
                }
                self.mouse = Some((x, y));
            }
            Event::MouseDown { button, x, y, shift } => {
                self.mouse = Some((x, y));
                let on_drawing = self.layout.drawing.contains(x, y);
                match button {
                    // Where the mouse picks objects, what the button means
                    // is known when it comes up: a click or a drag.
                    Button::Left if on_drawing && self.commands.picks() => {
                        self.press = Some(Press { from: (x, y), to: (x, y), shift, dragging: false });
                    }
                    Button::Left => {
                        if let Some(p) = self.mouse_world() {
                            self.commands.click(p, &mut self.drawing, &mut self.view);
                        }
                    }
                    Button::Middle if on_drawing => self.drag = Some((x, y)),
                    Button::Right if on_drawing => return self.enter(),
                    _ => {}
                }
            }
            Event::MouseUp { button } => {
                if button == Button::Middle {
                    self.drag = None;
                }
                if button == Button::Left {
                    let area = self.selection_box();
                    // A command typed while the button was down has the say now.
                    if let Some(press) = self.press.take().filter(|_| self.commands.picks()) {
                        match area {
                            Some(area) => {
                                self.commands.pick_box(area.from, area.to, area.crossing, press.shift, &self.drawing);
                            }
                            None => {
                                let at = self.world_at(press.from);
                                self.commands.pick_at(at, press.shift, &self.drawing, &self.view);
                            }
                        }
                    }
                }
            }
            Event::Wheel { notches } => {
                // Over the command panel the wheel scrolls the history.
                if self.mouse.is_some_and(|(x, y)| self.layout.panel.contains(x, y)) {
                    self.scroll_history((notches * WHEEL_ROWS).round() as i64);
                    return Vec::new();
                }
                let (x, y) = self.mouse_in_drawing().unwrap_or((self.view.w / 2.0, self.view.h / 2.0));
                self.view.zoom_at(x, y, WHEEL_STEP.powf(notches));
            }
            Event::MouseLeave => self.mouse = None,
            Event::Resize { w, h } => {
                self.layout = Layout::new(w, h, self.layout.scale);
                self.view.resize(self.layout.drawing.w() as f64, self.layout.drawing.h() as f64);
            }
        }
        Vec::new()
    }

    fn enter(&mut self) -> Vec<Effect> {
        // A typed length goes the way the mouse points.
        self.commands.pointer = self.mouse_world();
        let line = std::mem::take(&mut self.input);
        self.commands.submit(&line, &mut self.drawing, &mut self.view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Entity;

    fn app() -> App {
        App::new(800, 600, 2)
    }

    fn typed(app: &mut App, line: &str) -> Vec<Effect> {
        app.handle(Event::Text(line.to_string()));
        app.handle(Event::Enter)
    }

    fn click(app: &mut App, button: Button, x: i32, y: i32) -> Vec<Effect> {
        app.handle(Event::MouseMove { x, y });
        let effects = app.handle(Event::MouseDown { button, x, y, shift: false });
        app.handle(Event::MouseUp { button });
        effects
    }

    #[test]
    fn layout_stacks_drawing_panel_and_status() {
        let l = Layout::new(800, 600, 2);
        assert_eq!(l.drawing, Rect::new(0, 0, 800, 600 - 160 - 28));
        assert_eq!(l.panel, Rect::new(0, 412, 800, 160));
        assert_eq!(l.status, Rect::new(0, 572, 800, 28));
        // a window too small for the drawing area still has a sane layout
        assert_eq!(Layout::new(100, 50, 2).drawing.h(), 0);
    }

    #[test]
    fn typing_goes_to_the_command_line() {
        let mut a = app();
        a.handle(Event::Text("lin".into()));
        a.handle(Event::Text("x".into()));
        a.handle(Event::Backspace);
        a.handle(Event::Text("e\r\n".into()));
        assert_eq!(a.input, "line");
        a.handle(Event::Enter);
        assert_eq!(a.input, "");
        assert_eq!(a.commands.prompt(), "line - first point:");
        typed(&mut a, "0,0");
        typed(&mut a, "@50<30");
        assert_eq!(a.drawing.entities.len(), 1);
        a.handle(Event::Text("@1,".into()));
        a.handle(Event::Escape);
        assert_eq!(a.input, "");
        assert_eq!(a.commands.prompt(), "Command:");
        a.handle(Event::Backspace); // nothing to delete
    }

    #[test]
    fn clicks_in_the_drawing_area_give_the_world_point_under_the_mouse() {
        let mut a = app();
        typed(&mut a, "line");
        let p = a.view.to_world(200.5, 100.5);
        let q = a.view.to_world(300.5, 100.5);
        click(&mut a, Button::Left, 200, 100);
        click(&mut a, Button::Left, 300, 100);
        assert_eq!(a.drawing.entities, [Entity::Line { a: p, b: q }]);
        assert!((q.x - p.x - 25.0).abs() < 1e-9, "100 px at 4 px per unit");
        // clicks on the command panel and status bar are not points
        click(&mut a, Button::Left, 300, 450);
        click(&mut a, Button::Left, 300, 590);
        assert_eq!(a.drawing.entities.len(), 1);
        // right-click ends the command, and a second one starts it again
        click(&mut a, Button::Right, 10, 10);
        assert_eq!(a.commands.prompt(), "Command:");
        click(&mut a, Button::Right, 10, 10);
        assert_eq!(a.commands.prompt(), "line - first point:");
    }

    #[test]
    fn wheel_zooms_around_the_mouse() {
        let mut a = app();
        a.handle(Event::MouseMove { x: 650, y: 120 });
        let under = a.mouse_world().unwrap();
        let scale = a.view.scale;
        a.handle(Event::Wheel { notches: 3.0 });
        assert!((a.view.scale - scale * WHEEL_STEP.powi(3)).abs() < 1e-9);
        let now = a.mouse_world().unwrap();
        assert!(under.dist(now) < 1e-9);
        a.handle(Event::Wheel { notches: -3.0 });
        assert!((a.view.scale - scale).abs() < 1e-9);
        assert!(under.dist(a.mouse_world().unwrap()) < 1e-9);

        // with the mouse off the drawing, the middle of the view stays put
        a.handle(Event::MouseLeave);
        assert_eq!(a.mouse_world(), None);
        let middle = a.view.center;
        a.handle(Event::Wheel { notches: 1.0 });
        assert!(middle.dist(a.view.center) < 1e-9);
    }

    #[test]
    fn middle_button_drag_pans() {
        let mut a = app();
        a.handle(Event::MouseMove { x: 100, y: 100 });
        let grabbed = a.mouse_world().unwrap();
        a.handle(Event::MouseDown { button: Button::Middle, x: 100, y: 100, shift: false });
        a.handle(Event::MouseMove { x: 130, y: 90 });
        a.handle(Event::MouseMove { x: 180, y: 140 });
        assert!(grabbed.dist(a.mouse_world().unwrap()) < 1e-9, "the grabbed point follows the mouse");
        a.handle(Event::MouseUp { button: Button::Middle });
        let view = a.view;
        a.handle(Event::MouseMove { x: 300, y: 300 });
        assert_eq!(a.view, view, "moving without the button does not pan");
        // a left-button drag does not pan either
        a.handle(Event::MouseDown { button: Button::Left, x: 300, y: 300, shift: false });
        a.handle(Event::MouseMove { x: 350, y: 350 });
        assert_eq!(a.view, view);
    }

    #[test]
    fn resizing_keeps_the_middle_of_the_view() {
        let mut a = app();
        let middle = a.view.center;
        a.handle(Event::Resize { w: 1000, h: 700 });
        assert_eq!(a.layout.drawing, Rect::new(0, 0, 1000, 700 - 188));
        assert_eq!((a.view.w, a.view.h), (1000.0, 512.0));
        assert_eq!(a.view.center, middle);
    }

    #[test]
    fn effects_reach_the_caller() {
        let mut a = app();
        assert_eq!(typed(&mut a, "shot x.png"), [Effect::Snapshot("x.png".into())]);
        assert_eq!(typed(&mut a, "quit"), [Effect::Quit]);
    }

    fn texts(a: &App) -> Vec<String> {
        a.history().rows.into_iter().map(|r| r.text).collect()
    }

    /// An app whose history is the lines "1" to "20".
    fn with_twenty_lines() -> App {
        let mut a = app();
        for i in 1..=20 {
            a.commands.info(i.to_string());
        }
        a
    }

    #[test]
    fn the_panel_shows_the_end_of_the_history() {
        let mut a = app();
        let h = a.history();
        assert!(h.rows.is_empty() && !h.above && !h.below);
        a.commands.info("one");
        a.commands.info("two");
        let h = a.history();
        assert_eq!(texts(&a), ["one", "two"]);
        assert!(!h.above && !h.below);
        let a = with_twenty_lines();
        let h = a.history();
        assert_eq!(texts(&a), ["15", "16", "17", "18", "19", "20"]);
        assert!(h.above && !h.below);
    }

    #[test]
    fn long_history_lines_wrap_to_the_width_of_the_window() {
        let mut a = app();
        // 800 wide at text scale 2: 12 pixels a character, less the padding and the marks
        assert_eq!(a.history_cols(), 64);
        let long = "A radius of 5 cannot reach between points 30 apart; it needs at least 15.";
        a.commands.error(long);
        assert_eq!(texts(&a), ["A radius of 5 cannot reach between points 30 apart; it needs at", "    least 15."]);
        // a wider window needs no wrap, a narrower one more rows
        a.handle(Event::Resize { w: 1000, h: 600 });
        assert_eq!(texts(&a), [long]);
        a.handle(Event::Resize { w: 330, h: 600 });
        assert_eq!(a.history_cols(), 25);
        assert_eq!(texts(&a), ["A radius of 5 cannot", "    reach between points", "    30 apart; it needs at", "    least 15."]);
        // a window too narrow for anything still wraps to something
        a.handle(Event::Resize { w: 10, h: 600 });
        assert_eq!(a.history_cols(), 1);
        assert_eq!(a.history().rows.len(), 6);
    }

    #[test]
    fn page_keys_scroll_the_history_and_stop_at_its_ends() {
        let mut a = with_twenty_lines();
        a.handle(Event::PageUp);
        assert_eq!(texts(&a), ["10", "11", "12", "13", "14", "15"], "one row stays in view from page to page");
        let h = a.history();
        assert!(h.above && h.below);
        a.handle(Event::PageUp);
        a.handle(Event::PageUp);
        assert_eq!(texts(&a), ["1", "2", "3", "4", "5", "6"], "stops at the first line");
        let h = a.history();
        assert!(!h.above && h.below);
        a.handle(Event::PageUp);
        assert_eq!(texts(&a), ["1", "2", "3", "4", "5", "6"]);
        a.handle(Event::PageDown);
        assert_eq!(texts(&a), ["6", "7", "8", "9", "10", "11"]);
        for _ in 0..5 {
            a.handle(Event::PageDown);
        }
        assert_eq!(texts(&a), ["15", "16", "17", "18", "19", "20"], "stops at the last line");
        assert!(!a.history().below);
        // with less than a panel of history there is nowhere to scroll to
        let mut short = app();
        short.commands.info("only");
        short.handle(Event::PageUp);
        assert_eq!(texts(&short), ["only"]);
        assert!(!short.history().below);
    }

    #[test]
    fn the_wheel_over_the_panel_scrolls_the_history_instead_of_zooming() {
        let mut a = with_twenty_lines();
        let view = a.view;
        a.handle(Event::MouseMove { x: 300, y: 450 });
        a.handle(Event::Wheel { notches: 1.0 });
        assert_eq!(texts(&a), ["13", "14", "15", "16", "17", "18"]);
        a.handle(Event::Wheel { notches: 2.0 });
        assert_eq!(texts(&a), ["9", "10", "11", "12", "13", "14"]);
        a.handle(Event::Wheel { notches: -1.0 });
        assert_eq!(texts(&a), ["11", "12", "13", "14", "15", "16"]);
        a.handle(Event::Wheel { notches: -30.0 });
        assert_eq!(texts(&a), ["15", "16", "17", "18", "19", "20"]);
        assert_eq!(a.view, view, "the drawing did not zoom");
        // over the drawing the wheel still zooms and leaves the history alone
        a.handle(Event::PageUp);
        a.handle(Event::MouseMove { x: 300, y: 200 });
        a.handle(Event::Wheel { notches: 1.0 });
        assert_ne!(a.view, view);
        assert_eq!(texts(&a), ["10", "11", "12", "13", "14", "15"]);
    }

    #[test]
    fn anything_newly_printed_brings_the_end_back_into_view() {
        let mut a = with_twenty_lines();
        a.handle(Event::PageUp);
        // typing does not move it
        a.handle(Event::Text("li".into()));
        assert_eq!(texts(&a)[0], "10");
        a.handle(Event::Text("ne".into()));
        a.handle(Event::Enter);
        assert_eq!(texts(&a), ["16", "17", "18", "19", "20", "Command: line"]);
        assert!(!a.history().below);
        // and scrolling starts again from the end
        a.handle(Event::PageUp);
        assert_eq!(texts(&a)[5], "16");
        // a line printed from outside, as the snapshot's "Saved" is
        a.commands.info("Saved x.png");
        assert_eq!(texts(&a)[5], "Saved x.png");
    }

    #[test]
    fn a_wrapped_listing_can_be_read_from_its_first_row() {
        let mut a = app();
        typed(&mut a, "pl 90,17 @60,0 a @0,16 l @-60,0 a close");
        typed(&mut a, "list last");
        // the two arc lines are longer than this window is wide, so the six lines take eight rows
        assert_eq!(
            texts(&a),
            [
                "  2  150,17   arc to 3   center 150,25   radius 8",
                "      270\u{b0} to 90\u{b0} ccw   length 25.132741229   bulge 1",
                "  3  150,33   line to 4   length 60   angle 180\u{b0}",
                "  4  90,33    arc to 1   center 90,25   radius 8",
                "      90\u{b0} to 270\u{b0} ccw   length 25.132741229   bulge 1",
                "  total length 170.265482457   area 1161.06192983",
            ]
        );
        a.handle(Event::MouseMove { x: 300, y: 450 });
        a.handle(Event::Wheel { notches: 1.0 });
        assert_eq!(texts(&a)[0], "object 1 of 1: polyline, closed, 4 vertices");
        assert_eq!(texts(&a)[1], "  1  90,17    line to 2   length 60   angle 0\u{b0}");
        assert_eq!(texts(&a)[2], "  2  150,17   arc to 3   center 150,25   radius 8");
    }

    #[test]
    fn the_pick_distance_grows_with_the_text_size() {
        assert_eq!(App::new(800, 600, 1).commands.pick_px, 4.0);
        assert_eq!(App::new(800, 600, 2).commands.pick_px, 8.0);
        assert_eq!(App::new(800, 600, 4).commands.pick_px, 16.0);
    }

    #[test]
    fn clicking_an_object_in_list_prints_it_and_empty_space_says_so() {
        let mut a = app();
        typed(&mut a, "circle 0,0 25");
        typed(&mut a, "list");
        // the top of the circle is 100 pixels above the middle of the drawing area; 5 pixels off still picks
        let (cx, cy) = a.view.to_screen(Point::new(0.0, 25.0));
        click(&mut a, Button::Left, cx as i32 + 3, cy as i32 - 5);
        assert!(a.commands.log.last().unwrap().text.starts_with("object 1 of 1: circle   center 0,0   radius 25   "));
        // 12 pixels off is empty space
        click(&mut a, Button::Left, cx as i32, cy as i32 - 12);
        assert_eq!(a.commands.log.last().unwrap().text, "Nothing there.");
        // so is the middle of the circle
        let (mx, my) = a.view.to_screen(Point::ORIGIN);
        click(&mut a, Button::Left, mx as i32, my as i32);
        assert_eq!(a.commands.log.last().unwrap().text, "Nothing there.");
        assert_eq!(a.drawing.entities.len(), 1);
    }

    #[test]
    fn a_click_near_an_end_gives_the_command_the_end_itself() {
        use crate::snap::Mode;
        let mut a = app();
        typed(&mut a, "line 10,20 40.7,35.9");
        a.handle(Event::Enter);
        let end = Point::new(40.7, 35.9);
        let (x, y) = a.view.to_screen(end);
        let (x, y) = (x as i32 + 6, y as i32 + 5);
        // nothing is asking for a point yet
        a.handle(Event::MouseMove { x, y });
        assert_eq!(a.snap(), None);
        typed(&mut a, "line");
        assert_eq!(a.snap(), Some(Snap { mode: Mode::End, point: end }));
        click(&mut a, Button::Left, x, y);
        typed(&mut a, "@5,5");
        assert_eq!(a.drawing.entities[1], Entity::Line { a: end, b: Point::new(40.7 + 5.0, 35.9 + 5.0) });
        // 12 pixels away is out of reach, and off the drawing area there is no mouse to snap
        a.handle(Event::MouseMove { x: x + 6, y: y - 5 });
        assert_eq!(a.snap(), None);
        a.handle(Event::MouseMove { x, y: 590 });
        assert_eq!(a.snap(), None);
    }

    #[test]
    fn the_snap_distance_grows_with_the_text_size() {
        assert_eq!(App::new(800, 600, 1).commands.snap_px, 5.0);
        assert_eq!(App::new(800, 600, 2).commands.snap_px, 10.0);
        assert_eq!(App::new(800, 600, 4).commands.snap_px, 20.0);
    }

    #[test]
    fn a_typed_length_goes_the_way_the_mouse_points() {
        let mut a = app();
        typed(&mut a, "polar 45");
        typed(&mut a, "line 10,20");
        // a little off the 45 degree guide from 10,20
        let (x, y) = a.view.to_screen(Point::new(40.0, 51.0));
        a.handle(Event::MouseMove { x: x as i32, y: y as i32 });
        assert_eq!(a.aim().map(|aim| aim.by), Some(By::Polar(45.0)));
        typed(&mut a, "50");
        let start = Point::new(10.0, 20.0);
        assert_eq!(a.drawing.entities, [Entity::Line { a: start, b: start.polar(50.0, 45.0) }]);
        // with the mouse over the command panel there is no way to go
        a.handle(Event::MouseMove { x: 300, y: 450 });
        assert_eq!(a.aim(), None);
        typed(&mut a, "50");
        assert_eq!(a.drawing.entities.len(), 1);
        assert!(a.commands.log.last().unwrap().text.starts_with("\"50\" is a length, and a length needs the mouse"));
    }

    /// A circle, a line and a rectangle in a window that shows 4 pixels a
    /// unit with 0,0 at its bottom left corner: the circle is 80 pixels
    /// round pixel 200,357; the line runs along row 437 from 400 to 600;
    /// the rectangle is columns 440 to 560 and rows 237 to 317.
    fn three_shapes() -> App {
        let mut a = App::new(800, 666, 2);
        typed(&mut a, "zoom w 0,0 200,119.5");
        typed(&mut a, "circle 50.125,30.125 20");
        typed(&mut a, "line 100.125,10.125 150.125,10.125");
        typed(&mut a, "");
        typed(&mut a, "rect 110.125,40.125 @30,20");
        assert_eq!(a.drawing.entities.len(), 3);
        a.commands.log.clear();
        a
    }

    fn press(app: &mut App, x: i32, y: i32, shift: bool) {
        app.handle(Event::MouseMove { x, y });
        app.handle(Event::MouseDown { button: Button::Left, x, y, shift });
    }

    fn release(app: &mut App, x: i32, y: i32) {
        app.handle(Event::MouseMove { x, y });
        app.handle(Event::MouseUp { button: Button::Left });
    }

    fn said(a: &App) -> Vec<&str> {
        a.commands.log.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn a_click_selects_the_object_under_the_mouse_and_shift_drops_it() {
        let mut a = three_shapes();
        // on the line, and five pixels above the rectangle
        click(&mut a, Button::Left, 500, 437);
        click(&mut a, Button::Left, 500, 232);
        assert_eq!(a.commands.selection(), [1, 2]);
        // empty space selects nothing and lets go of nothing
        click(&mut a, Button::Left, 700, 100);
        assert_eq!(a.commands.selection(), [1, 2]);
        // inside the circle is empty space too
        click(&mut a, Button::Left, 200, 357);
        assert_eq!(a.commands.selection(), [1, 2]);
        // with Shift the object leaves the selection
        press(&mut a, 500, 437, true);
        assert_eq!(a.commands.selection(), [1, 2], "nothing happens until the button comes up");
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.commands.selection(), [2]);
        assert_eq!(
            said(&a),
            [
                "Object 2 (line) selected; 1 in the selection.",
                "Object 3 (polyline) selected; 2 in the selection.",
                "Object 2 (line) dropped; 1 in the selection.",
            ]
        );
        // the mouse may slip a little between down and up: three pixels is still a click
        press(&mut a, 280, 357, false);
        release(&mut a, 283, 354);
        assert_eq!(a.commands.selection(), [0, 2]);
        assert_eq!(a.selection_box(), None);
        // clicks on the panel are nothing
        click(&mut a, Button::Left, 500, 500);
        assert_eq!(a.commands.selection(), [0, 2]);
    }

    #[test]
    fn a_drag_to_the_right_is_a_window_and_to_the_left_a_crossing_box() {
        let mut a = three_shapes();
        // round the rectangle, left to right and downwards
        press(&mut a, 420, 220, false);
        a.handle(Event::MouseMove { x: 423, y: 223 });
        assert_eq!(a.selection_box(), None, "not a drag yet");
        a.handle(Event::MouseMove { x: 424, y: 223 });
        assert!(a.selection_box().is_some());
        a.handle(Event::MouseMove { x: 580, y: 330 });
        let area = a.selection_box().unwrap();
        assert_eq!((area.from, area.to), (a.view.to_world(420.5, 220.5), a.view.to_world(580.5, 330.5)));
        assert!(!area.crossing && !area.remove);
        assert_eq!(a.marked(), [2], "what it would take is marked");
        assert!(a.commands.selection().is_empty());
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.commands.selection(), [2]);
        assert_eq!(a.selection_box(), None);
        // a window over part of the line and the rectangle holds neither whole
        press(&mut a, 300, 300, false);
        release(&mut a, 500, 460);
        assert_eq!(a.commands.selection(), [2]);
        // the same box the other way is a crossing box: it takes both, and upwards is as good as down
        press(&mut a, 500, 460, false);
        a.handle(Event::MouseMove { x: 300, y: 300 });
        let area = a.selection_box().unwrap();
        assert!(area.crossing && !area.remove);
        assert_eq!(a.marked(), [1, 2]);
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.commands.selection(), [1, 2]);
        // with Shift held as the button goes down, what the box takes is dropped
        press(&mut a, 520, 450, true);
        a.handle(Event::MouseMove { x: 480, y: 420 });
        assert!(a.selection_box().unwrap().remove);
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.commands.selection(), [2]);
        // straight down is a window
        press(&mut a, 700, 100, false);
        a.handle(Event::MouseMove { x: 700, y: 300 });
        assert!(!a.selection_box().unwrap().crossing);
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(
            said(&a),
            [
                "Window 105.125,64.375 to 145.125,36.875: 1 object inside, 1 added; 1 in the selection.",
                "Window 75.125,44.375 to 125.125,4.375: nothing is wholly inside it.",
                "Crossing 125.125,4.375 to 75.125,44.375: 2 objects touched, 1 added; 2 in the selection.",
                "Crossing 130.125,6.875 to 120.125,14.375: 1 object touched, 1 dropped; 1 in the selection.",
                "Window 175.125,94.375 to 175.125,44.375: nothing is wholly inside it.",
            ]
        );
        // a drag that ends over the command panel, or off the window, still counts
        press(&mut a, 380, 200, false);
        a.handle(Event::MouseMove { x: 620, y: 500 });
        a.handle(Event::MouseLeave);
        assert!(a.selection_box().is_some());
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.commands.selection(), [1, 2]);
        // the middle button still pans and the view is none the worse for all this
        assert!((a.view.scale - 4.0).abs() < 1e-12);
    }

    #[test]
    fn escape_ends_a_drag_then_the_command_then_the_selection() {
        let mut a = three_shapes();
        click(&mut a, Button::Left, 500, 437);
        // a box half dragged: Escape drops the box and nothing else
        press(&mut a, 420, 220, false);
        a.handle(Event::MouseMove { x: 580, y: 330 });
        a.handle(Event::Escape);
        assert_eq!(a.selection_box(), None);
        release(&mut a, 580, 330);
        assert_eq!(a.commands.selection(), [1]);
        // something typed: Escape rubs it out and keeps the selection
        a.handle(Event::Text("mov".into()));
        a.handle(Event::Escape);
        assert_eq!((a.input.as_str(), a.commands.selection()), ("", &[1usize][..]));
        // a command running: Escape cancels it and keeps the selection
        typed(&mut a, "move");
        typed(&mut a, "0,0");
        a.handle(Event::Escape);
        assert_eq!((a.commands.prompt(), a.commands.selection()), ("Command:", &[1usize][..]));
        // nothing else to undo: Escape lets go of the selection
        a.handle(Event::Escape);
        assert!(a.commands.selection().is_empty());
        assert_eq!(said(&a).last(), Some(&"Selection cleared."));
        // a command typed while the button is down has the say when it comes up
        press(&mut a, 420, 220, false);
        a.handle(Event::MouseMove { x: 580, y: 330 });
        typed(&mut a, "line");
        a.handle(Event::MouseUp { button: Button::Left });
        assert!(a.commands.selection().is_empty() && a.drawing.entities.len() == 3);
        assert_eq!(a.selection_box(), None);
    }

    #[test]
    fn the_delete_key_deletes_what_is_selected() {
        let mut a = three_shapes();
        a.handle(Event::Delete);
        assert_eq!(a.drawing.entities.len(), 3, "nothing selected, nothing deleted");
        click(&mut a, Button::Left, 500, 437);
        click(&mut a, Button::Left, 280, 357);
        // not while something is being typed
        a.handle(Event::Text("lin".into()));
        a.handle(Event::Delete);
        assert_eq!(a.drawing.entities.len(), 3);
        a.handle(Event::Escape);
        // nor while a command is running
        typed(&mut a, "line");
        a.handle(Event::Delete);
        assert_eq!(a.drawing.entities.len(), 3);
        a.handle(Event::Escape);
        a.handle(Event::Delete);
        assert!(matches!(a.drawing.entities[..], [Entity::Polyline { .. }]));
        assert!(a.commands.selection().is_empty());
        assert_eq!(said(&a).last(), Some(&"Deleted 2 objects; 1 left."));
    }

    #[test]
    fn the_mouse_selects_for_move_and_gives_its_points() {
        let mut a = three_shapes();
        // move with nothing selected: a click and a drag choose, the right button says that is all
        typed(&mut a, "move");
        click(&mut a, Button::Left, 280, 357);
        press(&mut a, 380, 470, false);
        release(&mut a, 620, 400);
        assert_eq!(a.commands.selection(), [0, 1]);
        click(&mut a, Button::Right, 700, 100);
        assert_eq!(a.commands.prompt(), "move - base point:");
        // now a click is a point at once, as the button goes down: the end of the line, snapped
        press(&mut a, 403, 440, false);
        assert_eq!(a.commands.prompt(), "move - second point:");
        assert_eq!(a.commands.anchor(), Some(Point::new(100.125, 10.125)));
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.selection_box(), None);
        // the second point, on nothing: the line's end goes to the point under the mouse
        click(&mut a, Button::Left, 300, 100);
        let to = a.view.to_world(300.5, 100.5);
        assert_eq!(a.drawing.entities[1], Entity::Line { a: to, b: Point::new(to.x + 50.0, to.y) });
        assert!(matches!(a.drawing.entities[0], Entity::Circle { center, radius } if radius == 20.0 && (center.x - (to.x - 50.0)).abs() < 1e-9));
        assert_eq!(a.commands.prompt(), "Command:");

        // corners clicked one after the other, after w typed in select
        typed(&mut a, "select none w");
        click(&mut a, Button::Left, 420, 220);
        assert_eq!(a.selection_box(), Some(SelectionBox { from: a.view.to_world(420.5, 220.5), to: a.view.to_world(420.5, 220.5), crossing: false, remove: false }));
        a.handle(Event::MouseMove { x: 580, y: 330 });
        assert_eq!(a.marked(), [2]);
        click(&mut a, Button::Left, 580, 330);
        assert_eq!(a.commands.selection(), [2]);
        assert_eq!(a.selection_box(), None);
    }

    #[test]
    fn the_mouse_picks_the_boundaries_for_trim_and_then_the_pieces() {
        let mut a = three_shapes();
        // a line down through the rectangle and across the level line, along column 500
        typed(&mut a, "line 125.125,70.125 125.125,0.125");
        typed(&mut a, "");
        typed(&mut a, "trim");
        // the boundaries: a click on the rectangle's left side selects it when the button comes
        // up, a crossing box dragged to the left over the level line adds that
        click(&mut a, Button::Left, 440, 280);
        press(&mut a, 480, 450, false);
        release(&mut a, 420, 425);
        assert_eq!(a.commands.selection(), [1, 2]);
        // the right button says that is all
        click(&mut a, Button::Right, 700, 100);
        assert_eq!(a.commands.prompt(), "trim - click the piece to cut off (or type a point on it; Enter ends):");
        // the mouse over the part of the new line inside the rectangle: that piece is what a
        // click would cut off, and nothing else is marked
        a.handle(Event::MouseMove { x: 502, y: 280 });
        let inside = Entity::Line { a: Point::new(125.125, 60.125), b: Point::new(125.125, 40.125) };
        assert_eq!(a.piece(), Some((inside, false)));
        assert!(a.marked().is_empty());
        // the click acts as the button goes down
        press(&mut a, 502, 280, false);
        assert_eq!(a.drawing.entities.len(), 5);
        assert_eq!(a.drawing.entities[3], Entity::Line { a: Point::new(125.125, 70.125), b: Point::new(125.125, 60.125) });
        assert_eq!(a.drawing.entities[4], Entity::Line { a: Point::new(125.125, 40.125), b: Point::new(125.125, 0.125) });
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.selection_box(), None);
        assert_eq!(*said(&a).last().unwrap(), "Object 4 (line) trimmed between 125.125,60.125 and 125.125,40.125; the piece beyond is object 5.");
        // the tail below the level line, then the right button ends the command
        click(&mut a, Button::Left, 498, 460);
        assert_eq!(a.drawing.entities[4], Entity::Line { a: Point::new(125.125, 40.125), b: Point::new(125.125, 10.125) });
        click(&mut a, Button::Right, 700, 100);
        assert_eq!(a.commands.prompt(), "Command:");
        assert_eq!(a.commands.selection(), [1, 2]);

        // extend with the same boundaries: the mouse near the upper end of the stub between the
        // rectangle and the level line shows what would be added, dashed, and a click adds it
        typed(&mut a, "line 140.125,20.125 140.125,30.125");
        typed(&mut a, "");
        typed(&mut a, "extend");
        a.handle(Event::MouseMove { x: 561, y: 362 });
        let added = Entity::Line { a: Point::new(140.125, 30.125), b: Point::new(140.125, 40.125) };
        assert_eq!(a.piece(), Some((added, true)));
        click(&mut a, Button::Left, 561, 362);
        assert_eq!(a.drawing.entities[5], Entity::Line { a: Point::new(140.125, 20.125), b: Point::new(140.125, 40.125) });
        // near its lower end it goes down to the level line
        click(&mut a, Button::Left, 559, 395);
        assert_eq!(a.drawing.entities[5], Entity::Line { a: Point::new(140.125, 10.125), b: Point::new(140.125, 40.125) });
        // and from there nothing is ahead: said, and nothing changes
        click(&mut a, Button::Left, 559, 430);
        assert_eq!(*said(&a).last().unwrap(), "Object 6 (line) carried on from its end at 140.125,10.125 never meets a boundary. Nothing changed.");
        assert_eq!(a.drawing.entities.len(), 6);
    }
}
