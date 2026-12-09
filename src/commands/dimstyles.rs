//! The `dimstyle` command and the clicks of the dimension style panel on
//! its rows, its settings and its buttons.
//!
//! `dimstyle` takes one option and what that option needs, then ends, as
//! `layer` does: `dimstyle new ISO`, `dimstyle decimals ISO 2`, `dimstyle
//! units INCH inch fractional`, `dimstyle set ISO`. Typed alone it lists the
//! styles and asks for the option.
//!
//! A setting is changed in the style, and the drawing gives it at once to
//! every dimension drawn in that style (`Drawing::set_style`): there is no
//! moment at which a dimension shows what its style no longer says. None of
//! it touches what a dimension measures, which is worked out from its
//! points each time; the style only says how that is written.
//!
//! A line of `dimstyle` that is refused anywhere along it changes nothing,
//! as for `layer`.

use super::{Active, Commands, objects};
use crate::coords::number;
use crate::dimstyle::{self, Form, Setting, Style, Unit};
use crate::drawing::Drawing;
use crate::view::View;

/// What `dimstyle` does to the style that is named next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Op {
    New,
    Set,
    /// Change one of its settings.
    Edit(Setting),
    Rename,
    Delete,
    /// Draw the selected dimensions in it.
    Put,
}

/// What `dimstyle` is asking for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask {
    /// What to do.
    Option,
    /// The name of the style to do it to.
    Name(Op),
    /// What a setting of the style at this place is to be.
    Value { style: usize, setting: Setting },
    /// The second of the two words units can have, the first of which has
    /// been taken: `was` is what the style was before it.
    Units { style: usize, was: Style },
    /// The name the style at this place is to have from now on.
    NewName { style: usize },
    /// The style the dimensions of the style at this place are drawn in,
    /// before it is deleted.
    Into { style: usize },
    /// Whether the panel is shown.
    Panel,
}

/// What a click in the dimension style panel is on, in the row of one
/// setting of the current style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingClick {
    /// The arrowhead before the value: a step down.
    Back,
    /// The value itself: type a new one.
    Value,
    /// The arrowhead after the value: a step up.
    On,
}

/// The buttons at the foot of the dimension style panel. Each starts the
/// option of `dimstyle` it is named for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StyleButton {
    New,
    Rename,
    Delete,
}

impl StyleButton {
    pub const ALL: [StyleButton; 3] = [StyleButton::New, StyleButton::Rename, StyleButton::Delete];

    /// What the button says.
    pub fn label(self) -> &'static str {
        match self {
            StyleButton::New => "New",
            StyleButton::Rename => "Rename",
            StyleButton::Delete => "Delete",
        }
    }

    /// The line a click on it types.
    fn line(self) -> &'static str {
        match self {
            StyleButton::New => "dimstyle new",
            StyleButton::Rename => "dimstyle rename",
            StyleButton::Delete => "dimstyle delete",
        }
    }
}

const OPTIONS: &str = "new, set, arrow, text, gap, decimals, units, rename, delete, put, panel, list";

/// `no dimensions`, `1 dimension`, `5 dimensions`.
fn dimensions(n: usize) -> String {
    match n {
        0 => "no dimensions".to_string(),
        1 => "1 dimension".to_string(),
        n => format!("{n} dimensions"),
    }
}

/// What is drawn in a style, counted: `no dimensions`, `3 dimensions`,
/// `1 leader`, `3 dimensions and 1 leader`. `places` are the places of the
/// objects in the drawing.
fn counted(drawing: &Drawing, places: &[usize]) -> String {
    let leaders = places.iter().filter(|&&i| drawing.entities[i].is_leader()).count();
    let said = match leaders {
        1 => "1 leader".to_string(),
        n => format!("{n} leaders"),
    };
    match (places.len() - leaders, leaders) {
        (dims, 0) => dimensions(dims),
        (0, _) => said,
        (dims, _) => format!("{} and {said}", dimensions(dims)),
    }
}

/// What is said after a style is changed of what is drawn in it, at
/// `places`.
fn redrawn(drawing: &Drawing, places: &[usize]) -> String {
    match places.len() {
        0 => "no dimension is drawn in it yet".to_string(),
        1 => format!("its {} is redrawn", counted(drawing, places)),
        _ => format!("its {} are redrawn", counted(drawing, places)),
    }
}

/// What a setting is called in a sentence.
fn called(setting: Setting) -> &'static str {
    match setting {
        Setting::Arrow => "arrow size",
        Setting::Text => "text height",
        Setting::Gap => "gap",
        Setting::Decimals => "decimals",
        Setting::Units => "units",
    }
}

