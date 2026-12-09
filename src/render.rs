//! Draws the whole window into a canvas: grid, axes, drawing, rubber band,
//! crosshair, layer panel, command panel and status bar.

use crate::app::{App, LOG_LINES, SelectionBox};
use crate::canvas::{Canvas, Dash, Rect, mix, text_width};
use crate::commands::LogKind;
use crate::dimstyle::{Form, Style, Unit};
use crate::drawing::{Entity, Vertex};
use crate::font;
use crate::geom::{Point, fmt_exact, fmt_num, fmt_sig};
use crate::hatch::{self, Fill, Scan};
use crate::linetype::LineType;
use crate::props::{BYLAYER, Prop, Summary, VARIES};
use crate::snap::Mode;
use crate::track::By;
use crate::view::{MIN_GRID_PX, View, grid_value};

pub const BACKGROUND: u32 = 0x15181c;
pub const GRID: u32 = 0x3a424c;
pub const AXIS_X: u32 = 0xa04848;
pub const AXIS_Y: u32 = 0x4a9a58;
/// What layer `0` and every new layer is drawn in.
#[cfg(test)]
pub const ENTITY: u32 = crate::layer::WHITE;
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
/// A gap in an outline that `hatch` was asked to fill: the ring round it
/// and the line across it.
pub const GAP: u32 = 0xff4040;
/// The least radius of the ring round a gap, in pixels at a UI scale of 1.
pub const GAP_RING: f64 = 14.0;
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
/// In the layer panel: the lamp of a layer that is on, the snowflake of one
/// that is frozen, the padlock of one that is locked, and each of the
/// three when it is not.
pub const LAMP_ON: u32 = 0xffd84a;
pub const FROZEN: u32 = 0x7fd4ff;
pub const LOCKED: u32 = 0xffa040;
pub const ICON_UNSET: u32 = 0x4a5460;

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

/// How an outline is broken into dashes.
#[derive(Clone, Copy)]
enum Broken {
    No,
    /// The same dashes on whatever is drawn, begun again on each side of a
    /// polyline: the rubber band, and anything else a click would make.
    Evenly(Dash),
    /// As this line type breaks a line this many pixels wide, with its
    /// pattern this many times its size in drawing units: fitted to each
    /// object, and run on through the corners of a polyline.
    As(LineType, f64, f64),
}

/// A line, a circle or an arc with the dashes given.
fn draw_stroke(c: &mut Canvas, view: &View, area: Rect, shape: &Entity, width: f64, color: u32, dash: Option<Dash>) {
    let screen = |p: Point| {
        let (x, y) = view.to_screen(p);
        (area.x0 as f64 + x, area.y0 as f64 + y)
    };
    match shape {
        Entity::Line { a, b } => c.line(screen(*a), screen(*b), width, color, dash),
        Entity::Circle { center, radius } => {
            c.arc(screen(*center), radius * view.scale, None, width, color, dash);
        }
        Entity::Arc { center, radius, start, end, .. } => {
            c.arc(screen(*center), radius * view.scale, Some((*start, *end)), width, color, dash);
        }
        Entity::Polyline { .. }
        | Entity::Dimension { .. }
        | Entity::Radial { .. }
        | Entity::Angular { .. }
        | Entity::Text { .. }
        | Entity::Hatch { .. }
        | Entity::Leader { .. }
        | Entity::Insert { .. } => {}
    }
}

/// The area inside the outlines filled in, a row of pixels at a time: a
/// pixel is filled when its middle is in the area. With `alpha` under 1
/// the colour is laid over what is there, thinly.
fn fill_area(c: &mut Canvas, view: &View, area: Rect, loops: &[Vec<Vertex>], color: u32, alpha: f64) {
    let scan = Scan::of(loops, Point::ORIGIN, 0.0);
    if scan.high < scan.low {
        return;
    }
    let top = (view.to_screen(Point::new(0.0, scan.high)).1.floor() as i32).max(0);
    let bottom = (view.to_screen(Point::new(0.0, scan.low)).1.ceil() as i32).min(area.h());
    for row in top..bottom {
        let y = view.to_world(0.0, row as f64 + 0.5).y;
        for pair in scan.cross(y).chunks_exact(2) {
            let (from, to) = (view.to_screen(Point::new(pair[0], y)).0, view.to_screen(Point::new(pair[1], y)).0);
            let (first, last) = ((from - 0.5).ceil().max(0.0) as i32, ((to - 0.5).floor().min(area.w() as f64)) as i32);
            if last >= first {
                let span = Rect { x0: area.x0 + first, y0: area.y0 + row, x1: area.x0 + last + 1, y1: area.y0 + row + 1 };
                if alpha < 1.0 { c.tint_rect(span, color, alpha) } else { c.fill_rect(span, color) }
            }
        }
    }
}

fn draw_entity(c: &mut Canvas, view: &View, area: Rect, entity: &Entity, width: f64, color: u32, broken: Broken) {
    // The dashes for the whole of an object: its length in the drawing
    // decides how a line type is fitted to it, and the zoom only how long
    // the dashes then are on the screen.
    let dash = match broken {
        Broken::No => None,
        Broken::Evenly(dash) => Some(dash),
        Broken::As(kind, wide, scale) => kind.on_screen(entity.length(), entity.comes_round(), scale, view.scale, wide),
    };
    match entity {
        Entity::Line { .. } | Entity::Arc { .. } | Entity::Circle { .. } => draw_stroke(c, view, area, entity, width, color, dash),
        Entity::Polyline { verts, .. } => {
            let fitted = matches!(broken, Broken::As(..));
            // How far along the outline, in pixels, the side being drawn begins.
            let mut run = 0.0;
            for (side, from) in entity.sides().iter().zip(verts) {
                // A side takes the pattern up where the one before left it.
                // An arc is drawn counterclockwise: one the outline goes
                // round the other way has the pattern laid from its far end.
                let here = dash.map(|d| if fitted { d.from(d.phase + run).backwards(from.bulge < 0.0) } else { d });
                draw_stroke(c, view, area, side, width, color, here);
                run += side.length() * view.scale;
            }
        }
        // A dimension, a leader or a text is drawn whole whatever its
        // layer's line type is: dashes would break up its characters. What
        // a click would make is dashed like the rest of the rubber band.
        Entity::Dimension { .. } | Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Leader { .. } => {
            let dash = match broken {
                Broken::Evenly(dash) => Some(dash),
                _ => None,
            };
            for (from, to) in entity.strokes().unwrap_or_default() {
                draw_stroke(c, view, area, &Entity::Line { a: from, b: to }, width, color, dash);
            }
        }
        // A hatch is its area filled in, or the lines it is ruled with,
        // whole like the strokes of a dimension. As something a click
        // would make it is the outline of its area, dashed.
        Entity::Hatch { loops, fill, .. } => match (broken, fill) {
            (Broken::Evenly(dash), _) => {
                for side in hatch::sides(loops) {
                    draw_stroke(c, view, area, &side, width, color, Some(dash));
                }
            }
            (_, Fill::Solid) => fill_area(c, view, area, loops, color, 1.0),
            (_, Fill::Lines { .. }) => {
                for (from, to) in entity.strokes().unwrap_or_default() {
                    draw_stroke(c, view, area, &Entity::Line { a: from, b: to }, width, color, None);
                }
            }
        },
        // An inserted block is its parts where it puts them, all drawn
        // alike here: this is how one that a click would make is drawn.
        // One in the drawing is drawn part by part (`draw_parts`), each
        // as its layer has it.
        Entity::Insert { .. } => {
            for part in entity.placed() {
                draw_entity(c, view, area, &part.entity, width, color, broken);
            }
        }
    }
}

/// An object in the colour of what is selected or marked, over the
/// drawing. A solid hatch is tinted, so that what lies on it still shows.
fn draw_lit(c: &mut Canvas, view: &View, area: Rect, entity: &Entity, width: f64, color: u32, broken: Broken) {
    match entity {
        Entity::Hatch { loops, fill: Fill::Solid, .. } => fill_area(c, view, area, loops, color, 0.5),
        _ => draw_entity(c, view, area, entity, width, color, broken),
    }
}

/// The dashes of what a click would draw.
const RUBBER_BAND: Broken = Broken::Evenly(Dash::even(6.0, 4.0));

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
        if span.crossing { (CROSSING_BOX, Some(Dash::even(6.0, 4.0))) } else { (WINDOW_BOX, None) };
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

    // Each object in the colour, lineweight and line type of its layer, or in
    // its own where it has one; nothing of a layer that is off or frozen.
    let seen = |index: &usize| app.drawing.seen(*index);
    // A line is as wide as its lineweight says, or thin while those are not shown.
    let width = |index: usize| app.commands.drawn_width(app.drawing.look(index).weight);
    let broken = |index: usize| {
        let look = app.drawing.look(index);
        Broken::As(look.line_type, width(index), look.scale)
    };
    // Hatches first, whatever their place in the drawing, so that a solid
    // one lies under the outlines round it and under what is written on it.
    let all = || app.drawing.entities.iter().enumerate().filter(|(index, _)| seen(index));
    // The parts of the inserted block at `index` that are on the screen,
    // each with the width, the colour and the dashes it is drawn with.
    let parts = |index: usize| {
        let seen = app.drawing.shown(index).map(|insert| insert.placed()).unwrap_or_default();
        let drawn = |part: crate::block::Part| {
            let look = app.drawing.part_look(index, &part);
            let wide = app.commands.drawn_width(look.weight);
            (part.entity, wide, look.color, Broken::As(look.line_type, wide, look.scale))
        };
        seen.into_iter().map(drawn).collect::<Vec<_>>()
    };
    for (index, entity) in all().filter(|(_, entity)| entity.is_hatch()).chain(all().filter(|(_, entity)| !entity.is_hatch())) {
        if entity.is_insert() {
            for (part, wide, color, dashes) in parts(index) {
                draw_entity(c, view, area, &part, wide, color, dashes);
            }
            continue;
        }
        let look = app.drawing.look(index);
        draw_entity(c, view, area, entity, width(index), look.color, broken(index));
    }
    // The box goes under what is selected and what it would take, so that
    // those keep their own colours inside it.
    if let Some(span) = app.selection_box() {
        draw_selection_box(c, view, area, &span, app.layout.scale);
    }
    // Selected and marked objects are a pixel wider than they are drawn
    // otherwise, over the same dashes.
    let wider = |index: usize| width(index) + 1.0;
    let lit = |c: &mut Canvas, index: usize, color: u32| {
        if app.drawing.entities[index].is_insert() {
            for (part, wide, _, dashes) in parts(index) {
                draw_lit(c, view, area, &part, wide + 1.0, color, dashes);
            }
        } else {
            draw_lit(c, view, area, &app.drawing.entities[index], wider(index), color, broken(index));
        }
    };
    for &index in app.commands.selection().iter().filter(|index| **index < app.drawing.entities.len() && seen(index)) {
        lit(c, index, SELECTED);
    }
    for index in app.marked() {
        lit(c, index, MARKED);
    }
    // What a click would cut off is marked; what it would add is dashed,
    // like anything else a click would draw.
    match app.piece() {
        Some((piece, false)) => draw_entity(c, view, area, &piece, 2.0, MARKED, Broken::No),
        Some((piece, true)) => draw_entity(c, view, area, &piece, 1.0, PREVIEW, RUBBER_BAND),
        None => {}
    }
    // The words of a text show where they will be written as they are
    // typed, dashed like anything else that is not in the drawing yet.
    if let Some(text) = app.commands.writing(&app.input, &app.drawing) {
        draw_entity(c, view, area, &text, 1.0, PREVIEW, RUBBER_BAND);
    }
    // The gaps `hatch` has found in an outline: each ringed, large enough
    // to see at any zoom, with a line across it.
    for &(from, to) in app.commands.hatch_gaps() {
        let s = app.layout.scale as f64;
        let screen = |p: Point| {
            let (x, y) = view.to_screen(p);
            (area.x0 as f64 + x, area.y0 as f64 + y)
        };
        let (a, b) = (screen(from), screen(to));
        let middle = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let radius = ((a.0 - b.0).hypot(a.1 - b.1) / 2.0 + 6.0 * s).max(GAP_RING * s);
        c.line(a, b, 2.0 * s, GAP, None);
        c.arc(middle, radius, None, 2.0 * s, GAP, None);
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
            c.line(screen(from), screen(from.polar(far, deg)), 1.0, GUIDE, Some(Dash::even(4.0, 4.0)));
        }
        // The rubber band goes to the point a click would give, which is
        // not the mouse when a snap, ortho, a guide or the grid has a say.
        let carried = app.commands.carried(aim.point, &app.drawing);
        for shape in app.commands.preview(aim.point).iter().chain(&carried) {
            draw_entity(c, view, area, shape, 1.0, PREVIEW, RUBBER_BAND);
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

/// A filled disc of radius `r` about the middle of pixel `cx`, `cy`.
fn disc(c: &mut Canvas, cx: i32, cy: i32, r: i32, color: u32) {
    for dy in -r..=r {
        let half = (((r * r - dy * dy) as f64).sqrt() + 0.25) as i32;
        c.hline(cx - half, cx + half + 1, cy + dy, color);
    }
}

/// The lamp of the layer panel: a disc for a layer that is on, a ring for
/// one that is off.
fn draw_lamp(c: &mut Canvas, cell: Rect, on: bool, s: i32) {
    let (cx, cy) = ((cell.x0 + cell.x1) / 2, (cell.y0 + cell.y1) / 2);
    disc(c, cx, cy, 3 * s, if on { LAMP_ON } else { ICON_UNSET });
    if !on {
        disc(c, cx, cy, 2 * s, PANEL);
    }
}

/// The snowflake: three strokes through one point.
fn draw_snowflake(c: &mut Canvas, cell: Rect, frozen: bool, s: i32) {
    let (cx, cy) = ((cell.x0 + cell.x1) as f64 / 2.0, (cell.y0 + cell.y1) as f64 / 2.0);
    let (color, arm) = (if frozen { FROZEN } else { ICON_UNSET }, 3.5 * s as f64);
    for deg in [90.0f64, 30.0, 150.0] {
        let (dx, dy) = (arm * deg.to_radians().cos(), arm * deg.to_radians().sin());
        c.line((cx - dx, cy - dy), (cx + dx, cy + dy), s as f64, color, None);
    }
}

/// The padlock: shut for a locked layer; for any other its shackle is
/// lifted clear of the body on one side.
fn draw_padlock(c: &mut Canvas, cell: Rect, locked: bool, s: i32) {
    let (cx, cy) = ((cell.x0 + cell.x1) / 2, (cell.y0 + cell.y1) / 2);
    let color = if locked { LOCKED } else { ICON_UNSET };
    let body = Rect::new(cx - 3 * s, cy - s / 2, 6 * s + 1, 4 * s);
    c.fill_rect(body, color);
    let top = body.y0 - if locked { 3 * s } else { 4 * s };
    let (left, right) = (cx - 2 * s, cx + 2 * s);
    c.fill_rect(Rect { x0: left, y0: top, x1: right + s, y1: top + s }, color);
    c.fill_rect(Rect { x0: left, y0: top, x1: left + s, y1: body.y0 }, color);
    c.fill_rect(Rect { x0: right, y0: top, x1: right + s, y1: body.y0 - if locked { 0 } else { 2 * s } }, color);
}

/// The layer panel: one row for each layer, with the mark of the current
/// one, a line in its colour, lineweight and line type, its name, and its lamp,
/// snowflake and padlock.
fn draw_layers(c: &mut Canvas, app: &App) {
    let l = app.layout;
    let (area, s) = (l.layers, l.scale);
    if area.w() == 0 {
        return;
    }
    c.set_clip(area);
    c.fill_rect(area, PANEL);
    c.vline(area.x0, area.y0, area.y1, PANEL_EDGE);
    let text_y = |row_top: i32| row_top + (l.line_h - font::GLYPH_H as i32 * s) / 2;
    let top = area.y0 + l.pad / 2 + 1;
    c.text(area.x0 + 1 + l.pad, text_y(top), &app.layer_heading(), TEXT_STATUS_DIM, s);
    c.hline(area.x0 + 1, area.x1, top + l.line_h - 1, PANEL_EDGE);
    for row in app.layer_rows() {
        let layer = &app.drawing.layers[row.layer];
        let current = row.layer == app.drawing.current;
        if current {
            c.fill_rect(Rect { y1: row.row.y1 - 1, ..row.row }, PROMPT_ROW);
            // An arrowhead pointing at the layer new shapes land on.
            let (x, mid) = (row.mark.x0, (row.mark.y0 + row.mark.y1) / 2);
            for step in 0..3 * s {
                c.vline(x + step, mid - (3 * s - step), mid + (3 * s - step) + 1, TEXT_PROMPT);
            }
        }
        // The sample is drawn as the layer's objects are, on the drawing's own background.
        c.fill_rect(Rect { x0: row.sample.x0, y0: row.sample.y0 + s, x1: row.sample.x1, y1: row.sample.y1 - s - 1 }, BACKGROUND);
        let mid = (row.sample.y0 + row.sample.y1) as f64 / 2.0;
        let ends = ((row.sample.x0 + 2 * s) as f64, (row.sample.x1 - 2 * s) as f64);
        // (at its lineweight even while the drawing shows none: the panel is where they can still be told apart)
        let wide = layer.weight.pixels();
        c.line((ends.0, mid), (ends.1, mid), wide, layer.color, layer.line_type.sample(ends.1 - ends.0, wide, false));
        let color = match (current, layer.seen()) {
            (true, _) => TEXT_INPUT,
            (false, true) => TEXT_STATUS,
            (false, false) => TEXT_STATUS_DIM,
        };
        c.text(row.name.x0, text_y(row.row.y0), head(&layer.name, row.name.w(), s), color, s);
        draw_lamp(c, row.on, layer.on, s);
        draw_snowflake(c, row.frozen, layer.frozen, s);
        draw_padlock(c, row.locked, layer.locked, s);
    }
    // The buttons at the foot, each in a box; the one whose question is
    // being asked is lit until it is answered.
    let lit = app.commands.layer_button_lit();
    for (button, rect) in app.layer_buttons() {
        draw_button(c, rect, button.label(), lit == Some(button), text_y(rect.y0), s);
    }
    c.clear_clip();
}

/// A button of a panel: its label in a box, lit while the question it
/// asks is waiting for its answer.
fn draw_button(c: &mut Canvas, rect: Rect, label: &str, on: bool, text_y: i32, s: i32) {
    let (edge, ink) = if on { (TEXT_PROMPT, TEXT_INPUT) } else { (PANEL_EDGE, TEXT_STATUS) };
    // The box clears the tallest and the deepest letters by a pixel.
    let frame = Rect { y0: rect.y0 + 1, y1: rect.y1 - 1, ..rect };
    if on {
        c.fill_rect(frame, PROMPT_ROW);
    }
    c.hline(frame.x0, frame.x1, frame.y0, edge);
    c.hline(frame.x0, frame.x1, frame.y1 - 1, edge);
    c.vline(frame.x0, frame.y0, frame.y1, edge);
    c.vline(frame.x1 - 1, frame.y0, frame.y1, edge);
    let x = (rect.x0 + rect.x1 - label.len() as i32 * font::ADVANCE as i32 * s) / 2 + s / 2;
    c.text(x, text_y, label, ink, s);
}

/// What a style writes lengths in, in the few letters its row has room for.
pub fn style_units(style: &Style) -> &'static str {
    match (style.unit, style.form) {
        (Unit::Mm, Form::Decimal) => "mm",
        (Unit::Mm, Form::Fractional) => "mm frac",
        (Unit::Inch, Form::Decimal) => "inch",
        (Unit::Inch, Form::Fractional) => "inch frac",
    }
}

