//! The program without its window: the drawing, the view, the command line
//! and what each key press and mouse movement does to them. The window turns
//! real input into `Event`s, a script makes the same `Event`s from a file.

use crate::canvas::Rect;
use crate::commands::{Commands, Effect, FIT_MARGIN, LayerButton, PanelClick, PropClick, SettingClick, StyleButton};
use crate::dimstyle::{self, Setting};
use crate::drawing::{Drawing, Entity};
use crate::font;
use crate::geom::Point;
use crate::history::{Row, last_rows};
use crate::layer;
use crate::props::Prop;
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

/// Rows of the layer panel the wheel moves for one notch.
pub const LAYER_WHEEL_ROWS: f64 = 1.0;
/// The layer panel in character cells: the mark of the current layer, the
/// sample line, a gap, the longest name there can be, a gap, and two cells
/// each for the lamp, the snowflake and the padlock.
const LAYER_MARK_COLS: i32 = 1;
const LAYER_SAMPLE_COLS: i32 = 3;
const LAYER_ICON_COLS: i32 = 2;
const LAYER_COLS: i32 = LAYER_MARK_COLS + LAYER_SAMPLE_COLS + 1 + layer::NAME_MAX as i32 + 1 + 3 * LAYER_ICON_COLS;

/// One layer's row in the layer panel, and the parts of it a click can be on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerRow {
    /// The place of the layer in the drawing's list.
    pub layer: usize,
    pub row: Rect,
    /// Where the mark of the current layer goes.
    pub mark: Rect,
    /// The line drawn in the layer's colour and width.
    pub sample: Rect,
    pub name: Rect,
    /// The lamp (on or off), the snowflake (frozen or not) and the padlock
    /// (locked or not).
    pub on: Rect,
    pub frozen: Rect,
    pub locked: Rect,
}

/// The properties panel in character cells: what the row is of, an
/// arrowhead, the value, a sample of how it is drawn, and an arrowhead.
/// Value and sample together hold the longest name a layer can have.
const PROP_LABEL_COLS: i32 = 6;
const PROP_ARROW_COLS: i32 = 2;
const PROP_SAMPLE_COLS: i32 = 6;
const PROP_VALUE_COLS: i32 = LAYER_COLS - PROP_LABEL_COLS - 2 * PROP_ARROW_COLS - PROP_SAMPLE_COLS;
/// The rows the properties panel has: its heading and the five properties.
const PROP_ROWS: i32 = 1 + Prop::ALL.len() as i32;
/// The fewest rows left to the layer panel above it, its heading and its
/// buttons among them, for the properties panel to be shown at all.
const LAYER_ROWS_LEFT: i32 = 5;

/// The most styles the dimension style panel lists at once; the wheel
/// brings the others into view.
pub const STYLE_ROWS_MAX: usize = 4;
/// The rows the dimension style panel has besides one for each style it
/// lists: its heading, the heading of the settings, the five settings and
/// the buttons.
const STYLE_ROWS_BESIDE: i32 = 3 + Setting::ALL.len() as i32;
/// The dimension style panel in character cells. A style's row: the mark
/// of the current style, the longest name there can be, a gap, and what it
/// writes lengths in. A setting's row: what it is, an arrowhead, the
/// value, and an arrowhead.
const STYLE_MARK_COLS: i32 = 1;
const SETTING_LABEL_COLS: i32 = 9;
const SETTING_ARROW_COLS: i32 = 2;
const SETTING_VALUE_COLS: i32 = LAYER_COLS - SETTING_LABEL_COLS - 2 * SETTING_ARROW_COLS;

/// One style's row in the dimension style panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleRow {
    /// The place of the style in the drawing's list.
    pub style: usize,
    pub row: Rect,
    /// Where the mark of the current style goes.
    pub mark: Rect,
    pub name: Rect,
    /// What it writes lengths in: `mm`, `inch frac`.
    pub units: Rect,
}

/// The row of one setting of the current style in the dimension style
/// panel, and the parts of it a click can be on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingRow {
    pub setting: Setting,
    pub row: Rect,
    pub label: Rect,
    /// The arrowhead that steps down.
    pub back: Rect,
    pub value: Rect,
    /// The arrowhead that steps up.
    pub on: Rect,
}

impl SettingRow {
    /// What a click at window pixel `x`, `y` in this row is on, if it is
    /// on anything that can be clicked.
    pub fn click_at(&self, x: i32, y: i32) -> Option<SettingClick> {
        if self.back.contains(x, y) {
            Some(SettingClick::Back)
        } else if self.on.contains(x, y) {
            Some(SettingClick::On)
        } else if self.value.contains(x, y) {
            Some(SettingClick::Value)
        } else {
            None
        }
    }
}

/// One property's row in the properties panel, and the parts of it a
/// click can be on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropRow {
    pub prop: Prop,
    pub row: Rect,
    pub label: Rect,
    /// The arrowhead that steps back through the choices.
    pub back: Rect,
    pub value: Rect,
    /// A patch of the colour, or a line of the line type or the width,
    /// when the whole selection is drawn with the same.
    pub sample: Rect,
    /// The arrowhead that steps on.
    pub on: Rect,
}

impl PropRow {
    /// What a click at window pixel `x`, `y` in this row is on, if it is
    /// on anything that can be clicked.
    pub fn click_at(&self, x: i32, y: i32) -> Option<PropClick> {
        if self.back.contains(x, y) {
            Some(PropClick::Back)
        } else if self.on.contains(x, y) {
            Some(PropClick::On)
        } else if self.value.contains(x, y) || self.sample.contains(x, y) {
            Some(PropClick::Value)
        } else {
            None
        }
    }
}

impl LayerRow {
    /// What a click at window pixel `x`, `y` in this row is on.
    pub fn click_at(&self, x: i32, y: i32) -> PanelClick {
        if self.on.contains(x, y) {
            PanelClick::On
        } else if self.frozen.contains(x, y) {
            PanelClick::Frozen
        } else if self.locked.contains(x, y) {
            PanelClick::Locked
        } else {
            PanelClick::Current
        }
    }
}

