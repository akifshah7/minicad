//! The real window, run in an X server with no screen (`xvfb-run`): script
//! mode end to end, and keys and mouse through SDL with `xdotool`.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::Mutex;

/// `xvfb-run -a` picks a free display number; two starting at once can pick the same one.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const MINICAD: &str = env!("CARGO_BIN_EXE_minicad");

/// A fresh directory under `target/` for one test's files.
fn out_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs a command inside `xvfb-run -a`. The commands given all end by
/// themselves. `xvfb-run` sends the command's error output to standard
/// output along with the rest.
fn in_xvfb(args: &[&str]) -> Output {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    Command::new("xvfb-run")
        .arg("-a")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("these tests need xvfb-run")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Width and height from a PNG file's header.
fn png_size(path: &std::path::Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{} is not a PNG", path.display());
    assert_eq!(&bytes[12..16], b"IHDR");
    let field = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    (field(16), field(20))
}

#[test]
fn a_script_runs_unattended_and_saves_a_picture() {
    let dir = out_dir("script");
    let shot = dir.join("bracket.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/bracket.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    assert_eq!(lines[0], "Command: line");
    assert_eq!(lines[1], "line - first point: 0,0");
    assert!(lines.contains(&"line - next point (or close, undo): @60<90"), "{history}");
    assert_eq!(*lines.last().unwrap(), format!("Saved {} (1280x800)", shot.display()));
    assert_eq!(png_size(&shot), (1280, 800));
    assert!(std::fs::metadata(&shot).unwrap().len() > 5000, "the picture is not blank");
}

#[test]
fn a_script_with_mistakes_reports_them_and_fails() {
    let dir = out_dir("mistakes");
    let script = dir.join("bad.cmd");
    let shot = dir.join("bad.png");
    std::fs::write(&script, "line 0,0 10,0\n!esc\ncircel 5,5\n# fine again\nline 0,5 10,5\n!jump 3\n").unwrap();
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--size", "640x480", "--script", script.to_str().unwrap(), "--shot", shot.to_str().unwrap(),
    ]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let name = script.display();
    let expected = [
        "Command: line 0,0 10,0".to_string(),
        "*Cancel*".to_string(),
        "Command: circel 5,5".to_string(),
        "Unknown command \"circel\". Type help for the list.".to_string(),
        format!("{name}:3: Unknown command \"circel\". Type help for the list."),
        // the rest of the script still runs and the picture is still saved
        "Command: line 0,5 10,5".to_string(),
        format!("{name}:6: Unknown script line \"!jump\". There are !move !click !rclick !wheel !drag !enter !esc !pageup !pagedown."),
        format!("Saved {} (640x480)", shot.display()),
    ];
    assert_eq!(output.lines().collect::<Vec<_>>(), expected);
    assert_eq!(png_size(&shot), (640, 480));
}

/// Pixels that differ between the drawing areas of two pictures of a
/// window `w` wide with a drawing area `h` high.
fn drawing_area_difference(a: &std::path::Path, b: &std::path::Path, w: u32, h: u32) -> String {
    let compare = Command::new("compare")
        .args(["-metric", "AE", "-extract", &format!("{w}x{h}+0+0")])
        .args([a, b])
        .arg("null:")
        .output()
        .expect("this test needs ImageMagick's compare");
    text(&compare.stderr).trim().to_string()
}

#[test]
fn the_plate_script_draws_every_kind_of_shape() {
    let dir = out_dir("plate");
    let shot = dir.join("plate.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/plate.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    // Each is echoed after whatever prompt it was typed at.
    for typed in [
        ": rectangle -80,-70 @260,140",
        ": circle 0,0 d 50",
        ": circle 40<60 5",
        ": polyline 90,17 @60,0 a @0,16 l @-60,0 a close",
        ": arc 150,-50 120,-30 90,-50",
        ": polyline -70,-30 @15,0 @0,60 @-15,-10 close",
        ": circle 3p 161,-55 165,-51 169,-55",
    ] {
        assert!(history.lines().any(|l| l.ends_with(typed)), "missing {typed:?} in\n{history}");
    }
    assert_eq!(history.lines().count(), 18, "one line per command and the save, no complaints:\n{history}");
    assert_eq!(png_size(&shot), (1280, 800));
}

#[test]
fn list_prints_the_plate_in_numbers() {
    let dir = out_dir("list");
    let (plate, listed) = (dir.join("plate.png"), dir.join("list.png"));
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/plate.cmd", "--shot", plate.to_str().unwrap()]);
    assert!(run.status.success());
    // the second script goes on where the first stopped
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--script", "examples/plate.cmd", "--script", "examples/list.cmd", "--shot", listed.to_str().unwrap(),
    ]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    let from = lines.iter().position(|l| *l == "Command: list").expect("list was typed");
    let expected = [
        "Command: list",
        "list - click an object (or type last, or a point on one): 25,0",
        "object 2 of 16: circle   center 0,0   radius 25   diameter 50   circumference 157.079632679   area 1963.495408494",
        "list - click an object (or type last, or a point on one): 25,34.64",
        "object 4 of 16: circle   center 20,34.64101615137755   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
        "list - click an object (or type last, or a point on one): 120,-50",
        "object 10 of 16: line from 90,-50 to 150,-50   length 60   angle 0\u{b0}   delta 60,0",
        "list - click an object (or type last, or a point on one): 120,-30",
        "object 11 of 16: arc   center 120,-62.5   radius 32.5   start angle 22.619864948040426\u{b0}   end angle 157.38013505195957\u{b0}   counterclockwise through 134.760270104\u{b0}   length 76.440338461   from 150,-50 to 90,-50",
        "list - click an object (or type last, or a point on one): -80,0",
        "object 1 of 16: polyline, closed, 4 vertices",
        "  1  -80,-70   line to 2   length 260   angle 0\u{b0}",
        "  2  180,-70   line to 3   length 140   angle 90\u{b0}",
        "  3  180,70    line to 4   length 260   angle 180\u{b0}",
        "  4  -80,70    line to 1   length 140   angle 270\u{b0}",
        "  total length 800   area 36400",
        // a click on empty space, then one on the bottom side of the slot
        "list - click an object (or type last, or a point on one): -36.292665,57.31663",
        "Nothing there.",
        "list - click an object (or type last, or a point on one): 120.787945,17.156863",
        "object 9 of 16: polyline, closed, 4 vertices",
        "  1  90,17    line to 2   length 60   angle 0\u{b0}",
        "  2  150,17   arc to 3   center 150,25   radius 8   270\u{b0} to 90\u{b0} ccw   length 25.132741229   bulge 1",
        "  3  150,33   line to 4   length 60   angle 180\u{b0}",
        "  4  90,33    arc to 1   center 90,25   radius 8   90\u{b0} to 270\u{b0} ccw   length 25.132741229   bulge 1",
        "  total length 170.265482457   area 1161.06192983",
        &format!("Saved {} (1280x800)", listed.display()),
    ];
    assert_eq!(lines[from..], expected);
    // Looking changed nothing: the two pictures differ only where the slot
    // is marked and the crosshair sits on it, 8 pixels round its box.
    // 1280x800 window: the drawing area is the top 612 rows, and the slot's
    // box is from 82,33 to 158,17 at 3.934 pixels per unit about 640,306.
    assert_eq!(png_size(&listed), (1280, 800));
    let outside_the_slot = Command::new("convert")
        .args([&plate, &listed])
        .args(["-crop", "1280x612+0+0", "+repage", "-fill", "black", "-draw", "rectangle 750,160 1085,270"])
        .args(["-metric", "AE", "-compare", "-format", "%[distortion]", "info:"])
        .output()
        .expect("this test needs ImageMagick's convert");
    assert_eq!(text(&outside_the_slot.stdout).trim(), "0", "{}", text(&outside_the_slot.stderr));
    assert_ne!(drawing_area_difference(&plate, &listed, 1280, 612), "0", "the slot is marked");
}

#[test]
fn refused_shapes_leave_the_drawing_as_it_was() {
    let dir = out_dir("refused");
    let (script, before, after) = (dir.join("refused.cmd"), dir.join("before.png"), dir.join("after.png"));
    std::fs::write(
        &script,
        format!(
            "rectangle 0,0 @100,60\n\
             circle 50,30 10\n\
             zoom extents\n\
             snapshot {}\n\
             circle 20,20 0\n\
             !esc\n\
             circle 3p 0,0 10,10 20,20\n\
             !esc\n\
             arc 0,0 30,0 60,0\n\
             !esc\n\
             arc c 80,40 80,40\n\
             !esc\n\
             rectangle 10,10 @0,25\n\
             !esc\n\
             polyline 5,5\n\
             !esc\n\
             arc 0,0 e 30,0 5\n\
             !esc\n\
             circle 2p 7,7 7,7\n\
             !esc\n",
            before.display()
        ),
    )
    .unwrap();
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--size", "640x480", "--script", script.to_str().unwrap(), "--shot", after.to_str().unwrap(),
    ]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let name = script.display();
    for refusal in [
        format!("{name}:5: The radius must be more than zero; no circle drawn."),
        format!("{name}:7: Those three points are in a line; no circle goes through them."),
        format!("{name}:9: Those three points are in a line; no arc goes through them."),
        format!("{name}:11: That point is the center; the arc would have no radius."),
        format!("{name}:13: A rectangle needs a width and a height; that corner is level with the first."),
        format!("{name}:17: A radius of 5 cannot reach between points 30 apart; it needs at least 15."),
        format!("{name}:19: That point has been given already; pick a different one."),
    ] {
        assert!(output.lines().any(|l| l == refusal), "missing {refusal:?} in\n{output}");
    }
    // 640x480 window: the drawing area is the top 292 rows.
    assert_eq!(drawing_area_difference(&before, &after, 640, 292), "0", "something was left in the drawing");
    // and the comparison does notice a shape when there is one
    let blank = dir.join("blank.png");
    let empty = dir.join("empty.cmd");
    std::fs::write(&empty, "rectangle 0,0 @100,60\nzoom extents\n").unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--size", "640x480", "--script", empty.to_str().unwrap(), "--shot", blank.to_str().unwrap()]);
    assert!(run.status.success());
    assert_ne!(drawing_area_difference(&before, &blank, 640, 292), "0");
}

