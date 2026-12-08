//! Draws the whole window into a canvas: grid, axes, drawing, rubber band,
//! crosshair, command panel and status bar.

use crate::app::{App, LOG_LINES};
use crate::canvas::{Canvas, Dash, Rect, mix, text_width};
use crate::commands::LogKind;
use crate::drawing::Entity;
use crate::font;
use crate::geom::{Point, fmt_num, fmt_sig};
use crate::view::{MIN_GRID_PX, View, grid_value};

pub const BACKGROUND: u32 = 0x15181c;
pub const GRID: u32 = 0x3a424c;
pub const AXIS_X: u32 = 0xa04848;
pub const AXIS_Y: u32 = 0x4a9a58;
pub const ENTITY: u32 = 0xf0f0f0;
pub const PREVIEW: u32 = 0xf2c14e;
/// The object `list` described last and the one a click would pick.
pub const MARKED: u32 = 0x39d0ff;
pub const CROSSHAIR: u32 = 0xc8d0d8;
pub const PANEL: u32 = 0x0e1013;
pub const PANEL_EDGE: u32 = 0x39414a;
pub const PROMPT_ROW: u32 = 0x1b1f24;
pub const TEXT_ECHO: u32 = 0x8e99a6;
pub const TEXT_INFO: u32 = 0x7fb4d8;
pub const TEXT_ERROR: u32 = 0xff7b72;
pub const TEXT_PROMPT: u32 = 0xf2c14e;
/// The arrowheads that show the history goes on above or below.
pub const MORE_MARK: u32 = 0xd0d7de;
pub const TEXT_INPUT: u32 = 0xffffff;
pub const STATUS: u32 = 0x22272e;
pub const TEXT_STATUS: u32 = 0xc3ccd6;
pub const TEXT_STATUS_DIM: u32 = 0x8e99a6;

/// How strongly grid lines a given number of pixels apart are drawn, 0 to 1.
/// It depends only on the spacing, so lines keep their look when the grid
/// moves up or down a decade while zooming.
fn grid_strength(spacing_px: f64) -> f64 {
    ((spacing_px / MIN_GRID_PX).log10() / 1.5).clamp(0.0, 1.0)
}

/// The pixel column or row a continuous pixel coordinate falls in.
fn pixel(v: f64) -> i32 {
    v.floor().clamp(-1e9, 1e9) as i32
}

fn draw_grid(c: &mut Canvas, view: &View, area: Rect) {
    let exp = view.grid_exp();
    let step = grid_value(1, exp);
    let spacing = step * view.scale;
    let minor = mix(BACKGROUND, GRID, grid_strength(spacing));
    let major = mix(BACKGROUND, GRID, grid_strength(spacing * 10.0));
    let low = view.to_world(0.0, view.h);
    let high = view.to_world(view.w, 0.0);
    let index = |v: f64| (v / step).clamp(-9e18, 9e18);
    // Minor lines first, so the major lines and axes are never cut by them.
    for (want_major, color) in [(false, minor), (true, major)] {
        for k in index(low.x).floor() as i64..=index(high.x).ceil() as i64 {
            if (k % 10 == 0) == want_major {
                let x = area.x0 + pixel(view.to_screen(Point::new(grid_value(k, exp), 0.0)).0);
                c.vline(x, area.y0, area.y1, color);
            }
        }
        for k in index(low.y).floor() as i64..=index(high.y).ceil() as i64 {
            if (k % 10 == 0) == want_major {
                let y = area.y0 + pixel(view.to_screen(Point::new(0.0, grid_value(k, exp))).1);
                c.hline(area.x0, area.x1, y, color);
            }
        }
    }
}

fn draw_origin(c: &mut Canvas, view: &View, area: Rect, scale: i32) {
    let (ox, oy) = view.to_screen(Point::ORIGIN);
    let (col, row) = (area.x0 + pixel(ox), area.y0 + pixel(oy));
    c.hline(area.x0, area.x1, row, AXIS_X);
    c.vline(col, area.y0, area.y1, AXIS_Y);
    if area.contains(col, row) {
        c.arc((col as f64 + 0.5, row as f64 + 0.5), 3.0 * scale as f64, None, 1.0, CROSSHAIR, None);
    }
}

