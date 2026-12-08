//! The program without its window: the drawing, the view, the command line
//! and what each key press and mouse movement does to them. The window turns
//! real input into `Event`s, a script makes the same `Event`s from a file.

use crate::canvas::Rect;
use crate::commands::{Commands, Effect};
use crate::drawing::Drawing;
use crate::font;
use crate::geom::Point;
use crate::history::{Row, last_rows};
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
    /// Scroll the command history back by a page, or forward again.
    PageUp,
    PageDown,
    MouseMove { x: i32, y: i32 },
    MouseDown { button: Button, x: i32, y: i32 },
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
        App {
            drawing: Drawing::default(),
            view: View::initial(layout.drawing.w() as f64, layout.drawing.h() as f64),
            commands,
            input: String::new(),
            mouse: None,
            drag: None,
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

    pub fn handle(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Text(text) => self.input.extend(text.chars().filter(|c| !c.is_control())),
            Event::Enter => return self.enter(),
            Event::Backspace => {
                self.input.pop();
            }
            Event::Escape => {
                self.input.clear();
                self.commands.cancel();
            }
            Event::PageUp => self.scroll_history(LOG_LINES as i64 - 1),
            Event::PageDown => self.scroll_history(1 - LOG_LINES as i64),
            Event::MouseMove { x, y } => {
                if let Some((px, py)) = self.drag {
                    self.view.pan_px((x - px) as f64, (y - py) as f64);
                    self.drag = Some((x, y));
                }
                self.mouse = Some((x, y));
            }
            Event::MouseDown { button, x, y } => {
                self.mouse = Some((x, y));
                let on_drawing = self.layout.drawing.contains(x, y);
                match button {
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
        let effects = app.handle(Event::MouseDown { button, x, y });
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
        a.handle(Event::MouseDown { button: Button::Middle, x: 100, y: 100 });
        a.handle(Event::MouseMove { x: 130, y: 90 });
        a.handle(Event::MouseMove { x: 180, y: 140 });
        assert!(grabbed.dist(a.mouse_world().unwrap()) < 1e-9, "the grabbed point follows the mouse");
        a.handle(Event::MouseUp { button: Button::Middle });
        let view = a.view;
        a.handle(Event::MouseMove { x: 300, y: 300 });
        assert_eq!(a.view, view, "moving without the button does not pan");
        // a left-button drag does not pan either
        a.handle(Event::MouseDown { button: Button::Left, x: 300, y: 300 });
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
}
