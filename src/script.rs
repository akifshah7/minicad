//! Script files: one line per line typed at the command line, plus `!` lines
//! that stand in for the mouse and the Enter and Esc keys.
//!
//! ```text
//! # a comment; blank lines are skipped too
//! line 0,0 100,0 @0,50
//! zoom extents
//! !move 400 300        mouse to window pixel 400,300
//! !click 400 300       left click there
//! !rclick 400 300      right click
//! !wheel 400 300 2     two notches of the wheel, away from the user
//! !drag 400 300 450 320   middle-button drag
//! !enter               Enter on an empty line
//! !esc                 Escape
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
    let click = |button: Button, x: i32, y: i32| {
        vec![Event::MouseMove { x, y }, Event::MouseDown { button, x, y }, Event::MouseUp { button }]
    };
    match (name, numbers.as_slice()) {
        ("move", &[x, y]) => Ok(vec![Event::MouseMove { x, y }]),
        ("click", &[x, y]) => Ok(click(Button::Left, x, y)),
        ("rclick", &[x, y]) => Ok(click(Button::Right, x, y)),
        ("wheel", &[x, y, n]) => Ok(vec![Event::MouseMove { x, y }, Event::Wheel { notches: n as f64 }]),
        ("drag", &[x0, y0, x1, y1]) => Ok(vec![
            Event::MouseMove { x: x0, y: y0 },
            Event::MouseDown { button: Button::Middle, x: x0, y: y0 },
            Event::MouseMove { x: x1, y: y1 },
            Event::MouseUp { button: Button::Middle },
        ]),
        ("enter", &[]) => Ok(vec![Event::Enter]),
        ("esc", &[]) => Ok(vec![Event::Escape]),
        ("pageup", &[]) => Ok(vec![Event::PageUp]),
        ("pagedown", &[]) => Ok(vec![Event::PageDown]),
        ("move" | "click" | "rclick", _) => Err(format!("!{name} takes a window position: !{name} X Y")),
        ("wheel", _) => Err("!wheel takes a position and a number of notches: !wheel X Y N".to_string()),
        ("drag", _) => Err("!drag takes two positions: !drag X1 Y1 X2 Y2".to_string()),
        ("enter" | "esc" | "pageup" | "pagedown", _) => Err(format!("!{name} takes nothing after it")),
        _ => Err(format!(
            "Unknown script line \"!{name}\". There are !move !click !rclick !wheel !drag !enter !esc !pageup !pagedown."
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
}
