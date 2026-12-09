//! Draws the whole window into a canvas: grid, axes, drawing, rubber band,
//! crosshair, command panel and status bar.

use crate::app::{App, LOG_LINES, SelectionBox};
use crate::canvas::{Canvas, Dash, Rect, mix, text_width};
use crate::commands::LogKind;
use crate::drawing::Entity;
use crate::font;
use crate::geom::{Point, fmt_exact, fmt_num, fmt_sig};
use crate::snap::Mode;
use crate::track::By;
use crate::view::{MIN_GRID_PX, View, grid_value};

pub const BACKGROUND: u32 = 0x15181c;
pub const GRID: u32 = 0x3a424c;
pub const AXIS_X: u32 = 0xa04848;
pub const AXIS_Y: u32 = 0x4a9a58;
pub const ENTITY: u32 = 0xf0f0f0;
pub const PREVIEW: u32 = 0xf2c14e;
/// The object `list` described last, the one a click would pick, and those
/// the selection box being dragged would take.
pub const MARKED: u32 = 0x39d0ff;
/// The objects selected.
pub const SELECTED: u32 = 0xff9838;
/// A selection window, which takes what is wholly inside it: its edge, and
/// thinly over what it covers.
pub const WINDOW_BOX: u32 = 0x5b9dff;
/// A crossing box, which takes whatever it touches: its dashed edge, and
/// thinly over what it covers.
pub const CROSSING_BOX: u32 = 0x8fdc5a;
/// How much of a selection box's colour lies over what it covers.
pub const BOX_TINT: f64 = 0.14;
pub const CROSSHAIR: u32 = 0xc8d0d8;
/// The marker on the point an object snap will give, and its name.
pub const SNAP: u32 = 0xff6ad5;
/// The polar guide with its angle, and the dot on the grid point a click
/// would go to.
pub const GUIDE: u32 = 0x58e0a8;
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
        Entity::Arc { center, radius, start, end, .. } => {
            c.arc(screen(*center), radius * view.scale, Some((*start, *end)), width, color, dash);
        }
        Entity::Polyline { .. } => {
            for side in entity.sides() {
                draw_entity(c, view, area, &side, width, color, dash);
            }
        }
    }
}

/// Half the width and height of a snap marker, in pixels.
pub fn marker_half(scale: i32) -> f64 {
    5.0 * scale as f64
}

