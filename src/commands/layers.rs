//! The `layer` command, the clicks of the layer panel on its rows and its
//! buttons, and the refusal every command gives for an object on a locked
//! layer.
//!
//! `layer` takes one option and what that option needs, then ends: `layer
//! new HIDDEN yellow 0.25 hidden`, `layer set HIDDEN`, `layer off DIMS`. Typed alone
//! it lists the layers and asks for the option. The names of its options
//! are matched before anything else, as for every command, so `list` and
//! `delete` after `layer` are the layer's own.
//!
//! A line of `layer` that is refused anywhere along it changes nothing:
//! what its earlier words did is put back (`Commands::submit`), so `layer
//! new OLD red 2` leaves no layer OLD behind.

use super::{Active, Commands, objects};
use crate::coords::parse_point;
use crate::drawing::Drawing;
use crate::geom::{Point, fmt_point, fmt_sig};
use crate::layer::{self, Layer};
use crate::linetype::{self, LineType};
use crate::lineweight::{self, Fault, Lineweight};
use crate::select;
use crate::view::View;

/// What `layer` does to the layer that is named next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Op {
    New,
    Set,
    Color,
    Weight,
    Type,
    On,
    Off,
    Freeze,
    Thaw,
    Lock,
    Unlock,
    Rename,
    Delete,
    Put,
}

/// What `layer` is asking for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask {
    /// What to do.
    Option,
    /// The name of the layer to do it to.
    Name(Op),
    /// The colour of the layer at this place. `new`: the layer has just
    /// been made, and its lineweight is asked for next and its line type after
    /// that. `said`: that it was made has been reported already.
    Color { layer: usize, new: bool, said: bool },
    Weight { layer: usize, new: bool, said: bool },
    Type { layer: usize, new: bool, said: bool },
    /// The name the layer at this place is to have from now on.
    NewName { layer: usize },
    /// The layer the objects of the layer at this place go on, before it
    /// is deleted.
    Into { layer: usize },
    /// Whether the panel is shown.
    Panel,
}

/// What a click in the layer panel is on, in the row of one layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanelClick {
    /// The name or the sample line: draw on this layer.
    Current,
    /// The lamp: turn it off, or on again.
    On,
    /// The snowflake: freeze it, or thaw it.
    Frozen,
    /// The padlock: lock it, or unlock it.
    Locked,
}

/// The buttons at the foot of the layer panel. Each starts the option of
/// `layer` it is named for, which then asks which layer: a click on a row
/// of the panel says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LayerButton {
    Rename,
    Delete,
    /// Make the layer of an object the current one: the object is clicked.
    ByObject,
}

impl LayerButton {
    pub const ALL: [LayerButton; 3] = [LayerButton::Rename, LayerButton::Delete, LayerButton::ByObject];

    /// What the button says.
    pub fn label(self) -> &'static str {
        match self {
            LayerButton::Rename => "Rename",
            LayerButton::Delete => "Delete",
            LayerButton::ByObject => "Set by object",
        }
    }

    /// The line a click on it types.
    fn line(self) -> &'static str {
        match self {
            LayerButton::Rename => "layer rename",
            LayerButton::Delete => "layer delete",
            LayerButton::ByObject => "layer set",
        }
    }
}

const OPTIONS: &str = "new, set, color, lineweight, type, on, off, freeze, thaw, lock, unlock, rename, delete, put, panel, list";

/// `is` or `are`, to go with a number of objects.
fn are(n: usize) -> &'static str {
    if n == 1 { "is" } else { "are" }
}

/// `its 1 object`, `its 5 objects`.
fn its(n: usize) -> String {
    format!("its {}", objects(n))
}

impl Commands {
    /// A word given where the name of a layer is asked for that is the
    /// name of none. Typed by itself it may be another command, which
    /// then takes over. Typed after `layer` and its option on one line it
    /// is meant for the name, whatever else it could be: `layer delete
    /// HATCH` is about a layer, also when there is none of that name and
    /// there is a command `hatch`.
    fn name_or_command(&mut self, word: &str, complaint: &str, drawing: &mut Drawing) -> bool {
        if self.line_start {
            self.other_command_or(word, complaint, drawing)
        } else {
            self.refuse(format!("\"{word}\" {complaint}"))
        }
    }