fn draw_entity(c: &mut Canvas, view: &View, area: Rect, entity: &Entity, width: f64, color: u32, dash: Option<Dash>) {
    let screen = |p: Point| {
        let (x, y) = view.to_screen(p);
        (area.x0 as f64 + x, area.y0 as f64 + y)
    };
    match entity {
        Entity::Line { a, b } => c.line(screen(*a), screen(*b), width, color, dash),
        Entity::Circle { center, radius } => {
            c.arc(screen(*center), radius * view.scale, None, width, color, dash);
        }
        Entity::Arc { center, radius, start, end } => {
            c.arc(screen(*center), radius * view.scale, Some((*start, *end)), width, color, dash);
        }
        Entity::Polyline { .. } => {
            for side in entity.sides() {
                draw_entity(c, view, area, &side, width, color, dash);
            }
        }
    }
}

fn draw_drawing_area(c: &mut Canvas, app: &App) {
    let area = app.layout.drawing;
    let view = &app.view;
    c.set_clip(area);
    c.fill_rect(area, BACKGROUND);
    draw_grid(c, view, area);
    draw_origin(c, view, area, app.layout.scale);

    for entity in &app.drawing.entities {
        draw_entity(c, view, area, entity, 1.0, ENTITY, None);
    }
    for index in app.commands.marked(app.mouse_world(), &app.drawing, view) {
        draw_entity(c, view, area, &app.drawing.entities[index], 2.0, MARKED, None);
    }

    if let (Some((mx, my)), Some(mouse)) = (app.mouse_in_drawing(), app.mouse_world()) {
        let m = (area.x0 as f64 + mx, area.y0 as f64 + my);
        for shape in app.commands.preview(mouse) {
            draw_entity(c, view, area, &shape, 1.0, PREVIEW, Some(Dash { on: 6.0, off: 4.0 }));
        }
        let arm = 10 * app.layout.scale;
        let (x, y) = (pixel(m.0), pixel(m.1));
        c.hline(x - arm, x + arm + 1, y, CROSSHAIR);
        c.vline(x, y - arm, y + arm + 1, CROSSHAIR);
    }
    c.clear_clip();
}

/// The last characters of `text` that fit in `width` pixels.
fn tail(text: &str, width: i32, scale: i32) -> &str {
    let fit = (width / (font::ADVANCE as i32 * scale)).max(0) as usize;
    let count = text.chars().count();
    match text.char_indices().nth(count.saturating_sub(fit)) {
        Some((at, _)) => &text[at..],
        None => "",
    }
}