impl Commands {
    pub(super) fn style_prompt(&self, ask: Ask) -> &'static str {
        match ask {
            Ask::Option => "dimstyle - new, set, arrow, text, gap, decimals, units, rename, delete, put, panel, list (Enter ends):",
            Ask::Name(Op::New) => "dimstyle new - name of the new style, which starts as a copy of the current one:",
            Ask::Name(Op::Set) => "dimstyle set - name of the style new dimensions are to be drawn in (or click it in the panel):",
            Ask::Name(Op::Edit(Setting::Arrow)) => "dimstyle arrow - name of the style (or click it in the panel):",
            Ask::Name(Op::Edit(Setting::Text)) => "dimstyle text - name of the style (or click it in the panel):",
            Ask::Name(Op::Edit(Setting::Gap)) => "dimstyle gap - name of the style (or click it in the panel):",
            Ask::Name(Op::Edit(Setting::Decimals)) => "dimstyle decimals - name of the style (or click it in the panel):",
            Ask::Name(Op::Edit(Setting::Units)) => "dimstyle units - name of the style (or click it in the panel):",
            Ask::Name(Op::Rename) => "dimstyle rename - name of the style (or click it in the panel):",
            Ask::Name(Op::Delete) => "dimstyle delete - name of the style (or click it in the panel):",
            Ask::Name(Op::Put) => "dimstyle put - name of the style the selected dimensions are to be drawn in (or click it in the panel):",
            Ask::Value { setting: Setting::Arrow, .. } => "dimstyle arrow - length of the arrowheads in drawing units, more than 0, such as 2.5 or 3:",
            Ask::Value { setting: Setting::Text, .. } => "dimstyle text - height of the text in drawing units, more than 0, such as 2.5 or 3.5:",
            Ask::Value { setting: Setting::Gap, .. } => "dimstyle gap - space between the dimension line and the text in drawing units, 0 or more, such as 1:",
            Ask::Value { setting: Setting::Decimals, .. } => {
                "dimstyle decimals - how many decimals are written, 0 to 9 (in a fractional style 4 is to the nearest 1/16):"
            }
            Ask::Value { setting: Setting::Units, .. } | Ask::Units { .. } => {
                "dimstyle units - mm or inch, decimal or fractional, or one of each as in inch fractional:"
            }
            Ask::NewName { .. } => "dimstyle rename - its new name:",
            Ask::Into { .. } => "dimstyle delete - name of the style its dimensions are drawn in from now on (or click it in the panel; Enter leaves the style as it is):",
            Ask::Panel => "dimstyle panel - on, off, or auto to show it when there is a style besides Standard:",
        }
    }

    /// Whether the dimension style panel is on the screen: as `dimstyle
    /// panel` has set it, or else whenever the drawing has a style besides
    /// `Standard`.
    pub fn style_panel_shown(&self, drawing: &Drawing) -> bool {
        self.style_panel.unwrap_or(drawing.styled())
    }

    /// `dimstyle` typed: alone it lists the styles before it asks.
    pub(super) fn style_start(&mut self, drawing: &Drawing) -> Active {
        if !self.more_words {
            self.style_list(drawing);
        }
        Active::Style(Ask::Option)
    }

    /// One line for each style, in the order they were made.
    fn style_list(&mut self, drawing: &Drawing) {
        let styles = drawing.dim_styles();
        let current = &styles[drawing.dim_current()].name;
        self.info(match styles.len() {
            1 => format!("1 dimension style; new dimensions are drawn in {current}."),
            count => format!("{count} dimension styles; new dimensions are drawn in {current}."),
        });
        for (place, named) in styles.iter().enumerate() {
            self.info(format!(
                "  {}: {}, {}{}",
                named.name,
                named.style.text(),
                counted(drawing, &drawing.drawn_in(place)),
                if place == drawing.dim_current() { ", current" } else { "" }
            ));
        }
    }

    /// Enter while `dimstyle` asks ends the command; a style that was to
    /// be deleted is left.
    pub(super) fn style_enter(&mut self, ask: Ask, drawing: &Drawing) {
        if let Ask::Into { style } = ask
            && let Some(named) = drawing.dim_styles().get(style)
        {
            self.info(format!("Style {} is left as it is.", named.name));
        }
        self.active = Active::Idle;
    }

    /// The button of the dimension style panel that stands for what
    /// `dimstyle` is asking now, if one does.
    pub fn style_button_lit(&self) -> Option<StyleButton> {
        match self.active {
            Active::Style(Ask::Name(Op::New)) => Some(StyleButton::New),
            Active::Style(Ask::Name(Op::Rename) | Ask::NewName { .. }) => Some(StyleButton::Rename),
            Active::Style(Ask::Name(Op::Delete) | Ask::Into { .. }) => Some(StyleButton::Delete),
            _ => None,
        }
    }

    /// The setting of the current style whose value `dimstyle` is asking
    /// for now, if it is asking for one: its row in the panel is lit.
    pub fn style_setting_lit(&self, drawing: &Drawing) -> Option<Setting> {
        match self.active {
            Active::Style(Ask::Value { style, setting }) if style == drawing.dim_current() => Some(setting),
            Active::Style(Ask::Units { style, .. }) if style == drawing.dim_current() => Some(Setting::Units),
            _ => None,
        }
    }

    /// Ends whatever command is running, as Escape does, for a click in
    /// the panel to start its own.
    fn clear_for_style_click(&mut self) {
        self.once = None;
        self.resume = None;
        if !matches!(self.active, Active::Idle) {
            self.info("*Cancel*");
            self.active = Active::Idle;
        }
    }

    /// A click on a button at the foot of the dimension style panel: the
    /// same as its line typed at the empty prompt, which leaves `dimstyle`
    /// asking for a name. A second click on the button takes the question
    /// back.
    pub fn style_button(&mut self, button: StyleButton, drawing: &mut Drawing, view: &mut View) {
        let lit = self.style_button_lit() == Some(button);
        self.clear_for_style_click();
        if !lit {
            self.submit(button.line(), drawing, view);
        }
    }

    /// A click on the row of a style in the panel: the same as `dimstyle
    /// set` and its name typed at the empty prompt. While `dimstyle` is
    /// asking for the name of a style, the click is the answer.
    pub fn style_click(&mut self, place: usize, drawing: &mut Drawing, view: &mut View) {
        let Some(name) = drawing.dim_styles().get(place).map(|named| named.name.clone()) else { return };
        match self.active {
            Active::Style(Ask::Name(op)) if op != Op::New => {
                self.echo(&name);
                self.tidy(drawing);
                self.style_named(op, place, true, drawing);
            }
            Active::Style(Ask::Into { style: from }) => {
                self.echo(&name);
                self.tidy(drawing);
                self.style_delete_into(from, place, drawing);
            }
            _ => {
                self.clear_for_style_click();
                self.submit(&format!("dimstyle set {name}"), drawing, view);
            }
        }
    }

    /// A click on the row of a setting of the current style: on its value,
    /// the same as `dimstyle`, the setting and the name of the style typed
    /// at the empty prompt, which asks for the new value; on an arrowhead,
    /// the same with the value a step down or up. A step that would leave
    /// what the setting can be says so and changes nothing.
    pub fn setting_click(&mut self, setting: Setting, click: SettingClick, drawing: &mut Drawing, view: &mut View) {
        let named = &drawing.dim_styles()[drawing.dim_current()];
        let (name, style) = (named.name.clone(), named.style);
        let mut line = format!("dimstyle {} {name}", setting.name());
        if click != SettingClick::Value {
            let forward = click == SettingClick::On;
            match style.stepped(setting, forward) {
                Some(next) => line += &format!(" {}", next.value(setting)),
                None => {
                    self.clear_for_style_click();
                    let end = if forward { "the most" } else { "the least" };
                    self.info(format!("Style {name}: the {} is {}, {end} it can be.", called(setting), style.value(setting)));
                    return;
                }
            }
        }
        self.clear_for_style_click();
        self.submit(&line, drawing, view);
    }

    /// One word for `dimstyle`; false means it could not be used.
    pub(super) fn style_word(&mut self, ask: Ask, word: &str, drawing: &mut Drawing) -> bool {
        let lower = word.to_ascii_lowercase();
        match ask {
            Ask::Option => {
                let next = match lower.as_str() {
                    "new" | "n" => Ask::Name(Op::New),
                    "set" | "s" | "current" => Ask::Name(Op::Set),
                    "rename" | "ren" => Ask::Name(Op::Rename),
                    "delete" | "del" => Ask::Name(Op::Delete),
                    "put" => {
                        self.tidy(drawing);
                        if self.selection.is_empty() {
                            self.active = Active::Idle;
                            return self.refuse("Nothing is selected. Select the dimensions first, then type dimstyle put and the name of the style.");
                        }
                        Ask::Name(Op::Put)
                    }
                    "panel" => Ask::Panel,
                    "list" | "ls" | "?" => {
                        self.style_list(drawing);
                        self.active = Active::Idle;
                        return true;
                    }
                    _ => match Setting::named(word) {
                        Some(setting) => Ask::Name(Op::Edit(setting)),
                        None => return self.other_command_or(word, &format!("is not something dimstyle does. Type one of {OPTIONS}."), drawing),
                    },
                };
                self.active = Active::Style(next);
                true
            }
            Ask::Name(Op::New) => self.style_new(word, drawing),
            Ask::Name(op) => match drawing.find_style(word) {
                Some(place) => self.style_named(op, place, false, drawing),
                None => {
                    let complaint = format!("is not the name of a dimension style. The styles are: {}.", self.style_names(drawing));
                    self.other_command_or(word, &complaint, drawing)
                }
            },
            Ask::Value { style, setting } => self.style_value(style, setting, None, word, drawing),
            Ask::Units { style, was } => self.style_value(style, Setting::Units, Some(was), word, drawing),
            // A name that cannot be ends the command: asked again, the
            // next line of a script would be taken for the name.
            Ask::NewName { style: place } => {
                if let Some(fault) = dimstyle::name_fault(word) {
                    self.active = Active::Idle;
                    return self.refuse(fault);
                }
                if let Some(other) = drawing.find_style(word).filter(|&other| other != place) {
                    self.active = Active::Idle;
                    return self.refuse(format!("There is a style {} already.", drawing.dim_styles()[other].name));
                }
                let was = drawing.dim_styles()[place].name.clone();
                drawing.rename_style(place, word);
                self.active = Active::Idle;
                let held = drawing.drawn_in(place);
                self.info(if was == word {
                    format!("Style {was} is called {word} already.")
                } else {
                    match held.len() {
                        0 => format!("Style {was} is now called {word}."),
                        1 => format!("Style {was} is now called {word}; its {} stays in it.", counted(drawing, &held)),
                        _ => format!("Style {was} is now called {word}; its {} stay in it.", counted(drawing, &held)),
                    }
                });
                true
            }
            Ask::Into { style: from } => match drawing.find_style(word) {
                Some(to) => self.style_delete_into(from, to, drawing),
                None => {
                    let complaint =
                        format!("is not the name of a style for the dimensions to be drawn in. The styles are: {}.", self.style_names(drawing));
                    self.other_command_or(word, &complaint, drawing)
                }
            },
            Ask::Panel => {
                let (setting, text) = match lower.as_str() {
                    "on" if self.layer_panel == Some(false) => {
                        (Some(true), "Dimension style panel on. It is under the layer panel, which is off: layer panel on shows both.")
                    }
                    "on" => (Some(true), "Dimension style panel on, under the layer panel."),
                    "off" => (Some(false), "Dimension style panel off."),
                    "auto" => (None, "Dimension style panel auto: it is shown when the drawing has a style besides Standard."),
                    _ => return self.other_command_or(word, "is not on, off or auto.", drawing),
                };
                self.style_panel = setting;
                self.active = Active::Idle;
                self.info(text);
                true
            }
        }
    }

    /// The names of the styles, for a complaint.
    fn style_names(&self, drawing: &Drawing) -> String {
        drawing.dim_styles().iter().map(|named| named.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// `dimstyle new` and a name: a style with the settings of the current
    /// one. It does not become the current style by being made.
    fn style_new(&mut self, name: &str, drawing: &mut Drawing) -> bool {
        // A name that cannot be ends the command: asked again, the next
        // line of a script would be taken for the name.
        if let Some(fault) = dimstyle::name_fault(name) {
            self.active = Active::Idle;
            return self.refuse(fault);
        }
        if let Some(place) = drawing.find_style(name) {
            self.active = Active::Idle;
            return self.refuse(format!("There is a style {} already.", drawing.dim_styles()[place].name));
        }
        let from = drawing.dim_styles()[drawing.dim_current()].name.clone();
        let place = drawing.add_style(name);
        self.active = Active::Idle;
        self.info(format!(
            "Style {name} made, a copy of {from}: {}. New dimensions are still drawn in {from}; dimstyle set {name} changes that.",
            drawing.dim_styles()[place].style.text()
        ));
        true
    }

    /// An option of `dimstyle` for the style at `place`. `clicked`: the
    /// style was not named in a typed line but clicked in the panel, so
    /// what is still wanted can be asked for.
    fn style_named(&mut self, op: Op, place: usize, clicked: bool, drawing: &mut Drawing) -> bool {
        let name = drawing.dim_styles()[place].name.clone();
        let within = drawing.drawn_in(place);
        let (held, holds) = (within.len(), counted(drawing, &within));
        let current = place == drawing.dim_current();
        self.active = Active::Idle;
        match op {
            Op::New => false,
            Op::Set => {
                if current {
                    self.info(format!("{name} is the current dimension style already."));
                    return true;
                }
                drawing.set_dim_current(place);
                self.info(format!("Current dimension style: {name}. New dimensions are drawn in it: {}.", drawing.style_now().text()));
                true
            }
            Op::Edit(setting) => {
                self.active = Active::Style(Ask::Value { style: place, setting });
                true
            }
            Op::Rename => {
                if place == 0 {
                    return self.refuse(format!("Style {name} is the one every drawing starts with, and keeps its name. Its settings can be changed."));
                }
                self.active = Active::Style(Ask::NewName { style: place });
                true
            }
            Op::Delete => {
                if place == 0 {
                    return self.refuse(format!("Style {name} is the one every drawing starts with, and cannot be deleted."));
                }
                if current {
                    return self.refuse(format!(
                        "{name} is the current style, the one new dimensions are drawn in, so it cannot be deleted. \
                         Make another style the current one first: dimstyle set and its name."
                    ));
                }
                // What a block is made of is not in the drawing to be
                // drawn in another style.
                let in_blocks = drawing.blocks_in_style(place);
                if !in_blocks.is_empty() {
                    return self.refuse(format!(
                        "Style {name} has {} drawn in it, and a block cannot be changed or deleted yet, so the style cannot be deleted.",
                        Commands::of_blocks(&in_blocks, drawing)
                    ));
                }
                // The word after the name, unless another command starts
                // there, is the style the dimensions are drawn in instead.
                let named = self.next_word.as_deref().is_some_and(|next| drawing.find_style(next).is_some() || super::lookup(next).is_none());
                if named || (held > 0 && clicked) {
                    if !named {
                        self.info(format!(
                            "Style {name} has {holds} drawn in it, and {} to be drawn in another style before it is deleted.",
                            if held == 1 { "it has" } else { "they have" }
                        ));
                    }
                    self.active = Active::Style(Ask::Into { style: place });
                    return true;
                }
                if held > 0 {
                    return self.refuse(format!(
                        "Style {name} has {holds} drawn in it, and a style is not deleted from under {}. \
                         Say which style they are drawn in instead, as in dimstyle delete {name} {}.",
                        if within.iter().all(|&i| drawing.entities[i].is_leader()) { "its leaders" } else { "its dimensions" },
                        dimstyle::FIRST
                    ));
                }
                drawing.remove_style(place);
                let left = drawing.dim_styles().len();
                self.info(format!("Style {name} deleted; {left} {} left.", if left == 1 { "style" } else { "styles" }));
                true
            }
            Op::Put => self.style_put(place, drawing),
        }
    }

    /// The word typed for a setting of the style at `place`: its new
    /// value. One that the setting cannot have is refused, and the style
    /// and its dimensions are as they were.
    ///
    /// Units can have two words, as in `inch fractional`. The first is
    /// taken and nothing is said until the second has been: `before` is
    /// then what the style was before the first.
    fn style_value(&mut self, place: usize, setting: Setting, before: Option<Style>, word: &str, drawing: &mut Drawing) -> bool {
        let Some(named) = drawing.dim_styles().get(place).cloned() else {
            self.active = Active::Idle;
            return false;
        };
        let name = &named.name;
        let mut next = named.style;
        let was = before.unwrap_or(named.style);
        match setting {
            Setting::Arrow | Setting::Text | Setting::Gap => {
                let Some(size) = number(word) else {
                    let complaint = format!("is not a number, so it cannot be the {} of a style.", called(setting));
                    return self.other_command_or(word, &complaint, drawing);
                };
                if let Some(fault) = dimstyle::size_fault(size, setting == Setting::Gap) {
                    return self.refuse(format!("\"{word}\" cannot be the {} of a style: {fault} Style {name} is as it was.", called(setting)));
                }
                match setting {
                    Setting::Arrow => next.arrow = size,
                    Setting::Text => next.height = size,
                    _ => next.gap = size,
                }
            }
            Setting::Decimals => match dimstyle::decimals_named(word) {
                Ok(decimals) => next.decimals = decimals,
                Err(_) if number(word).is_none() && super::lookup(word).is_some() => return self.other_command_or(word, "", drawing),
                Err(fault) => return self.refuse(format!("{fault} Style {name} is as it was.")),
            },
            Setting::Units => match dimstyle::unit_named(word) {
                Some(Ok(unit)) => next.unit = unit,
                Some(Err(form)) => next.form = form,
                None => {
                    return self.other_command_or(
                        word,
                        "is not what a style writes lengths in. Type mm or inch, decimal or fractional, or one of each as in inch fractional.",
                        drawing,
                    );
                }
            },
        }
        // Of the two words units can have, the second is still to come:
        // the style has the first, and both are said together.
        let more = setting == Setting::Units && before.is_none() && self.next_word.as_deref().is_some_and(|next| dimstyle::unit_named(next).is_some());
        if more {
            drawing.set_style(place, next);
            self.active = Active::Style(Ask::Units { style: place, was });
            return true;
        }
        self.active = Active::Idle;
        if next == was {
            // The second word may have taken back what the first did.
            drawing.set_style(place, next);
            self.info(format!("Style {name} has {} {} already.", called(setting), was.value(setting)));
            return true;
        }
        drawing.set_style(place, next);
        let mut text = format!("Style {name}: {} {} (it was {}); {}.", setting.name(), next.value(setting), was.value(setting), redrawn(drawing, &drawing.drawn_in(place)));
        // What the number of decimals now stands for is said where it is
        // not plain: in a fractional style, and when a style becomes one.
        if next.form == Form::Fractional && (setting == Setting::Decimals || was.form != Form::Fractional) {
            text += &format!(" Lengths are written {}.", next.rounding().replace("to ", "to the nearest "));
        }
        if next.unit == Unit::Inch && was.unit != Unit::Inch {
            text += " The drawing is in millimetres: a length is divided by 25.4 to be written.";
        }
        // A leader measures nothing: this is said of the dimensions.
        let count = drawing.drawn_in(place).iter().filter(|&&i| drawing.entities[i].is_dimension()).count();
        if count > 0 && matches!(setting, Setting::Decimals | Setting::Units) {
            text += if count == 1 {
                " Only what is written changes: what it measures is as it was."
            } else {
                " Only what is written changes: what they measure is as it was."
            };
        }
        self.info(text);
        true
    }

    /// Deletes the style at `from` once the dimensions drawn in it are
    /// drawn in the style at `to`.
    fn style_delete_into(&mut self, from: usize, to: usize, drawing: &mut Drawing) -> bool {
        let (Some(style), Some(dest)) = (drawing.dim_styles().get(from).cloned(), drawing.dim_styles().get(to).cloned()) else {
            self.active = Active::Idle;
            return false;
        };
        let (name, into) = (&style.name, &dest.name);
        if to == from {
            return self.refuse(format!("{name} is the style being deleted, so its dimensions cannot stay in it. Name another style."));
        }
        let moved = drawing.drawn_in(from);
        let held = counted(drawing, &moved);
        for &i in &moved {
            drawing.put_in_style(i, to);
        }
        if !drawing.remove_style(from) {
            // Standard and the current style are refused before this is asked.
            self.active = Active::Idle;
            return self.refuse(format!("Style {name} cannot be deleted."));
        }
        self.active = Active::Idle;
        let left = drawing.dim_styles().len();
        let left = format!("{left} {} left.", if left == 1 { "style" } else { "styles" });
        self.info(match moved.len() {
            0 => format!("Style {name} deleted; it had no dimensions to be drawn in {into}. {left}"),
            1 => format!("Style {name} deleted: its {held} is drawn in {into} now: {}. {left}", dest.style.text()),
            _ => format!("Style {name} deleted: its {held} are drawn in {into} now: {}. {left}", dest.style.text()),
        });
        true
    }

    /// Draws the dimensions and leaders that are selected in the style at `place`,
    /// says so and ends the command. What else is selected is left alone.
    fn style_put(&mut self, place: usize, drawing: &mut Drawing) -> bool {
        let name = drawing.dim_styles()[place].name.clone();
        self.active = Active::Idle;
        self.tidy(drawing);
        let count = self.selection.len();
        if count == 0 {
            return self.refuse("Nothing is selected. Select the dimensions first, then type dimstyle put and the name of the style.");
        }
        let dims: Vec<usize> = self.selection.iter().copied().filter(|&i| drawing.entities[i].style().is_some()).collect();
        if dims.is_empty() {
            return self.refuse(format!(
                "{} selected {} a dimension, and only a dimension or a leader has a style. Select the dimensions first.",
                if count == 1 { "The object".to_string() } else { format!("None of the {}", objects(count)) },
                if count == 1 { "is not" } else { "is" }
            ));
        }
        let there = dims.iter().filter(|&&i| drawing.style_of(i) == Some(place)).count();
        for &i in &dims {
            drawing.put_in_style(i, place);
        }
        let put = counted(drawing, &dims);
        let mut text = match there {
            0 => format!("{put} put in style {name}: {}.", drawing.dim_styles()[place].style.text()),
            n if n == dims.len() => format!("The {put} selected {} in style {name} already.", if n == 1 { "is" } else { "are" }),
            n => format!("{put} put in style {name}; {n} of them {} in it already.", if n == 1 { "was" } else { "were" }),
        };
        match count - dims.len() {
            0 => {}
            1 => text += " The 1 other object selected is not a dimension and is as it was.",
            n => text += &format!(" The {n} other objects selected are not dimensions and are as they were."),
        }
        self.info(text);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::LogKind;
    use crate::dimension::Measure;
    use crate::drawing::Entity;
    use crate::geom::Point;

    const DEG: &str = "\u{b0}";
    const DIA: &str = "\u{d8}";

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    impl Bench {
        fn new() -> Bench {
            Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) }
        }

        /// A plate 200 by 120 (object 1) with a hole (2), its width (3)
        /// and its height (4) in the style `Standard`; then a style `ISO`
        /// made and set, and in it the diagonal of the plate (5), the
        /// diameter of the hole (6) and the angle of its lower left corner (7).
        fn plate() -> Bench {
            let mut b = Bench::new();
            b.run(&["rectangle 0,0 @200,120", "circle 50,60 15", "dim 0,0 200,0 100,-20", "dim 200,0 200,120 220,60"]);
            b.run(&["dimstyle new ISO", "dimstyle set ISO"]);
            b.run(&["dim 0,0 200,120 a 80,70", "dimdiameter 65,60 @30,30", "dimangular 100,0 0,60 30,30"]);
            assert_eq!(b.reads(), ["200", "120", "233.238075794", &format!("{DIA}30"), &format!("90{DEG}")]);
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

        /// What the last of `lines` printed, without what was typed.
        fn answer(&mut self, lines: &[&str]) -> Vec<String> {
            let (last, before) = lines.split_last().unwrap();
            self.run(before);
            let from = self.c.log.len();
            self.run(&[last]);
            self.c.log[from..].iter().filter(|l| l.kind != LogKind::Echo).map(|l| l.text.clone()).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }

        /// What every dimension reads, in the order they were drawn.
        fn reads(&self) -> Vec<String> {
            self.d.entities.iter().filter_map(Entity::reads).collect()
        }

        /// The settings of the style called `name`.
        fn style(&self, name: &str) -> Style {
            self.d.dim_styles()[self.d.find_style(name).unwrap_or_else(|| panic!("no style {name}"))].style
        }

        /// The names of the styles, with a star after the current one.
        fn styles(&self) -> Vec<String> {
            let styles = self.d.dim_styles().iter().enumerate();
            styles.map(|(place, named)| format!("{}{}", named.name, if place == self.d.dim_current() { "*" } else { "" })).collect()
        }

        /// The name of the style object `number` is drawn in.
        fn style_of(&self, number: usize) -> &str {
            &self.d.dim_styles()[self.d.style_of(number - 1).unwrap()].name
        }

        /// How high the text of the dimension that is object `number` is
        /// drawn, and how long its arrowheads are, to a hundredth: from
        /// the tip of one to the middle of its back, which is the stroke
        /// after the first side.
        fn sizes(&self, number: usize) -> (f64, f64) {
            let drawn = self.d.entities[number - 1].drawn().unwrap();
            let [low, _, _, up] = drawn.text_box;
            let tip = if matches!(self.d.entities[number - 1], Entity::Radial { .. }) { drawn.line.1 } else { drawn.line.0 };
            let side = drawn.strokes.iter().rposition(|(from, to)| *from == tip && to.dist(tip) < 0.9 * drawn.line.0.dist(drawn.line.1)).unwrap();
            let (left, right) = drawn.strokes[side + 1];
            let long = tip.dist(Point::new((left.x + right.x) / 2.0, (left.y + right.y) / 2.0));
            ((low.dist(up) * 1e6).round() / 1e6, (long * 100.0).round() / 100.0)
        }
    }

    use crate::dimstyle::Style;

    #[test]
    fn a_drawing_starts_with_the_style_standard() {
        let mut b = Bench::new();
        assert_eq!(b.styles(), ["Standard*"]);
        assert_eq!(b.style("Standard"), Style::STANDARD);
        assert!(!b.d.styled() && !b.c.style_panel_shown(&b.d) && !b.c.panel_shown(&b.d));
        assert_eq!(
            b.answer(&["dimstyle"]),
            ["1 dimension style; new dimensions are drawn in Standard.", "  Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal, no dimensions, current"]
        );
        assert_eq!(b.c.prompt(), "dimstyle - new, set, arrow, text, gap, decimals, units, rename, delete, put, panel, list (Enter ends):");
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "Command:");
        // the short name, and the list by its own word
        assert_eq!(b.answer(&["dst list"]).len(), 2);
        assert_eq!(b.c.prompt(), "Command:");
        // dimensions are drawn in it, as they were before there were styles
        b.run(&["line 0,0 100,0", "dim 0,0 100,0 50,-20"]);
        assert_eq!(b.d.entities[1], Entity::Dimension {
            a: Point::new(0.0, 0.0),
            b: Point::new(100.0, 0.0),
            at: Point::new(50.0, -20.0),
            kind: Measure::Level,
            style: Style::STANDARD
        });
        assert_eq!(b.answer(&["dimstyle list"])[1], "  Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal, 1 dimension, current");
        // Enter does not start dimstyle again: it is not a command to repeat
        b.run(&["line 0,0 5,5", "", "dimstyle list", ""]);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_new_style_is_a_copy_of_the_current_one_and_is_not_yet_the_current() {
        let mut b = Bench::new();
        assert_eq!(
            b.answer(&["dimstyle new ISO"]),
            ["Style ISO made, a copy of Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. \
              New dimensions are still drawn in Standard; dimstyle set ISO changes that."]
        );
        assert_eq!(b.styles(), ["Standard*", "ISO"]);
        assert_eq!(b.style("ISO"), Style { id: 1, ..Style::STANDARD });
        assert!(b.d.styled() && b.c.style_panel_shown(&b.d) && b.c.panel_shown(&b.d), "with a second style the panel comes");
        assert_eq!(
            b.answer(&["dimstyle set iso"]),
            ["Current dimension style: ISO. New dimensions are drawn in it: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal."]
        );
        assert_eq!(b.styles(), ["Standard", "ISO*"]);
        assert_eq!(b.answer(&["dimstyle set ISO"]), ["ISO is the current dimension style already."]);
        // the next is a copy of ISO as it now is, and gets a number of its own
        b.run(&["dimstyle text ISO 2.5", "dimstyle new FINE"]);
        assert_eq!(b.style("FINE"), Style { id: 2, height: 2.5, ..Style::STANDARD });
        // asked for one thing at a time
        b.run(&["dimstyle", "new"]);
        assert_eq!(b.c.prompt(), "dimstyle new - name of the new style, which starts as a copy of the current one:");
        b.run(&["BIG"]);
        assert_eq!((b.styles(), b.c.prompt()), (vec!["Standard".to_string(), "ISO*".into(), "FINE".into(), "BIG".into()], "Command:"));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        // names that cannot be
        assert_eq!(b.answer(&["dimstyle new iso"]), ["There is a style ISO already."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["dimstyle new a/b"]), ["The name of a style is made of letters, digits, - _ and . only; \"a/b\" has \"/\" in it."]);
        // the command has ended: the next line is not taken for the name
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["dimstyle new ABCDEFGHIJKLMNOPQ"]), ["\"ABCDEFGHIJKLMNOPQ\" has 17 characters; the name of a style has at most 16."]);
        b.run(&["dimstyle list"]);
        assert_eq!((b.styles().len(), b.c.prompt()), (4, "Command:"));
        // a name is a name, also when it is a word a command has
        b.run(&["dimstyle new A", "dimstyle new list", "dimstyle set list"]);
        assert_eq!((b.styles().len(), b.styles()[5].as_str(), b.c.prompt()), (6, "list*", "Command:"));
    }

    #[test]
    fn new_dimensions_are_drawn_in_the_current_style() {
        let mut b = Bench::new();
        b.run(&["rectangle 0,0 @200,120", "circle 50,60 15", "dimstyle new ISO", "dimstyle decimals ISO 2", "dimstyle arrow ISO 2.5"]);
        b.run(&["dim 0,0 200,120 a 80,70"]);
        assert_eq!((b.style_of(3), b.reads()[0].as_str()), ("Standard", "233.238075794"), "ISO is made but not set");
        b.run(&["dimstyle set ISO"]);
        // each kind says what it reads as its style writes it
        assert_eq!(b.answer(&["dim 0,0 200,120 a 80,90"])[0], "Dimension, aligned, reads 233.24: object 4.");
        assert_eq!(b.answer(&["dimradius 65,60 @30,30"])[1], "Dimension, radius, reads R15: object 5.");
        assert_eq!(b.answer(&["dimangular 100,0 200,60 150,25"])[3], format!("Dimension, angle, reads 90{DEG}: object 6."));
        for number in 4..=6 {
            assert_eq!((b.style_of(number), b.d.entities[number - 1].style()), ("ISO", Some(b.style("ISO"))), "object {number}");
        }
        assert_eq!(b.d.entities[2].style(), Some(Style::STANDARD));
        // the dimension a click would place is shown in the current style too
        b.run(&["dim 0,0 200,0"]);
        assert_eq!(b.c.preview(Point::new(100.0, -30.0))[0].style(), Some(b.style("ISO")));
        b.c.cancel();
        // back to Standard, and so are the dimensions drawn from then on
        b.run(&["dimstyle set Standard", "dim 0,0 200,0 100,-20"]);
        assert_eq!(b.style_of(7), "Standard");
        assert_eq!(b.sizes(7), (3.5, 3.0));
        assert_eq!(b.sizes(4), (3.5, 2.5));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn changing_a_style_redraws_every_dimension_drawn_in_it_at_once() {
        let mut b = Bench::plate();
        let standard: Vec<Entity> = b.d.entities[2..4].to_vec();
        assert_eq!([3, 4, 5, 6, 7].map(|n| b.sizes(n)), [(3.5, 3.0); 5]);
        assert_eq!(b.answer(&["dimstyle text ISO 5"]), ["Style ISO: text 5 (it was 3.5); its 3 dimensions are redrawn."]);
        assert_eq!([5, 6, 7].map(|n| b.sizes(n)), [(5.0, 3.0); 3], "all three, as soon as the line is entered");
        assert_eq!(b.answer(&["dimstyle arrow ISO 1.5"]), ["Style ISO: arrow 1.5 (it was 3); its 3 dimensions are redrawn."]);
        assert_eq!([5, 6, 7].map(|n| b.sizes(n)), [(5.0, 1.5); 3]);
        // the gap is from the dimension line to the foot of the text
        let foot = |b: &Bench| {
            let drawn = b.d.entities[4].drawn().unwrap();
            let [low, along, ..] = drawn.text_box;
            (crate::geom::dist_to_segment(low, drawn.line.0, drawn.line.1) * 1e9).round() / 1e9 + 0.0 * along.x
        };
        assert_eq!(foot(&b), 1.0);
        assert_eq!(b.answer(&["dimstyle gap ISO 0"]), ["Style ISO: gap 0 (it was 1); its 3 dimensions are redrawn."]);
        assert_eq!(foot(&b), 0.0);
        assert_eq!(b.answer(&["dimstyle gap ISO 2.25"]), ["Style ISO: gap 2.25 (it was 0); its 3 dimensions are redrawn."]);
        assert_eq!(foot(&b), 2.25);
        // the dimensions of the other style are as they were, to the bit
        assert_eq!(b.d.entities[2..4], standard[..]);
        assert_eq!([3, 4].map(|n| b.sizes(n)), [(3.5, 3.0); 2]);
        // and the other way about
        assert_eq!(b.answer(&["dimstyle text Standard 7"]), ["Style Standard: text 7 (it was 3.5); its 2 dimensions are redrawn."]);
        assert_eq!([3, 4, 5].map(|n| b.sizes(n)), [(7.0, 3.0), (7.0, 3.0), (5.0, 1.5)]);
        // what the style has already is said, and nothing is redrawn
        assert_eq!(b.answer(&["dimstyle text ISO 5.0"]), ["Style ISO has text height 5 already."]);
        // a style no dimension is drawn in
        assert_eq!(b.answer(&["dimstyle new SPARE", "dimstyle arrow SPARE 4"]), ["Style SPARE: arrow 4 (it was 1.5); no dimension is drawn in it yet."]);
        // a dimension selected, or on a locked layer, is redrawn like any other: it is the style that changes
        b.run(&["layer new L", "select 80,70", "", "layer put L", "layer lock L"]);
        assert_eq!(b.answer(&["dimstyle text ISO 4"]), ["Style ISO: text 4 (it was 5); its 3 dimensions are redrawn."]);
        assert_eq!(b.sizes(5), (4.0, 1.5));
        // asked for a step at a time, the value is asked for with what it can be
        b.run(&["dimstyle", "arrow"]);
        assert_eq!(b.c.prompt(), "dimstyle arrow - name of the style (or click it in the panel):");
        b.run(&["iso"]);
        assert_eq!(b.c.prompt(), "dimstyle arrow - length of the arrowheads in drawing units, more than 0, such as 2.5 or 3:");
        b.run(&["2"]);
        assert_eq!((b.sizes(5), b.c.prompt()), ((4.0, 2.0), "Command:"));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn rounding_changes_what_is_written_and_never_what_is_measured() {
        let mut b = Bench::plate();
        let before: Vec<Entity> = b.d.entities.clone();
        let measured: Vec<u64> = b.d.entities.iter().filter_map(Entity::measures).map(f64::to_bits).collect();
        assert_eq!(
            b.answer(&["dimstyle decimals ISO 2"]),
            ["Style ISO: decimals 2 (it was 9); its 3 dimensions are redrawn. Only what is written changes: what they measure is as it was."]
        );
        assert_eq!(b.reads()[2..], ["233.24".to_string(), format!("{DIA}30"), format!("90{DEG}")]);
        b.run(&["dimstyle decimals ISO 0"]);
        assert_eq!(b.reads()[2], "233");
        // nothing about any object but the style it carries is different
        for (now, was) in b.d.entities.iter().zip(&before) {
            let mut same = now.clone();
            same.restyle(was.style().unwrap_or(Style::STANDARD));
            assert_eq!(&same, was);
        }
        assert_eq!(b.d.entities.iter().filter_map(Entity::measures).map(f64::to_bits).collect::<Vec<_>>(), measured);
        // list says both
        let listed = b.answer(&["list 80,70"]);
        b.run(&[""]);
        assert!(listed[0].starts_with("object 5 of 7, in style ISO: dimension, aligned, reads 233 (measures 233.238075794)   from 0,0 to 200,120"), "{listed:?}");
        // what follows is worked out from what is measured, not from what was written:
        // the plate half as big again measures 349.857113691, not one and a half times 233
        b.run(&["select all", "scale 0,0 1.5", "select none"]);
        assert_eq!(b.reads(), ["300", "180", "350", &format!("{DIA}45"), &format!("90{DEG}")]);
        b.run(&["dimstyle decimals ISO 9"]);
        assert_eq!(b.reads()[2], "349.857113691");
        // and back at as many decimals as before it reads what it read
        b.run(&["select all", "scale 0,0 2", "select none", "dimstyle decimals ISO 3"]);
        assert_eq!(b.reads()[2], "699.714");
        b.run(&["dimstyle decimals ISO 1"]);
        assert_eq!(b.reads()[2], "699.7");
        b.run(&["dimstyle decimals ISO 9"]);
        assert_eq!(b.reads()[2], "699.714227381");
        // an angle and a radius are rounded as a distance is
        b.run(&["line 0,0 300,100", "dimangular 150,0 150,50 100,15", "dimstyle decimals ISO 1"]);
        assert_eq!(b.reads()[5], format!("18.4{DEG}"));
        let listed = b.answer(&["list last"]);
        assert!(listed[0].contains(&format!("reads 18.4{DEG} (measures 18.434948823{DEG})")), "{listed:?}");
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn a_style_writes_in_millimetres_or_inches_as_a_decimal_or_a_fraction() {
        let mut b = Bench::plate();
        assert_eq!(
            b.answer(&["dimstyle units ISO inch"]),
            ["Style ISO: units inch decimal (it was mm decimal); its 3 dimensions are redrawn. \
              The drawing is in millimetres: a length is divided by 25.4 to be written. \
              Only what is written changes: what they measure is as it was."]
        );
        // the angle is in degrees whatever lengths are written in
        assert_eq!(b.reads()[2..], ["9.182601409\"".to_string(), format!("{DIA}1.181102362\""), format!("90{DEG}")]);
        b.run(&["dimstyle decimals ISO 3"]);
        assert_eq!(b.reads()[2..4], ["9.183\"".to_string(), format!("{DIA}1.181\"")]);
        assert_eq!(
            b.answer(&["dimstyle units ISO fractional"]),
            ["Style ISO: units inch fractional (it was inch decimal); its 3 dimensions are redrawn. Lengths are written to the nearest 1/8. \
              Only what is written changes: what they measure is as it was."]
        );
        assert_eq!(b.reads()[2..4], ["9 1/8\"".to_string(), format!("{DIA}1 1/8\"")]);
        assert_eq!(
            b.answer(&["dimstyle decimals ISO 6"]),
            ["Style ISO: decimals 6 (it was 3); its 3 dimensions are redrawn. Lengths are written to the nearest 1/64. \
              Only what is written changes: what they measure is as it was."]
        );
        assert_eq!(b.reads()[2..4], ["9 3/16\"".to_string(), format!("{DIA}1 3/16\"")]);
        // both words on one line, either way round, are one change and said once
        assert_eq!(
            b.answer(&["dimstyle units ISO mm decimal"]),
            ["Style ISO: units mm decimal (it was inch fractional); its 3 dimensions are redrawn. Only what is written changes: what they measure is as it was."]
        );
        assert_eq!((b.c.prompt(), b.style("ISO").units().as_str()), ("Command:", "mm decimal"));
        assert_eq!(
            b.answer(&["dimstyle units ISO fractional inch"]),
            ["Style ISO: units inch fractional (it was mm decimal); its 3 dimensions are redrawn. Lengths are written to the nearest 1/64. \
              The drawing is in millimetres: a length is divided by 25.4 to be written. Only what is written changes: what they measure is as it was."]
        );
        assert_eq!((b.c.prompt(), b.style("ISO").units().as_str()), ("Command:", "inch fractional"));
        // two words that leave it as it was, and two of a sort, of which the second stands
        assert_eq!(b.answer(&["dimstyle units ISO inch fractional"]), ["Style ISO has units inch fractional already."]);
        assert_eq!(b.answer(&["dimstyle units ISO mm inch"]), ["Style ISO has units inch fractional already."]);
        assert_eq!(b.style("ISO").units(), "inch fractional");
        assert_eq!(b.reads()[3], format!("{DIA}1 3/16\""));
        // the second word refused takes the first back with it
        let said = b.answer(&["dimstyle units ISO mm decimal extra"]);
        assert!(said[0].ends_with("The line is refused as a whole: nothing was changed."), "{said:?}");
        assert_eq!((b.c.prompt(), b.style("ISO").units().as_str()), ("Command:", "inch fractional"));
        // a fraction of millimetres
        b.run(&["dimstyle units ISO mm", "dimstyle decimals ISO 2"]);
        assert_eq!(b.reads()[2..4], ["233 1/4".to_string(), format!("{DIA}30")]);
        // what the style has already
        assert_eq!(b.answer(&["dimstyle units ISO mm"]), ["Style ISO has units mm fractional already."]);
        // asked for, either one word or two answers it
        b.run(&["dimstyle units ISO"]);
        assert_eq!(b.c.prompt(), "dimstyle units - mm or inch, decimal or fractional, or one of each as in inch fractional:");
        b.run(&["inch decimal"]);
        assert_eq!((b.c.prompt(), b.style("ISO").units().as_str()), ("Command:", "inch decimal"));
        assert_eq!(b.errors().len(), 1, "{:?}", b.errors());
        // the measurements were never touched
        b.run(&["dimstyle units ISO mm", "dimstyle decimals ISO 9"]);
        assert_eq!(b.reads(), ["200", "120", "233.238075794", &format!("{DIA}30"), &format!("90{DEG}")]);
        // what is not a unit
        assert_eq!(
            b.answer(&["dimstyle units ISO feet"]),
            ["\"feet\" is not what a style writes lengths in. Type mm or inch, decimal or fractional, or one of each as in inch fractional."]
        );
        assert_eq!(b.c.prompt(), "dimstyle units - mm or inch, decimal or fractional, or one of each as in inch fractional:");
        assert_eq!(b.style("ISO").units(), "mm decimal");
    }

    #[test]
    fn a_value_a_setting_cannot_have_is_refused_and_nothing_changes() {
        let mut b = Bench::plate();
        b.run(&["dimstyle decimals ISO 2"]);
        b.c.log.clear();
        let before = b.d.filing();
        let entities = b.d.entities.clone();
        let asked = [
            ("dimstyle arrow ISO -3", "\"-3\" cannot be the arrow size of a style: it has to be more than 0. Style ISO is as it was."),
            ("dimstyle arrow ISO 0", "\"0\" cannot be the arrow size of a style: it has to be more than 0. Style ISO is as it was."),
            ("dimstyle arrow ISO 1000.5", "\"1000.5\" cannot be the arrow size of a style: the most it can be is 1000, in drawing units. Style ISO is as it was."),
            ("dimstyle text ISO 0", "\"0\" cannot be the text height of a style: it has to be more than 0. Style ISO is as it was."),
            ("dimstyle text ISO -2.5", "\"-2.5\" cannot be the text height of a style: it has to be more than 0. Style ISO is as it was."),
            ("dimstyle text ISO 1e9", "\"1e9\" cannot be the text height of a style: the most it can be is 1000, in drawing units. Style ISO is as it was."),
            ("dimstyle gap ISO -1", "\"-1\" cannot be the gap of a style: it cannot be less than 0. Style ISO is as it was."),
            ("dimstyle gap ISO 2000", "\"2000\" cannot be the gap of a style: the most it can be is 1000, in drawing units. Style ISO is as it was."),
            (
                "dimstyle decimals ISO 12",
                "12 decimals are more than a dimension can show: a measurement is kept to about 15 digits in all, so past 9 decimals there is nothing true \
                 left to write. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was.",
            ),
            (
                "dimstyle decimals ISO 10",
                "10 decimals are more than a dimension can show: a measurement is kept to about 15 digits in all, so past 9 decimals there is nothing true \
                 left to write. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was.",
            ),
            ("dimstyle decimals ISO -1", "A number cannot have -1 decimals. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was."),
            ("dimstyle decimals ISO 2.5", "\"2.5\" is not a whole number. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was."),
            ("dimstyle decimals ISO two", "\"two\" is not a number of decimals. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was."),
            ("dimstyle arrow ISO big", "\"big\" is not a number, so it cannot be the arrow size of a style."),
            ("dimstyle gap ISO nan", "\"nan\" is not a number, so it cannot be the gap of a style."),
            ("dimstyle text ISO inf", "\"inf\" is not a number, so it cannot be the text height of a style."),
        ];
        for (line, complaint) in asked {
            assert_eq!(b.answer(&[line]), [complaint], "{line}");
            assert!(b.d.filing() == before && b.d.entities == entities, "{line}");
            // the question stands, for a value that can be
            assert!(b.c.prompt().starts_with(&format!("dimstyle {} - ", line.split(' ').nth(1).unwrap())), "{line}: {}", b.c.prompt());
            b.c.cancel();
        }
        assert_eq!(b.errors().len(), asked.len());
        // the limits themselves can be had
        b.run(&["dimstyle arrow ISO 1000", "dimstyle text ISO 0.001", "dimstyle gap ISO 0", "dimstyle decimals ISO 9", "dimstyle decimals ISO 0"]);
        assert_eq!(b.style("ISO"), Style { id: 1, arrow: 1000.0, height: 0.001, gap: 0.0, decimals: 0, ..Style::STANDARD });
        assert_eq!(b.errors().len(), asked.len());
        // after a refusal the next value typed is taken, and a command typed there takes over
        b.run(&["dimstyle decimals ISO 12", "3"]);
        assert_eq!((b.style("ISO").decimals, b.c.prompt()), (3, "Command:"));
        b.run(&["dimstyle decimals ISO 12", "dimstyle arrow ISO 2"]);
        assert_eq!((b.style("ISO").decimals, b.style("ISO").arrow, b.c.prompt()), (3, 2.0, "Command:"));
        b.run(&["dimstyle arrow ISO -1", "line"]);
        assert_eq!(b.c.prompt(), "line - first point:");
    }

    #[test]
    fn what_is_not_an_option_or_a_style_is_refused() {
        let mut b = Bench::plate();
        assert_eq!(
            b.answer(&["dimstyle colour ISO"]),
            ["\"colour\" is not something dimstyle does. Type one of new, set, arrow, text, gap, decimals, units, rename, delete, put, panel, list."]
        );
        b.c.cancel();
        for line in ["dimstyle set NOPE", "dimstyle arrow NOPE 2", "dimstyle rename NOPE", "dimstyle delete NOPE", "dimstyle put NOPE"] {
            if line.contains("put") {
                b.run(&["select 80,70", ""]);
            }
            assert_eq!(b.answer(&[line])[0], "\"NOPE\" is not the name of a dimension style. The styles are: Standard, ISO.", "{line}");
            b.c.cancel();
        }
        assert_eq!(b.answer(&["dimstyle panel maybe"]), ["\"maybe\" is not on, off or auto."]);
        b.c.cancel();
        assert_eq!(b.styles(), ["Standard", "ISO*"]);
    }

    #[test]
    fn a_line_with_a_mistake_in_it_changes_nothing() {
        let mut b = Bench::plate();
        b.run(&["dimstyle decimals ISO 2", "select 100,-20", ""]);
        b.c.log.clear();
        let before = b.d.filing();
        let entities = b.d.entities.clone();
        for line in [
            "dimstyle new T extra",
            "dimstyle set Standard extra",
            "dimstyle arrow ISO 2 extra",
            "dimstyle text ISO 5 extra",
            "dimstyle gap ISO 0 extra",
            "dimstyle decimals ISO 4 extra",
            "dimstyle units ISO inch fractional extra",
            "dimstyle rename ISO ISO-2 extra",
            "dimstyle put ISO extra",
            "dimstyle panel off extra",
            "dimstyle set Standard dimstyle delete ISO Standard extra",
        ] {
            let undone = if line.contains("new T") { "no style T was made" } else { "nothing was changed" };
            assert_eq!(
                b.answer(&[line]),
                [format!(
                    "\"extra\" is one word too many: the command ends before it, and it is not the name of another. \
                     The line is refused as a whole: {undone}."
                )],
                "{line}"
            );
            assert!(b.d.filing() == before, "{line}");
            assert_eq!(b.d.entities, entities, "{line}: the dimensions are drawn as they were");
            assert_eq!((b.c.selection(), b.c.prompt(), b.c.style_panel), (&[2usize][..], "Command:", None), "{line}");
        }
        // a wrong value after a change earlier in the line takes that change back too
        let said = b.answer(&["dimstyle text ISO 5 dimstyle arrow ISO -3"]);
        assert_eq!(said, ["\"-3\" cannot be the arrow size of a style: it has to be more than 0. Style ISO is as it was. The line is refused as a whole: nothing was changed."]);
        assert!(b.d.filing() == before && b.d.entities == entities);
        assert_eq!(b.answer(&["dimstyle new A dimstyle new B dimstyle arrow B 0"]).len(), 1);
        assert!(b.c.log.last().unwrap().text.ends_with("The line is refused as a whole: none of the styles A, B was made."));
        assert!(b.d.filing() == before);
        // a line that is right from end to end is carried out, three commands and all
        b.run(&["dimstyle new A dimstyle text A 2 dimstyle set A"]);
        assert_eq!((b.styles(), b.style("A").height), (vec!["Standard".to_string(), "ISO".into(), "A*".into()], 2.0));
    }

    #[test]
    fn a_style_is_renamed_and_its_dimensions_stay_in_it() {
        let mut b = Bench::plate();
        assert_eq!(b.answer(&["dimstyle rename ISO ISO-25"]), ["Style ISO is now called ISO-25; its 3 dimensions stay in it."]);
        assert_eq!((b.styles(), [5, 6, 7].map(|n| b.style_of(n))), (vec!["Standard".to_string(), "ISO-25*".into()], ["ISO-25"; 3]));
        // and go on following it under its new name
        b.run(&["dimstyle text ISO-25 6"]);
        assert_eq!(b.sizes(5), (6.0, 3.0));
        assert_eq!(b.answer(&["dimstyle rename iso-25 ISO-25"]), ["Style ISO-25 is called ISO-25 already."]);
        assert_eq!(b.answer(&["dimstyle new SPARE", "dimstyle rename SPARE REST"]), ["Style SPARE is now called REST."]);
        b.run(&["dimstyle rename REST"]);
        assert_eq!(b.c.prompt(), "dimstyle rename - its new name:");
        assert_eq!(b.answer(&["iso-25"]), ["There is a style ISO-25 already."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["dimstyle rename REST a,b"]), ["The name of a style is made of letters, digits, - _ and . only; \"a,b\" has \",\" in it."]);
        assert_eq!(
            b.answer(&["dimstyle rename Standard Other"]),
            ["Style Standard is the one every drawing starts with, and keeps its name. Its settings can be changed."]
        );
        assert_eq!(b.styles(), ["Standard", "ISO-25*", "REST"]);
    }

    #[test]
    fn a_style_is_deleted_once_its_dimensions_have_another() {
        let mut b = Bench::plate();
        assert_eq!(b.answer(&["dimstyle delete Standard"]), ["Style Standard is the one every drawing starts with, and cannot be deleted."]);
        assert_eq!(
            b.answer(&["dimstyle delete ISO"]),
            ["ISO is the current style, the one new dimensions are drawn in, so it cannot be deleted. \
              Make another style the current one first: dimstyle set and its name."]
        );
        b.run(&["dimstyle new SPARE", "dimstyle set Standard"]);
        assert_eq!(b.answer(&["dimstyle delete SPARE"]), ["Style SPARE deleted; 2 styles left."]);
        // one that dimensions are drawn in is not deleted from under them
        assert_eq!(
            b.answer(&["dimstyle delete ISO"]),
            ["Style ISO has 3 dimensions drawn in it, and a style is not deleted from under its dimensions. \
              Say which style they are drawn in instead, as in dimstyle delete ISO Standard."]
        );
        assert_eq!(b.styles(), ["Standard*", "ISO"]);
        b.run(&["dimstyle text Standard 5"]);
        assert_eq!(b.answer(&["dimstyle delete ISO ISO"]), ["ISO is the style being deleted, so its dimensions cannot stay in it. Name another style."]);
        b.c.cancel();
        assert_eq!(
            b.answer(&["dimstyle delete ISO Standard"]),
            ["Style ISO deleted: its 3 dimensions are drawn in Standard now: arrow 3, text 5, gap 1, 9 decimals, mm decimal. 1 style left."]
        );
        assert_eq!((b.styles(), [3, 5, 6, 7].map(|n| b.style_of(n))), (vec!["Standard*".to_string()], ["Standard"; 4]));
        assert_eq!([5, 6, 7].map(|n| b.sizes(n)), [(5.0, 3.0); 3], "drawn as Standard is, at once");
        assert!(!b.d.styled() && !b.c.style_panel_shown(&b.d), "with one style left the panel goes");
        // the styles after the one deleted keep their dimensions, and the current one stays current
        b.run(&["dimstyle new A", "dimstyle new B", "dimstyle new C", "dimstyle set C", "dim 0,0 200,0 100,-40", "dimstyle set B", "dim 0,0 200,0 100,-60"]);
        assert_eq!(b.answer(&["dimstyle delete A"]), ["Style A deleted; 3 styles left."]);
        assert_eq!((b.styles(), b.style_of(8), b.style_of(9)), (vec!["Standard".to_string(), "B*".into(), "C".into()], "C", "B"));
        // asked for: Enter leaves it, a name is taken
        b.run(&["dimstyle delete C nowhere"]);
        assert_eq!(b.errors().last().unwrap(), &"\"nowhere\" is not the name of a style for the dimensions to be drawn in. The styles are: Standard, B, C.");
        assert_eq!(b.c.prompt(), "dimstyle delete - name of the style its dimensions are drawn in from now on (or click it in the panel; Enter leaves the style as it is):");
        assert_eq!(b.answer(&[""]), ["Style C is left as it is."]);
        assert_eq!(b.answer(&["dimstyle delete C B"]), ["Style C deleted: its 1 dimension is drawn in B now: arrow 3, text 5, gap 1, 9 decimals, mm decimal. 2 styles left."]);
        assert_eq!((b.style_of(8), b.d.entities[7].style()), ("B", Some(b.style("B"))));
    }

    #[test]
    fn put_draws_the_selected_dimensions_in_a_style() {
        let mut b = Bench::plate();
        b.run(&["dimstyle text ISO 5"]);
        assert_eq!(
            b.answer(&["dimstyle put ISO"]),
            ["Nothing is selected. Select the dimensions first, then type dimstyle put and the name of the style."]
        );
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["select 100,-20", ""]);
        assert_eq!(b.answer(&["dimstyle put ISO"]), ["1 dimension put in style ISO: arrow 3, text 5, gap 1, 9 decimals, mm decimal."]);
        assert_eq!((b.style_of(3), b.sizes(3), b.style_of(4), b.sizes(4)), ("ISO", (5.0, 3.0), "Standard", (3.5, 3.0)));
        assert_eq!(b.c.selection(), [2], "it stays selected");
        assert_eq!(b.answer(&["dimstyle put ISO"]), ["The 1 dimension selected is in style ISO already."]);
        // it follows the style it is in now
        b.run(&["dimstyle text ISO 6"]);
        assert_eq!(b.sizes(3), (6.0, 3.0));
        // with other objects in the selection, the dimensions among them
        b.run(&["select all", ""]);
        assert_eq!(
            b.answer(&["dimstyle put Standard"]),
            ["5 dimensions put in style Standard; 1 of them was in it already. The 2 other objects selected are not dimensions and are as they were."]
        );
        assert_eq!([3, 4, 5, 6, 7].map(|n| b.style_of(n)), ["Standard"; 5]);
        b.run(&["select none", "select 100,-20 220,60 0,60", ""]);
        b.run(&["dimstyle put"]);
        assert_eq!(b.c.prompt(), "dimstyle put - name of the style the selected dimensions are to be drawn in (or click it in the panel):");
        assert_eq!(b.answer(&["ISO"]), ["2 dimensions put in style ISO: arrow 3, text 6, gap 1, 9 decimals, mm decimal. The 1 other object selected is not a dimension and is as it was."]);
        assert_eq!([3, 4, 5].map(|n| b.style_of(n)), ["ISO", "ISO", "Standard"]);
        // nothing but dimensions has a style
        b.run(&["select none", "select 0,60", ""]);
        assert_eq!(b.answer(&["dimstyle put ISO"]), ["The object selected is not a dimension, and only a dimension or a leader has a style. Select the dimensions first."]);
        b.run(&["select 50,45", ""]);
        assert_eq!(b.answer(&["dimstyle put ISO"]), ["None of the 2 objects selected is a dimension, and only a dimension or a leader has a style. Select the dimensions first."]);
    }

    #[test]
    fn a_copy_of_a_dimension_is_in_the_style_of_the_original() {
        let mut b = Bench::plate();
        b.run(&["dimstyle set Standard", "select all", "copy 0,0 300,0", "select none"]);
        assert_eq!([10, 11, 12, 13, 14].map(|n| b.style_of(n)), ["Standard", "Standard", "ISO", "ISO", "ISO"]);
        b.run(&["dimstyle text ISO 6"]);
        assert_eq!(b.answer(&["dimstyle arrow ISO 2"]), ["Style ISO: arrow 2 (it was 3); its 6 dimensions are redrawn."]);
        assert_eq!([5, 12].map(|n| b.sizes(n)), [(6.0, 2.0); 2]);
        // turned, scaled, stretched and arrayed, it is still in its style
        b.run(&["select 380,70", "", "rotate 300,0 90", "select 235,90", "", "scale 300,0 2", "select 190,170", "", "array r 2 1 400"]);
        let last = b.d.entities.len();
        assert_eq!((b.style_of(12), b.style_of(last)), ("ISO", "ISO"));
        assert_eq!(b.sizes(last), (6.0, 2.0));
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn list_names_the_style_once_there_are_styles() {
        let mut b = Bench::new();
        b.run(&["line 0,0 100,0", "dim 0,0 100,0 50,-20"]);
        assert!(b.answer(&["list last"])[0].starts_with("object 2 of 2: dimension, level, reads 100   from"));
        b.run(&["", "dimstyle new INCH", "dimstyle units INCH inch", "dimstyle decimals INCH 2"]);
        assert!(b.answer(&["list last"])[0].starts_with("object 2 of 2, in style Standard: dimension, level, reads 100   from"));
        b.run(&["", "select last", "", "dimstyle put INCH", "layer new DIMS", "layer put DIMS", "select none", ""]);
        let listed = b.answer(&["list last"]);
        assert!(listed[0].starts_with("object 2 of 2, on layer DIMS, in style INCH: dimension, level, reads 3.94\" (measures 100)   from"), "{listed:?}");
        // a line has no style to name
        assert!(b.answer(&["list 50,0"])[0].starts_with("object 1 of 2, on layer 0: line"));
    }

    #[test]
    fn the_panel_is_shown_when_there_are_styles_or_when_told() {
        let mut b = Bench::new();
        assert!(!b.c.style_panel_shown(&b.d) && !b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["dimstyle panel on"]), ["Dimension style panel on, under the layer panel."]);
        assert!(b.c.style_panel_shown(&b.d) && b.c.panel_shown(&b.d), "the layer panel comes with it");
        assert_eq!(b.answer(&["dimstyle panel off"]), ["Dimension style panel off."]);
        b.run(&["dimstyle new A"]);
        assert!(b.d.styled() && !b.c.style_panel_shown(&b.d) && !b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["dimstyle panel auto"]), ["Dimension style panel auto: it is shown when the drawing has a style besides Standard."]);
        assert!(b.c.style_panel_shown(&b.d) && b.c.panel_shown(&b.d));
        // the layer panel turned off takes the whole column away
        b.run(&["layer panel off"]);
        assert!(!b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["dimstyle panel on"]), ["Dimension style panel on. It is under the layer panel, which is off: layer panel on shows both."]);
        b.run(&["layer panel auto", "dimstyle panel auto", "dimstyle delete A"]);
        assert!(!b.c.style_panel_shown(&b.d) && !b.c.panel_shown(&b.d));
        b.run(&["dimstyle panel"]);
        assert_eq!(b.c.prompt(), "dimstyle panel - on, off, or auto to show it when there is a style besides Standard:");
    }

    #[test]
    fn a_click_in_the_panel_is_the_line_it_stands_for() {
        let mut b = Bench::plate();
        // a row: that style is the current one
        b.c.style_click(0, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), [
            "Command: dimstyle set Standard",
            "Current dimension style: Standard. New dimensions are drawn in it: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal."
        ]);
        b.c.style_click(1, &mut b.d, &mut b.v);
        assert_eq!(b.styles(), ["Standard", "ISO*"]);
        // an arrowhead: the setting of the current style a step down or up
        b.c.log.clear();
        b.c.setting_click(Setting::Text, SettingClick::On, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), [
            "Command: dimstyle text ISO 4",
            "Style ISO: text 4 (it was 3.5); its 3 dimensions are redrawn."
        ]);
        b.c.setting_click(Setting::Arrow, SettingClick::Back, &mut b.d, &mut b.v);
        b.c.setting_click(Setting::Gap, SettingClick::Back, &mut b.d, &mut b.v);
        b.c.setting_click(Setting::Decimals, SettingClick::Back, &mut b.d, &mut b.v);
        b.c.setting_click(Setting::Units, SettingClick::Back, &mut b.d, &mut b.v);
        assert_eq!(b.style("ISO").text(), "arrow 2.5, text 4, gap 0.75, to 1/256, inch fractional");
        assert_eq!(b.sizes(5), (4.0, 2.5));
        b.c.setting_click(Setting::Units, SettingClick::On, &mut b.d, &mut b.v);
        assert_eq!(b.style("ISO").units(), "mm decimal");
        // a step past the end says so and changes nothing
        b.run(&["dimstyle decimals ISO 9"]);
        b.c.log.clear();
        b.c.setting_click(Setting::Decimals, SettingClick::On, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Style ISO: the decimals is 9, the most it can be."]);
        b.run(&["dimstyle gap ISO 0"]);
        b.c.log.clear();
        b.c.setting_click(Setting::Gap, SettingClick::Back, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "Style ISO: the gap is 0, the least it can be.");
        assert!(b.errors().is_empty());
        // the value: it is asked for, and the row is lit until it is given
        b.c.setting_click(Setting::Arrow, SettingClick::Value, &mut b.d, &mut b.v);
        assert_eq!(b.c.prompt(), "dimstyle arrow - length of the arrowheads in drawing units, more than 0, such as 2.5 or 3:");
        assert_eq!(b.c.style_setting_lit(&b.d), Some(Setting::Arrow));
        b.run(&["4"]);
        assert_eq!((b.style("ISO").arrow, b.c.style_setting_lit(&b.d), b.c.prompt()), (4.0, None, "Command:"));
        // a click ends a command that was running, as Escape does
        b.run(&["line 0,0"]);
        b.c.style_click(0, &mut b.d, &mut b.v);
        assert_eq!((b.styles(), b.c.prompt()), (vec!["Standard*".to_string(), "ISO".into()], "Command:"));
        assert!(b.c.log.iter().any(|l| l.text == "*Cancel*"));
    }

    #[test]
    fn the_buttons_ask_and_a_click_on_a_row_answers() {
        let mut b = Bench::plate();
        b.run(&["dimstyle set Standard"]);
        b.c.style_button(StyleButton::New, &mut b.d, &mut b.v);
        assert_eq!((b.c.style_button_lit(), b.c.prompt()), (Some(StyleButton::New), "dimstyle new - name of the new style, which starts as a copy of the current one:"));
        // a click on a row is no name for a new style: it is what it always is
        b.run(&["THIN"]);
        assert_eq!((b.styles().len(), b.c.style_button_lit()), (3, None));
        // rename: the button, the row, the new name
        b.c.style_button(StyleButton::Rename, &mut b.d, &mut b.v);
        assert_eq!(b.c.style_button_lit(), Some(StyleButton::Rename));
        b.c.style_click(2, &mut b.d, &mut b.v);
        assert_eq!((b.c.style_button_lit(), b.c.prompt()), (Some(StyleButton::Rename), "dimstyle rename - its new name:"));
        b.run(&["FINE"]);
        assert_eq!((b.styles(), b.c.style_button_lit()), (vec!["Standard*".to_string(), "ISO".into(), "FINE".into()], None));
        // a second click on a button takes its question back
        b.c.style_button(StyleButton::Delete, &mut b.d, &mut b.v);
        assert_eq!(b.c.style_button_lit(), Some(StyleButton::Delete));
        b.c.style_button(StyleButton::Delete, &mut b.d, &mut b.v);
        assert_eq!((b.c.style_button_lit(), b.c.prompt()), (None, "Command:"));
        // delete: a style with dimensions asks where they go, and the next row clicked says
        b.c.log.clear();
        b.c.style_button(StyleButton::Delete, &mut b.d, &mut b.v);
        b.c.style_click(1, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "Style ISO has 3 dimensions drawn in it, and they have to be drawn in another style before it is deleted.");
        assert_eq!(b.c.style_button_lit(), Some(StyleButton::Delete));
        b.c.style_click(2, &mut b.d, &mut b.v);
        assert_eq!((b.styles(), [5, 6, 7].map(|n| b.style_of(n))), (vec!["Standard*".to_string(), "FINE".into()], ["FINE"; 3]));
        // while a setting's name is asked for, a row clicked is the style
        b.run(&["dimstyle text"]);
        b.c.style_click(1, &mut b.d, &mut b.v);
        assert_eq!(b.c.prompt(), "dimstyle text - height of the text in drawing units, more than 0, such as 2.5 or 3.5:");
        b.run(&["2"]);
        assert_eq!(b.style("FINE").height, 2.0);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }
}
