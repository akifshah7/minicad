//! Properties: the colour, lineweight and line type an object is drawn with,
//! which it takes from its layer unless it has one of its own, the scale
//! of its line type, and what a selection has of each of them in common.

use crate::drawing::Drawing;
use crate::geom::fmt_exact;
use crate::layer;
use crate::linetype::{self, LineType};
use crate::lineweight::Lineweight;

/// The word for a colour, a lineweight or a line type that is the layer's.
pub const BYLAYER: &str = "bylayer";
/// What a selection has of a property when its objects differ in it.
pub const VARIES: &str = "varies";

/// What an object has of its own in place of what its layer gives it;
/// `None` where it takes the layer's.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Own {
    /// 0xRRGGBB.
    pub color: Option<u32>,
    pub weight: Option<Lineweight>,
    pub line_type: Option<LineType>,
    /// How many times the size the drawing's line type scale gives them
    /// the dashes of this object are. This is not a layer's to give:
    /// `None` is 1, the drawing's scale as it is.
    pub scale: Option<f64>,
}

impl Own {
    /// The line type scale of the object: 1 unless it has one of its own.
    pub fn scale(self) -> f64 {
        self.scale.unwrap_or(1.0)
    }

    /// The same with `scale` as its line type scale; 1 is none of its own.
    pub fn scaled(self, scale: f64) -> Own {
        Own { scale: Some(scale).filter(|scale| *scale != 1.0), ..self }
    }

    /// What this and `other` both have of their own, the same: what a
    /// piece made between two objects takes from them.
    pub fn shared_with(self, other: Own) -> Own {
        Own {
            color: self.color.filter(|_| self.color == other.color),
            weight: self.weight.filter(|_| self.weight == other.weight),
            line_type: self.line_type.filter(|_| self.line_type == other.line_type),
            scale: self.scale.filter(|_| self.scale == other.scale),
        }
    }

    /// Whether anything is its own.
    pub fn any(self) -> bool {
        self != Own::default()
    }

    /// What it has of its own, as `list` says it: `color red`, `lineweight
    /// 0.50 mm and line type hidden`, `line type scale 0.5`. Empty if
    /// nothing is.
    pub fn text(self) -> String {
        let mut parts = Vec::new();
        if let Some(rgb) = self.color {
            parts.push(format!("color {}", layer::color_name(rgb)));
        }
        if let Some(weight) = self.weight {
            parts.push(format!("lineweight {}", weight.text()));
        }
        if let Some(kind) = self.line_type {
            parts.push(format!("line type {}", kind.name()));
        }
        if let Some(scale) = self.scale {
            parts.push(format!("line type scale {}", fmt_exact(scale)));
        }
        match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => parts.concat(),
        }
    }
}

/// How an object is drawn, once its own and its layer's are put together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub color: u32,
    pub weight: Lineweight,
    pub line_type: LineType,
    /// How many times the size the pattern of the line type has its dashes
    /// are, in drawing units: the line type scale of the drawing times the
    /// object's own.
    pub scale: f64,
}

/// One of the five things the properties of an object are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    Layer,
    Color,
    Type,
    Weight,
    /// The line type scale of the object itself.
    Scale,
}

impl Prop {
    pub const ALL: [Prop; 5] = [Prop::Layer, Prop::Color, Prop::Type, Prop::Weight, Prop::Scale];

    /// The word it is typed and listed with.
    pub fn name(self) -> &'static str {
        match self {
            Prop::Layer => "layer",
            Prop::Color => "color",
            Prop::Type => "type",
            Prop::Weight => "lineweight",
            Prop::Scale => "scale",
        }
    }

    /// The one a typed word names: its name, or one of the short forms.
    pub fn named(word: &str) -> Option<Prop> {
        Some(match word.to_ascii_lowercase().as_str() {
            "layer" | "la" | "l" => Prop::Layer,
            "color" | "colour" | "c" => Prop::Color,
            "type" | "linetype" | "lt" | "t" => Prop::Type,
            "lineweight" | "lweight" | "lw" | "weight" | "width" | "w" => Prop::Weight,
            "scale" | "sc" | "s" => Prop::Scale,
            _ => return None,
        })
    }

    /// What it is called in the panel.
    pub fn label(self) -> &'static str {
        match self {
            Prop::Layer => "Layer",
            Prop::Color => "Color",
            Prop::Type => "Type",
            Prop::Weight => "Weight",
            Prop::Scale => "Scale",
        }
    }
}

/// What the objects of a selection have of one thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shared<T> {
    /// There are no objects.
    Nothing,
    /// All the same.
    All(T),
    Varies,
}