#[test]
fn keys_and_mouse_reach_the_window_and_the_snapshot_is_what_it_shows() {
    let dir = out_dir("window");
    let run = in_xvfb(&["sh", "tests/drive_window.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let typed = dir.join("typed.png");
    let expected = [
        "Command: line",
        "line - first point: 10,20",
        "line - next point: @50<30",
        "line - next point (or undo): @5,0",
        // clicks at window pixels 600,200 and 700,100: 4 px per unit
        "line - next point (or close, undo): 112.625,52.275",
        "line - next point (or close, undo): 137.625,77.275",
        "line - next point (or close, undo):",
        "Command: line",
        // same pixel after zooming in around it with the wheel
        "line - first point: 137.625,77.275",
        // 60,40 pixels away after dragging the drawing 60,40 pixels
        "line - next point: 137.625,77.275",
        "*Cancel*",
        "Command:",
        "*Cancel*",
        // the view is back at 4 px per unit, moved 60,40 pixels by the drag
        "Command: circle",
        "circle - center point (or 2p, 3p for points on it): 22.625,37.275",
        "circle - radius (or d for diameter): 32.625,37.275",
        "Command: rect",
        "rectangle - first corner: -2.375,12.275",
        "rectangle - other corner: @30,20",
        "Command: pl",
        "polyline - first point: 47.625,-12.725",
        "polyline - next point (or a for arc, undo): 57.625,-12.725",
        "polyline - next point (or a for arc, close, undo): a",
        "polyline arc - end point (or s for second point, l for line, close, undo): 57.625,-2.725",
        "polyline arc - end point (or s for second point, l for line, close, undo):",
        // a click 5 pixels off the circle lists it; its centre was a click, and is stored to more
        // digits than the six the click was echoed with
        "Command: list",
        "list - click an object (or type last, or a point on one): 33.375,36.275",
        "object 6 of 8: circle   center 22.625,37.27500000000002   radius 10   diameter 20   circumference 62.831853072   area 314.159265359",
        "list - click an object (or type last, or a point on one): 172.625,-0.225",
        "Nothing there.",
        "list - click an object (or type last, or a point on one):",
        "Command: arc c",
        "arc - center point: 97.625,12.275",
        "arc - start point: 107.625,12.275",
        &format!("arc - end point (counterclockwise from the start): snapshot {}", typed.display()),
        &format!("Saved {} (1000x700)", typed.display()),
        "Command: quit",
    ];
    // While the arc was half picked the screen showed its rubber band: the
    // dashed line from the centre straight up to the mouse has pixels of
    // exactly the preview colour, which nothing else in the drawing area has.
    let colours = Command::new("convert")
        .arg(dir.join("picking.png"))
        .args(["-crop", "1000x512+0+0", "+repage", "-format", "%c", "histogram:info:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    let colours = text(&colours.stdout);
    let band: u32 = colours
        .lines()
        .find(|l| l.contains("#F2C14E"))
        .and_then(|l| l.trim().split(':').next()?.trim().parse().ok())
        .unwrap_or(0);
    assert!(band >= 10, "{band} rubber band pixels on the screen\n{colours}");
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // While list was asking, the screen showed the circle it had listed in
    // the colour for marked objects: 80 pixels across, so some 250 round.
    let colours = Command::new("convert")
        .arg(dir.join("listed.png"))
        .args(["-crop", "1000x512+0+0", "+repage", "-format", "%c", "histogram:info:-"])
        .output()
        .unwrap();
    let colours = text(&colours.stdout);
    let marked: u32 = colours
        .lines()
        .find(|l| l.contains("#39D0FF"))
        .and_then(|l| l.trim().split(':').next()?.trim().parse().ok())
        .unwrap_or(0);
    assert!((200..=320).contains(&marked), "{marked} marked pixels on the screen\n{colours}");
    // PageUp and the wheel over the panel changed what the six history rows
    // (132 pixels from row 516) show, and PageDown brought the end back.
    let history_rows = |a: &str, b: &str| {
        let compare = Command::new("compare")
            .args(["-metric", "AE", "-extract", "1000x132+0+516"])
            .args([dir.join(a), dir.join(b)])
            .arg("null:")
            .output()
            .unwrap();
        text(&compare.stderr).trim().to_string()
    };
    let scrolled: f64 = history_rows("listed.png", "scrolled.png").parse().unwrap();
    assert!(scrolled > 2000.0, "scrolling changed only {scrolled} pixels");
    assert_eq!(history_rows("listed.png", "forward.png"), "0");

    // The drawing area (everything above the 188-pixel command panel and
    // status bar, which gained a line after the snapshot) must match the
    // X server's own copy of the window pixel for pixel.
    assert_eq!(png_size(&typed), (1000, 700));
    let screen = dir.join("screen.png");
    assert_eq!(png_size(&screen), (1000, 700));
    assert_eq!(drawing_area_difference(&typed, &screen, 1000, 512), "0", "the snapshot is not what the screen shows");
}