/// The dimension style panel: one row for each style, with the mark of
/// the current one, its name and what it writes lengths in; under them the
/// five settings of the current style, each between the arrowheads that
/// step it down and up; and the buttons at the foot.
fn draw_styles(c: &mut Canvas, app: &App) {
    let l = app.layout;
    let (area, s) = (l.styles, l.scale);
    let Some(settings) = app.settings_heading_row() else { return };
    c.set_clip(area);
    c.fill_rect(area, PANEL);
    c.vline(area.x0, area.y0, area.y1, PANEL_EDGE);
    c.hline(area.x0, area.x1, area.y0, PANEL_EDGE);
    let text_y = |row_top: i32| row_top + (l.line_h - font::GLYPH_H as i32 * s) / 2;
    let top = area.y0 + l.pad / 2 + 1;
    let left = area.x0 + 1 + l.pad;
    c.text(left, text_y(top), &app.style_heading(), TEXT_STATUS_DIM, s);
    c.hline(area.x0 + 1, area.x1, top + l.line_h - 1, PANEL_EDGE);
    let styles = app.drawing.dim_styles();
    for row in app.style_rows() {
        let named = &styles[row.style];
        let current = row.style == app.drawing.dim_current();
        if current {
            c.fill_rect(Rect { y1: row.row.y1 - 1, ..row.row }, PROMPT_ROW);
            // An arrowhead pointing at the style new dimensions are drawn in.
            let (x, mid) = (row.mark.x0, (row.mark.y0 + row.mark.y1) / 2);
            for step in 0..3 * s {
                c.vline(x + step, mid - (3 * s - step), mid + (3 * s - step) + 1, TEXT_PROMPT);
            }
        }
        let color = if current { TEXT_INPUT } else { TEXT_STATUS };
        c.text(row.name.x0, text_y(row.row.y0), head(&named.name, row.name.w(), s), color, s);
        c.text(row.units.x0, text_y(row.row.y0), style_units(&named.style), TEXT_STATUS_DIM, s);
    }
    // The settings are those of the current style, whichever rows are in view.
    c.hline(area.x0 + 1, area.x1, settings.y0 - 1, PANEL_EDGE);
    c.text(left, text_y(settings.y0), head(&app.settings_heading(), area.x1 - l.pad - left, s), TEXT_STATUS_DIM, s);
    c.hline(area.x0 + 1, area.x1, settings.y1 - 1, PANEL_EDGE);
    let style = app.drawing.style_now();
    let asked = app.commands.style_setting_lit(&app.drawing);
    for row in app.setting_rows() {
        // The setting whose value is being asked for is lit until it is given.
        if asked == Some(row.setting) {
            c.fill_rect(Rect { y1: row.row.y1 - 1, ..row.row }, PROMPT_ROW);
        }
        c.text(row.label.x0, text_y(row.row.y0), row.setting.label(), TEXT_STATUS_DIM, s);
        c.text(row.value.x0, text_y(row.row.y0), head(&style.shown(row.setting), row.value.w(), s), TEXT_INPUT, s);
        draw_arrowhead(c, row.back, false, MORE_MARK, s);
        draw_arrowhead(c, row.on, true, MORE_MARK, s);
    }
    let lit = app.commands.style_button_lit();
    for (button, rect) in app.style_buttons() {
        draw_button(c, rect, button.label(), lit == Some(button), text_y(rect.y0), s);
    }
    c.clear_clip();
}

/// An arrowhead in the middle of `cell`, pointing right or left.
fn draw_arrowhead(c: &mut Canvas, cell: Rect, right: bool, color: u32, s: i32) {
    let (mid_x, mid_y) = ((cell.x0 + cell.x1) / 2, (cell.y0 + cell.y1) / 2);
    let long = 3 * s;
    for step in 0..long {
        // The column `step` from the blunt end is that much shorter each way.
        let x = if right { mid_x - long / 2 + step } else { mid_x + long / 2 - step };
        c.vline(x, mid_y - (long - step), mid_y + (long - step) + 1, color);
    }
}