impl<T: PartialEq + Copy> Shared<T> {
    fn of(values: impl Iterator<Item = T>) -> Shared<T> {
        let mut shared = Shared::Nothing;
        for value in values {
            shared = match shared {
                Shared::Nothing => Shared::All(value),
                Shared::All(first) if first == value => shared,
                _ => return Shared::Varies,
            };
        }
        shared
    }

    pub fn all(self) -> Option<T> {
        match self {
            Shared::All(value) => Some(value),
            _ => None,
        }
    }

    fn map<U>(self, to: impl Fn(T) -> U) -> Shared<U> {
        match self {
            Shared::Nothing => Shared::Nothing,
            Shared::All(value) => Shared::All(to(value)),
            Shared::Varies => Shared::Varies,
        }
    }
}

/// What a selection has in common: for the layer, and for each of colour,
/// lineweight and line type, the one value all its objects have (`None` in it
/// meaning each takes its layer's), or that they differ; and the same for
/// the line type scale of the objects themselves. `look` is how
/// they are in fact drawn, which can be all the same where the layers
/// differ, and can differ where every object takes its layer's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub count: usize,
    /// By its place in the drawing's list.
    pub layer: Shared<usize>,
    pub color: Shared<Option<u32>>,
    pub weight: Shared<Option<Lineweight>>,
    pub line_type: Shared<Option<LineType>>,
    /// 1 for an object that has none of its own.
    pub scale: Shared<f64>,
    pub look_color: Shared<u32>,
    pub look_weight: Shared<Lineweight>,
    pub look_type: Shared<LineType>,
}

impl Summary {
    /// Of the objects at the places in `selection` that the drawing has.
    pub fn of(drawing: &Drawing, selection: &[usize]) -> Summary {
        let chosen = || selection.iter().copied().filter(|&i| i < drawing.entities.len());
        Summary {
            count: chosen().count(),
            layer: Shared::of(chosen().map(|i| drawing.layer_of(i))),
            color: Shared::of(chosen().map(|i| drawing.own(i).color)),
            weight: Shared::of(chosen().map(|i| drawing.own(i).weight)),
            line_type: Shared::of(chosen().map(|i| drawing.own(i).line_type)),
            scale: Shared::of(chosen().map(|i| drawing.own(i).scale())),
            look_color: Shared::of(chosen().map(|i| drawing.look(i).color)),
            look_weight: Shared::of(chosen().map(|i| drawing.look(i).weight)),
            look_type: Shared::of(chosen().map(|i| drawing.look(i).line_type)),
        }
    }

    /// What the selection has of `prop`, in a word: the name of the layer,
    /// `red`, `#ff8000`, `hidden`, `0.50 mm`, `bylayer`, `varies`; nothing for
    /// no selection. A line type scale is always a number or `varies`.
    pub fn value(&self, prop: Prop, drawing: &Drawing) -> String {
        fn word<T>(shared: Shared<Option<T>>, text: impl Fn(T) -> String) -> String {
            match shared {
                Shared::Nothing => String::new(),
                Shared::Varies => VARIES.to_string(),
                Shared::All(None) => BYLAYER.to_string(),
                Shared::All(Some(value)) => text(value),
            }
        }
        match prop {
            Prop::Layer => match self.layer {
                Shared::Nothing => String::new(),
                Shared::Varies => VARIES.to_string(),
                Shared::All(place) => drawing.layers[place].name.clone(),
            },
            Prop::Color => word(self.color, layer::color_name),
            Prop::Type => word(self.line_type, |kind| kind.name().to_string()),
            Prop::Weight => word(self.weight, Lineweight::text),
            Prop::Scale => word(self.scale.map(Some), fmt_exact),
        }
    }

    /// For a property every object takes from its layer: what the layers
    /// give, when they all give the same. `gray`, `hidden`, `0.25 mm`.
    pub fn from_layer(&self, prop: Prop) -> Option<String> {
        match prop {
            Prop::Layer | Prop::Scale => None,
            Prop::Color => self.color.all().filter(Option::is_none).and(self.look_color.all()).map(layer::color_name),
            Prop::Type => self.line_type.all().filter(Option::is_none).and(self.look_type.all()).map(|kind| kind.name().to_string()),
            Prop::Weight => self.weight.all().filter(Option::is_none).and(self.look_weight.all()).map(Lineweight::text),
        }
    }
}

/// A colour, a lineweight or a line type as it is typed: `bylayer` for the
/// layer's, anything else the value itself.
pub fn by_layer(word: &str) -> bool {
    word.eq_ignore_ascii_case(BYLAYER)
}