/// Where the parts of the window are, for a window size and text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub drawing: Rect,
    /// The layer panel, to the right of the drawing area; of no width
    /// while it is not shown.
    pub layers: Rect,
    /// The dimension style panel, under the layer panel; of no height
    /// while it is not shown or the window is too low for it.
    pub styles: Rect,
    /// The properties panel, at the foot of the column; of no size while
    /// the layer panel is not shown or the window is too low for it.
    pub props: Rect,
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
    /// The window without the layer panel.
    pub fn new(w: usize, h: usize, scale: i32) -> Layout {
        Layout::with_layers(w, h, scale, false)
    }

    /// How wide the layer panel is, in pixels.
    pub fn layers_w(scale: i32) -> i32 {
        LAYER_COLS * font::ADVANCE as i32 * scale + 2 * 3 * scale + 1
    }

    /// The window with the layer panel beside the drawing area if
    /// `layers` says so and the window is at least twice as wide as the
    /// panel; a narrower window keeps all its width for the drawing.
    pub fn with_layers(w: usize, h: usize, scale: i32, layers: bool) -> Layout {
        Layout::with_panels(w, h, scale, layers, 0)
    }

    /// The window with the layer panel if `layers` says so, and under it
    /// the dimension style panel with rows for `styles` styles, if that is
    /// any and the window is high enough to leave the layer panel its
    /// heading, three rows and its buttons.
    pub fn with_panels(w: usize, h: usize, scale: i32, layers: bool, styles: usize) -> Layout {
        let (w, h) = (w as i32, h as i32);
        let line_h = 11 * scale;
        let pad = 3 * scale;
        let status_h = line_h + pad;
        let panel_h = (LOG_LINES + 1) * line_h + pad;
        let drawing_h = (h - status_h - panel_h).max(0);
        let layers_w = if layers && w >= 2 * Layout::layers_w(scale) { Layout::layers_w(scale) } else { 0 };
        // The properties panel takes the foot of the column, if that
        // leaves the layer panel its heading, three rows and its buttons.
        let left = LAYER_ROWS_LEFT * line_h + pad;
        let styles_h = (styles.min(STYLE_ROWS_MAX) as i32 + STYLE_ROWS_BESIDE) * line_h + pad;
        let styles_h = if layers_w > 0 && styles > 0 && drawing_h >= styles_h + left { styles_h } else { 0 };
        let props_h = PROP_ROWS * line_h + pad;
        let props_h = if layers_w > 0 && drawing_h - styles_h >= props_h + left { props_h } else { 0 };
        Layout {
            drawing: Rect::new(0, 0, w - layers_w, drawing_h),
            layers: Rect::new(w - layers_w, 0, layers_w, drawing_h - styles_h - props_h),
            styles: Rect::new(w - layers_w, drawing_h - styles_h - props_h, layers_w, styles_h),
            props: Rect::new(w - layers_w, drawing_h - props_h, layers_w, props_h),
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
    /// Rows the layer panel is scrolled down by, when it has more layers
    /// than rows.
    layer_scroll: usize,
    /// Rows the list of the dimension style panel is scrolled down by,
    /// when there are more styles than it has rows.
    style_scroll: usize,
    /// The size of the window in pixels.
    size: (usize, usize),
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
            layer_scroll: 0,
            style_scroll: 0,
            size: (w, h),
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

    /// How many layers the layer panel has rows for, between its heading
    /// and the buttons at its foot.
    fn layer_rows_fit(&self) -> usize {
        let l = self.layout;
        ((l.layers.h() - l.pad / 2 - 2 * l.line_h - 2) / l.line_h).max(0) as usize
    }

    /// The buttons at the foot of the layer panel, left to right, each
    /// with the box a click on it has to be in. None while the panel is
    /// not shown.
    pub fn layer_buttons(&self) -> Vec<(LayerButton, Rect)> {
        let l = self.layout;
        if l.layers.w() == 0 {
            return Vec::new();
        }
        let cell = font::ADVANCE as i32 * l.scale;
        let y = l.layers.y1 - l.line_h - 1;
        // A box is its label and a third of a cell each side; a cell lies
        // between one label and the next.
        let edge = cell / 3;
        let mut x = l.layers.x0 + 1 + l.pad + edge;
        LayerButton::ALL
            .iter()
            .map(|&button| {
                let wide = button.label().len() as i32 * cell;
                let rect = Rect { x0: x - edge, y0: y, x1: x + wide + edge, y1: y + l.line_h };
                x += wide + cell;
                (button, rect)
            })
            .collect()
    }

    /// The first layer the panel shows: as far down as it was scrolled,
    /// but never so far that rows are left empty.
    fn layer_first(&self) -> usize {
        self.layer_scroll.min(self.drawing.layers.len().saturating_sub(self.layer_rows_fit()))
    }

    /// The rows of the layer panel, top to bottom: one for each layer it
    /// has room for. None while the panel is not shown.
    pub fn layer_rows(&self) -> Vec<LayerRow> {
        let l = self.layout;
        if l.layers.w() == 0 {
            return Vec::new();
        }
        let cell = font::ADVANCE as i32 * l.scale;
        let top = l.layers.y0 + l.pad / 2 + 1 + l.line_h;
        let left = l.layers.x0 + 1 + l.pad;
        let right = l.layers.x1 - l.pad;
        let first = self.layer_first();
        (first..self.drawing.layers.len())
            .take(self.layer_rows_fit())
            .enumerate()
            .map(|(nth, layer)| {
                let y = top + nth as i32 * l.line_h;
                let part = |x: i32, cols: i32| Rect::new(x, y, cols * cell, l.line_h);
                let icon = |nth: i32| part(right - (3 - nth) * LAYER_ICON_COLS * cell, LAYER_ICON_COLS);
                let sample = left + LAYER_MARK_COLS * cell;
                LayerRow {
                    layer,
                    row: Rect { x0: l.layers.x0 + 1, y0: y, x1: l.layers.x1, y1: y + l.line_h },
                    mark: part(left, LAYER_MARK_COLS),
                    sample: part(sample, LAYER_SAMPLE_COLS),
                    name: part(sample + (LAYER_SAMPLE_COLS + 1) * cell, layer::NAME_MAX as i32),
                    on: icon(0),
                    frozen: icon(1),
                    locked: icon(2),
                }
            })
            .collect()
    }

    /// The rows of the properties panel, top to bottom: layer, colour,
    /// line type, width and line type scale. None while the panel is not shown.
    pub fn prop_rows(&self) -> Vec<PropRow> {
        let l = self.layout;
        if l.props.h() == 0 {
            return Vec::new();
        }
        let cell = font::ADVANCE as i32 * l.scale;
        let top = l.props.y0 + l.pad / 2 + 1 + l.line_h;
        let left = l.props.x0 + 1 + l.pad;
        Prop::ALL
            .iter()
            .enumerate()
            .map(|(nth, &prop)| {
                let y = top + nth as i32 * l.line_h;
                let part = |col: i32, cols: i32| Rect::new(left + col * cell, y, cols * cell, l.line_h);
                let value = PROP_LABEL_COLS + PROP_ARROW_COLS;
                PropRow {
                    prop,
                    row: Rect { x0: l.props.x0 + 1, y0: y, x1: l.props.x1, y1: y + l.line_h },
                    label: part(0, PROP_LABEL_COLS),
                    back: part(PROP_LABEL_COLS, PROP_ARROW_COLS),
                    value: part(value, PROP_VALUE_COLS),
                    sample: part(value + PROP_VALUE_COLS, PROP_SAMPLE_COLS),
                    on: part(value + PROP_VALUE_COLS + PROP_SAMPLE_COLS, PROP_ARROW_COLS),
                }
            })
            .collect()
    }

    /// How many styles the dimension style panel lists: all of them, up
    /// to as many as it ever does. None while the panel is not shown.
    fn style_rows_fit(&self) -> usize {
        let l = self.layout;
        ((l.styles.h() - l.pad) / l.line_h - STYLE_ROWS_BESIDE).max(0) as usize
    }

    /// The first style the panel lists: as far down as it was scrolled,
    /// but never so far that rows are left empty.
    fn style_first(&self) -> usize {
        self.style_scroll.min(self.drawing.dim_styles().len().saturating_sub(self.style_rows_fit()))
    }

    /// The rows of the styles in the dimension style panel, top to
    /// bottom. None while the panel is not shown.
    pub fn style_rows(&self) -> Vec<StyleRow> {
        let l = self.layout;
        let cell = font::ADVANCE as i32 * l.scale;
        let top = l.styles.y0 + l.pad / 2 + 1 + l.line_h;
        let left = l.styles.x0 + 1 + l.pad;
        (self.style_first()..self.drawing.dim_styles().len())
            .take(self.style_rows_fit())
            .enumerate()
            .map(|(nth, style)| {
                let y = top + nth as i32 * l.line_h;
                let part = |col: i32, cols: i32| Rect::new(left + col * cell, y, cols * cell, l.line_h);
                let name = dimstyle::NAME_MAX as i32;
                StyleRow {
                    style,
                    row: Rect { x0: l.styles.x0 + 1, y0: y, x1: l.styles.x1, y1: y + l.line_h },
                    mark: part(0, STYLE_MARK_COLS),
                    name: part(STYLE_MARK_COLS, name),
                    units: part(STYLE_MARK_COLS + name + 1, LAYER_COLS - STYLE_MARK_COLS - name - 1),
                }
            })
            .collect()
    }

    /// Where the heading of the settings is in the dimension style panel:
    /// the row under the last style listed. Nothing while the panel is
    /// not shown.
    pub fn settings_heading_row(&self) -> Option<Rect> {
        let l = self.layout;
        if l.styles.h() == 0 {
            return None;
        }
        let y = l.styles.y0 + l.pad / 2 + 1 + (1 + self.style_rows_fit() as i32) * l.line_h;
        Some(Rect { x0: l.styles.x0 + 1, y0: y, x1: l.styles.x1, y1: y + l.line_h })
    }

    /// The rows of the settings of the current style in the dimension
    /// style panel, top to bottom: arrow, text, gap, decimals and units.
    /// None while the panel is not shown.
    pub fn setting_rows(&self) -> Vec<SettingRow> {
        let l = self.layout;
        let Some(heading) = self.settings_heading_row() else { return Vec::new() };
        let cell = font::ADVANCE as i32 * l.scale;
        let left = l.styles.x0 + 1 + l.pad;
        Setting::ALL
            .iter()
            .enumerate()
            .map(|(nth, &setting)| {
                let y = heading.y1 + nth as i32 * l.line_h;
                let part = |col: i32, cols: i32| Rect::new(left + col * cell, y, cols * cell, l.line_h);
                let value = SETTING_LABEL_COLS + SETTING_ARROW_COLS;
                SettingRow {
                    setting,
                    row: Rect { x0: l.styles.x0 + 1, y0: y, x1: l.styles.x1, y1: y + l.line_h },
                    label: part(0, SETTING_LABEL_COLS),
                    back: part(SETTING_LABEL_COLS, SETTING_ARROW_COLS),
                    value: part(value, SETTING_VALUE_COLS),
                    on: part(value + SETTING_VALUE_COLS, SETTING_ARROW_COLS),
                }
            })
            .collect()
    }

    /// The buttons at the foot of the dimension style panel, left to
    /// right, each with the box a click on it has to be in. None while
    /// the panel is not shown.
    pub fn style_buttons(&self) -> Vec<(StyleButton, Rect)> {
        let l = self.layout;
        if l.styles.h() == 0 {
            return Vec::new();
        }
        let cell = font::ADVANCE as i32 * l.scale;
        let y = l.styles.y1 - l.line_h - 1;
        let edge = cell / 3;
        let mut x = l.styles.x0 + 1 + l.pad + edge;
        StyleButton::ALL
            .iter()
            .map(|&button| {
                let wide = button.label().len() as i32 * cell;
                let rect = Rect { x0: x - edge, y0: y, x1: x + wide + edge, y1: y + l.line_h };
                x += wide + cell;
                (button, rect)
            })
            .collect()
    }

    /// The heading of the dimension style panel, and which of the styles
    /// are in view when there are more than it lists at once.
    pub fn style_heading(&self) -> String {
        let (count, fit) = (self.drawing.dim_styles().len(), self.style_rows_fit());
        if count <= fit {
            return "Dimension styles".to_string();
        }
        let first = self.style_first();
        format!("Dim styles {} to {} of {count}", first + 1, first + fit)
    }

    /// The heading of the settings in the dimension style panel: whose
    /// they are, which is the current style.
    pub fn settings_heading(&self) -> String {
        format!("Settings of {}", self.drawing.dim_styles()[self.drawing.dim_current()].name)
    }

    /// What the properties panel is showing the properties of: the
    /// selection, as its heading says it.
    pub fn prop_heading(&self) -> String {
        match self.commands.chosen(&self.drawing).len() {
            0 => "Properties: no selection".to_string(),
            1 => "Properties: 1 object".to_string(),
            n => format!("Properties: {n} objects"),
        }
    }

    /// The heading of the layer panel: `Layers`, and which of them are in
    /// view when there are more than it has rows for.
    pub fn layer_heading(&self) -> String {
        let (count, fit) = (self.drawing.layers.len(), self.layer_rows_fit());
        if count <= fit {
            return "Layers".to_string();
        }
        let first = self.layer_first();
        format!("Layers {} to {} of {count}", first + 1, first + fit)
    }

    /// Shows or hides the layer panel as the drawing and `layer panel`
    /// now have it. The drawing stays where it is on the screen: the
    /// panel covers or uncovers its right-hand part.
    fn settle_layout(&mut self) {
        let next = self.layout_for(self.size.0, self.size.1);
        if next != self.layout {
            let wider = (next.drawing.w() - self.layout.drawing.w()) as f64;
            self.layout = next;
            self.view.resize(next.drawing.w() as f64, next.drawing.h() as f64);
            self.view.center.x += wider / 2.0 / self.view.scale;
        }
        self.layer_scroll = self.layer_first();
        self.style_scroll = self.style_first();
    }

    /// Where the parts of a window of this size are, with the panels the
    /// drawing and the commands now have shown.
    fn layout_for(&self, w: usize, h: usize) -> Layout {
        let column = self.commands.panel_shown(&self.drawing);
        let styles = if self.commands.style_panel_shown(&self.drawing) { self.drawing.dim_styles().len() } else { 0 };
        Layout::with_panels(w, h, self.layout.scale, column, styles)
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
        let effects = self.react(event);
        let (area, view) = (self.layout.drawing, (self.view.center, self.view.scale));
        self.settle_layout();
        // A drawing just opened was fitted to the drawing area as it was.
        // If its layers or styles bring a panel that takes some of that
        // area, or take one away, it is fitted to what is left, unless
        // the typed line went on to move the view itself.
        if self.commands.take_fitted() == Some(view) && self.layout.drawing != area {
            if let Some(bounds) = self.drawing.bounds() {
                self.view.fit(bounds, FIT_MARGIN);
            }
        }
        effects
    }

    fn react(&mut self, event: Event) -> Vec<Effect> {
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
                    // A click in the layer panel is the layer command it
                    // stands for.
                    Button::Left if self.layout.layers.contains(x, y) => {
                        if let Some(row) = self.layer_rows().into_iter().find(|row| row.row.contains(x, y)) {
                            self.commands.layer_click(row.click_at(x, y), row.layer, &mut self.drawing, &mut self.view);
                        } else if let Some((button, _)) = self.layer_buttons().into_iter().find(|(_, rect)| rect.contains(x, y)) {
                            self.commands.layer_button(button, &mut self.drawing, &mut self.view);
                        }
                    }
                    // One in the dimension style panel is the line of
                    // dimstyle it stands for.
                    Button::Left if self.layout.styles.contains(x, y) => {
                        if let Some(row) = self.style_rows().into_iter().find(|row| row.row.contains(x, y)) {
                            self.commands.style_click(row.style, &mut self.drawing, &mut self.view);
                        } else if let Some((button, _)) = self.style_buttons().into_iter().find(|(_, rect)| rect.contains(x, y)) {
                            self.commands.style_button(button, &mut self.drawing, &mut self.view);
                        } else {
                            let row = self.setting_rows().into_iter().find(|row| row.row.contains(x, y));
                            if let Some((row, click)) = row.and_then(|row| Some((row, row.click_at(x, y)?))) {
                                self.commands.setting_click(row.setting, click, &mut self.drawing, &mut self.view);
                            }
                        }
                    }
                    // And one in the properties panel the properties
                    // command it stands for.
                    Button::Left if self.layout.props.contains(x, y) => {
                        let row = self.prop_rows().into_iter().find(|row| row.row.contains(x, y));
                        if let Some((row, click)) = row.and_then(|row| Some((row, row.click_at(x, y)?))) {
                            self.commands.prop_click(row.prop, click, &mut self.drawing, &mut self.view);
                        }
                    }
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
                // Over the layer panel it scrolls the layers.
                if self.mouse.is_some_and(|(x, y)| self.layout.layers.contains(x, y)) {
                    let rows = (-notches * LAYER_WHEEL_ROWS).round() as i64;
                    self.layer_scroll = (self.layer_first() as i64 + rows).max(0) as usize;
                    return Vec::new();
                }
                // Over the dimension style panel it scrolls the styles.
                if self.mouse.is_some_and(|(x, y)| self.layout.styles.contains(x, y)) {
                    let rows = (-notches * LAYER_WHEEL_ROWS).round() as i64;
                    self.style_scroll = (self.style_first() as i64 + rows).max(0) as usize;
                    return Vec::new();
                }
                // Over the properties panel it has nothing to move.
                if self.mouse.is_some_and(|(x, y)| self.layout.props.contains(x, y)) {
                    return Vec::new();
                }
                let (x, y) = self.mouse_in_drawing().unwrap_or((self.view.w / 2.0, self.view.h / 2.0));
                self.view.zoom_at(x, y, WHEEL_STEP.powf(notches));
            }
            Event::MouseLeave => self.mouse = None,
            Event::Resize { w, h } => {
                self.size = (w, h);
                self.layout = self.layout_for(w, h);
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

    /// The middle of a rectangle, as a place to click.
    fn mid(r: Rect) -> (i32, i32) {
        ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2)
    }

    /// The row of the layer panel for the layer called `name`.
    fn row(a: &App, name: &str) -> LayerRow {
        let place = a.drawing.find_layer(name).unwrap();
        a.layer_rows().into_iter().find(|row| row.layer == place).unwrap_or_else(|| panic!("{name} has no row"))
    }

    #[test]
    fn the_layer_panel_takes_the_right_of_the_drawing_area() {
        // 28 character cells of 12 pixels, 6 pixels either side and the edge line
        assert_eq!(Layout::layers_w(2), 349);
        let l = Layout::with_layers(1280, 800, 2, true);
        assert_eq!(l.drawing, Rect::new(0, 0, 931, 612));
        // the properties panel has the foot of the column: its heading, five rows and the
        // padding; the layer panel the rest
        assert_eq!(l.layers, Rect::new(931, 0, 349, 474));
        assert_eq!(l.props, Rect::new(931, 474, 349, 138));
        assert_eq!((l.panel, l.status), (Layout::new(1280, 800, 2).panel, Layout::new(1280, 800, 2).status));
        // not shown, and in a window too narrow for it, the drawing has all the width
        assert_eq!(Layout::with_layers(1280, 800, 2, false), Layout::new(1280, 800, 2));
        assert_eq!(Layout::new(1280, 800, 2).layers.w(), 0);
        assert_eq!(Layout::with_layers(697, 800, 2, true).drawing.w(), 697);
        assert_eq!(Layout::with_layers(698, 800, 2, true).drawing.w(), 349);
        assert_eq!(Layout::with_layers(1280, 800, 1, true).layers.w(), 175);
        // a window too low to leave the layer panel its heading, three rows and its buttons
        // above the properties panel has the layer panel only
        let high = |h: usize| {
            let l = Layout::with_layers(1280, h, 2, true);
            (l.layers.h(), l.props.h())
        };
        assert_eq!(high(442), (116, 138));
        assert_eq!(high(441), (253, 0));
        assert_eq!(high(300), (112, 0));
        assert_eq!(Layout::new(1280, 800, 2).props, Rect::new(1280, 612, 0, 0));
    }

    #[test]
    fn the_properties_panel_has_a_row_for_each_property_with_its_parts() {
        let mut a = App::new(1280, 800, 2);
        assert!(a.prop_rows().is_empty(), "no panel, no rows");
        typed(&mut a, "layer new A red 0.25");
        let rows = a.prop_rows();
        assert_eq!(rows.iter().map(|row| row.prop).collect::<Vec<_>>(), Prop::ALL);
        let l = a.layout;
        for (nth, r) in rows.iter().enumerate() {
            assert_eq!((r.row.y0, r.row.h()), (l.props.y0 + 26 + 22 * nth as i32, 22), "one line of text each, under the heading");
            assert_eq!((r.row.x0, r.row.x1), (l.props.x0 + 1, l.props.x1));
            let parts = [r.label, r.back, r.value, r.sample, r.on];
            for pair in parts.windows(2) {
                assert_eq!(pair[0].x1, pair[1].x0, "side by side: {pair:?}");
            }
            assert!(parts.iter().all(|part| part.x0 >= r.row.x0 && part.x1 <= r.row.x1 && part.y0 == r.row.y0 && part.y1 == r.row.y1));
            assert_eq!(r.value.w() + r.sample.w(), 18 * 12, "room for the longest name of a layer");
            assert_eq!(r.sample.w(), 72);
            let click = |part: Rect| r.click_at((part.x0 + part.x1) / 2, (part.y0 + part.y1) / 2);
            assert_eq!(
                [click(r.label), click(r.back), click(r.value), click(r.sample), click(r.on)],
                [None, Some(PropClick::Back), Some(PropClick::Value), Some(PropClick::Value), Some(PropClick::On)]
            );
        }
        assert!(rows.last().unwrap().row.y1 <= l.props.y1);
        // the layer panel above it has fewer rows than the whole column would give it, and
        // none of them reaches into it
        assert!(a.layer_rows().iter().all(|row| row.row.y1 <= l.props.y0));
        for nth in 0..25 {
            typed(&mut a, &format!("layer new L{nth} red 0.25"));
        }
        assert_eq!(a.layer_rows().len(), 19);
        assert!(a.layer_rows().iter().all(|row| row.row.y1 <= l.props.y0));
        assert_eq!(a.layer_heading(), "Layers 1 to 19 of 27");
    }

    #[test]
    fn the_properties_panel_says_how_much_is_selected() {
        let mut a = App::new(1280, 800, 2);
        for line in ["layer new A red 0.25", "layer new B green 0.25", "layer set A", "line 10,10 60,10", "", "layer set B", "line 10,20 60,20", ""] {
            typed(&mut a, line);
        }
        assert_eq!(a.prop_heading(), "Properties: no selection");
        typed(&mut a, "select 30,10");
        assert_eq!(a.prop_heading(), "Properties: 1 object");
        typed(&mut a, "30,20");
        assert_eq!(a.prop_heading(), "Properties: 2 objects");
        // an object on a layer that is then locked is let go of by the next command, and the
        // panel does not count it meanwhile
        a.drawing.layers[2].locked = true;
        assert_eq!(a.prop_heading(), "Properties: 1 object");
        a.drawing.layers[1].frozen = true;
        assert_eq!(a.prop_heading(), "Properties: no selection");
    }

    /// A left click in the middle of one part of the row of `prop` in the
    /// properties panel.
    fn prop_hit(a: &mut App, prop: Prop, part: &str) {
        let row = a.prop_rows().into_iter().find(|row| row.prop == prop).unwrap();
        let at = mid(match part {
            "label" => row.label,
            "back" => row.back,
            "value" => row.value,
            "sample" => row.sample,
            "on" => row.on,
            _ => panic!("{part}"),
        });
        click(a, Button::Left, at.0, at.1);
    }

    #[test]
    fn clicks_in_the_properties_panel_change_the_selection() {
        let mut a = App::new(1280, 800, 2);
        for line in ["layer new A red 0.25", "layer new B green 0.5 hidden", "layer set A", "line 10,10 60,10", "", "line 10,20 60,20", ""] {
            typed(&mut a, line);
        }
        let hit = |a: &mut App, at: (i32, i32)| click(a, Button::Left, at.0, at.1);
        let row = |a: &App, prop: Prop| a.prop_rows().into_iter().find(|row| row.prop == prop).unwrap();
        let last = |a: &App| a.commands.log.last().unwrap().text.clone();
        // nothing selected: a click anywhere in the panel does nothing
        let count = a.commands.log.len();
        for prop in Prop::ALL {
            let r = row(&a, prop);
            for part in [r.label, r.back, r.value, r.sample, r.on] {
                hit(&mut a, mid(part));
            }
        }
        assert_eq!((a.commands.log.len(), a.commands.prompt()), (count, "Command:"));
        // the first line selected: the arrowhead after its colour gives it white, then red;
        // the one before takes it back
        typed(&mut a, "select 30,10");
        typed(&mut a, "");
        prop_hit(&mut a, Prop::Color, "on");
        assert_eq!(a.drawing.own(0).color, Some(layer::WHITE));
        assert_eq!(last(&a), "1 object now has white as its own color, whatever its layer has.");
        prop_hit(&mut a, Prop::Color, "on");
        assert_eq!(a.drawing.own(0).color, Some(0xff5050));
        prop_hit(&mut a, Prop::Color, "back");
        prop_hit(&mut a, Prop::Color, "back");
        assert_eq!(a.drawing.own(0).color, None);
        assert_eq!(last(&a), "1 object now takes its color from its layer again.");
        // line type and lineweight the same way
        prop_hit(&mut a, Prop::Type, "back");
        assert_eq!(a.drawing.own(0).line_type, Some(crate::linetype::LineType::Center));
        prop_hit(&mut a, Prop::Weight, "on");
        prop_hit(&mut a, Prop::Weight, "on");
        assert_eq!(a.drawing.own(0).weight, crate::lineweight::Lineweight::of(0.15));
        assert_eq!(last(&a), "1 object now has 0.15 mm as its own lineweight, whatever its layer has.");
        // the layer: on to the next that can take it
        prop_hit(&mut a, Prop::Layer, "on");
        assert_eq!((a.drawing.layer(0).name.as_str(), last(&a)), ("B", "1 object put on layer B.".to_string()));
        assert_eq!(a.commands.selection(), [0], "it is still selected, for the next click");
        // the value: the command line asks, and the answer is typed
        prop_hit(&mut a, Prop::Color, "value");
        assert_eq!(a.commands.prompt(), "properties color - bylayer, white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb:");
        typed(&mut a, "#ff8000");
        assert_eq!(a.drawing.own(0).color, Some(0xff8000));
        prop_hit(&mut a, Prop::Weight, "sample");
        let asking = "properties lineweight - bylayer, or millimetres from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:";
        assert_eq!(a.commands.prompt(), asking);
        // a click on the name of the property is on nothing, and the question stays
        prop_hit(&mut a, Prop::Weight, "label");
        assert_eq!(a.commands.prompt(), asking);
        a.handle(Event::Escape);
        // the right and the middle button do nothing there
        let (count, at) = (a.commands.log.len(), mid(row(&a, Prop::Color).on));
        click(&mut a, Button::Right, at.0, at.1);
        click(&mut a, Button::Middle, at.0, at.1);
        assert_eq!((a.commands.log.len(), a.drawing.own(0).color), (count, Some(0xff8000)));
        // over the panel the mouse is not over the drawing, and the wheel does not zoom
        let scale = a.view.scale;
        a.handle(Event::Wheel { notches: 1.0 });
        assert_eq!((a.mouse_in_drawing(), a.mouse_world(), a.view.scale), (None, None, scale));
        assert!(a.drawing.in_step_now());
    }

    #[test]
    fn the_layer_panel_comes_with_the_first_layer_and_leaves_the_drawing_where_it_is() {
        let mut a = App::new(1280, 800, 2);
        typed(&mut a, "line 10,10 60,40");
        typed(&mut a, "");
        typed(&mut a, "zoom 1.37");
        let at = |a: &App| (a.view.to_screen(Point::new(10.0, 10.0)), a.view.to_screen(Point::new(60.0, 40.0)));
        let before = at(&a);
        assert!(a.layer_rows().is_empty());
        assert_eq!(a.layout, Layout::new(1280, 800, 2));
        typed(&mut a, "layer new HIDDEN yellow 0.25");
        assert_eq!(a.layout, Layout::with_layers(1280, 800, 2, true));
        assert_eq!((a.view.w, a.view.h), (931.0, 612.0));
        let close = |p: ((f64, f64), (f64, f64)), q: ((f64, f64), (f64, f64))| {
            [(p.0.0 - q.0.0), (p.0.1 - q.0.1), (p.1.0 - q.1.0), (p.1.1 - q.1.1)].iter().all(|d| d.abs() < 1e-9)
        };
        assert!(close(at(&a), before), "{:?} against {before:?}", at(&a));
        assert_eq!(a.layer_rows().iter().map(|row| row.layer).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(a.layer_heading(), "Layers");
        // told to go, it goes, and the drawing stays put again; told to stay, it stays without layers
        typed(&mut a, "layer panel off");
        assert_eq!(a.layout, Layout::new(1280, 800, 2));
        assert!(close(at(&a), before));
        typed(&mut a, "layer panel on");
        typed(&mut a, "layer delete HIDDEN");
        assert_eq!(a.layout.layers.w(), 349);
        assert_eq!(a.layer_rows().len(), 1);
        typed(&mut a, "layer panel auto");
        assert_eq!(a.layout, Layout::new(1280, 800, 2));
        assert!(close(at(&a), before));
        // a window resized keeps the panel, down to the width that has no room for it
        typed(&mut a, "layer new A");
        a.handle(Event::Resize { w: 1000, h: 700 });
        assert_eq!(a.layout, Layout::with_layers(1000, 700, 2, true));
        assert_eq!(a.view.w, 651.0);
        a.handle(Event::Resize { w: 600, h: 700 });
        assert_eq!((a.layout.layers.w(), a.view.w), (0, 600.0));
        assert!(a.layer_rows().is_empty());
        a.handle(Event::Resize { w: 1280, h: 800 });
        assert_eq!(a.layout.layers.w(), 349);
    }

    #[test]
    fn rows_of_the_layer_panel_lie_under_its_heading() {
        let mut a = App::new(1280, 800, 2);
        for name in ["A", "B", "C"] {
            typed(&mut a, &format!("layer new {name} red 0.25"));
        }
        let rows = a.layer_rows();
        assert_eq!(rows.len(), 4);
        let l = a.layout;
        for (nth, r) in rows.iter().enumerate() {
            assert_eq!(r.layer, nth);
            assert_eq!((r.row.y0, r.row.h()), (26 + 22 * nth as i32, 22), "one line of text each, under the heading");
            assert_eq!((r.row.x0, r.row.x1), (l.layers.x0 + 1, l.layers.x1));
            // mark, sample, name and the three icons from left to right, none over another, all in the row
            let parts = [r.mark, r.sample, r.name, r.on, r.frozen, r.locked];
            for pair in parts.windows(2) {
                assert!(pair[0].x1 <= pair[1].x0, "{pair:?}");
            }
            assert!(parts.iter().all(|part| part.x0 >= r.row.x0 && part.x1 <= r.row.x1 && part.y0 == r.row.y0 && part.y1 == r.row.y1));
            assert_eq!(r.name.w(), 16 * 12, "room for the longest name");
            let click = |part: Rect| r.click_at(mid(part).0, mid(part).1);
            assert_eq!(
                [click(r.mark), click(r.sample), click(r.name), click(r.on), click(r.frozen), click(r.locked)],
                [PanelClick::Current, PanelClick::Current, PanelClick::Current, PanelClick::On, PanelClick::Frozen, PanelClick::Locked]
            );
        }
    }

    #[test]
    fn clicks_in_the_layer_panel_set_the_current_layer_and_switch_the_rest() {
        let mut a = App::new(1280, 800, 2);
        typed(&mut a, "layer new A red 0.25");
        typed(&mut a, "layer new B green 0.5");
        typed(&mut a, "line 10,10 60,10");
        typed(&mut a, "");
        let hit = |a: &mut App, at: (i32, i32)| click(a, Button::Left, at.0, at.1);
        // the name makes the layer the current one
        let at = mid(row(&a, "B").name);
        hit(&mut a, at);
        assert_eq!(a.drawing.current, 2);
        assert_eq!(said(&a)[said(&a).len() - 2..], ["Command: layer set B", "Current layer: B. New shapes land on it."]);
        // the lamp turns a layer off and on again, the snowflake freezes and thaws it, the padlock locks and unlocks it
        let lamp = mid(row(&a, "A").on);
        hit(&mut a, lamp);
        assert!(!a.drawing.layers[1].on);
        hit(&mut a, lamp);
        assert!(a.drawing.layers[1].on);
        let flake = mid(row(&a, "A").frozen);
        hit(&mut a, flake);
        assert!(a.drawing.layers[1].frozen);
        hit(&mut a, flake);
        assert!(!a.drawing.layers[1].frozen);
        let lock = mid(row(&a, "0").locked);
        hit(&mut a, lock);
        assert!(a.drawing.layers[0].locked);
        assert_eq!(*said(&a).last().unwrap(), "Layer 0 is locked: its 1 object can be seen and snapped to, but not selected or changed.");
        hit(&mut a, lock);
        assert!(!a.drawing.layers[0].locked);
        // the current layer's lamp: refused, as when typed
        let lamp = mid(row(&a, "B").on);
        hit(&mut a, lamp);
        assert!(a.drawing.layers[2].on);
        assert!(said(&a).last().unwrap().starts_with("B is the current layer"));
        // the heading, the space between the rows and the buttons, the right and the middle button: nothing
        let (count, l) = (a.commands.log.len(), a.layout);
        hit(&mut a, (l.layers.x0 + 50, l.layers.y0 + 10));
        let over_buttons = a.layer_buttons()[0].1.y0 - 3;
        hit(&mut a, (l.layers.x0 + 50, over_buttons));
        click(&mut a, Button::Right, lamp.0, lamp.1);
        click(&mut a, Button::Middle, lamp.0, lamp.1);
        assert_eq!(a.commands.log.len(), count);
        // a click there is no point for the command that is running: it ends it
        typed(&mut a, "line 10,20 60,20");
        let at = mid(row(&a, "A").name);
        hit(&mut a, at);
        assert_eq!((a.drawing.entities.len(), a.drawing.current, a.commands.prompt()), (2, 1, "Command:"));
        assert_eq!(a.drawing.layer(1).name, "B");
        // over the panel the mouse is not over the drawing
        assert_eq!((a.mouse_in_drawing(), a.mouse_world()), (None, None));
        assert!(a.drawing.in_step_now());
    }

    #[test]
    fn the_buttons_of_the_layer_panel_lie_at_its_foot_under_the_rows() {
        let mut a = App::new(1280, 800, 2);
        assert!(a.layer_buttons().is_empty(), "no panel, no buttons");
        for nth in 0..25 {
            typed(&mut a, &format!("layer new L{nth} red 0.25"));
        }
        let (l, buttons) = (a.layout, a.layer_buttons());
        assert_eq!(buttons.iter().map(|(button, _)| button.label()).collect::<Vec<_>>(), ["Rename", "Delete", "Set by object"]);
        // one row high, inside the panel, left to right with room between, and under the last row
        let last = a.layer_rows().last().unwrap().row;
        for (nth, (_, rect)) in buttons.iter().enumerate() {
            assert_eq!(rect.h(), l.line_h);
            assert!(rect.x0 > l.layers.x0 && rect.x1 <= l.layers.x1 - l.pad && rect.y1 < l.layers.y1, "{rect:?}");
            assert!(rect.y0 >= last.y1, "{rect:?} under {last:?}");
            if nth > 0 {
                assert!(rect.x0 > buttons[nth - 1].1.x1);
            }
        }
        // in a window with no room for the properties panel they are at the foot of the column
        let low = App::new(1280, 400, 2);
        assert!(low.layer_buttons().is_empty());
        let mut low = App::new(1280, 400, 2);
        typed(&mut low, "layer new A red 0.25");
        assert_eq!(low.layout.props.h(), 0);
        assert!(low.layer_buttons().iter().all(|(_, rect)| rect.y1 < low.layout.layers.y1 && rect.y0 >= low.layer_rows().last().unwrap().row.y1));
    }

    #[test]
    fn clicks_on_the_buttons_of_the_layer_panel_rename_delete_and_set_by_object() {
        let mut a = App::new(1280, 800, 2);
        typed(&mut a, "layer new A red 0.25");
        typed(&mut a, "layer new B green 0.5");
        typed(&mut a, "layer new C blue 0.25");
        typed(&mut a, "layer set B");
        typed(&mut a, "line 10,10 60,10");
        typed(&mut a, "");
        typed(&mut a, "layer set 0");
        let hit = |a: &mut App, at: (i32, i32)| click(a, Button::Left, at.0, at.1);
        let button = |a: &App, which: LayerButton| mid(a.layer_buttons().into_iter().find(|(button, _)| *button == which).unwrap().1);
        // Rename, the row of the layer, and the new name typed
        let at = button(&a, LayerButton::Rename);
        hit(&mut a, at);
        assert_eq!(a.commands.prompt(), "layer rename - name of the layer (or click it in the panel):");
        assert_eq!(a.commands.layer_button_lit(), Some(LayerButton::Rename));
        let at = mid(row(&a, "A").on);
        hit(&mut a, at);
        assert_eq!(a.commands.prompt(), "layer rename - its new name:");
        typed(&mut a, "AXES");
        assert_eq!(a.drawing.layers[1], crate::layer::Layer { name: "AXES".into(), ..a.drawing.layers[1].clone() });
        assert!(a.drawing.layers[1].on, "the click on its lamp named it, and did not turn it off");
        // Delete and an empty layer; Delete and a layer with an object, then the layer that takes it
        let at = button(&a, LayerButton::Delete);
        hit(&mut a, at);
        let at = mid(row(&a, "C").name);
        hit(&mut a, at);
        assert_eq!(*said(&a).last().unwrap(), "Layer C deleted; 3 layers left.");
        let at = button(&a, LayerButton::Delete);
        hit(&mut a, at);
        let at = mid(row(&a, "B").name);
        hit(&mut a, at);
        assert_eq!(a.commands.prompt(), "layer delete - name of the layer its objects go on (or click it in the panel; Enter leaves the layer as it is):");
        assert_eq!(a.commands.layer_button_lit(), Some(LayerButton::Delete));
        let at = mid(row(&a, "AXES").name);
        hit(&mut a, at);
        assert_eq!(
            *said(&a).last().unwrap(),
            "Layer B deleted: its 1 object is on AXES now, and drawn as AXES is: red, 0.25 mm, continuous. 2 layers left."
        );
        assert_eq!((a.drawing.layers.len(), a.drawing.layer(0).name.as_str(), a.drawing.current), (2, "AXES", 0));
        // Set by object, and a click on the line: its layer is the current one, and the
        // line is not selected
        let at = button(&a, LayerButton::ByObject);
        hit(&mut a, at);
        assert_eq!(a.commands.layer_button_lit(), Some(LayerButton::ByObject));
        let on_line = a.view.to_screen(Point::new(35.0, 10.0));
        hit(&mut a, (on_line.0.round() as i32, on_line.1.round() as i32));
        assert_eq!(said(&a)[said(&a).len() - 2..], ["Object 1 (line) is on layer AXES.", "Current layer: AXES. New shapes land on it."]);
        assert_eq!((a.drawing.current, a.commands.prompt()), (1, "Command:"));
        assert!(a.commands.selection().is_empty());
        // a button clicked again takes its question back, and one clicked in the middle of
        // another command ends that command
        let at = button(&a, LayerButton::Delete);
        hit(&mut a, at);
        hit(&mut a, at);
        assert_eq!((a.commands.prompt(), a.commands.layer_button_lit()), ("Command:", None));
        typed(&mut a, "line 10,20 60,20");
        hit(&mut a, at);
        assert_eq!((a.drawing.entities.len(), a.commands.layer_button_lit()), (2, Some(LayerButton::Delete)));
        assert!(a.drawing.in_step_now());
    }

    #[test]
    fn the_wheel_over_the_layer_panel_scrolls_it_when_there_are_more_layers_than_rows() {
        // 322 high leaves a drawing area of 134: the heading, three rows and the buttons
        let mut a = App::new(1280, 322, 2);
        for name in ["A", "B", "C", "D"] {
            typed(&mut a, &format!("layer new {name} red 0.25"));
        }
        let shown = |a: &App| a.layer_rows().iter().map(|row| a.drawing.layers[row.layer].name.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!((shown(&a), a.layer_heading()), ("0 A B".to_string(), "Layers 1 to 3 of 5".to_string()));
        let scale = a.view.scale;
        a.handle(Event::MouseMove { x: 1000, y: 50 });
        a.handle(Event::Wheel { notches: -1.0 });
        assert_eq!((shown(&a), a.layer_heading()), ("A B C".to_string(), "Layers 2 to 4 of 5".to_string()));
        a.handle(Event::Wheel { notches: -5.0 });
        assert_eq!((shown(&a), a.layer_heading()), ("B C D".to_string(), "Layers 3 to 5 of 5".to_string()));
        a.handle(Event::Wheel { notches: 1.0 });
        assert_eq!(shown(&a), "A B C");
        a.handle(Event::Wheel { notches: 9.0 });
        assert_eq!(shown(&a), "0 A B");
        assert_eq!(a.view.scale, scale, "the wheel over the panel does not zoom");
        // a click goes to the layer the row shows now
        a.handle(Event::Wheel { notches: -2.0 });
        let at = mid(a.layer_rows()[2].name);
        click(&mut a, Button::Left, at.0, at.1);
        assert_eq!(a.drawing.layers[a.drawing.current].name, "D");
        // with layers deleted the rows close up again
        typed(&mut a, "layer set 0");
        typed(&mut a, "layer delete D");
        typed(&mut a, "layer delete C");
        assert_eq!((shown(&a), a.layer_heading()), ("0 A B".to_string(), "Layers".to_string()));
        // over the drawing the wheel still zooms
        a.handle(Event::MouseMove { x: 300, y: 50 });
        a.handle(Event::Wheel { notches: 1.0 });
        assert_eq!(a.view.scale, scale * WHEEL_STEP);
    }

    #[test]
    fn the_mouse_cannot_take_what_is_on_a_locked_layer() {
        let mut a = App::new(1280, 800, 2);
        typed(&mut a, "layer new KEPT red 0.25");
        typed(&mut a, "layer set KEPT");
        typed(&mut a, "line 10,10 60,10");
        typed(&mut a, "");
        typed(&mut a, "layer set 0");
        typed(&mut a, "line 10,20 60,20");
        typed(&mut a, "");
        typed(&mut a, "layer lock KEPT");
        let px = |a: &App, x: f64, y: f64| {
            let (sx, sy) = a.view.to_screen(Point::new(x, y));
            (sx.floor() as i32, sy.floor() as i32)
        };
        // over the locked line nothing is marked; over the other, it is
        let on_locked = px(&a, 35.0, 10.0);
        a.handle(Event::MouseMove { x: on_locked.0, y: on_locked.1 + 2 });
        assert!(a.marked().is_empty());
        let on_free = px(&a, 35.0, 20.0);
        a.handle(Event::MouseMove { x: on_free.0, y: on_free.1 + 2 });
        assert_eq!(a.marked(), [1]);
        // a click on it says why not
        click(&mut a, Button::Left, on_locked.0, on_locked.1 + 2);
        assert!(a.commands.selection().is_empty());
        assert_eq!(
            *said(&a).last().unwrap(),
            "Object 1 (line) is on layer KEPT, which is locked: it can be seen and snapped to, but not selected or changed. \
             To change it, type layer unlock KEPT first."
        );
        // a crossing box over both takes the one, and shows only that one as about to be taken
        let (from, to) = (px(&a, 40.0, 25.0), px(&a, 30.0, 5.0));
        a.handle(Event::MouseDown { button: Button::Left, x: from.0, y: from.1, shift: false });
        a.handle(Event::MouseMove { x: to.0, y: to.1 });
        assert_eq!(a.marked(), [1]);
        a.handle(Event::MouseUp { button: Button::Left });
        assert_eq!(a.commands.selection(), [1]);
        assert!(said(&a).last().unwrap().ends_with("1 object touched, 1 added; 1 in the selection. 1 object on locked layers is left alone."));
        // the Delete key takes the one selected and leaves the locked line
        a.handle(Event::Delete);
        assert_eq!(a.drawing.entities, [Entity::Line { a: Point::new(10.0, 10.0), b: Point::new(60.0, 10.0) }]);
        assert_eq!(a.drawing.layer(0).name, "KEPT");
        // a click near its end still snaps a new line onto it
        typed(&mut a, "line");
        let end = px(&a, 10.0, 10.0);
        click(&mut a, Button::Left, end.0 + 3, end.1 - 3);
        assert_eq!(*said(&a).last().unwrap(), "line - first point: end 10,10");
    }

    #[test]
    fn the_dimension_style_panel_is_under_the_layer_panel() {
        // its heading, a row for each of two styles, the heading of the settings, the five
        // settings and the buttons: ten rows of 22 pixels and the padding
        let l = Layout::with_panels(1280, 800, 2, true, 2);
        assert_eq!(l.layers, Rect::new(931, 0, 349, 248));
        assert_eq!(l.styles, Rect::new(931, 248, 349, 226));
        assert_eq!(l.props, Rect::new(931, 474, 349, 138));
        let plain = Layout::with_layers(1280, 800, 2, true);
        assert_eq!((l.drawing, l.panel, l.status), (plain.drawing, plain.panel, plain.status));
        // no more than four styles have a row at once
        assert_eq!([1, 4, 5, 9].map(|styles| Layout::with_panels(1280, 800, 2, true, styles).styles.h()), [204, 270, 270, 270]);
        // with no style to list it has no height, and the column is as it was without it
        assert_eq!(Layout::with_panels(1280, 800, 2, true, 0), plain);
        assert_eq!(plain.styles, Rect::new(931, 474, 349, 0));
        // it is part of the column: without the layer panel there is none of it
        assert_eq!(Layout::with_panels(1280, 800, 2, false, 2), Layout::new(1280, 800, 2));
        assert_eq!(Layout::new(1280, 800, 2).styles, Rect::new(1280, 612, 0, 0));
        // a window too low for all three leaves out the properties panel first, then this
        // one; the layer panel keeps its heading, three rows and its buttons
        let high = |h: usize| {
            let l = Layout::with_panels(1280, h, 2, true, 2);
            (l.layers.h(), l.styles.h(), l.props.h())
        };
        assert_eq!(high(668), (116, 226, 138));
        assert_eq!(high(667), (253, 226, 0));
        assert_eq!(high(530), (116, 226, 0));
        assert_eq!(high(529), (203, 0, 138));
        assert_eq!(high(441), (253, 0, 0));
    }

    #[test]
    fn the_dimension_style_panel_has_a_row_for_each_style_and_each_setting() {
        let mut a = App::new(1280, 800, 2);
        assert!(a.style_rows().is_empty() && a.setting_rows().is_empty() && a.style_buttons().is_empty(), "no panel, no rows");
        assert_eq!(a.settings_heading_row(), None);
        // a second style brings the panel, and the layer panel above it though there is one layer
        typed(&mut a, "dimstyle new ISO");
        assert_eq!(a.layout, Layout::with_panels(1280, 800, 2, true, 2));
        let (panel, rows, settings, buttons) = (a.layout.styles, a.style_rows(), a.setting_rows(), a.style_buttons());
        assert_eq!(rows.iter().map(|row| row.style).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(settings.iter().map(|row| row.setting).collect::<Vec<_>>(), Setting::ALL);
        assert_eq!(buttons.iter().map(|(button, _)| button.label()).collect::<Vec<_>>(), ["New", "Rename", "Delete"]);
        assert_eq!((a.style_heading(), a.settings_heading()), ("Dimension styles".to_string(), "Settings of Standard".to_string()));
        // top to bottom: the heading, the styles, the settings' heading, the settings, the buttons
        let heading = a.settings_heading_row().unwrap();
        let tops: Vec<i32> = rows.iter().map(|row| row.row.y0).chain([heading.y0]).chain(settings.iter().map(|row| row.row.y0)).collect();
        assert_eq!(tops, [274, 296, 318, 340, 362, 384, 406, 428]);
        assert!(settings[4].row.y1 <= buttons[0].1.y0 && buttons[0].1.y1 <= panel.y1);
        // every part is inside the panel, and the parts of a row lie side by side
        for row in &rows {
            assert!(panel.x0 < row.mark.x0 && row.mark.x1 == row.name.x0 && row.name.x1 < row.units.x0 && row.units.x1 <= panel.x1 - 6);
            assert_eq!((row.name.w(), row.units.w()), (16 * 12, 10 * 12));
        }
        for row in &settings {
            assert!(panel.x0 < row.label.x0 && row.label.x1 == row.back.x0 && row.back.x1 == row.value.x0);
            assert!(row.value.x1 == row.on.x0 && row.on.x1 <= panel.x1 - 6);
            // the longest value there is, inch fractional, has room
            assert_eq!(row.value.w(), 15 * 12);
            // what a click is on: the arrowheads, the value, and nothing on the label
            assert_eq!(row.click_at(mid(row.back).0, mid(row.back).1), Some(SettingClick::Back));
            assert_eq!(row.click_at(mid(row.value).0, mid(row.value).1), Some(SettingClick::Value));
            assert_eq!(row.click_at(mid(row.on).0, mid(row.on).1), Some(SettingClick::On));
            assert_eq!(row.click_at(mid(row.label).0, mid(row.label).1), None);
        }
        for pair in buttons.windows(2) {
            assert!(pair[0].1.x1 < pair[1].1.x0);
        }
        assert!(buttons[2].1.x1 < panel.x1);
        // a third style is one more row, taken from the layer panel
        typed(&mut a, "dimstyle new INCH");
        assert_eq!((a.layout.layers.h(), a.layout.styles.h(), a.style_rows().len()), (226, 248, 3));
        // with one style left the panel is gone, and with it the column
        typed(&mut a, "dimstyle delete ISO");
        typed(&mut a, "dimstyle delete INCH");
        assert_eq!(a.layout, Layout::new(1280, 800, 2));
        // unless it is told to stay
        typed(&mut a, "dimstyle panel on");
        assert_eq!(a.layout, Layout::with_panels(1280, 800, 2, true, 1));
        assert_eq!(a.style_rows().len(), 1);
    }

    #[test]
    fn clicks_in_the_dimension_style_panel_set_and_change_styles() {
        let mut a = App::new(1280, 800, 2);
        typed(&mut a, "line 0,0 100,0");
        typed(&mut a, "");
        typed(&mut a, "dimstyle new ISO");
        typed(&mut a, "dim 0,0 100,0 50,-20");
        // a click on a style's row makes it the current one, wherever in the row it is
        let iso = a.style_rows()[1];
        click(&mut a, Button::Left, mid(iso.units).0, mid(iso.units).1);
        assert_eq!((a.drawing.dim_current(), a.settings_heading()), (1, "Settings of ISO".to_string()));
        assert_eq!(*said(&a).last().unwrap(), "Current dimension style: ISO. New dimensions are drawn in it: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal.");
        typed(&mut a, "dim 0,0 100,0 50,-40");
        // the arrowheads beside a setting step it, and the dimension of the style follows
        let settings = a.setting_rows();
        let on = |a: &mut App, nth: usize, forward: bool| {
            let at = mid(if forward { settings[nth].on } else { settings[nth].back });
            click(a, Button::Left, at.0, at.1);
        };
        on(&mut a, 1, true);
        on(&mut a, 1, true);
        on(&mut a, 0, false);
        on(&mut a, 3, false);
        on(&mut a, 4, true);
        assert_eq!(a.drawing.style_now().text(), "arrow 2.5, text 4.5, gap 1, to 1/256, mm fractional");
        assert_eq!(*said(&a).last().unwrap(), "Style ISO: units mm fractional (it was mm decimal); its 1 dimension is redrawn. Lengths are written to the nearest 1/256. Only what is written changes: what it measures is as it was.");
        assert_eq!((a.drawing.entities[2].style(), a.drawing.entities[1].style()), (Some(a.drawing.style_now()), Some(crate::dimstyle::Style::STANDARD)));
        // a click on a value asks for it at the prompt; a click on a label is nothing
        click(&mut a, Button::Left, mid(settings[2].label).0, mid(settings[2].label).1);
        assert_eq!(a.commands.prompt(), "Command:");
        click(&mut a, Button::Left, mid(settings[2].value).0, mid(settings[2].value).1);
        assert_eq!(a.commands.prompt(), "dimstyle gap - space between the dimension line and the text in drawing units, 0 or more, such as 1:");
        typed(&mut a, "0.5");
        assert_eq!((a.drawing.style_now().gap, a.commands.prompt()), (0.5, "Command:"));
        // New asks for a name; Rename and Delete for a row
        let buttons = a.style_buttons();
        click(&mut a, Button::Left, mid(buttons[0].1).0, mid(buttons[0].1).1);
        assert_eq!(a.commands.prompt(), "dimstyle new - name of the new style, which starts as a copy of the current one:");
        typed(&mut a, "BIG");
        assert_eq!(a.style_rows().len(), 3);
        // the panel has grown upwards by a row: its foot, and the buttons at it, are where they were
        assert_eq!(a.style_buttons()[0].1, buttons[0].1);
        click(&mut a, Button::Left, mid(buttons[1].1).0, mid(buttons[1].1).1);
        let big = a.style_rows()[2];
        click(&mut a, Button::Left, mid(big.name).0, mid(big.name).1);
        assert_eq!(a.commands.prompt(), "dimstyle rename - its new name:");
        typed(&mut a, "LARGE");
        assert_eq!(a.drawing.dim_styles()[2].name, "LARGE");
        click(&mut a, Button::Left, mid(buttons[2].1).0, mid(buttons[2].1).1);
        let large = a.style_rows()[2];
        click(&mut a, Button::Left, mid(large.name).0, mid(large.name).1);
        assert_eq!((a.drawing.dim_styles().len(), a.commands.prompt()), (2, "Command:"));
        assert_eq!(*said(&a).last().unwrap(), "Style LARGE deleted; 2 styles left.");
        // the wheel over the panel does not zoom the drawing
        let scale = a.view.scale;
        a.handle(Event::MouseMove { x: mid(iso.name).0, y: mid(iso.name).1 });
        a.handle(Event::Wheel { notches: 1.0 });
        assert_eq!(a.view.scale, scale);
        assert!(a.commands.log.iter().all(|line| line.kind != crate::commands::LogKind::Error));
    }

    #[test]
    fn the_wheel_brings_more_than_four_styles_into_view() {
        let mut a = App::new(1280, 800, 2);
        for name in ["A1", "B2", "C3", "D4", "E5"] {
            typed(&mut a, &format!("dimstyle new {name}"));
        }
        assert_eq!(a.layout.styles.h(), 270);
        let listed = |a: &App| a.style_rows().iter().map(|row| a.drawing.dim_styles()[row.style].name.clone()).collect::<Vec<_>>();
        assert_eq!((listed(&a), a.style_heading()), (vec!["Standard".to_string(), "A1".into(), "B2".into(), "C3".into()], "Dim styles 1 to 4 of 6".to_string()));
        let at = mid(a.style_rows()[0].name);
        a.handle(Event::MouseMove { x: at.0, y: at.1 });
        a.handle(Event::Wheel { notches: -1.0 });
        assert_eq!((listed(&a)[0].as_str(), a.style_heading()), ("A1", "Dim styles 2 to 5 of 6".to_string()));
        a.handle(Event::Wheel { notches: -5.0 });
        assert_eq!((listed(&a), a.style_heading()), (vec!["B2".to_string(), "C3".into(), "D4".into(), "E5".into()], "Dim styles 3 to 6 of 6".to_string()));
        // a click is on the style its row now shows
        click(&mut a, Button::Left, at.0, at.1);
        assert_eq!(a.drawing.dim_styles()[a.drawing.dim_current()].name, "B2");
        // the settings and the buttons are where they were: only the list moves
        assert_eq!(a.setting_rows()[0].row.y0, a.style_rows()[3].row.y1 + 22);
        a.handle(Event::Wheel { notches: 9.0 });
        assert_eq!(listed(&a)[0], "Standard");
        // with a style fewer the list is no longer scrolled past its end
        a.handle(Event::Wheel { notches: -9.0 });
        typed(&mut a, "dimstyle delete E5");
        typed(&mut a, "dimstyle delete D4");
        assert_eq!((listed(&a), a.style_heading()), (vec!["Standard".to_string(), "A1".into(), "B2".into(), "C3".into()], "Dimension styles".to_string()));
    }

    #[test]
    fn a_text_is_typed_at_the_prompt_with_its_spaces_and_its_signs() {
        let mut a = app();
        typed(&mut a, "text 10,20 5 30");
        assert_eq!(a.commands.prompt(), "text - the text:");
        // typed a key at a time, a space is a character like any other, and so is a sign
        for key in ["HOLE", " ", "\u{d8}", "8", " ", "\u{b1}", "0.1", " ", " ", "x"] {
            a.handle(Event::Text(key.to_string()));
        }
        a.handle(Event::Backspace);
        assert_eq!(a.input, "HOLE \u{d8}8 \u{b1}0.1  ");
        // what is typed is shown where it will be written, before it is entered
        let shown = a.commands.writing(&a.input, &a.drawing);
        assert!(matches!(&shown, Some(Entity::Text { lines, .. }) if lines[0] == "HOLE \u{d8}8 \u{b1}0.1"), "{shown:?}");
        assert!(a.drawing.entities.is_empty());
        a.handle(Event::Enter);
        assert_eq!(a.drawing.entities, shown.into_iter().collect::<Vec<_>>());
        assert!(a.commands.idle() && a.input.is_empty());
        assert_eq!(a.commands.log.last().unwrap().text, "Text \"HOLE \u{d8}8 \u{b1}0.1\", 5 high at 30\u{b0}, justified left: object 1.");
        // Escape rubs out what is typed and leaves the command; nothing is written
        typed(&mut a, "mtext 0,0 5 0");
        a.handle(Event::Text("NOT THIS".to_string()));
        a.handle(Event::Escape);
        assert!(a.commands.idle() && a.input.is_empty());
        assert_eq!(a.drawing.entities.len(), 1);
    }

    #[test]
    fn the_note_of_a_leader_is_typed_at_the_prompt_with_its_spaces_and_its_signs() {
        let mut a = app();
        typed(&mut a, "circle 40,20 5");
        typed(&mut a, "leader 40,30 50,35 56,35");
        assert_eq!(a.commands.prompt(), "leader - the note:");
        // typed a key at a time, a space is a character like any other, and so is a sign
        for key in ["\u{d8}", "8", " ", "THRU", " ", "2", " ", "PLACES", " ", "x"] {
            a.handle(Event::Text(key.to_string()));
        }
        a.handle(Event::Backspace);
        assert_eq!(a.input, "\u{d8}8 THRU 2 PLACES ");
        // the leader is shown with what is typed before it is entered, and is not in the drawing yet
        let shown = a.commands.writing(&a.input, &a.drawing);
        assert!(matches!(&shown, Some(Entity::Leader { text, points, .. }) if text == "\u{d8}8 THRU 2 PLACES" && points.len() == 3), "{shown:?}");
        assert_eq!(a.drawing.entities.len(), 1);
        a.handle(Event::Enter);
        assert_eq!(a.drawing.entities[1..], shown.into_iter().collect::<Vec<_>>()[..]);
        assert!(a.commands.idle() && a.input.is_empty());
        assert_eq!(a.drawing.leader_on(1), Some(0));
        // Escape rubs out what is typed and leaves the command; nothing is drawn
        typed(&mut a, "leader 40,10 50,5 56,5");
        a.handle(Event::Text("NOT THIS".to_string()));
        a.handle(Event::Escape);
        assert!(a.commands.idle() && a.input.is_empty());
        assert_eq!(a.drawing.entities.len(), 2);
    }
}
