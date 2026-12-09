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
            Entity::Arc {
                center: p(120.0, -62.5),
                radius: 32.5,
                start: p(120.0, -62.5).angle_to(p(150.0, -50.0)),
                end: p(120.0, -62.5).angle_to(p(90.0, -50.0)),
            },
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
                Entity::Arc { center: p(150.0, 25.0), radius: 8.0, start: 270.0, end: 90.0 },
                line(p(150.0, 33.0), p(90.0, 33.0)),
                Entity::Arc { center: p(90.0, 25.0), radius: 8.0, start: 90.0, end: 270.0 },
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
        assert_eq!(e[3], Entity::Arc { center: p(80.0, 40.0), radius: 20.0, start: 0.0, end: 90.0 });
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
            Entity::Arc { center, radius, start, end } => Entity::Arc { center: at(*center), radius: *radius, start: *start, end: *end },
            Entity::Polyline { verts, closed } => {
                Entity::Polyline { verts: verts.iter().map(|v| Vertex { p: at(v.p), bulge: v.bulge }).collect(), closed: *closed }
            }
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
}