/// The word a step from `now` lands on in the list `choices`: the next
/// one with `forward`, the one before without, round the ends. From a
/// word that is not in the list (`varies`, a colour by number) a step
/// forward lands on the first and a step back on the last.
pub fn step<'a>(choices: &'a [String], now: &str, forward: bool) -> Option<&'a str> {
    let count = choices.len();
    let next = match (choices.iter().position(|choice| choice.eq_ignore_ascii_case(now)), forward) {
        (Some(at), true) => (at + 1) % count.max(1),
        (Some(at), false) => (at + count - 1) % count.max(1),
        (None, true) => 0,
        (None, false) => count.saturating_sub(1),
    };
    choices.get(next).map(String::as_str)
}

/// The line type scale a step from `now` lands on: twice as much with
/// `forward`, half as much without, and 1 from a selection whose objects
/// differ. `None` where that would be more or less than a scale can be.
pub fn step_scale(now: Shared<f64>, forward: bool) -> Option<f64> {
    let next = match now {
        Shared::Nothing => return None,
        Shared::Varies => 1.0,
        Shared::All(scale) => scale * if forward { 2.0 } else { 0.5 },
    };
    linetype::scale_allowed(next).then_some(next)
}

/// The words a step through `prop` goes round, in order. For the layer:
/// the layers an object can be put on and still be seen and selected,
/// which leaves out those that are off, frozen or locked. For a
/// lineweight: `bylayer` and the list, lightest first, as they are typed. None for a line type scale,
/// which is not one of a list: `step_scale` is a step of that.
pub fn choices(prop: Prop, drawing: &Drawing) -> Vec<String> {
    let after_bylayer = |rest: Vec<String>| std::iter::once(BYLAYER.to_string()).chain(rest).collect();
    match prop {
        Prop::Layer => drawing.layers.iter().filter(|l| l.seen() && !l.locked).map(|l| l.name.clone()).collect(),
        Prop::Color => after_bylayer(layer::COLORS.iter().map(|(name, _)| name.to_string()).collect()),
        Prop::Type => after_bylayer(linetype::TYPES.iter().map(|(name, _)| name.to_string()).collect()),
        Prop::Weight => after_bylayer(Lineweight::all().map(Lineweight::word).collect()),
        Prop::Scale => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Entity;
    use crate::geom::Point;
    use crate::layer::Layer;
    use crate::lineweight::lw;

    fn line(y: f64) -> Entity {
        Entity::Line { a: Point::new(0.0, y), b: Point::new(10.0, y) }
    }

    /// Layers 0, A (red, 0.50 mm, hidden) and B (red, 0.25 mm), with objects
    /// 0 and 1 on A, 2 on B and 3 on 0.
    fn drawing() -> Drawing {
        let mut d = Drawing::default();
        d.layers.push(Layer { color: 0xff5050, weight: lw(0.5), line_type: LineType::Hidden, ..Layer::new("A") });
        d.layers.push(Layer { color: 0xff5050, ..Layer::new("B") });
        for (nth, layer) in [1, 1, 2, 0].into_iter().enumerate() {
            d.add_on(line(nth as f64), layer);
        }
        d
    }

    #[test]
    fn an_object_is_drawn_with_its_own_where_it_has_one_and_its_layers_where_not() {
        let mut d = drawing();
        assert_eq!(d.look(0), Look { color: 0xff5050, weight: lw(0.5), line_type: LineType::Hidden, scale: 1.0 });
        assert_eq!(d.own(0), Own::default());
        assert!(!d.own(0).any());
        d.set_own(0, Own { color: Some(0x4cd964), ..Own::default() });
        assert_eq!(d.look(0), Look { color: 0x4cd964, weight: lw(0.5), line_type: LineType::Hidden, scale: 1.0 });
        d.set_own(0, Own { weight: Some(lw(1.2)), line_type: Some(LineType::Continuous), ..d.own(0) });
        assert_eq!(d.look(0), Look { color: 0x4cd964, weight: lw(1.2), line_type: LineType::Continuous, scale: 1.0 });
        assert!(d.own(0).any());
        // the layer changes under it: what is its own stays, the rest follows
        d.layers[1].color = 0x5a8cff;
        d.layers[1].weight = lw(0.7);
        assert_eq!(d.look(0).color, 0x4cd964);
        assert_eq!((d.look(1).color, d.look(1).weight), (0x5a8cff, lw(0.7)));
        // on another layer it keeps what is its own
        d.put_on(0, 2);
        assert_eq!(d.look(0), Look { color: 0x4cd964, weight: lw(1.2), line_type: LineType::Continuous, scale: 1.0 });
        // and set back, it is the layer's again
        d.set_own(0, Own::default());
        assert_eq!(d.look(0), Look { color: 0xff5050, weight: lw(0.25), line_type: LineType::Continuous, scale: 1.0 });
        // an object past the end has nothing, and setting it does nothing
        d.set_own(9, Own { color: Some(1), ..Own::default() });
        assert_eq!(d.own(9), Own::default());
    }

    #[test]
    fn what_is_an_objects_own_goes_where_the_object_goes() {
        let mut d = drawing();
        let red = Own { color: Some(0xff5050), ..Own::default() };
        let wide = Own { weight: Some(lw(1.0)), ..Own::default() };
        d.set_own(1, red);
        d.set_own(3, wide);
        // made from an object: filed as it is
        d.add_like(line(9.0), 1);
        assert_eq!(d.filed(4), (1, red));
        d.add_filed(line(10.0), d.filed(3));
        assert_eq!(d.filed(5), (0, wide));
        // new: nothing of its own
        d.add(line(11.0));
        assert_eq!(d.own(6), Own::default());
        // taken out of the middle, the rest keep theirs
        d.remove_all(&[0, 2]);
        assert_eq!([d.own(0), d.own(1), d.own(2), d.own(3), d.own(4)], [red, wide, red, wide, Own::default()]);
        assert_eq!(d.pop(), Some(line(11.0)));
        d.add(line(12.0));
        assert_eq!(d.own(4), Own::default(), "what was popped leaves nothing behind for the next");
        assert!(d.in_step_now());
        // pushed straight onto the list, an entity has nothing of its own
        d.entities.push(line(13.0));
        assert_eq!(d.own(5), Own::default());
        d.set_own(5, red);
        assert_eq!(d.own(5), red);
        assert!(d.in_step_now());
    }

    #[test]
    fn two_objects_share_what_both_have_the_same() {
        let a = Own { color: Some(1), weight: Some(lw(0.5)), line_type: Some(LineType::Hidden), scale: Some(0.5) };
        let b = Own { color: Some(1), weight: Some(lw(0.7)), line_type: None, scale: Some(2.0) };
        assert_eq!(a.shared_with(b), Own { color: Some(1), weight: None, line_type: None, scale: None });
        assert_eq!(a.shared_with(a), a);
        assert_eq!(a.shared_with(Own::default()), Own::default());
        assert_eq!(a.text(), "color #000001, lineweight 0.50 mm, line type hidden and line type scale 0.5");
        assert_eq!(b.text(), "color #000001, lineweight 0.70 mm and line type scale 2");
        assert_eq!(Own { scale: None, ..b }.text(), "color #000001 and lineweight 0.70 mm");
        // a scale of 1 is none of its own
        assert_eq!((a.scale(), Own::default().scale()), (0.5, 1.0));
        assert_eq!((a.scaled(1.0).scale, a.scaled(3.0).scale, a.scaled(1.0).color), (None, Some(3.0), Some(1)));
        assert_eq!(a.shared_with(a.scaled(2.0)).scale, None);
        assert_eq!(Own { line_type: Some(LineType::Center), ..Own::default() }.text(), "line type center");
        assert_eq!(Own::default().text(), "");
    }

    #[test]
    fn a_selection_has_one_value_or_varies() {
        let mut d = drawing();
        let none = Summary::of(&d, &[]);
        assert_eq!((none.count, none.layer, none.color), (0, Shared::Nothing, Shared::Nothing));
        assert!(Prop::ALL.iter().all(|prop| none.value(*prop, &d).is_empty() && none.from_layer(*prop).is_none()));
        // one object: all its layer's
        let one = Summary::of(&d, &[0]);
        assert_eq!(Prop::ALL.map(|prop| one.value(prop, &d)), ["A", "bylayer", "bylayer", "bylayer", "1"]);
        assert_eq!(Prop::ALL.map(|prop| one.from_layer(prop)), [None, Some("red".into()), Some("hidden".into()), Some("0.50 mm".into()), None]);
        // two layers: the layer varies; each object takes its layer's colour, and the two
        // layers have the same one; their lineweights and line types are not the same
        let two = Summary::of(&d, &[0, 2]);
        assert_eq!(Prop::ALL.map(|prop| two.value(prop, &d)), ["varies", "bylayer", "bylayer", "bylayer", "1"]);
        assert_eq!(Prop::ALL.map(|prop| two.from_layer(prop)), [None, Some("red".into()), None, None, None]);
        // one of them with a colour and a lineweight of its own
        d.set_own(2, Own { color: Some(0xffe04a), weight: Some(lw(0.6)), ..Own::default() });
        let two = Summary::of(&d, &[0, 2]);
        assert_eq!(Prop::ALL.map(|prop| two.value(prop, &d)), ["varies", "varies", "bylayer", "varies", "1"]);
        assert_eq!(two.from_layer(Prop::Color), None);
        let own = Summary::of(&d, &[2]);
        assert_eq!(Prop::ALL.map(|prop| own.value(prop, &d)), ["B", "yellow", "bylayer", "0.60 mm", "1"]);
        assert_eq!(Prop::ALL.map(|prop| own.from_layer(prop)), [None, None, Some("continuous".into()), None, None]);
        // both with the same of their own
        d.set_own(0, Own { color: Some(0xffe04a), line_type: Some(LineType::Center), ..Own::default() });
        let two = Summary::of(&d, &[2, 0]);
        assert_eq!(Prop::ALL.map(|prop| two.value(prop, &d)), ["varies", "yellow", "varies", "varies", "1"]);
        // a line type scale of its own on one: the scale varies; the same on both: that scale
        d.set_own(0, d.own(0).scaled(0.5));
        assert_eq!(Summary::of(&d, &[2, 0]).value(Prop::Scale, &d), "varies");
        d.set_own(2, d.own(2).scaled(0.5));
        let two = Summary::of(&d, &[2, 0]);
        assert_eq!((two.value(Prop::Scale, &d), two.scale, two.from_layer(Prop::Scale)), ("0.5".to_string(), Shared::All(0.5), None));
        // drawn at the drawing's scale times its own
        d.ltscale = 4.0;
        assert_eq!((d.look(0).scale, d.look(1).scale), (2.0, 4.0));
        // a colour with no name; places the drawing does not have are passed over
        d.set_own(3, Own { color: Some(0xff8000), ..Own::default() });
        let odd = Summary::of(&d, &[3, 17]);
        assert_eq!((odd.count, odd.value(Prop::Color, &d), odd.value(Prop::Layer, &d)), (1, "#ff8000".to_string(), "0".to_string()));
    }

    #[test]
    fn a_step_goes_round_the_choices() {
        let d = drawing();
        let colors = choices(Prop::Color, &d);
        assert_eq!(colors.join(" "), "bylayer white red yellow green cyan blue magenta orange gray");
        assert_eq!(step(&colors, "bylayer", true), Some("white"));
        assert_eq!(step(&colors, "Red", true), Some("yellow"));
        assert_eq!(step(&colors, "gray", true), Some("bylayer"));
        assert_eq!(step(&colors, "bylayer", false), Some("gray"));
        assert_eq!(step(&colors, "white", false), Some("bylayer"));
        // from what is not in the list: the first, or the last
        assert_eq!(step(&colors, "varies", true), Some("bylayer"));
        assert_eq!(step(&colors, "#ff8000", false), Some("gray"));
        assert_eq!(choices(Prop::Type, &d).join(" "), "bylayer continuous hidden center");
        assert_eq!(
            choices(Prop::Weight, &d).join(" "),
            "bylayer 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11"
        );
        // layers: those an object can go on and still be seen and selected
        let mut d = d;
        assert_eq!(choices(Prop::Layer, &d).join(" "), "0 A B");
        d.layers[1].locked = true;
        assert_eq!(choices(Prop::Layer, &d).join(" "), "0 B");
        d.layers[2].on = false;
        d.layers[1].locked = false;
        d.layers[1].frozen = true;
        assert_eq!(choices(Prop::Layer, &d).join(" "), "0");
        assert_eq!(step(&choices(Prop::Layer, &d), "0", true), Some("0"));
        assert_eq!(step(&[], "0", true), None);
        // a line type scale is not one of a list: a step doubles or halves it
        assert!(choices(Prop::Scale, &d).is_empty());
        assert_eq!([step_scale(Shared::All(1.0), true), step_scale(Shared::All(1.0), false)], [Some(2.0), Some(0.5)]);
        assert_eq!([step_scale(Shared::All(0.75), true), step_scale(Shared::Varies, true), step_scale(Shared::Varies, false)], [Some(1.5), Some(1.0), Some(1.0)]);
        assert_eq!([step_scale(Shared::Nothing, true), step_scale(Shared::All(1e6), true), step_scale(Shared::All(1e-6), false)], [None; 3]);
        assert!(by_layer("ByLayer") && !by_layer("layer"));
    }
}