/// The first characters of `text` that fit in `width` pixels.
fn head(text: &str, width: i32, scale: i32) -> &str {
    let fit = (width / (font::ADVANCE as i32 * scale)).max(0) as usize;
    match text.char_indices().nth(fit) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

fn draw_panel(c: &mut Canvas, app: &App) {
    let l = app.layout;
    let (panel, s) = (l.panel, l.scale);
    c.set_clip(panel);
    c.fill_rect(panel, PANEL);
    c.hline(panel.x0, panel.x1, panel.y0, PANEL_EDGE);
    let left = panel.x0 + l.pad;
    let width = panel.w() - 2 * l.pad;
    let top = panel.y0 + l.pad / 2 + 1;

    // The newest history row sits just above the prompt.
    let history = app.history();
    let first_row = LOG_LINES - history.rows.len() as i32;
    for (i, row) in history.rows.iter().enumerate() {
        let color = match row.kind {
            LogKind::Echo => TEXT_ECHO,
            LogKind::Info => TEXT_INFO,
            LogKind::Error => TEXT_ERROR,
        };
        c.text(left, top + (first_row + i as i32) * l.line_h + s, head(&row.text, width, s), color, s);
    }
    // Arrowheads at the right edge where there is more to scroll to.
    let glyph_h = font::GLYPH_H as i32 * s;
    let tip_x = panel.x1 - l.pad - 3 * s;
    for (more, row, up) in [(history.above, 0, true), (history.below, LOG_LINES - 1, false)] {
        if more {
            let y0 = top + row * l.line_h + s + (glyph_h - 4 * s) / 2;
            for step in 0..4 * s {
                let half = if up { step } else { 4 * s - 1 - step } / 2 + 1;
                c.hline(tip_x - half, tip_x + half, y0 + step, MORE_MARK);
            }
        }
    }

    let row_top = top + LOG_LINES * l.line_h;
    c.fill_rect(Rect { x0: panel.x0, y0: row_top - s, x1: panel.x1, y1: panel.y1 }, PROMPT_ROW);
    let prompt = app.commands.prompt();
    let after_prompt = c.text(left, row_top + s, prompt, TEXT_PROMPT, s) + font::ADVANCE as i32 * s;
    // Leave room for the caret; a long entry shows its end.
    let room = panel.x1 - l.pad - after_prompt - font::ADVANCE as i32 * s;
    let caret = c.text(after_prompt, row_top + s, tail(&app.input, room, s), TEXT_INPUT, s);
    c.fill_rect(Rect::new(caret, row_top + s, s, font::GLYPH_H as i32 * s), TEXT_INPUT);
    c.clear_clip();
}

/// The coordinate readout: where the mouse is and, while a command has a
/// point to measure from, how far and in what direction the mouse is from it.
pub fn readout(app: &App) -> String {
    let Some(p) = app.mouse_world() else {
        return "X ---  Y ---".to_string();
    };
    let mut text = format!("X {:.4}  Y {:.4}", p.x, p.y);
    if let Some(from) = app.commands.anchor() {
        text += &format!("    length {:.4}  angle {:.4}\u{b0}", from.dist(p), from.angle_to(p));
    }
    text
}

/// Grid spacing in world units, with as many decimals as the spacing needs.
pub fn grid_label(view: &View) -> String {
    let exp = view.grid_exp();
    fmt_num(grid_value(1, exp), (-exp).max(0) as usize)
}

/// The right-hand end of the status bar: how many objects the drawing has
/// (a polyline counts once), the grid spacing and the zoom.
pub fn status_summary(app: &App) -> String {
    let count = app.drawing.entities.len();
    format!(
        "{count} {}   grid {}   zoom {} px/unit",
        if count == 1 { "object" } else { "objects" },
        grid_label(&app.view),
        fmt_sig(app.view.scale, 4)
    )
}

fn draw_status(c: &mut Canvas, app: &App) {
    let l = app.layout;
    let (bar, s) = (l.status, l.scale);
    c.set_clip(bar);
    c.fill_rect(bar, STATUS);
    let y = bar.y0 + l.pad / 2 + s;
    let left = readout(app);
    let right = status_summary(app);
    let right_x = bar.x1 - l.pad - text_width(&right, s);
    // In a narrow window the readout comes first.
    if bar.x0 + l.pad + text_width(&left, s) + 2 * l.pad <= right_x {
        c.text(right_x, y, &right, TEXT_STATUS_DIM, s);
    }
    c.text(bar.x0 + l.pad, y, head(&left, bar.w() - 2 * l.pad, s), TEXT_STATUS, s);
    c.clear_clip();
}

pub fn render(app: &App, c: &mut Canvas) {
    draw_drawing_area(c, app);
    draw_panel(c, app);
    draw_status(c, app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Button, Event};

    fn typed(app: &mut App, line: &str) {
        app.handle(Event::Text(line.to_string()));
        app.handle(Event::Enter);
    }

    fn drawn(app: &App) -> Canvas {
        let l = app.layout;
        let mut c = Canvas::new(l.status.x1 as usize, l.status.y1 as usize);
        render(app, &mut c);
        c
    }

    /// Pixels of exactly `color` inside `r`.
    fn count(c: &Canvas, r: Rect, color: u32) -> usize {
        let mut n = 0;
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                n += (c.get(x, y) == color) as usize;
            }
        }
        n
    }

    #[test]
    fn grid_fades_in_with_spacing_and_is_continuous_across_decades() {
        assert_eq!(grid_strength(MIN_GRID_PX), 0.0);
        assert_eq!(grid_strength(5.0), 0.0);
        assert!(grid_strength(30.0) > grid_strength(15.0));
        assert_eq!(grid_strength(1000.0), 1.0);
        // Just before the switch the major lines are 100 px apart; just after
        // it they are the minor lines, still 100 px apart and looking the same.
        let mut v = View::initial(800.0, 600.0);
        v.scale = 1.0 + 1e-9;
        let before = grid_strength(grid_value(1, v.grid_exp()) * v.scale * 10.0);
        v.scale = 1.0 - 1e-9;
        let after = grid_strength(grid_value(1, v.grid_exp()) * v.scale);
        assert!((before - after).abs() < 1e-6);
    }

    #[test]
    fn axes_cross_at_the_origin_and_grid_lines_sit_on_multiples_of_the_spacing() {
        let app = App::new(800, 600, 2);
        let c = drawn(&app);
        let area = app.layout.drawing;
        let (ox, oy) = app.view.to_screen(Point::ORIGIN);
        let (col, row) = (ox.floor() as i32, oy.floor() as i32);
        assert!(area.contains(col, row), "the origin starts on screen");
        // X axis along the origin's row, Y axis up its column
        assert_eq!(c.get(col + 100, row), AXIS_X);
        assert_eq!(c.get(col - 50, row), AXIS_X);
        assert_eq!(c.get(col, row - 100), AXIS_Y);
        assert_eq!(c.get(col, row + 30), AXIS_Y);
        // 4 px per unit: grid every 10 units = 40 px, major every 100 units = 400 px
        assert_eq!(grid_label(&app.view), "10");
        let minor = c.get(col + 40, row - 7);
        let major = c.get(col + 400, row - 7);
        let none = c.get(col + 20, row - 7);
        assert_eq!(none, BACKGROUND);
        assert_ne!(minor, BACKGROUND);
        assert_ne!(major, minor);
        assert_eq!(c.get(col + 80, row - 7), minor);
        assert_eq!(c.get(col + 7, row - 40), minor);
        assert_eq!(c.get(col + 7, row - 20), BACKGROUND);
    }

    #[test]
    fn grid_spacing_label_follows_the_zoom() {
        let mut app = App::new(800, 600, 2);
        for (scale, label) in [(4.0, "10"), (0.5, "100"), (40.0, "1"), (400.0, "0.1"), (25000.0, "0.001")] {
            app.view.scale = scale;
            assert_eq!(grid_label(&app.view), label);
        }
    }

    #[test]
    fn lines_are_drawn_where_the_view_puts_them() {
        let mut app = App::new(800, 600, 2);
        typed(&mut app, "line 5,5 55,5 55,35");
        typed(&mut app, "");
        let c = drawn(&app);
        let (x0, y0) = app.view.to_screen(Point::new(5.0, 5.0));
        let (x1, y1) = app.view.to_screen(Point::new(55.0, 35.0));
        let (x0, y0, x1, y1) = (x0.floor() as i32, y0.floor() as i32, x1.floor() as i32, y1.floor() as i32);
        assert_eq!((x1 - x0, y0 - y1), (200, 120));
        // The corner pixel itself is shared by the two line ends and is left out.
        for x in x0..x1 {
            assert_eq!(c.get(x, y0), ENTITY, "bottom edge at x {x}");
        }
        for y in y1 + 1..y0 {
            assert_eq!(c.get(x1, y), ENTITY, "right edge at y {y}");
        }
        for (x, y) in [(x0 - 3, y0), (x1, y1 - 3), (x0 + 50, y0 - 1), (x0 + 50, y0 + 1), (x1 - 1, y1 + 50)] {
            assert_eq!(c.get(x, y), BACKGROUND, "{x},{y}");
        }
        let lit = count(&c, app.layout.drawing, ENTITY);
        assert!((318..=322).contains(&lit), "{lit}");
    }

    /// An app whose view shows 4 px per unit with world 0,0 at the bottom
    /// left corner of the drawing area, so world x.125 values are pixel centres.
    fn app_at_4px() -> App {
        // 666 high leaves a drawing area of 800 x 478 above the panel and status bar
        let mut app = App::new(800, 666, 2);
        typed(&mut app, "zoom w 0,0 200,119.5");
        assert_eq!(app.view.to_screen(Point::new(50.125, 30.125)), (200.5, 357.5));
        app
    }

    #[test]
    fn circles_and_arcs_are_drawn_at_their_radius() {
        let mut app = app_at_4px();
        typed(&mut app, "circle 50.125,30.125 20");
        let c = drawn(&app);
        // 20 units = 80 px each way from pixel 200,357
        for (x, y) in [(280, 357), (120, 357), (200, 277), (200, 437)] {
            assert_eq!(c.get(x, y), ENTITY, "{x},{y}");
        }
        for (x, y) in [(200, 357), (270, 357), (290, 357), (200, 290), (200, 265)] {
            assert_ne!(c.get(x, y), ENTITY, "{x},{y}");
        }
        let ring = count(&c, app.layout.drawing, ENTITY);

        // a quarter of it: right and top, not left and bottom
        let mut app = app_at_4px();
        typed(&mut app, "arc c 50.125,30.125 @20,0 50.125,60");
        let c = drawn(&app);
        assert_eq!(c.get(280, 357), ENTITY);
        assert_eq!(c.get(200, 277), ENTITY);
        assert_ne!(c.get(120, 357), ENTITY);
        assert_ne!(c.get(200, 437), ENTITY);
        let quarter = count(&c, app.layout.drawing, ENTITY);
        assert!(quarter > 2 && quarter <= ring / 4 + 2, "{quarter} of {ring}");
    }

    #[test]
    fn closed_polylines_get_their_last_side() {
        let side = |script: &str| {
            let mut app = app_at_4px();
            typed(&mut app, script);
            typed(&mut app, "");
            let c = drawn(&app);
            // bottom, right, top and left sides of 10.125,10.125 to 30.125,20.125
            [(80, 437), (120, 417), (80, 397), (40, 417)].map(|(x, y)| c.get(x, y) == ENTITY)
        };
        assert_eq!(side("rect 10.125,10.125 @20,10"), [true, true, true, true]);
        assert_eq!(side("pl 10.125,10.125 @20,0 @0,10 @-20,0 close"), [true, true, true, true]);
        assert_eq!(side("pl 10.125,10.125 @20,0 @0,10 @-20,0"), [true, true, true, false]);
        assert_eq!(side("pl 10.125,10.125 @20,0"), [true, false, false, false]);
    }

    #[test]
    fn polyline_arc_sides_are_drawn_round() {
        let mut app = app_at_4px();
        // a slot 20 between centres and 10 wide: round ends reach 5 past the corners
        typed(&mut app, "pl 10.125,10.125 @20,0 a @0,10 l @-20,0 a close");
        let c = drawn(&app);
        for (x, y) in [(80, 437), (80, 397), (140, 417), (20, 417)] {
            assert_eq!(c.get(x, y), ENTITY, "{x},{y}");
        }
        // no straight sides across the ends
        assert_ne!(c.get(40, 417), ENTITY);
        assert_ne!(c.get(120, 417), ENTITY);
        assert_eq!(app.drawing.entities.len(), 1, "one object");
    }

    #[test]
    fn every_drawing_command_shows_a_rubber_band_while_picking() {
        // Each script stops part way; the mouse is then moved to 500,200.
        for (script, least) in [
            ("line 20,20", 100),
            ("polyline 20,20 40,20", 100),
            ("rectangle 20,20", 400),
            ("circle 60,60", 400),
            ("circle 60,60 d", 250),
            ("circle 2p 20,20", 400),
            ("circle 3p 20,20", 100),
            ("circle 3p 20,20 40,20", 300),
            ("arc 20,20", 100),
            ("arc 20,20 40,20", 100),
            ("arc c 60,60", 100),
            ("arc c 60,60 80,60", 150),
            ("arc 20,20 e", 100),
            ("arc 20,20 e 60,20", 150),
            ("polyline 20,20 40,20 a", 150),
            ("polyline 20,20 a", 100),
            ("polyline 20,20 a 30,30", 150),
            ("polyline 20,20 40,20 a 40,40 s 60,30", 100),
            ("zoom w 20,20", 400),
        ] {
            let mut app = app_at_4px();
            let area = app.layout.drawing;
            typed(&mut app, script);
            let differing = |a: &Canvas, b: &Canvas| {
                let mut n = 0;
                for y in area.y0..area.y1 {
                    for x in area.x0..area.x1 {
                        n += (a.get(x, y) != b.get(x, y)) as usize;
                    }
                }
                n
            };
            let entities = app.drawing.entities.clone();
            let no_mouse = drawn(&app);
            app.handle(Event::MouseMove { x: 500, y: 200 });
            let picking = drawn(&app);
            // it is only a preview: moving the mouse draws nothing for good
            assert_eq!(app.drawing.entities, entities, "{script}");
            app.handle(Event::Escape);
            let cancelled = drawn(&app);
            let band = differing(&picking, &cancelled);
            assert!(band >= least, "{script}: {band} pixels of rubber band");
            assert_eq!(count(&cancelled, area, PREVIEW), 0, "{script}: gone after Esc");
            app.handle(Event::MouseLeave);
            assert_eq!(differing(&no_mouse, &drawn(&app)), 0, "{script}: nothing left behind");
        }
    }

    #[test]
    fn readout_measures_from_the_point_the_command_holds() {
        let mut app = app_at_4px();
        typed(&mut app, "circle 100.125,29.875");
        app.handle(Event::MouseMove { x: 400, y: 238 });
        // 30 units straight up from the center: the radius a click would give
        assert_eq!(readout(&app), "X 100.1250  Y 59.8750    length 30.0000  angle 90.0000\u{b0}");
        app.handle(Event::MouseDown { button: Button::Left, x: 400, y: 238 });
        assert_eq!(app.drawing.entities, [Entity::Circle { center: Point::new(100.125, 29.875), radius: 30.0 }]);
        assert_eq!(readout(&app), "X 100.1250  Y 59.8750");
    }

    #[test]
    fn drawing_does_not_spill_into_the_panel() {
        // The same number of objects in both, so the status bars agree; in
        // `empty` they are all far off the screen.
        let mut empty = App::new(800, 600, 2);
        for i in 0..3 {
            let a = Point::new(1e6, 1e6 + i as f64);
            empty.drawing.entities.push(Entity::Line { a, b: Point::new(a.x + 1.0, a.y) });
        }
        let mut full = App::new(800, 600, 2);
        let far = 1000.0;
        for (a, b) in [((-far, -far), (far, far)), ((-far, far), (far, -far)), ((30.0, far), (30.0, -far))] {
            full.drawing.entities.push(Entity::Line { a: Point::new(a.0, a.1), b: Point::new(b.0, b.1) });
        }
        let (c0, c1) = (drawn(&empty), drawn(&full));
        let differ = |r: Rect| {
            let mut n = 0;
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    n += (c0.get(x, y) != c1.get(x, y)) as usize;
                }
            }
            n
        };
        assert!(differ(full.layout.drawing) > 1200);
        assert_eq!(differ(full.layout.panel), 0);
        assert_eq!(differ(full.layout.status), 0);
    }

    #[test]
    fn rubber_band_and_crosshair_follow_the_mouse() {
        let mut app = App::new(800, 600, 2);
        let area = app.layout.drawing;
        // the ring at the origin has this colour too
        let without = count(&drawn(&app), area, CROSSHAIR);
        app.handle(Event::MouseMove { x: 500, y: 200 });
        let c = drawn(&app);
        assert_eq!(count(&c, area, CROSSHAIR), without + 41 + 41 - 1);
        assert_eq!(c.get(500 + 20, 200), CROSSHAIR);
        assert_eq!(c.get(500, 200 - 20), CROSSHAIR);
        assert_eq!(count(&c, area, PREVIEW), 0, "no rubber band outside a command");

        typed(&mut app, "line");
        app.handle(Event::MouseDown { button: Button::Left, x: 300, y: 200 });
        app.handle(Event::MouseMove { x: 500, y: 200 });
        let c = drawn(&app);
        let band = count(&c, Rect::new(301, 200, 178, 1), PREVIEW);
        // 6 on, 4 off, with soft ends: 5 pixels of every 10 are at full strength
        assert!((85..=95).contains(&band), "{band}");
        // moving the mouse off the drawing takes both away
        app.handle(Event::MouseMove { x: 500, y: 590 });
        let c = drawn(&app);
        assert_eq!(count(&c, area, PREVIEW), 0);
        assert_eq!(count(&c, area, CROSSHAIR), without);
    }

    #[test]
    fn readout_shows_the_mouse_position_and_the_line_being_drawn() {
        let mut app = App::new(800, 666, 2);
        assert_eq!(readout(&app), "X ---  Y ---");
        typed(&mut app, "zoom w 0,0 200,119.5"); // 4 px per unit, origin at the bottom left pixel corner
        app.handle(Event::MouseMove { x: 400, y: 238 });
        assert_eq!(readout(&app), "X 100.1250  Y 59.8750");
        typed(&mut app, "line 100.125,29.875");
        assert_eq!(readout(&app), "X 100.1250  Y 59.8750    length 30.0000  angle 90.0000\u{b0}");
        app.handle(Event::MouseMove { x: 400, y: 500 });
        assert_eq!(readout(&app), "X ---  Y ---");
    }

    #[test]
    fn panel_shows_history_prompt_and_typed_text() {
        let mut app = App::new(800, 600, 2);
        let panel = app.layout.panel;
        let empty = drawn(&app);
        assert_eq!(count(&empty, panel, TEXT_ECHO), 0);
        let prompt_only = count(&empty, panel, TEXT_PROMPT);
        assert!(prompt_only > 50, "the prompt is drawn");
        // just the caret
        assert_eq!(count(&empty, panel, TEXT_INPUT), 2 * 18);

        app.handle(Event::Text("line".into()));
        let typing = drawn(&app);
        assert!(count(&typing, panel, TEXT_INPUT) > 2 * 18 + 100);
        assert_eq!(count(&typing, panel, TEXT_ECHO), 0);

        app.handle(Event::Enter);
        let entered = drawn(&app);
        assert!(count(&entered, panel, TEXT_ECHO) > 100, "the entered line moves to the history");
        assert_eq!(count(&entered, panel, TEXT_INPUT), 2 * 18);
        assert!(count(&entered, panel, TEXT_PROMPT) > prompt_only, "the prompt now asks for a point");

        typed(&mut app, "nonsense");
        assert!(count(&drawn(&app), panel, TEXT_ERROR) > 100);
    }

    #[test]
    fn a_long_history_line_is_drawn_whole_on_several_rows() {
        let long = "A radius of 5 cannot reach between points 30 apart; it needs at least 15.";
        let red = |w: usize| {
            let mut app = App::new(w, 600, 2);
            app.commands.error(long);
            let panel = app.layout.panel;
            let c = drawn(&app);
            // the six history rows, 22 pixels each, from the top of the panel
            let rows: Vec<usize> =
                (0..6).map(|row| count(&c, Rect::new(0, panel.y0 + 4 + row * 22, w as i32, 22), TEXT_ERROR)).collect();
            (count(&c, panel, TEXT_ERROR), rows)
        };
        // wide enough for one row: the row just above the prompt
        let (whole, rows) = red(1000);
        assert!(whole > 500);
        assert_eq!(rows[..5], [0; 5]);
        assert_eq!(rows[5], whole);
        // narrower windows spread the very same letters over more rows
        let (wrapped, rows) = red(700);
        assert_eq!(wrapped, whole, "not a pixel of the text is lost");
        assert_eq!(rows[..4], [0; 4]);
        assert!(rows[4] > 0 && rows[5] > 0);
        let (wrapped, rows) = red(330);
        assert_eq!(wrapped, whole);
        assert!(rows[..2] == [0; 2] && rows[2..].iter().all(|&n| n > 0), "{rows:?}");
    }

    #[test]
    fn arrowheads_show_where_the_history_goes_on() {
        let mut app = App::new(800, 600, 2);
        let panel = app.layout.panel;
        let (top, bottom) = (Rect::new(0, panel.y0, 800, 26), Rect::new(0, panel.y0 + 4 + 5 * 22, 800, 22));
        let marks = |app: &App| {
            let c = drawn(app);
            (count(&c, top, MORE_MARK), count(&c, bottom, MORE_MARK), count(&c, panel, MORE_MARK))
        };
        for i in 1..=6 {
            app.commands.info(i.to_string());
        }
        assert_eq!(marks(&app), (0, 0, 0), "six rows fit");
        app.commands.info("7");
        let (up, down, all) = marks(&app);
        assert!(up > 10 && down == 0 && all == up, "one above: {up} {down} {all}");
        app.handle(Event::PageUp);
        let (above, below, all) = marks(&app);
        assert!(above == 0 && below == up && all == below, "back at the first row: {above} {below} {all}");
        for i in 8..=20 {
            app.commands.info(i.to_string());
        }
        app.handle(Event::PageUp);
        let (above, below, all) = marks(&app);
        assert!(above == up && below == up && all == 2 * up, "in the middle: {above} {below} {all}");
    }

    #[test]
    fn list_marks_the_object_under_the_mouse_and_the_one_it_listed() {
        let mut app = app_at_4px();
        let area = app.layout.drawing;
        typed(&mut app, "circle 50.125,30.125 20");
        typed(&mut app, "line 100.125,10.125 150.125,10.125");
        typed(&mut app, "");
        // the mouse on the line, outside list: nothing is marked
        app.handle(Event::MouseMove { x: 500, y: 437 });
        assert_eq!(count(&drawn(&app), area, MARKED), 0);
        typed(&mut app, "list");
        let over_line = drawn(&app);
        // 200 pixels long (2 wide: one row of the full colour between two
        // fainter ones), less the 41 the crosshair covers
        let marked = count(&over_line, area, MARKED);
        assert!((155..=165).contains(&marked), "{marked}");
        assert_eq!(over_line.get(450, 437), MARKED);
        assert_eq!(over_line.get(280, 357), ENTITY, "the circle is not marked");
        // 8 pixels away still picks; 12 does not
        app.handle(Event::MouseMove { x: 500, y: 429 });
        assert!(count(&drawn(&app), area, MARKED) >= 195);
        app.handle(Event::MouseMove { x: 500, y: 425 });
        assert_eq!(count(&drawn(&app), area, MARKED), 0);
        // click the circle: it stays marked wherever the mouse goes next
        app.handle(Event::MouseMove { x: 280, y: 357 });
        app.handle(Event::MouseDown { button: Button::Left, x: 280, y: 357 });
        app.handle(Event::MouseMove { x: 700, y: 100 });
        let listed = drawn(&app);
        assert_eq!(listed.get(120, 357), MARKED);
        assert_eq!(listed.get(200, 277), MARKED);
        assert_eq!(listed.get(450, 437), ENTITY);
        // ending the command takes the marks away
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), area, MARKED), 0);
    }

    #[test]
    fn status_bar_counts_objects() {
        let mut app = App::new(800, 600, 2);
        assert_eq!(status_summary(&app), "0 objects   grid 10   zoom 4 px/unit");
        typed(&mut app, "circle 0,0 5");
        assert_eq!(status_summary(&app), "1 object   grid 10   zoom 4 px/unit");
        // four separate lines are four objects; the same outline as a polyline is one
        typed(&mut app, "line 0,0 10,0 10,10 0,10 close");
        assert_eq!(status_summary(&app), "5 objects   grid 10   zoom 4 px/unit");
        typed(&mut app, "polyline 0,0 10,0 a 10,10 l 0,10 a close");
        assert_eq!(status_summary(&app), "6 objects   grid 10   zoom 4 px/unit");
    }

    #[test]
    fn a_narrow_status_bar_keeps_the_readout_and_drops_the_rest() {
        let dim = |w: usize| {
            let mut app = App::new(w, 400, 2);
            app.handle(Event::MouseMove { x: 10, y: 10 });
            count(&drawn(&app), app.layout.status, TEXT_STATUS_DIM)
        };
        assert!(dim(800) > 100);
        assert_eq!(dim(400), 0);
    }

    #[test]
    fn long_text_is_cut_to_fit() {
        assert_eq!(tail("abcdef", 36, 2), "def");
        assert_eq!(tail("abc", 100, 2), "abc");
        assert_eq!(tail("abc", 0, 2), "");
        assert_eq!(tail("abc", -50, 2), "");
        assert_eq!(head("abcdef", 36, 2), "abc");
        assert_eq!(head("abc", 100, 2), "abc");
        assert_eq!(head("abc", -5, 2), "");
        let mut app = App::new(300, 400, 2);
        app.handle(Event::Text("x".repeat(500)));
        typed(&mut app, "");
        app.handle(Event::Text("y".repeat(500)));
        drawn(&app); // must not panic or run off the picture
    }

    #[test]
    fn any_window_size_can_be_drawn() {
        for (w, h) in [(1, 1), (40, 30), (200, 100), (2000, 1200)] {
            let mut app = App::new(w, h, 2);
            app.handle(Event::MouseMove { x: 0, y: 0 });
            let mut c = Canvas::new(w, h);
            render(&app, &mut c);
        }
    }
}
