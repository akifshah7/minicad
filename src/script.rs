//! Script files: one line per line typed at the command line, plus `!` lines
//! that stand in for the mouse and the Enter and Esc keys.
//!
//! ```text
//! # a comment; blank lines are skipped too
//! line 0,0 100,0 @0,50
//! zoom extents
//! !move 400 300        mouse to window pixel 400,300
//! !click 400 300       left click there; it snaps onto the drawing as a mouse click does
//! !shiftclick 400 300  left click with Shift held: drops an object from the selection
//! !press 400 300       left button down there, and held
//! !shiftpress 400 300  the same with Shift held
//! !release 450 320     mouse to there with the button held, then button up: a selection box
//! !rclick 400 300      right click
//! !wheel 400 300 2     two notches of the wheel, away from the user
//! !drag 400 300 450 320   middle-button drag
//! !enter               Enter on an empty line
//! !esc                 Escape
//! !delete              the Delete key
//! !pageup              PageUp: scroll the command history back
//! !pagedown            PageDown: and forward again
//! ```

use crate::app::{Button, Event};

/// The input events one script line stands for; none for comments and blanks.
pub fn parse_line(line: &str) -> Result<Vec<Event>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(Vec::new());
    }
    let Some(directive) = line.strip_prefix('!') else {
        return Ok(vec![Event::Text(line.to_string()), Event::Enter]);
    };
    let mut parts = directive.split_whitespace();
    let name = parts.next().unwrap_or("");
    let mut numbers = Vec::new();
    for part in parts {
        numbers.push(part.parse::<i32>().map_err(|_| format!("!{name}: \"{part}\" is not a whole number"))?);
    }
    let press = |button: Button, x: i32, y: i32, shift: bool| {
        vec![Event::MouseMove { x, y }, Event::MouseDown { button, x, y, shift }]
    };
    let click = |button: Button, x: i32, y: i32, shift: bool| {
        let mut events = press(button, x, y, shift);
        events.push(Event::MouseUp { button });
        events
    };
    match (name, numbers.as_slice()) {
        ("move", &[x, y]) => Ok(vec![Event::MouseMove { x, y }]),
        ("click", &[x, y]) => Ok(click(Button::Left, x, y, false)),
        ("shiftclick", &[x, y]) => Ok(click(Button::Left, x, y, true)),
        ("press", &[x, y]) => Ok(press(Button::Left, x, y, false)),
        ("shiftpress", &[x, y]) => Ok(press(Button::Left, x, y, true)),
        ("release", &[x, y]) => Ok(vec![Event::MouseMove { x, y }, Event::MouseUp { button: Button::Left }]),
        ("rclick", &[x, y]) => Ok(click(Button::Right, x, y, false)),
        ("wheel", &[x, y, n]) => Ok(vec![Event::MouseMove { x, y }, Event::Wheel { notches: n as f64 }]),
        ("drag", &[x0, y0, x1, y1]) => Ok(vec![
            Event::MouseMove { x: x0, y: y0 },
            Event::MouseDown { button: Button::Middle, x: x0, y: y0, shift: false },
            Event::MouseMove { x: x1, y: y1 },
            Event::MouseUp { button: Button::Middle },
        ]),
        ("enter", &[]) => Ok(vec![Event::Enter]),
        ("esc", &[]) => Ok(vec![Event::Escape]),
        ("delete", &[]) => Ok(vec![Event::Delete]),
        ("pageup", &[]) => Ok(vec![Event::PageUp]),
        ("pagedown", &[]) => Ok(vec![Event::PageDown]),
        ("move" | "click" | "shiftclick" | "press" | "shiftpress" | "release" | "rclick", _) => {
            Err(format!("!{name} takes a window position: !{name} X Y"))
        }
        ("wheel", _) => Err("!wheel takes a position and a number of notches: !wheel X Y N".to_string()),
        ("drag", _) => Err("!drag takes two positions: !drag X1 Y1 X2 Y2".to_string()),
        ("enter" | "esc" | "delete" | "pageup" | "pagedown", _) => Err(format!("!{name} takes nothing after it")),
        _ => Err(format!(
            "Unknown script line \"!{name}\". There are !move !click !shiftclick !press !shiftpress !release !rclick !wheel !drag !enter !esc !delete !pageup !pagedown."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dimstyle::Style;
    use crate::lineweight::lw;
    use crate::app::App;
    use crate::drawing::{Entity, Vertex};
    use crate::geom::Point;

    fn play(app: &mut App, script: &str) {
        for line in script.lines() {
            for event in parse_line(line).unwrap() {
                app.handle(event);
            }
        }
    }

    #[test]
    fn plain_lines_are_typed_and_entered() {
        assert_eq!(parse_line("  line 0,0 5,5 "), Ok(vec![Event::Text("line 0,0 5,5".into()), Event::Enter]));
        assert_eq!(parse_line(""), Ok(vec![]));
        assert_eq!(parse_line("   "), Ok(vec![]));
        assert_eq!(parse_line("# line 0,0 5,5"), Ok(vec![]));
        assert_eq!(parse_line("!enter"), Ok(vec![Event::Enter]));
        assert_eq!(parse_line("!esc"), Ok(vec![Event::Escape]));
        assert_eq!(parse_line("!pageup"), Ok(vec![Event::PageUp]));
        assert_eq!(parse_line("!pagedown"), Ok(vec![Event::PageDown]));
    }

    #[test]
    fn mouse_lines_become_mouse_events() {
        assert_eq!(parse_line("!move 10 20"), Ok(vec![Event::MouseMove { x: 10, y: 20 }]));
        assert_eq!(parse_line("!click 1 2").unwrap().len(), 3);
        assert_eq!(
            parse_line("!wheel 5 6 -2"),
            Ok(vec![Event::MouseMove { x: 5, y: 6 }, Event::Wheel { notches: -2.0 }])
        );
        for bad in ["!move", "!move 1", "!click 1 2 3", "!wheel 1 2", "!drag 1 2 3", "!enter 1", "!pageup 2", "!jump 1 2", "!move a b", "!"] {
            assert!(parse_line(bad).is_err(), "{bad}");
        }
    }

    /// Every script in `examples/`, played line by line: each object has
    /// its layer written down after every line, and a script that makes no
    /// layers and no dimension styles leaves a window with no panels
    /// beside the drawing and everything on `0`.
    #[test]
    fn every_example_keeps_each_object_on_a_layer() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
        let mut played = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            let mut app = App::new(1280, 800, 2);
            for (number, line) in text.lines().enumerate() {
                for event in parse_line(line).unwrap() {
                    app.handle(event);
                }
                assert!(app.drawing.in_step_now(), "{name}:{}", number + 1);
            }
            // Only these make layers: the layers example, the dimensions examples, which put
            // their dimensions on one, the text example, which puts its text on another, and
            // the hatch example, which has one for its hatching, and the leader example,
            // which draws the same bracket, and the DXF chart, which has one of each kind,
            // and the refusals of block, one of which is of a layer that cannot be deleted,
            // and the insert example, whose nut is on a layer of its own.
            // The scripts that follow the first have none when played alone, and the layers
            // they try to make are refused.
            let layered = ["layers.cmd", "dims.cmd", "dims-bracket.cmd", "dimstyle.cmd", "text.cmd", "hatch.cmd", "leader.cmd", "dxf.cmd", "block-refused.cmd", "insert.cmd"].contains(&name.as_str());
            assert_eq!(app.drawing.layered(), layered, "{name}");
            // And only the three dimension style examples make styles, which bring the
            // dimension style panel and the layer panel above it.
            let styled = name.starts_with("dimstyle");
            assert_eq!(app.drawing.styled(), styled, "{name}");
            assert_eq!((app.layout.layers.w() > 0, app.layout.styles.h() > 0), (layered || styled, styled), "{name}");
            if !layered {
                assert!((0..app.drawing.entities.len()).all(|i| app.drawing.layer_of(i) == 0), "{name}");
            }
            if !layered && !styled {
                assert_eq!(app.layout, crate::app::Layout::new(1280, 800, 2), "{name}");
                // every dimension is drawn as dimensions were before there were styles
                assert!(app.drawing.entities.iter().filter_map(Entity::style).all(|style| style == Style::STANDARD), "{name}");
            }
            // And none gives an object anything of its own but the DXF chart, which is there
            // to have some: the two others that do are played after the plate, not alone.
            assert_eq!((0..app.drawing.entities.len()).filter(|&i| app.drawing.own(i).any()).count(), if name == "dxf.cmd" { 3 } else { 0 }, "{name}");
            played += 1;
        }
        assert!(played >= 30, "{played} scripts in {dir}");
    }

    /// `examples/layers.cmd`: which layer each object is on, how the layers
    /// stand at the end, and what `examples/layers-locked.cmd` then cannot
    /// do to the outline.
    #[test]
    fn the_housekeeping_example_renames_one_layer_and_deletes_another_into_a_third() {
        use crate::commands::LogKind;
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let shapes = app.drawing.entities.clone();
        let hatching: Vec<usize> = (0..shapes.len()).filter(|&i| app.drawing.layer(i).name == "HATCH").collect();
        assert_eq!(hatching, [21, 22, 23, 24, 25, 26]);
        play(&mut app, include_str!("../examples/layers-housekeeping.cmd"));
        let d = &app.drawing;
        let stand: Vec<String> = d
            .layers
            .iter()
            .enumerate()
            .map(|(place, l)| {
                let color = crate::layer::color_name(l.color);
                format!("{} {color} {} {} {} {}", l.name, l.weight.word(), l.line_type.name(), l.state(), d.count_on(place))
            })
            .collect();
        assert_eq!(
            stand,
            [
                "0 white 0.25 continuous on 0",
                "CONSTRUCTION blue 0.18 continuous off 3",
                "OUTLINE white 0.50 continuous on, locked 6",
                "CENTRE red 0.25 center on 10",
                "HIDDEN yellow 0.25 hidden on 8",
                "DIMS green 0.18 continuous on 10",
            ]
        );
        // no shape is touched, and every object but the hatching is on the layer it was on,
        // CONSTRUCTION being CONSTR; the hatching is on HIDDEN, shown, with nothing of its own
        assert_eq!(d.entities, shapes);
        let names: Vec<&str> = (0..d.entities.len()).map(|i| d.layer(i).name.as_str()).collect();
        let runs = [("CONSTRUCTION", 3), ("OUTLINE", 6), ("CENTRE", 10), ("HIDDEN", 8), ("DIMS", 10)];
        let want: Vec<&str> = runs.iter().flat_map(|(name, count)| std::iter::repeat_n(*name, *count)).collect();
        assert_eq!(names, want);
        for &i in &hatching {
            let look = d.look(i);
            assert_eq!((d.seen(i), look.color, look.line_type, d.own(i).any()), (true, 0xffe04a, crate::linetype::LineType::Hidden, false));
        }
        // the layer of the counterbore, which the click was on, is the current one
        assert_eq!(d.layers[d.current].name, "HIDDEN");
        let said: Vec<&str> = app.commands.log.iter().filter(|l| l.kind == LogKind::Info).map(|l| l.text.as_str()).collect();
        for line in [
            "Layer CONSTR is now called CONSTRUCTION; its 3 objects stay on it.",
            "Layer HATCH deleted: its 6 objects are on HIDDEN now, and drawn as HIDDEN is: yellow, 0.25 mm, hidden. \
             HATCH was frozen, so they were not shown; now they are. 6 layers left.",
            "Object 10 (line) is on layer CENTRE.",
            "Current layer: CENTRE. New shapes land on it.",
            "Object 20 (circle) is on layer HIDDEN.",
            "Current layer: HIDDEN. New shapes land on it.",
        ] {
            assert!(said.contains(&line), "{line} is not in {said:#?}");
        }
        // fourteen refusals, each of which left things as they were
        let refused: Vec<&str> = app.commands.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect();
        let starts = [
            "Layer HATCH has 6 objects on it, and a layer is not deleted from under its objects.",
            "Layer 0 is the one every drawing starts with, and cannot be deleted.",
            "Layer 0 is the one every drawing starts with, and keeps its name.",
            "DIMS is the current layer, the one new shapes land on, so it cannot be deleted.",
            "DIMS is the current layer, the one new shapes land on, so it cannot be deleted.",
            "\"HATCH\" is not the name of a layer. The layers are: 0, CONSTRUCTION, OUTLINE, CENTRE, HIDDEN, DIMS.",
            "\"HATCH\" is not the name of a layer for the objects to go on.",
            "CENTRE is the layer being deleted, so its objects cannot stay on it.",
            "Layer OUTLINE is locked, so nothing can be put on it.",
            "Layer OUTLINE is locked, so its 6 objects cannot be put on another layer",
            "There is a layer HIDDEN already.",
            "A layer name is made of letters, digits, - _ and . only; \"centre+axes\" has \"+\" in it.",
            "\"2\" is a width in pixels",
            "\"now\" is one word too many",
        ];
        assert_eq!(refused.len(), starts.len(), "{refused:#?}");
        for (text, start) in refused.iter().zip(starts) {
            assert!(text.starts_with(start), "{text}");
        }
        assert!(refused[12].ends_with("The line is refused as a whole: no layer OLD was made."));
        assert!(refused[13].ends_with("The line is refused as a whole: nothing was changed."));
        // the panel has a row for each of the six, and the mouse is off the drawing
        assert_eq!(app.layer_rows().len(), 6);
        assert_eq!((app.commands.prompt(), app.mouse_in_drawing()), ("Command:", None));
        assert!(app.commands.selection().is_empty());
    }

    #[test]
    fn the_layers_example_puts_each_object_on_its_layer() {
        use crate::commands::LogKind;
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let d = &app.drawing;
        let errors = |app: &App| app.commands.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.clone()).collect::<Vec<_>>();
        assert_eq!(errors(&app), [] as [String; 0]);
        let stand: Vec<String> = d
            .layers
            .iter()
            .enumerate()
            .map(|(place, l)| {
                let color = crate::layer::color_name(l.color);
                format!("{} {color} {} {} {} {}", l.name, l.weight.word(), l.line_type.name(), l.state(), d.count_on(place))
            })
            .collect();
        assert_eq!(
            stand,
            [
                "0 white 0.25 continuous on 0",
                "CONSTR blue 0.18 continuous off 3",
                "OUTLINE white 0.50 continuous on, locked 6",
                "CENTRE red 0.25 center on 10",
                "HIDDEN yellow 0.25 hidden on 2",
                "HATCH gray 0.25 continuous on, frozen 6",
                "DIMS green 0.18 continuous on 10",
            ]
        );
        assert_eq!(d.layers[d.current].name, "DIMS");
        let names: Vec<&str> = (0..d.entities.len()).map(|i| d.layer(i).name.as_str()).collect();
        let runs = [("CONSTR", 3), ("OUTLINE", 6), ("CENTRE", 10), ("HIDDEN", 2), ("HATCH", 6), ("DIMS", 10)];
        let want: Vec<&str> = runs.iter().flat_map(|(name, count)| std::iter::repeat_n(*name, *count)).collect();
        assert_eq!(names, want);
        // the holes sit on the corners of the construction rectangle, snapped there
        let p = Point::new;
        for (place, center) in [(4, p(100.0, 60.0)), (5, p(20.0, 20.0)), (6, p(180.0, 20.0)), (7, p(180.0, 100.0)), (8, p(20.0, 100.0))] {
            let radius = if place == 4 { 25.0 } else { 6.0 };
            assert_eq!(d.entities[place], Entity::Circle { center, radius });
        }
        // the cross of the lower left hole was arrayed without the hole: three more crosses, on CENTRE
        assert_eq!(d.entities[13], Entity::Line { a: p(170.0, 20.0), b: p(190.0, 20.0) });
        assert_eq!(d.entities[18], Entity::Line { a: p(180.0, 90.0), b: p(180.0, 110.0) });
        // the groove is one polyline with a round end, so that its dashes run on round it
        let Entity::Polyline { verts, closed: false } = &d.entities[20] else { panic!("{:?}", d.entities[20]) };
        assert_eq!(verts.iter().map(|v| (v.p, v.bulge)).collect::<Vec<_>>(), [
            (p(0.0, 52.0), 0.0),
            (p(52.0, 52.0), 1.0),
            (p(52.0, 68.0), 0.0),
            (p(0.0, 68.0), 0.0)
        ]);
        // and the last line of the hatching ends on that round end, 8 from 52,60
        let Entity::Line { b, .. } = d.entities[26] else { panic!("{:?}", d.entities[26]) };
        assert!((b.dist(p(52.0, 60.0)) - 8.0).abs() < 1e-3);
        assert!(app.commands.selection().is_empty());
        // the panel is on the screen, and the view shows the plate without the frozen hatching
        assert_eq!(app.layout.layers.w(), crate::app::Layout::layers_w(2));
        assert_eq!(app.layer_rows().len(), 7);
        assert_eq!(app.view.center, p(107.5, 52.5));

        let before = app.drawing.entities.clone();
        play(&mut app, include_str!("../examples/layers-locked.cmd"));
        assert_eq!(app.drawing.entities, before, "the locked outline, and everything else, is as it was");
        let refused = errors(&app);
        assert_eq!(refused.len(), 6, "{refused:#?}");
        let numbers = [5, 4, 5, 6, 4, 8];
        for (text, number) in refused.iter().zip(numbers) {
            assert!(text.starts_with(&format!("Object {number} (")), "{text}");
            assert!(
                text.ends_with(
                    "is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. \
                     To change it, type layer unlock OUTLINE first."
                ),
                "{text}"
            );
        }
        let said = |text: &str| app.commands.log.iter().any(|l| l.text == text);
        assert!(said("Window -1,-1 to 201,121: 10 objects inside, 10 added; 10 in the selection. 6 objects on locked layers are left alone."));
        assert!(said(
            "25 of the 37 objects: 15 added; 25 in the selection. 3 of them are on layers that are off, and cannot be seen. \
             12 objects on locked or frozen layers are left out."
        ));
        assert!(said("  end at 0,0") && said("  mid at 100,0"), "snaps still reach the locked outline");
        assert!(said(
            "object 6 of 37, on layer OUTLINE, which is locked: circle   center 20,20   radius 6   diameter 12   \
             circumference 37.699111843   area 113.097335529"
        ));
    }

    /// `examples/match.cmd` after `examples/layers.cmd` and
    /// `examples/properties.cmd`: the two centre lines made like the red
    /// line of the hatching, a dimension line red, and one refusal.
    #[test]
    fn the_match_example_makes_the_centre_lines_like_the_red_line_of_the_hatching() {
        use crate::commands::LogKind;
        use crate::linetype::LineType;
        use crate::props::{Look, Own, Prop, Summary};
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        play(&mut app, include_str!("../examples/properties.cmd"));
        let (shapes, before) = (app.drawing.entities.clone(), app.drawing.filing());
        let filed: Vec<(usize, Own)> = (0..shapes.len()).map(|i| app.drawing.filed(i)).collect();
        play(&mut app, include_str!("../examples/match.cmd"));
        let d = &app.drawing;
        assert_eq!(d.entities, shapes, "no object is moved, added or taken away");
        assert!(d.filing() != before);
        // the red line of the hatching is object 23; the two centre lines through the bore
        // are 10 and 11, and they are filed as it is: on HIDDEN, red of their own
        let red = Own { color: Some(0xff5050), ..Own::default() };
        let hidden = d.find_layer("HIDDEN").unwrap();
        assert_eq!(d.filed(22), (hidden, red));
        assert_eq!((d.filed(9), d.filed(10)), (d.filed(22), d.filed(22)));
        // so they are drawn as it is, in red dashes; they were in the long and short ones of CENTRE
        let dashed = Look { color: 0xff5050, weight: lw(0.25), line_type: LineType::Hidden, scale: 1.0 };
        assert_eq!([d.look(22), d.look(9), d.look(10)], [dashed; 3]);
        assert_eq!(d.layers[filed[9].0].line_type, LineType::Center);
        // the dimension line along the bottom, object 30, took the colour and the line
        // type only: red, and still on DIMS, continuous and 0.18 mm
        assert_eq!(d.filed(29), (filed[29].0, red));
        assert_eq!(d.look(29), Look { color: 0xff5050, weight: lw(0.18), line_type: LineType::Continuous, scale: 1.0 });
        // everything else is filed as it was: the locked outline, which was refused, and
        // the counterbore, which was made like the bore and put back
        for i in (0..shapes.len()).filter(|i| ![9, 10, 29].contains(i)) {
            assert_eq!(d.filed(i), filed[i], "object {}", i + 1);
        }
        let held: Vec<(&str, usize)> = d.layers.iter().enumerate().map(|(place, l)| (l.name.as_str(), d.count_on(place))).collect();
        assert_eq!(held, [("0", 0), ("CONSTR", 3), ("OUTLINE", 6), ("CENTRE", 8), ("HIDDEN", 7), ("HATCH", 3), ("DIMS", 10)]);
        // one refusal, for the outline
        let refused: Vec<&str> = app.commands.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.as_str()).collect();
        assert_eq!(
            refused,
            ["Object 4 (polyline) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. \
              To change it, type layer unlock OUTLINE first."]
        );
        let said = |text: &str| app.commands.log.iter().any(|l| l.text == text);
        for line in [
            "Object 23 (line) is the one to copy from: layer HIDDEN, color red, line type bylayer (hidden), lineweight bylayer (0.25 mm), line type scale 1.",
            "Object 10 (line) is made like object 23: layer HIDDEN, color red, line type bylayer, lineweight bylayer, line type scale 1.",
            "Object 11 (line) is made like object 23: layer HIDDEN, color red, line type bylayer, lineweight bylayer, line type scale 1.",
            "Copying only: color, line type. The rest of each object stays as it is.",
            "Object 30 (line) is made like object 23: color red, line type bylayer (continuous on DIMS).",
            "Object 5 (circle) is the one to copy from: layer OUTLINE, color bylayer (white), line type bylayer (continuous), lineweight bylayer (0.50 mm), \
             line type scale 1. Layer OUTLINE is locked: what is put on it cannot be selected or changed until layer unlock OUTLINE.",
            "Object 20 (circle) is made like object 5: layer OUTLINE, color bylayer, line type bylayer, lineweight bylayer, line type scale 1. \
             It is on a locked layer now, and cannot be selected or changed until layer unlock OUTLINE.",
            "Object 20 (circle) is as it was.",
        ] {
            assert!(said(line), "{line}");
        }
        // nothing is selected at the end, so the properties panel is empty; with the two
        // centre lines selected it has what they share
        assert!(app.commands.selection().is_empty());
        assert_eq!((app.commands.prompt(), app.prop_heading().as_str()), ("Command:", "Properties: no selection"));
        play(&mut app, "select 150,60 100,110\n!enter\n");
        assert_eq!(app.commands.selection(), [9, 10]);
        let summary = Summary::of(&app.drawing, app.commands.selection());
        assert_eq!(Prop::ALL.map(|prop| summary.value(prop, &app.drawing)), ["HIDDEN", "red", "bylayer", "bylayer", "1"]);
        assert_eq!(
            Prop::ALL.map(|prop| summary.from_layer(prop)),
            [None, None, Some("hidden".to_string()), Some("0.25 mm".to_string()), None]
        );
    }

    /// `examples/properties.cmd` after `examples/layers.cmd`: three lines
    /// of the hatching on HIDDEN, one of them red, and all six selected at
    /// the end. And `examples/properties-refused.cmd` after the plate
    /// alone: ten refusals, and nothing changed.
    #[test]
    fn the_properties_example_moves_hatching_onto_hidden_and_makes_one_line_red() {
        use crate::commands::LogKind;
        use crate::linetype::LineType;
        use crate::props::{Look, Own, Prop, Summary};
        let errors = |app: &App| app.commands.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.clone()).collect::<Vec<_>>();
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let plate = app.drawing.entities.clone();
        play(&mut app, include_str!("../examples/properties.cmd"));
        assert_eq!(errors(&app), [] as [String; 0]);
        let d = &app.drawing;
        assert_eq!(d.entities, plate, "no object is moved, added or taken away");
        // the six lines of the hatching are objects 22 to 27
        let hatching: Vec<(&str, Own)> = (21..27).map(|i| (d.layer(i).name.as_str(), d.own(i))).collect();
        let red = Own { color: Some(0xff5050), ..Own::default() };
        let none = Own::default();
        assert_eq!(hatching, [("HIDDEN", none), ("HIDDEN", red), ("HIDDEN", none), ("HATCH", none), ("HATCH", none), ("HATCH", none)]);
        // how each is drawn: yellow dashes; red dashes; gray and whole
        assert_eq!(d.look(21), Look { color: 0xffe04a, weight: lw(0.25), line_type: LineType::Hidden, scale: 1.0 });
        assert_eq!(d.look(22), Look { color: 0xff5050, weight: lw(0.25), line_type: LineType::Hidden, scale: 1.0 });
        assert_eq!(d.look(24), Look { color: 0x8c96a0, weight: lw(0.25), line_type: LineType::Continuous, scale: 1.0 });
        // nothing else has anything of its own, and the layers hold what they held, but for the three lines
        assert_eq!((0..d.entities.len()).filter(|&i| d.own(i).any()).collect::<Vec<_>>(), [22]);
        let held: Vec<(&str, usize)> = d.layers.iter().enumerate().map(|(place, l)| (l.name.as_str(), d.count_on(place))).collect();
        assert_eq!(held, [("0", 0), ("CONSTR", 3), ("OUTLINE", 6), ("CENTRE", 10), ("HIDDEN", 5), ("HATCH", 3), ("DIMS", 10)]);
        assert!(!d.layers[5].frozen, "the hatching is thawed");
        // at the end the six are selected, and the panel has what they share
        assert_eq!(app.commands.selection(), [21, 22, 23, 24, 25, 26]);
        assert_eq!(app.commands.prompt(), "Command:");
        assert_eq!(app.prop_heading(), "Properties: 6 objects");
        let summary = Summary::of(d, app.commands.selection());
        assert_eq!(Prop::ALL.map(|prop| summary.value(prop, d)), ["varies", "varies", "bylayer", "bylayer", "1"]);
        assert_eq!(Prop::ALL.map(|prop| summary.from_layer(prop)), [None, None, None, Some("0.25 mm".to_string()), None]);
        let said = |text: &str| app.commands.log.iter().any(|l| l.text == text);
        assert!(said("3 objects put on layer HIDDEN."));
        assert!(said("1 object now has red as its own color, whatever its layer has."));
        assert!(said(
            "object 23 of 37, on layer HIDDEN, with its own color red: line from 12,52 to 28,68   length 22.627416998   angle 45\u{b0}   delta 16,16"
        ));
        let texts: Vec<&str> = app.commands.log.iter().map(|l| l.text.as_str()).collect();
        let at = texts.iter().position(|text| *text == "Properties of the 6 objects selected:").expect("the six listed");
        assert_eq!(
            texts[at + 1..at + 6],
            ["  layer: varies (HIDDEN on 3, HATCH on 3)", "  color: varies (bylayer on 5, red on 1)", "  type: bylayer", "  lineweight: bylayer (0.25 mm)", "  scale: 1"]
        );

        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let filed = |app: &App| (0..app.drawing.entities.len()).map(|i| app.drawing.filed(i)).collect::<Vec<_>>();
        let before = (app.drawing.entities.clone(), filed(&app));
        play(&mut app, include_str!("../examples/properties-refused.cmd"));
        assert_eq!((app.drawing.entities.clone(), filed(&app)), before, "nothing is changed by what is refused, or by what is given and taken back");
        let refused = errors(&app);
        assert_eq!(
            refused,
            [
                "Layer OUTLINE is locked, so nothing can be put on it. Unlock it first: layer unlock OUTLINE.",
                "\"SECTION\" is not the name of a layer. The layers are: 0, CONSTR, OUTLINE, CENTRE, HIDDEN, HATCH, DIMS.",
                "\"puce\" is not a color. Type bylayer, one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000.",
                "#101010 would not show against the dark background of the drawing: one of its red, green and blue has to be 55 or more.",
                "\"dotted\" is not a line type. Type bylayer or one of continuous, hidden, center.",
                "\"0.45\" is not a lineweight. The lineweights are, in millimetres: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.",
                "\"3\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.",
                "\"wide\" is not a lineweight. Type bylayer or one of these, in millimetres: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.",
                "\"length\" is not something properties changes. Type one of layer, color, type, lineweight, scale.",
                "Object 5 (circle) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. \
                 To change it, type layer unlock OUTLINE first.",
            ]
        );
        assert!(app.commands.selection().is_empty());
    }

    #[test]
    fn the_ltscale_examples_double_the_dashes_of_the_plate_and_halve_those_of_the_groove() {
        use crate::commands::LogKind;
        use crate::linetype::{Laid, LineType};
        use crate::props::Own;
        let errors = |app: &App| app.commands.log.iter().filter(|l| l.kind == LogKind::Error).count();
        // How the dashes of each object with a broken line type lie, by its place.
        let laid = |app: &App| -> Vec<(usize, Laid)> {
            let d = &app.drawing;
            (0..d.entities.len())
                .filter(|&i| d.seen(i) && d.look(i).line_type != LineType::Continuous)
                .map(|i| {
                    let (look, entity) = (d.look(i), &d.entities[i]);
                    (i, look.line_type.laid(entity.length(), entity.comes_round(), look.scale, look.weight.pixels()).expect("dashes"))
                })
                .collect()
        };
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let plate = app.drawing.entities.clone();
        // At 1: the two long centre lines, the eight strokes of the crosses, the counterbore
        // and the groove. The crosses have the smallest gaps, and are the first to be drawn
        // unbroken as the view goes out: below 1.3 pixels a unit. The rest go between 0.64
        // and 0.70.
        let at_one = laid(&app);
        assert_eq!(at_one.iter().map(|(i, laid)| (*i, laid.dashes)).collect::<Vec<_>>(), [
            (9, 19), (10, 11), (11, 3), (12, 3), (13, 3), (14, 3), (15, 3), (16, 3), (17, 3), (18, 3), (19, 24), (20, 15)
        ]);
        for (i, laid) in &at_one {
            let want = if (11..19).contains(i) { 1.29..1.31 } else { 0.64..0.701 };
            assert!(want.contains(&laid.solid_below), "object {}: {}", i + 1, laid.solid_below);
        }
        // far off, as examples/layers-far.cmd has it, only the crosses are below theirs
        play(&mut app, include_str!("../examples/layers-far.cmd"));
        let zoom = app.view.scale;
        assert!((zoom - 1.066).abs() < 0.001, "{zoom}");
        assert_eq!(at_one.iter().filter(|(_, laid)| laid.solid_below > zoom).map(|(i, _)| *i).collect::<Vec<_>>(), (11..19).collect::<Vec<_>>());

        // at 2: about half as many dashes on the long ones, about twice as long; the crosses
        // keep their three, on a smaller pattern
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let zoom = app.view.scale;
        play(&mut app, include_str!("../examples/ltscale.cmd"));
        assert_eq!((app.drawing.ltscale, app.view.scale, errors(&app)), (2.0, zoom, 0));
        assert_eq!(app.drawing.entities, plate);
        let at_two = laid(&app);
        assert_eq!(at_two.iter().map(|(i, laid)| (*i, laid.dashes)).collect::<Vec<_>>(), [
            (9, 9), (10, 5), (11, 3), (12, 3), (13, 3), (14, 3), (15, 3), (16, 3), (17, 3), (18, 3), (19, 12), (20, 8)
        ]);
        let (bore_one, bore_two) = (&at_one[10].1, &at_two[10].1);
        assert!((bore_two.round[0] / bore_one.round[0] - 2.0).abs() < 1e-9 && (bore_one.solid_below / bore_two.solid_below - 2.0).abs() < 1e-9);
        assert!((0..app.drawing.entities.len()).all(|i| !app.drawing.own(i).any()));

        // the groove at a half of its own: as it was at 1, and nothing else changed
        play(&mut app, include_str!("../examples/ltscale-own.cmd"));
        assert_eq!((app.drawing.ltscale, errors(&app)), (2.0, 0));
        assert_eq!(app.drawing.own(20), Own::default().scaled(0.5));
        assert_eq!((0..app.drawing.entities.len()).filter(|&i| app.drawing.own(i).any()).collect::<Vec<_>>(), [20]);
        let own = laid(&app);
        assert_eq!(own[11], at_one[11]);
        assert_eq!(own[..11], at_two[..11]);
        assert_eq!(app.commands.selection(), [20]);
        assert_eq!(crate::props::Summary::of(&app.drawing, app.commands.selection()).value(crate::props::Prop::Scale, &app.drawing), "0.5");

        // what is refused leaves both scales as they were
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        play(&mut app, include_str!("../examples/ltscale-refused.cmd"));
        assert_eq!((app.drawing.ltscale, errors(&app)), (1.0, 9));
        assert!((0..app.drawing.entities.len()).all(|i| !app.drawing.own(i).any()));
        assert_eq!(laid(&app), at_one);
    }

    #[test]
    fn the_lineweight_examples_keep_the_lineweights_of_the_plate() {
        use crate::commands::LogKind;
        let errors = |app: &App| app.commands.log.iter().filter(|l| l.kind == LogKind::Error).count();
        let weights = |app: &App| app.drawing.layers.iter().map(|l| l.weight.word()).collect::<Vec<_>>().join(" ");
        // How wide each object that is seen is drawn, in pixels, by its layer.
        let drawn = |app: &App, layer: &str| -> Vec<f64> {
            let d = &app.drawing;
            let mut widths: Vec<f64> = (0..d.entities.len())
                .filter(|&i| d.seen(i) && d.layer(i).name == layer)
                .map(|i| app.commands.drawn_width(d.look(i).weight))
                .collect();
            widths.dedup();
            widths
        };
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        assert_eq!(weights(&app), "0.25 0.18 0.50 0.25 0.25 0.25 0.18");
        // shown: the outline two pixels, the rest one
        assert!(app.commands.lineweights);
        assert_eq!([drawn(&app, "OUTLINE"), drawn(&app, "CENTRE"), drawn(&app, "HIDDEN"), drawn(&app, "DIMS")], [[2.0], [1.0], [1.0], [1.0]]);
        // not shown: all one, and the layers have what they had
        play(&mut app, include_str!("../examples/lwdisplay.cmd"));
        assert_eq!((app.commands.lineweights, errors(&app)), (false, 0));
        assert_eq!([drawn(&app, "OUTLINE"), drawn(&app, "CENTRE"), drawn(&app, "HIDDEN"), drawn(&app, "DIMS")], [[1.0]; 4]);
        assert_eq!(weights(&app), "0.25 0.18 0.50 0.25 0.25 0.25 0.18");

        // what is refused changes nothing: nine refusals, the same layers with the same
        // lineweights, and no layer OLD
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/layers.cmd"));
        let before = app.drawing.filing();
        play(&mut app, include_str!("../examples/lineweight-refused.cmd"));
        assert_eq!(errors(&app), 9);
        assert_eq!(weights(&app), "0.25 0.18 0.50 0.25 0.25 0.25 0.18");
        assert_eq!(app.drawing.find_layer("OLD"), None);
        assert!(app.drawing.filing() == before);
        assert!((0..app.drawing.entities.len()).all(|i| !app.drawing.own(i).any()));
        assert!(app.commands.lineweights);
    }

    #[test]
    fn a_script_drafts_like_a_person_would() {
        let mut app = App::new(800, 600, 2);
        play(
            &mut app,
            "# an L-shaped bracket\n\
             line 0,0 60,0 @0,10\n\
             @-50,0\n\
             \n\
             @40<90\n\
             @-10,0 close\n\
             zoom extents\n",
        );
        let pts = [(0.0, 0.0), (60.0, 0.0), (60.0, 10.0), (10.0, 10.0), (10.0, 50.0), (0.0, 50.0), (0.0, 0.0)];
        let want: Vec<Entity> = pts
            .windows(2)
            .map(|w| Entity::Line { a: Point::new(w[0].0, w[0].1), b: Point::new(w[1].0, w[1].1) })
            .collect();
        assert_eq!(app.drawing.entities, want);
        assert_eq!(app.view.center, Point::new(30.0, 25.0));
    }

    #[test]
    fn script_mouse_lines_draw_zoom_and_pan() {
        let mut app = App::new(800, 600, 2);
        play(&mut app, "line\n!click 100 100\n!click 200 100\n!rclick 0 0\n");
        assert_eq!(app.drawing.entities.len(), 1);
        assert_eq!(app.commands.prompt(), "Command:");

        let under = app.view.to_world(300.5, 200.5);
        play(&mut app, "!wheel 300 200 4\n");
        assert!((app.view.scale - 4.0 * 1.25f64.powi(4)).abs() < 1e-9);
        assert!(under.dist(app.view.to_world(300.5, 200.5)) < 1e-9);

        play(&mut app, "!drag 300 200 350 260\n!move 350 260\n");
        assert!(under.dist(app.mouse_world().unwrap()) < 1e-9);

        play(&mut app, "line 0,0\n!esc\n");
        assert_eq!(app.commands.prompt(), "Command:");
    }
    #[test]
    fn the_plate_example_draws_exactly_what_it_says() {
        use crate::commands::LogKind;
        use crate::geom::sin_cos_deg;
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/plate.cmd"));
        assert!(app.commands.log.iter().all(|l| l.kind != LogKind::Error));
        let p = Point::new;
        let line = |a: Point, b: Point| Entity::Line { a, b };
        let circle = |center: Point, radius: f64| Entity::Circle { center, radius };
        // the six bolt holes: mirror images of each other to the last bit
        let h = 40.0 * sin_cos_deg(60.0).0;
        assert!((h - 34.64101615137754).abs() < 1e-13);
        let want = vec![
            Entity::straight(vec![p(-80.0, -70.0), p(180.0, -70.0), p(180.0, 70.0), p(-80.0, 70.0)], true),
            circle(p(0.0, 0.0), 25.0),
            circle(p(40.0, 0.0), 5.0),
            circle(p(20.0, h), 5.0),
            circle(p(-20.0, h), 5.0),
            circle(p(-40.0, 0.0), 5.0),
            circle(p(-20.0, -h), 5.0),
            circle(p(20.0, -h), 5.0),
            // the slot, one closed outline: bottom, half circle, top, half circle
            Entity::Polyline {
                verts: vec![
                    Vertex { p: p(90.0, 17.0), bulge: 0.0 },
                    Vertex { p: p(150.0, 17.0), bulge: 1.0 },
                    Vertex { p: p(150.0, 33.0), bulge: 0.0 },
                    Vertex { p: p(90.0, 33.0), bulge: 1.0 },
                ],
                closed: true,
            },
            // the arched opening: a 60 chord rising 20 has radius 32.5
            line(p(90.0, -50.0), p(150.0, -50.0)),
            Entity::arc(
                p(120.0, -62.5),
                32.5,
                p(120.0, -62.5).angle_to(p(150.0, -50.0)),
                p(120.0, -62.5).angle_to(p(90.0, -50.0)),
            ),
            Entity::straight(vec![p(-70.0, -30.0), p(-55.0, -30.0), p(-55.0, 30.0), p(-70.0, 20.0)], true),
            circle(p(165.0, 55.0), 4.0),
            circle(p(-65.0, 55.0), 4.0),
            circle(p(-65.0, -55.0), 4.0),
            circle(p(165.0, -55.0), 4.0),
        ];
        assert_eq!(app.drawing.entities.len(), want.len());
        for (i, (got, want)) in app.drawing.entities.iter().zip(&want).enumerate() {
            assert_eq!(got, want, "entity {i}");
        }
        // the slot's round ends are half circles of radius 8 about 150,25 and 90,25
        assert_eq!(
            app.drawing.entities[8].sides(),
            [
                line(p(90.0, 17.0), p(150.0, 17.0)),
                Entity::arc(p(150.0, 25.0), 8.0, 270.0, 90.0),
                line(p(150.0, 33.0), p(90.0, 33.0)),
                Entity::arc(p(90.0, 25.0), 8.0, 90.0, 270.0),
            ]
        );
        // zoom extents shows the whole plate
        let (x0, y0) = app.view.to_screen(p(-80.0, 70.0));
        let (x1, y1) = app.view.to_screen(p(180.0, -70.0));
        assert!(x0 > 0.0 && y0 > 0.0 && x1 < app.view.w && y1 < app.view.h);
    }

    #[test]
    fn the_picking_example_draws_with_clicks_and_stops_part_way_round_a_slot() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/picking.cmd"));
        assert_eq!(app.drawing.entities.len(), 3);
        assert!(matches!(app.drawing.entities[0], Entity::Circle { radius, .. } if (radius - 20.0).abs() < 1e-9));
        assert!(matches!(app.drawing.entities[1], Entity::Polyline { closed: true, .. }));
        // the slot so far: its bottom side, 200 pixels = 50 units long
        assert_eq!(app.drawing.entities[2].sides().len(), 1);
        assert_eq!(app.commands.prompt(), "polyline arc - end point (or s for second point, l for line, close, undo):");
        // the rubber band: an arc from the end of that side to the mouse, 80 pixels = 20 units above it
        let band = app.commands.preview(app.mouse_world().unwrap());
        match band[..] {
            [Entity::Arc { radius, start, end, .. }] => {
                assert!((radius - 10.0).abs() < 1e-9 && start == 270.0 && (end - 90.0).abs() < 1e-9, "{band:?}");
            }
            _ => panic!("{band:?}"),
        }
    }

    /// The lines of the command history that list an object.
    fn listed(app: &App) -> Vec<String> {
        app.commands.log.iter().filter(|l| l.text.starts_with("object ")).map(|l| l.text.clone()).collect()
    }

    fn errors(app: &App) -> Vec<String> {
        use crate::commands::LogKind;
        app.commands.log.iter().filter(|l| l.kind == LogKind::Error).map(|l| l.text.clone()).collect()
    }

    #[test]
    fn the_snaps_example_draws_onto_the_exact_points_of_what_is_there() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/snaps.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let p = Point::new;
        let line = |a: Point, b: Point| Entity::Line { a, b };
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 9);
        // typed in full
        assert_eq!(e[0], line(p(0.0, 60.0), p(0.0, 0.0)));
        assert_eq!(e[1], line(p(0.0, 0.0), p(100.0, 0.0)));
        // from the end of the base; about 80,40 from the end of that; from the end of the arc to
        // the end of the left side
        assert_eq!(e[2], line(p(100.0, 0.0), p(100.0, 40.0)));
        assert_eq!(e[3], Entity::arc(p(80.0, 40.0), 20.0, 0.0, 90.0));
        assert_eq!(e[4], line(p(80.0, 60.0), p(0.0, 60.0)));
        // about the centre of the arc
        let hole = p(80.0, 40.0);
        assert_eq!(e[5], Entity::Circle { center: hole, radius: 8.0 });
        // the brace: from the middle of the left side to the upper of the two points where a line from
        // there touches the hole: on the circle, and square to the radius there
        let Entity::Line { a: from, b: touch } = e[6] else { panic!("{:?}", e[6]) };
        assert_eq!(from, p(0.0, 30.0));
        assert!((hole.dist(touch) - 8.0).abs() < 1e-14, "{touch:?}");
        assert!(((touch.x - hole.x) * (touch.x - from.x) + (touch.y - hole.y) * (touch.y - from.y)).abs() < 1e-12);
        assert!(touch.y > 47.0 && touch.x < 80.0);
        // the post: from the middle of the base square onto the top
        assert_eq!(e[7], line(p(50.0, 0.0), p(50.0, 60.0)));
        // the stay: from where the brace crosses the post, exactly on the post and on the brace to the
        // last digits, to the point of the right side level with where the script pointed
        let Entity::Line { a: crossing, b: on_side } = e[8] else { panic!("{:?}", e[8]) };
        assert_eq!(crossing.x, 50.0);
        assert!(((touch.x - from.x) * (crossing.y - from.y) - (touch.y - from.y) * (crossing.x - from.x)).abs() < 1e-11);
        assert_eq!(on_side, p(100.0, 22.0));
        // each of the nine was listed, in the order drawn
        let numbers: Vec<String> = listed(&app).iter().map(|l| l.split(':').next().unwrap().to_string()).collect();
        let want: Vec<String> = (1..=9).map(|i| format!("object {i} of 9")).collect();
        assert_eq!(numbers, want);
    }

    #[test]
    fn the_snaps_example_draws_and_lists_the_same_at_any_zoom() {
        // as a new window shows it, with the whole drawing 4 pixels across, and with a pixel a
        // thousandth of a unit
        let runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/snaps.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        assert_eq!(runs[0].view.scale, 4.0);
        assert!((runs[1].view.scale - 0.04).abs() < 1e-12 && (runs[2].view.scale - 1000.0).abs() < 1e-9);
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
        assert_eq!(listed(&runs[0]).len(), 9);
    }

    #[test]
    fn the_snap_clicks_example_draws_between_two_points_it_clicks_near() {
        use crate::snap::{Mode, Snap};
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/snaps.cmd"));
        play(&mut app, include_str!("../examples/snap-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let p = Point::new;
        // from the end of the left side to the middle of the post, neither of them where the clicks were
        assert_eq!(app.drawing.entities.len(), 10, "the line left half drawn at the end has added nothing");
        assert_eq!(app.drawing.entities[9], Entity::Line { a: p(0.0, 60.0), b: p(50.0, 30.0) });
        assert_eq!(listed(&app).last().unwrap(), "object 10 of 10: line from 0,60 to 50,30   length 58.309518948   angle 329.036243468\u{b0}   delta 50,-30");
        // the mouse was left near the middle of the arc: that is where a click would go
        let middle = p(80.0, 40.0).polar(20.0, 45.0);
        assert_eq!(app.snap(), Some(Snap { mode: Mode::Mid, point: middle }));
        assert_ne!(app.mouse_world(), Some(middle));
    }

    #[test]
    fn the_tracking_example_lands_on_the_grid_the_axes_and_the_guides() {
        use crate::geom::sin_cos_deg;
        use crate::track::By;
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/tracking.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        assert_eq!(app.view.scale, 8.0);
        let p = Point::new;
        let line = |a: Point, b: Point| Entity::Line { a, b };
        // half the square root of three, 40 times: how far across a line of 40 at 30 degrees goes
        let across = 40.0 * sin_cos_deg(30.0).1;
        assert!((across - 34.64101615137754).abs() < 1e-13);
        assert_eq!(
            app.drawing.entities,
            [
                // two clicks some pixels off grid points
                line(p(0.0, 0.0), p(80.0, 0.0)),
                // ortho: a click up and to the right goes straight up to the grid; 25 typed with the
                // mouse out to the left goes exactly level
                line(p(80.0, 0.0), p(80.0, 30.0)),
                line(p(80.0, 30.0), p(55.0, 30.0)),
                // polar: 40 typed near the guides at 30 and 150 degrees rises exactly 20
                line(p(0.0, 0.0), p(across, 20.0)),
                line(p(80.0, 0.0), p(80.0 - across, 20.0)),
                // and the tie between those ends is level
                line(p(across, 20.0), p(80.0 - across, 20.0)),
            ]
        );
        // the lengths typed on the guides are what typing the angle gives
        let mut typed = App::new(1280, 800, 2);
        play(&mut typed, "line 0,0 @40<30\n\nline 80,0 @40<150\n\nline 80,30 @25<180\n");
        assert_eq!(typed.drawing.entities[0], app.drawing.entities[3]);
        assert_eq!(typed.drawing.entities[1], app.drawing.entities[4]);
        assert_eq!(typed.drawing.entities[2], app.drawing.entities[2]);
        // the mouse was left near the guide at 60 degrees from 55,30: a click would go onto it
        let aim = app.aim().unwrap();
        assert_eq!(aim.by, By::Polar(60.0));
        assert!((p(55.0, 30.0).angle_to(aim.point) - 60.0).abs() < 1e-12);
        assert_ne!(app.mouse_world(), Some(aim.point));
    }

    #[test]
    fn selection_lines_hold_the_left_button_and_shift() {
        let (left, x, y) = (Button::Left, 3, 4);
        assert_eq!(
            parse_line("!press 3 4"),
            Ok(vec![Event::MouseMove { x, y }, Event::MouseDown { button: left, x, y, shift: false }])
        );
        assert_eq!(
            parse_line("!shiftpress 3 4"),
            Ok(vec![Event::MouseMove { x, y }, Event::MouseDown { button: left, x, y, shift: true }])
        );
        assert_eq!(parse_line("!release 5 6"), Ok(vec![Event::MouseMove { x: 5, y: 6 }, Event::MouseUp { button: left }]));
        assert_eq!(
            parse_line("!shiftclick 3 4"),
            Ok(vec![Event::MouseMove { x, y }, Event::MouseDown { button: left, x, y, shift: true }, Event::MouseUp { button: left }])
        );
        assert_eq!(parse_line("!click 3 4").unwrap()[1], Event::MouseDown { button: left, x, y, shift: false });
        assert_eq!(parse_line("!delete"), Ok(vec![Event::Delete]));
        for bad in ["!press", "!shiftpress 1", "!release 1", "!shiftclick 1 2 3", "!delete 1"] {
            assert!(parse_line(bad).is_err(), "{bad}");
        }
    }

    /// `entity` with 150 added to every stored X, by plain addition.
    fn right_by_150(entity: &Entity) -> Entity {
        let at = |p: Point| Point::new(p.x + 150.0, p.y);
        match entity {
            Entity::Line { a, b } => Entity::Line { a: at(*a), b: at(*b) },
            Entity::Circle { center, radius } => Entity::Circle { center: at(*center), radius: *radius },
            Entity::Arc { center, radius, start, end, from, to } => {
                Entity::Arc { center: at(*center), radius: *radius, start: *start, end: *end, from: at(*from), to: at(*to) }
            }
            Entity::Polyline { verts, closed } => {
                Entity::Polyline { verts: verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect(), closed: *closed }
            }
            Entity::Dimension { a, b, at: line, kind, .. } => Entity::Dimension { a: at(*a), b: at(*b), at: at(*line), kind: *kind, style: Style::STANDARD },
            Entity::Radial { .. } | Entity::Angular { .. } | Entity::Text { .. } | Entity::Hatch { .. } | Entity::Leader { .. } | Entity::Insert { .. } => entity.clone(),
        }
    }

    #[test]
    fn the_copy_example_puts_the_copy_exactly_150_to_the_right_at_any_zoom() {
        let runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/copy.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        let app = &runs[0];
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 10);
        // the plate as typed: its outline, and a hole whose X is not a round number
        assert_eq!(e[0], Entity::straight(vec![Point::new(-60.0, -40.0), Point::new(60.0, -40.0), Point::new(60.0, 40.0), Point::new(-60.0, 40.0)], true));
        let across = 28.0 * crate::geom::sin_cos_deg(30.0).1;
        assert_eq!(e[2], Entity::Circle { center: Point::new(across, 14.0), radius: 4.0 });
        assert_ne!(across, (across * 1e6).round() / 1e6);
        // each object of the copy is its original with 150 added to every X and nothing else changed
        for i in 0..5 {
            assert_eq!(e[i + 5], right_by_150(&e[i]), "object {}", i + 6);
        }
        // the original is what stays selected
        assert_eq!(app.commands.selection(), [0, 1, 2, 3, 4]);
        // list went through all ten, each original followed by its copy
        let numbers: Vec<String> = listed(app).iter().map(|l| l.split(':').next().unwrap().to_string()).collect();
        let want: Vec<String> = [1, 6, 2, 7, 3, 8, 4, 9, 5, 10].iter().map(|i| format!("object {i} of 10")).collect();
        assert_eq!(numbers, want);
        // and all of it is the same whatever the zoom was
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, app.drawing.entities);
            assert_eq!(listed(other), listed(app));
            assert_eq!(other.commands.selection(), app.commands.selection());
        }
    }

    #[test]
    fn the_select_clicks_example_selects_with_the_mouse_then_deletes_and_moves() {
        use crate::app::SelectionBox;
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/copy.cmd"));
        let before = app.drawing.entities.clone();
        let from = app.commands.log.len();
        play(&mut app, include_str!("../examples/select-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        // what the mouse did, as the history tells it
        let said: Vec<&str> = app.commands.log[from..].iter().map(|l| l.text.as_str()).filter(|t| t.contains("selection") || t.contains("Selection") || t.contains("Deleted") || t.contains("Moved")).collect();
        assert_eq!(
            said,
            [
                "Selection cleared.",
                "Window 120.125,20.125 to 180.125,7.625: 2 objects inside, 2 added; 2 in the selection.",
                "Object 9 (circle) dropped; 1 in the selection.",
                "Deleted 1 object; 9 left.",
                "Object 9 (polyline) selected; 1 in the selection.",
                "Moved 1 object by 0,55.",
            ]
        );
        // the right hole of the copy is gone, its slot is 55 higher, and nothing else has changed
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 9);
        assert_eq!(e[..7], before[..7]);
        assert_eq!(e[7], before[8]);
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: Point::new(x, y), bulge };
        assert_eq!(e[8], Entity::Polyline { verts: vec![v(130.0, 25.0, 0.0), v(170.0, 25.0, 1.0), v(170.0, 35.0, 0.0), v(130.0, 35.0, 1.0)], closed: true });
        assert_eq!(app.commands.selection(), [8]);
        // the script stops with a crossing box half dragged: from pixel 1180,500 up and to the left
        // to 880,330, over the corner of the copy's outline and the edge of its bore
        assert_eq!(
            app.selection_box(),
            Some(SelectionBox { from: Point::new(220.125, -48.625), to: Point::new(145.125, -6.125), crossing: true, remove: false })
        );
        assert_eq!(app.marked(), [5, 6]);
        assert_eq!(app.commands.prompt(), "Command:");
    }

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
        Entity::Line { a: Point::new(x0, y0), b: Point::new(x1, y1) }
    }

    /// The two ends of an arc.
    fn arc_ends(e: &Entity) -> (Point, Point) {
        let Entity::Arc { from, to, .. } = e else { panic!("{e:?} is no arc") };
        (*from, *to)
    }

    /// The same script after three different views.
    fn at_three_zooms(script: &str) -> Vec<App> {
        ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, script);
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect()
    }

    #[test]
    fn the_trim_example_cuts_at_the_points_worked_out_by_hand_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/trim.cmd"));
        let e = &runs[0].drawing.entities;
        assert_eq!(e.len(), 7);
        // 1. the circle about 0,0 cut by the upright at x = 30, and the upright by what is left
        assert!(matches!(e[0], Entity::Arc { center, radius, .. } if center == Point::new(0.0, 0.0) && radius == 50.0));
        assert_eq!(arc_ends(&e[0]), (Point::new(30.0, 40.0), Point::new(30.0, -40.0)));
        assert_eq!(e[1], line(30.0, -40.0, 30.0, 40.0));
        // 2. the sloping line in two pieces that end on the circle about 150,0, and the circle
        // between those ends
        assert_eq!(e[3], line(90.0, -70.0, 120.0, -40.0));
        assert_eq!(e[4], line(190.0, 30.0, 220.0, 60.0));
        assert_eq!(arc_ends(&e[2]), (Point::new(190.0, 30.0), Point::new(120.0, -40.0)));
        // 3. the line and the half circle about 300,0, both ending on the one point they share
        assert_eq!(e[6], line(370.0, 10.0, 330.0, 40.0));
        assert_eq!(arc_ends(&e[5]), (Point::new(350.0, 0.0), Point::new(330.0, 40.0)));
        // said as it went: the places are the meeting points in full, and the one arc end that
        // an angle cannot put on its point says how far off it is
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.contains("trimmed")).collect();
        assert_eq!(
            said,
            [
                "Object 1 (circle) trimmed between 30,-40 and 30,40; it is now an arc.",
                "Object 2 (line) trimmed at 30,40.",
                "Object 2 (line) trimmed at 30,-40.",
                "Object 4 (line) trimmed between 120,-40 and 190,30; the piece beyond is object 5.",
                "Object 3 (circle) trimmed between 120,-40 and 190,30; it is now an arc.",
                "Object 7 (line) trimmed at 330,40.",
                "Object 6 (arc) trimmed at 330,40.",
            ]
        );
        // list went through all seven
        let numbers: Vec<String> = listed(&runs[0]).iter().map(|l| l.split(':').next().unwrap().to_string()).collect();
        assert_eq!(numbers, (1..=7).map(|i| format!("object {i} of 7")).collect::<Vec<_>>());
        assert!(listed(&runs[0])[1].starts_with("object 2 of 7: line from 30,-40 to 30,40 "));
        assert!(listed(&runs[0])[2].ends_with("from 190,30 to 120,-40"));
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_extend_example_stops_each_end_at_the_first_boundary_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/extend.cmd"));
        let e = &runs[0].drawing.entities;
        assert_eq!(e.len(), 5);
        // the line through the circle from its first crossing on to its second; the level line
        // to the top of the circle; the boundaries untouched
        assert_eq!(e[0], Entity::Circle { center: Point::new(0.0, 0.0), radius: 50.0 });
        assert_eq!(e[1], line(-70.0, -60.0, 30.0, 40.0));
        assert_eq!(e[2], line(-90.0, 50.0, 0.0, 50.0));
        assert_eq!(e[4], line(180.0, -70.0, 180.0, 70.0));
        // the quarter circle, each end on the crossing it came to first
        assert_eq!(arc_ends(&e[3]), (Point::new(180.0, 40.0), Point::new(180.0, -40.0)));
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.contains("extended")).collect();
        assert_eq!(
            said,
            [
                "Object 2 (line) extended to -40,-30.",
                "Object 2 (line) extended to 30,40.",
                "Object 3 (line) extended to 0,50.",
                "Object 4 (arc) extended to 180,40.",
                "Object 4 (arc) extended to 180,-40.",
            ]
        );
        assert_eq!(listed(&runs[0]).len(), 3);
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_refused_example_says_why_six_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/trim-refused.cmd");
        // up to the first list ends: the drawing before anything is asked of it
        let asked = script.find("select 50,0").unwrap();
        play(&mut app, &script[..asked]);
        let before = app.drawing.entities.clone();
        let listed_before = listed(&app);
        assert_eq!((before.len(), listed_before.len()), (6, 6));
        play(&mut app, &script[asked..]);
        assert_eq!(
            errors(&app),
            [
                "Object 2 (line) carried on from its end at -70,60 never meets a boundary. Nothing changed.",
                "Object 3 (line) carried on from its end at -70,-60 never meets a boundary. Nothing changed.",
                "Object 4 (arc) carried on round from its end at 150,50 meets no boundary before it is back at its other end. Nothing changed.",
                "Object 1 (circle) has no end to carry on. Nothing changed.",
                "Object 1 (circle) meets the boundaries at one point only, 0,-50; a piece of a circle lies between two. Nothing changed.",
                "Object 2 (line) is not crossed by a boundary between its ends, so there is no piece to cut off. Nothing changed.",
            ]
        );
        assert_eq!(app.drawing.entities, before);
        // and list prints the same six lines twice over
        assert_eq!(listed(&app), [listed_before.clone(), listed_before].concat());
    }

    #[test]
    fn the_trim_clicks_example_opens_a_crossroads_with_the_mouse() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/trim-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 12);
        // each road line in two pieces, either side of the crossing
        let roads = [
            line(-70.0, 20.0, -20.0, 20.0),
            line(-70.0, -20.0, -20.0, -20.0),
            line(-20.0, -70.0, -20.0, -20.0),
            line(20.0, -70.0, 20.0, -20.0),
        ];
        let beyond = [line(20.0, 20.0, 70.0, 20.0), line(20.0, -20.0, 70.0, -20.0), line(-20.0, 20.0, -20.0, 70.0), line(20.0, 20.0, 20.0, 70.0)];
        assert_eq!(e[..4], roads);
        assert_eq!(e[5..9], beyond);
        // the circle in three arcs, each from the edge of one road to the edge of the next; the
        // one across the road to the south is still whole
        let far = 3200f64.sqrt();
        let at = Point::new;
        assert_eq!(arc_ends(&e[4]), (at(far, 20.0), at(20.0, far)));
        assert_eq!(arc_ends(&e[9]), (at(-far, -20.0), at(far, -20.0)));
        assert_eq!(arc_ends(&e[10]), (at(-20.0, far), at(-far, 20.0)));
        // the stop line, carried on both ways to the edges of the road
        assert_eq!(e[11], line(30.0, -20.0, 30.0, 20.0));
        // the boundaries are the eight pieces of road, and the script stops with trim asking and
        // the mouse over the piece of the circle that crosses the road to the south
        assert_eq!(app.commands.selection(), [0, 1, 2, 3, 5, 6, 7, 8]);
        assert_eq!(app.commands.prompt(), "trim - click the piece to cut off (or type a point on it; Enter ends):");
        let (piece, added) = app.piece().expect("a piece under the mouse");
        assert!(!added);
        assert_eq!(arc_ends(&piece), (at(-20.0, -far), at(20.0, -far)));
    }

    #[test]
    fn the_offset_example_makes_the_copies_worked_out_by_hand_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/offset.cmd"));
        let e = &runs[0].drawing.entities;
        let at = Point::new;
        assert_eq!(e.len(), 21);
        // 1. the 3-4-5 line 5 to each side, and through -6,8
        assert_eq!(e[1..4], [line(-3.0, 4.0, 37.0, 34.0), line(3.0, -4.0, 43.0, 26.0), line(-6.0, 8.0, 34.0, 38.0)]);
        // 2. the circle 5 inside, 5 outside, and through 103,24
        let radii: Vec<f64> = e[5..8].iter().map(|c| if let Entity::Circle { radius, .. } = c { *radius } else { f64::NAN }).collect();
        assert_eq!(radii, [20.0, 30.0, 5.0]);
        // 3. the arc 10 outside and 25 inside: the same angles, the ends on the same lines from the centre
        let Entity::Arc { start, end, .. } = e[8] else { panic!("{:?}", e[8]) };
        assert_eq!(e[9], Entity::Arc { center: at(200.0, 0.0), radius: 60.0, start, end, from: at(236.0, 48.0), to: at(152.0, 36.0) });
        assert_eq!(e[10], Entity::Arc { center: at(200.0, 0.0), radius: 25.0, start, end, from: at(215.0, 20.0), to: at(180.0, 15.0) });
        // 4. the slot 2 outside and 3 inside: half circles still
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: at(x, y), bulge };
        assert_eq!(e[12], Entity::Polyline { verts: vec![v(90.0, -82.0, 0.0), v(150.0, -82.0, 1.0), v(150.0, -62.0, 0.0), v(90.0, -62.0, 1.0)], closed: true });
        assert_eq!(e[13], Entity::Polyline { verts: vec![v(90.0, -77.0, 0.0), v(150.0, -77.0, 1.0), v(150.0, -67.0, 0.0), v(90.0, -67.0, 1.0)], closed: true });
        // 5. the plate: 6 inside, 15 inside where its short side has closed up, 6 outside, and through 50,-212
        let plate = |corners: &[(f64, f64)]| Entity::straight(corners.iter().map(|&(x, y)| at(x, y)).collect(), true);
        assert_eq!(e[15], plate(&[(6.0, -194.0), (90.0, -194.0), (94.0, -191.0), (94.0, -146.0), (6.0, -146.0)]));
        assert_eq!(e[16], plate(&[(15.0, -185.0), (85.0, -185.0), (85.0, -155.0), (15.0, -155.0)]));
        assert_eq!(e[17], plate(&[(-6.0, -206.0), (94.0, -206.0), (106.0, -197.0), (106.0, -134.0), (-6.0, -134.0)]));
        assert_eq!(e[18], plate(&[(-12.0, -212.0), (96.0, -212.0), (112.0, -200.0), (112.0, -128.0), (-12.0, -128.0)]));
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.starts_with("Object ")).collect();
        // 6. the bitten plate 6 outside: a quarter circle of radius 6 about each corner of the bite
        let Entity::Polyline { verts, closed: true } = &e[20] else { panic!("{:?}", e[20]) };
        let places: Vec<Point> = verts.iter().map(|v| v.p).collect();
        let want = [(-6.0, -306.0), (40.0, -306.0), (46.0, -300.0), (54.0, -300.0), (60.0, -306.0), (106.0, -306.0), (106.0, -234.0), (-6.0, -234.0)];
        assert_eq!(places, want.map(|(x, y)| at(x, y)));
        let quarter = 2f64.sqrt() - 1.0;
        assert!((verts[1].bulge - quarter).abs() < 1e-15 && verts[2].bulge == -1.0 && (verts[3].bulge - quarter).abs() < 1e-15, "{verts:?}");
        assert_eq!(said.len(), 15);
        assert_eq!(said[2], "Object 1 (line) offset through -6,8, 10 from it: the new line is object 4.");
        assert_eq!(said[11], "Object 15 (polyline) offset by 15: the new polyline is object 17. Side 2 closed up at that distance and is left out.");
        assert!(said[14].ends_with("2 corners are rounded: the sides either side of them, carried on, no longer meet."), "{}", said[14]);
        // list went through all fifteen copies
        let numbers: Vec<String> = listed(&runs[0]).iter().map(|l| l.split(' ').nth(1).unwrap().to_string()).collect();
        assert_eq!(numbers, ["2", "3", "4", "6", "7", "8", "10", "11", "13", "14", "16", "17", "18", "19", "21"]);
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_offset_refused_example_says_why_six_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/offset-refused.cmd");
        // up to the first list ends: the drawing before anything is asked of it
        let asked = script.find("offset 8").unwrap();
        play(&mut app, &script[..asked]);
        let before = app.drawing.entities.clone();
        let listed_before = listed(&app);
        assert_eq!((before.len(), listed_before.len()), (5, 5));
        play(&mut app, &script[asked..]);
        assert_eq!(
            errors(&app),
            [
                "Object 1 (circle) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.",
                "Object 2 (arc) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.",
                "Object 3 (polyline) offset by 30 to that side leaves nothing: every side of it has closed up by then. Nothing changed.",
                "Object 4 (polyline) cannot be offset by 3 to that side: near 60,-79 the copy would pass closer than that to another part of the outline, which pinches shut or doubles back there. Nothing changed.",
                "Object 5 (line) passes through that point, 220,15, so it names no side of it; give a point to one side. Nothing changed.",
                "Object 1 (circle) has its center at that point, 0,0, and nothing round a center goes through it. Nothing changed.",
            ]
        );
        assert_eq!(app.drawing.entities, before);
        // and list prints the same five objects twice over
        assert_eq!(listed(&app), [listed_before.clone(), listed_before].concat());
    }

    #[test]
    fn the_offset_clicks_example_puts_a_border_round_each_shape_with_the_mouse() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/offset-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let e = &app.drawing.entities;
        let at = Point::new;
        assert_eq!(e.len(), 8);
        // inside the plate, outside the hole, outside the slot
        assert_eq!(e[3], Entity::straight(vec![at(-95.0, -45.0), at(95.0, -45.0), at(95.0, 45.0), at(-95.0, 45.0)], true));
        assert_eq!(e[4], Entity::Circle { center: at(-50.0, 0.0), radius: 25.0 });
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: at(x, y), bulge };
        assert_eq!(e[5], Entity::Polyline { verts: vec![v(20.0, -15.0, 0.0), v(60.0, -15.0, 1.0), v(60.0, 15.0, 0.0), v(20.0, 15.0, 1.0)], closed: true });
        // the centre line: the copy of the line above the plate through the centre of the hole,
        // which the click on the hole's outline gave by a snap
        assert_eq!(e[7], line(-100.0, 0.0, 100.0, 0.0));
        assert!(app.commands.log.iter().any(|l| l.text == "offset - point the copy goes through: cen -50,0"));
        // the script stops with offset asking for a side, the slot picked and the mouse inside
        // it: the slot is marked, and the copy a click would make, 5 inside it, is shown
        assert_eq!(app.commands.prompt(), "offset - click the side to put the copy on (or type a point on that side):");
        assert_eq!(app.marked(), [2]);
        let aim = app.aim().expect("the mouse is over the drawing");
        let inside = Entity::Polyline { verts: vec![v(20.0, -5.0, 0.0), v(60.0, -5.0, 1.0), v(60.0, 5.0, 0.0), v(20.0, 5.0, 1.0)], closed: true };
        assert_eq!(app.commands.carried(aim.point, &app.drawing), [inside]);
    }

    /// The arc about a centre from one point of it counterclockwise to another.
    fn arc(center: (f64, f64), radius: f64, from: (f64, f64), to: (f64, f64)) -> Entity {
        let (center, from, to) = (Point::new(center.0, center.1), Point::new(from.0, from.1), Point::new(to.0, to.1));
        Entity::Arc { center, radius, start: center.angle_to(from), end: center.angle_to(to), from, to }
    }

    #[test]
    fn the_fillet_example_touches_at_the_points_worked_out_by_hand_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/fillet.cmd"));
        let e = &runs[0].drawing.entities;
        assert_eq!(e.len(), 24);
        // 1. the square corner at 100,0, radius 10
        assert_eq!(e[..3], [line(0.0, 0.0, 90.0, 0.0), line(100.0, 10.0, 100.0, 60.0), arc((90.0, 10.0), 10.0, (90.0, 0.0), (100.0, 10.0))]);
        // 2. the 3-4-5 corner at 0,100 that neither line reached, radius 5
        assert_eq!(e[3..6], [line(10.0, 100.0, 100.0, 100.0), line(6.0, 108.0, 60.0, 180.0), arc((10.0, 105.0), 5.0, (6.0, 108.0), (10.0, 100.0))]);
        // 3. outside the quarter circle and above the line, radius 15
        assert_eq!(e[6], arc((200.0, 0.0), 50.0, (230.0, 40.0), (200.0, 50.0)));
        assert_eq!(e[7..9], [line(239.0, 37.0, 280.0, 37.0), arc((239.0, 52.0), 15.0, (230.0, 40.0), (239.0, 37.0))]);
        // 4. inside the quarter circle and below the line, radius 10
        assert_eq!(e[9], arc((200.0, -100.0), 50.0, (250.0, -100.0), (230.0, -60.0)));
        assert_eq!(e[10..12], [line(190.0, -58.0, 224.0, -58.0), arc((224.0, -68.0), 10.0, (230.0, -60.0), (224.0, -58.0))]);
        // 5. outside two arcs, radius 65
        assert_eq!(e[12], arc((517.0, 156.0), 130.0, (439.0, 52.0), (517.0, 26.0)));
        assert_eq!(e[13], arc((350.0, 120.0), 65.0, (350.0, 55.0), (375.0, 60.0)));
        assert_eq!(e[14], arc((400.0, 0.0), 65.0, (439.0, 52.0), (375.0, 60.0)));
        // 6. radius 0: both carried on to 80,-140
        assert_eq!(e[15..17], [line(0.0, -200.0, 80.0, -140.0), line(100.0, -200.0, 80.0, -140.0)]);
        // 7. the plate: two corners rounded at 10, one cut off by 5 and 3, one from 10 up at 30 degrees
        let Entity::Polyline { verts, closed: true } = &e[17] else { panic!("{:?}", e[17]) };
        let places: Vec<(f64, f64)> = verts.iter().map(|v| (v.p.x, v.p.y)).collect();
        let reach = 200.0 + 10.0 * (0.5 / 0.75f64.sqrt());
        assert_eq!(places, [(200.0, -250.0), (reach, -260.0), (290.0, -260.0), (300.0, -250.0), (300.0, -210.0), (290.0, -200.0), (205.0, -200.0), (200.0, -203.0)]);
        assert!((reach - (200.0 + 10.0 * 30f64.to_radians().tan())).abs() < 1e-13);
        let bulges: Vec<f64> = verts.iter().map(|v| v.bulge).collect();
        assert_eq!(bulges, [0.0, 0.0, 0.41421356237309503, 0.0, 0.41421356237309503, 0.0, 0.0, 0.0]);
        // 8. chamfered 5 and 3; 9. from 12 along at 45 degrees, with the pieces beyond the crossing gone
        assert_eq!(e[18..21], [line(0.0, -300.0, 95.0, -300.0), line(100.0, -297.0, 100.0, -240.0), line(95.0, -300.0, 100.0, -297.0)]);
        assert_eq!(e[21..], [line(330.0, -300.0, 388.0, -300.0), line(400.0, -288.0, 400.0, -240.0), line(388.0, -300.0, 400.0, -288.0)]);
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.starts_with("Object")).collect();
        assert_eq!(said.len(), 12);
        assert_eq!(
            said[2],
            "Objects 8 (line) and 7 (arc) filleted with a radius of 15: they now end at 239,37 and 230,40, and the arc between those points, about 239,52, is object 9."
        );
        assert_eq!(said[5], "Objects 16 (line) and 17 (line) now end in a sharp corner at 80,-140.");
        // list went through every object, the plate once
        let numbers: Vec<String> = listed(&runs[0]).iter().map(|l| l.split(' ').nth(1).unwrap().to_string()).collect();
        assert_eq!(numbers, (1..=24).map(|n| n.to_string()).collect::<Vec<_>>());
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_fillet_refused_example_says_why_ten_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/fillet-refused.cmd");
        // up to the first list ends: the drawing before anything is asked of it
        let asked = script.find("fillet 80").unwrap();
        play(&mut app, &script[..asked]);
        let before = app.drawing.entities.clone();
        let listed_before = listed(&app);
        assert_eq!((before.len(), listed_before.len()), (10, 10));
        play(&mut app, &script[asked..]);
        assert_eq!(
            errors(&app),
            [
                "Objects 1 (line) and 2 (line) are parallel: carried on they never meet, so there is no corner to round. Nothing changed.",
                "Objects 3 (line) and 4 (line) cannot be filleted with a radius of 80: the arc would touch object 4 (line) 80 from the corner at 300,0, and it ends 60 from there. Nothing changed.",
                "Sides 1 and 2 of object 10 (polyline) cannot be filleted with a radius of 80: the arc would touch side 2 80 from the corner at 400,-130, and it ends 60 from there. Nothing changed.",
                "Objects 6 (line) and 5 (arc) meet at 0,-50 running along each other, not at an angle: there is no corner there to round. Nothing changed.",
                "Objects 7 (line) and 5 (arc) cannot be filleted with a radius of 5: no arc that size fits in the corner between them. Nothing changed.",
                "Object 8 (circle) has no end to cut back or carry on: fillet works on lines, arcs and the corners of polylines. Nothing changed.",
                "Sides 1 and 3 of object 10 (polyline) do not share a corner: point at two sides that follow each other. Nothing changed.",
                "Objects 3 (line) and 4 (line) cannot be chamfered by 5 and 70: the cut would reach object 4 (line) 70 from the corner at 300,0, and it ends 60 from there. Nothing changed.",
                "Object 5 (arc) is not straight: chamfer cuts the corner between two lines, or two straight sides of a polyline. Nothing changed.",
                "Objects 3 (line) and 4 (line) cannot be chamfered by 10 at 90 degrees: a cut that leaves object 3 (line) at that angle never reaches object 4 (line). Nothing changed.",
            ]
        );
        assert_eq!(app.drawing.entities, before);
        // and list prints the same ten objects twice over
        assert_eq!(listed(&app), [listed_before.clone(), listed_before].concat());
    }

    #[test]
    fn the_fillet_clicks_example_rounds_and_cuts_corners_with_the_mouse() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/fillet-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 4);
        // the plate: its right-hand corners rounded at 15, its top left cut off 10 along and 20 down
        let quarter = 0.41421356237309503;
        let v = |x: f64, y: f64, bulge: f64| Vertex { p: Point::new(x, y), bulge };
        let verts = vec![
            v(-100.0, -50.0, 0.0),
            v(85.0, -50.0, quarter),
            v(100.0, -35.0, 0.0),
            v(100.0, 35.0, quarter),
            v(85.0, 50.0, 0.0),
            v(-90.0, 50.0, 0.0),
            v(-100.0, 30.0, 0.0),
        ];
        assert_eq!(e[0], Entity::Polyline { verts, closed: true });
        // the cross: the right of one line and the top of the other, and the arc between them
        assert_eq!(e[1..], [line(10.0, 0.0, 40.0, 0.0), line(0.0, 10.0, 0.0, 30.0), arc((10.0, 10.0), 10.0, (0.0, 10.0), (10.0, 0.0))]);
        // the script stops with fillet asking for the second side, the left side of the plate
        // pointed at and the mouse over its bottom side: the plate is marked, and the arc a
        // click would put in that corner is shown
        assert_eq!(app.commands.prompt(), "fillet - click the second, on the piece to keep (or type a point on it):");
        assert_eq!(app.marked(), [0]);
        assert_eq!(app.piece(), Some((arc((-85.0, -35.0), 15.0, (-100.0, -35.0), (-85.0, -50.0)), true)));
    }

    fn outline(corners: &[(f64, f64, f64)], closed: bool) -> Entity {
        Entity::Polyline { verts: corners.iter().map(|&(x, y, bulge)| Vertex { p: Point::new(x, y), bulge }).collect(), closed }
    }

    /// The numbers of the objects `list` printed, in the order it printed them.
    fn numbers_listed(app: &App) -> Vec<usize> {
        listed(app).iter().map(|l| l.split(' ').nth(1).unwrap().parse().unwrap()).collect()
    }

    #[test]
    fn the_break_example_ends_its_pieces_on_the_points_worked_out_by_hand_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/break.cmd"));
        let e = &runs[0].drawing.entities;
        assert_eq!(e.len(), 15);
        // 1. the level line at 40,0
        assert_eq!((&e[0], &e[9]), (&line(0.0, 0.0, 40.0, 0.0), &line(40.0, 0.0, 100.0, 0.0)));
        // 2. the sloping line with the piece from 15,40 to 45,80 gone
        assert_eq!((&e[1], &e[10]), (&line(0.0, 20.0, 15.0, 40.0), &line(45.0, 80.0, 60.0, 100.0)));
        // 3. at the crossing with the level line, which is left alone
        assert_eq!((&e[2], &e[11]), (&line(120.0, 0.0, 150.0, 40.0), &line(150.0, 40.0, 180.0, 80.0)));
        assert_eq!(e[3], line(110.0, 40.0, 190.0, 40.0));
        // 4. at the point of the line nearest 135,-59.5
        assert_eq!((&e[4], &e[12]), (&line(120.0, -80.0, 135.24, -59.68), &line(135.24, -59.68, 150.0, -40.0)));
        // 5. the quarter circle at 340,30
        assert_eq!(e[5], arc((300.0, 0.0), 50.0, (350.0, 0.0), (340.0, 30.0)));
        assert_eq!(e[13], arc((300.0, 0.0), 50.0, (340.0, 30.0), (300.0, 50.0)));
        // 6. the half circle with the piece from 340,-70 to 270,-60 gone
        assert_eq!(e[6], arc((300.0, -100.0), 50.0, (350.0, -100.0), (340.0, -70.0)));
        assert_eq!(e[14], arc((300.0, -100.0), 50.0, (270.0, -60.0), (250.0, -100.0)));
        // 7 and 8. the circles: what is left runs counterclockwise from the second point to the first
        assert_eq!(e[7], arc((450.0, 0.0), 50.0, (450.0, 50.0), (500.0, 0.0)));
        assert_eq!(e[8], arc((450.0, -120.0), 50.0, (500.0, -120.0), (450.0, -70.0)));
        // every object is listed before, and its pieces after
        assert_eq!(numbers_listed(&runs[0]), [1, 1, 10, 2, 2, 11, 3, 3, 12, 5, 5, 13, 6, 6, 14, 7, 7, 15, 8, 8, 9, 9]);
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.starts_with("Object")).collect();
        assert_eq!(said.len(), 8);
        assert_eq!(said[2], "Object 3 (line) broken at 150,40: it now runs from 120,0 to 150,40, and the piece beyond, from 150,40 to 180,80, is object 12.");
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_break_refused_example_says_why_eight_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/break-refused.cmd");
        // up to the first list ends: the drawing before anything is asked of it
        let asked = script.find("# refused").unwrap();
        play(&mut app, &script[..asked]);
        let before = app.drawing.entities.clone();
        let listed_before = listed(&app);
        assert_eq!((before.len(), listed_before.len()), (4, 4));
        play(&mut app, &script[asked..]);
        assert_eq!(
            errors(&app),
            [
                "100,0 is an end of object 1 (line), and a break there cuts nothing off. Nothing changed.",
                "The point of object 1 (line) nearest 120,5 is its end at 100,0, and a break there cuts nothing off. Nothing changed.",
                "Those two points take in the whole of object 1 (line), from end to end; delete takes an object out whole. Nothing changed.",
                "Object 3 (circle) cannot be broken at one point: it would still be the whole circle. Give a second point, and the piece counterclockwise from the first to the second is taken out. Nothing changed.",
                "Both points are at 250,0 on object 3 (circle); the piece of a circle that is taken out lies between two different points. Nothing changed.",
                "200,0 is the center of object 3 (circle), as near one point of it as another; give a point on it. Nothing changed.",
                "Object 4 (polyline) cannot be broken: break cuts lines, arcs and circles. Explode it first, then break the side. Nothing changed.",
                "The point of object 2 (arc) nearest -40,130 is its end at 0,150, and a break there cuts nothing off. Nothing changed.",
            ]
        );
        assert_eq!(app.drawing.entities, before);
        // and list prints the same four objects twice over
        assert_eq!(listed(&app), [listed_before.clone(), listed_before].concat());
    }

    #[test]
    fn the_join_example_makes_one_object_of_each_set_of_pieces_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/join.cmd"));
        let quarter = 0.41421356237309503;
        assert_eq!(
            runs[0].drawing.entities,
            [
                // 1. one line, the way the first of the two ran
                line(0.0, 0.0, 100.0, 0.0),
                // 2. a corner
                outline(&[(0.0, 30.0, 0.0), (60.0, 30.0, 0.0), (60.0, 70.0, 0.0)], false),
                // 3. the plate, from the first of its five pieces on round
                outline(&[(250.0, 10.0, 0.0), (250.0, 60.0, 0.0), (150.0, 60.0, 0.0), (150.0, 0.0, 0.0), (240.0, 0.0, quarter)], true),
                // 4. one arc
                arc((350.0, 0.0), 50.0, (400.0, 0.0), (350.0, 50.0)),
                // 5. the slot
                outline(&[(0.0, -100.0, 0.0), (80.0, -100.0, 1.0), (80.0, -70.0, 0.0), (0.0, -70.0, 1.0)], true),
                // 6. the polyline with the half circle on its end, travelled clockwise
                outline(&[(200.0, -100.0, 0.0), (250.0, -100.0, 0.0), (250.0, -70.0, -1.0), (250.0, -40.0, 0.0)], false),
                // 7. the sloping line, broken and joined again
                line(320.0, -100.0, 350.0, -60.0),
            ]
        );
        // every piece is listed before, and what they made after
        assert_eq!(numbers_listed(&runs[0]), [1, 2, 1, 2, 3, 2, 3, 4, 5, 6, 7, 3, 4, 5, 4, 5, 6, 7, 8, 5, 6, 7, 6, 7, 7, 8, 7]);
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.contains(" joined into ")).collect();
        assert_eq!(
            said,
            [
                "Objects 1 and 2 joined into one line from 0,0 to 100,0: it is object 1 of 17.",
                "Objects 2 and 3 joined into one open polyline of 2 sides: it is object 2 of 16.",
                "Objects 3, 4, 5, 6 and 7 joined into one closed polyline of 5 sides: it is object 3 of 12.",
                "Objects 4 and 5 joined into one arc from 400,0 round to 350,50, about 350,0: it is object 4 of 11.",
                "Objects 5, 6, 7 and 8 joined into one closed polyline of 4 sides: it is object 5 of 8.",
                "Objects 6 and 7 joined into one open polyline of 3 sides: it is object 6 of 7.",
                "Objects 7 and 8 joined into one line from 320,-100 to 350,-60: it is object 7 of 7.",
            ]
        );
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_join_refused_example_says_why_eleven_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/join-refused.cmd");
        let asked = script.find("# refused").unwrap();
        play(&mut app, &script[..asked]);
        let before = app.drawing.entities.clone();
        let listed_before = listed(&app);
        assert_eq!((before.len(), listed_before.len()), (23, 23));
        play(&mut app, &script[asked..]);
        assert_eq!(
            errors(&app),
            [
                "Object 1 (line) ends at 100,0 and object 2 (line) at 100.001,0: those ends are 0.001 apart and do not touch. Ends are joined only where they are the same point. Nothing changed.",
                "Object 3 (line) ends at 100,-40 and object 4 (line) at 100.00000000000001,-40: those ends are 0.0000000000000142 apart and do not touch. Ends are joined only where they are the same point. Nothing changed.",
                "Object 5 (line) and object 6 (line) overlap: both run from 240,0 to 260,0. Pieces that lie over each other are not joined. Nothing changed.",
                "Object 7 (line) and object 8 (line) overlap: both run from 250,-40 to 300,-40. Pieces that lie over each other are not joined. Nothing changed.",
                "Object 9 (arc) and object 10 (arc) overlap: both run from 230,-60 to 200,-50. Pieces that lie over each other are not joined. Nothing changed.",
                "Object 12 (line) ends at 450,0, which is on object 11 (line) but is not an end of it; objects are joined end to end. Break object 11 there first. Nothing changed.",
                "3 ends meet at 450,-60, of objects 13, 14 and 15; a join takes two ends at a point, one arriving and one leaving. Nothing changed.",
                "Object 16 (circle) has no end to join anything to. Nothing changed.",
                "Object 18 (polyline) is closed, so it has no end to join anything to. Nothing changed.",
                "Objects 20, 21 and 22 close up by themselves, which leaves no end for the others to join. Nothing changed.",
                "Object 1 (line) is one piece already; explode takes polylines and inserted blocks apart. Nothing changed.",
            ]
        );
        assert_eq!(app.drawing.entities, before);
        // and list prints the same twenty-three objects twice over
        assert_eq!(listed(&app), [listed_before.clone(), listed_before].concat());
    }

    #[test]
    fn the_explode_example_gives_each_side_back_between_the_same_vertices_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/explode.cmd"));
        let quarter = 0.41421356237309503;
        assert_eq!(
            runs[0].drawing.entities,
            [
                // 1. the rectangle: its first side in its place
                line(0.0, 0.0, 100.0, 0.0),
                // 2. the plate, exploded and joined again: as it was
                outline(&[(150.0, 0.0, 0.0), (240.0, 0.0, quarter), (250.0, 10.0, 0.0), (250.0, 50.0, quarter), (240.0, 60.0, 0.0), (150.0, 60.0, 0.0)], true),
                // 3. the slot and 4. the open polyline: their first sides in their places
                line(0.0, -100.0, 80.0, -100.0),
                line(150.0, -70.0, 200.0, -70.0),
                // the other sides of the rectangle
                line(100.0, 0.0, 100.0, 60.0),
                line(100.0, 60.0, 0.0, 60.0),
                line(0.0, 60.0, 0.0, 0.0),
                // of the slot
                arc((80.0, -85.0), 15.0, (80.0, -100.0), (80.0, -70.0)),
                line(80.0, -70.0, 0.0, -70.0),
                arc((0.0, -85.0), 15.0, (0.0, -70.0), (0.0, -100.0)),
                // and of the open polyline, whose clockwise half circle is an arc between the same two ends
                arc((200.0, -85.0), 15.0, (200.0, -100.0), (200.0, -70.0)),
                line(200.0, -100.0, 150.0, -100.0),
            ]
        );
        // the sides of the plate, as they were listed between its explode and its join
        let all = listed(&runs[0]);
        assert_eq!(
            all[6..12],
            [
                "object 2 of 12: line from 150,0 to 240,0   length 90   angle 0\u{b0}   delta 90,0",
                "object 8 of 12: arc   center 240,10   radius 10   start angle 270\u{b0}   end angle 0\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 240,0 to 250,10",
                "object 9 of 12: line from 250,10 to 250,50   length 40   angle 90\u{b0}   delta 0,40",
                "object 10 of 12: arc   center 240,50   radius 10   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 250,50 to 240,60",
                "object 11 of 12: line from 240,60 to 150,60   length 90   angle 180\u{b0}   delta -90,0",
                "object 12 of 12: line from 150,60 to 150,0   length 60   angle 270\u{b0}   delta 0,-60",
            ]
        );
        // the plate lists the same before it was exploded and after it was joined again
        let plate = |from: usize| -> Vec<String> {
            let start = runs[0].commands.log.iter().enumerate().filter(|(_, l)| l.text.starts_with("object 2 of 7: polyline")).map(|(i, _)| i).nth(from).unwrap();
            runs[0].commands.log[start..start + 8].iter().map(|l| l.text.clone()).collect()
        };
        assert_eq!(plate(0), plate(1));
        assert!(plate(0)[7].starts_with("  total length"));
        assert_eq!(numbers_listed(&runs[0]), [1, 1, 5, 6, 7, 2, 2, 8, 9, 10, 11, 12, 2, 3, 3, 8, 9, 10, 4, 4, 11, 12]);
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_break_clicks_example_breaks_explodes_and_joins_with_the_mouse() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/break-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        // three sides of the plate as one polyline, the level line in two pieces that meet where
        // the upright crosses it, and the fourth side on its own
        assert_eq!(
            app.drawing.entities,
            [
                outline(&[(-100.0, -50.0, 0.0), (100.0, -50.0, 0.0), (100.0, 50.0, 0.0), (-100.0, 50.0, 0.0)], false),
                line(-70.0, 0.0, 0.0, 0.0),
                line(0.0, -30.0, 0.0, 20.0),
                Entity::Circle { center: Point::new(60.0, 20.0), radius: 20.0 },
                line(0.0, 0.0, 50.0, 0.0),
                line(-100.0, 50.0, -100.0, -50.0),
            ]
        );
        assert!(app.commands.log.iter().any(|l| l.text == "break - the point to break it at: int 0,0"));
        // the script stops with break asking for its second point on the circle, the first at
        // its top and the mouse at its left: the piece a click would take out is the quarter
        // counterclockwise from the one to the other, between the points of the circle nearest
        // the two clicks
        assert_eq!(app.commands.prompt(), "break - second point; the piece counterclockwise from the first to it is taken out:");
        assert!(app.marked().is_empty());
        let (piece, added) = app.piece().expect("a piece between the first point and the mouse");
        assert!(!added);
        let Entity::Arc { center, radius, from, to, .. } = piece else { panic!("{piece:?}") };
        assert_eq!((center, radius), (Point::new(60.0, 20.0), 20.0));
        assert!(from.dist(Point::new(60.0, 40.0)) < 0.2 && to.dist(Point::new(40.0, 20.0)) < 0.2, "{from:?} {to:?}");
        assert!((center.dist(from) - 20.0).abs() < 1e-13 && (center.dist(to) - 20.0).abs() < 1e-13);
    }

    #[test]
    fn the_array_example_puts_every_copy_where_it_was_worked_out_by_hand_at_any_zoom() {
        let runs = at_three_zooms(include_str!("../examples/array.cmd"));
        let e = &runs[0].drawing.entities;
        assert_eq!(e.len(), 36);
        let hole = |x: f64, y: f64, radius: f64| Entity::Circle { center: Point::new(x, y), radius };
        // 1. six holes on a radius of 50 about 0,0: 25 times the root of 3 is
        // 43.3012701892219323..., and the stored number nearest that lists as 43.30127018922193
        let rise = 1875f64.sqrt();
        assert_eq!(format!("{rise}"), "43.30127018922193");
        assert_eq!(e[1], hole(50.0, 0.0, 5.0));
        assert_eq!(e[7..12], [hole(25.0, rise, 5.0), hole(-25.0, rise, 5.0), hole(-50.0, 0.0, 5.0), hole(-25.0, -rise, 5.0), hole(25.0, -rise, 5.0)]);
        // 2. eight holes about 200.1,50.2 from the top, clockwise: 25 times the root of 2 is
        // 35.35533905932737622..., so they are at 235.45533905932737622... and
        // 164.74466094067262377... across, 85.55533905932737622... and 14.84466094067262377... up
        assert_eq!(
            e[12..19],
            [
                hole(235.45533905932737, 85.55533905932738, 4.0),
                hole(250.1, 50.2, 4.0),
                hole(235.45533905932737, 14.844660940672624, 4.0),
                hole(200.1, 0.2, 4.0),
                hole(164.74466094067262, 14.844660940672624, 4.0),
                hole(150.1, 50.2, 4.0),
                hole(164.74466094067262, 85.55533905932738, 4.0),
            ]
        );
        // 3. three rows 12.7 apart and four columns 25.4 apart
        let mut places = Vec::new();
        for y in [-160.2, -147.5, -134.8] {
            for x in [0.3, 25.7, 51.1, 76.5] {
                places.push(hole(x, y, 3.0));
            }
        }
        assert_eq!(e[4], places[0]);
        assert_eq!(e[19..30], places[1..]);
        // 4. four keys through 90 degrees, turned: the last stands upright above the centre
        assert_eq!(e[32], outline(&[(202.0, -120.0, 0.0), (202.0, -100.0, 0.0), (198.0, -100.0, 0.0), (198.0, -120.0, 0.0)], true));
        // the one at 30 degrees: 40 and 60 out along it, 2 to either side of it
        let (half, root) = (0.5, 0.75f64.sqrt());
        let Entity::Polyline { verts, closed: true } = &e[30] else { panic!("{:?}", e[30]) };
        for (v, (along, side)) in verts.iter().zip([(40.0, -2.0), (60.0, -2.0), (60.0, 2.0), (40.0, 2.0)]) {
            let want = Point::new(200.0 + along * root - side * half, -160.0 + along * half + side * root);
            assert!(v.p.dist(want) < 1e-13, "{:?} for {want:?}", v.p);
        }
        // 5. four keys all the way round, not turned: each level, its middle carried round
        let key = |x: f64, y: f64| outline(&[(x, y, 0.0), (x + 20.0, y, 0.0), (x + 20.0, y + 4.0, 0.0), (x, y + 4.0, 0.0)], true);
        assert_eq!(e[6], key(400.0, -162.0));
        assert_eq!(e[33..], [key(350.0, -112.0), key(300.0, -162.0), key(350.0, -212.0)]);
        // every original is listed before, and it and its copies after
        let mut numbers = vec![2, 2];
        numbers.extend(8..=12);
        numbers.extend([4, 4]);
        numbers.extend(13..=19);
        numbers.extend([5, 5]);
        numbers.extend(20..=30);
        numbers.extend([6, 6, 31, 32, 33, 7, 7, 34, 35, 36]);
        assert_eq!(numbers_listed(&runs[0]), numbers);
        let said: Vec<&str> = runs[0].commands.log.iter().map(|l| l.text.as_str()).filter(|t| t.starts_with("Arrayed")).collect();
        assert_eq!(
            said,
            [
                "Arrayed 1 object round 0,0, 6 in all through a full turn counterclockwise, 60° apart, each turned as it goes: the 5 copies are objects 8 to 12.",
                "Arrayed 1 object round 200.1,50.2, 8 in all through a full turn clockwise, 45° apart, each turned as it goes: the 7 copies are objects 13 to 19.",
                "Arrayed 1 object in 3 rows upwards, 12.7 apart, and 4 columns to the right, 25.4 apart: the 11 copies are objects 20 to 30.",
                "Arrayed 1 object round 200,-160, 4 in all through 90° counterclockwise, 30° apart, each turned as it goes: the 3 copies are objects 31 to 33.",
                "Arrayed 1 object round 360,-160, 4 in all through a full turn counterclockwise, 90° apart, not turned, carried by 410,-160: the 3 copies are objects 34 to 36.",
            ]
        );
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, runs[0].drawing.entities);
            assert_eq!(listed(other), listed(&runs[0]));
        }
    }

    #[test]
    fn the_array_refused_example_says_why_ten_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/array-refused.cmd");
        let asked = script.find("# the hole is what is arrayed").unwrap();
        play(&mut app, &script[..asked]);
        let before = app.drawing.entities.clone();
        let listed_before = listed(&app);
        assert_eq!((before.len(), listed_before.len()), (3, 3));
        play(&mut app, &script[asked..]);
        assert_eq!(
            errors(&app),
            [
                "An array round a center needs 2 or more in all, counting the original; 1 would add nothing.",
                "An array round a center needs 2 or more in all, counting the original; 0 would add nothing.",
                "\"2.5\" is not a whole number, and objects are counted. Type one such as 4.",
                "The angle to fill cannot be zero; the copies would lie on top of the originals.",
                "The angle to fill cannot be more than 360 degrees, which is all the way round.",
                "That point is the center itself, so carried round it no copy would move. Give another point of the objects. Nothing changed.",
                "One row of one column is the objects as they are and would add nothing; give 2 columns or more.",
                "The distance cannot be zero; the copies would lie on top of the originals.",
                "40000 places of 1 object would add 39999 objects; the most one array may add is 10000.",
                "Object 1 (circle) turned about 0,0 comes to lie exactly where it is, so a copy of it would be on top of it. Take it out of the selection first. Nothing changed.",
            ]
        );
        assert_eq!(app.drawing.entities, before);
        // and list prints the same three objects twice over
        assert_eq!(listed(&app), [listed_before.clone(), listed_before].concat());
    }

    #[test]
    fn the_array_clicks_example_takes_its_center_from_a_click_and_shows_the_copies_to_come() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/array-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        // the click near the middle of the flange gave its centre itself, so the six holes
        // are on a radius of 45 about 0,0 to the last bit
        assert!(app.commands.log.iter().any(|l| l.text == "array - center point to go round: cen 0,0"));
        let rise = 45.0 * 0.75f64.sqrt();
        let hole = |x: f64, y: f64| Entity::Circle { center: Point::new(x, y), radius: 5.0 };
        assert_eq!(app.drawing.entities.len(), 8);
        assert_eq!(app.drawing.entities[1], hole(45.0, 0.0));
        assert_eq!(app.drawing.entities[3..], [hole(22.5, rise), hole(-22.5, rise), hole(-45.0, 0.0), hole(-22.5, -rise), hole(22.5, -rise)]);
        // the script stops with the key selected and array asking for the point to carry it
        // by, the mouse near its lower left corner: the three copies a click would make, each
        // level, with that corner where a turn about 0,0 takes 20,-4
        assert_eq!(app.commands.prompt(), "array - point of the objects that is carried round (Enter for the middle of them):");
        assert_eq!(app.commands.selection(), [2]);
        let aim = app.aim().expect("the mouse is over the drawing");
        assert_eq!(aim.point, Point::new(20.0, -4.0));
        let key = |x: f64, y: f64| outline(&[(x, y, 0.0), (x + 10.0, y, 0.0), (x + 10.0, y + 8.0, 0.0), (x, y + 8.0, 0.0)], true);
        assert_eq!(app.commands.carried(aim.point, &app.drawing), [key(4.0, 20.0), key(-20.0, 4.0), key(-4.0, -20.0)]);
    }

    /// `examples/dims.cmd`: a plate with four dimensions, and a copy of it
    /// moved and stretched. The dimensions of the copy read the copy as it
    /// now is, and their lines are beside it as they were beside the
    /// original; those of the original have not changed.
    #[test]
    fn the_dims_example_moves_and_stretches_a_plate_and_its_dimensions_follow_at_any_zoom() {
        use crate::dimension::Measure;
        let runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/dims.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        let app = &runs[0];
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 14);
        let p = Point::new;
        let dim = |a: Point, b: Point, at: Point, kind: Measure| Entity::Dimension { a, b, at, kind, style: Style::STANDARD };
        let reads = |i: usize| e[i].reads().unwrap_or_else(|| panic!("object {} is {:?}", i + 1, e[i]));
        // the original and its four dimensions, as typed
        assert_eq!(e[0], Entity::straight(vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 36.0), p(93.0, 60.0), p(0.0, 60.0)], true));
        assert_eq!(e[3], dim(p(0.0, 0.0), p(100.0, 0.0), p(50.0, -12.0), Measure::Level));
        assert_eq!(e[4], dim(p(0.0, 60.0), p(0.0, 0.0), p(-12.0, 30.0), Measure::Upright));
        assert_eq!(e[5], dim(p(20.0, 30.0), p(80.0, 30.0), p(50.0, 14.0), Measure::Level));
        assert_eq!(e[6], dim(p(100.0, 36.0), p(93.0, 60.0), p(105.0, 66.0), Measure::Aligned));
        assert_eq!([3, 4, 5, 6].map(reads), ["100", "60", "60", "25"]);
        // the copy: 110 lower, moved 150 to the right, its right-hand end 25 longer
        assert_eq!(e[7], Entity::straight(vec![p(150.0, -110.0), p(275.0, -110.0), p(275.0, -74.0), p(243.0, -50.0), p(150.0, -50.0)], true));
        assert_eq!(e[8], Entity::Circle { center: p(170.0, -80.0), radius: 6.0 });
        assert_eq!(e[9], Entity::Circle { center: p(230.0, -80.0), radius: 6.0 });
        // its width reads 125, on a line 12 below it still, which was not stretched
        assert_eq!(e[10], dim(p(150.0, -110.0), p(275.0, -110.0), p(200.0, -122.0), Measure::Level));
        // its height and the distance between its holes are what they were, 150 further right
        assert_eq!(e[11], dim(p(150.0, -50.0), p(150.0, -110.0), p(138.0, -80.0), Measure::Upright));
        assert_eq!(e[12], dim(p(170.0, -80.0), p(230.0, -80.0), p(200.0, -96.0), Measure::Level));
        // the cut corner reads 40 where it read 25, on a line as far outside it as before
        assert_eq!([10, 11, 12, 13].map(reads), ["125", "60", "60", "40"]);
        let Entity::Dimension { a, b, at, kind: Measure::Aligned, .. } = e[13] else { panic!("{:?}", e[13]) };
        assert_eq!((a, b), (p(275.0, -74.0), p(243.0, -50.0)));
        let off = |a: Point, b: Point, at: Point| ((at.y - a.y) * (b.x - a.x) - (at.x - a.x) * (b.y - a.y)) / a.dist(b);
        assert_eq!(off(p(100.0, 36.0), p(93.0, 60.0), p(105.0, 66.0)), -13.2);
        assert!((off(a, b, at) + 13.2).abs() < 1e-12, "{}", off(a, b, at));
        // each dimension of the copy is attached to the copy
        for (i, on) in [(10, [7, 7]), (11, [7, 7]), (12, [8, 9]), (13, [7, 7])] {
            let held = [0, 1].map(|nth| app.drawing.place_of(app.drawing.ties(i)[nth].unwrap()).unwrap());
            assert_eq!(held, on, "object {}", i + 1);
        }
        assert_eq!([0, 1].map(|nth| app.drawing.place_of(app.drawing.ties(3)[nth].unwrap()).unwrap()), [0, 0]);
        // list read the width and the cut corner of the copy, then the width of the original
        let heads: Vec<String> = listed(app).iter().map(|l| l.split("   ").next().unwrap().to_string()).collect();
        assert_eq!(
            heads,
            [
                "object 11 of 14, on layer DIMS: dimension, level, reads 125",
                "object 14 of 14, on layer DIMS: dimension, aligned, reads 40",
                "object 4 of 14, on layer DIMS: dimension, level, reads 100",
            ]
        );
        // and all of it is the same whatever the zoom was
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, app.drawing.entities);
            assert_eq!(listed(other), listed(app));
        }
    }

    /// `examples/dims-bracket.cmd`: a bracket with a radius, a diameter
    /// and an angle on it, and a copy of it whose hole is scaled and whose
    /// slotted leg is rotated. The dimensions of the copy read the copy as
    /// it now is; those of the original have not changed.
    #[test]
    fn the_bracket_example_scales_a_hole_and_rotates_a_leg_and_its_dimensions_follow_at_any_zoom() {
        let runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/dims-bracket.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        let app = &runs[0];
        let e = &app.drawing.entities;
        assert_eq!(e.len(), 16);
        let p = Point::new;
        let reads: Vec<String> = e.iter().filter_map(Entity::reads).collect();
        assert_eq!(reads, ["R4", "\u{d8}5", "30\u{b0}", "R4", "\u{d8}8", "45\u{b0}"]);
        // the original: the radius is that of the arc side that rounds the lower right
        // corner of the fixed leg, the diameter that of the hole, as typed
        let Entity::Radial { center, radius, at, across: false, sweep: Some((start, end)), .. } = e[5] else { panic!("{:?}", e[5]) };
        assert!(center.dist(p(56.0, -2.0)) < 1e-12 && (radius - 4.0).abs() < 1e-12, "{center:?} {radius}");
        assert!((start - 270.0).abs() < 1e-9 && end.rem_euclid(360.0) < 1e-9, "{start} {end}");
        assert_eq!(at, p(70.0, -14.0));
        assert_eq!(e[6], Entity::Radial { center: p(46.0, 0.0), radius: 2.5, at: p(38.0, -16.0), across: true, sweep: None, style: Style::STANDARD });
        // the angle: between the top of the fixed leg, from the corner to the right, and
        // the lower side of the slotted one, on an arc 30 from where they meet
        let Entity::Angular { legs, back, at, .. } = e[7] else { panic!("{:?}", e[7]) };
        assert_eq!((legs[0], back), ([p(56.0, 6.0), p(-6.0, 6.0)], [true, false]));
        let corner = crate::dimension::corner(legs).unwrap();
        assert!((corner.x - (12.0 + 6.0 * 3f64.sqrt())).abs() < 1e-12 && corner.y == 6.0, "{corner:?}");
        assert!((corner.dist(at) - 30.0).abs() < 1e-12);
        // the copy, 95 to the right: its hole is 1.6 times the size about its own centre,
        // and the text of its diameter is as far outside the hole as it was put
        assert_eq!(e[9], Entity::Circle { center: p(141.0, 0.0), radius: 4.0 });
        let Entity::Radial { center, radius, at, across: true, sweep: None, .. } = e[14] else { panic!("{:?}", e[14]) };
        assert_eq!((center, radius), (p(141.0, 0.0), 4.0));
        let outside = p(46.0, 0.0).dist(p(38.0, -16.0)) - 2.5;
        assert!((center.dist(at) - 4.0 - outside).abs() < 1e-12, "{at:?}");
        // its slotted leg is at 45 degrees now, and so is the angle, on an arc 30 from the
        // new corner and half way round, as it was put
        let Entity::Angular { legs, back, at, .. } = e[15] else { panic!("{:?}", e[15]) };
        assert_eq!((legs[0], back), ([p(151.0, 6.0), p(89.0, 6.0)], [true, false]));
        assert_eq!(legs[1][0].x, 95.0);
        let corner = crate::dimension::corner(legs).unwrap();
        assert!((corner.dist(at) - 30.0).abs() < 1e-9 && at.dist(corner.polar(30.0, 22.5)) < 1e-9, "{corner:?} {at:?}");
        // its radius is what it was, 95 further right
        assert!(matches!(e[13], Entity::Radial { at, .. } if at == p(165.0, -14.0)));
        // each dimension is attached to its own bracket
        let held = |i: usize| app.drawing.ties(i).map(|tie| tie.and_then(|tie| app.drawing.place_of(tie)));
        assert_eq!([held(5), held(6), held(7)], [[Some(0), None, None, None], [Some(1), None, None, None], [Some(0), Some(0), Some(3), Some(3)]]);
        assert_eq!([held(13), held(14), held(15)], [[Some(8), None, None, None], [Some(9), None, None, None], [Some(8), Some(8), Some(11), Some(11)]]);
        // list read the three of the copy and then the three of the original
        let heads: Vec<String> = listed(app).iter().map(|l| l.split("   ").next().unwrap().to_string()).collect();
        assert_eq!(
            heads,
            [
                "object 14 of 16, on layer DIMS: dimension, radius, reads R4",
                "object 15 of 16, on layer DIMS: dimension, diameter, reads \u{d8}8",
                "object 16 of 16, on layer DIMS: dimension, angle, reads 45\u{b0}",
                "object 6 of 16, on layer DIMS: dimension, radius, reads R4",
                "object 7 of 16, on layer DIMS: dimension, diameter, reads \u{d8}5",
                "object 8 of 16, on layer DIMS: dimension, angle, reads 30\u{b0}",
            ]
        );
        // and all of it is the same whatever the zoom was
        for other in &runs[1..] {
            assert_eq!(other.drawing.entities, app.drawing.entities);
            assert_eq!(listed(other), listed(app));
        }
    }

    /// `examples/dimstyle.cmd`: a bracket dimensioned in a style of
    /// millimetres to one decimal, and a copy of it in a style of inches
    /// as fractions with larger text and arrowheads. The hole of each is
    /// then scaled and the slotted leg of each rotated, and the dimensions
    /// of both styles follow: what each measures is the same in both, to
    /// the last digit.
    #[test]
    fn the_dimension_style_example_writes_a_bracket_in_millimetres_and_its_copy_in_inches_at_any_zoom() {
        use crate::dimstyle::{Form, Unit};
        let runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/dimstyle.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        let app = &runs[0];
        let (d, e) = (&app.drawing, &app.drawing.entities);
        assert_eq!(e.len(), 20);
        let names: Vec<&str> = d.dim_styles().iter().map(|named| named.name.as_str()).collect();
        assert_eq!((names, d.dim_current()), (vec!["Standard", "MM", "INCH"], 1));
        let (mm, inch) = (d.dim_styles()[1].style, d.dim_styles()[2].style);
        assert_eq!(mm, Style { id: 1, arrow: 2.5, height: 2.5, gap: 0.6, decimals: 1, unit: Unit::Mm, form: Form::Decimal });
        assert_eq!(inch, Style { id: 2, arrow: 3.5, height: 4.0, gap: 1.0, decimals: 4, unit: Unit::Inch, form: Form::Fractional });
        // the five dimensions of the original are in MM, those of the copy in INCH, and each
        // carries the settings of its style as they are now
        assert_eq!((d.drawn_in(0), d.drawn_in(1), d.drawn_in(2)), (vec![], vec![5, 6, 7, 8, 9], vec![15, 16, 17, 18, 19]));
        assert!((5..10).all(|i| e[i].style() == Some(mm)) && (15..20).all(|i| e[i].style() == Some(inch)));
        let reads: Vec<String> = e.iter().filter_map(Entity::reads).collect();
        // after the hole is scaled by 1.6 and the leg turned 15 degrees further: the hole of 8
        // and the legs 45 degrees apart, in millimetres and in sixteenths of an inch
        assert_eq!(reads, ["R4", "\u{d8}8", "45\u{b0}", "66", "56.9", "R3/16\"", "\u{d8}5/16\"", "45\u{b0}", "2 5/8\"", "2 1/4\""]);
        // what they measure: the radius, the diameter, the angle, the length and the height,
        // the same for the copy 110 further right, and none of it rounded
        let measured: Vec<f64> = e.iter().filter_map(Entity::measures).collect();
        let height = 72.0 * 0.5f64.sqrt() + 6.0;
        for (i, want) in [4.0, 8.0, 45.0, 66.0, height].into_iter().enumerate() {
            assert!((measured[i] - want).abs() < 1e-12 && (measured[i + 5] - want).abs() < 1e-12, "{i}: {} {}", measured[i], measured[i + 5]);
        }
        assert_eq!(measured[4].to_bits(), measured[9].to_bits());
        assert!((measured[4] - 56.911688245431421).abs() < 1e-12);
        // the same example stopped before the two edits: the hole of 5 and the legs 30 degrees
        // apart, so it is the edits the dimensions followed, in the style each was already in
        let script = include_str!("../examples/dimstyle.cmd");
        let (drawn, edits) = script.split_at(script.find("# the two edits").unwrap());
        let mut early = App::new(1280, 800, 2);
        play(&mut early, drawn);
        let reads: Vec<String> = early.drawing.entities.iter().filter_map(Entity::reads).collect();
        assert_eq!(reads, ["R4", "\u{d8}5", "30\u{b0}", "66", "44.2", "R3/16\"", "\u{d8}3/16\"", "30\u{b0}", "2 5/8\"", "1 3/4\""]);
        assert!((15..20).all(|i| early.drawing.entities[i].style() == Some(inch)));
        play(&mut early, edits);
        assert_eq!(errors(&early), [""; 0]);
        assert_eq!(&early.drawing.entities, e);
        // the text of each is as high as its style says
        let high = |i: usize| {
            let [low, _, _, up] = e[i].drawn().unwrap().text_box;
            (low.dist(up) * 1e9).round() / 1e9
        };
        assert!((5..10).all(|i| high(i) == 2.5) && (15..20).all(|i| high(i) == 4.0));
        // the panel lists the three styles and shows the settings of MM
        assert_eq!(app.style_rows().len(), 3);
        assert_eq!(app.settings_heading(), "Settings of MM");
        assert_eq!(app.layout, crate::app::Layout::with_panels(1280, 800, 2, true, 3));
        // and the view it is drawn in makes no difference to any of it
        for other in &runs[1..] {
            assert_eq!(&other.drawing.entities, e);
            assert_eq!(other.drawing.dim_styles(), d.dim_styles());
        }
    }

    /// `examples/text.cmd`: the bracket with a label that was written level
    /// and turned with its leg, and a note that was moved, scaled and
    /// changed. What is kept of both is the same at any zoom.
    #[test]
    fn the_text_example_writes_a_label_along_the_leg_and_a_note_beside_the_bracket_at_any_zoom() {
        use crate::text::Justify;
        let runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/text.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        let app = &runs[0];
        let (d, e) = (&app.drawing, &app.drawing.entities);
        assert_eq!(e.len(), 10);
        // the label: written at 42,3 reading level, then turned 30 and 15 degrees about the
        // pivot with the leg and its slot. It reads at 45 degrees, from where 42,3 has gone.
        let Entity::Text { at, height, angle, justify, lines } = &e[5] else { panic!("{:?}", e[5]) };
        assert_eq!((*height, *angle, *justify, lines.as_slice()), (2.4, 45.0, Justify::Centre, &["SLOT 4 WIDE".to_string()][..]));
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert!((at.x - 39.0 * h).abs() < 1e-12 && (at.y - 45.0 * h).abs() < 1e-12, "{at:?}");
        // its baseline runs along the slot: both ends are as far from the long side of it
        let Entity::Polyline { verts, .. } = &e[4] else { panic!() };
        let off_slot = |p: Point| {
            let (a, b) = (verts[2].p, verts[3].p);
            ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / a.dist(b)
        };
        let written = e[5].written().unwrap();
        let [low_left, low_right, ..] = written.boxes[0];
        assert!((off_slot(low_left) - off_slot(low_right)).abs() < 1e-12);
        // 1 clear of the slot, less the room under the baseline; and inside the leg, whose edge is 4 from the slot
        assert!((off_slot(low_left).abs() - (1.0 - 2.4 / 3.0)).abs() < 1e-9, "{}", off_slot(low_left));
        // the note: written 3 high at 62,40, moved 4 down, made 0.8 times the size about its
        // own point, its fourth line given new words and a fifth added
        assert_eq!(
            e[9],
            Entity::Text {
                at: Point::new(62.0, 36.0),
                height: 2.4,
                angle: 0.0,
                justify: Justify::Left,
                lines: ["NOTES", "1. Hole \u{d8}8 \u{b1}0.1 through", "2. Leg set at 45\u{b0} to the strap", "3. Break all edges 0.5 max", "4. Finish: zinc plated"]
                    .map(str::to_string)
                    .to_vec(),
            }
        );
        // both are on the layer TEXT, the dimensions on DIMS, and they read what the bracket was passed with
        let layer = |i: usize| d.layer(i).name.as_str();
        assert_eq!([layer(5), layer(9), layer(6), layer(0)], ["TEXT", "TEXT", "DIMS", "0"]);
        let reads: Vec<String> = e.iter().filter_map(Entity::reads).collect();
        assert_eq!(reads, ["R4", "\u{d8}8", "45\u{b0}"]);
        // and the view it is drawn in makes no difference to any of it
        for other in &runs[1..] {
            assert_eq!(&other.drawing.entities, e);
        }
    }

    /// `examples/hatch.cmd` and the two scripts played after it: the
    /// bracket with its strap ruled and the overlap round the pivot filled
    /// in, then its hole scaled, then its strap stretched. Each hatch is
    /// the area between the objects it is tied to, as they are at the
    /// time, and the same at any zoom.
    #[test]
    fn the_hatch_example_rules_the_strap_round_its_hole_and_follows_the_hole_and_the_strap_at_any_zoom() {
        use crate::hatch::{self, Fill};
        const PI: f64 = std::f64::consts::PI;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9 * (1.0 + b.abs());
        let mut runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/hatch.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        // The strap is 12 high, from the edge of the leg, where x - y is 6 times the root of
        // 2, to x = 60, less what the two rounded corners leave off and less the hole.
        let strap = |length: f64, hole: f64| 12.0 * (length - 6.0 * std::f64::consts::SQRT_2) - 2.0 * (16.0 - PI * 4.0) - PI * hole * hole;
        {
            let (d, e) = (&runs[0].drawing, &runs[0].drawing.entities);
            assert_eq!(e.len(), 11);
            // the solid one first, where the leg lies over the strap, clear of the pivot hole
            let Entity::Hatch { loops, fill, origin } = &e[9] else { panic!("{:?}", e[9]) };
            assert_eq!((*fill, *origin, hatch::holes(loops)), (Fill::Solid, Point::ORIGIN, 1));
            assert_eq!(d.boundary_of(9), Some(vec![0, 2, 3]));
            assert!(hatch::inside(loops, Point::new(1.0, 3.5)) && !hatch::inside(loops, Point::new(0.5, 0.5)) && !hatch::inside(loops, Point::new(20.0, 0.0)));
            // then the ruled one: the strap to the right of the leg, clear of the hole
            let Entity::Hatch { loops, fill, .. } = &e[10] else { panic!("{:?}", e[10]) };
            assert_eq!((*fill, hatch::holes(loops)), (Fill::Lines { angle: 135.0, spacing: 2.0 }, 1));
            assert_eq!(d.boundary_of(10), Some(vec![0, 1, 3]));
            assert!(near(e[10].area().unwrap(), strap(60.0, 4.0)), "{:?}", e[10].area());
            assert!(hatch::inside(loops, Point::new(30.0, 3.0)) && !hatch::inside(loops, Point::new(46.0, 3.0)) && !hatch::inside(loops, Point::new(4.0, 2.0)));
            // its lines stop at the hole: none of them has a point inside it
            let lines = e[10].strokes().unwrap();
            assert_eq!(lines.len(), 28);
            assert!(lines.iter().all(|&(from, to)| crate::geom::dist_to_segment(Point::new(46.0, 0.0), from, to) >= 4.0 - 1e-9));
            // both on the layer HATCH; the dimensions read what the bracket was passed with
            assert_eq!([9, 10, 6, 0].map(|i| d.layer(i).name.as_str()), ["HATCH", "HATCH", "DIMS", "0"]);
            assert_eq!(e.iter().filter_map(Entity::reads).collect::<Vec<_>>(), ["R4", "\u{d8}8", "45\u{b0}"]);
        }
        // the hole scaled: the hatch has the larger hole in it, and nothing else is different
        let solid = runs[0].drawing.entities[9].clone();
        for app in &mut runs {
            play(app, include_str!("../examples/hatch-scaled.cmd"));
            assert_eq!(errors(app), [""; 0]);
        }
        {
            let (d, e) = (&runs[0].drawing, &runs[0].drawing.entities);
            assert_eq!(e[1], Entity::Circle { center: Point::new(46.0, 0.0), radius: 5.0 });
            assert!(near(e[10].area().unwrap(), strap(60.0, 5.0)));
            let lines = e[10].strokes().unwrap();
            assert!(lines.iter().all(|&(from, to)| crate::geom::dist_to_segment(Point::new(46.0, 0.0), from, to) >= 5.0 - 1e-9));
            assert_eq!((d.boundary_of(10), &e[9]), (Some(vec![0, 1, 3]), &solid));
            assert_eq!(e.iter().filter_map(Entity::reads).collect::<Vec<_>>(), ["R4", "\u{d8}10", "45\u{b0}"]);
        }
        // the strap stretched by 12: the hatch is as much longer
        for app in &mut runs {
            play(app, include_str!("../examples/hatch-stretched.cmd"));
            assert_eq!(errors(app), [""; 0]);
        }
        let e = &runs[0].drawing.entities;
        assert!(near(e[10].area().unwrap(), strap(72.0, 5.0)));
        assert!(e[10].bounds().max.dist(Point::new(72.0, 6.0)) < 1e-12);
        // the solid one is tied to the strap too, and was worked out again from the longer
        // side: the same area, to a rounding
        assert!(near(e[9].area().unwrap(), solid.area().unwrap()) && near(solid.area().unwrap(), 148.903758858));
        // and the view it was all done in makes no difference to any of it
        for other in &runs[1..] {
            assert_eq!(&other.drawing.entities, e);
        }
    }

    /// `examples/hatch-clicks.cmd`: three areas hatched by clicks, a hole
    /// made smaller, and at the end the mouse in a fourth area with `hatch`
    /// asking, which shows that area's outline.
    #[test]
    fn the_hatch_clicks_example_hatches_what_is_clicked_in_and_shows_what_a_click_would_hatch() {
        use crate::hatch::{self, Fill};
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/hatch-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let (d, e) = (&app.drawing, &app.drawing.entities);
        assert_eq!(e.len(), 8);
        let fills: Vec<Fill> = e[5..].iter().map(|hatch| match hatch { Entity::Hatch { fill, .. } => *fill, other => panic!("{other:?}") }).collect();
        assert_eq!(fills, [Fill::Lines { angle: 45.0, spacing: 3.0 }, Fill::Solid, Fill::Lines { angle: 0.0, spacing: 6.0 }]);
        assert_eq!([5, 6, 7].map(|i| d.boundary_of(i)), [Some(vec![0, 1, 2]), Some(vec![3, 4]), Some(vec![3, 4])]);
        // the plate less its two holes, the larger of which is half the size it was hatched round
        assert_eq!(e[1], Entity::Circle { center: Point::new(-100.0, -10.0), radius: 10.0 });
        let pi = std::f64::consts::PI;
        assert!((e[5].area().unwrap() - (12000.0 - pi * 100.0 - pi * 144.0)).abs() < 1e-6);
        // the part of both circles and the part of the left one alone make up the left circle
        assert!((e[6].area().unwrap() + e[7].area().unwrap() - pi * 1600.0).abs() < 1e-6);
        // hatch is asking, with the mouse in the right circle outside the left one: the
        // outline a click would hatch is that of the rest of the right circle
        assert_eq!(app.commands.prompt(), "hatch - a point inside the area to rule with lines (or angle, spacing, solid, undo):");
        let aim = app.aim().expect("the mouse is over the drawing");
        let shown = app.commands.carried(aim.point, d);
        let [Entity::Hatch { loops, .. }] = &shown[..] else { panic!("{shown:?}") };
        assert!((hatch::area(loops) - e[7].area().unwrap()).abs() < 1e-6);
        assert!(hatch::inside(loops, Point::new(130.0, 0.0)) && !hatch::inside(loops, Point::new(85.0, 0.0)));
    }

    /// `examples/hatch-refused.cmd`: every refusal leaves the drawing as it
    /// was, and the last leaves the gap it found to be ringed.
    #[test]
    fn the_hatch_refused_example_says_why_eighteen_times_and_rings_the_gap() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/hatch-refused.cmd");
        let made = script.find("\nhatch\n").expect("the script draws a hatched plate first");
        play(&mut app, &script[..made]);
        assert_eq!((errors(&app).len(), app.drawing.entities.len()), (0, 3));
        let before = app.drawing.entities.clone();
        play(&mut app, &script[made..]);
        let refused = errors(&app);
        assert_eq!(refused.len(), 18, "{refused:#?}");
        // the plate, its hole and its hatch are as they were; the line across them and the
        // second outline were added by lines that were not refused
        assert_eq!(app.drawing.entities[..3], before[..]);
        assert_eq!(app.drawing.entities.len(), 9);
        assert!(refused[17].starts_with("The area round 130,20 is not closed. There is a gap 1.5 wide, from the end of object 5 (line) at 90,0 to the end of object 8 (line) at 90,1.5."));
        assert_eq!(app.commands.hatch_gaps(), [(Point::new(90.0, 0.0), Point::new(90.0, 1.5))]);
    }

    /// `examples/leader.cmd` and `examples/leader-moved.cmd` after it: the
    /// bracket with a leader to the hole in its strap, and the hole moved.
    /// The leader is tied to the hole by its arrow and goes along whole,
    /// the same at any zoom.
    #[test]
    fn the_leader_example_points_at_the_hole_and_goes_along_when_the_hole_is_moved_at_any_zoom() {
        let leader = |points: &[(f64, f64)]| Entity::Leader {
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            text: "\u{d8}8 THRU 2 PLACES".to_string(),
            style: Style::STANDARD,
        };
        let mut runs: Vec<App> = ["", "zoom 0.01", "zoom 250"]
            .iter()
            .map(|view| {
                let mut app = App::new(1280, 800, 2);
                play(&mut app, view);
                play(&mut app, include_str!("../examples/leader.cmd"));
                assert_eq!(errors(&app), [""; 0], "after {view:?}");
                app
            })
            .collect();
        // The arrow is on the hole, 4 from its centre at 46,0 and 45 degrees below level:
        // the point of it nearest the 49,-3 that was typed.
        let out = 8f64.sqrt();
        {
            let (d, e) = (&runs[0].drawing, &runs[0].drawing.entities);
            assert_eq!(e.len(), 11);
            assert_eq!(e[1], Entity::Circle { center: Point::new(46.0, 0.0), radius: 4.0 });
            assert_eq!(e[10], leader(&[(46.0 + out, -out), (58.0, -12.0), (62.0, -12.0)]));
            assert_eq!((d.leader_on(10), d.layer(10).name.as_str()), (Some(1), "DIMS"));
            let said: Vec<&str> = runs[0].commands.log.iter().map(|line| line.text.as_str()).collect();
            let listed = said.iter().position(|line| line.starts_with("object 11 of 11")).expect("the script lists the leader");
            assert_eq!(
                said[listed..listed + 2],
                [
                    "object 11 of 11, on layer DIMS: leader \"\u{d8}8 THRU 2 PLACES\"   arrow at 48.82842712474619,-2.8284271247461903   then to 58,-12 and 62,-12   length 16.970562748   arrowhead 3   text height 3.5",
                    "  its arrow is on object 2 (circle): moved or changed, that takes the leader and its note along",
                ]
            );
        }
        // The hole moved 12 to the left: every point of the leader 12 to the left, to the bit.
        for app in &mut runs {
            play(app, include_str!("../examples/leader-moved.cmd"));
            assert_eq!(errors(app), [""; 0]);
        }
        let (d, e) = (&runs[0].drawing, &runs[0].drawing.entities);
        assert_eq!(e[1], Entity::Circle { center: Point::new(34.0, 0.0), radius: 4.0 });
        assert_eq!(e[10], leader(&[(46.0 + out - 12.0, -out), (46.0, -12.0), (50.0, -12.0)]));
        assert_eq!(d.leader_on(10), Some(1));
        // nothing was said of the leader: it simply went along, and so did the hatch round the hole
        assert!(runs[0].commands.log.iter().all(|line| !line.text.starts_with("Leader 11") && !line.text.starts_with("Hatch 1")));
        assert!(!crate::hatch::inside(match &e[9] { Entity::Hatch { loops, .. } => loops, other => panic!("{other:?}") }, Point::new(34.0, 0.0)));
        // and the view it was all done in makes no difference to any of it
        for other in &runs[1..] {
            assert_eq!(&other.drawing.entities, e);
        }
    }

    /// `examples/leader-clicks.cmd`: two leaders drawn with clicks, the
    /// bore moved, and at the end a third leader begun, with the mouse
    /// where its next point would go.
    #[test]
    fn the_leader_clicks_example_puts_arrows_on_what_is_clicked_and_shows_the_leader_to_come() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/leader-clicks.cmd"));
        assert_eq!(errors(&app), [""; 0]);
        let (d, e) = (&app.drawing, &app.drawing.entities);
        assert_eq!(e.len(), 4);
        // the bore was moved by 15,10, and the first leader with it: its arrow is on the
        // bore, 15 from the centre, and its other points are where they were clicked, moved
        assert_eq!(e[1], Entity::Circle { center: Point::new(-65.0, 0.0), radius: 15.0 });
        let Entity::Leader { points, text, .. } = &e[2] else { panic!("{:?}", e[2]) };
        assert_eq!((text.as_str(), points.len()), ("BORE 30", 3));
        assert!((points[0].dist(Point::new(-65.0, 0.0)) - 15.0).abs() < 1e-9 && points[0].x > -65.0 && points[0].y > 0.0, "{points:?}");
        assert_eq!(points[1..], [Point::new(-39.875, 49.875), Point::new(-29.875, 49.875)]);
        // the second has its arrow on the corner of the plate itself, and stayed
        let Entity::Leader { points, text, .. } = &e[3] else { panic!("{:?}", e[3]) };
        assert_eq!((text.as_str(), &points[..]), ("CORNER", &[Point::new(0.0, 30.0), Point::new(15.125, 13.875)][..]));
        assert_eq!((d.leader_on(2), d.leader_on(3)), (Some(1), Some(0)));
        // leader is asking for the next point of a third, whose arrow is on the right side
        // of the plate: it is shown as a click at the mouse would make it
        assert_eq!(app.commands.prompt(), "leader - the next point of the line (or undo):");
        let aim = app.aim().expect("the mouse is over the drawing");
        let shown = app.commands.preview(aim.point);
        let [Entity::Leader { points, text, .. }] = &shown[..] else { panic!("{shown:?}") };
        assert_eq!((text.as_str(), &points[..]), ("", &[Point::new(0.0, -20.125), Point::new(30.125, -33.625)][..]));
        assert_eq!(app.marked(), [0]);
    }

    /// `examples/block.cmd`: the nut and the slot are kept as blocks, each
    /// a copy of its objects as they stood with its base point, the nut
    /// as it was before it was moved; and the same at any zoom.
    #[test]
    fn the_block_example_keeps_a_nut_and_a_slot_as_they_were_drawn() {
        let script = include_str!("../examples/block.cmd");
        let moved = script.find("\n# the nut is moved").expect("the script moves the nut at its end");
        let mut app = App::new(1280, 800, 2);
        play(&mut app, &script[..moved]);
        let drawn = app.drawing.entities.clone();
        assert_eq!((errors(&app).len(), drawn.len(), app.commands.selection()), (0, 4, &[2usize, 3][..]));
        let blocks = app.drawing.blocks().to_vec();
        let found: Vec<(&str, Point, usize)> = blocks.iter().map(|block| (block.name.as_str(), block.base, block.parts.len())).collect();
        assert_eq!(found, [("M6-NUT", Point::new(0.0, 0.0), 2), ("SLOT-30x10", Point::new(40.0, 0.0), 2)]);
        let parts: Vec<&Entity> = blocks.iter().flat_map(|block| block.parts.iter()).map(|part| &part.entity).collect();
        assert_eq!(parts, drawn.iter().collect::<Vec<_>>());
        assert!(blocks.iter().flat_map(|block| block.parts.iter()).all(|part| part.layer == 0 && !part.own.any()));
        let Entity::Polyline { verts, closed: true } = &drawn[0] else { panic!("{:?}", drawn[0]) };
        assert_eq!((verts.len(), verts[0].p, verts[3].p), (6, Point::new(10.0, 0.0), Point::new(-10.0, 0.0)));
        assert!(matches!(&drawn[3], Entity::Text { lines, .. } if lines[..] == ["SLOT 30x10".to_string()]));
        // the nut goes up 40 and its block stays where the nut was drawn
        play(&mut app, &script[moved..]);
        assert_eq!(app.drawing.entities[1], Entity::Circle { center: Point::new(0.0, 40.0), radius: 3.0 });
        assert_eq!(app.drawing.entities[2..], drawn[2..]);
        assert_eq!(app.drawing.blocks(), blocks);
        assert_eq!(errors(&app), [""; 0]);
        // typed, it is the same drawing with the same blocks at any zoom, to the last digit
        let file = app.drawing.file_text();
        assert!(file.contains("\nblock \"M6-NUT\" 0,0\n  part layer 0 polyline closed 10,0 ") && file.contains("\nblock \"SLOT-30x10\" 40,0\n  part layer 0 polyline closed 30,-5 50,-5,1 50,5 30,5,1\n"), "{file}");
        for other in at_three_zooms(script) {
            assert_eq!(other.drawing.file_text(), file);
        }
    }

    /// `examples/block-refused.cmd` after `examples/block.cmd`: six
    /// refusals that make nothing, then a block of a hole on a layer of
    /// its own, which is the layer's to keep once the hole is deleted.
    #[test]
    fn the_block_refused_example_says_why_seven_times() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/block.cmd"));
        let before = app.drawing.file_text();
        let script = include_str!("../examples/block-refused.cmd");
        let hole = script.find("\n# a layer that a block has an object on").expect("the script ends with a layer that cannot be deleted");
        play(&mut app, &script[..hole]);
        assert_eq!(
            errors(&app),
            [
                "There is a block M6-NUT already, of 2 objects. Give another name: a block cannot be made again or deleted yet.",
                "The name of a block is made of letters, digits, - _ and . only; \"M6/NUT\" has \"/\" in it.",
                "\"THE-NUT-THAT-GOES-ON-THE-BOLT-OF-THE-PLATE\" has 42 characters; the name of a block has at most 31.",
                "The name of a block is made of letters, digits, - _ and . only; \"0,0\" has \",\" in it.",
                "\"here\" is not a point. Type 10,20 or @5,0 or @50<30, or click.",
                "\"NUT\" does not select anything. Click or drag, or type w or c and two corners, a point on an object, all, last or none.",
            ]
        );
        assert_eq!(app.drawing.file_text(), before);
        assert_eq!(app.commands.prompt(), "Command:");
        play(&mut app, &script[hole..]);
        let refused = errors(&app);
        assert_eq!(refused.len(), 7, "{refused:#?}");
        assert_eq!(refused[6], "Layer HOLES has 1 object of the block HOLE-8 on it, and a block cannot be changed or deleted yet, so the layer cannot be deleted.");
        let d = &app.drawing;
        assert_eq!(d.blocks().iter().map(|block| block.name.as_str()).collect::<Vec<_>>(), ["M6-NUT", "SLOT-30x10", "HOLE-8"]);
        // the hole is gone from the drawing and kept in its block, on the layer that stays for it
        assert_eq!((d.entities.len(), d.count_on(1), d.layers[1].name.as_str()), (4, 0, "HOLES"));
        let kept = &d.blocks()[2];
        assert_eq!((kept.base, kept.parts.len(), kept.parts[0].layer), (Point::new(80.0, 0.0), 1, 1));
        assert_eq!(kept.parts[0].entity, Entity::Circle { center: Point::new(80.0, 0.0), radius: 4.0 });
    }

    /// `examples/insert.cmd`: the nut is on the plate five times, each an
    /// object that is the block, a point and an angle, with its hole on
    /// that point and its hexagon as far from it as it was drawn from
    /// 0,0, turned about the point by the angle; the copy that is
    /// exploded is a hexagon and a hole again, on the layer of the nut;
    /// and the same at any zoom.
    #[test]
    fn the_insert_example_puts_a_nut_on_the_plate_five_times_and_takes_one_apart() {
        let script = include_str!("../examples/insert.cmd");
        let exploding = script.find("\n# explode makes objects").expect("the script explodes a nut at its end");
        let mut app = App::new(1280, 800, 2);
        play(&mut app, &script[..exploding]);
        assert_eq!(errors(&app), [""; 0]);
        let d = &app.drawing;
        assert_eq!((d.blocks().len(), d.blocks()[0].name.as_str(), d.blocks()[0].base, d.blocks()[0].parts.len()), (1, "M6-NUT", Point::new(0.0, 0.0), 2));
        let at = |x: f64, y: f64| Point::new(x, y);
        let put: Vec<(Point, f64)> = d.entities[4..].iter().map(|entity| match entity {
            Entity::Insert { block, at, angle } if std::rc::Rc::ptr_eq(block, &d.blocks()[0]) => (*at, *angle),
            other => panic!("{other:?}"),
        }).collect();
        // on the centre of the hole that is drawn; on a typed point, a quarter of the way round;
        // twice by a distance from the last, half way round and a quarter the other way; on a
        // point with digits to it and then moved to 100,0, and the copy 20 above
        assert_eq!(
            put,
            [(at(55.0, 25.0), 0.0), (at(145.0, 25.0), 90.0), (at(145.0, -25.0), 180.0), (at(55.0, -25.0), -90.0), (at(100.0, 0.0), 0.0), (at(100.0, 20.0), 0.0)]
        );
        // the inserts are on the current layer, 0; their parts are on the layer of the nut
        assert!((4..10).all(|i| d.layer_of(i) == 0) && d.blocks()[0].parts.iter().all(|part| part.layer == 1));
        let Entity::Polyline { verts: drawn, .. } = &d.entities[0] else { panic!() };
        for (insert, (at, angle)) in d.entities[4..].iter().zip(&put) {
            let placed = insert.placed();
            let Entity::Polyline { verts, closed: true } = &placed[0].entity else { panic!("{placed:?}") };
            // the hole on the point whatever the angle, and the hexagon as far from it as it
            // was drawn from 0,0, each corner turned about the point as rotate turns one
            assert_eq!(placed[1].entity, Entity::Circle { center: *at, radius: 3.0 });
            let there: Vec<Entity> = drawn.iter().map(|was| Entity::Line { a: *at, b: Point::new(at.x + was.p.x, at.y + was.p.y) }).collect();
            let turned = if *angle == 0.0 { there } else { crate::array::turned(&there, *at, *angle) };
            let corners: Vec<Point> = turned.iter().map(|line| match line { Entity::Line { b, .. } => *b, _ => unreachable!() }).collect();
            assert_eq!(verts.iter().map(|v| v.p).collect::<Vec<_>>(), corners, "{at:?} {angle}");
        }
        // the corner drawn 8 to the right of the hole is 8 above it, 8 to its left and 8 below it
        let corner = |index: usize| match &d.entities[index].placed()[0].entity { Entity::Polyline { verts, .. } => (verts[0].p.x.to_bits(), verts[0].p.y.to_bits()), _ => unreachable!() };
        let bits = |x: f64, y: f64| (x.to_bits(), y.to_bits());
        assert_eq!([corner(4), corner(5), corner(6), corner(7)], [bits(63.0, 25.0), bits(145.0, 33.0), bits(137.0, -25.0), bits(55.0, -33.0)]);
        // what list said of the nut put on 100.1,0.3: every number as it is kept
        let listed: Vec<&str> = app.commands.log.iter().map(|line| line.text.as_str()).filter(|line| line.contains("part 2 of 2") || line.starts_with("  2  ")).collect();
        assert_eq!(
            listed,
            ["  2  104.1,7.2282032302755095   line to 3   length 8   angle 180°", "  part 2 of 2: circle   center 100.1,0.3   radius 3   diameter 6   circumference 18.849555922   area 28.274333882"]
        );
        // the copy exploded: a hexagon in its place and its hole after it, both on NUTS
        play(&mut app, &script[exploding..]);
        let d = &app.drawing;
        assert_eq!((errors(&app).len(), d.entities.len(), d.blocks().len()), (0, 11, 1));
        assert!(matches!(&d.entities[9], Entity::Polyline { verts, closed: true } if verts.len() == 6 && verts[0].p == at(108.0, 20.0)));
        assert_eq!(d.entities[10], Entity::Circle { center: at(100.0, 20.0), radius: 3.0 });
        assert_eq!((d.layer_of(9), d.layer_of(10), d.entities[4..9].iter().filter(|entity| entity.is_insert()).count()), (1, 1, 5));
        // typed, it is the same drawing at any zoom, to the last digit
        let file = d.file_text();
        assert!(file.starts_with("minicad drawing 2\n") && file.contains("\n  insert \"M6-NUT\" 55,25\n") && file.contains("\n  insert \"M6-NUT\" 100,0\n"), "{file}");
        assert!(file.contains("\n  insert \"M6-NUT\" 145,25 turned 90\n") && file.contains("\n  insert \"M6-NUT\" 145,-25 turned 180\n") && file.contains("\n  insert \"M6-NUT\" 55,-25 turned -90\n"), "{file}");
        for other in at_three_zooms(script) {
            assert_eq!(other.drawing.file_text(), file);
        }
    }

    /// `examples/insert-refused.cmd` after `examples/insert.cmd`: nine
    /// refusals, each with its reason, and the drawing as it was.
    #[test]
    fn the_insert_refused_example_says_why_nine_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        play(&mut app, include_str!("../examples/insert.cmd"));
        let before = app.drawing.file_text();
        play(&mut app, include_str!("../examples/insert-refused.cmd"));
        let whole = "it is its block, whole, put at a point. It can be moved, copied and deleted, and explode makes objects of its parts. Nothing changed.";
        let leave = "Leave inserted blocks out of the selection, or explode them first. Nothing changed.";
        assert_eq!(
            errors(&app),
            [
                "There is no block NUT. The drawing has the block M6-NUT.".to_string(),
                "\"here\" is not a point. Type 10,20 or @5,0 or @50<30, or click.".to_string(),
                format!("Object 8 is an inserted block, and an inserted block cannot be rotated yet. {leave}"),
                format!("Object 8 is an inserted block, and an inserted block cannot be scaled yet. {leave}"),
                format!("Object 8 is an inserted block, and an inserted block cannot be made part of a block yet. {leave}"),
                "Object 8 is an inserted block, and an inserted block cannot be turned as it goes round yet. Type n to carry the copies round as they stand. Nothing changed.".to_string(),
                format!("Object 8 is an inserted block and cannot be offset: {whole}"),
                format!("Object 8 is an inserted block and cannot be broken: {whole}"),
                "Object 8 (insert) is a block, and a dimension is not attached to a part of one. Give the two points themselves: a snap finds the ends and corners of its parts.".to_string(),
            ]
        );
        assert_eq!(app.drawing.file_text(), before);
        assert_eq!(app.commands.prompt(), "Command:");
    }

    /// `examples/leader-refused.cmd`: every refusal leaves the drawing as
    /// it was.
    #[test]
    fn the_leader_refused_example_says_why_nineteen_times_and_leaves_the_drawing_alone() {
        let mut app = App::new(1280, 800, 2);
        let script = include_str!("../examples/leader-refused.cmd");
        let made = script.find("\n# a leader with no second point").expect("the script draws a plate and a leader first");
        play(&mut app, &script[..made]);
        assert_eq!((errors(&app).len(), app.drawing.entities.len()), (0, 4));
        let before = app.drawing.entities.clone();
        play(&mut app, &script[made..]);
        let refused = errors(&app);
        assert_eq!(refused.len(), 19, "{refused:#?}");
        assert_eq!(app.drawing.entities, before);
        assert!(refused[0].starts_with("A leader needs a second point:") && refused[3].starts_with("A leader needs a note:"), "{refused:#?}");
        assert_eq!(app.drawing.leader_on(3), Some(1));
    }
}