/// The marker for a snap of kind `mode` around `at`, the snapped point in
/// continuous pixels. Each kind has a shape of its own: a square for an
/// end, a triangle for a middle, a circle for a centre, a cross for an
/// intersection, a square corner for a perpendicular, a circle under a line
/// for a tangent and an hourglass for nearest.
fn draw_marker(c: &mut Canvas, at: (f64, f64), mode: Mode, scale: i32) {
    let h = marker_half(scale);
    let width = scale as f64;
    // Centred on the middle of the pixel the point falls in, so that level
    // and upright strokes come out even on both sides.
    let (x, y) = (at.0.floor() + 0.5, at.1.floor() + 0.5);
    let strokes: &[[f64; 4]] = match mode {
        Mode::End => &[[-1.0, -1.0, 1.0, -1.0], [1.0, -1.0, 1.0, 1.0], [1.0, 1.0, -1.0, 1.0], [-1.0, 1.0, -1.0, -1.0]],
        Mode::Mid => &[[-1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 0.0, -1.0], [0.0, -1.0, -1.0, 1.0]],
        Mode::Center => &[],
        Mode::Intersection => &[[-1.0, -1.0, 1.0, 1.0], [-1.0, 1.0, 1.0, -1.0]],
        Mode::Perpendicular => &[[-1.0, -1.0, -1.0, 1.0], [-1.0, 1.0, 1.0, 1.0], [-1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        Mode::Tangent => &[[-1.0, -1.0, 1.0, -1.0]],
        Mode::Nearest => &[[-1.0, -1.0, 1.0, -1.0], [1.0, -1.0, -1.0, 1.0], [-1.0, 1.0, 1.0, 1.0], [1.0, 1.0, -1.0, -1.0]],
    };
    for s in strokes {
        c.line((x + s[0] * h, y + s[1] * h), (x + s[2] * h, y + s[3] * h), width, SNAP, None);
    }
    match mode {
        Mode::Center => c.arc((x, y), h, None, width, SNAP, None),
        // The circle hangs from the middle of the line across the top.
        Mode::Tangent => c.arc((x, y - 0.1 * h), 0.9 * h, None, width, SNAP, None),
        _ => {}
    }
}

/// Text beside the point at `at` (continuous pixels), `gap` pixels below
/// and to the right of it, or on the other side where it would run off the
/// drawing area.
fn draw_label(c: &mut Canvas, area: Rect, at: (f64, f64), gap: i32, text: &str, color: u32, scale: i32) {
    let (x, y) = (pixel(at.0), pixel(at.1));
    let (w, h) = (text_width(text, scale), font::GLYPH_H as i32 * scale);
    let left = if x + gap + w <= area.x1 { x + gap } else { x - gap - w };
    let top = if y + gap + h <= area.y1 { y + gap - h / 2 } else { y - gap - h / 2 };
    c.text(left, top, text, color, scale);
}

/// The marker and, beside it, the name of the snap.
fn draw_snap(c: &mut Canvas, area: Rect, at: (f64, f64), mode: Mode, scale: i32) {
    draw_marker(c, at, mode, scale);
    draw_label(c, area, at, marker_half(scale) as i32 + 3 * scale, mode.name(), SNAP, scale);
}

/// What a selection box is called beside the mouse.
pub fn box_label(span: &SelectionBox) -> &'static str {
    match (span.crossing, span.remove) {
        (false, false) => "window",
        (true, false) => "crossing",
        (false, true) => "window, dropping",
        (true, true) => "crossing, dropping",
    }
}

/// A selection box: a window with a solid edge, a crossing box with a
/// dashed one, each thinly filled with its colour and named at the corner
/// the mouse is on.
fn draw_selection_box(c: &mut Canvas, view: &View, area: Rect, span: &SelectionBox, scale: i32) {
    let screen = |p: Point| {
        let (x, y) = view.to_screen(p);
        (area.x0 as f64 + x, area.y0 as f64 + y)
    };
    let (from, to) = (screen(span.from), screen(span.to));
    let (color, dash) =
        if span.crossing { (CROSSING_BOX, Some(Dash { on: 6.0, off: 4.0 })) } else { (WINDOW_BOX, None) };
    let (x0, x1) = (pixel(from.0.min(to.0)), pixel(from.0.max(to.0)));
    let (y0, y1) = (pixel(from.1.min(to.1)), pixel(from.1.max(to.1)));
    c.tint_rect(Rect { x0, y0, x1: x1 + 1, y1: y1 + 1 }, color, BOX_TINT);
    let corners = [from, (to.0, from.1), to, (from.0, to.1)];
    for i in 0..4 {
        c.line(corners[i], corners[(i + 1) % 4], 1.0, color, dash);
    }
    draw_label(c, area, to, 8 * scale, box_label(span), color, scale);
}

/// The angle of a polar guide as its label shows it: `45°`, `22.5°`.
pub fn guide_label(deg: f64) -> String {
    format!("{}\u{b0}", fmt_exact(deg))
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
    // The box goes under what is selected and what it would take, so that
    // those keep their own colours inside it.
    if let Some(span) = app.selection_box() {
        draw_selection_box(c, view, area, &span, app.layout.scale);
    }
    for entity in app.commands.selection().iter().filter_map(|&index| app.drawing.entities.get(index)) {
        draw_entity(c, view, area, entity, 2.0, SELECTED, None);
    }
    for index in app.marked() {
        draw_entity(c, view, area, &app.drawing.entities[index], 2.0, MARKED, None);
    }
    // What a click would cut off is marked; what it would add is dashed,
    // like anything else a click would draw.
    match app.piece() {
        Some((piece, false)) => draw_entity(c, view, area, &piece, 2.0, MARKED, None),
        Some((piece, true)) => draw_entity(c, view, area, &piece, 1.0, PREVIEW, Some(Dash { on: 6.0, off: 4.0 })),
        None => {}
    }

    if let (Some((mx, my)), Some(aim)) = (app.mouse_in_drawing(), app.aim()) {
        let s = app.layout.scale;
        let screen = |p: Point| {
            let (x, y) = view.to_screen(p);
            (area.x0 as f64 + x, area.y0 as f64 + y)
        };
        let m = (area.x0 as f64 + mx, area.y0 as f64 + my);
        // The polar guide the mouse is near: a short-dashed line from the last
        // point of the command out past the edge of the view.
        if let (By::Polar(deg), Some(from)) = (aim.by, app.commands.anchor()) {
            let far = from.dist(view.center) + (view.w + view.h) / view.scale;
            c.line(screen(from), screen(from.polar(far, deg)), 1.0, GUIDE, Some(Dash { on: 4.0, off: 4.0 }));
        }
        // The rubber band goes to the point a click would give, which is
        // not the mouse when a snap, ortho, a guide or the grid has a say.
        let carried = app.commands.carried(aim.point, &app.drawing);
        for shape in app.commands.preview(aim.point).iter().chain(&carried) {
            draw_entity(c, view, area, shape, 1.0, PREVIEW, Some(Dash { on: 6.0, off: 4.0 }));
        }
        let arm = 10 * s;
        let (x, y) = (pixel(m.0), pixel(m.1));
        c.hline(x - arm, x + arm + 1, y, CROSSHAIR);
        c.vline(x, y - arm, y + arm + 1, CROSSHAIR);
        let at = screen(aim.point);
        match aim.by {
            By::Object(mode) => draw_snap(c, area, at, mode, s),
            By::Polar(deg) => {
                // A small cross on the point, and the angle of the guide.
                let (px, py, arm) = (at.0.floor() + 0.5, at.1.floor() + 0.5, 4.0 * s as f64);
                c.line((px - arm, py - arm), (px + arm, py + arm), s as f64, GUIDE, None);
                c.line((px - arm, py + arm), (px + arm, py - arm), s as f64, GUIDE, None);
                draw_label(c, area, at, 8 * s, &guide_label(deg), GUIDE, s);
            }
            // A dot on the grid point.
            By::Grid => c.fill_rect(Rect::new(pixel(at.0) - s, pixel(at.1) - s, 2 * s + 1, 2 * s + 1), GUIDE),
            By::Ortho(_) | By::Mouse => {}
        }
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
    let mut after_prompt = c.text(left, row_top + s, prompt, TEXT_PROMPT, s) + font::ADVANCE as i32 * s;
    // A snap typed for the next point stays in sight until the point is given.
    if let Some(snap) = app.commands.armed() {
        after_prompt = c.text(after_prompt, row_top + s, snap, SNAP, s) + font::ADVANCE as i32 * s;
    }
    // Leave room for the caret; a long entry shows its end.
    let room = panel.x1 - l.pad - after_prompt - font::ADVANCE as i32 * s;
    let caret = c.text(after_prompt, row_top + s, tail(&app.input, room, s), TEXT_INPUT, s);
    c.fill_rect(Rect::new(caret, row_top + s, s, font::GLYPH_H as i32 * s), TEXT_INPUT);
    c.clear_clip();
}

/// The coordinate readout: the point a click would give (where an object
/// snap, ortho, a polar guide or the snap grid puts it, otherwise the one
/// under the mouse) and,
/// while a command has a point to measure from, how far and in what
/// direction that is from it.
pub fn readout(app: &App) -> String {
    let Some(mouse) = app.mouse_world() else {
        return "X ---  Y ---".to_string();
    };
    let p = app.aim().map_or(mouse, |aim| aim.point);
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

/// The aids that are not as a new drawing has them: object snaps off, grid
/// snap with its spacing, ortho, polar tracking with its step.
pub fn status_flags(app: &App) -> String {
    let c = &app.commands;
    let mut flags: Vec<String> = Vec::new();
    if !c.osnap_on {
        flags.push("osnap off".to_string());
    }
    if c.grid_snap {
        flags.push(match c.grid_step {
            Some(step) => format!("snap {}", fmt_exact(step.size())),
            None => "snap grid".to_string(),
        });
    }
    if c.ortho {
        flags.push("ortho".to_string());
    }
    if c.polar {
        flags.push(format!("polar {}", guide_label(c.polar_step.size())));
    }
    flags.join("   ")
}

/// The right-hand end of the status bar: how many objects the drawing has
/// (a polyline counts once), the grid spacing, the zoom and the aids that
/// are switched from how they start.
pub fn status_summary(app: &App) -> String {
    let count = app.drawing.entities.len();
    let flags = status_flags(app);
    let selected = match app.commands.selection().len() {
        0 => String::new(),
        n => format!(" ({n} selected)"),
    };
    format!(
        "{count} {}{selected}   grid {}   zoom {} px/unit{}{flags}",
        if count == 1 { "object" } else { "objects" },
        grid_label(&app.view),
        fmt_sig(app.view.scale, 4),
        if flags.is_empty() { "" } else { "   " },
    )
}

fn draw_status(c: &mut Canvas, app: &App) {
    let l = app.layout;
    let (bar, s) = (l.status, l.scale);
    c.set_clip(bar);
    c.fill_rect(bar, STATUS);
    let y = bar.y0 + l.pad / 2 + s;
    let left = readout(app);
    // In a narrow window the readout comes first; then the aids that are
    // switched, which change what a click does; then the rest.
    for right in [status_summary(app), status_flags(app)] {
        let right_x = bar.x1 - l.pad - text_width(&right, s);
        if bar.x0 + l.pad + text_width(&left, s) + 2 * l.pad <= right_x {
            c.text(right_x, y, &right, TEXT_STATUS_DIM, s);
            break;
        }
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
        app.handle(Event::MouseDown { button: Button::Left, x: 400, y: 238, shift: false });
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
        app.handle(Event::MouseDown { button: Button::Left, x: 300, y: 200, shift: false });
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
        // the mouse on the line while a point is asked for: nothing is marked
        typed(&mut app, "circle");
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
        app.handle(Event::MouseDown { button: Button::Left, x: 280, y: 357, shift: false });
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

    /// A level line, a circle, and an upright line crossed by a level one,
    /// all on pixel centres: ends at pixels 200,357 and 360,357 and the
    /// middle between them at 280,357; the centre at 200,197, radius 40
    /// pixels; the crossing at 600,357.
    fn snap_scene() -> App {
        let mut app = app_at_4px();
        typed(&mut app, "line 50.125,30.125 90.125,30.125");
        app.handle(Event::Enter);
        typed(&mut app, "circle 50.125,70.125 10");
        typed(&mut app, "line 150.125,20.125 150.125,60.125");
        app.handle(Event::Enter);
        typed(&mut app, "line 130.125,30.125 160.125,30.125");
        app.handle(Event::Enter);
        app
    }

    /// The pixels of exactly the marker colour within 12 pixels of `(x, y)`,
    /// as offsets from it. The name beside the marker starts further out.
    fn marker(c: &Canvas, x: i32, y: i32) -> Vec<(i32, i32)> {
        let mut found = Vec::new();
        for dy in -12..=12 {
            for dx in -12..=12 {
                if c.get(x + dx, y + dy) == SNAP {
                    found.push((dx, dy));
                }
            }
        }
        found
    }

    #[test]
    fn each_snap_shows_a_marker_of_its_own_on_the_snapped_point() {
        // What is typed after the scene is drawn, where the mouse then is, the snap expected, the pixel
        // its point is on, and pixels that only this marker's level and upright strokes or circle light.
        let cases: [(&str, (i32, i32), Mode, (i32, i32), &[(i32, i32)]); 7] = [
            ("line", (204, 361), Mode::End, (200, 357), &[(-10, 0), (10, 0), (0, -10), (0, 10), (-10, -10), (10, 10)]),
            ("line", (283, 360), Mode::Mid, (280, 357), &[(0, 10), (-10, 10), (10, 10)]),
            ("line", (203, 199), Mode::Center, (200, 197), &[(10, 0), (-10, 0), (0, -10), (0, 10)]),
            ("line", (603, 354), Mode::Intersection, (600, 357), &[(0, 0), (5, 5), (-5, 5), (5, -5), (-5, -5)]),
            ("line 60.125,50.125 per", (250, 359), Mode::Perpendicular, (240, 357), &[(-10, -10), (-10, 0), (-10, 10), (0, 10), (10, 10), (-5, 0), (0, 5)]),
            ("line 60.125,90.125 tan", (238, 199), Mode::Tangent, (240, 197), &[(-10, -10), (0, -10), (10, -10), (0, 8)]),
            ("line nea", (300, 355), Mode::Nearest, (300, 357), &[(-10, -10), (0, -10), (10, -10), (-10, 10), (0, 10), (10, 10), (0, 0)]),
        ];
        let mut shapes: Vec<Vec<(i32, i32)>> = Vec::new();
        for (command, mouse, mode, at, lit) in cases {
            let mut app = snap_scene();
            let area = app.layout.drawing;
            // with no command asking for a point there is no marker, wherever the mouse is
            app.handle(Event::MouseMove { x: mouse.0, y: mouse.1 });
            assert_eq!(count(&drawn(&app), area, SNAP), 0, "{mode:?}");
            typed(&mut app, command);
            let snap = app.snap().unwrap_or_else(|| panic!("no snap for {mode:?}"));
            assert_eq!(snap.mode, mode);
            // the snapped point is the middle of the pixel the marker is centred on
            assert_eq!(app.view.to_screen(snap.point), (at.0 as f64 + 0.5, at.1 as f64 + 0.5), "{mode:?}");
            let c = drawn(&app);
            let shape = marker(&c, at.0, at.1);
            for offset in lit {
                assert!(shape.contains(offset), "{mode:?} marker has nothing at {offset:?}: {shape:?}");
            }
            assert!(shape.iter().all(|&(dx, dy)| dx.abs() <= 11 && dy.abs() <= 11), "{mode:?} marker is too big: {shape:?}");
            // its name is beside it, below and to the right
            let name = Rect::new(at.0 + 16, at.1 + 7, 3 * 12, 18);
            assert!(count(&c, name, SNAP) > 40, "{mode:?} is not named");
            assert_eq!(count(&c, area, SNAP), shape.len() + count(&c, name, SNAP), "{mode:?}: marker colour elsewhere");
            // out of reach of everything the marker goes
            app.handle(Event::MouseMove { x: 700, y: 100 });
            assert_eq!(app.snap(), None);
            assert_eq!(count(&drawn(&app), area, SNAP), 0, "{mode:?}");
            shapes.push(shape);
        }
        for (i, a) in shapes.iter().enumerate() {
            for b in &shapes[i + 1..] {
                assert_ne!(a, b, "two snaps share a marker");
            }
        }
    }

    #[test]
    fn the_name_of_a_snap_keeps_inside_the_drawing_area() {
        // an end 8 pixels from the right edge and 6 from the bottom of the 800 x 478 drawing area
        let mut app = app_at_4px();
        typed(&mut app, "line 150.125,20.125 198.125,1.625");
        app.handle(Event::Enter);
        typed(&mut app, "line");
        app.handle(Event::MouseMove { x: 790, y: 470 });
        assert_eq!(app.snap().map(|s| app.view.to_screen(s.point)), Some((792.5, 471.5)));
        let c = drawn(&app);
        assert!(count(&c, Rect::new(792 - 16 - 36, 471 - 16 - 9, 36, 18), SNAP) > 40, "the name is above and to the left");
        assert_eq!(count(&c, app.layout.panel, SNAP), 0);
    }

    #[test]
    fn the_rubber_band_and_the_readout_go_to_the_snapped_point_not_the_mouse() {
        // The picture left of column 330: the rubber band from pixel 200,237 runs through it, and the
        // crosshair, the marker and its name, all around column 360, stay out of it.
        let left_part = |app: &App| {
            let c = drawn(app);
            let mut px = Vec::new();
            for y in 0..app.layout.drawing.y1 {
                for x in 0..330 {
                    px.push(c.get(x, y));
                }
            }
            px
        };
        let mut app = snap_scene();
        let before = left_part(&app);
        typed(&mut app, "line 50.125,60.125");
        // 4 pixels right of and above the end of the level line at pixel 360,357
        app.handle(Event::MouseMove { x: 364, y: 353 });
        assert_eq!(readout(&app), "X 90.1250  Y 30.1250    length 50.0000  angle 323.1301\u{b0}");
        let snapped = left_part(&app);
        // the same rubber band as with the mouse exactly on that end and nothing snapping
        app.commands.osnap_on = false;
        assert_eq!(readout(&app), "X 91.1250  Y 31.1250    length 50.2195  angle 324.7276\u{b0}");
        let loose = left_part(&app);
        app.handle(Event::MouseMove { x: 360, y: 357 });
        assert_eq!(readout(&app), "X 90.1250  Y 30.1250    length 50.0000  angle 323.1301\u{b0}");
        let exact = left_part(&app);
        assert!(exact.iter().zip(&before).filter(|(a, b)| a != b).count() > 150, "the rubber band is in this part");
        assert!(snapped == exact, "the rubber band does not end on the snapped point");
        assert!(loose != exact);
    }

    #[test]
    fn a_snap_typed_for_the_next_point_is_shown_after_the_prompt() {
        let mut app = snap_scene();
        let panel = app.layout.panel;
        typed(&mut app, "line");
        assert_eq!(count(&drawn(&app), panel, SNAP), 0);
        typed(&mut app, "end");
        let waiting = count(&drawn(&app), panel, SNAP);
        assert!(waiting > 80, "{waiting}");
        // the point given, it goes
        typed(&mut app, "50,30");
        assert_eq!(count(&drawn(&app), panel, SNAP), 0);
        typed(&mut app, "none");
        assert!(count(&drawn(&app), panel, SNAP) > 80);
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), panel, SNAP), 0);
    }

    #[test]
    fn the_status_bar_says_when_object_snaps_are_off() {
        let mut app = App::new(800, 600, 2);
        typed(&mut app, "osnap off");
        assert_eq!(status_summary(&app), "0 objects   grid 10   zoom 4 px/unit   osnap off");
        typed(&mut app, "osnap on");
        assert_eq!(status_summary(&app), "0 objects   grid 10   zoom 4 px/unit");
    }

    #[test]
    fn the_polar_guide_runs_from_the_last_point_past_the_mouse_with_its_angle_beside_it() {
        let mut app = app_at_4px();
        let area = app.layout.drawing;
        typed(&mut app, "polar 45");
        // the last point is the middle of pixel 200,357
        typed(&mut app, "line 50.125,30.125");
        // between guides there is none
        app.handle(Event::MouseMove { x: 400, y: 300 });
        assert_eq!(app.aim().map(|aim| aim.by), Some(By::Mouse));
        assert_eq!(count(&drawn(&app), area, GUIDE), 0);
        // 104 pixels across and 100 up: 3 pixels off the 45 degree guide, which runs through the
        // middles of the pixels up the diagonal
        app.handle(Event::MouseMove { x: 304, y: 257 });
        assert_eq!(app.aim().map(|aim| aim.by), Some(By::Polar(45.0)));
        assert!(readout(&app).ends_with("angle 45.0000\u{b0}"), "{}", readout(&app));
        let c = drawn(&app);
        // dashed from the last point on past the mouse to the top edge: beyond the cross, where no
        // rubber band covers it, each dash and gap is 5.7 pixels up the diagonal and lights 2 of them
        let on_guide = |from: i32, to: i32| (from..to).filter(|k| c.get(200 + k, 357 - k) == GUIDE).count();
        let past_the_mouse = on_guide(120, 355);
        assert!((75..=95).contains(&past_the_mouse), "{past_the_mouse} guide pixels past the mouse");
        assert!(on_guide(340, 357) > 0, "the guide reaches the edge of the drawing area");
        // the cross on the point a click would give: the foot of the mouse on the guide, 102 pixels
        // across and up, the middle of pixel 302,255
        for (dx, dy) in [(0, 0), (4, 4), (-4, 4), (4, -4), (-4, -4)] {
            assert_eq!(c.get(302 + dx, 255 + dy), GUIDE, "{dx},{dy}");
        }
        // and the angle, below and to the right of it
        let label = Rect::new(302 + 16, 255 + 7, 3 * 12, 18);
        assert!(count(&c, label, GUIDE) > 40);
        // the rubber band runs up the same diagonal to that point
        assert_ne!(c.get(250, 307), BACKGROUND);
        // nothing of it outside the drawing area, and Escape takes it away
        assert_eq!(count(&c, app.layout.panel, GUIDE) + count(&c, app.layout.status, GUIDE), 0);
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), area, GUIDE), 0);
    }

    #[test]
    fn a_level_polar_guide_and_a_step_that_is_not_whole() {
        let mut app = app_at_4px();
        typed(&mut app, "polar 22.5");
        typed(&mut app, "line 50.125,30.125");
        // 300 pixels across and 3 down: on the guide at 0 degrees, along pixel row 357
        app.handle(Event::MouseMove { x: 500, y: 360 });
        assert_eq!(app.aim(), Some(crate::track::Aim { point: Point::new(125.125, 30.125), by: By::Polar(0.0) }));
        let c = drawn(&app);
        let past_the_mouse = count(&c, Rect::new(530, 357, 270, 1), GUIDE);
        // dashes of 4 pixels with soft ends, 4 apart: 3 pixels in every 8 at full strength
        assert!((95..=107).contains(&past_the_mouse), "{past_the_mouse}");
        assert_eq!(guide_label(0.0), "0\u{b0}");
        // up at 22.5 degrees: 240 across, 99.4 up
        app.handle(Event::MouseMove { x: 440, y: 258 });
        assert_eq!(app.aim().map(|aim| aim.by), Some(By::Polar(22.5)));
        assert_eq!(guide_label(22.5), "22.5\u{b0}");
        assert!(readout(&app).ends_with("angle 22.5000\u{b0}"), "{}", readout(&app));
    }

    #[test]
    fn grid_snap_shows_a_dot_on_the_grid_point_a_click_would_go_to() {
        let mut app = app_at_4px();
        let area = app.layout.drawing;
        typed(&mut app, "snap 5");
        // nothing asking for a point: no dot
        app.handle(Event::MouseMove { x: 210, y: 350 });
        assert_eq!(count(&drawn(&app), area, GUIDE), 0);
        typed(&mut app, "line");
        // the mouse is at 52.6,32; the grid point 55,30 is on the corner of pixel 220,358
        assert_eq!(app.aim(), Some(crate::track::Aim { point: Point::new(55.0, 30.0), by: By::Grid }));
        assert_eq!(readout(&app), "X 55.0000  Y 30.0000");
        let c = drawn(&app);
        assert_eq!(count(&c, area, GUIDE), 25);
        assert_eq!(count(&c, Rect::new(218, 356, 5, 5), GUIDE), 25);
        // the rubber band of the next point starts on the grid point and ends on one
        app.handle(Event::MouseDown { button: Button::Left, x: 210, y: 350, shift: false });
        app.handle(Event::MouseMove { x: 395, y: 301 });
        assert_eq!(readout(&app), "X 100.0000  Y 45.0000    length 47.4342  angle 18.4349\u{b0}");
    }

    #[test]
    fn the_status_bar_names_the_aids_that_are_on() {
        let mut app = App::new(800, 600, 2);
        assert_eq!(status_flags(&app), "");
        typed(&mut app, "snap 2.5");
        typed(&mut app, "ortho on");
        assert_eq!(status_flags(&app), "snap 2.5   ortho");
        typed(&mut app, "polar 22.5");
        assert_eq!(status_flags(&app), "snap 2.5   polar 22.5\u{b0}");
        typed(&mut app, "osnap off");
        typed(&mut app, "snap grid");
        assert_eq!(status_summary(&app), "0 objects   grid 10   zoom 4 px/unit   osnap off   snap grid   polar 22.5\u{b0}");
        typed(&mut app, "snap off");
        typed(&mut app, "polar off");
        typed(&mut app, "osnap on");
        assert_eq!(status_summary(&app), "0 objects   grid 10   zoom 4 px/unit");

        // While a line is drawn the readout leaves no room for all of that in a window 800 wide;
        // the aids that are on are kept, since they change what a click does.
        let dim = |app: &App| count(&drawn(app), app.layout.status, TEXT_STATUS_DIM);
        typed(&mut app, "line 0,0");
        app.handle(Event::MouseMove { x: 400, y: 200 });
        assert_eq!(dim(&app), 0);
        typed(&mut app, "ortho on");
        let flags_only = dim(&app);
        assert!(flags_only > 40, "{flags_only}");
        app.handle(Event::MouseMove { x: 400, y: 500 });
        assert!(dim(&app) > 4 * flags_only, "with the readout short the whole summary is back");
    }

    /// A circle 80 pixels round pixel 200,357, a line along row 437 from
    /// column 400 to 600, and a rectangle over columns 440 to 560 and rows
    /// 237 to 317.
    fn three_shapes() -> App {
        let mut app = app_at_4px();
        typed(&mut app, "circle 50.125,30.125 20");
        typed(&mut app, "line 100.125,10.125 150.125,10.125");
        typed(&mut app, "");
        typed(&mut app, "rect 110.125,40.125 @30,20");
        app
    }

    #[test]
    fn selected_objects_are_drawn_in_a_colour_of_their_own() {
        let mut app = three_shapes();
        let area = app.layout.drawing;
        assert_eq!(count(&drawn(&app), area, SELECTED), 0);
        assert!(status_summary(&app).starts_with("3 objects   grid"));
        typed(&mut app, "select 150.125,10.125");
        typed(&mut app, "");
        let c = drawn(&app);
        assert_eq!(c.get(450, 437), SELECTED);
        assert_eq!(c.get(280, 357), ENTITY, "the circle is not selected");
        assert_eq!(c.get(500, 317), ENTITY, "nor the rectangle");
        // 200 pixels long and 2 wide: one row of the full colour between two fainter ones
        let lit = count(&c, area, SELECTED);
        assert!((195..=205).contains(&lit), "{lit}");
        assert!(status_summary(&app).starts_with("3 objects (1 selected)   grid"), "{}", status_summary(&app));
        // it stays so while another command runs
        typed(&mut app, "circle 5,5");
        assert_eq!(drawn(&app).get(450, 437), SELECTED);
        app.handle(Event::Escape);
        // with the mouse on it, it is marked as what a click would pick, like any other
        app.handle(Event::MouseMove { x: 500, y: 437 });
        assert_eq!(drawn(&app).get(450, 437), MARKED);
        app.handle(Event::MouseMove { x: 500, y: 100 });
        // Escape lets go of it
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), area, SELECTED), 0);
    }

    #[test]
    fn a_selection_box_is_drawn_while_it_is_dragged() {
        let mut app = three_shapes();
        let area = app.layout.drawing;
        let plain = drawn(&app);
        assert_eq!(count(&plain, area, WINDOW_BOX) + count(&plain, area, CROSSING_BOX), 0);

        // left to right round the rectangle: a window
        app.handle(Event::MouseMove { x: 420, y: 220 });
        app.handle(Event::MouseDown { button: Button::Left, x: 420, y: 220, shift: false });
        app.handle(Event::MouseMove { x: 580, y: 330 });
        let c = drawn(&app);
        // a solid edge (the crosshair covers the corner at the mouse) ...
        for x in 421..580 {
            assert_eq!(c.get(x, 220), WINDOW_BOX, "top edge at {x}");
        }
        for y in 221..305 {
            assert_eq!(c.get(420, y), WINDOW_BOX, "left edge at {y}");
            assert_eq!(c.get(580, y), WINDOW_BOX, "right edge at {y}");
        }
        // ... its colour thinly over what it covers, and nothing changed outside it
        for (x, y) in [(430, 230), (500, 280), (571, 325)] {
            assert_eq!(c.get(x, y), mix(plain.get(x, y), WINDOW_BOX, BOX_TINT), "{x},{y}");
            assert_ne!(c.get(x, y), plain.get(x, y));
        }
        for (x, y) in [(410, 280), (500, 210), (500, 345), (280, 357), (450, 437)] {
            assert_eq!(c.get(x, y), plain.get(x, y), "{x},{y}");
        }
        // the rectangle it would take is marked, in the full colour; the line is not
        assert_eq!(c.get(500, 237), MARKED);
        assert_eq!(c.get(440, 280), MARKED);
        assert_eq!(c.get(450, 437), ENTITY);
        // its name below and to the right of the mouse
        assert_eq!(box_label(&app.selection_box().unwrap()), "window");
        let named = count(&c, Rect::new(590, 335, 90, 30), WINDOW_BOX);
        assert!(named > 60, "{named}");
        // let go: the box is gone and the rectangle is selected
        app.handle(Event::MouseUp { button: Button::Left });
        let c = drawn(&app);
        assert_eq!(count(&c, area, WINDOW_BOX), 0);
        assert_eq!(c.get(500, 237), SELECTED);

        // right to left over the line: a crossing box, with a dashed edge
        app.handle(Event::MouseMove { x: 650, y: 400 });
        app.handle(Event::MouseDown { button: Button::Left, x: 650, y: 400, shift: true });
        app.handle(Event::MouseMove { x: 350, y: 460 });
        let c = drawn(&app);
        let edge = count(&c, Rect::new(380, 400, 260, 1), CROSSING_BOX);
        assert!((130..=180).contains(&edge), "{edge} of 260 pixels of a dashed edge");
        assert_eq!(count(&c, area, WINDOW_BOX), 0);
        assert_eq!(c.get(500, 420), mix(plain.get(500, 420), CROSSING_BOX, BOX_TINT));
        assert_eq!(c.get(500, 437), MARKED, "the line it touches");
        assert_eq!(c.get(500, 237), SELECTED, "what is selected stays so");
        assert_eq!(box_label(&app.selection_box().unwrap()), "crossing, dropping");
        // Escape takes the box away
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), area, CROSSING_BOX), 0);
    }

    #[test]
    fn move_shows_the_selection_where_a_click_would_put_it() {
        let mut app = three_shapes();
        let area = app.layout.drawing;
        typed(&mut app, "select 150.125,10.125");
        typed(&mut app, "move");
        app.handle(Event::MouseMove { x: 300, y: 137 });
        assert_eq!(count(&drawn(&app), area, PREVIEW), 0, "nothing to show before the base point");
        // from the left end of the line: with the mouse at pixel 300,137 the line would lie along
        // row 137 from column 300 to 500
        typed(&mut app, "100.125,10.125");
        let c = drawn(&app);
        let ghost = count(&c, Rect::new(325, 137, 170, 1), PREVIEW);
        assert!((85..=120).contains(&ghost), "{ghost} of 170 pixels of a dashed line");
        // and the rubber band from the base point to the mouse
        let band = count(&c, Rect::new(305, 145, 90, 290), PREVIEW);
        assert!(band > 30, "{band}");
        // the line itself is still where it was, selected
        assert_eq!(c.get(450, 437), SELECTED);
        assert_eq!(readout(&app), "X 75.1250  Y 85.1250    length 79.0569  angle 108.4349\u{b0}");
        // the click moves it there
        app.handle(Event::MouseDown { button: Button::Left, x: 300, y: 137, shift: false });
        app.handle(Event::MouseMove { x: 300, y: 300 });
        let c = drawn(&app);
        assert_eq!(count(&c, area, PREVIEW), 0);
        assert_eq!(c.get(450, 137), SELECTED);
        assert!(c.get(450, 437) != SELECTED && c.get(450, 437) != ENTITY, "nothing is left where it was");
    }

    #[test]
    fn trim_marks_the_piece_a_click_would_cut_off_and_extend_dashes_what_it_would_add() {
        let mut app = three_shapes();
        let area = app.layout.drawing;
        // a line down column 500, through the rectangle (rows 237 to 317) and across the level
        // line (row 437); the rectangle and the level line are the boundaries
        typed(&mut app, "line 125.125,70.125 125.125,0.125");
        typed(&mut app, "");
        typed(&mut app, "select 110.125,50 150.125,10.125");
        typed(&mut app, "trim");
        // the mouse beside the part inside the rectangle: that part is marked, two pixels wide,
        // and the parts above and below are as they were
        app.handle(Event::MouseMove { x: 503, y: 280 });
        let c = drawn(&app);
        assert_eq!(c.get(500, 250), MARKED);
        assert_eq!(c.get(500, 220), ENTITY);
        assert_eq!(c.get(500, 380), ENTITY);
        let lit = count(&c, Rect::new(480, 180, 40, 290), MARKED);
        assert!((72..=84).contains(&lit), "{lit} marked pixels on a piece 80 long, less where the crosshair lies over it");
        assert_eq!(count(&c, area, MARKED), lit, "nothing else is marked");
        assert_eq!(count(&c, area, PREVIEW), 0);
        // further down, the tail below the level line
        app.handle(Event::MouseMove { x: 497, y: 460 });
        let c = drawn(&app);
        assert_eq!((c.get(500, 445), c.get(500, 280)), (MARKED, ENTITY));
        // over a boundary that nothing crosses between its ends, and over nothing, nothing is marked
        app.handle(Event::MouseMove { x: 420, y: 437 });
        assert_eq!(count(&drawn(&app), area, MARKED), 0);
        app.handle(Event::MouseMove { x: 300, y: 100 });
        assert_eq!(count(&drawn(&app), area, MARKED), 0);
        // the click cuts off what was marked
        app.handle(Event::MouseDown { button: Button::Left, x: 503, y: 280, shift: false });
        app.handle(Event::MouseMove { x: 300, y: 100 });
        let c = drawn(&app);
        assert!(c.get(500, 280) != ENTITY && c.get(500, 280) != MARKED, "the piece is gone");
        assert_eq!((c.get(500, 220), c.get(500, 380)), (ENTITY, ENTITY));

        // extend: a stub along column 560 between the rectangle and the level line, rows 357 to
        // 397; near its upper end, the 40 pixels up to the rectangle are dashed like a rubber band
        typed(&mut app, "");
        typed(&mut app, "line 140.125,20.125 140.125,30.125");
        typed(&mut app, "");
        typed(&mut app, "extend");
        app.handle(Event::MouseMove { x: 563, y: 362 });
        let c = drawn(&app);
        let dashed = count(&c, Rect::new(560, 318, 1, 39), PREVIEW);
        assert!((20..=28).contains(&dashed), "{dashed} of 39 pixels of a dashed line");
        assert_eq!(count(&c, area, PREVIEW), dashed);
        assert_eq!(count(&c, area, MARKED), 0);
        assert_eq!(c.get(560, 380), ENTITY, "the stub itself is as it was");
        // near its lower end, the 40 pixels down to the level line
        app.handle(Event::MouseMove { x: 563, y: 392 });
        let c = drawn(&app);
        assert_eq!(count(&c, Rect::new(560, 318, 1, 39), PREVIEW), 0);
        assert!((20..=28).contains(&count(&c, Rect::new(560, 398, 1, 39), PREVIEW)));
        // the mouse leaves: nothing is shown
        app.handle(Event::MouseLeave);
        assert_eq!(count(&drawn(&app), area, PREVIEW), 0);
    }
}