    pub(super) fn layer_prompt(&self, ask: Ask) -> &'static str {
        match ask {
            Ask::Option => {
                "layer - new, set, color, lineweight, type, on, off, freeze, thaw, lock, unlock, rename, delete, put, panel, list (Enter ends):"
            }
            Ask::Name(Op::New) => "layer new - name of the new layer:",
            Ask::Name(Op::Set) => "layer set - name of the layer new shapes are to land on (or click it in the panel, or an object on it):",
            Ask::Name(Op::Color) => "layer color - name of the layer:",
            Ask::Name(Op::Weight) => "layer lineweight - name of the layer:",
            Ask::Name(Op::Type) => "layer type - name of the layer:",
            Ask::Name(Op::On) => "layer on - name of the layer to show (or * for all):",
            Ask::Name(Op::Off) => "layer off - name of the layer to hide (or * for all but the current one):",
            Ask::Name(Op::Freeze) => "layer freeze - name of the layer to take out of the drawing for now (or * for all but the current one):",
            Ask::Name(Op::Thaw) => "layer thaw - name of the layer to bring back (or * for all):",
            Ask::Name(Op::Lock) => "layer lock - name of the layer to keep from being changed (or * for all):",
            Ask::Name(Op::Unlock) => "layer unlock - name of the layer (or * for all):",
            Ask::Name(Op::Rename) => "layer rename - name of the layer (or click it in the panel):",
            Ask::Name(Op::Delete) => "layer delete - name of the layer (or click it in the panel):",
            Ask::Name(Op::Put) => "layer put - name of the layer the selected objects go on:",
            Ask::Color { new: false, .. } => "layer color - white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb:",
            Ask::Color { new: true, .. } => {
                "layer new - color: white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb (Enter for white):"
            }
            Ask::Weight { new: false, .. } => "layer lineweight - in millimetres, from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:",
            Ask::Weight { new: true, .. } => "layer new - lineweight in millimetres, such as 0.25, 0.35, 0.5 or 0.7 (Enter for 0.25):",
            Ask::Type { new: false, .. } => "layer type - continuous, hidden (dashes) or center (long and short dashes in turn):",
            Ask::Type { new: true, .. } => "layer new - line type: continuous, hidden or center (Enter for continuous):",
            Ask::NewName { .. } => "layer rename - its new name:",
            Ask::Into { .. } => "layer delete - name of the layer its objects go on (or click it in the panel; Enter leaves the layer as it is):",
            Ask::Panel => "layer panel - on, off, or auto to show it when there is a layer besides 0:",
        }
    }

    /// Whether the layer panel is on the screen: as `layer panel` has set
    /// it, or else whenever the drawing has a layer besides `0`, or the
    /// dimension style panel, which is under it, is to be shown.
    pub fn panel_shown(&self, drawing: &Drawing) -> bool {
        self.layer_panel.unwrap_or(drawing.layered() || self.style_panel_shown(drawing))
    }

    /// `layer` typed: alone it lists the layers before it asks.
    pub(super) fn layer_start(&mut self, drawing: &Drawing) -> Active {
        if !self.more_words {
            self.layer_list(drawing);
        }
        Active::Layer(Ask::Option)
    }

    /// One line for each layer, in the order they were made.
    fn layer_list(&mut self, drawing: &Drawing) {
        let count = drawing.layers.len();
        let current = &drawing.layers[drawing.current].name;
        self.info(match count {
            1 => format!("1 layer; new shapes land on {current}."),
            _ => format!("{count} layers; new shapes land on {current}."),
        });
        for (place, layer) in drawing.layers.iter().enumerate() {
            self.info(format!(
                "  {}: {}, {}, {}, {}, {}{}",
                layer.name,
                layer::color_name(layer.color),
                layer.weight.text(),
                layer.line_type.name(),
                layer.state(),
                objects(drawing.count_on(place)),
                if place == drawing.current { ", current" } else { "" }
            ));
        }
    }

    /// Says that the layer at `place` has been made, and how it is drawn.
    fn layer_made(&mut self, place: usize, drawing: &Drawing) {
        let layer = &drawing.layers[place];
        self.info(format!(
            "Layer {} made: {}, {}, {}.",
            layer.name,
            layer::color_name(layer.color),
            layer.weight.text(),
            layer.line_type.name()
        ));
    }

    /// Enter while `layer` asks: a new layer keeps the colour, the lineweight
    /// or the line type it has; anything else ends the command.
    pub(super) fn layer_enter(&mut self, ask: Ask, drawing: &Drawing) {
        self.active = match ask {
            Ask::Color { layer, new: true, said } => Active::Layer(Ask::Weight { layer, new: true, said }),
            Ask::Weight { layer, new: true, said } => Active::Layer(Ask::Type { layer, new: true, said }),
            Ask::Into { layer } => {
                if let Some(layer) = drawing.layers.get(layer) {
                    self.info(format!("Layer {} is left as it is.", layer.name));
                }
                Active::Idle
            }
            _ => Active::Idle,
        };
    }

    /// The button of the layer panel that stands for what `layer` is
    /// asking now, if one does.
    pub fn layer_button_lit(&self) -> Option<LayerButton> {
        match self.active {
            Active::Layer(Ask::Name(Op::Rename) | Ask::NewName { .. }) => Some(LayerButton::Rename),
            Active::Layer(Ask::Name(Op::Delete) | Ask::Into { .. }) => Some(LayerButton::Delete),
            Active::Layer(Ask::Name(Op::Set)) => Some(LayerButton::ByObject),
            _ => None,
        }
    }

    /// Whether `layer set` is asking, so that a click on an object of the
    /// drawing answers with its layer.
    pub(super) fn layer_by_object(&self) -> bool {
        matches!(self.active, Active::Layer(Ask::Name(Op::Set)))
    }

    /// Ends whatever command is running, as Escape does, for a click in a
    /// panel to start its own.
    fn clear_for_click(&mut self) {
        self.once = None;
        self.resume = None;
        if !matches!(self.active, Active::Idle) {
            self.info("*Cancel*");
            self.active = Active::Idle;
        }
    }

    /// A click on a button at the foot of the layer panel: the same as its
    /// line typed at the empty prompt, which leaves `layer` asking which
    /// layer. A second click on the button takes the question back.
    pub fn layer_button(&mut self, button: LayerButton, drawing: &mut Drawing, view: &mut View) {
        let lit = self.layer_button_lit() == Some(button);
        self.clear_for_click();
        if !lit {
            self.submit(button.line(), drawing, view);
        }
    }

    /// An object given where `layer set` asks for a layer, by a click or
    /// by a typed point `off` it by so much: its layer becomes the current
    /// one.
    pub(super) fn layer_of_object(&mut self, index: usize, off: Option<(Point, f64)>, drawing: &mut Drawing) -> bool {
        let place = drawing.layer_of(index);
        let mut what = format!("Object {} ({})", index + 1, select::kind(&drawing.entities[index]));
        if let Some((p, apart)) = off.filter(|(_, apart)| *apart > 0.0) {
            what += &format!(", {} from {},", fmt_sig(apart, 6), fmt_point(p));
        }
        self.info(format!("{what} is on layer {}.", drawing.layers[place].name));
        self.layer_named(Op::Set, place, true, drawing)
    }

    /// The object at place `index` is on a locked layer: says so, and that
    /// nothing was done. False if it is not, and nothing is said.
    pub(super) fn barred(&mut self, index: usize, drawing: &Drawing) -> bool {
        let Some(entity) = drawing.entities.get(index) else { return false };
        let layer = drawing.layer(index);
        if !layer.locked {
            return false;
        }
        self.error(format!(
            "Object {} ({}) is on layer {}, which is locked: it can be seen and snapped to, but not selected or changed. \
             To change it, type layer unlock {} first.",
            index + 1,
            select::kind(entity),
            layer.name,
            layer.name
        ));
        true
    }

    /// A click in the layer panel: the same as the line it stands for,
    /// typed at the empty prompt. A command that was running is ended, as
    /// Escape ends it.
    ///
    /// While `layer` is asking for the name of a layer, a click anywhere
    /// in a row is the answer: that layer.
    pub fn layer_click(&mut self, click: PanelClick, place: usize, drawing: &mut Drawing, view: &mut View) {
        let Some(layer) = drawing.layers.get(place) else { return };
        match self.active {
            Active::Layer(Ask::Name(op)) if op != Op::New => {
                self.echo(&layer.name.clone());
                self.tidy(drawing);
                self.layer_named(op, place, true, drawing);
                return;
            }
            Active::Layer(Ask::Into { layer: from }) => {
                self.echo(&layer.name.clone());
                self.tidy(drawing);
                self.layer_delete_into(from, place, drawing);
                return;
            }
            _ => {}
        }
        let option = match click {
            PanelClick::Current => "set",
            PanelClick::On => if layer.on { "off" } else { "on" },
            PanelClick::Frozen => if layer.frozen { "thaw" } else { "freeze" },
            PanelClick::Locked => if layer.locked { "unlock" } else { "lock" },
        };
        let line = format!("layer {option} {}", layer.name);
        self.clear_for_click();
        self.submit(&line, drawing, view);
    }

    /// One word for `layer`; false means it could not be used.
    pub(super) fn layer_word(&mut self, ask: Ask, word: &str, drawing: &mut Drawing) -> bool {
        let lower = word.to_ascii_lowercase();
        match ask {
            Ask::Option => {
                let next = match lower.as_str() {
                    "new" | "n" => Ask::Name(Op::New),
                    "set" | "s" | "current" => Ask::Name(Op::Set),
                    "color" | "colour" | "c" => Ask::Name(Op::Color),
                    "lineweight" | "lweight" | "lw" | "weight" | "width" | "w" => Ask::Name(Op::Weight),
                    "type" | "linetype" | "lt" | "t" => Ask::Name(Op::Type),
                    "on" => Ask::Name(Op::On),
                    "off" => Ask::Name(Op::Off),
                    "freeze" | "fr" => Ask::Name(Op::Freeze),
                    "thaw" | "th" => Ask::Name(Op::Thaw),
                    "lock" | "lo" => Ask::Name(Op::Lock),
                    "unlock" | "un" => Ask::Name(Op::Unlock),
                    "rename" | "ren" => Ask::Name(Op::Rename),
                    "delete" | "del" => Ask::Name(Op::Delete),
                    "put" => {
                        self.tidy(drawing);
                        if self.selection.is_empty() {
                            self.active = Active::Idle;
                            return self.refuse("Nothing is selected. Select the objects first, then type layer put and the name of the layer.");
                        }
                        Ask::Name(Op::Put)
                    }
                    "panel" => Ask::Panel,
                    "list" | "ls" | "?" => {
                        self.layer_list(drawing);
                        self.active = Active::Idle;
                        return true;
                    }
                    _ => return self.other_command_or(word, &format!("is not something layer does. Type one of {OPTIONS}."), drawing),
                };
                self.active = Active::Layer(next);
                true
            }
            Ask::Name(Op::New) => self.layer_new(word, drawing),
            Ask::Name(op) if word == "*" => self.layer_all(op, drawing),
            // A point can be no layer's name: it is a point on an object,
            // and the layer is that object's.
            Ask::Name(Op::Set) if parse_point(word).is_some() => {
                let p = parse_point(word).map_or(Point::ORIGIN, |entry| entry.resolve(self.last_point));
                match select::nearest(drawing, p) {
                    Some((index, apart)) => self.layer_of_object(index, Some((p, apart)), drawing),
                    None => self.refuse("Nothing that is drawn can be seen, so there is no object there to take the layer of."),
                }
            }
            Ask::Name(op) => match drawing.find_layer(word) {
                Some(place) => self.layer_named(op, place, false, drawing),
                None => {
                    let names: Vec<&str> = drawing.layers.iter().map(|layer| layer.name.as_str()).collect();
                    let complaint = format!("is not the name of a layer. The layers are: {}.", names.join(", "));
                    self.name_or_command(word, &complaint, drawing)
                }
            },
            Ask::Color { layer: place, new, said } => {
                let Some(rgb) = layer::parse_color(word) else {
                    let complaint = format!("is not a color. Type one of {}, or a number such as #ff8000.", layer::color_names());
                    return self.other_command_or(word, &complaint, drawing);
                };
                if layer::too_dark(rgb) {
                    return self.refuse(format!(
                        "{} would not show against the dark background of the drawing: one of its red, green and blue has to be 55 or more.",
                        layer::color_name(rgb)
                    ));
                }
                let was = std::mem::replace(&mut drawing.layers[place].color, rgb);
                let name = drawing.layers[place].name.clone();
                if !new {
                    self.active = Active::Idle;
                    self.info(if was == rgb {
                        format!("Layer {name} is {} already.", layer::color_name(rgb))
                    } else {
                        format!("Layer {name}: color {} (it was {}).", layer::color_name(rgb), layer::color_name(was))
                    });
                    return true;
                }
                let said = if said {
                    self.info(format!("Layer {name}: color {}.", layer::color_name(rgb)));
                    true
                } else if !self.more_words {
                    self.layer_made(place, drawing);
                    true
                } else {
                    false
                };
                self.active = Active::Layer(Ask::Weight { layer: place, new, said });
                true
            }
            Ask::Weight { layer: place, new, said } => {
                let weight = match Lineweight::named(word) {
                    Ok(weight) => weight,
                    Err(fault) => {
                        return match fault {
                            Fault::NotANumber => self.other_command_or(
                                word,
                                &format!("is not a lineweight. The lineweights are, in millimetres: {}.", lineweight::listed()),
                                drawing,
                            ),
                            fault => self.refuse(lineweight::complaint(word, fault)),
                        };
                    }
                };
                let was = std::mem::replace(&mut drawing.layers[place].weight, weight);
                let name = drawing.layers[place].name.clone();
                if !new {
                    self.active = Active::Idle;
                    self.info(if was == weight {
                        format!("Layer {name} is {} already.", weight.text())
                    } else {
                        format!("Layer {name}: lineweight {} (it was {}).", weight.text(), was.text())
                    });
                    return true;
                }
                // A line that gives the name, the colour and the lineweight and
                // stops there is a whole command, as it was before there were
                // line types. The line type is asked for when the lineweight
                // was, or read from the same line.
                if said {
                    self.info(format!("Layer {name}: lineweight {}.", weight.text()));
                } else if !self.more_words {
                    self.active = Active::Idle;
                    self.layer_made(place, drawing);
                    return true;
                }
                self.active = Active::Layer(Ask::Type { layer: place, new, said });
                true
            }
            Ask::Type { layer: place, new, said } => {
                let Some(kind) = LineType::named(word) else {
                    let complaint = format!("is not a line type. Type one of {}.", linetype::names());
                    return self.other_command_or(word, &complaint, drawing);
                };
                let was = std::mem::replace(&mut drawing.layers[place].line_type, kind);
                let name = drawing.layers[place].name.clone();
                self.active = Active::Idle;
                match (new, said) {
                    (true, false) => self.layer_made(place, drawing),
                    (true, true) => self.info(format!("Layer {name}: line type {}.", kind.name())),
                    (false, _) if was == kind => self.info(format!("Layer {name} is {} already.", kind.name())),
                    (false, _) => self.info(format!("Layer {name}: line type {} (it was {}).", kind.name(), was.name())),
                }
                true
            }
            Ask::NewName { layer: place } => {
                if let Some(fault) = layer::name_fault(word) {
                    return self.refuse(fault);
                }
                if let Some(other) = drawing.find_layer(word).filter(|&other| other != place) {
                    return self.refuse(format!("There is a layer {} already.", drawing.layers[other].name));
                }
                let was = std::mem::replace(&mut drawing.layers[place].name, word.to_string());
                self.active = Active::Idle;
                let held = drawing.count_on(place);
                self.info(if was == word {
                    format!("Layer {was} is called {word} already.")
                } else {
                    match held {
                        0 => format!("Layer {was} is now called {word}."),
                        _ => format!("Layer {was} is now called {word}; {} {} on it.", its(held), if held == 1 { "stays" } else { "stay" }),
                    }
                });
                true
            }
            Ask::Into { layer: from } => match drawing.find_layer(word) {
                Some(to) => self.layer_delete_into(from, to, drawing),
                None => {
                    let names: Vec<&str> = drawing.layers.iter().map(|layer| layer.name.as_str()).collect();
                    let complaint = format!("is not the name of a layer for the objects to go on. The layers are: {}.", names.join(", "));
                    self.name_or_command(word, &complaint, drawing)
                }
            },
            Ask::Panel => {
                let (setting, text) = match lower.as_str() {
                    "on" => (Some(true), "Layer panel on."),
                    "off" => (Some(false), "Layer panel off. The status bar still names the current layer."),
                    "auto" => (None, "Layer panel auto: it is shown when the drawing has a layer besides 0."),
                    _ => return self.other_command_or(word, "is not on, off or auto.", drawing),
                };
                self.layer_panel = setting;
                self.active = Active::Idle;
                self.info(text);
                true
            }
        }
    }

    /// `layer new` and a name: the layer is made at once, white and 0.25
    /// mm, and its colour and lineweight are asked for after. With more of
    /// the line to come nothing is said yet: if a later word of the line
    /// is refused, the layer is taken out again with the rest.
    fn layer_new(&mut self, name: &str, drawing: &mut Drawing) -> bool {
        if let Some(fault) = layer::name_fault(name) {
            return self.refuse(fault);
        }
        if let Some(place) = drawing.find_layer(name) {
            self.active = Active::Idle;
            return self.refuse(format!("There is a layer {} already.", drawing.layers[place].name));
        }
        drawing.layers.push(Layer::new(name));
        let place = drawing.layers.len() - 1;
        let said = !self.more_words;
        if said {
            self.layer_made(place, drawing);
        }
        self.active = Active::Layer(Ask::Color { layer: place, new: true, said });
        true
    }

    /// Takes out of the selection what a layer that has just been locked or
    /// frozen holds of it, and says how many, to go after a report.
    fn layer_dropped(&mut self, drawing: &Drawing) -> String {
        let before = self.selection.len();
        self.tidy(drawing);
        match before - self.selection.len() {
            0 => String::new(),
            n => format!(" {} of the selection {} on it and {} no longer selected.", objects(n), are(n), are(n)),
        }
    }

    /// Deletes the layer at `from` once what is on it has gone onto the
    /// layer at `to`.
    fn layer_delete_into(&mut self, from: usize, to: usize, drawing: &mut Drawing) -> bool {
        let (Some(layer), Some(dest)) = (drawing.layers.get(from).cloned(), drawing.layers.get(to).cloned()) else {
            self.active = Active::Idle;
            return false;
        };
        let (name, onto) = (&layer.name, &dest.name);
        let held = drawing.count_on(from);
        if to == from {
            return self.refuse(format!("{name} is the layer being deleted, so its objects cannot stay on it. Name another layer."));
        }
        if held > 0 && dest.locked {
            return self.refuse(format!("Layer {onto} is locked, so nothing can be put on it. Unlock it first: layer unlock {onto}."));
        }
        let moved: Vec<usize> = (0..drawing.entities.len()).filter(|&i| drawing.layer_of(i) == from).collect();
        // What they have of their own they keep; the rest is the new layer's.
        let own = moved.iter().filter(|&&i| drawing.own(i).any()).count();
        for &i in &moved {
            drawing.put_on(i, to);
        }
        if !drawing.remove_layer(from) {
            // Layer 0 and the current layer are refused before this is asked.
            self.active = Active::Idle;
            return self.refuse(format!("Layer {name} cannot be deleted."));
        }
        self.active = Active::Idle;
        let left = drawing.layers.len();
        let left = format!("{left} {} left.", if left == 1 { "layer" } else { "layers" });
        if held == 0 {
            self.info(format!("Layer {name} deleted; it had no objects to go on {onto}. {left}"));
            return true;
        }
        let (they, were) = if held == 1 { ("it", "was") } else { ("they", "were") };
        let mut text = format!(
            "Layer {name} deleted: {} {} on {onto} now, and drawn as {onto} is: {}, {}, {}.",
            its(held),
            are(held),
            layer::color_name(dest.color),
            dest.weight.text(),
            dest.line_type.name()
        );
        match own {
            0 => {}
            n if n == held => text += &format!(" What {they} had of {} own {they} keep{}.", if held == 1 { "its" } else { "their" }, if held == 1 { "s" } else { "" }),
            n => text += &format!(" {n} of them keep{} what {} of {} own.", if n == 1 { "s" } else { "" }, if n == 1 { "it has" } else { "they have" }, if n == 1 { "its" } else { "their" }),
        }
        if dest.frozen {
            let dropped = self.layer_dropped(drawing);
            text += &format!(" {onto} is frozen, so {they} {} out of the drawing until layer thaw {onto}.{dropped}", are(held));
        } else if !dest.on {
            text += &format!(" {onto} is off, so {they} {} hidden until layer on {onto}.", are(held));
        } else if !layer.seen() {
            text += &format!(" {name} was {}, so {they} {were} not shown; now {they} {}.", if layer.frozen { "frozen" } else { "off" }, are(held));
        }
        self.info(format!("{text} {left}"));
        true
    }

    /// An option of `layer` for the layer at `place`. `clicked`: the layer
    /// was not named in a typed line but clicked, in the panel or by an
    /// object on it, so what is still wanted can be asked for.
    fn layer_named(&mut self, op: Op, place: usize, clicked: bool, drawing: &mut Drawing) -> bool {
        let layer = drawing.layers[place].clone();
        let name = &layer.name;
        let held = drawing.count_on(place);
        let current = place == drawing.current;
        self.active = Active::Idle;
        let fix = "Make another layer the current one first: layer set and its name.";
        match op {
            Op::New => false,
            Op::Set => {
                if current {
                    self.info(format!("{name} is the current layer already."));
                    return true;
                }
                if layer.frozen {
                    return self.refuse(format!(
                        "Layer {name} is frozen, so nothing drawn on it would be seen. Thaw it first: layer thaw {name}."
                    ));
                }
                if !layer.on {
                    return self.refuse(format!("Layer {name} is off, so nothing drawn on it would be seen. Turn it on first: layer on {name}."));
                }
                drawing.current = place;
                self.info(format!(
                    "Current layer: {name}. New shapes land on it{}",
                    if layer.locked { ", and as it is locked they cannot be selected or changed once drawn." } else { "." }
                ));
                true
            }
            Op::Color => {
                self.active = Active::Layer(Ask::Color { layer: place, new: false, said: true });
                true
            }
            Op::Type => {
                self.active = Active::Layer(Ask::Type { layer: place, new: false, said: true });
                true
            }
            Op::Weight => {
                self.active = Active::Layer(Ask::Weight { layer: place, new: false, said: true });
                true
            }
            Op::On => {
                if layer.on {
                    self.info(format!("Layer {name} is on already."));
                    return true;
                }
                drawing.layers[place].on = true;
                self.info(if layer.frozen {
                    format!("Layer {name} is on, but it is frozen, so {} {} hidden until layer thaw {name}.", its(held), if held == 1 { "stays" } else { "stay" })
                } else {
                    format!("Layer {name} is on: {} {} shown.", its(held), are(held))
                });
                true
            }
            Op::Off => {
                if !layer.on {
                    self.info(format!("Layer {name} is off already."));
                    return true;
                }
                if current {
                    return self.refuse(format!(
                        "{name} is the current layer, the one new shapes land on, so it cannot be turned off. {fix}"
                    ));
                }
                drawing.layers[place].on = false;
                self.info(format!("Layer {name} is off: {} {} hidden.", its(held), are(held)));
                true
            }
            Op::Freeze => {
                if layer.frozen {
                    self.info(format!("Layer {name} is frozen already."));
                    return true;
                }
                if current {
                    return self.refuse(format!("{name} is the current layer, the one new shapes land on, so it cannot be frozen. {fix}"));
                }
                drawing.layers[place].frozen = true;
                let dropped = self.layer_dropped(drawing);
                self.info(format!("Layer {name} is frozen: {} {} out of the drawing until it is thawed.{dropped}", its(held), are(held)));
                true
            }
            Op::Thaw => {
                if !layer.frozen {
                    self.info(format!("Layer {name} is not frozen."));
                    return true;
                }
                drawing.layers[place].frozen = false;
                self.info(if layer.on {
                    format!("Layer {name} is thawed: {} {} back.", its(held), are(held))
                } else {
                    format!("Layer {name} is thawed, but it is off, so {} {} hidden until layer on {name}.", its(held), if held == 1 { "stays" } else { "stay" })
                });
                true
            }
            Op::Lock => {
                if layer.locked {
                    self.info(format!("Layer {name} is locked already."));
                    return true;
                }
                drawing.layers[place].locked = true;
                let dropped = self.layer_dropped(drawing);
                let mut text = format!("Layer {name} is locked: {} can be seen and snapped to, but not selected or changed.{dropped}", its(held));
                if current {
                    text += " It is the current layer: new shapes still land on it, and are locked once drawn.";
                }
                self.info(text);
                true
            }
            Op::Unlock => {
                if !layer.locked {
                    self.info(format!("Layer {name} is not locked."));
                    return true;
                }
                drawing.layers[place].locked = false;
                self.info(format!("Layer {name} is unlocked: {} can be selected and changed again.", its(held)));
                true
            }
            Op::Rename => {
                if place == 0 {
                    return self.refuse(format!("Layer {name} is the one every drawing starts with, and keeps its name."));
                }
                self.active = Active::Layer(Ask::NewName { layer: place });
                true
            }
            Op::Delete => {
                if place == 0 {
                    return self.refuse(format!("Layer {name} is the one every drawing starts with, and cannot be deleted."));
                }
                if current {
                    return self.refuse(format!("{name} is the current layer, the one new shapes land on, so it cannot be deleted. {fix}"));
                }
                // What a block is made of is not in the drawing to be put
                // on another layer.
                let in_blocks = drawing.blocks_on(place);
                if !in_blocks.is_empty() {
                    return self.refuse(format!(
                        "Layer {name} has {} on it, and a block cannot be changed or deleted yet, so the layer cannot be deleted.",
                        Commands::of_blocks(&in_blocks, drawing)
                    ));
                }
                if held > 0 && layer.locked {
                    return self.refuse(format!(
                        "Layer {name} is locked, so {} cannot be put on another layer, and it cannot be deleted while it has {}. \
                         Unlock it first: layer unlock {name}.",
                        its(held),
                        if held == 1 { "it" } else { "them" }
                    ));
                }
                // The word after the name is the layer the objects go on.
                // After a layer with nothing on it, which needs none,
                // another command may start there instead.
                let named = self.next_word.as_deref().is_some_and(|next| held > 0 || drawing.find_layer(next).is_some() || super::lookup(next).is_none());
                if named || (held > 0 && clicked) {
                    if !named {
                        self.info(format!("Layer {name} has {} on it, and {} to go on another layer before it is deleted.", objects(held), if held == 1 { "it has" } else { "they have" }));
                    }
                    self.active = Active::Layer(Ask::Into { layer: place });
                    return true;
                }
                if held > 0 {
                    return self.refuse(format!(
                        "Layer {name} has {} on it, and a layer is not deleted from under its objects. \
                         Say which layer they go on, as in layer delete {name} 0, or delete them first.",
                        objects(held)
                    ));
                }
                drawing.remove_layer(place);
                let left = drawing.layers.len();
                self.info(format!("Layer {name} deleted; {left} {} left.", if left == 1 { "layer" } else { "layers" }));
                true
            }
            Op::Put => self.put_selection(place, drawing),
        }
    }

    /// Puts what is selected on the layer at `place`, says so and ends the
    /// command: what `layer put` and `properties layer` both do. A locked
    /// layer takes nothing.
    pub(super) fn put_selection(&mut self, place: usize, drawing: &mut Drawing) -> bool {
        let layer = drawing.layers[place].clone();
        let name = &layer.name;
        self.active = Active::Idle;
        self.tidy(drawing);
        let count = self.selection.len();
        if count == 0 {
            return self.refuse("Nothing is selected. Select the objects first, then type layer put and the name of the layer.");
        }
        if layer.locked {
            return self.refuse(format!("Layer {name} is locked, so nothing can be put on it. Unlock it first: layer unlock {name}."));
        }
        let there = self.selection.iter().filter(|&&i| drawing.layer_of(i) == place).count();
        for &i in &self.selection {
            drawing.put_on(i, place);
        }
        let mut text = format!("{} put on layer {name}", objects(count));
        match there {
            0 => text += ".",
            n if n == count => text = format!("The {} selected {} on layer {name} already.", objects(count), are(count)),
            n => text += &format!("; {n} of them {} on it already.", if n == 1 { "was" } else { "were" }),
        }
        if layer.frozen {
            text += &format!(" It is frozen, so they are out of the drawing until layer thaw {name}, and no longer selected.");
        } else if !layer.on {
            text += &format!(" It is off, so they are hidden until layer on {name}; they are still selected.");
        }
        self.tidy(drawing);
        self.info(text);
        true
    }

    /// An option of `layer` for every layer at once (`*`). The current
    /// layer is left on and thawed.
    fn layer_all(&mut self, op: Op, drawing: &mut Drawing) -> bool {
        let count = drawing.layers.len();
        let current = drawing.layers[drawing.current].name.clone();
        let keep = drawing.current;
        // How many objects are on the layers other than the current one.
        let others = |drawing: &Drawing| -> usize { (0..count).filter(|&place| place != keep).map(|place| drawing.count_on(place)).sum() };
        if count == 1 && matches!(op, Op::Off | Op::Freeze) {
            self.active = Active::Idle;
            self.info(format!("{current} is the only layer, and as the current one it stays on and thawed."));
            return true;
        }
        let text = match op {
            Op::On => {
                drawing.layers.iter_mut().for_each(|layer| layer.on = true);
                "Every layer is on.".to_string()
            }
            Op::Thaw => {
                drawing.layers.iter_mut().for_each(|layer| layer.frozen = false);
                "Every layer is thawed.".to_string()
            }
            Op::Lock => {
                drawing.layers.iter_mut().for_each(|layer| layer.locked = true);
                let dropped = std::mem::take(&mut self.selection).len();
                let mut text = "Every layer is locked: nothing can be selected or changed until one is unlocked.".to_string();
                if dropped > 0 {
                    text += &format!(" {} {} no longer selected.", objects(dropped), are(dropped));
                }
                text
            }
            Op::Unlock => {
                drawing.layers.iter_mut().for_each(|layer| layer.locked = false);
                "Every layer is unlocked.".to_string()
            }
            Op::Off => {
                drawing.layers.iter_mut().enumerate().filter(|(place, _)| *place != keep).for_each(|(_, layer)| layer.on = false);
                let hidden = others(drawing);
                format!("Every layer but the current one, {current}, is off: {} {} hidden.", objects(hidden), are(hidden))
            }
            Op::Freeze => {
                drawing.layers.iter_mut().enumerate().filter(|(place, _)| *place != keep).for_each(|(_, layer)| layer.frozen = true);
                let before = self.selection.len();
                self.tidy(drawing);
                let out = others(drawing);
                let mut text = format!(
                    "Every layer but the current one, {current}, is frozen: {} {} out of the drawing until thawed.",
                    objects(out),
                    are(out)
                );
                match before - self.selection.len() {
                    0 => {}
                    n => text += &format!(" {} {} no longer selected.", objects(n), are(n)),
                }
                text
            }
            _ => {
                return self.refuse("* stands for every layer with on, off, freeze, thaw, lock and unlock only. Type the name of one layer.");
            }
        };
        self.active = Active::Idle;
        self.info(text);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineweight::lw;
    use crate::commands::LogKind;
    use crate::drawing::Entity;
    use crate::geom::Point;

    struct Bench {
        c: Commands,
        d: Drawing,
        v: View,
    }

    impl Bench {
        fn new() -> Bench {
            Bench { c: Commands::new(), d: Drawing::default(), v: View::initial(800.0, 600.0) }
        }

        /// A drawing with layers A, B and C, a line on each (objects 1 to
        /// 3, level at y = 0, 10 and 20), and A the current layer.
        fn three() -> Bench {
            let mut b = Bench::new();
            b.run(&["layer new A red 0.25", "layer new B green 0.5", "layer new C blue 0.25"]);
            b.run(&["layer set A", "line 0,0 50,0", "", "layer set B", "line 0,10 50,10", "", "layer set C", "line 0,20 50,20", ""]);
            b.run(&["layer set A"]);
            assert_eq!(b.layers_of(), ["A", "B", "C"]);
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

        /// The lines printed since `from`, without what was typed.
        fn said(&self, from: usize) -> Vec<&str> {
            self.c.log[from..].iter().filter(|l| l.kind != LogKind::Echo).map(|l| l.text.as_str()).collect()
        }

        /// What the last of `lines` printed.
        fn answer(&mut self, lines: &[&str]) -> Vec<String> {
            let (last, before) = lines.split_last().unwrap();
            self.run(before);
            let from = self.c.log.len();
            self.run(&[last]);
            self.said(from).into_iter().map(str::to_string).collect()
        }

        fn errors(&self) -> Vec<&str> {
            self.c.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect()
        }

        /// The name of the layer each object is on, in the order drawn.
        fn layers_of(&self) -> Vec<&str> {
            (0..self.d.entities.len()).map(|i| self.d.layer(i).name.as_str()).collect()
        }

        fn layer(&self, name: &str) -> &Layer {
            &self.d.layers[self.d.find_layer(name).unwrap()]
        }

        fn current(&self) -> &str {
            &self.d.layers[self.d.current].name
        }

        /// A click on the drawing at the empty prompt or in `select`.
        fn pick(&mut self, x: f64, y: f64) {
            self.c.pick_at(Point::new(x, y), false, &self.d, &self.v);
        }

        /// A click where a command asks for a point or an object.
        fn click(&mut self, x: f64, y: f64) {
            self.c.click(Point::new(x, y), &mut self.d, &mut self.v);
            assert!(self.d.in_step_now());
        }
    }

    fn locked_text(number: usize, kind: &str, layer: &str) -> String {
        format!(
            "Object {number} ({kind}) is on layer {layer}, which is locked: it can be seen and snapped to, but not selected or changed. \
             To change it, type layer unlock {layer} first."
        )
    }

    #[test]
    fn a_drawing_starts_with_layer_0() {
        let mut b = Bench::new();
        assert!(!b.d.layered());
        b.run(&["line 0,0 10,0", "", "circle 5,5 2"]);
        assert_eq!(b.layers_of(), ["0", "0"]);
        assert_eq!(b.answer(&["layer"]), ["1 layer; new shapes land on 0.", "  0: white, 0.25 mm, continuous, on, 2 objects, current"]);
        assert_eq!(
            b.c.prompt(),
            "layer - new, set, color, lineweight, type, on, off, freeze, thaw, lock, unlock, rename, delete, put, panel, list (Enter ends):"
        );
        assert!(b.answer(&[""]).is_empty());
        assert_eq!(b.c.prompt(), "Command:");
        // Enter at the empty prompt repeats the circle, not layer
        b.run(&[""]);
        assert_eq!(b.c.prompt(), "circle - center point (or 2p, 3p for points on it):");
        b.c.cancel();
        // la is its short name; with its answer on the line nothing is listed first
        assert_eq!(b.answer(&["la list"]), ["1 layer; new shapes land on 0.", "  0: white, 0.25 mm, continuous, on, 2 objects, current"]);
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());
    }

    #[test]
    fn a_new_layer_takes_a_name_a_colour_a_lineweight_and_a_line_type() {
        let mut b = Bench::new();
        // all four on one line: one report, and the command is over
        assert_eq!(b.answer(&["layer new HIDDEN yellow 0.5 hidden"]), ["Layer HIDDEN made: yellow, 0.50 mm, hidden."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(
            *b.layer("HIDDEN"),
            Layer { name: "HIDDEN".into(), color: 0xffe04a, weight: lw(0.5), line_type: LineType::Hidden, on: true, frozen: false, locked: false }
        );
        assert!(b.d.layered());
        // it is not made the current layer
        assert_eq!(b.current(), "0");
        // the name alone: made white, 0.25 mm and continuous, and the colour, the lineweight
        // and the line type are asked for; Enter keeps each
        assert_eq!(b.answer(&["layer new Centre"]), ["Layer Centre made: white, 0.25 mm, continuous."]);
        assert_eq!(b.c.prompt(), "layer new - color: white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb (Enter for white):");
        assert!(b.answer(&[""]).is_empty());
        assert_eq!(b.c.prompt(), "layer new - lineweight in millimetres, such as 0.25, 0.35, 0.5 or 0.7 (Enter for 0.25):");
        assert!(b.answer(&[""]).is_empty());
        assert_eq!(b.c.prompt(), "layer new - line type: continuous, hidden or center (Enter for continuous):");
        assert!(b.answer(&[""]).is_empty());
        assert_eq!(b.c.prompt(), "Command:");
        let made = b.layer("centre");
        assert_eq!((made.color, made.weight, made.line_type), (layer::WHITE, lw(0.25), LineType::Continuous));
        // answered one at a time, each answer is said
        assert_eq!(b.answer(&["layer", "new", "DIMS"]), ["Layer DIMS made: white, 0.25 mm, continuous."]);
        assert_eq!(b.answer(&["green"]), ["Layer DIMS: color green."]);
        assert_eq!(b.answer(&["0.35"]), ["Layer DIMS: lineweight 0.35 mm."]);
        assert_eq!(b.answer(&["centre"]), ["Layer DIMS: line type center."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.layer("DIMS").line_type, LineType::Center);
        // name, colour and lineweight on one line and no more: a whole command, and the layer is continuous
        assert_eq!(b.answer(&["layer new Z red 0.5"]), ["Layer Z made: red, 0.50 mm, continuous."]);
        assert_eq!(b.c.prompt(), "Command:");
        // a line type that is none is refused where it is asked for, and asked for again
        b.run(&["layer new V red", "0.5mm"]);
        assert_eq!(b.c.prompt(), "layer new - line type: continuous, hidden or center (Enter for continuous):");
        assert_eq!(b.answer(&["dotted"]), ["\"dotted\" is not a line type. Type one of continuous, hidden, center."]);
        assert_eq!(b.c.prompt(), "layer new - line type: continuous, hidden or center (Enter for continuous):");
        assert_eq!(b.answer(&["hidden"]), ["Layer V: line type hidden."]);
        // and on the line the layer would be made on, where it stops the layer from being made
        assert_eq!(
            b.answer(&["layer new W red 0.5 zigzag"]),
            ["\"zigzag\" is not a line type. Type one of continuous, hidden, center. The line is refused as a whole: no layer W was made."]
        );
        assert_eq!(b.d.find_layer("W"), None);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.errors().len(), 2);

        // a colour by number, and grey for gray
        assert_eq!(b.answer(&["la n X #FF8000 0.7"]), ["Layer X made: #ff8000, 0.70 mm, continuous."]);
        assert_eq!(b.answer(&["layer new Y grey"]), ["Layer Y made: gray, 0.25 mm, continuous."]);
        // another command takes over from the questions that are left
        b.run(&["line 0,0 10,0", ""]);
        assert_eq!(b.d.entities.len(), 1);
        assert_eq!(b.d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["0", "HIDDEN", "Centre", "DIMS", "Z", "V", "X", "Y"]);
    }

    #[test]
    fn a_new_layer_that_cannot_be_is_refused() {
        let mut b = Bench::new();
        b.run(&["layer new HIDDEN yellow 0.5"]);
        // a name there is already, in any case of letters; the command ends
        assert_eq!(b.answer(&["layer new hidden red"]), ["There is a layer HIDDEN already."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["layer new 0"]), ["There is a layer 0 already."]);
        // a name that is none: asked for again
        assert_eq!(b.answer(&["layer new a*b"]), ["A layer name is made of letters, digits, - _ and . only; \"a*b\" has \"*\" in it."]);
        assert_eq!(b.c.prompt(), "layer new - name of the new layer:");
        assert_eq!(b.answer(&["ABCDEFGHIJKLMNOPQ"]), ["\"ABCDEFGHIJKLMNOPQ\" has 17 characters; a layer name has at most 16."]);
        b.c.cancel();
        assert_eq!(b.d.layers.len(), 2);
        // no colour: the line is refused, and the layer it named is not made
        assert_eq!(
            b.answer(&["layer new D puce 0.7"]),
            ["\"puce\" is not a color. Type one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000. \
              The line is refused as a whole: no layer D was made."]
        );
        assert_eq!((b.d.find_layer("D"), b.c.prompt()), (None, "Command:"));
        // asked for after the layer is made, a colour that is none is asked for again
        assert_eq!(b.answer(&["layer new D"]), ["Layer D made: white, 0.25 mm, continuous."]);
        assert_eq!(
            b.answer(&["puce"]),
            ["\"puce\" is not a color. Type one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000."]
        );
        assert_eq!(b.c.prompt(), "layer new - color: white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb (Enter for white):");
        // too dark to be seen
        assert_eq!(
            b.answer(&["#101820"]),
            ["#101820 would not show against the dark background of the drawing: one of its red, green and blue has to be 55 or more."]
        );
        b.run(&["red"]);
        // lineweights that are none: not on the list, a width in pixels as it used to be
        // typed, and a word
        let list = "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11";
        assert_eq!(b.answer(&["0"]), [format!("\"0\" is not a lineweight. The lineweights are, in millimetres: {list}.")]);
        assert_eq!(b.answer(&["0.45"]), [format!("\"0.45\" is not a lineweight. The lineweights are, in millimetres: {list}.")]);
        assert_eq!(
            b.answer(&["8"]),
            [format!("\"8\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}.")]
        );
        assert_eq!(
            b.answer(&["1"]),
            [format!("\"1\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}. For 1 mm, type 1.00 or 1mm.")]
        );
        assert_eq!(b.answer(&["wide"]), [format!("\"wide\" is not a lineweight. The lineweights are, in millimetres: {list}.")]);
        assert_eq!(b.c.prompt(), "layer new - lineweight in millimetres, such as 0.25, 0.35, 0.5 or 0.7 (Enter for 0.25):");
        assert_eq!(b.layer("D").weight, lw(0.25), "as it was made");
        assert_eq!(b.answer(&["2.00"]), ["Layer D: lineweight 2.00 mm."]);
        assert_eq!((b.layer("D").color, b.layer("D").weight), (0xff5050, lw(2.0)));
        // a width in pixels on the line the layer would be made on, as an old script has it:
        // the number is refused and there is no layer
        b.c.cancel();
        let before = b.d.filing();
        assert_eq!(
            b.answer(&["layer new E red 2"]),
            [format!(
                "\"2\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}. For 2 mm, type 2.00 or 2mm. \
                 The line is refused as a whole: no layer E was made."
            )]
        );
        assert_eq!((b.d.find_layer("E"), b.c.prompt()), (None, "Command:"));
        // the next line of such a script starts afresh, and is refused the same way
        assert_eq!(b.answer(&["layer new F blue 1 hidden"]).len(), 1);
        assert_eq!((b.d.find_layer("F"), b.c.prompt()), (None, "Command:"));
        assert!(b.d.filing() == before, "nothing of either line is left in the drawing");
        // something that is no option
        assert_eq!(
            b.answer(&["layer paint"]),
            ["\"paint\" is not something layer does. Type one of new, set, color, lineweight, type, on, off, freeze, thaw, lock, unlock, rename, delete, put, panel, list."]
        );
        assert_eq!(b.c.prompt(), "layer - new, set, color, lineweight, type, on, off, freeze, thaw, lock, unlock, rename, delete, put, panel, list (Enter ends):");
        // but the name of a command there takes over
        b.run(&["circle 0,0 5"]);
        assert_eq!(b.d.entities.len(), 1);
    }

    #[test]
    fn new_shapes_land_on_the_current_layer() {
        let mut b = Bench::new();
        b.run(&["layer new A red 0.25", "layer new B green 0.5"]);
        b.run(&["line 0,0 10,0 10,10", ""]);
        assert_eq!(b.answer(&["layer set A"]), ["Current layer: A. New shapes land on it."]);
        assert_eq!(b.current(), "A");
        b.run(&["rectangle 0,0 5,5", "circle 20,20 5", "circle 2p 0,0 4,0", "circle 3p 0,0 4,0 2,2"]);
        assert_eq!(b.answer(&["la s b"]), ["Current layer: B. New shapes land on it."]);
        b.run(&["polyline 0,0 10,0 a 10,10", "", "arc 0,0 5,5 10,0", "arc c 0,0 5,0 0,5", "arc 0,0 e 10,0 8", "line 0,0 1,1 2,0 c"]);
        assert_eq!(b.layers_of(), ["0", "0", "A", "A", "A", "A", "B", "B", "B", "B", "B", "B", "B"]);
        // undo in a drawing command takes its own line off again
        b.run(&["line 0,0 9,9 undo", ""]);
        assert_eq!(b.d.entities.len(), 13);
        assert_eq!(b.answer(&["layer set B"]), ["B is the current layer already."]);
        assert_eq!(
            b.answer(&["layer set D"]),
            ["\"D\" is not the name of a layer. The layers are: 0, A, B."]
        );
        assert_eq!(b.c.prompt(), "layer set - name of the layer new shapes are to land on (or click it in the panel, or an object on it):");
        b.run(&["0"]);
        assert_eq!(b.current(), "0");
        // a layer that would not show what is drawn on it cannot be the current one
        b.run(&["layer off A", "layer freeze B"]);
        assert_eq!(
            b.answer(&["layer set A"]),
            ["Layer A is off, so nothing drawn on it would be seen. Turn it on first: layer on A."]
        );
        assert_eq!(
            b.answer(&["layer set B"]),
            ["Layer B is frozen, so nothing drawn on it would be seen. Thaw it first: layer thaw B."]
        );
        assert_eq!((b.current(), b.c.prompt()), ("0", "Command:"));
        // a locked one can, and what is drawn on it is locked at once
        b.run(&["layer on A", "layer lock A"]);
        assert_eq!(
            b.answer(&["layer set A"]),
            ["Current layer: A. New shapes land on it, and as it is locked they cannot be selected or changed once drawn."]
        );
        b.run(&["line 0,50 10,50", ""]);
        assert_eq!(b.layers_of().last(), Some(&"A"));
        assert_eq!(b.answer(&["select last"]), [locked_text(14, "line", "A")]);
    }

    #[test]
    fn colour_and_lineweight_can_be_changed() {
        let mut b = Bench::three();
        assert_eq!(b.answer(&["layer color A yellow"]), ["Layer A: color yellow (it was red)."]);
        assert_eq!(b.answer(&["layer colour A yellow"]), ["Layer A is yellow already."]);
        assert_eq!(b.answer(&["la c b #80ff80"]), ["Layer B: color #80ff80 (it was green)."]);
        assert_eq!(b.answer(&["layer lineweight B 1.0"]), ["Layer B: lineweight 1.00 mm (it was 0.50 mm)."]);
        assert_eq!(b.answer(&["la w B 1mm"]), ["Layer B is 1.00 mm already."]);
        assert_eq!(b.answer(&["la lw B 0.7"]), ["Layer B: lineweight 0.70 mm (it was 1.00 mm)."]);
        assert_eq!(b.answer(&["layer width B 1.00"]), ["Layer B: lineweight 1.00 mm (it was 0.70 mm)."]);
        assert_eq!((b.layer("A").color, b.layer("B").color, b.layer("B").weight), (0xffe04a, 0x80ff80, lw(1.0)));
        // asked for one at a time
        b.run(&["layer", "color"]);
        assert_eq!(b.c.prompt(), "layer color - name of the layer:");
        b.run(&["C"]);
        assert_eq!(b.c.prompt(), "layer color - white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb:");
        b.run(&[""]);
        assert_eq!((b.c.prompt(), b.layer("C").color), ("Command:", 0x5a8cff));
        b.run(&["layer lineweight C"]);
        assert_eq!(b.c.prompt(), "layer lineweight - in millimetres, from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:");
        let list = "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11";
        assert_eq!(b.answer(&["12"]), [format!("\"12\" is not a lineweight. The lineweights are, in millimetres: {list}.")]);
        // a width in pixels, as it used to be typed: refused, and the layer keeps what it has
        assert_eq!(
            b.answer(&["4"]),
            [format!("\"4\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}.")]
        );
        assert_eq!(b.answer(&["2.5"]), [format!("\"2.5\" is not a lineweight. The lineweights are, in millimetres: {list}.")]);
        assert_eq!(b.layer("C").weight, lw(0.25));
        assert_eq!(b.c.prompt(), "layer lineweight - in millimetres, from 0.13 to 2.11, such as 0.25, 0.35, 0.5 or 0.7:");
        assert_eq!(b.answer(&["0.6"]), ["Layer C: lineweight 0.60 mm (it was 0.25 mm)."]);
        assert_eq!(b.errors().len(), 3);
        assert_eq!(b.answer(&["layer color C mauve"]).len(), 1);
        assert_eq!(b.layer("C").color, 0x5a8cff);
    }

    #[test]
    fn the_line_type_can_be_changed_and_an_unknown_one_is_refused() {
        let mut b = Bench::three();
        assert!(b.d.layers.iter().all(|layer| layer.line_type == LineType::Continuous));
        assert_eq!(b.answer(&["layer type A hidden"]), ["Layer A: line type hidden (it was continuous)."]);
        assert_eq!(b.answer(&["layer type A dashed"]), ["Layer A is hidden already."]);
        assert_eq!(b.answer(&["la t b Centre"]), ["Layer B: line type center (it was continuous)."]);
        assert_eq!(b.answer(&["layer linetype B center"]), ["Layer B is center already."]);
        assert_eq!(b.answer(&["layer lt A solid"]), ["Layer A: line type continuous (it was hidden)."]);
        assert_eq!(b.answer(&["layer type A hidden"]), ["Layer A: line type hidden (it was continuous)."]);
        assert_eq!(
            [b.layer("A").line_type, b.layer("B").line_type, b.layer("C").line_type],
            [LineType::Hidden, LineType::Center, LineType::Continuous]
        );
        assert_eq!(b.c.prompt(), "Command:");
        assert!(b.errors().is_empty());
        // asked for a piece at a time
        b.run(&["layer type"]);
        assert_eq!(b.c.prompt(), "layer type - name of the layer:");
        b.run(&["C"]);
        assert_eq!(b.c.prompt(), "layer type - continuous, hidden (dashes) or center (long and short dashes in turn):");
        // a name that is no line type is refused, the layer keeps the one it has, and it is asked again
        for unknown in ["dotted", "phantom", "hid", "2", "yellow"] {
            assert_eq!(
                b.answer(&[unknown]),
                [format!("\"{unknown}\" is not a line type. Type one of continuous, hidden, center.")],
                "{unknown}"
            );
            assert_eq!(b.c.prompt(), "layer type - continuous, hidden (dashes) or center (long and short dashes in turn):");
            assert_eq!(b.layer("C").line_type, LineType::Continuous);
        }
        assert_eq!(b.errors().len(), 5);
        assert_eq!(b.answer(&["hidden"]), ["Layer C: line type hidden (it was continuous)."]);
        // refused on one line too, and Enter then leaves it as it was
        assert_eq!(
            b.answer(&["layer type C dashdot"]),
            ["\"dashdot\" is not a line type. Type one of continuous, hidden, center."]
        );
        b.run(&[""]);
        assert_eq!((b.c.prompt(), b.layer("C").line_type), ("Command:", LineType::Hidden));
        // a layer there is none of
        assert_eq!(b.answer(&["layer type D hidden"])[0], "\"D\" is not the name of a layer. The layers are: 0, A, B, C.");
        b.c.cancel();
        // a type is one layer's: * is not taken
        assert_eq!(
            b.answer(&["layer type * hidden"]),
            ["* stands for every layer with on, off, freeze, thaw, lock and unlock only. Type the name of one layer."]
        );
        b.c.cancel();
        // layer 0 can have one like any other, and the list names each
        assert_eq!(b.answer(&["layer type 0 center"]), ["Layer 0: line type center (it was continuous)."]);
        assert_eq!(
            b.answer(&["layer list"]),
            [
                "4 layers; new shapes land on A.",
                "  0: white, 0.25 mm, center, on, 0 objects",
                "  A: red, 0.25 mm, hidden, on, 1 object, current",
                "  B: green, 0.50 mm, center, on, 1 object",
                "  C: blue, 0.25 mm, hidden, on, 1 object"
            ]
        );
    }

    #[test]
    fn layers_go_off_and_on_are_frozen_and_thawed_locked_and_unlocked() {
        let mut b = Bench::three();
        b.run(&["line 0,11 50,11", ""]);
        b.run(&["select 25,11", "", "layer put B"]);
        assert_eq!(b.layers_of(), ["A", "B", "C", "B"]);
        b.run(&["select none", ""]);
        assert_eq!(b.answer(&["layer off B"]), ["Layer B is off: its 2 objects are hidden."]);
        assert_eq!(b.answer(&["layer off B"]), ["Layer B is off already."]);
        assert_eq!(b.answer(&["layer freeze B"]), ["Layer B is frozen: its 2 objects are out of the drawing until it is thawed."]);
        assert_eq!(b.layer("B").state(), "off, frozen");
        assert_eq!(b.answer(&["layer on B"]), ["Layer B is on, but it is frozen, so its 2 objects stay hidden until layer thaw B."]);
        assert_eq!(b.answer(&["layer on B"]), ["Layer B is on already."]);
        assert_eq!(b.answer(&["layer thaw B"]), ["Layer B is thawed: its 2 objects are back."]);
        assert_eq!(b.answer(&["layer thaw B"]), ["Layer B is not frozen."]);
        assert_eq!(b.layer("B").state(), "on");
        b.run(&["layer off C", "layer freeze C"]);
        assert_eq!(b.answer(&["layer thaw C"]), ["Layer C is thawed, but it is off, so its 1 object stays hidden until layer on C."]);
        assert_eq!(b.answer(&["layer on C"]), ["Layer C is on: its 1 object is shown."]);
        assert_eq!(b.answer(&["layer lock C"]), ["Layer C is locked: its 1 object can be seen and snapped to, but not selected or changed."]);
        assert_eq!(b.answer(&["layer lock C"]), ["Layer C is locked already."]);
        assert_eq!(b.layer("C").state(), "on, locked");
        assert_eq!(b.answer(&["layer unlock C"]), ["Layer C is unlocked: its 1 object can be selected and changed again."]);
        assert_eq!(b.answer(&["layer unlock C"]), ["Layer C is not locked."]);
        // the current layer stays on and thawed, so that what is drawn is seen
        assert_eq!(
            b.answer(&["layer off A"]),
            ["A is the current layer, the one new shapes land on, so it cannot be turned off. Make another layer the current one first: layer set and its name."]
        );
        assert_eq!(
            b.answer(&["layer freeze A"]),
            ["A is the current layer, the one new shapes land on, so it cannot be frozen. Make another layer the current one first: layer set and its name."]
        );
        assert_eq!((b.layer("A").state(), b.c.prompt()), ("on".to_string(), "Command:"));
        // it can be locked, and says what that means
        assert_eq!(
            b.answer(&["layer lock A"]),
            ["Layer A is locked: its 1 object can be seen and snapped to, but not selected or changed. \
              It is the current layer: new shapes still land on it, and are locked once drawn."]
        );
        // short names, and a name that is no layer
        b.run(&["la fr C", "la th C", "la lo C", "la un C"]);
        assert_eq!(b.layer("C").state(), "on");
        assert_eq!(b.answer(&["layer off D"]), ["\"D\" is not the name of a layer. The layers are: 0, A, B, C."]);
        assert_eq!(b.c.prompt(), "layer off - name of the layer to hide (or * for all but the current one):");
    }

    #[test]
    fn a_star_stands_for_every_layer() {
        let mut b = Bench::three();
        assert_eq!(b.answer(&["layer off *"]), ["Every layer but the current one, A, is off: 2 objects are hidden."]);
        assert_eq!(b.d.layers.iter().map(|l| l.on).collect::<Vec<_>>(), [false, true, false, false]);
        assert_eq!(b.answer(&["layer on *"]), ["Every layer is on."]);
        assert_eq!(b.answer(&["layer freeze *"]), ["Every layer but the current one, A, is frozen: 2 objects are out of the drawing until thawed."]);
        assert_eq!(b.d.layers.iter().map(|l| l.frozen).collect::<Vec<_>>(), [true, false, true, true]);
        assert_eq!(b.answer(&["layer thaw *"]), ["Every layer is thawed."]);
        b.run(&["select all", ""]);
        assert_eq!(
            b.answer(&["layer lock *"]),
            ["Every layer is locked: nothing can be selected or changed until one is unlocked. 3 objects are no longer selected."]
        );
        assert!(b.c.selection().is_empty());
        assert_eq!(b.answer(&["select all"]), ["Nothing can be selected: every object is on a locked or frozen layer."]);
        assert_eq!(b.answer(&["layer unlock *"]), ["Every layer is unlocked."]);
        assert!(b.d.layers.iter().all(|l| l.on && !l.frozen && !l.locked));
        // only those six take a star
        assert_eq!(
            b.answer(&["layer set *"]),
            ["* stands for every layer with on, off, freeze, thaw, lock and unlock only. Type the name of one layer."]
        );
        // with only the one layer there is nothing to turn off
        let mut b = Bench::new();
        assert_eq!(b.answer(&["layer off *"]), ["0 is the only layer, and as the current one it stays on and thawed."]);
        assert_eq!(b.answer(&["layer freeze *"]), ["0 is the only layer, and as the current one it stays on and thawed."]);
        assert!(b.d.layers[0].seen());
    }

    #[test]
    fn layers_are_renamed_and_deleted() {
        let mut b = Bench::three();
        assert_eq!(b.answer(&["layer rename B Hidden-2"]), ["Layer B is now called Hidden-2; its 1 object stays on it."]);
        assert_eq!(b.layers_of(), ["A", "Hidden-2", "C"]);
        // the case of its letters alone can change; another layer's name cannot be taken
        assert_eq!(b.answer(&["layer rename hidden-2 HIDDEN-2"]), ["Layer Hidden-2 is now called HIDDEN-2; its 1 object stays on it."]);
        assert_eq!(b.answer(&["layer rename hidden-2 HIDDEN-2"]), ["Layer HIDDEN-2 is called HIDDEN-2 already."]);
        assert_eq!(b.answer(&["layer rename HIDDEN-2 c"]), ["There is a layer C already."]);
        assert_eq!(b.c.prompt(), "layer rename - its new name:");
        assert_eq!(b.answer(&["b.2"]), ["Layer HIDDEN-2 is now called b.2; its 1 object stays on it."]);
        assert_eq!(b.layers_of(), ["A", "b.2", "C"]);
        assert_eq!(b.answer(&["layer rename b.2 a*"]), ["A layer name is made of letters, digits, - _ and . only; \"a*\" has \"*\" in it."]);
        b.run(&["B"]);
        assert_eq!(b.answer(&["layer rename 0 ZERO"]), ["Layer 0 is the one every drawing starts with, and keeps its name."]);
        assert_eq!(b.c.prompt(), "Command:");

        // a layer with something on it, the current one and 0 stay
        assert_eq!(
            b.answer(&["layer delete B"]),
            ["Layer B has 1 object on it, and a layer is not deleted from under its objects. \
              Say which layer they go on, as in layer delete B 0, or delete them first."]
        );
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["layer new EMPTY", "", "", ""]);
        b.run(&["layer set EMPTY"]);
        assert_eq!(
            b.answer(&["layer delete EMPTY"]),
            ["EMPTY is the current layer, the one new shapes land on, so it cannot be deleted. Make another layer the current one first: layer set and its name."]
        );
        assert_eq!(b.answer(&["layer delete 0"]), ["Layer 0 is the one every drawing starts with, and cannot be deleted."]);
        assert_eq!(b.d.layers.len(), 5);
        // B emptied and deleted: the layers after it move up, and every object stays on its own
        b.run(&["select 25,10", "", "layer put C", "select none", ""]);
        assert_eq!(b.answer(&["layer del b"]), ["Layer B deleted; 4 layers left."]);
        assert_eq!(b.d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["0", "A", "C", "EMPTY"]);
        assert_eq!(b.layers_of(), ["A", "C", "C"]);
        assert_eq!(b.current(), "EMPTY");
        b.run(&["line 0,30 50,30", ""]);
        assert_eq!(b.layers_of(), ["A", "C", "C", "EMPTY"]);
        // down to the one layer
        b.run(&["select all", "", "layer put 0", "layer set 0", "layer delete A", "layer delete C"]);
        assert_eq!(b.answer(&["layer delete EMPTY"]), ["Layer EMPTY deleted; 1 layer left."]);
        assert!(!b.d.layered());
        assert_eq!(b.layers_of(), ["0", "0", "0", "0"]);
    }

    #[test]
    fn a_line_with_a_mistake_in_it_changes_nothing() {
        let mut b = Bench::three();
        b.run(&["select 25,10", ""]);
        b.c.log.clear();
        let before = b.d.filing();
        // a word too many at the end of a line that had done its work by then
        for line in [
            "layer new D yellow 0.5 hidden extra",
            "layer set B extra",
            "layer off B extra",
            "layer freeze B extra",
            "layer lock B extra",
            "layer color B yellow extra",
            "layer lineweight B 0.7 extra",
            "layer type B hidden extra",
            "layer rename B Q extra",
            "layer delete C A extra",
            "layer put C extra",
            "layer set B layer off C extra",
            "properties color red extra",
            "properties layer C extra",
            "ltscale 2 extra",
        ] {
            let undone = if line.contains("new D") { "no layer D was made" } else { "nothing was changed" };
            assert_eq!(
                b.answer(&[line]),
                [format!(
                    "\"extra\" is one word too many: the command ends before it, and it is not the name of another. \
                     The line is refused as a whole: {undone}."
                )],
                "{line}"
            );
            assert!(b.d.filing() == before, "{line}");
            assert_eq!((b.c.selection(), b.c.prompt()), (&[1usize][..], "Command:"), "{line}");
        }
        assert_eq!(b.errors().len(), 15);
        // a wrong word further along than words that had been carried out
        assert_eq!(
            b.answer(&["layer set B layer off NOPE"]),
            ["\"NOPE\" is not the name of a layer. The layers are: 0, A, B, C. The line is refused as a whole: nothing was changed."]
        );
        assert_eq!((b.current(), b.c.prompt()), ("A", "Command:"));
        assert_eq!(
            b.answer(&["layer new D yellow layer new E red 9"]).len(),
            1,
            "two layers that are not made: {:?}",
            b.c.log.last().map(|l| &l.text)
        );
        assert!(b.c.log.last().unwrap().text.ends_with("The line is refused as a whole: none of the layers D, E was made."));
        assert!(b.d.filing() == before);
        // a mistake before anything was changed: the complaint alone, and the question again
        assert_eq!(b.answer(&["layer type B dotted"]), ["\"dotted\" is not a line type. Type one of continuous, hidden, center."]);
        assert_eq!(b.c.prompt(), "layer type - continuous, hidden (dashes) or center (long and short dashes in turn):");
        b.c.cancel();
        // what only says how things stand leaves a word over to be refused in its turn
        let said = b.answer(&["layer list extra"]);
        assert_eq!((said.len(), said[5].as_str()), (6, "Unknown command \"extra\". Type help for the list."));
        // two answers on one line where a new layer's colour is asked for: back to that question
        b.run(&["layer new D"]);
        let made = b.d.filing();
        let said = b.answer(&["yellow 3"]);
        assert_eq!(said.len(), 1);
        assert!(said[0].starts_with("\"3\" is a width in pixels") && said[0].ends_with("The line is refused as a whole: nothing was changed."));
        assert!(b.d.filing() == made);
        assert_eq!(b.layer("D").color, layer::WHITE);
        assert_eq!(b.c.prompt(), "layer new - color: white, red, yellow, green, cyan, blue, magenta, orange, gray or #rrggbb (Enter for white):");
        b.c.cancel();
        // a line that is right from end to end is carried out, two commands and all
        assert_eq!(
            b.answer(&["layer new E cyan 0.35 center layer set E"]),
            ["Layer E made: cyan, 0.35 mm, center.", "Current layer: E. New shapes land on it."]
        );
        // and once a command that draws has taken over, what layer did before it stands
        b.run(&["layer set B line 0,40 50,40 nowhere"]);
        assert_eq!((b.current(), b.d.entities.len()), ("B", 4));
        assert_eq!(b.c.prompt(), "line - next point (or undo):");
    }

    #[test]
    fn a_layer_with_objects_is_deleted_when_they_are_given_a_layer_to_go_on() {
        let mut b = Bench::three();
        // the line on B has a colour of its own
        b.run(&["select 25,10", "", "properties color yellow", "select none", ""]);
        // named after the layer to delete, the layer its objects go on
        assert_eq!(
            b.answer(&["layer delete B C"]),
            ["Layer B deleted: its 1 object is on C now, and drawn as C is: blue, 0.25 mm, continuous. What it had of its own it keeps. 3 layers left."]
        );
        assert_eq!(b.layers_of(), ["A", "C", "C"]);
        assert_eq!(b.d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["0", "A", "C"]);
        assert_eq!((b.d.look(1).color, b.d.look(2).color), (0xffe04a, 0x5a8cff));
        assert_eq!((b.current(), b.c.prompt()), ("A", "Command:"));
        // not the layer itself, and not a name that is no layer's: asked again, and Enter leaves it
        assert_eq!(b.answer(&["layer delete C c"]), ["C is the layer being deleted, so its objects cannot stay on it. Name another layer."]);
        assert_eq!(b.c.prompt(), "layer delete - name of the layer its objects go on (or click it in the panel; Enter leaves the layer as it is):");
        assert_eq!(b.answer(&["NOPE"]), ["\"NOPE\" is not the name of a layer for the objects to go on. The layers are: 0, A, C."]);
        assert_eq!(b.answer(&[""]), ["Layer C is left as it is."]);
        assert_eq!(b.c.prompt(), "Command:");
        assert_eq!(b.answer(&["layer delete C NOPE"]), ["\"NOPE\" is not the name of a layer for the objects to go on. The layers are: 0, A, C."]);
        b.c.cancel();
        // 0 and the current layer are refused whatever is named after them
        assert_eq!(b.answer(&["layer delete 0 C"]), ["Layer 0 is the one every drawing starts with, and cannot be deleted."]);
        assert_eq!(
            b.answer(&["layer delete A C"]),
            ["A is the current layer, the one new shapes land on, so it cannot be deleted. Make another layer the current one first: layer set and its name."]
        );
        // a locked layer takes nothing, and gives nothing up
        b.run(&["layer new L", "", "", "", "layer lock L"]);
        assert_eq!(b.answer(&["layer delete C L"]), ["Layer L is locked, so nothing can be put on it. Unlock it first: layer unlock L."]);
        b.c.cancel();
        b.run(&["layer lock C"]);
        assert_eq!(
            b.answer(&["layer delete C 0"]),
            ["Layer C is locked, so its 2 objects cannot be put on another layer, and it cannot be deleted while it has them. Unlock it first: layer unlock C."]
        );
        b.run(&["layer unlock C"]);
        assert_eq!(b.layers_of(), ["A", "C", "C"]);
        assert_eq!(b.d.layers.len(), 4);
        // an empty layer goes, locked or not, and the layer named after it gets nothing
        assert_eq!(b.answer(&["layer delete L 0"]), ["Layer L deleted; it had no objects to go on 0. 3 layers left."]);
        // off a frozen layer the objects come back into the drawing
        b.run(&["layer freeze C"]);
        assert_eq!(
            b.answer(&["layer delete C 0"]),
            ["Layer C deleted: its 2 objects are on 0 now, and drawn as 0 is: white, 0.25 mm, continuous. 1 of them keeps what it has of its own. \
              C was frozen, so they were not shown; now they are. 2 layers left."]
        );
        assert_eq!(b.layers_of(), ["A", "0", "0"]);
        assert!(b.d.seen(1) && b.d.seen(2));
        // onto a layer that is off they are hidden, and onto a frozen one out of the selection too
        b.run(&["layer new X", "", "", "", "layer new Y", "", "", "", "select 25,10 25,20", "", "layer put X", "layer off Y"]);
        assert_eq!(
            b.answer(&["layer delete X Y"]),
            ["Layer X deleted: its 2 objects are on Y now, and drawn as Y is: white, 0.25 mm, continuous. 1 of them keeps what it has of its own. \
              Y is off, so they are hidden until layer on Y. 3 layers left."]
        );
        assert_eq!(b.c.selection(), [1, 2]);
        b.run(&["layer new Z", "", "", "", "layer freeze Z"]);
        assert_eq!(
            b.answer(&["layer delete Y Z"]),
            ["Layer Y deleted: its 2 objects are on Z now, and drawn as Z is: white, 0.25 mm, continuous. 1 of them keeps what it has of its own. \
              Z is frozen, so they are out of the drawing until layer thaw Z. 2 objects of the selection are on it and are no longer selected. 3 layers left."]
        );
        assert!(b.c.selection().is_empty());
        assert_eq!(b.layers_of(), ["A", "Z", "Z"]);
        assert_eq!(b.errors().len(), 7);
    }

    #[test]
    fn the_panel_names_the_layer_to_rename_or_delete() {
        let mut b = Bench::three();
        let place = |b: &Bench, name: &str| b.d.find_layer(name).unwrap();
        // a button asks which layer, and is lit while the question stands
        assert_eq!(b.c.layer_button_lit(), None);
        b.c.layer_button(LayerButton::Rename, &mut b.d, &mut b.v);
        assert_eq!(b.c.prompt(), "layer rename - name of the layer (or click it in the panel):");
        assert_eq!(b.c.layer_button_lit(), Some(LayerButton::Rename));
        // a click anywhere in a row answers with that layer, its lamp too
        let row = place(&b, "B");
        b.c.layer_click(PanelClick::On, row, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "layer rename - name of the layer (or click it in the panel): B");
        assert!(b.layer("B").on);
        assert_eq!((b.c.prompt(), b.c.layer_button_lit()), ("layer rename - its new name:", Some(LayerButton::Rename)));
        assert_eq!(b.answer(&["Q"]), ["Layer B is now called Q; its 1 object stays on it."]);
        assert_eq!(b.c.layer_button_lit(), None);
        // a second click on the button takes the question back
        b.c.layer_button(LayerButton::Delete, &mut b.d, &mut b.v);
        assert_eq!((b.c.prompt(), b.c.layer_button_lit()), ("layer delete - name of the layer (or click it in the panel):", Some(LayerButton::Delete)));
        b.c.layer_button(LayerButton::Delete, &mut b.d, &mut b.v);
        assert_eq!((b.c.prompt(), b.c.layer_button_lit()), ("Command:", None));
        assert_eq!(b.c.log.last().unwrap().text, "*Cancel*");
        // and a click on another button changes it
        b.c.layer_button(LayerButton::Rename, &mut b.d, &mut b.v);
        b.c.layer_button(LayerButton::Delete, &mut b.d, &mut b.v);
        assert_eq!(b.c.layer_button_lit(), Some(LayerButton::Delete));
        // layer 0 and the current layer are refused when they are clicked, as when they are typed
        b.c.layer_click(PanelClick::Current, 0, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "Layer 0 is the one every drawing starts with, and cannot be deleted.");
        assert_eq!(b.c.prompt(), "Command:");
        b.c.layer_button(LayerButton::Delete, &mut b.d, &mut b.v);
        let row = place(&b, "A");
        b.c.layer_click(PanelClick::Current, row, &mut b.d, &mut b.v);
        assert!(b.c.log.last().unwrap().text.starts_with("A is the current layer"));
        assert_eq!(b.d.layers.len(), 4);
        // a layer with objects: where they go is asked for, and a second row clicked says
        b.c.layer_button(LayerButton::Delete, &mut b.d, &mut b.v);
        let row = place(&b, "C");
        b.c.layer_click(PanelClick::Locked, row, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "Layer C has 1 object on it, and it has to go on another layer before it is deleted.");
        assert!(!b.layer("C").locked);
        assert_eq!(b.c.prompt(), "layer delete - name of the layer its objects go on (or click it in the panel; Enter leaves the layer as it is):");
        assert_eq!(b.c.layer_button_lit(), Some(LayerButton::Delete));
        b.c.layer_click(PanelClick::Current, row, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "C is the layer being deleted, so its objects cannot stay on it. Name another layer.");
        let row = place(&b, "Q");
        b.c.layer_click(PanelClick::Current, row, &mut b.d, &mut b.v);
        assert_eq!(
            b.c.log.last().unwrap().text,
            "Layer C deleted: its 1 object is on Q now, and drawn as Q is: green, 0.50 mm, continuous. 3 layers left."
        );
        assert_eq!((b.layers_of(), b.current(), b.c.prompt()), (vec!["A", "Q", "Q"], "A", "Command:"));
        // an empty layer goes at the click
        b.run(&["layer new E", "", "", ""]);
        b.c.layer_button(LayerButton::Delete, &mut b.d, &mut b.v);
        let row = place(&b, "E");
        b.c.layer_click(PanelClick::Current, row, &mut b.d, &mut b.v);
        assert_eq!(b.c.log.last().unwrap().text, "Layer E deleted; 3 layers left.");
        // the rows answer the other questions about a layer as well: the layer to turn off
        b.run(&["layer off"]);
        let row = place(&b, "Q");
        b.c.layer_click(PanelClick::Current, row, &mut b.d, &mut b.v);
        assert!(!b.layer("Q").on);
        assert_eq!(b.current(), "A");
        // with nothing asked a click on a row is what it was: the layer to draw on, or its lamp
        b.c.layer_click(PanelClick::On, row, &mut b.d, &mut b.v);
        b.c.layer_click(PanelClick::Current, row, &mut b.d, &mut b.v);
        assert!(b.layer("Q").on);
        assert_eq!(b.current(), "Q");
        assert_eq!(b.errors().len(), 3);
    }

    #[test]
    fn the_layer_of_an_object_is_made_the_current_one() {
        let mut b = Bench::three();
        // by a point on it, typed after layer set
        assert_eq!(b.answer(&["layer set 25,10"]), ["Object 2 (line) is on layer B.", "Current layer: B. New shapes land on it."]);
        assert_eq!((b.current(), b.c.prompt()), ("B", "Command:"));
        // a point off it means the nearest object, and says how far off that is
        assert_eq!(b.answer(&["layer set 25,18"]), ["Object 3 (line), 2 from 25,18, is on layer C.", "Current layer: C. New shapes land on it."]);
        assert_eq!(b.answer(&["layer set @0,0"]).len(), 2);
        assert_eq!(b.answer(&["layer set 25,20"]), ["Object 3 (line) is on layer C.", "C is the current layer already."]);
        // by a click, after the button or the typed option; the object under the mouse is marked
        b.c.layer_button(LayerButton::ByObject, &mut b.d, &mut b.v);
        assert_eq!(b.c.prompt(), "layer set - name of the layer new shapes are to land on (or click it in the panel, or an object on it):");
        assert_eq!(b.c.layer_button_lit(), Some(LayerButton::ByObject));
        assert_eq!(b.c.marked(Some(Point::new(25.0, 0.2)), &b.d, &b.v), [0]);
        // a click on nothing leaves the question standing
        b.click(25.0, 5.0);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing there.");
        assert_eq!(b.c.layer_button_lit(), Some(LayerButton::ByObject));
        b.click(25.0, 0.2);
        assert_eq!(b.said(b.c.log.len() - 2), ["Object 1 (line) is on layer A.", "Current layer: A. New shapes land on it."]);
        assert_eq!((b.current(), b.c.prompt(), b.c.layer_button_lit()), ("A", "Command:", None));
        assert!(b.c.selection().is_empty(), "the object is read, not selected");
        // an object on a locked layer can be read, as list reads it
        b.run(&["layer lock B", "layer set"]);
        assert_eq!(b.c.marked(Some(Point::new(25.0, 10.2)), &b.d, &b.v), [1]);
        b.click(25.0, 10.2);
        assert_eq!(
            b.said(b.c.log.len() - 2),
            ["Object 2 (line) is on layer B.", "Current layer: B. New shapes land on it, and as it is locked they cannot be selected or changed once drawn."]
        );
        // an object that is not shown is not there to be pointed at
        b.run(&["layer off C", "layer set"]);
        b.click(25.0, 20.0);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing there.");
        b.c.cancel();
        assert_eq!(b.answer(&["layer set 25,20"]), ["Object 2 (line), 10 from 25,20, is on layer B.", "B is the current layer already."]);
        // the panel's rows still answer: the layer clicked
        b.run(&["layer set"]);
        let row = b.d.find_layer("A").unwrap();
        b.c.layer_click(PanelClick::Frozen, row, &mut b.d, &mut b.v);
        assert_eq!((b.current(), b.layer("A").frozen), ("A", false));
        // with nothing drawn that can be seen there is no object to take
        let mut empty = Bench::new();
        assert_eq!(empty.answer(&["layer set 5,5"]), ["Nothing that is drawn can be seen, so there is no object there to take the layer of."]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn put_takes_the_selection_to_a_layer() {
        let mut b = Bench::three();
        assert_eq!(b.answer(&["layer put B"]), ["Nothing is selected. Select the objects first, then type layer put and the name of the layer."]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["select all", ""]);
        assert_eq!(b.answer(&["layer put B"]), ["3 objects put on layer B; 1 of them was on it already."]);
        assert_eq!(b.layers_of(), ["B", "B", "B"]);
        assert_eq!(b.c.selection(), [0, 1, 2]);
        assert_eq!(b.answer(&["layer put b"]), ["The 3 objects selected are on layer B already."]);
        b.run(&["select r 25,10 25,20", ""]);
        assert_eq!(b.answer(&["layer put A"]), ["1 object put on layer A."]);
        assert_eq!(b.layers_of(), ["A", "B", "B"]);
        // onto a layer that is off they stay selected; onto a frozen one they do not
        b.run(&["layer off C"]);
        assert_eq!(b.answer(&["layer put C"]), ["1 object put on layer C. It is off, so they are hidden until layer on C; they are still selected."]);
        assert_eq!(b.c.selection(), [0]);
        // a locked layer takes nothing: what is on it is not to change
        b.run(&["layer on C", "layer lock B"]);
        assert_eq!(b.answer(&["layer put B"]), ["Layer B is locked, so nothing can be put on it. Unlock it first: layer unlock B."]);
        assert_eq!(b.c.selection(), [0]);
        assert_eq!(b.layers_of(), ["C", "B", "B"]);
        assert_eq!(b.c.prompt(), "Command:");
        b.run(&["layer unlock B", "layer put B", "layer freeze C"]);
        assert_eq!(
            b.answer(&["layer put C"]),
            ["1 object put on layer C. It is frozen, so they are out of the drawing until layer thaw C, and no longer selected."]
        );
        assert!(b.c.selection().is_empty());
        assert_eq!(b.layers_of(), ["C", "B", "B"]);
        assert_eq!(b.answer(&["layer put"]).len(), 1);
    }

    #[test]
    fn what_is_on_a_locked_layer_cannot_be_selected() {
        let mut b = Bench::three();
        b.run(&["layer lock B"]);
        // a typed point on it, in select and for an edit that asks what to act on
        assert_eq!(b.answer(&["select 25,10"]), [locked_text(2, "line", "B")]);
        assert_eq!(b.c.prompt(), "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends):");
        b.c.cancel();
        assert_eq!(b.answer(&["move 25,10"]), [locked_text(2, "line", "B")]);
        assert_eq!(b.c.prompt(), "move - select objects: click, drag, or type w, c, all, last, r (Enter when done):");
        assert_eq!(b.answer(&[""]), ["Nothing is selected."]);
        // a click on it, at the empty prompt and in select; the mouse over it marks nothing
        b.pick(25.0, 10.5);
        assert_eq!(b.c.log.last().unwrap().text, locked_text(2, "line", "B"));
        assert!(b.c.marked(Some(Point::new(25.0, 10.5)), &b.d, &b.v).is_empty());
        assert_eq!(b.c.marked(Some(Point::new(25.0, 20.5)), &b.d, &b.v), [2]);
        assert!(b.c.selection().is_empty());
        // a window and a crossing box leave it out and say so
        assert_eq!(
            b.answer(&["select w -1,-1 51,21"]),
            ["Window -1,-1 to 51,21: 2 objects inside, 2 added; 2 in the selection. 1 object on locked layers is left alone."]
        );
        assert_eq!(b.c.selection(), [0, 2]);
        b.run(&["none"]);
        assert_eq!(
            b.answer(&["c 20,5 30,15"]),
            ["Crossing 20,5 to 30,15: nothing that can be selected touches it. 1 object on locked layers is left alone."]
        );
        assert_eq!(b.answer(&["w 20,5 30,15"]), ["Window 20,5 to 30,15: nothing is wholly inside it."]);
        // all leaves it out; last is the locked line only once it is the last
        assert_eq!(
            b.answer(&["all"]),
            ["2 of the 3 objects: 2 added; 2 in the selection. 1 object on locked or frozen layers is left out."]
        );
        b.run(&["none", "last"]);
        assert_eq!(b.c.selection(), [2]);
        b.run(&["none", "", "layer lock C", "layer unlock B"]);
        assert_eq!(b.answer(&["select last"]), [locked_text(3, "line", "C")]);
        // where a locked and an unlocked object are equally near a typed point, the unlocked one is meant
        b.run(&["", "layer set B", "line 25,15 25,25", ""]);
        assert_eq!(b.answer(&["select 25,20"]), ["Object 4 (line) selected; 1 in the selection."]);
        // and within reach of a click an unlocked one is taken before a nearer locked one
        b.run(&["none", ""]);
        b.pick(26.5, 20.2);
        assert_eq!(b.c.selection(), [3]);
    }

    #[test]
    fn locking_or_freezing_a_layer_lets_go_of_what_was_selected_on_it() {
        let mut b = Bench::three();
        b.run(&["select all", ""]);
        assert_eq!(
            b.answer(&["layer lock B"]),
            ["Layer B is locked: its 1 object can be seen and snapped to, but not selected or changed. 1 object of the selection is on it and is no longer selected."]
        );
        assert_eq!(b.c.selection(), [0, 2]);
        assert_eq!(
            b.answer(&["layer freeze C"]),
            ["Layer C is frozen: its 1 object is out of the drawing until it is thawed. 1 object of the selection is on it and is no longer selected."]
        );
        assert_eq!(b.c.selection(), [0]);
        // turning a layer off does not: it is still part of the drawing
        b.run(&["layer set 0", "layer off A"]);
        assert_eq!(b.c.selection(), [0]);
        let before = b.d.entities.clone();
        b.run(&["move 0,0 @0,5"]);
        assert_eq!(b.d.entities[0], Entity::Line { a: Point::new(0.0, 5.0), b: Point::new(50.0, 5.0) });
        assert_eq!(b.d.entities[1..], before[1..]);
        // the Delete key takes what is left selected, and nothing on the locked or the frozen layer
        b.c.delete_key(&mut b.d);
        assert!(b.d.in_step_now());
        assert_eq!(b.d.entities, before[1..]);
        assert_eq!(b.layers_of(), ["B", "C"]);
    }

    /// Every command that changes an object, pointed at one on a locked
    /// layer with a typed point and with a click: refused in the same
    /// words, and the drawing is as it was.
    #[test]
    fn what_is_on_a_locked_layer_cannot_be_changed() {
        let mut b = Bench::new();
        b.run(&["layer new FREE", "", "", "layer new KEPT", "", ""]);
        // objects 1 to 4 can be changed: two lines that cross, a circle and a rectangle
        b.run(&["layer set FREE", "line 0,0 100,0", "", "line 50,-50 50,50", "", "circle 200,0 20", "rectangle 300,0 340,30"]);
        // objects 5 to 8 cannot: the same again, 200 higher
        b.run(&["layer set KEPT", "line 0,200 100,200", "", "line 50,150 50,250", "", "circle 200,200 20", "rectangle 300,200 340,230"]);
        b.run(&["layer lock KEPT", "layer set 0"]);
        let before = b.d.entities.clone();
        let layers = b.layers_of().join(" ");
        b.c.log.clear();

        // (the lines that lead up to pointing, the typed point, the same as a click, the object)
        let cases: [(&[&str], &str, (f64, f64), (usize, &str)); 12] = [
            (&["move"], "20,200", (20.0, 200.5), (5, "line")),
            (&["copy"], "20,200", (20.0, 200.5), (5, "line")),
            (&["delete"], "220,200", (220.0, 200.5), (7, "circle")),
            (&["join"], "20,200", (20.0, 200.5), (5, "line")),
            (&["explode"], "320,200", (320.0, 200.5), (8, "polyline")),
            (&["array"], "220,200", (220.0, 200.5), (7, "circle")),
            (&["trim 50,-50", ""], "20,200", (20.0, 200.5), (5, "line")),
            (&["extend 50,-50", ""], "20,200", (20.0, 200.5), (5, "line")),
            (&["offset 5"], "220,200", (220.0, 200.5), (7, "circle")),
            (&["fillet 5"], "20,200", (20.0, 200.5), (5, "line")),
            (&["chamfer 5 5"], "50,160", (50.5, 160.0), (6, "line")),
            (&["break"], "220,200", (220.0, 200.5), (7, "circle")),
        ];
        for (lead, typed, (x, y), (number, kind)) in cases {
            for by_click in [false, true] {
                b.run(&["select none", ""]);
                b.run(lead);
                let prompt = b.c.prompt();
                let from = b.c.log.len();
                if by_click && b.c.picks() {
                    b.pick(x, y);
                } else if by_click {
                    b.click(x, y);
                } else {
                    b.run(&[typed]);
                }
                assert_eq!(b.said(from), [locked_text(number, kind, "KEPT")], "{lead:?}, click: {by_click}");
                assert_eq!(b.c.prompt(), prompt, "{lead:?} goes on asking");
                // on to the end of the command, giving it whatever it asks for next
                b.run(&["", "", ""]);
                b.c.cancel();
                assert_eq!(b.d.entities, before, "{lead:?}, click: {by_click}");
                assert_eq!(b.layers_of().join(" "), layers);
            }
        }
        // the second object of a fillet, and of a chamfer
        for lead in ["fillet 5 20,0", "chamfer 5 5 20,0"] {
            let from = b.c.log.len();
            b.run(&[lead, "50,160"]);
            assert_eq!(b.said(from), [locked_text(6, "line", "KEPT")]);
            b.c.cancel();
            assert_eq!(b.d.entities, before);
        }
        // nothing is shown as about to change either: no piece marked or dashed over a locked object
        b.run(&["trim 50,-50", ""]);
        assert!(b.c.piece(Point::new(20.0, 0.5), &b.d, &b.v).is_some());
        b.run(&["", "select none", "", "trim 50,150", ""]);
        assert_eq!(b.c.selection(), [] as [usize; 0], "a locked object is no boundary either");
        b.c.cancel();
        // unlocked, the same answers change it
        b.run(&["layer unlock KEPT", "fillet 5 20,200 50,220", ""]);
        assert_ne!(b.d.entities, before);
        assert_eq!(b.d.entities.len(), 9);
        assert_eq!(b.layers_of()[8], "KEPT", "the arc between two objects of one layer is on that layer");
    }

    #[test]
    fn layers_that_are_off_or_frozen_take_no_part_in_pointing() {
        let mut b = Bench::three();
        b.run(&["layer off B"]);
        // a typed point takes the nearest object that is seen
        assert_eq!(b.answer(&["select 25,11"]), ["Object 3 (line), 9 from 25,11, selected; 1 in the selection."]);
        b.run(&["none"]);
        // a click on it finds nothing, and a box does not take it
        b.pick(25.0, 10.2);
        assert_eq!(b.c.log.last().unwrap().text, "Nothing there.");
        assert_eq!(b.answer(&["c 20,5 30,15"]), ["Crossing 20,5 to 30,15: nothing touches it."]);
        // all does, and says that some of it cannot be seen
        assert_eq!(
            b.answer(&["all"]),
            ["All 3 objects: 3 added; 3 in the selection. 1 of them is on layers that are off, and cannot be seen."]
        );
        b.run(&["none", ""]);
        // frozen, it is left out of all as well
        b.run(&["layer freeze B"]);
        assert_eq!(
            b.answer(&["select all"]),
            ["2 of the 3 objects: 2 added; 2 in the selection. 1 object on locked or frozen layers is left out."]
        );
        b.run(&["none", ""]);
        // last is the last that is seen
        b.run(&["layer set 0", "layer freeze C"]);
        assert_eq!(b.answer(&["select last"]), ["Object 1 (line) selected; 1 in the selection."]);
        b.run(&["none", ""]);
        assert_eq!(b.answer(&["list last"])[0], "object 1 of 3, on layer A: line from 0,0 to 50,0   length 50   angle 0\u{b0}   delta 50,0");
        b.run(&["", "layer off A"]);
        assert_eq!(b.answer(&["list last"]), ["Nothing that is drawn can be seen: every object is on a layer that is off or frozen."]);
        assert_eq!(b.answer(&["", "select last"]), ["Nothing that is drawn can be seen: every object is on a layer that is off or frozen."]);
        assert_eq!(b.answer(&["12,3"]), ["Nothing is drawn yet."]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
    }

    #[test]
    fn snaps_reach_locked_layers_but_not_hidden_ones() {
        let mut b = Bench::three();
        b.run(&["layer lock A", "layer set C"]);
        // typed: the end of the locked line at 0,0, and its middle
        assert_eq!(b.answer(&["line end 1,1"]), ["  end at 0,0"]);
        b.c.cancel();
        assert_eq!(b.answer(&["line 100,100 mid 20,1"]), ["  mid at 25,0"]);
        b.run(&[""]);
        // clicked: the same end, from two units off
        b.run(&["line"]);
        b.click(1.0, 1.0);
        assert_eq!(b.c.log.last().unwrap().text, "line - first point: end 0,0");
        b.c.cancel();
        // off or frozen, the line gives no snap: the end found is that of the next one up
        for hide in ["layer off A", "layer freeze A"] {
            b.run(&[hide]);
            assert_eq!(b.answer(&["line end 1,1"]), ["  end at 0,10"]);
            b.c.cancel();
            b.run(&["line"]);
            b.click(1.0, 1.0);
            assert_eq!(b.c.log.last().unwrap().text, "line - first point: 1,1");
            b.c.cancel();
            b.run(&["layer on A", "layer thaw A"]);
        }
    }

    #[test]
    fn zoom_extents_counts_layers_that_are_off_but_not_frozen_ones() {
        let mut b = Bench::three();
        b.run(&["layer set 0", "layer set C", "circle 500,500 10", "layer set A"]);
        let fit = |b: &mut Bench| {
            b.run(&["zoom e"]);
            (b.v.center, b.v.scale)
        };
        let all = fit(&mut b);
        b.run(&["layer off C"]);
        assert_eq!(fit(&mut b), all, "a layer that is off is still part of the drawing");
        b.run(&["layer freeze C"]);
        let without = fit(&mut b);
        assert_eq!(without.0, Point::new(25.0, 5.0));
        assert_ne!(without, all);
        b.run(&["layer freeze B", "layer freeze 0"]);
        assert_eq!(fit(&mut b).0, Point::new(25.0, 0.0));
    }

    #[test]
    fn what_an_edit_makes_is_on_the_layer_of_what_it_was_made_from() {
        let mut b = Bench::three();
        // the current layer is 0 throughout, and nothing lands on it
        b.run(&["layer set 0"]);
        // copy and array: each copy on the layer of its original
        b.run(&["select all", "", "copy 0,0 @100,0"]);
        assert_eq!(b.layers_of(), ["A", "B", "C", "A", "B", "C"]);
        b.run(&["array r 2 2 100 200"]);
        assert_eq!(b.layers_of()[6..], ["A", "B", "C", "A", "B", "C", "A", "B", "C"]);
        b.run(&["array p 500,500 3 360 y"]);
        assert_eq!(b.layers_of()[15..], ["A", "B", "C", "A", "B", "C"]);
        b.run(&["select none", ""]);
        let count = b.d.entities.len();
        // offset: the copy on the layer of the object
        b.run(&["offset 2 25,10 25,13", ""]);
        assert_eq!(b.layers_of()[count..], ["B"]);
        // trim: the piece beyond the gap; break: the piece beyond the break
        b.run(&["layer set C", "line 10,-5 10,25", "", "line 40,-5 40,25", "", "layer set 0"]);
        b.run(&["select w 9,-6 41,26", "", "trim 25,10", ""]);
        assert_eq!(b.layers_of()[count + 3..], ["B"]);
        b.run(&["select none", "", "break 25,0 20,0", "30,0", ""]);
        assert_eq!(b.layers_of()[count + 4..], ["A"]);
        // explode: every side; join: the layer of the first of them
        b.run(&["layer set B", "rectangle 0,100 20,120", "layer set 0", "select last", "", "explode"]);
        assert_eq!(b.layers_of()[count + 5..], ["B", "B", "B", "B"]);
        b.run(&["join"]);
        assert_eq!(b.layers_of()[count + 5..], ["B"]);
        b.run(&["select none", ""]);
        // fillet: between two objects of one layer on that layer, between two layers on the current one
        b.run(&["layer set C", "line 0,200 40,200", "", "line 0,200 0,240", "", "layer set A", "line 100,200 140,200", ""]);
        b.run(&["layer set B", "line 100,200 100,240", "", "layer set 0"]);
        b.run(&["fillet 5 20,200 0,220 120,200 100,220", ""]);
        assert_eq!(b.layers_of()[count + 6..], ["C", "C", "A", "B", "C", "0"]);
        assert!(b.errors().is_empty(), "{:?}", b.errors());
        assert_eq!(b.d.count_on(0), 1);
    }

    #[test]
    fn list_names_the_layer_once_there_are_layers() {
        let mut b = Bench::new();
        b.run(&["line 0,0 50,0", ""]);
        assert_eq!(b.answer(&["list last"]), ["object 1 of 1: line from 0,0 to 50,0   length 50   angle 0\u{b0}   delta 50,0"]);
        b.run(&["", "layer new A", "", ""]);
        assert_eq!(b.answer(&["list last"]), ["object 1 of 1, on layer 0: line from 0,0 to 50,0   length 50   angle 0\u{b0}   delta 50,0"]);
        b.run(&["", "select last", "", "layer put A", "layer lock A"]);
        assert_eq!(
            b.answer(&["list last"]),
            ["object 1 of 1, on layer A, which is locked: line from 0,0 to 50,0   length 50   angle 0\u{b0}   delta 50,0"]
        );
        // a polyline's listing has more lines; only the first is headed
        b.run(&["", "rectangle 0,10 20,30"]);
        let lines = b.answer(&["list last"]);
        assert!(lines[0].starts_with("object 2 of 2, on layer 0: polyline, closed"), "{lines:?}");
        assert!(lines[1..].iter().all(|line| !line.contains("layer")), "{lines:?}");
        // list reads a locked object by a click too, and marks it
        b.click(25.0, 0.5);
        assert!(b.c.log.last().unwrap().text.starts_with("object 1 of 2, on layer A, which is locked:"));
        assert_eq!(b.c.marked(Some(Point::new(25.0, 0.5)), &b.d, &b.v), [0, 0]);
    }

    #[test]
    fn a_click_in_the_panel_is_the_line_it_stands_for() {
        let mut b = Bench::three();
        let place = |b: &Bench, name: &str| b.d.find_layer(name).unwrap();
        let click = |b: &mut Bench, what: PanelClick, name: &str| {
            let from = b.c.log.len();
            let at = place(b, name);
            b.c.layer_click(what, at, &mut b.d, &mut b.v);
            b.c.log[from..].iter().map(|l| l.text.clone()).collect::<Vec<_>>()
        };
        assert_eq!(click(&mut b, PanelClick::Current, "B"), ["Command: layer set B", "Current layer: B. New shapes land on it."]);
        assert_eq!(b.current(), "B");
        assert_eq!(click(&mut b, PanelClick::On, "C"), ["Command: layer off C", "Layer C is off: its 1 object is hidden."]);
        assert_eq!(click(&mut b, PanelClick::On, "C"), ["Command: layer on C", "Layer C is on: its 1 object is shown."]);
        assert_eq!(click(&mut b, PanelClick::Frozen, "C")[0], "Command: layer freeze C");
        assert_eq!(click(&mut b, PanelClick::Frozen, "C")[0], "Command: layer thaw C");
        assert_eq!(click(&mut b, PanelClick::Locked, "C")[0], "Command: layer lock C");
        assert_eq!(click(&mut b, PanelClick::Locked, "C")[0], "Command: layer unlock C");
        assert_eq!(b.layer("C").state(), "on");
        assert_eq!(b.c.prompt(), "Command:");
        // what cannot be done is refused as it is when typed
        assert_eq!(click(&mut b, PanelClick::On, "B")[1], "B is the current layer, the one new shapes land on, so it cannot be turned off. Make another layer the current one first: layer set and its name.");
        // a command that was running is ended first, with what it has drawn left in place
        b.run(&["line 0,50 10,50"]);
        assert_eq!(
            click(&mut b, PanelClick::Current, "A"),
            ["*Cancel*", "Command: layer set A", "Current layer: A. New shapes land on it."]
        );
        assert_eq!((b.c.prompt(), b.d.entities.len()), ("Command:", 4));
        // even one that would take the words for something else
        b.run(&["snapshot"]);
        click(&mut b, PanelClick::Locked, "C");
        assert_eq!((b.c.prompt(), b.layer("C").locked), ("Command:", true));
        // a row that is not there
        b.c.layer_click(PanelClick::Current, 9, &mut b.d, &mut b.v);
        assert_eq!(b.current(), "A");
    }

    #[test]
    fn the_panel_is_shown_when_there_are_layers_or_when_told() {
        let mut b = Bench::new();
        assert!(!b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["layer panel on"]), ["Layer panel on."]);
        assert!(b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["layer panel auto"]), ["Layer panel auto: it is shown when the drawing has a layer besides 0."]);
        assert!(!b.c.panel_shown(&b.d));
        b.run(&["layer new A", "", ""]);
        assert!(b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["layer panel off"]), ["Layer panel off. The status bar still names the current layer."]);
        assert!(!b.c.panel_shown(&b.d));
        assert_eq!(b.answer(&["layer panel sideways"]), ["\"sideways\" is not on, off or auto."]);
        assert_eq!(b.c.prompt(), "layer panel - on, off, or auto to show it when there is a layer besides 0:");
        b.run(&["auto", "layer delete A"]);
        assert!(!b.c.panel_shown(&b.d));
    }

    #[test]
    fn a_word_after_an_option_on_its_line_is_the_name_of_a_layer_whatever_else_it_could_be() {
        // hatch, text and line are commands; none of them is a layer here
        let mut b = Bench::three();
        let layers = "The layers are: 0, A, B, C.";
        for (line, word) in [("layer set HATCH", "HATCH"), ("layer delete hatch", "hatch"), ("layer off TEXT", "TEXT"), ("la s line", "line")] {
            assert_eq!(b.answer(&[line]), [format!("\"{word}\" is not the name of a layer. {layers}")], "{line}");
            // the question stands, and nothing was started in its place
            assert!(b.c.prompt().starts_with("layer "), "{line}: {}", b.c.prompt());
            b.c.cancel();
        }
        // after a layer that has objects, the next word is the layer they go on
        assert_eq!(b.answer(&["layer delete B HATCH"]), [format!("\"HATCH\" is not the name of a layer for the objects to go on. {layers}")]);
        b.c.cancel();
        assert_eq!(b.layers_of(), ["A", "B", "C"]);
        // typed by itself where a name is asked for, the name of a command starts the command
        b.run(&["layer set", "hatch"]);
        assert_eq!(b.c.prompt(), "hatch - a point inside the area to rule with lines (or angle, spacing, solid, undo):");
        b.c.cancel();
        // and a layer of that name is a layer, on the line and by itself
        assert_eq!(b.answer(&["layer new HATCH"]).len(), 1);
        assert_eq!(b.answer(&["layer set HATCH"]), ["Current layer: HATCH. New shapes land on it."]);
        assert_eq!(b.answer(&["layer set", "a"]), ["Current layer: A. New shapes land on it."]);
        assert_eq!(b.answer(&["layer set", "hatch"]), ["Current layer: HATCH. New shapes land on it."]);
        // after a layer with nothing on it, which needs no other, a command goes on the same line
        b.run(&["layer set A", "layer new EMPTY", "layer delete EMPTY line"]);
        assert_eq!(b.c.prompt(), "line - first point:");
        assert!(b.d.find_layer("EMPTY").is_none());
    }
}