/// The properties panel: what the selection has of layer, colour, line
/// type, lineweight and line type scale. `bylayer` where each object takes its
/// layer's, `varies` where the objects differ, and the value brightest
/// where it is the objects' own. Beside it a patch of the colour, or a line of the line
/// type or the width, when all of the selection is drawn with the same;
/// and before and after it the arrowheads that step through the choices.
fn draw_props(c: &mut Canvas, app: &App) {
    let l = app.layout;
    let (area, s) = (l.props, l.scale);
    if area.h() == 0 {
        return;
    }
    c.set_clip(area);
    c.fill_rect(area, PANEL);
    c.vline(area.x0, area.y0, area.y1, PANEL_EDGE);
    c.hline(area.x0, area.x1, area.y0, PANEL_EDGE);
    let text_y = |row_top: i32| row_top + (l.line_h - font::GLYPH_H as i32 * s) / 2;
    let top = area.y0 + l.pad / 2 + 1;
    c.text(area.x0 + 1 + l.pad, text_y(top), &app.prop_heading(), TEXT_STATUS_DIM, s);
    c.hline(area.x0 + 1, area.x1, top + l.line_h - 1, PANEL_EDGE);
    let summary = Summary::of(&app.drawing, &app.commands.chosen(&app.drawing));
    // What a sample line is drawn in: the colour of the selection if it
    // has one, and otherwise the colour of the text.
    let ink = summary.look_color.all().unwrap_or(TEXT_STATUS);
    for row in app.prop_rows() {
        c.text(row.label.x0, text_y(row.row.y0), row.prop.label(), TEXT_STATUS_DIM, s);
        if summary.count == 0 {
            continue;
        }
        let value = summary.value(row.prop, &app.drawing);
        let color = match value.as_str() {
            VARIES => TEXT_STATUS_DIM,
            BYLAYER => TEXT_STATUS,
            // A line type scale of 1 is no more an object's own than `bylayer` is.
            "1" if row.prop == Prop::Scale => TEXT_STATUS,
            _ => TEXT_INPUT,
        };
        // The name of a layer may run on over where the others have their sample.
        let room = if row.prop == Prop::Layer { row.sample.x1 - row.value.x0 } else { row.value.w() };
        c.text(row.value.x0, text_y(row.row.y0), head(&value, room, s), color, s);
        draw_arrowhead(c, row.back, false, MORE_MARK, s);
        draw_arrowhead(c, row.on, true, MORE_MARK, s);
        let patch = Rect { x0: row.sample.x0, y0: row.sample.y0 + s, x1: row.sample.x1, y1: row.sample.y1 - s - 1 };
        let mid = (row.sample.y0 + row.sample.y1) as f64 / 2.0;
        let ends = ((row.sample.x0 + 2 * s) as f64, (row.sample.x1 - 2 * s) as f64);
        match row.prop {
            Prop::Layer | Prop::Scale => {}
            Prop::Color => {
                if let Some(rgb) = summary.look_color.all() {
                    c.fill_rect(patch, BACKGROUND);
                    c.fill_rect(Rect { x0: patch.x0 + 2 * s, y0: patch.y0 + 2 * s, x1: patch.x1 - 2 * s, y1: patch.y1 - 2 * s }, rgb);
                }
            }
            Prop::Type => {
                if let Some(kind) = summary.look_type.all() {
                    c.fill_rect(patch, BACKGROUND);
                    c.line((ends.0, mid), (ends.1, mid), 1.0, ink, kind.sample(ends.1 - ends.0, 1.0, false));
                }
            }
            Prop::Weight => {
                if let Some(weight) = summary.look_weight.all() {
                    c.fill_rect(patch, BACKGROUND);
                    c.line((ends.0, mid), (ends.1, mid), weight.pixels(), ink, None);
                }
            }
        }
    }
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
/// (a polyline counts once), the grid spacing, the zoom, the line type
/// scale if it is not 1, that lineweights are not shown if they are not,
/// and the aids that are switched from how they start.
pub fn status_summary(app: &App) -> String {
    let count = app.drawing.entities.len();
    let flags = status_flags(app);
    let selected = match app.commands.selection().len() {
        0 => String::new(),
        n => format!(" ({n} selected)"),
    };
    // The layer new shapes land on, once there is more than the one.
    let layer = match app.drawing.layered() {
        true => format!("layer {}   ", app.drawing.layers[app.drawing.current].name),
        false => String::new(),
    };
    // The line type scale, once it is not the 1 of a new drawing.
    let ltscale = match app.drawing.ltscale {
        1.0 => String::new(),
        scale => format!("   ltscale {}", fmt_exact(scale)),
    };
    // And that lineweights are not shown, while they are not.
    let thin = if app.commands.lineweights { "" } else { "   lwdisplay off" };
    format!(
        "{layer}{count} {}{selected}   grid {}   zoom {} px/unit{ltscale}{thin}{}{flags}",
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
    draw_layers(c, app);
    draw_styles(c, app);
    draw_props(c, app);
    draw_panel(c, app);
    draw_status(c, app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Button, Event, Layout};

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

    /// A 1280 x 800 window with layers A (red, 1 wide) and B (#80ff80, 3
    /// wide) and a level line on each: object 1 on A at y = 13, object 2 on
    /// B at y = 33, both from x = 12 to 62. B is the current layer.
    fn two_layers() -> App {
        let mut app = App::new(1280, 800, 2);
        for line in ["layer new A red 0.25", "layer new B #80ff80 1.0", "layer set A", "line 12,13 62,13", "", "layer set B", "line 12,33 62,33", ""] {
            typed(&mut app, line);
        }
        app
    }

    /// The pixel the world point `x`, `y` falls in.
    fn pixel_of(app: &App, x: f64, y: f64) -> (i32, i32) {
        let (sx, sy) = app.view.to_screen(Point::new(x, y));
        (app.layout.drawing.x0 + sx.floor() as i32, app.layout.drawing.y0 + sy.floor() as i32)
    }

    const RED: u32 = 0xff5050;
    const PALE_GREEN: u32 = 0x80ff80;

    #[test]
    fn objects_are_drawn_in_the_colour_and_lineweight_of_their_layer() {
        let mut app = two_layers();
        let area = app.layout.drawing;
        let (ax, ay) = pixel_of(&app, 37.0, 13.0);
        let (bx, by) = pixel_of(&app, 37.0, 33.0);
        let c = drawn(&app);
        // one pixel row of red, 200 long
        assert_eq!([c.get(ax, ay - 1), c.get(ax, ay), c.get(ax, ay + 1)], [BACKGROUND, RED, BACKGROUND]);
        assert_eq!(count(&c, area, RED), 200);
        // the other is 1 mm, four pixels: three rows of its colour and a fainter one either side
        assert_eq!([-3, -1, 0, 1, 3].map(|dy| c.get(bx, by + dy)), [BACKGROUND, PALE_GREEN, PALE_GREEN, PALE_GREEN, BACKGROUND]);
        for dy in [-2, 2] {
            assert!(![BACKGROUND, PALE_GREEN].contains(&c.get(bx, by + dy)), "half covered at {dy}");
        }
        assert_eq!(count(&c, Rect::new(bx - 20, by - 3, 40, 7), PALE_GREEN), 120);
        assert_eq!(count(&c, area, crate::layer::WHITE), 0, "nothing is on layer 0");
        // a new colour and a new width show at once
        typed(&mut app, "layer color A cyan");
        typed(&mut app, "layer lineweight A 0.5");
        let c = drawn(&app);
        assert_eq!(count(&c, area, RED), 0);
        assert_eq!(count(&c, Rect::new(ax - 20, ay - 3, 40, 7), 0x40e0e0), 40, "two wide: one full row between two fainter");
        assert_ne!(c.get(ax, ay - 1), BACKGROUND);
        assert_ne!(c.get(ax, ay + 1), BACKGROUND);
        typed(&mut app, "layer color A red");
        typed(&mut app, "layer lineweight A 0.25");
        // off, a layer is not drawn; nor frozen; on again and thawed, it is back
        for (hide, show) in [("layer off A", "layer on A"), ("layer freeze A", "layer thaw A")] {
            typed(&mut app, hide);
            let c = drawn(&app);
            assert_eq!(count(&c, area, RED), 0, "{hide}");
            assert_eq!(c.get(ax, ay), BACKGROUND);
            assert_eq!(c.get(bx, by), PALE_GREEN, "the other layer is still there");
            typed(&mut app, show);
            assert_eq!(count(&drawn(&app), area, RED), 200, "{show}");
        }
        // locked, it is drawn as before
        typed(&mut app, "layer lock A");
        assert_eq!(count(&drawn(&app), area, RED), 200);
    }

    #[test]
    fn selected_and_marked_objects_are_a_pixel_wider_than_their_layer() {
        let mut app = two_layers();
        let (ax, ay) = pixel_of(&app, 37.0, 13.0);
        let (bx, by) = pixel_of(&app, 37.0, 33.0);
        typed(&mut app, "select all");
        typed(&mut app, "");
        let c = drawn(&app);
        // the line of the 1-wide layer is 2 wide, as selected objects always were
        assert_eq!(c.get(ax, ay), SELECTED);
        assert_eq!(count(&c, Rect::new(ax - 20, ay - 4, 40, 9), SELECTED), 40);
        // the line of the 3-wide layer is 4 wide: its three rows, and a fainter one either side
        assert_eq!([-1, 0, 1].map(|dy| c.get(bx, by + dy)), [SELECTED; 3]);
        assert_ne!(c.get(bx, by - 2), BACKGROUND);
        assert_ne!(c.get(bx, by + 2), BACKGROUND);
        assert_eq!(c.get(bx, by - 3), BACKGROUND);
        assert_eq!(count(&c, app.layout.drawing, PALE_GREEN), 0, "none of the layer's own colour is left showing");
        // selected on a layer that is then turned off, an object is not drawn at all
        typed(&mut app, "layer off A");
        let c = drawn(&app);
        assert_eq!(c.get(ax, ay), BACKGROUND);
        assert!(status_summary(&app).contains("(2 selected)"));
        // the object a click would pick is marked the same way
        app.handle(Event::Escape);
        app.handle(Event::MouseMove { x: bx + 30, y: by + 3 });
        let c = drawn(&app);
        assert_eq!([-1, 0, 1].map(|dy| c.get(bx, by + dy)), [MARKED; 3]);
        // but not one on a locked layer
        typed(&mut app, "layer lock B");
        assert_eq!(drawn(&app).get(bx, by), PALE_GREEN);
    }

    #[test]
    fn the_status_bar_names_the_current_layer_once_there_are_layers() {
        let mut app = App::new(1280, 800, 2);
        typed(&mut app, "circle 0,0 5");
        assert_eq!(status_summary(&app), "1 object   grid 10   zoom 4 px/unit");
        typed(&mut app, "layer new HIDDEN");
        assert_eq!(status_summary(&app), "layer 0   1 object   grid 10   zoom 4 px/unit");
        typed(&mut app, "layer set HIDDEN");
        assert_eq!(status_summary(&app), "layer HIDDEN   1 object   grid 10   zoom 4 px/unit");
        // with the panel put away it is the only place that says
        typed(&mut app, "layer panel off");
        assert_eq!(status_summary(&app), "layer HIDDEN   1 object   grid 10   zoom 4 px/unit");
        typed(&mut app, "layer set 0");
        typed(&mut app, "layer delete HIDDEN");
        assert_eq!(status_summary(&app), "1 object   grid 10   zoom 4 px/unit");
    }

    #[test]
    fn the_layer_panel_shows_each_layer_as_it_stands() {
        let mut app = two_layers();
        let rows = app.layer_rows();
        let (zero, a, b) = (rows[0], rows[1], rows[2]);
        let panel = app.layout.layers;
        let c = drawn(&app);
        // its own background, an edge line down its left side, its heading
        assert_eq!(c.get(panel.x0, 300), PANEL_EDGE);
        assert_eq!(c.get(panel.x0 + 40, 300), PANEL);
        assert_eq!(c.get(panel.x0 - 1, 300), BACKGROUND);
        let mut alone = Canvas::new(200, 30);
        alone.text(0, 0, "Layers", TEXT_STATUS_DIM, 2);
        let letters = count(&alone, Rect::new(0, 0, 200, 30), TEXT_STATUS_DIM);
        assert!(letters > 100);
        assert_eq!(count(&c, Rect { y1: zero.row.y0, ..panel }, TEXT_STATUS_DIM), letters, "the heading, and nothing else in that colour");
        // the sample of each layer: its colour, its width
        let sample = |c: &Canvas, row: &crate::app::LayerRow, color: u32| count(c, row.sample, color);
        // (28 pixels long; the heavy one has three full rows, with a little more at its ends)
        assert_eq!((sample(&c, &a, RED), sample(&c, &b, PALE_GREEN), sample(&c, &zero, crate::layer::WHITE)), (28, 92, 28));
        // the current layer: its row lit, an arrowhead before it, its name in the brightest text
        assert_eq!(count(&c, b.mark, TEXT_PROMPT), 48, "six columns, from 13 pixels high down to 3");
        assert_eq!(count(&c, a.mark, TEXT_PROMPT) + count(&c, zero.mark, TEXT_PROMPT), 0);
        assert!(count(&c, b.row, PROMPT_ROW) > 5000 && count(&c, a.row, PROMPT_ROW) == 0);
        assert!(count(&c, b.name, TEXT_INPUT) > 20 && count(&c, a.name, TEXT_INPUT) == 0);
        assert!(count(&c, a.name, TEXT_STATUS) > 20 && count(&c, zero.name, TEXT_STATUS) > 20);
        // every layer on, none frozen, none locked
        for row in &rows {
            assert_eq!(count(&c, row.on, LAMP_ON), 117, "a disc 13 across");
            assert_eq!(count(&c, row.on, ICON_UNSET), 0);
            assert!(count(&c, row.frozen, ICON_UNSET) > 30 && count(&c, row.frozen, FROZEN) == 0);
            assert!(count(&c, row.locked, ICON_UNSET) > 100 && count(&c, row.locked, LOCKED) == 0);
        }
        // off: the lamp is a ring, and the name is dimmed
        typed(&mut app, "layer off A");
        let c = drawn(&app);
        assert_eq!((count(&c, a.on, LAMP_ON), count(&c, a.on, ICON_UNSET)), (0, 117 - 53), "less a disc 9 across");
        assert!(count(&c, a.name, TEXT_STATUS_DIM) > 20 && count(&c, a.name, TEXT_STATUS) == 0);
        assert_eq!(count(&c, zero.on, LAMP_ON), 117, "the others are as they were");
        // frozen: the snowflake is lit, and the name is dimmed though the lamp is on
        typed(&mut app, "layer on A");
        typed(&mut app, "layer freeze A");
        let c = drawn(&app);
        assert!(count(&c, a.frozen, FROZEN) > 30 && count(&c, a.frozen, ICON_UNSET) == 0);
        assert_eq!(count(&c, a.on, LAMP_ON), 117);
        assert!(count(&c, a.name, TEXT_STATUS_DIM) > 20);
        // locked: the padlock is lit and shut, where it stood open with one leg of its shackle short of
        // the body; the name is not dimmed
        typed(&mut app, "layer thaw A");
        let leg = ((a.locked.x0 + a.locked.x1) / 2 + 4, (a.locked.y0 + a.locked.y1) / 2 - 2);
        let c = drawn(&app);
        let open = count(&c, a.locked, ICON_UNSET);
        assert_eq!(c.get(leg.0, leg.1), PANEL);
        typed(&mut app, "layer lock A");
        let c = drawn(&app);
        assert_eq!((count(&c, a.locked, ICON_UNSET), count(&c, a.locked, LOCKED)), (0, open));
        assert_eq!(c.get(leg.0, leg.1), LOCKED);
        assert!(count(&c, a.name, TEXT_STATUS) > 20);
        // nothing of the drawing shows through: a line that runs on under the panel stops at its edge
        typed(&mut app, "line 0,60 400,60");
        typed(&mut app, "");
        let c = drawn(&app);
        let (_, y) = pixel_of(&app, 0.0, 60.0);
        assert_eq!(c.get(panel.x0 - 1, y), PALE_GREEN);
        assert_eq!(c.get(panel.x0, y), PANEL_EDGE);
        assert_eq!(count(&c, Rect { y0: b.row.y1, ..panel }, PALE_GREEN), 0);
        // with the panel put away the drawing has the width again
        typed(&mut app, "layer panel off");
        let c = drawn(&app);
        assert_eq!(c.get(panel.x0 + 40, y), PALE_GREEN);
        assert_eq!(count(&c, Rect::new(0, 0, 1280, 612), PANEL), 0);
    }

    #[test]
    fn the_layer_panel_says_which_layers_are_in_view_when_not_all_are() {
        let mut app = App::new(1280, 322, 2);
        for name in ["A", "B", "C", "D"] {
            typed(&mut app, &format!("layer new {name} #80ff80 0.25"));
        }
        typed(&mut app, "layer set D");
        // three rows: 0, A and B. D, the current layer, is out of view, so no row is lit
        let c = drawn(&app);
        let panel = app.layout.layers;
        assert_eq!(app.layer_rows().len(), 3);
        assert_eq!(count(&c, panel, TEXT_PROMPT), 0);
        let wide = text_width("Layers 1 to 3 of 5", 2);
        let lit = |c: &Canvas, x0: i32, x1: i32| count(c, Rect { x0, y0: 0, x1, y1: 26 }, TEXT_STATUS_DIM);
        assert!(lit(&c, panel.x0 + 7 + wide - 12, panel.x0 + 7 + wide) > 0, "the heading runs to its last character");
        assert_eq!(lit(&c, panel.x0 + 7 + wide, panel.x1), 0);
        app.handle(Event::MouseMove { x: panel.x0 + 50, y: 50 });
        app.handle(Event::Wheel { notches: -2.0 });
        let c = drawn(&app);
        assert_eq!(count(&c, app.layer_rows()[2].mark, TEXT_PROMPT), 48, "scrolled to the end, the last row is the current layer");
        // nothing is drawn below the last row that fits
        assert_eq!(count(&c, Rect { y0: app.layer_rows()[2].row.y1, ..panel }, PALE_GREEN), 0);
    }

    #[test]
    fn the_layer_panel_has_its_buttons_at_the_foot_and_lights_the_one_that_is_asking() {
        let mut app = App::new(1280, 800, 2);
        typed(&mut app, "layer new A #80ff80 0.25");
        let c = drawn(&app);
        let buttons = app.layer_buttons();
        // each label in its box, in the grey of the panel's text; nothing is lit
        for (button, rect) in &buttons {
            let label = text_width(button.label(), 2);
            assert!(label <= rect.w() - 4, "{} fits its box", button.label());
            assert!(count(&c, *rect, TEXT_STATUS) > 20 * button.label().len(), "{} is written", button.label());
            // the box: a line along the top and the bottom and up each side
            assert_eq!(count(&c, *rect, PANEL_EDGE), 2 * rect.w() as usize + 2 * (rect.h() as usize - 2 - 2));
            assert_eq!(count(&c, *rect, TEXT_PROMPT) + count(&c, *rect, TEXT_INPUT), 0);
        }
        // between two boxes, and between the last and the edge of the panel, there is the panel
        let gap = Rect { x0: buttons[0].1.x1, x1: buttons[1].1.x0, ..buttons[0].1 };
        assert!(gap.w() > 0 && count(&c, gap, PANEL) == (gap.w() * gap.h()) as usize);
        // Delete asked: its box is edged in the colour of the prompt and its label is bright;
        // the other two are as they were
        typed(&mut app, "layer delete");
        let c = drawn(&app);
        for (button, rect) in &buttons {
            let lit = *button == crate::commands::LayerButton::Delete;
            assert_eq!(count(&c, *rect, TEXT_PROMPT) > 0, lit, "{}", button.label());
            assert_eq!(count(&c, *rect, TEXT_INPUT) > 0, lit, "{}", button.label());
            assert_eq!(count(&c, *rect, TEXT_STATUS) > 0, !lit, "{}", button.label());
        }
        // answered, it goes out
        typed(&mut app, "A");
        let c = drawn(&app);
        assert_eq!(buttons.iter().map(|(_, rect)| count(&c, *rect, TEXT_PROMPT)).sum::<usize>(), 0);
        assert!(app.layer_buttons().is_empty(), "with layer A gone the panel is too");
    }

    /// Whether something drawn in red is at the point `at` of the drawing
    /// area, given in continuous pixels: the pixel there or one next to it
    /// is at least half red. Nothing else on the screen is that red but the
    /// X axis, which the scenes below keep clear of.
    fn red_at(c: &Canvas, area: Rect, at: (f64, f64)) -> bool {
        let (x, y) = (area.x0 + at.0.floor() as i32, area.y0 + at.1.floor() as i32);
        (-1..=1).any(|dy| (-1..=1).any(|dx| area.contains(x + dx, y + dy) && c.get(x + dx, y + dy) >> 16 > 0x70))
    }

    /// The lengths, in pixels, of what is drawn and what is not along row
    /// `y` of the drawing area between two columns, the first of them drawn.
    fn runs(c: &Canvas, y: i32, x0: i32, x1: i32) -> Vec<i32> {
        let lit = |x: i32| c.get(x, y) >> 16 > 0x70;
        let mut out = vec![0];
        let mut on = true;
        for x in x0..x1 {
            if lit(x) != on {
                on = !on;
                out.push(0);
            }
            *out.last_mut().unwrap() += 1;
        }
        out
    }

    /// A window with one layer, red and one pixel wide, of the line type
    /// given, and that layer the current one.
    fn typed_layer(kind: &str) -> App {
        let mut app = App::new(1280, 800, 2);
        typed(&mut app, &format!("layer new A red 0.25 {kind}"));
        typed(&mut app, "layer set A");
        app
    }

    #[test]
    fn a_hidden_line_is_dashes_and_a_centre_line_long_and_short_ones_in_turn() {
        // 50 units at 4 pixels a unit: 200 pixels
        let mut app = typed_layer("hidden");
        typed(&mut app, "line 12,13 62,13");
        typed(&mut app, "");
        let (x0, y) = pixel_of(&app, 12.0, 13.0);
        let c = drawn(&app);
        // 5 rounds of 9 units and a dash of 6 are 51 units: each a little shorter, to end
        // the line with a whole dash. Dashes of 5.9 units, 23.5 pixels, and gaps of half that.
        let parts = runs(&c, y, x0, x0 + 200);
        assert_eq!(parts.len(), 11, "{parts:?}");
        assert!(parts.iter().step_by(2).all(|dash| (23..=24).contains(dash)), "{parts:?}");
        assert!(parts.iter().skip(1).step_by(2).all(|gap| (11..=12).contains(gap)), "{parts:?}");
        assert_eq!(parts.iter().sum::<i32>(), 200);
        assert_eq!((c.get(x0, y), c.get(x0 + 199, y)), (RED, RED), "a whole dash at each end");
        assert_eq!((c.get(x0 - 1, y), c.get(x0 + 200, y)), (BACKGROUND, BACKGROUND));
        // the same line as a centre line: 2 rounds of 24 units and a long dash of 15 are 63,
        // so each is a fifth shorter: long, short, long, short, long
        typed(&mut app, "layer type A centre");
        let c = drawn(&app);
        let parts = runs(&c, y, x0, x0 + 200);
        assert_eq!(parts.len(), 9, "{parts:?}");
        for (i, part) in parts.iter().enumerate() {
            let want = if i % 4 == 0 { 47..=48 } else { 9..=10 };
            assert!(want.contains(part), "part {i} of {parts:?}");
        }
        // back to continuous, it is whole again
        typed(&mut app, "layer type A continuous");
        assert_eq!(runs(&drawn(&app), y, x0, x0 + 200), [200]);
    }

    /// The dashes and gaps along the level line from x = `from` to `to`
    /// at y = 13, as the window shows them: their lengths in pixels, the
    /// first of them a dash.
    fn along(app: &App, from: f64, to: f64) -> Vec<i32> {
        let (x0, y) = pixel_of(app, from, 13.0);
        runs(&drawn(app), y, x0, pixel_of(app, to, 13.0).0)
    }

    #[test]
    fn an_object_has_the_same_dashes_at_any_zoom() {
        // A hidden line 200 units long: 22 rounds of 9 units and a dash are 204, so each
        // dash is 5.88 units and each gap 2.94, and there are 23 dashes.
        let mut app = typed_layer("hidden");
        typed(&mut app, "line 0,13 200,13");
        typed(&mut app, "");
        app.view.center = Point::new(100.0, 13.0);
        let laid = app.drawing.layers[1].line_type.laid(200.0, false, 1.0, 1.0).unwrap();
        assert_eq!(laid.dashes, 23);
        // from the closest that shows the whole of it to the farthest that still shows gaps
        for scale in [4.5, 3.0, 1.7, 1.0, 0.7] {
            app.view.scale = scale;
            let parts = along(&app, 0.0, 200.0);
            assert_eq!(parts.len(), 45, "23 dashes and the 22 gaps between them at {scale}: {parts:?}");
            // (a pixel a dash only partly covers counts as part of it)
            let near = |part: &i32, units: f64| (*part as f64 - units * scale).abs() <= 1.5;
            assert!(parts.iter().step_by(2).all(|dash| near(dash, laid.round[0])), "dashes at {scale}: {parts:?}");
            assert!(parts.iter().skip(1).step_by(2).all(|gap| near(gap, laid.round[1])), "gaps at {scale}: {parts:?}");
        }
        // closer in, what is in the window is the same dashes larger: the 12th of them is
        // in the middle of the line and the 6th gap ends 50 units along it
        for scale in [37.3, 1e3, 1e5, crate::view::MAX_SCALE] {
            app.view.scale = scale;
            let c = drawn(&app);
            let lit = |x: f64| red_at(&c, app.layout.drawing, app.view.to_screen(Point::new(x, 13.0)));
            assert!(lit(100.0), "the middle dash at {scale}");
            app.view.center = Point::new(6.0 * (laid.round[0] + laid.round[1]) - laid.round[1] / 2.0, 13.0);
            let c = drawn(&app);
            let dark = !red_at(&c, app.layout.drawing, app.view.to_screen(app.view.center));
            assert!(dark, "the middle of the sixth gap at {scale}");
            app.view.center = Point::new(100.0, 13.0);
        }
    }

    #[test]
    fn seen_from_too_far_off_a_broken_line_is_drawn_whole() {
        // The gaps of the same line are 2.94 units: under 0.68 pixels a unit they would be
        // less than 2 pixels, and the line is drawn unbroken.
        let mut app = typed_layer("hidden");
        // well above the X axis, which this far out would otherwise be in the same row of pixels
        typed(&mut app, "line 0,5000 200,5000");
        typed(&mut app, "");
        app.view.center = Point::new(100.0, 5000.0);
        let laid = app.drawing.layers[1].line_type.laid(200.0, false, 1.0, 1.0).unwrap();
        assert!((laid.solid_below - 0.68).abs() < 1e-9, "{}", laid.solid_below);
        let parts = |app: &App| {
            let (x0, y) = pixel_of(app, 0.0, 5000.0);
            runs(&drawn(app), y, x0, pixel_of(app, 200.0, 5000.0).0).len()
        };
        for (scale, want) in [(0.7, 45), (0.681, 45), (0.679, 1), (0.5, 1), (0.01, 1)] {
            app.view.scale = scale;
            assert_eq!(parts(&app), want, "at {scale}");
        }
        // a heavier line gives up sooner: its gaps have to be half its width, here 4 of
        // the 8 pixels that 2 mm is drawn with
        typed(&mut app, "layer lineweight A 2.0");
        for (scale, want) in [(1.37, 45), (1.35, 1)] {
            app.view.scale = scale;
            assert_eq!(parts(&app), want, "2 mm at {scale}");
        }
        // unless lineweights are not shown: one pixel wide, it goes as a light line does
        typed(&mut app, "lwdisplay off");
        for (scale, want) in [(0.681, 45), (0.679, 1)] {
            app.view.scale = scale;
            assert_eq!(parts(&app), want, "2 mm, drawn thin, at {scale}");
        }
        typed(&mut app, "lwdisplay on");
        // and one with larger dashes later: at a scale of 4, at a quarter of the zoom
        typed(&mut app, "layer lineweight A 0.25");
        typed(&mut app, "ltscale 4");
        let dashes = app.drawing.look(0).line_type.laid(200.0, false, 4.0, 1.0).unwrap();
        assert_eq!(dashes.dashes, 6);
        assert!((dashes.round[0] - 200.0 / 8.5).abs() < 1e-9 && (dashes.round[1] - 100.0 / 8.5).abs() < 1e-9, "{:?}", dashes.round);
        for (scale, want) in [(0.18, 11), (0.16, 1)] {
            app.view.scale = scale;
            assert_eq!(parts(&app), want, "ltscale 4 at {scale}");
        }
    }

    #[test]
    fn the_line_type_scale_of_the_drawing_and_of_an_object_make_the_dashes_longer() {
        // Two hidden lines of 200 units, one above the other, at 4 pixels a unit.
        let mut app = typed_layer("hidden");
        for line in ["line 0,13 200,13", "", "line 0,33 200,33", ""] {
            typed(&mut app, line);
        }
        app.view.center = Point::new(100.0, 23.0);
        let upper = |app: &App| {
            let (x0, y) = pixel_of(app, 0.0, 33.0);
            runs(&drawn(app), y, x0, pixel_of(app, 200.0, 33.0).0)
        };
        assert_eq!((along(&app, 0.0, 200.0).len(), upper(&app).len()), (45, 45));
        // twice the scale: 10 rounds of 18 and a dash of 12 are 192, so 11 dashes of 12.5
        // units, 50 pixels, on both
        typed(&mut app, "ltscale 2");
        let parts = along(&app, 0.0, 200.0);
        assert_eq!((parts.len(), upper(&app).len()), (21, 21));
        assert!(parts.iter().step_by(2).all(|dash| (49..=51).contains(dash)), "{parts:?}");
        assert!(parts.iter().skip(1).step_by(2).all(|gap| (24..=26).contains(gap)), "{parts:?}");
        // the lower one at half of that of its own: as it was at 1; the upper one as it is
        for line in ["select 100,13", "", "properties scale 0.5", "select none"] {
            typed(&mut app, line);
        }
        app.handle(Event::Escape);
        assert_eq!((app.drawing.look(0).scale, app.drawing.look(1).scale), (1.0, 2.0));
        assert_eq!((along(&app, 0.0, 200.0).len(), upper(&app).len()), (45, 21));
        // the drawing's back to 1: the lower one at half, the upper one at 1
        typed(&mut app, "ltscale 1");
        assert_eq!((along(&app, 0.0, 200.0).len(), upper(&app).len()), (89, 45));
        // the status bar says what the scale is while it is not 1
        assert!(!status_summary(&app).contains("ltscale"));
        typed(&mut app, "ltscale 0.25");
        assert!(status_summary(&app).ends_with("px/unit   ltscale 0.25"), "{}", status_summary(&app));
    }

    #[test]
    fn panning_moves_the_dashes_with_the_line() {
        // a line far longer than the window, so that what is in view is cut out of it
        let mut app = typed_layer("hidden");
        typed(&mut app, "line -1000,13 1000,13");
        typed(&mut app, "");
        let area = app.layout.drawing;
        let y = pixel_of(&app, 0.0, 13.0).1;
        let row = |app: &App| -> Vec<u32> {
            let c = drawn(app);
            (area.x0..area.x1).map(|x| c.get(x, y)).collect()
        };
        let before = row(&app);
        let dashes = before.windows(2).filter(|pair| pair[0] != RED && pair[1] == RED).count();
        // 233 units of it are in the window, 9 to a round
        assert!((25..=27).contains(&dashes), "{dashes} dashes across the window");
        app.view.pan_px(37.0, 0.0);
        let after = row(&app);
        // the grid moves too, by whole pixels, so the whole row does
        assert_eq!(after[37..], before[..before.len() - 37]);
    }

    /// Checks a polyline on the screen against the pattern fitted to its
    /// whole length: walking along it a quarter of a pixel at a time,
    /// through its corners and round its arcs, the screen is red wherever
    /// the pattern is well inside a dash and not red in the middle of each
    /// gap. Returns how many dashes were walked through, and at how many
    /// places a gap was looked at.
    fn follows_one_pattern(app: &App, index: usize) -> (usize, usize) {
        let Entity::Polyline { verts, closed } = &app.drawing.entities[index] else { panic!("not a polyline") };
        let area = app.layout.drawing;
        let c = drawn(app);
        let scale = app.view.scale;
        let look = app.drawing.look(index);
        let units = app.drawing.entities[index].length();
        let length = units * scale;
        let dash = look.line_type.on_screen(units, *closed, look.scale, scale, look.weight.pixels()).expect("dashes");
        let sides = if *closed { verts.len() } else { verts.len() - 1 };
        let (mut run, mut dashes, mut was_in, mut gaps) = (0.0, 0, false, 0);
        for i in 0..sides {
            let (from, to) = (verts[i], verts[(i + 1) % verts.len()].p);
            let arc = (from.bulge != 0.0).then(|| crate::geom::bulge_arc(from.p, to, from.bulge));
            let side = match arc {
                Some((_, radius, start, end)) => radius * crate::geom::sweep(start, end).to_radians(),
                None => from.p.dist(to),
            } * scale;
            let steps = (side * 4.0) as usize;
            for step in 0..=steps {
                let part = step as f64 / (side * 4.0);
                let world = match arc {
                    // counterclockwise from its start for a side that turns left, back from its end for one that turns right
                    Some((center, radius, start, end)) => {
                        let turn = crate::geom::sweep(start, end);
                        center.polar(radius, if from.bulge > 0.0 { start + part * turn } else { end - part * turn })
                    }
                    None => Point::new(from.p.x + (to.x - from.p.x) * part, from.p.y + (to.y - from.p.y) * part),
                };
                let at = app.view.to_screen(world);
                // closer in than the window can show all of it, only what is in the window is looked at
                if !Rect::new(2, 2, area.w() - 4, area.h() - 4).contains(at.0.floor() as i32, at.1.floor() as i32) {
                    continue;
                }
                let depth = dash.inside(run + part * side, length);
                if depth > 1.5 {
                    assert!(red_at(&c, area, at), "no dash at {world:?}, {} pixels along side {}", part * side, i + 1);
                    dashes += !was_in as usize;
                    was_in = true;
                } else if depth < 0.0 {
                    was_in = false;
                    // Well into a gap nothing reaches the pixel, not even a dash
                    // that begins just round a corner.
                    if depth < -2.4 {
                        let (x, y) = (area.x0 + at.0.floor() as i32, area.y0 + at.1.floor() as i32);
                        assert!(c.get(x, y) >> 16 <= 0x70, "no gap at {world:?}, {} pixels along side {}", part * side, i + 1);
                        gaps += 1;
                    }
                }
            }
            run += side;
        }
        (dashes, gaps)
    }

    #[test]
    fn the_pattern_runs_on_round_the_corners_of_a_polyline() {
        // Each of these at 4 pixels a unit, at a zoom that puts corners in other places of
        // the pattern, and closer in.
        let shapes = [
            // two corners, the sides 31.4, 17 and 23.1 long: no side a whole number of rounds
            ("an open polyline", "hidden", "pl 12.3,13.2 @31.4,0 @0,17 @-23.1,0", false),
            ("a centre line with corners", "centre", "pl 12.3,13.2 @31.4,0 @0,17 @-23.1,0", false),
            // a sloping zigzag
            ("a zigzag", "hidden", "pl 12,13 @17,9 @11,-9 @13,21 @9,-14", false),
            // a groove with a round end, and the same from the other end, round which it turns right
            // (its two straight sides of different lengths, or an arc laid from the wrong
            // end would look the same)
            ("a round end", "hidden", "pl 12,13 @30,0 a @0,16 l @-19,0", false),
            ("a round end the other way", "hidden", "pl 12,29 @30,0 a @0,-16 l @-19,0", false),
            ("a round end, centre", "center", "pl 12,29 @30,0 a @0,-16 l @-19,0", false),
            // closed: a rectangle and a slot
            ("a rectangle", "hidden", "rect 12.5,13.5 @33,19", true),
            ("a slot", "hidden", "pl 20,13 @24,0 a @0,16 l @-24,0 a close", true),
            ("a slot, centre", "centre", "pl 20,13 @24,0 a @0,16 l @-24,0 a close", true),
        ];
        for (name, kind, shape, closed) in shapes {
            let mut looked = 0;
            for zoom in [1.0, 0.61, 3.7, 11.3] {
                let mut app = typed_layer(kind);
                typed(&mut app, shape);
                typed(&mut app, "");
                assert!(matches!(&app.drawing.entities[0], Entity::Polyline { closed: is, .. } if *is == closed), "{name}");
                app.view.center = app.drawing.entities[0].bounds().center();
                app.view.scale = 4.0 * zoom;
                let (dashes, gaps) = follows_one_pattern(&app, 0);
                looked += gaps;
                // as many dashes as the whole length takes, whatever the zoom: not a dash
                // more for the corners
                let line_type = app.drawing.layers[1].line_type;
                let want = line_type.laid(app.drawing.entities[0].length(), closed, 1.0, 1.0).unwrap().dashes;
                // the dash a closed outline begins in is met again at the end of the walk
                if zoom < 10.0 {
                    assert!(dashes == want + closed as usize, "{name} at {zoom}: {dashes} dashes, not {want}");
                }
            }
            assert!(looked > 100, "{name}: {looked} places in gaps");
        }
    }

    #[test]
    fn a_polyline_drawn_from_its_other_end_has_the_same_dashes() {
        // A groove with a round end and one side shorter than the other, from the bottom
        // round to the top and from the top round to the bottom: the arc turns left in one
        // and right in the other.
        let picture = |shape: &str| {
            let mut app = typed_layer("hidden");
            typed(&mut app, shape);
            typed(&mut app, "");
            drawn(&app)
        };
        let (one, other) = (picture("pl 0,52 @52,0 a @0,16 l @-30,0"), picture("pl 22,68 @30,0 a @0,-16 l @-52,0"));
        let area = App::new(1280, 800, 2).layout.drawing;
        let far = |a: u32, b: u32| (0..3).any(|ch| ((a >> (8 * ch)) & 0xff).abs_diff((b >> (8 * ch)) & 0xff) > 4);
        let mut differing = 0;
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 - Layout::layers_w(2) {
                differing += far(one.get(x, y), other.get(x, y)) as usize;
            }
        }
        assert_eq!(differing, 0);
        assert!(count(&one, area, RED) > 200);
    }

    #[test]
    fn circles_and_arcs_take_a_whole_number_of_dashes() {
        // A circle of radius 20 is 125.66 units round: 14 rounds of 8.98. An arc of a
        // quarter of it is 31.42 long: 3 rounds and a dash, 4 dashes.
        let round = |app: &App, from: f64, to: f64| -> Vec<bool> {
            let c = drawn(app);
            let steps = ((to - from) * 16.0) as usize;
            (0..=steps)
                .map(|i| red_at(&c, app.layout.drawing, app.view.to_screen(Point::new(50.0, 40.0).polar(20.0, from + i as f64 / 16.0))))
                .collect()
        };
        let dashes = |lit: &[bool]| lit.windows(2).filter(|pair| !pair[0] && pair[1]).count();
        let mut app = typed_layer("hidden");
        typed(&mut app, "circle 50,40 20");
        let lit = round(&app, 0.0, 360.0);
        assert!(lit[0] && lit[lit.len() - 1], "a dash is centred on where the circle begins");
        assert_eq!(dashes(&lit), 14);
        let share = lit.iter().filter(|on| **on).count() as f64 / lit.len() as f64;
        assert!((0.6..0.8).contains(&share), "{share}");
        // closer in and farther off there are as many of them, longer and shorter
        for by in [2.0, 0.25] {
            app.view.zoom_at(400.0, 300.0, by);
            assert_eq!(dashes(&round(&app, 0.0, 360.0)), 14, "at {}", app.view.scale);
        }

        let mut app = typed_layer("hidden");
        typed(&mut app, "arc c 50,40 @20,0 50,60");
        let lit = round(&app, 0.0, 90.0);
        assert!(lit[..16].iter().all(|on| *on) && lit[lit.len() - 16..].iter().all(|on| *on), "a dash at each end");
        assert_eq!(dashes(&lit), 3, "four dashes, the first already begun");
        // a centre line round the circle: long and short dashes, 5 rounds of 25.1 units
        let mut app = typed_layer("center");
        typed(&mut app, "circle 50,40 20");
        assert_eq!(dashes(&round(&app, 0.0, 360.0)), 10);
    }

    #[test]
    fn selected_and_marked_objects_keep_the_dashes_of_their_layer() {
        let mut app = typed_layer("hidden");
        typed(&mut app, "line 12,13 62,13");
        typed(&mut app, "");
        let (x0, y) = pixel_of(&app, 12.0, 13.0);
        let plain = drawn(&app);
        let shown: Vec<bool> = (x0..x0 + 200).map(|x| plain.get(x, y) == RED).collect();
        typed(&mut app, "select all");
        typed(&mut app, "");
        let c = drawn(&app);
        // the same pixels, in the colour of the selection, and none between the dashes
        for (i, on) in shown.iter().enumerate() {
            assert_eq!(c.get(x0 + i as i32, y) == SELECTED, *on, "pixel {i}");
        }
        assert_eq!(count(&c, app.layout.drawing, RED), 0);
        // and the object a click would pick, in the colour of the mark
        app.handle(Event::Escape);
        typed(&mut app, "select none");
        app.handle(Event::MouseMove { x: x0 + 3, y: y + 2 });
        let c = drawn(&app);
        for (i, on) in shown.iter().enumerate().skip(30) {
            assert_eq!(c.get(x0 + i as i32, y) == MARKED, *on, "pixel {i}");
        }
        // a gap can be pointed at: the object is there between its dashes too
        let gap = shown.iter().position(|on| !on).unwrap() as i32 + 3;
        app.handle(Event::MouseMove { x: x0 + gap, y });
        assert_eq!(app.marked(), [0]);
    }

    #[test]
    fn the_layer_panel_shows_the_line_type_of_each_layer() {
        let mut app = App::new(1280, 800, 2);
        for line in ["layer new SOLID red 0.25", "layer new HIDDEN red 0.25 hidden", "layer new CENTRE red 0.25 centre", "layer new WIDE red 1.0 hidden"] {
            typed(&mut app, line);
        }
        typed(&mut app, "");
        let c = drawn(&app);
        let rows = app.layer_rows();
        let sample = |nth: usize| {
            let r = rows[nth].sample;
            let mid = (r.y0 + r.y1) / 2;
            // without the dark pixels before the line and after it
            let mut parts = runs(&c, mid, r.x0, r.x1);
            parts.drain(..2);
            parts.pop();
            parts
        };
        assert_eq!(sample(1).len(), 1);
        // two dashes with a gap between; long, short, long
        let hidden = sample(2);
        assert_eq!(hidden.len(), 3, "{hidden:?}");
        assert!(hidden[0] >= 10 && hidden[1] >= 5 && hidden[2] >= 10, "{hidden:?}");
        let centre = sample(3);
        assert_eq!(centre.len(), 5, "{centre:?}");
        assert!(centre[0] >= 9 && centre[2] >= 2 && centre[4] >= 9 && centre[1] >= 2 && centre[3] >= 2, "{centre:?}");
        assert!(centre[0] > 3 * centre[2], "{centre:?}");
        // a wide line has the same two dashes: its pattern is longer, and is shrunk more
        let wide = sample(4);
        assert_eq!(wide.len(), 3, "{wide:?}");
        assert!(wide[1] >= 4, "{wide:?}");
    }

    #[test]
    fn an_object_with_a_colour_a_lineweight_or_a_line_type_of_its_own_is_drawn_with_it() {
        let mut app = two_layers();
        let area = app.layout.drawing;
        let (ax, ay) = pixel_of(&app, 37.0, 13.0);
        let (bx, by) = pixel_of(&app, 37.0, 33.0);
        // the red line gets yellow of its own: none of its layer's red is left, and the
        // other line is as it was
        typed(&mut app, "select 37,13");
        typed(&mut app, "");
        typed(&mut app, "properties color yellow");
        typed(&mut app, "select none");
        app.handle(Event::Escape);
        let c = drawn(&app);
        assert_eq!((count(&c, area, RED), count(&c, area, 0xffe04a)), (0, 200));
        assert_eq!(c.get(ax, ay), 0xffe04a);
        assert_eq!(c.get(bx, by), PALE_GREEN);
        // the layer's colour changes under it: the line keeps its own
        typed(&mut app, "layer color A cyan");
        assert_eq!(count(&drawn(&app), area, 0xffe04a), 200);
        // a width of its own: three rows, on a layer one wide
        typed(&mut app, "select 37,13");
        typed(&mut app, "");
        typed(&mut app, "properties lineweight 1.0");
        typed(&mut app, "select none");
        app.handle(Event::Escape);
        let c = drawn(&app);
        assert_eq!([-2, -1, 0, 1, 2].map(|dy| c.get(ax, ay + dy) == 0xffe04a), [false, true, true, true, false]);
        // a line type of its own: dashes, on a layer that is continuous; in the middle of
        // a gap nothing of it is drawn
        typed(&mut app, "select 37,13");
        typed(&mut app, "");
        typed(&mut app, "properties type hidden");
        typed(&mut app, "select none");
        app.handle(Event::Escape);
        let c = drawn(&app);
        let x0 = pixel_of(&app, 12.0, 13.0).0;
        let lit: Vec<bool> = (x0..x0 + 200).map(|x| c.get(x, ay) == 0xffe04a).collect();
        let dashes = lit.windows(2).filter(|pair| !pair[0] && pair[1]).count() + lit[0] as usize;
        // 50 units take 5 rounds and a dash, whatever the width of the line
        assert_eq!(dashes, 6, "{lit:?}");
        assert!(lit[0] && lit[199]);
        // the other way about: a continuous line of its own on a dashed layer
        typed(&mut app, "layer type B center");
        let dashed = count(&drawn(&app), area, PALE_GREEN);
        typed(&mut app, "select 37,33");
        typed(&mut app, "");
        typed(&mut app, "properties type continuous");
        typed(&mut app, "select none");
        app.handle(Event::Escape);
        let whole = count(&drawn(&app), area, PALE_GREEN);
        // (three rows of 200, and a little more at each end)
        assert!(whole == 608 && dashed < 520, "{dashed} of {whole}");
        // set back to bylayer, each is its layer's again
        typed(&mut app, "select all");
        typed(&mut app, "");
        for prop in ["color", "lineweight", "type"] {
            typed(&mut app, &format!("properties {prop} bylayer"));
        }
        typed(&mut app, "select none");
        app.handle(Event::Escape);
        let c = drawn(&app);
        assert_eq!((count(&c, area, 0xffe04a), count(&c, area, 0x40e0e0)), (0, 200));
        assert_eq!(count(&c, area, PALE_GREEN), dashed);
        // selected, an object with a width of its own is a pixel wider than that
        typed(&mut app, "select 37,13");
        typed(&mut app, "");
        typed(&mut app, "properties lineweight 1.0");
        let c = drawn(&app);
        assert_eq!([-2, -1, 0, 1].map(|dy| c.get(ax, ay + dy)), [SELECTED; 4]);
    }

    #[test]
    fn with_lineweights_not_shown_every_line_is_one_pixel_wide() {
        // a red line of 0.25 mm and a pale green one of 1 mm, which is four pixels
        let mut app = two_layers();
        let area = app.layout.drawing;
        let (bx, by) = pixel_of(&app, 37.0, 33.0);
        let b_row = app.layer_rows()[2];
        let shown = drawn(&app);
        assert_eq!(count(&shown, Rect::new(bx - 20, by - 3, 40, 7), PALE_GREEN), 120);
        let sample = count(&shown, b_row.sample, PALE_GREEN);
        assert!(!status_summary(&app).contains("lwdisplay"));
        typed(&mut app, "lwdisplay off");
        let c = drawn(&app);
        // one row of each, 200 long
        assert_eq!([-1, 0, 1].map(|dy| c.get(bx, by + dy)), [BACKGROUND, PALE_GREEN, BACKGROUND]);
        assert_eq!((count(&c, area, PALE_GREEN), count(&c, area, RED)), (200, 200));
        // the layer has the lineweight it had, and its sample in the panel shows it still
        assert_eq!(app.drawing.layers[2].weight, crate::lineweight::lw(1.0));
        assert_eq!(count(&c, b_row.sample, PALE_GREEN), sample);
        assert!(status_summary(&app).ends_with("px/unit   lwdisplay off"), "{}", status_summary(&app));
        // selected, a line is a pixel wider than it is drawn: two, not five
        typed(&mut app, "select 37,33");
        typed(&mut app, "");
        let c = drawn(&app);
        assert_eq!([-2, 0, 2].map(|dy| c.get(bx, by + dy)), [BACKGROUND, SELECTED, BACKGROUND]);
        // a lineweight given meanwhile is kept, and shown when they are shown again
        typed(&mut app, "properties lineweight 2.0");
        typed(&mut app, "select none");
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), area, PALE_GREEN), 200);
        typed(&mut app, "lwdisplay on");
        let c = drawn(&app);
        assert_eq!([-3, -2, -1, 0, 1, 2, 3].map(|dy| c.get(bx, by + dy)), [PALE_GREEN; 7], "2 mm is eight pixels: seven full rows");
        assert!(!status_summary(&app).contains("lwdisplay"));
    }

    /// The pixels of exactly `color` that `text` takes when drawn alone.
    fn letters(text: &str, color: u32) -> usize {
        let mut alone = Canvas::new(400, 30);
        alone.text(0, 0, text, color, 2);
        count(&alone, Rect::new(0, 0, 400, 30), color)
    }

    #[test]
    fn the_properties_panel_shows_what_the_selection_has() {
        let mut app = two_layers();
        let (panel, layers) = (app.layout.props, app.layout.layers);
        let rows = app.prop_rows();
        let [layer, color, kind, width, scale] = [rows[0], rows[1], rows[2], rows[3], rows[4]];
        let c = drawn(&app);
        // under the layer panel, with its own background, an edge line along its top and
        // down its left side, and its heading
        assert_eq!((panel.x0, panel.x1, panel.y0, panel.y1), (layers.x0, layers.x1, layers.y1, app.layout.drawing.y1));
        assert_eq!(c.get(panel.x0 + 40, panel.y0), PANEL_EDGE);
        assert_eq!(c.get(panel.x0, panel.y0 + 40), PANEL_EDGE);
        assert_eq!(c.get(panel.x0 + 200, panel.y0 + 40), PANEL);
        let heading = Rect { y1: layer.row.y0, ..panel };
        assert_eq!(count(&c, heading, TEXT_STATUS_DIM), letters("Properties: no selection", TEXT_STATUS_DIM));
        // nothing selected: the names of the five properties, and no values, arrowheads or samples
        for (row, name) in [(layer, "Layer"), (color, "Color"), (kind, "Type"), (width, "Weight"), (scale, "Scale")] {
            assert_eq!(count(&c, row.label, TEXT_STATUS_DIM), letters(name, TEXT_STATUS_DIM), "{name}");
            let rest = Rect { x0: row.label.x1, ..row.row };
            assert_eq!(count(&c, rest, PANEL), (rest.w() * rest.h()) as usize, "{name}");
        }
        // one object of layer A: the name of its layer in the brightest text; bylayer for the
        // rest, less bright; a patch of the layer's red, a line of its line type and one of
        // its width; an arrowhead either side of each value
        typed(&mut app, "select 37,13");
        typed(&mut app, "");
        let c = drawn(&app);
        assert_eq!(count(&c, heading, TEXT_STATUS_DIM), letters("Properties: 1 object", TEXT_STATUS_DIM));
        assert_eq!(count(&c, layer.value, TEXT_INPUT), letters("A", TEXT_INPUT));
        for row in [color, kind, width] {
            assert_eq!(count(&c, row.value, TEXT_STATUS), letters("bylayer", TEXT_STATUS));
            assert_eq!(count(&c, row.value, TEXT_INPUT), 0);
        }
        // its line type scale is 1, no brighter than bylayer, and has no sample
        assert_eq!((count(&c, scale.value, TEXT_STATUS), count(&c, scale.value, TEXT_INPUT)), (letters("1", TEXT_STATUS), 0));
        assert_eq!(count(&c, scale.sample, PANEL), (scale.sample.w() * scale.sample.h()) as usize);
        for row in rows.iter() {
            assert_eq!(count(&c, row.back, MORE_MARK), 48, "six columns, from 13 pixels high down to 3");
            assert_eq!(count(&c, row.on, MORE_MARK), 48);
            // the one points left and the other right: each is highest at its blunt end
            let high = |cell: Rect, x: i32| (cell.y0..cell.y1).filter(|y| c.get(x, *y) == MORE_MARK).count();
            let (back, on) = ((row.back.x0 + row.back.x1) / 2, (row.on.x0 + row.on.x1) / 2);
            assert!(high(row.back, back + 2) > high(row.back, back - 2), "back");
            assert!(high(row.on, on - 2) > high(row.on, on + 1), "on");
        }
        assert_eq!(count(&c, color.sample, RED), 64 * 9, "a patch of the colour");
        assert_eq!(count(&c, kind.sample, RED), 64, "a whole line: the layer is continuous");
        assert_eq!(count(&c, width.sample, RED), 64);
        assert_eq!(count(&c, layer.sample, RED) + count(&c, layer.sample, BACKGROUND), 0, "the layer has no sample");
        // a colour of its own: its name in the brightest text, and the patch in that colour
        typed(&mut app, "properties color yellow");
        let c = drawn(&app);
        assert_eq!(count(&c, color.value, TEXT_INPUT), letters("yellow", TEXT_INPUT));
        assert_eq!(count(&c, color.value, TEXT_STATUS), 0);
        assert_eq!((count(&c, color.sample, 0xffe04a), count(&c, color.sample, RED)), (64 * 9, 0));
        // the samples of line type and lineweight are drawn in the colour the object has
        assert_eq!(count(&c, kind.sample, 0xffe04a), 64);
        // a line type and a lineweight of its own: dashes in the one sample, a heavy line in the other
        typed(&mut app, "properties type center");
        typed(&mut app, "properties lineweight 1.0");
        let c = drawn(&app);
        assert_eq!(count(&c, kind.value, TEXT_INPUT), letters("center", TEXT_INPUT));
        assert_eq!(count(&c, width.value, TEXT_INPUT), letters("1.00 mm", TEXT_INPUT));
        let line: Vec<bool> = (kind.sample.x0..kind.sample.x1).map(|x| c.get(x, (kind.sample.y0 + kind.sample.y1) / 2) == 0xffe04a).collect();
        assert_eq!(line.windows(2).filter(|pair| !pair[0] && pair[1]).count(), 3, "long, short, long: {line:?}");
        let across = (width.sample.x0 + width.sample.x1) / 2;
        let wide = (width.sample.y0..width.sample.y1).filter(|y| c.get(across, *y) == 0xffe04a).count();
        let faint = (width.sample.y0..width.sample.y1).filter(|y| ![BACKGROUND, 0xffe04a, PANEL].contains(&c.get(across, *y))).count();
        assert_eq!((wide, faint), (3, 2), "1 mm is four wide: three full rows and a fainter one either side");
        // the line of the other layer as well: the layer varies, and so does each of the
        // rest; "varies" is in the dimmest text, and nothing that differs has a sample
        // (all but the line type scale, which is 1 for both: one of them gets its own first)
        typed(&mut app, "properties scale 0.5");
        assert_eq!(count(&drawn(&app), scale.value, TEXT_INPUT), letters("0.5", TEXT_INPUT), "its own, in the brightest text");
        // (and the other layer is made lighter than the 1 mm this line has of its own)
        typed(&mut app, "layer lineweight B 0.7");
        typed(&mut app, "select 37,33");
        typed(&mut app, "");
        let c = drawn(&app);
        assert_eq!(count(&c, heading, TEXT_STATUS_DIM), letters("Properties: 2 objects", TEXT_STATUS_DIM));
        for row in rows.iter() {
            let value = Rect { x1: row.sample.x1, ..row.value };
            assert_eq!(count(&c, value, TEXT_STATUS_DIM), letters("varies", TEXT_STATUS_DIM), "{:?}", row.prop);
            assert_eq!(count(&c, value, TEXT_INPUT) + count(&c, value, TEXT_STATUS) + count(&c, value, BACKGROUND), 0);
            assert_eq!(count(&c, row.back, MORE_MARK), 48);
        }
        // both with the same lineweight of their own: one value again, with its sample, drawn in
        // the colour of the text since the two differ in colour
        typed(&mut app, "properties lineweight 0.5");
        let c = drawn(&app);
        assert_eq!(count(&c, width.value, TEXT_INPUT), letters("0.50 mm", TEXT_INPUT));
        assert!(count(&c, width.sample, TEXT_STATUS) >= 64);
        assert_eq!(count(&c, width.sample, 0xffe04a) + count(&c, width.sample, PALE_GREEN), 0);
        // both taking their colour from their layers, which are not the same colour: bylayer, and no patch
        typed(&mut app, "properties color bylayer");
        let c = drawn(&app);
        assert_eq!(count(&c, color.value, TEXT_STATUS), letters("bylayer", TEXT_STATUS));
        assert_eq!(count(&c, color.sample, BACKGROUND), 0);
        // nothing of the drawing shows through, and the layer panel above is as it was
        assert_eq!(count(&c, panel, SELECTED), 0);
        assert_eq!(count(&c, layers, LAMP_ON), 3 * 117);
        // the panel goes with the layer panel
        typed(&mut app, "layer panel off");
        assert!(app.prop_rows().is_empty());
        assert_eq!(count(&drawn(&app), Rect::new(0, 0, 1280, 612), PANEL), 0);
    }

    #[test]
    fn a_long_layer_name_runs_on_over_where_the_other_rows_have_their_sample() {
        let mut app = App::new(1280, 800, 2);
        for line in ["layer new ABCDEFGHIJKLMNOP red 0.25", "layer set ABCDEFGHIJKLMNOP", "line 12,13 62,13", "", "select last", ""] {
            typed(&mut app, line);
        }
        let row = app.prop_rows()[0];
        let c = drawn(&app);
        let name = Rect { x1: row.sample.x1, ..row.value };
        assert_eq!(count(&c, name, TEXT_INPUT), letters("ABCDEFGHIJKLMNOP", TEXT_INPUT));
        assert_eq!(count(&c, row.on, TEXT_INPUT), 0, "and stops short of the arrowhead");
        assert_eq!(count(&c, row.on, MORE_MARK), 48);
    }

    #[test]
    fn a_dimension_is_drawn_with_its_lines_its_arrowheads_and_its_number() {
        let mut app = app_at_4px();
        typed(&mut app, "line 10.125,30.125 60.125,30.125");
        typed(&mut app, "");
        let bare = count(&drawn(&app), app.layout.drawing, ENTITY);
        typed(&mut app, "dim 10.125,30.125 60.125,30.125 @0,-10");
        let c = drawn(&app);
        // the dimension line, 10 below the line: row 397 from column 40 to 240
        for x in [41, 100, 200, 239] {
            assert_eq!(c.get(x, 397), ENTITY, "{x}");
        }
        assert_ne!(c.get(30, 397), ENTITY);
        assert_ne!(c.get(250, 397), ENTITY);
        // an extension line down from each end: 1 unit clear of the line, 1.5 past the dimension line
        for x in [40, 240] {
            assert_eq!(c.get(x, 380), ENTITY, "{x}");
            assert_eq!(c.get(x, 402), ENTITY, "{x}");
            assert_ne!(c.get(x, 359), ENTITY, "the gap at {x}");
            assert_ne!(c.get(x, 406), ENTITY, "{x}");
        }
        // an arrowhead inside each end, 12 pixels long and 4 across at its back
        for (back, tip) in [(52, 42), (228, 238)] {
            assert_eq!(count(&c, Rect::new(back, 394, 1, 7), ENTITY), 5, "the back of the arrowhead at column {back}");
            assert_eq!(count(&c, Rect::new(tip, 394, 1, 7), ENTITY), 1, "near its tip at column {tip}");
        }
        // the number, 50, over the middle: 3.5 units high, 1 above the line
        let number = Rect::new(128, 379, 26, 15);
        let digits = count(&c, number, ENTITY);
        assert!((40..=80).contains(&digits), "{digits}");
        assert_eq!(count(&c, Rect::new(60, 375, 60, 20), ENTITY), 0, "nothing beside the number");
        assert_eq!(count(&c, Rect::new(160, 375, 60, 20), ENTITY), 0);
        assert_eq!(count(&c, Rect::new(128, 365, 26, 12), ENTITY), 0, "nor above it");
        let all = count(&c, app.layout.drawing, ENTITY);
        assert!(all > bare + 200 + 2 * 40 + digits, "{all} against {bare}");

        // selected, all of it is in the colour of the selection
        typed(&mut app, "select last");
        typed(&mut app, "");
        let c = drawn(&app);
        assert_eq!(c.get(100, 397), SELECTED);
        assert_eq!(c.get(40, 380), SELECTED);
        assert!(count(&c, number, SELECTED) >= digits);
    }

    #[test]
    fn a_dimension_being_placed_is_shown_dashed_where_a_click_would_put_it() {
        let mut app = app_at_4px();
        typed(&mut app, "line 10.125,30.125 60.125,30.125");
        typed(&mut app, "");
        typed(&mut app, "dim 10.125,30.125 60.125,30.125");
        assert_eq!(count(&drawn(&app), app.layout.drawing, PREVIEW), 0);
        // the mouse 10 units below the line
        app.handle(Event::MouseMove { x: 140, y: 397 });
        let c = drawn(&app);
        let line = count(&c, Rect::new(56, 397, 170, 1), PREVIEW);
        assert!((55..=95).contains(&line), "{line} dashed pixels along the dimension line");
        assert!(count(&c, Rect::new(120, 379, 40, 15), PREVIEW) > 20, "and the number it would read");
        assert_eq!(count(&c, app.layout.drawing, ENTITY), count(&drawn(&app_with_line()), app.layout.drawing, ENTITY), "nothing is drawn yet");
        // told to measure up, where there is nothing to: no dimension is shown
        typed(&mut app, "v");
        assert_eq!(count(&drawn(&app), Rect::new(0, 0, 800, 390), PREVIEW), 0);
        typed(&mut app, "h");
        // the click below makes it
        app.handle(Event::MouseDown { button: Button::Left, x: 140, y: 397, shift: false });
        assert_eq!(app.drawing.entities.len(), 2);
        // with the mouse still on it, it is what a click would select
        assert_eq!(drawn(&app).get(100, 397), MARKED);
        app.handle(Event::MouseMove { x: 400, y: 100 });
        assert_eq!(drawn(&app).get(100, 397), ENTITY);
    }

    /// How many pixels of `r` are not what they are in `before`.
    fn changed(c: &Canvas, before: &Canvas, r: Rect) -> usize {
        let mut n = 0;
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                n += (c.get(x, y) != before.get(x, y)) as usize;
            }
        }
        n
    }

    #[test]
    fn a_diameter_is_drawn_across_its_circle_with_the_diameter_sign_before_its_number() {
        let mut app = app_at_4px();
        // a hole 80 pixels across about pixel 200,237
        typed(&mut app, "circle 50.125,60.125 10");
        let before = drawn(&app);
        typed(&mut app, "dimdiameter 60.125,60.125 @30,0");
        let c = drawn(&app);
        // the line: right across the hole on row 237 and on to the end of the text
        for x in [165, 200, 236, 260, 300, 330] {
            assert_eq!(c.get(x, 237), ENTITY, "{x}");
        }
        assert_ne!(c.get(150, 237), ENTITY);
        assert_ne!(c.get(345, 237), ENTITY);
        // an arrowhead inside each side of the hole, 12 pixels long
        for (back, tip) in [(172, 162), (228, 238)] {
            assert_eq!(count(&c, Rect::new(back, 234, 1, 7), ENTITY), 5, "the back of the arrowhead at column {back}");
            assert_eq!(count(&c, Rect::new(tip, 234, 1, 7), ENTITY), 1, "near its tip at column {tip}");
        }
        // the text, 35 pixels wide over column 320 and 14 high above row 233: the diameter
        // sign, a ring with a stroke through its middle, and 20, whose zero has nothing in it
        let sign = changed(&c, &before, Rect::new(302, 218, 11, 16));
        assert!((50..=110).contains(&sign), "{sign} pixels of the diameter sign");
        assert_ne!(c.get(307, 226), before.get(307, 226), "the stroke through the middle of the sign");
        assert_eq!(c.get(333, 226), before.get(333, 226), "the middle of the zero");
        assert!(changed(&c, &before, Rect::new(315, 218, 24, 16)) > 40, "the two digits");
        assert_eq!(changed(&c, &before, Rect::new(250, 215, 45, 18)), 0, "nothing beside the text");
        assert_eq!(changed(&c, &before, Rect::new(300, 200, 45, 15)), 0, "nor above it");
    }

    #[test]
    fn an_angle_is_drawn_as_an_arc_with_the_degree_sign_after_its_number() {
        let mut app = app_at_4px();
        // two lines from pixel 400,397: 240 pixels to the right and 160 up
        typed(&mut app, "line 160.125,20.125 100.125,20.125 100.125,60.125");
        typed(&mut app, "");
        let before = drawn(&app);
        typed(&mut app, "dimangular 130,20.125 100.125,40 @30<45");
        let c = drawn(&app);
        assert_eq!(app.drawing.entities[2].reads().unwrap(), "90\u{b0}");
        // the arc, 120 pixels from the corner, meets the level line on column 520 and the
        // upright one on row 277, and is half way between them at 45 degrees
        assert!(changed(&c, &before, Rect::new(516, 380, 8, 12)) > 6, "the arc and its arrowhead at the level line");
        assert!(changed(&c, &before, Rect::new(400, 274, 12, 8)) > 6, "and at the upright one");
        assert!(changed(&c, &before, Rect::new(482, 310, 6, 6)) > 3, "the middle of the arc");
        assert_eq!(changed(&c, &before, Rect::new(410, 310, 50, 70)), 0, "nothing between the arc and the corner");
        // the number is outside the arc, along it, and after it comes the degree sign: a
        // ring 5 pixels across with nothing in its middle
        let ring = changed(&c, &before, Rect::new(501, 306, 9, 9));
        assert!((8..=40).contains(&ring), "{ring} pixels of the degree sign");
        assert_eq!(c.get(505, 310), before.get(505, 310), "the middle of the degree sign");
        assert!(changed(&c, &before, Rect::new(484, 290, 30, 30)) > 50, "the number");
        assert_eq!(changed(&c, &before, Rect::new(530, 250, 100, 100)), 0, "nothing further out");
    }

    fn app_with_line() -> App {
        let mut app = app_at_4px();
        typed(&mut app, "line 10.125,30.125 60.125,30.125");
        typed(&mut app, "");
        app
    }

    #[test]
    fn the_dimension_style_panel_shows_the_styles_and_the_settings_of_the_current_one() {
        let mut app = App::new(1280, 800, 2);
        let without = drawn(&app);
        typed(&mut app, "dimstyle new ISO");
        typed(&mut app, "dimstyle set ISO");
        let c = drawn(&app);
        let (panel, rows, settings) = (app.layout.styles, app.style_rows(), app.setting_rows());
        // the panel's own ground, with a line down its left and along its top
        assert_eq!(count(&c, Rect { x1: panel.x0 + 1, ..panel }, PANEL_EDGE), panel.h() as usize);
        assert_eq!(count(&c, Rect { y1: panel.y0 + 1, ..panel }, PANEL_EDGE), panel.w() as usize);
        assert_eq!(count(&c, panel, BACKGROUND), 0);
        assert!(count(&c, panel, PANEL) > (panel.w() * panel.h()) as usize * 3 / 4);
        // both headings in the dim grey of a heading
        let heading = Rect { y0: panel.y0 + 1, y1: rows[0].row.y0 - 1, ..panel };
        assert!(count(&c, heading, TEXT_STATUS_DIM) > 150 && count(&c, app.settings_heading_row().unwrap(), TEXT_STATUS_DIM) > 150);
        // the current style has the mark and its name bright; the other neither
        assert_eq!((count(&c, rows[1].mark, TEXT_PROMPT), count(&c, rows[0].row, TEXT_PROMPT)), (48, 0));
        assert!(count(&c, rows[1].name, TEXT_INPUT) > 30 && count(&c, rows[1].name, TEXT_STATUS) == 0);
        assert!(count(&c, rows[0].name, TEXT_STATUS) > 80 && count(&c, rows[0].name, TEXT_INPUT) == 0);
        assert!(count(&c, rows[0].units, TEXT_STATUS_DIM) > 20, "mm");
        // each setting: what it is, its value bright between two arrowheads
        for row in &settings {
            assert!(count(&c, row.label, TEXT_STATUS_DIM) > 30, "{:?}", row.setting);
            assert!(count(&c, row.value, TEXT_INPUT) > 8, "{:?}", row.setting);
            assert_eq!((count(&c, row.back, MORE_MARK), count(&c, row.on, MORE_MARK)), (48, 48), "{:?}", row.setting);
            assert_eq!(count(&c, row.row, PROMPT_ROW), 0, "{:?}", row.setting);
        }
        // a setting changed is written anew in its own row and nowhere else in the panel
        typed(&mut app, "dimstyle units ISO inch fractional");
        let after = drawn(&app);
        let units = settings[4].row;
        assert!(changed(&after, &c, units) > 100);
        assert_eq!(changed(&after, &c, Rect { y1: units.y0, y0: settings[0].row.y0, ..panel }), changed(&after, &c, settings[3].row));
        assert!(changed(&after, &c, settings[3].row) > 20, "the decimals now say what fraction they stand for");
        assert!(changed(&after, &c, rows[1].units) > 50, "and the row of the style says inch frac");
        assert_eq!(changed(&after, &c, rows[0].row), 0);
        // while a value is asked for its row is lit, and no other
        typed(&mut app, "dimstyle gap ISO");
        let asking = drawn(&app);
        for row in &settings {
            assert_eq!(count(&asking, row.row, PROMPT_ROW) > 1000, row.setting == crate::dimstyle::Setting::Gap, "{:?}", row.setting);
        }
        typed(&mut app, "2");
        assert_eq!(count(&drawn(&app), settings[2].row, PROMPT_ROW), 0);
        // the settings shown are those of the current style: Standard's after a click on it
        typed(&mut app, "dimstyle set Standard");
        let c = drawn(&app);
        assert_eq!((count(&c, rows[0].mark, TEXT_PROMPT), count(&c, rows[1].mark, TEXT_PROMPT)), (48, 0));
        assert!(changed(&c, &after, settings[4].row) > 100, "mm decimal again");
        // the buttons, lit while they ask
        let buttons = app.style_buttons();
        for (button, rect) in &buttons {
            assert!(text_width(button.label(), 2) <= rect.w() - 4, "{} fits its box", button.label());
            assert!(count(&c, *rect, TEXT_STATUS) > 20 * button.label().len(), "{} is written", button.label());
            assert_eq!(count(&c, *rect, TEXT_PROMPT), 0);
        }
        typed(&mut app, "dimstyle rename");
        let c = drawn(&app);
        for (button, rect) in &buttons {
            assert_eq!(count(&c, *rect, TEXT_PROMPT) > 0, button.label() == "Rename", "{}", button.label());
        }
        typed(&mut app, "ISO");
        typed(&mut app, "ISO-25");
        // nothing of it is outside its place: with the one style it began with, the window is as it was
        typed(&mut app, "dimstyle delete ISO-25");
        let c = drawn(&app);
        let all = Rect { x0: 0, y0: 0, x1: app.layout.panel.x1, y1: app.layout.drawing.y1 };
        assert_eq!(changed(&c, &without, all), 0);
    }

    #[test]
    fn dimensions_are_drawn_in_the_sizes_of_their_style() {
        let mut app = App::new(1280, 800, 2);
        typed(&mut app, "line 0,0 100,0");
        typed(&mut app, "");
        typed(&mut app, "dim 0,0 100,0 50,-20");
        typed(&mut app, "dimstyle new BIG");
        typed(&mut app, "dimstyle set BIG");
        typed(&mut app, "dim 0,0 100,0 50,-50");
        typed(&mut app, "zoom extents");
        let before = drawn(&app);
        // the strip of the drawing area between two levels of the drawing
        let strip = |app: &App, low: f64, high: f64| {
            let area = app.layout.drawing;
            Rect { y0: pixel_of(app, 0.0, high).1 + 1, y1: pixel_of(app, 0.0, low).1, ..area }
        };
        // both numbers are 3.5 high, from 1 above their dimension lines
        let ink = |c: &Canvas, r: Rect| (r.w() * r.h()) as usize - count(c, r, BACKGROUND) - count(c, r, GRID);
        typed(&mut app, "dimstyle text BIG 9");
        let after = drawn(&app);
        // the number of the lower dimension reaches up to 10 above its line, where there was nothing
        let above = strip(&app, -45.0, -40.5);
        assert!(changed(&after, &before, above) > 40, "{}", changed(&after, &before, above));
        // and the upper dimension, in the other style, is as it was, with all above it
        let upper = strip(&app, -25.0, 10.0);
        assert_eq!(changed(&after, &before, upper), 0);
        // longer arrowheads: more of them beside the ends of the dimension line
        typed(&mut app, "dimstyle arrow BIG 12");
        let longer = drawn(&app);
        let line = strip(&app, -53.0, -47.0);
        assert!(ink(&longer, line) > ink(&after, line) + 60, "{} {}", ink(&longer, line), ink(&after, line));
        assert_eq!(changed(&longer, &after, upper), 0);
        // rounding rewrites the number and moves nothing else
        typed(&mut app, "dimstyle text Standard 3.5");
        typed(&mut app, "select 0,0");
        typed(&mut app, "");
        typed(&mut app, "scale 0,0 1.004");
        typed(&mut app, "select none");
        assert_eq!(app.drawing.entities[1].reads().unwrap(), "100.4");
        typed(&mut app, "dimstyle decimals Standard 0");
        assert_eq!(app.drawing.entities[1].reads().unwrap(), "100");
        assert_eq!(app.drawing.entities[1].measures(), Some(100.4));
    }

    #[test]
    fn a_text_is_drawn_in_strokes_whole_whatever_its_line_type_and_dashed_while_it_is_typed() {
        let mut app = app_at_4px();
        // an L six high from 50.125,30.125: its upright on column 200 from row 333 down to
        // row 357, where its foot runs to column 216
        typed(&mut app, "text 50.125,30.125 6 0 L");
        let c = drawn(&app);
        let (upright, foot) = (Rect::new(200, 333, 1, 25), Rect::new(200, 357, 17, 1));
        let (up, along) = (count(&c, upright, ENTITY), count(&c, foot, ENTITY));
        assert!((23..=25).contains(&up) && (15..=17).contains(&along), "{up} {along}");
        // and nothing else: the corner is in both
        assert_eq!(count(&c, app.layout.drawing, ENTITY), up + along - 1);

        // on a layer of dashes it is drawn whole, in the colour of the layer
        typed(&mut app, "layer new A red 0.25 hidden");
        typed(&mut app, "select last");
        typed(&mut app, "properties layer A");
        typed(&mut app, "select none");
        // (a line of 0.25 mm ends a pixel sooner than a hairline does)
        let c = drawn(&app);
        assert!(count(&c, upright, RED) >= up - 1 && count(&c, foot, RED) >= along - 1, "{} {}", count(&c, upright, RED), count(&c, foot, RED));

        // selected, it is in the colour of the selection
        typed(&mut app, "select 51,32");
        typed(&mut app, "");
        assert_eq!(app.commands.selection(), [0]);
        assert!(count(&drawn(&app), upright, SELECTED) >= up - 1);
        typed(&mut app, "select none");

        // the words of the next one show where they will be written while they are typed:
        // dashed, in the colour of the rubber band, with the mouse nowhere near
        typed(&mut app, "text 100.125,30.125 6 0");
        let before = drawn(&app);
        app.handle(Event::Text("L".to_string()));
        let c = drawn(&app);
        let (upright, foot) = (Rect::new(400, 333, 1, 25), Rect::new(400, 357, 17, 1));
        // (the corner is in both)
        let shown = count(&c, upright, PREVIEW) + count(&c, foot, PREVIEW) - (c.get(400, 357) == PREVIEW) as usize;
        assert!(shown >= 15 && shown < up + along - 1, "{shown} pixels of the L that is being typed");
        assert_eq!(count(&c, app.layout.drawing, PREVIEW), shown);
        assert_eq!(count(&before, app.layout.drawing, PREVIEW), 0);
        // rubbed out again, it is gone; entered, it is drawn
        app.handle(Event::Backspace);
        assert_eq!(count(&drawn(&app), app.layout.drawing, PREVIEW), 0);
        typed(&mut app, "L");
        let c = drawn(&app);
        assert_eq!((count(&c, upright, ENTITY), count(&c, foot, ENTITY), count(&c, app.layout.drawing, PREVIEW)), (up, along, 0));
    }

    #[test]
    fn a_solid_hatch_is_filled_under_its_outline_and_a_ruled_one_drawn_line_by_line() {
        // a plate from 20,20 to 60,50 on a red layer, with a hole of radius 5 in its middle:
        // columns 80 to 240, rows 278 to 398, the hole 20 pixels in radius about 160,338
        let mut app = app_at_4px();
        typed(&mut app, "layer new A red 0.25");
        typed(&mut app, "layer set A");
        typed(&mut app, "rectangle 20,20 60,50");
        typed(&mut app, "circle 40,35 5");
        typed(&mut app, "layer set 0");
        let plate = Rect::new(81, 279, 158, 118);
        assert_eq!(count(&drawn(&app), plate, ENTITY), 0);
        typed(&mut app, "hatch solid 25,25");
        typed(&mut app, "");
        let c = drawn(&app);
        // every pixel inside the outline but those of the hole and its edge
        let filled = count(&c, plate, ENTITY);
        let hole = std::f64::consts::PI * 400.0;
        assert!((filled as f64 - (158.0 * 118.0 - hole)).abs() < 150.0, "{filled} pixels filled");
        assert_eq!((c.get(100, 300), c.get(230, 390)), (ENTITY, ENTITY));
        assert_ne!(c.get(160, 338), ENTITY);
        assert_ne!(c.get(170, 345), ENTITY);
        // nothing of it outside the plate
        assert_eq!(count(&c, app.layout.drawing, ENTITY), count(&c, Rect::new(78, 276, 164, 124), ENTITY));
        // the outline and the hole, drawn before the hatch, lie on top of it in their red
        // (the edge of the hole is smoothed into the fill on one side and the background on the other)
        let reddish = |x: i32, y: i32| (c.get(x, y) >> 16) > 200 && ((c.get(x, y) >> 8) & 0xff) < 200;
        let ring = (313..363).flat_map(|y| (135..185).map(move |x| (x, y))).filter(|&(x, y)| reddish(x, y)).count();
        let edge = count(&c, Rect::new(78, 290, 5, 90), RED);
        assert!(edge >= 85 && ring >= 100, "{edge} {ring}");

        // selected, it is tinted with the colour of the selection, and the outline under the
        // tint still shows, in its red tinted as much
        typed(&mut app, "select 25,25");
        typed(&mut app, "");
        assert_eq!(app.commands.selection(), [2]);
        let c = drawn(&app);
        assert_eq!(c.get(100, 300), mix(ENTITY, SELECTED, 0.5));
        assert!(count(&c, Rect::new(78, 290, 5, 90), mix(RED, SELECTED, 0.5)) >= 85);
        typed(&mut app, "select none");

        // a ruled one beside it: upright lines 10 apart, at x = 80, 90 and 100, on columns
        // 320, 360 and 400, from the bottom of its plate to the top
        typed(&mut app, "rectangle 70,20 110,50");
        typed(&mut app, "hatch lines angle 90 spacing 10 75,25");
        typed(&mut app, "");
        let c = drawn(&app);
        let across = |row: i32| (285..436).filter(|&x| c.get(x, row) == ENTITY).collect::<Vec<_>>();
        for row in [290, 338, 390] {
            let columns = across(row);
            assert_eq!(columns.len(), 3, "row {row}: {columns:?}");
            for (column, at) in columns.iter().zip([320, 360, 400]) {
                assert!((column - at).abs() <= 1, "row {row}: {columns:?}");
            }
        }
    }

    #[test]
    fn hatch_shows_the_area_a_click_would_take_and_rings_a_gap_it_finds() {
        let mut app = app_at_4px();
        typed(&mut app, "rectangle 20,20 60,50");
        // four lines round a square, the last stopping 2 short: the gap is from 70,20 to 70,22
        typed(&mut app, "line 70,20 110,20 110,50 70,50 70,22");
        typed(&mut app, "");
        typed(&mut app, "hatch");
        let drawing = app.layout.drawing;
        assert_eq!(count(&drawn(&app), drawing, PREVIEW), 0);
        // the mouse in the plate: its outline dashed in the colour of the rubber band
        app.handle(Event::MouseMove { x: 160, y: 338 });
        let c = drawn(&app);
        let shown = count(&c, drawing, PREVIEW);
        assert!((250..=450).contains(&shown), "{shown} pixels of the outline a click would hatch");
        assert_eq!(count(&c, Rect::new(85, 283, 150, 110), PREVIEW), 0);
        // in the square that does not close, and outside both: nothing to show
        for (x, y) in [(360, 338), (30, 30)] {
            app.handle(Event::MouseMove { x, y });
            assert_eq!(count(&drawn(&app), drawing, PREVIEW), 0);
        }
        assert_eq!(count(&drawn(&app), drawing, GAP), 0);
        // a point in the square: refused, and the gap ringed about 280,394 on the screen,
        // 14 pixels at the least in radius at this size of window, which doubles everything
        typed(&mut app, "90,35");
        let c = drawn(&app);
        let ring = Rect::new(280 - 34, 394 - 34, 68, 68);
        let ringed = count(&c, ring, GAP);
        assert!(ringed > 500, "{ringed} pixels of the ring");
        assert_eq!(count(&c, drawing, GAP), ringed);
        // the middle of the ring is the gap itself, with a line across it; the ring is clear of it
        assert_eq!(c.get(280, 394), GAP);
        assert_ne!(c.get(280 + 15, 394), GAP);
        // the next point takes the ring away, and so does leaving the command
        typed(&mut app, "25,25");
        assert_eq!(count(&drawn(&app), drawing, GAP), 0);
        typed(&mut app, "90,35");
        assert!(count(&drawn(&app), drawing, GAP) > 500);
        app.handle(Event::Escape);
        assert_eq!(count(&drawn(&app), drawing, GAP), 0);
    }

    #[test]
    fn a_leader_is_drawn_with_its_line_its_arrowhead_and_its_note_and_dashed_while_its_note_is_typed() {
        let mut app = app_at_4px();
        // a level line, and a leader from 40.125,10.125 on it straight up to 40.125,40.125
        // and across to 60.125,40.125, with its note 6 high: column 160 from row 437 up to
        // row 317, and that row on to column 240
        typed(&mut app, "line 20.125,10.125 80.125,10.125");
        typed(&mut app, "");
        typed(&mut app, "dimstyle text Standard 6");
        typed(&mut app, "leader 40.125,10.125 40.125,40.125 60.125,40.125");
        assert_eq!(app.commands.prompt(), "leader - the note:");
        let (upright, level) = (Rect::new(160, 318, 1, 100), Rect::new(161, 317, 79, 1));
        // the points are given and the note is not: the line is shown dashed, with the
        // mouse nowhere near, and nothing of it is drawn yet
        let c = drawn(&app);
        let (up, along) = (count(&c, upright, PREVIEW), count(&c, level, PREVIEW));
        assert!((40..=75).contains(&up) && (30..=60).contains(&along), "{up} {along}");
        assert_eq!(count(&c, upright, ENTITY) + count(&c, level, ENTITY), 0);
        // the note as it is typed: an L from a gap past the end of the line, half its
        // height below it, so its upright is on column 244 from row 305 down to row 329
        app.handle(Event::Text("L".to_string()));
        let c = drawn(&app);
        let (stem, foot) = (Rect::new(244, 305, 1, 25), Rect::new(245, 329, 16, 1));
        let shown = count(&c, stem, PREVIEW) + count(&c, foot, PREVIEW);
        assert!((15..40).contains(&shown), "{shown} pixels of the L that is being typed");
        // entered, all of it is drawn whole
        app.handle(Event::Enter);
        assert!(app.commands.idle());
        let c = drawn(&app);
        assert_eq!(count(&c, app.layout.drawing, PREVIEW), 0);
        assert_eq!((count(&c, upright, ENTITY), count(&c, level, ENTITY)), (100, 79));
        let written = (count(&c, stem, ENTITY), count(&c, foot, ENTITY));
        assert!((23..=25).contains(&written.0) && (15..=16).contains(&written.1), "{written:?}");
        // the arrowhead: its tip on the line, its back 3 up the leader, half a unit to each
        // side, so 12 rows up it is 2 pixels either side of the column and nearer the tip less
        assert!(count(&c, Rect::new(158, 425, 5, 1), ENTITY) >= 4, "{}", count(&c, Rect::new(158, 425, 5, 1), ENTITY));
        assert_eq!(count(&c, Rect::new(150, 424, 7, 3), ENTITY) + count(&c, Rect::new(164, 424, 7, 3), ENTITY), 0);
        assert_eq!(count(&c, Rect::new(150, 400, 10, 20), ENTITY) + count(&c, Rect::new(161, 400, 10, 20), ENTITY), 0);
        // on a layer of dashes it is drawn whole, in the colour of the layer, and selected in that of the selection
        typed(&mut app, "layer new A red 0.25 hidden");
        typed(&mut app, "select 50,40.125");
        typed(&mut app, "properties layer A");
        typed(&mut app, "select none");
        let c = drawn(&app);
        assert!(count(&c, upright, RED) >= 98 && count(&c, level, RED) >= 77, "{} {}", count(&c, upright, RED), count(&c, level, RED));
        typed(&mut app, "select 50,40.125");
        typed(&mut app, "");
        assert_eq!(app.commands.selection(), [1]);
        assert!(count(&drawn(&app), level, SELECTED) >= 77);
    }

    /// An inserted block is drawn as the objects it was made of would be
    /// if they were drawn where it puts them: each part in the colour,
    /// the width and the dashes of its own layer, lit when the insert is
    /// selected, and gone when its layer is off.
    #[test]
    fn an_inserted_block_is_drawn_as_its_parts_would_be_there() {
        let made = |last: &[&str]| {
            let mut app = App::new(1280, 800, 2);
            let first = ["layer new HOLES red 0.5 center", "rectangle 0,0 60,40", "layer set HOLES", "circle 40,20 12", "select last", "properties scale 0.5", "select none"];
            for line in first.iter().chain(["text 5,5 4 0 PLATE", "layer set 0", "select all", "block PLATE 0,0", "select none", "lwdisplay on"].iter()).chain(last) {
                typed(&mut app, line);
            }
            app.handle(Event::Escape);
            assert!(app.commands.log.iter().all(|line| line.kind != crate::commands::LogKind::Error));
            app
        };
        let mut inserted = made(&["insert PLATE 100.5,-60.25"]);
        let mut copied = made(&["select all", "copy 0,0 100.5,-60.25", "select none"]);
        assert_eq!((inserted.drawing.entities.len(), copied.drawing.entities.len()), (4, 6));
        let area = inserted.layout.drawing;
        let same = |a: &App, b: &App| {
            let (a, b) = (drawn(a), drawn(b));
            (area.y0..area.y1).all(|y| (area.x0..area.x1).all(|x| a.get(x, y) == b.get(x, y)))
        };
        // red and dashed where the hole is, thin and white where the plate is
        let c = drawn(&inserted);
        let red = inserted.drawing.layers[1].color;
        let (x0, y0) = inserted.view.to_screen(Point::new(125.0, -45.0));
        let hole = Rect::new(area.x0 + x0 as i32, area.y0 + y0 as i32 - (30.0 * inserted.view.scale) as i32, (30.0 * inserted.view.scale) as i32, (30.0 * inserted.view.scale) as i32);
        assert!(count(&c, hole, red) > 40, "{}", count(&c, hole, red));
        assert!(same(&inserted, &copied));
        // selected, all of it is lit as the copies are
        typed(&mut inserted, "select 130.5,-60.25");
        for line in ["select w 95,-65 165,-15"] {
            typed(&mut copied, line);
        }
        assert_eq!((inserted.commands.selection().len(), copied.commands.selection().len()), (1, 3));
        assert!(count(&drawn(&inserted), hole, SELECTED) > 40 && count(&drawn(&inserted), hole, red) == 0);
        assert!(same(&inserted, &copied));
        // with the layer of the hole off, the hole of the insert is not drawn either
        for app in [&mut inserted, &mut copied] {
            typed(app, "select none");
            typed(app, "layer off HOLES");
            app.handle(Event::Escape);
        }
        assert_eq!(count(&drawn(&inserted), hole, red), 0);
        assert!(same(&inserted, &copied));
        // and with the layer the insert is on off, nothing of it is
        for line in ["layer on HOLES", "layer new PARTS", "select 130.5,-60.25", "properties layer PARTS", "select none", "layer off PARTS"] {
            typed(&mut inserted, line);
        }
        inserted.handle(Event::Escape);
        for line in ["layer on HOLES", "select w 95,-65 165,-15", "delete"] {
            typed(&mut copied, line);
        }
        copied.handle(Event::Escape);
        assert_eq!(count(&drawn(&inserted), hole, red), 0);
        assert!(same(&inserted, &copied));
    }

    /// A block put in at an angle is drawn as its objects would be if
    /// they were copied to its point and rotated about it by that angle:
    /// its text reads turned and the dashes of its hole run round the
    /// hole where that is now. While `insert` asks for the angle, the
    /// block is shown on its point, turned the way the mouse is from it.
    #[test]
    fn a_turned_block_is_drawn_as_its_parts_rotated_would_be() {
        let made = |last: &[&str]| {
            let mut app = App::new(1280, 800, 2);
            let first = ["layer new HOLES red 0.5 center", "rectangle 0,0 60,40", "layer set HOLES", "circle 40,20 12", "select last", "properties scale 0.5", "select none"];
            for line in first.iter().chain(["text 5,5 4 0 PLATE", "layer set 0", "select all", "block PLATE 0,0", "select none", "lwdisplay on"].iter()).chain(last) {
                typed(&mut app, line);
            }
            assert!(app.commands.log.iter().all(|line| line.kind != crate::commands::LogKind::Error));
            app
        };
        let area = made(&[]).layout.drawing;
        let same = |a: &App, b: &App| {
            let (a, b) = (drawn(a), drawn(b));
            (area.y0..area.y1).all(|y| (area.x0..area.x1).all(|x| a.get(x, y) == b.get(x, y)))
        };
        let unturned = made(&["insert PLATE 100.5,-60.25"]);
        for angle in ["90", "180", "-90", "30", "-112.5"] {
            let turned = made(&[&format!("insert PLATE 100.5,-60.25 {angle}")]);
            let rotated = made(&["select all", "copy 0,0 100.5,-60.25", "select none", "select w 95,-65 165,-15", &format!("rotate 100.5,-60.25 {angle}"), "select none"]);
            assert_eq!((turned.drawing.entities.len(), rotated.drawing.entities.len()), (4, 6), "{angle}");
            assert!(same(&turned, &rotated), "{angle}");
            assert!(!same(&turned, &unturned), "{angle}");
        }
        // the part of the screen that shows these points of the drawing
        let shows = |app: &App, x0: f64, y0: f64, x1: f64, y1: f64| {
            let ((left, bottom), (right, top)) = (app.view.to_screen(Point::new(x0, y0)), app.view.to_screen(Point::new(x1, y1)));
            Rect::new(area.x0 + left as i32, area.y0 + top as i32, (right - left) as i32, (bottom - top) as i32)
        };
        // asked for the angle with the mouse above the point, the block is shown stood on end
        // to the left of the point; with the mouse to the right, as it was made. Ortho makes
        // the two a quarter turn and none, to the degree
        let mut asking = made(&["zoom w 0,-130 200,10", "ortho on", "insert PLATE", "100.5,-60.25"]);
        assert!(asking.commands.prompt().starts_with("insert - angle in degrees"));
        let (to_left, to_right) = (shows(&asking, 55.0, -55.0, 95.0, -5.0), shows(&asking, 106.0, -55.0, 165.0, -25.0));
        let point_at = |app: &mut App, x: f64, y: f64| {
            let (sx, sy) = app.view.to_screen(Point::new(x, y));
            app.handle(Event::MouseMove { x: area.x0 + sx as i32, y: area.y0 + sy as i32 });
            let c = drawn(app);
            (count(&c, to_left, PREVIEW), count(&c, to_right, PREVIEW))
        };
        let (left, right) = point_at(&mut asking, 100.5, -20.25);
        assert!(left > 100 && right == 0, "{left} {right}");
        let (left, right) = point_at(&mut asking, 180.5, -60.25);
        assert!(left == 0 && right > 100, "{left} {right}");
        // nothing is in the drawing until the angle is given
        assert_eq!(asking.drawing.entities.len(), 3);
    }
}

