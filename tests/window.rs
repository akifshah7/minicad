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
        format!("{name}:6: Unknown script line \"!jump\". There are !move !click !shiftclick !press !shiftpress !release !rclick !wheel !drag !enter !esc !delete !pageup !pagedown."),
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

/// How many pixels of exactly `colour` (as `#RRGGBB`) a part of a picture has; `part` is an
/// ImageMagick geometry such as `24x24+10+20`.
fn pixels_of(picture: &std::path::Path, part: &str, colour: &str) -> u32 {
    let colours = Command::new("convert")
        .arg(picture)
        .args(["-crop", part, "+repage", "-format", "%c", "histogram:info:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    text(&colours.stdout)
        .lines()
        .find(|l| l.contains(colour))
        .and_then(|l| l.trim().split(':').next()?.trim().parse().ok())
        .unwrap_or(0)
}

/// The nine objects `examples/snaps.cmd` draws, as `list` prints them.
const SNAPS_LISTED: [&str; 9] = [
    "object 1 of 9: line from 0,60 to 0,0   length 60   angle 270\u{b0}   delta 0,-60",
    "object 2 of 9: line from 0,0 to 100,0   length 100   angle 0\u{b0}   delta 100,0",
    "object 3 of 9: line from 100,0 to 100,40   length 40   angle 90\u{b0}   delta 0,40",
    "object 4 of 9: arc   center 80,40   radius 20   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 31.415926536   from 100,40 to 80,60",
    "object 5 of 9: line from 80,60 to 0,60   length 80   angle 180\u{b0}   delta -80,0",
    "object 6 of 9: circle   center 80,40   radius 8   diameter 16   circumference 50.265482457   area 201.06192983",
    "object 7 of 9: line from 0,30 to 78.22492696023967,47.80058431808259   length 80.224684481   angle 12.819721153\u{b0}   delta 78.22492696,17.800584318",
    "object 8 of 9: line from 50,0 to 50,60   length 60   angle 90\u{b0}   delta 0,60",
    "object 9 of 9: line from 50,41.37782098993222 to 100,22   length 53.623688295   angle 338.815839964\u{b0}   delta 50,-19.37782099",
];

#[test]
fn a_script_of_typed_snaps_draws_and_lists_the_same_at_any_zoom() {
    let dir = out_dir("zooms");
    // the same script after a one-line script that sets the view: the whole drawing 4 pixels across,
    // and a pixel a thousandth of a unit
    let mut histories = Vec::new();
    for (name, zoom) in [("far", "zoom 0.01"), ("near", "zoom 250")] {
        let view = dir.join(format!("{name}.cmd"));
        std::fs::write(&view, format!("{zoom}\n")).unwrap();
        let run = in_xvfb(&["timeout", "60", MINICAD, "--script", view.to_str().unwrap(), "--script", "examples/snaps.cmd"]);
        let history = text(&run.stdout);
        assert!(run.status.success(), "after {zoom}:\n{history}");
        assert_eq!(history.lines().next(), Some(format!("Command: {zoom}").as_str()));
        histories.push(history);
    }
    // everything printed after the zoom is the same, line for line
    let rest = |history: &str| history.lines().skip(1).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(rest(&histories[0]), rest(&histories[1]));
    // what each snap word gave ...
    let lines = rest(&histories[0]);
    let snapped: Vec<&str> = lines.iter().filter(|l| l.starts_with("  ") && l.contains(" at ")).map(String::as_str).collect();
    assert_eq!(
        snapped,
        [
            "  end at 100,0",
            "  end at 100,40",
            "  end at 80,60",
            "  end at 0,60",
            "  cen at 80,40",
            "  mid at 0,30",
            "  tan at 78.22492696023967,47.80058431808259",
            "  mid at 50,0",
            "  per at 50,60",
            "  int at 50,41.37782098993222",
            "  nea at 100,22",
        ]
    );
    // ... and what list then reads back from the drawing: the same numbers, digit for digit
    let listed: Vec<&str> = lines.iter().filter(|l| l.starts_with("object ")).map(String::as_str).collect();
    assert_eq!(listed, SNAPS_LISTED);
}

#[test]
fn clicks_in_a_script_snap_and_the_marker_is_in_the_picture() {
    let dir = out_dir("snaps");
    let shot = dir.join("snaps.png");
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--script", "examples/snaps.cmd", "--script", "examples/snap-clicks.cmd", "--shot", shot.to_str().unwrap(),
    ]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    // the two clicks, a few pixels off, are echoed with the snap and the point used
    let from = lines.iter().position(|l| *l == "Command: zoom w -20,-10 120,70").expect("the second script ran");
    assert_eq!(
        lines[from + 1..from + 7],
        [
            "Command: line",
            "line - first point: end 0,60",
            "line - next point: mid 50,30",
            "line - next point (or undo):",
            "Command: list last",
            "object 10 of 10: line from 0,60 to 50,30   length 58.309518948   angle 329.036243468\u{b0}   delta 50,-30",
        ]
    );
    // The picture: the mouse was left at 982,126, near the middle of the arc, which at 7.65 pixels
    // per unit about 640,306 is pixel 977,121. The marker for a middle, a triangle 20 pixels
    // across, is there with its name to the lower right, and that colour is nowhere else.
    assert_eq!(png_size(&shot), (1280, 800));
    let marker = pixels_of(&shot, "24x24+965+109", "#FF6AD5");
    assert!((50..=110).contains(&marker), "{marker} marker pixels round the middle of the arc");
    let named = pixels_of(&shot, "64x44+965+109", "#FF6AD5");
    assert!(named > marker + 60, "{named} pixels of marker and name");
    assert_eq!(pixels_of(&shot, "1280x800+0+0", "#FF6AD5"), named);
}

#[test]
fn the_tracking_script_lands_on_grid_axes_and_guides_and_shows_the_guide() {
    let dir = out_dir("tracking");
    let shot = dir.join("tracking.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/tracking.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    // the lengths typed with ortho on and on the two polar guides, as the entries they stand for
    let lengths: Vec<&str> = lines.iter().filter(|l| l.starts_with("  @")).copied().collect();
    assert_eq!(lengths, ["  @25<180", "  @40<30", "  @40<150"]);
    // grid snap put the base on 0,0 and 80,0; ortho took the click straight up and the typed 25
    // exactly level; the lines of 40 at 30 and 150 degrees both end at a height of exactly 20
    let listed: Vec<&str> = lines.iter().filter(|l| l.starts_with("object ")).copied().collect();
    assert_eq!(
        listed,
        [
            "object 1 of 6: line from 0,0 to 80,0   length 80   angle 0\u{b0}   delta 80,0",
            "object 2 of 6: line from 80,0 to 80,30   length 30   angle 90\u{b0}   delta 0,30",
            "object 3 of 6: line from 80,30 to 55,30   length 25   angle 180\u{b0}   delta -25,0",
            "object 4 of 6: line from 0,0 to 34.64101615137755,20   length 40   angle 30\u{b0}   delta 34.641016151,20",
            "object 5 of 6: line from 80,0 to 45.35898384862245,20   length 40   angle 150\u{b0}   delta -34.641016151,20",
            "object 6 of 6: line from 34.64101615137755,20 to 45.35898384862245,20   length 10.717967697   angle 0\u{b0}   delta 10.717967697,0",
        ]
    );
    // The picture: a line is half drawn from 55,30 with the mouse at 704,121, near the guide at 60
    // degrees. At 8 pixels per unit about 640,306 the foot of the mouse on the guide is pixel
    // 699,118. The cross on it and the angle beside it are in the guide's colour ...
    assert_eq!(png_size(&shot), (1280, 800));
    let label = pixels_of(&shot, "70x40+690+105", "#58E0A8");
    assert!(label > 100, "{label} pixels of cross and angle");
    // ... and so is the guide itself, which runs on from there to the top edge at column 767.
    // A line at 60 degrees crosses pixels at a slant, so few of them are lit in full: pixels near
    // that colour are counted. It runs 111 pixels through this part, half of that in dashes.
    let guide = Command::new("convert")
        .arg(&shot)
        .args(["-crop", "60x90+712+0", "+repage", "-fuzz", "30%", "-fill", "#58E0A8", "-opaque", "#58E0A8"])
        .args(["-format", "%c", "histogram:info:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    let guide: u32 = text(&guide.stdout)
        .lines()
        .find(|l| l.contains("#58E0A8"))
        .and_then(|l| l.trim().split(':').next()?.trim().parse().ok())
        .unwrap_or(0);
    assert!((40..=70).contains(&guide), "{guide} guide pixels above the mouse");
    // nothing else in the picture has that colour: the status bar names the aids in its own
    assert_eq!(pixels_of(&shot, "1280x188+0+612", "#58E0A8"), 0);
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
        // same pixel after zooming in around it with the wheel; the end of the line drawn there is
        // under the mouse, and "none" has the click taken as it is instead of snapped to that end
        "line - first point: none",
        "line - first point: 137.625,77.275",
        // 60,40 pixels away after dragging the drawing 60,40 pixels
        "line - next point: none",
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
        // a click 4 pixels right of and 3 above the corner of the rectangle that was clicked at
        // 200,400: the line starts on the corner, not a unit and three quarters of a unit away
        "Command: line",
        "line - first point: end <the corner>",
        "line - next point: @10,0",
        "line - next point (or undo):",
        // polar tracking: a line from 100,0 with the mouse 62 pixels across and up from it, on the
        // guide at 45 degrees, and a typed length
        "Command: polar 45",
        "Polar tracking on: a guide every 45\u{b0} from the last point.",
        "Command: line 100,0",
        "line - next point: 20",
        "  @20<45",
        "line - next point (or undo):",
        "Command: polar off",
        "Polar tracking off (guides every 45\u{b0}).",
        // a click 5 pixels off the circle lists it; its centre was a click, and is stored to more
        // digits than the six the click was echoed with
        "Command: list",
        "list - click an object (or type last, or a point on one): 33.375,36.275",
        "object 6 of 10: circle   center 22.625,37.27500000000002   radius 10   diameter 20   circumference 62.831853072   area 314.159265359",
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
    // The corner the click snapped to is echoed in full, to more digits than the six of the click
    // that made it; it must be that corner (-2.375,12.275), not the mouse (-1.375,13.025).
    let snapped = "line - first point: end ";
    let corner = history.lines().find_map(|l| l.strip_prefix(snapped)).unwrap_or_else(|| panic!("no click snapped:\n{history}"));
    let (x, y) = corner.split_once(',').unwrap();
    let (x, y): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
    assert!((x + 2.375).abs() < 1e-9 && (y - 12.275).abs() < 1e-9, "snapped to {corner}");
    let got: Vec<String> = history.lines().map(|l| if l.starts_with(snapped) { format!("{snapped}<the corner>") } else { l.to_string() }).collect();
    assert_eq!(got, expected);

    // Before that click, with the mouse those few pixels off the corner, the screen showed the end
    // marker on the corner: a square 20 pixels across in a colour nothing else has, and its name.
    let marker = pixels_of(&dir.join("snapping.png"), "24x24+188+388", "#FF6AD5");
    assert!((60..=100).contains(&marker), "{marker} marker pixels on the screen round the corner");

    // With the mouse near the 45 degree guide from 100,0 (pixel 610,449), the screen showed the
    // cross on the guide at pixel 671,387 and the angle beside it, in the guide's colour.
    let guide = pixels_of(&dir.join("polar.png"), "120x80+640+360", "#58E0A8");
    assert!(guide > 100, "{guide} pixels of guide, cross and angle on the screen");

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

/// The plate of `examples/copy.cmd` and its copy as `list` prints them: each object of the
/// original followed by its copy, which differs by 150 in every X and in nothing else.
const COPY_LISTED: [&str; 22] = [
    "object 1 of 10: polyline, closed, 4 vertices",
    "  1  -60,-40   line to 2   length 120   angle 0\u{b0}",
    "  2  60,-40    line to 3   length 80   angle 90\u{b0}",
    "  3  60,40     line to 4   length 120   angle 180\u{b0}",
    "  4  -60,40    line to 1   length 80   angle 270\u{b0}",
    "object 6 of 10: polyline, closed, 4 vertices",
    "  1  90,-40    line to 2   length 120   angle 0\u{b0}",
    "  2  210,-40   line to 3   length 80   angle 90\u{b0}",
    "  3  210,40    line to 4   length 120   angle 180\u{b0}",
    "  4  90,40     line to 1   length 80   angle 270\u{b0}",
    "object 2 of 10: circle   center 0,0   radius 15   diameter 30   circumference 94.247779608   area 706.858347058",
    "object 7 of 10: circle   center 150,0   radius 15   diameter 30   circumference 94.247779608   area 706.858347058",
    "object 3 of 10: circle   center 24.248711305964285,14   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 8 of 10: circle   center 174.2487113059643,14   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 4 of 10: circle   center -24.248711305964285,14   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 9 of 10: circle   center 125.75128869403571,14   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 5 of 10: polyline, closed, 4 vertices",
    "  1  -20,-30   line to 2   length 40   angle 0\u{b0}",
    "  2  20,-30    arc to 3   center 20,-25   radius 5   270\u{b0} to 90\u{b0} ccw   length 15.707963268   bulge 1",
    "object 10 of 10: polyline, closed, 4 vertices",
    "  1  130,-30   line to 2   length 40   angle 0\u{b0}",
    "  2  170,-30   arc to 3   center 170,-25   radius 5   270\u{b0} to 90\u{b0} ccw   length 15.707963268   bulge 1",
];

#[test]
fn a_typed_selection_and_copy_list_the_same_at_any_zoom() {
    let dir = out_dir("copy");
    let mut histories = Vec::new();
    for (name, zoom) in [("far", "zoom 0.01"), ("near", "zoom 250")] {
        let view = dir.join(format!("{name}.cmd"));
        // the example ends with zoom extents, which the listing does not depend on either
        std::fs::write(&view, format!("{zoom}\n")).unwrap();
        let run = in_xvfb(&["timeout", "60", MINICAD, "--script", view.to_str().unwrap(), "--script", "examples/copy.cmd"]);
        let history = text(&run.stdout);
        assert!(run.status.success(), "after {zoom}:\n{history}");
        histories.push(history);
    }
    let rest = |history: &str| history.lines().skip(1).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(rest(&histories[0]), rest(&histories[1]));
    let lines = rest(&histories[0]);
    // the window took the whole plate, the end snap found the corner, and copy says what it did
    let from = lines.iter().position(|l| l == "Command: select w -60,-40 60,40").expect("select was typed");
    assert_eq!(
        lines[from + 1..from + 6],
        [
            "Window -60,-40 to 60,40: 5 objects inside, 5 added; 5 in the selection.",
            "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends): copy end -61,-41 @150,0",
            "5 objects selected.",
            "  end at -60,-40",
            "Copied 5 objects by 150,0: the copies are objects 6 to 10.",
        ]
    );
    // what list reads back: the heading of each object and the first lines under it
    let mut listed = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("object ") {
            let under = if line.contains("polyline") { if line.starts_with("object 1 ") || line.starts_with("object 6 ") { 4 } else { 2 } } else { 0 };
            listed.extend(lines[i..=i + under].iter().map(String::as_str));
        }
    }
    assert_eq!(listed, COPY_LISTED);
}

#[test]
fn a_crossing_box_half_dragged_is_in_the_picture() {
    let dir = out_dir("selecting");
    let shot = dir.join("selecting.png");
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--script", "examples/copy.cmd", "--script", "examples/select-clicks.cmd", "--shot", shot.to_str().unwrap(),
    ]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    let from = lines.iter().position(|l| *l == "Command: zoom w -75,-76.5 245,76.5").expect("the second script ran");
    assert_eq!(
        lines[from + 1..from + 17],
        [
            "Selection cleared.",
            "Window 120.125,20.125 to 180.125,7.625: 2 objects inside, 2 added; 2 in the selection.",
            "Object 9 (circle) dropped; 1 in the selection.",
            "Command: delete",
            "Deleted 1 object; 9 left.",
            "Object 9 (polyline) selected; 1 in the selection.",
            "Command: move",
            "1 object selected.",
            "move - base point: end 130,-30",
            "move - second point: polar 90",
            "Polar tracking on: a guide every 90\u{b0} from the last point.",
            "move - second point: 55",
            "  @55<90",
            "Moved 1 object by 0,55.",
            "Command: polar off",
            "Polar tracking off (guides every 90\u{b0}).",
        ]
    );
    assert!(lines.contains(&"  1  130,25   line to 2   length 40   angle 0\u{b0}"), "the slot was listed where it went:\n{history}");
    // The picture, at 4 pixels a unit with 0,0 at pixel 300,306. The button went down at
    // 1180,500 and the mouse is at 880,330, to the left: a crossing box with a dashed edge in its
    // own colour, 300 by 170 pixels, and its name at the mouse. No window is on the screen.
    assert_eq!(png_size(&shot), (1280, 800));
    let edge = pixels_of(&shot, "301x1+880+500", "#8FDC5A");
    assert!((150..=200).contains(&edge), "{edge} of 301 pixels of the dashed bottom edge");
    let all = pixels_of(&shot, "1280x612+0+0", "#8FDC5A");
    assert!((600..=1000).contains(&all), "{all} pixels of crossing box and its name");
    assert_eq!(pixels_of(&shot, "330x200+865+315", "#8FDC5A"), all, "nothing of that colour is anywhere else");
    assert_eq!(pixels_of(&shot, "1280x612+0+0", "#5B9DFF"), 0);
    // What it would take if let go is marked: the outline of the copy (480 by 320 pixels) and its
    // bore (120 across), both of which it touches, and nothing of the original plate.
    let marked = pixels_of(&shot, "500x340+650+136", "#39D0FF");
    assert!((1700..=2100).contains(&marked), "{marked} marked pixels on the copy");
    assert_eq!(pixels_of(&shot, "1280x612+0+0", "#39D0FF"), marked);
    // The slot, selected and moved up to rows 166 to 206, is in the colour for what is selected.
    let selected = pixels_of(&shot, "220x60+790+156", "#FF9838");
    assert!((350..=520).contains(&selected), "{selected} selected pixels on the slot");
    assert_eq!(pixels_of(&shot, "1280x612+0+0", "#FF9838"), selected);
}

#[test]
fn the_mouse_and_keys_select_move_and_delete_in_the_window() {
    let dir = out_dir("select");
    let run = in_xvfb(&["sh", "tests/drive_select.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: circle 50.125,77.875 10",
        "Command: rect 100.125,52.875 @50,50",
        "Command: line 150.125,27.875 225.125,27.875",
        "line - next point (or undo):",
        // a click three pixels off the circle, then the same with Shift held
        "Object 1 (circle) selected; 1 in the selection.",
        "Object 1 (circle) dropped; 0 in the selection.",
        // dragged from pixel 380,80 right and down to 620,320, round the rectangle
        "Window 95.125,107.875 to 155.125,47.875: 1 object inside, 1 added; 1 in the selection.",
        // dragged from 950,420 left and up to 580,280, over the line and a corner of the rectangle
        "Crossing 237.625,22.875 to 145.125,57.875: 2 objects touched, 1 added; 2 in the selection.",
        "Command: move",
        "2 objects selected.",
        // a click four pixels right of and three above the corner of the rectangle snaps to it
        "move - base point: end 100.125,52.875",
        "move - second point: @-20,10",
        "Moved 2 objects by -20,10.",
        "Command: list last",
        "object 3 of 3: line from 130.125,37.875 to 205.125,37.875   length 75   angle 0\u{b0}   delta 75,0",
        "list - click an object (or type last, or a point on one):",
        // the Delete key, then a click on the circle and Escape
        "Deleted 2 objects; 1 left.",
        "Object 1 (circle) selected; 1 in the selection.",
        "Selection cleared.",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // With the circle selected and the mouse elsewhere, the screen showed it in the colour for
    // what is selected: 80 pixels across, so some 250 round.
    let selected = pixels_of(&dir.join("selected.png"), "1000x512+0+0", "#FF9838");
    assert!((200..=320).contains(&selected), "{selected} selected pixels on the screen");
    // While the window was being dragged the screen showed its solid edge, 240 pixels a side, and
    // its name, and the rectangle inside it marked as what it would take: 200 pixels a side.
    let window = dir.join("window.png");
    assert_eq!(pixels_of(&window, "200x1+400+80", "#5B9DFF"), 200, "the top edge is solid");
    let edge = pixels_of(&window, "1000x512+0+0", "#5B9DFF");
    assert!((1000..=1400).contains(&edge), "{edge} pixels of window and its name");
    assert_eq!(pixels_of(&window, "1000x512+0+0", "#39D0FF"), 800);
    assert_eq!(pixels_of(&window, "1000x512+0+0", "#8FDC5A"), 0);
    // While the crossing box was being dragged its edge was dashed, and the line and the rectangle
    // it touched were marked.
    let crossing = dir.join("crossing.png");
    let top = pixels_of(&crossing, "300x1+620+280", "#8FDC5A");
    assert!((150..=200).contains(&top), "{top} of 300 pixels of the dashed top edge");
    let marked = pixels_of(&crossing, "1000x512+0+0", "#39D0FF");
    assert!((1050..=1100).contains(&marked), "{marked} marked pixels on the screen");
    assert_eq!(pixels_of(&crossing, "1000x512+0+0", "#5B9DFF"), 0);
}
