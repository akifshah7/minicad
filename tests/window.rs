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

/// What `examples/trim.cmd` leaves, as `list` prints it. Every line and every arc ends on the
/// round point worked out by hand.
const TRIM_LISTED: [&str; 7] = [
    "object 1 of 7: arc   center 0,0   radius 50   start angle 53.13010235415598\u{b0}   end angle 306.86989764584405\u{b0}   counterclockwise through 253.739795292\u{b0}   length 221.429743559   from 30,40 to 30,-40",
    "object 2 of 7: line from 30,-40 to 30,40   length 80   angle 90\u{b0}   delta 0,80",
    "object 3 of 7: arc   center 150,0   radius 50   start angle 36.86989764584402\u{b0}   end angle 233.13010235415598\u{b0}   counterclockwise through 196.260204708\u{b0}   length 171.26933814   from 190,30 to 120,-40",
    "object 4 of 7: line from 90,-70 to 120,-40   length 42.426406871   angle 45\u{b0}   delta 30,30",
    "object 5 of 7: line from 190,30 to 220,60   length 42.426406871   angle 45\u{b0}   delta 30,30",
    "object 6 of 7: arc   center 300,0   radius 50   start angle 0\u{b0}   end angle 53.13010235415598\u{b0}   counterclockwise through 53.130102354\u{b0}   length 46.3647609   from 350,0 to 330,40",
    "object 7 of 7: line from 370,10 to 330,40   length 50   angle 143.130102354\u{b0}   delta -40,30",
];

/// The three objects `examples/extend.cmd` carries on.
const EXTEND_LISTED: [&str; 3] = [
    "object 2 of 5: line from -70,-60 to 30,40   length 141.421356237   angle 45\u{b0}   delta 100,100",
    "object 3 of 5: line from -90,50 to 0,50   length 90   angle 0\u{b0}   delta 90,0",
    "object 4 of 5: arc   center 150,0   radius 50   start angle 53.13010235415598\u{b0}   end angle 306.86989764584405\u{b0}   counterclockwise through 253.739795292\u{b0}   length 221.429743559   from 180,40 to 180,-40",
];

/// Everything a script prints after its first line, run after `zoom 0.01` and after `zoom 250`:
/// it has to be the same both times.
fn printed_at_two_zooms(dir: &std::path::Path, script: &str) -> Vec<String> {
    let mut histories = Vec::new();
    for (name, zoom) in [("far", "zoom 0.01"), ("near", "zoom 250")] {
        let view = dir.join(format!("{name}.cmd"));
        std::fs::write(&view, format!("{zoom}\n")).unwrap();
        let run = in_xvfb(&["timeout", "60", MINICAD, "--script", view.to_str().unwrap(), "--script", script]);
        let history = text(&run.stdout);
        assert!(run.status.success(), "{script} after {zoom}:\n{history}");
        histories.push(history.lines().skip(1).map(str::to_string).collect::<Vec<_>>());
    }
    assert_eq!(histories[0], histories[1], "{script} at two zooms");
    histories.remove(0)
}

#[test]
fn typed_trims_and_extends_list_their_new_ends_in_full_at_any_zoom() {
    let dir = out_dir("trim");
    let lines = printed_at_two_zooms(&dir, "examples/trim.cmd");
    let listed: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("object ")).collect();
    assert_eq!(listed, TRIM_LISTED);
    // said as it went: the places are the meeting points, in full
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.contains(" trimmed ")).collect();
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

    let lines = printed_at_two_zooms(&dir, "examples/extend.cmd");
    let listed: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("object ")).collect();
    assert_eq!(listed, EXTEND_LISTED);
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.contains(" extended ")).collect();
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
}

#[test]
fn a_trim_or_extend_that_cannot_be_done_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/trim-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/trim-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/trim-refused.cmd:32: Object 2 (line) carried on from its end at -70,60 never meets a boundary. Nothing changed.",
            "examples/trim-refused.cmd:35: Object 3 (line) carried on from its end at -70,-60 never meets a boundary. Nothing changed.",
            "examples/trim-refused.cmd:40: Object 4 (arc) carried on round from its end at 150,50 meets no boundary before it is back at its other end. Nothing changed.",
            "examples/trim-refused.cmd:43: Object 1 (circle) has no end to carry on. Nothing changed.",
            "examples/trim-refused.cmd:49: Object 1 (circle) meets the boundaries at one point only, 0,-50; a piece of a circle lies between two. Nothing changed.",
            "examples/trim-refused.cmd:52: Object 2 (line) is not crossed by a boundary between its ends, so there is no piece to cut off. Nothing changed.",
        ]
    );
    // the six objects as list printed them before anything was asked, and again after
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ")).collect();
    assert_eq!(listed.len(), 12, "{output}");
    assert_eq!(listed[..6], listed[6..]);
    assert_eq!(listed[0], "object 1 of 6: circle   center 0,0   radius 50   diameter 100   circumference 314.159265359   area 7853.981633974");
    assert_eq!(listed[3], "object 4 of 6: arc   center 150,0   radius 50   start angle 90\u{b0}   end angle 180\u{b0}   counterclockwise through 90\u{b0}   length 78.53981634   from 150,50 to 100,0");
}

#[test]
fn clicks_in_a_script_trim_and_extend_and_the_piece_under_the_mouse_is_in_the_picture() {
    let dir = out_dir("trim-clicks");
    let shot = dir.join("trim.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/trim-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history
        .lines()
        .filter(|l| l.starts_with("Crossing ") || l.starts_with("Boundaries") || l.starts_with("Object ") || l.starts_with("object "))
        .collect();
    assert_eq!(
        said,
        [
            "Crossing 30.125,29.875 to -29.875,-30.125: 4 objects touched, 4 added; 4 in the selection.",
            "Boundaries: the 4 objects selected.",
            "Object 1 (line) trimmed between -20,20 and 20,20; the piece beyond is object 6.",
            "Object 2 (line) trimmed between -20,-20 and 20,-20; the piece beyond is object 7.",
            "Object 3 (line) trimmed between -20,-20 and -20,20; the piece beyond is object 8.",
            "Object 4 (line) trimmed between 20,-20 and 20,20; the piece beyond is object 9.",
            "Object 5 (circle) trimmed between 56.568542494923804,-20 and 56.568542494923804,20; it is now an arc.",
            "Object 5 (arc) trimmed between -56.568542494923804,20 and -56.568542494923804,-20; the piece beyond is object 10.",
            "Object 5 (arc) trimmed between 20,56.568542494923804 and -20,56.568542494923804; the piece beyond is object 11.",
            "Boundaries: the 8 objects selected.",
            "Object 12 (line) extended to 30,20.",
            "Object 12 (line) extended to 30,-20.",
            "object 12 of 12: line from 30,-20 to 30,20   length 40   angle 90\u{b0}   delta 0,40",
            "object 1 of 12: line from -70,20 to -20,20   length 50   angle 0\u{b0}   delta 50,0",
            "object 5 of 12: arc   center 0,0   radius 60   start angle 19.47122063449069\u{b0}   end angle 70.52877936550931\u{b0}   counterclockwise through 51.057558731\u{b0}   length 53.467350473   from 56.568542494923804,20 to 20,56.568542494923804",
            "Boundaries: the 8 objects selected.",
        ]
    );
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306. The mouse is at 640,546, on the
    // bottom of the circle, and trim is asking: the piece across the road to the south, from
    // column 560 to 720, is marked, and nothing else is.
    assert_eq!(png_size(&shot), (1280, 800));
    let marked = pixels_of(&shot, "164x20+558+528", "#39D0FF");
    assert!((130..=175).contains(&marked), "{marked} marked pixels on a piece 163 long");
    assert_eq!(pixels_of(&shot, "1280x612+0+0", "#39D0FF"), marked);
    // The eight pieces of road, 200 pixels each, are the boundaries, in the colour for what is
    // selected. The stop line and the rest of the circle are not.
    let selected = pixels_of(&shot, "1280x612+0+0", "#FF9838");
    assert!((1500..=1700).contains(&selected), "{selected} selected pixels");
    assert_eq!(pixels_of(&shot, "1x150+760+231", "#FF9838"), 0, "the stop line is no boundary");
    assert_eq!(pixels_of(&shot, "1x150+760+231", "#F0F0F0"), 150);
    // the middle of the crossroads is open: nothing is drawn where the lines crossed it but
    // the axes
    assert_eq!(pixels_of(&shot, "150x150+565+231", "#F0F0F0") + pixels_of(&shot, "150x150+565+231", "#FF9838"), 0);
}

#[test]
fn the_mouse_trims_and_extends_in_the_window() {
    let dir = out_dir("drive-trim");
    let run = in_xvfb(&["sh", "tests/drive_trim.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: line 25.125,52.875 125.125,52.875",
        "line - next point (or undo):",
        "Command: line 50.125,27.875 50.125,77.875",
        "line - next point (or undo):",
        "Command: line 100.125,27.875 100.125,77.875",
        "line - next point (or undo):",
        "Command: circle 175.125,52.875 25",
        "Command: line 190.125,15.375 190.125,90.375",
        "line - next point (or undo):",
        // a click on each upright, then the right button
        "Command: trim",
        "Object 2 (line) selected; 1 in the selection.",
        "Object 3 (line) selected; 2 in the selection.",
        "trim - select boundaries: click, drag, or type w, c, all, last, r (Enter when done):",
        "Boundaries: the 2 objects selected.",
        // a click three pixels under the level line, between the uprights
        "trim - click the piece to cut off (or type a point on it; Enter ends): 75.125,52.125",
        "Object 1 (line) trimmed between 50.125,52.875 and 100.125,52.875; the piece beyond is object 6.",
        "trim - click the piece to cut off (or type a point on it, undo; Enter ends):",
        // Escape, then the upright through the circle as the boundary and a click on the
        // circle to the right of it
        "Selection cleared.",
        "Command: trim",
        "Object 5 (line) selected; 1 in the selection.",
        "trim - select boundaries: click, drag, or type w, c, all, last, r (Enter when done):",
        "Boundaries: the 1 object selected.",
        "trim - click the piece to cut off (or type a point on it; Enter ends): 199.625,52.375",
        "Object 4 (circle) trimmed between 190.125,32.875 and 190.125,72.875; it is now an arc.",
        "trim - click the piece to cut off (or type a point on it, undo; Enter ends):",
        // a short line right of that upright, carried on to it by a click near its left end;
        // a click near its right end finds nothing ahead
        "Command: line 205.125,52.875 215.125,52.875",
        "line - next point (or undo):",
        "Command: extend",
        "Boundaries: the 1 object selected.",
        "extend - click near the end to carry on (or type a point near it; Enter ends): 206.375,52.125",
        "Object 7 (line) extended to 190.125,52.875.",
        "extend - click near the end to carry on (or type a point near it, undo; Enter ends): 213.875,52.125",
        "Object 7 (line) carried on from its end at 215.125,52.875 never meets a boundary. Nothing changed.",
        "extend - click near the end to carry on (or type a point near it, undo; Enter ends):",
        "Command: list last",
        "object 7 of 7: line from 190.125,52.875 to 215.125,52.875   length 25   angle 0\u{b0}   delta 25,0",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // With the mouse over the level line between the two uprights, the screen marked the piece
    // a click would cut off, from column 200 to 400, and showed the uprights, 200 pixels each,
    // as the boundaries.
    let piece = dir.join("piece.png");
    let marked = pixels_of(&piece, "1000x512+0+0", "#39D0FF");
    assert!((170..=205).contains(&marked), "{marked} marked pixels on the screen");
    assert_eq!(pixels_of(&piece, "202x5+200+298", "#39D0FF"), marked, "all of them between the uprights");
    let selected = pixels_of(&piece, "1000x512+0+0", "#FF9838");
    assert!((380..=420).contains(&selected), "{selected} selected pixels on the screen");
    // With the mouse near the left end of the short line, the screen showed what a click would
    // add, dashed, from the upright at column 760 to the line's end at 820, and nothing marked.
    let added = dir.join("added.png");
    let dashed = pixels_of(&added, "60x1+761+300", "#F2C14E");
    assert!((28..=44).contains(&dashed), "{dashed} of 60 pixels of a dashed line");
    assert_eq!(pixels_of(&added, "1000x512+0+0", "#F2C14E"), dashed);
    assert_eq!(pixels_of(&added, "1000x512+0+0", "#39D0FF"), 0);
}

/// The fifteen copies `examples/offset.cmd` makes, as `list` prints them: every point is the
/// round one worked out by hand.
const OFFSET_LISTED: [&str; 57] = [
    "object 2 of 21: line from -3,4 to 37,34   length 50   angle 36.869897646\u{b0}   delta 40,30",
    "object 3 of 21: line from 3,-4 to 43,26   length 50   angle 36.869897646\u{b0}   delta 40,30",
    "object 4 of 21: line from -6,8 to 34,38   length 50   angle 36.869897646\u{b0}   delta 40,30",
    "object 6 of 21: circle   center 100,20   radius 20   diameter 40   circumference 125.663706144   area 1256.637061436",
    "object 7 of 21: circle   center 100,20   radius 30   diameter 60   circumference 188.495559215   area 2827.433388231",
    "object 8 of 21: circle   center 100,20   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 10 of 21: arc   center 200,0   radius 60   start angle 53.13010235415598\u{b0}   end angle 143.13010235415598\u{b0}   counterclockwise through 90\u{b0}   length 94.247779608   from 236,48 to 152,36",
    "object 11 of 21: arc   center 200,0   radius 25   start angle 53.13010235415598\u{b0}   end angle 143.13010235415598\u{b0}   counterclockwise through 90\u{b0}   length 39.26990817   from 215,20 to 180,15",
    "object 13 of 21: polyline, closed, 4 vertices",
    "  1  90,-82    line to 2   length 60   angle 0\u{b0}",
    "  2  150,-82   arc to 3   center 150,-72   radius 10   270\u{b0} to 90\u{b0} ccw   length 31.415926536   bulge 1",
    "  3  150,-62   line to 4   length 60   angle 180\u{b0}",
    "  4  90,-62    arc to 1   center 90,-72   radius 10   90\u{b0} to 270\u{b0} ccw   length 31.415926536   bulge 1",
    "  total length 182.831853072   area 1514.159265359",
    "object 14 of 21: polyline, closed, 4 vertices",
    "  1  90,-77    line to 2   length 60   angle 0\u{b0}",
    "  2  150,-77   arc to 3   center 150,-72   radius 5   270\u{b0} to 90\u{b0} ccw   length 15.707963268   bulge 1",
    "  3  150,-67   line to 4   length 60   angle 180\u{b0}",
    "  4  90,-67    arc to 1   center 90,-72   radius 5   90\u{b0} to 270\u{b0} ccw   length 15.707963268   bulge 1",
    "  total length 151.415926536   area 678.53981634",
    "object 16 of 21: polyline, closed, 5 vertices",
    "  1  6,-194    line to 2   length 84   angle 0\u{b0}",
    "  2  90,-194   line to 3   length 5   angle 36.869897646\u{b0}",
    "  3  94,-191   line to 4   length 45   angle 90\u{b0}",
    "  4  94,-146   line to 5   length 88   angle 180\u{b0}",
    "  5  6,-146    line to 1   length 48   angle 270\u{b0}",
    "  total length 270   area 4218",
    "object 17 of 21: polyline, closed, 4 vertices",
    "  1  15,-185   line to 2   length 70   angle 0\u{b0}",
    "  2  85,-185   line to 3   length 30   angle 90\u{b0}",
    "  3  85,-155   line to 4   length 70   angle 180\u{b0}",
    "  4  15,-155   line to 1   length 30   angle 270\u{b0}",
    "  total length 200   area 2100",
    "object 18 of 21: polyline, closed, 5 vertices",
    "  1  -6,-206    line to 2   length 100   angle 0\u{b0}",
    "  2  94,-206    line to 3   length 15   angle 36.869897646\u{b0}",
    "  3  106,-197   line to 4   length 63   angle 90\u{b0}",
    "  4  106,-134   line to 5   length 112   angle 180\u{b0}",
    "  5  -6,-134    line to 1   length 72   angle 270\u{b0}",
    "  total length 362   area 8010",
    "object 19 of 21: polyline, closed, 5 vertices",
    "  1  -12,-212   line to 2   length 108   angle 0\u{b0}",
    "  2  96,-212    line to 3   length 20   angle 36.869897646\u{b0}",
    "  3  112,-200   line to 4   length 72   angle 90\u{b0}",
    "  4  112,-128   line to 5   length 124   angle 180\u{b0}",
    "  5  -12,-128   line to 1   length 84   angle 270\u{b0}",
    "  total length 408   area 10320",
    "object 21 of 21: polyline, closed, 8 vertices",
    "  1  -6,-306    line to 2   length 46   angle 0\u{b0}",
    "  2  40,-306    arc to 3   center 40,-300   radius 6   270\u{b0} to 0\u{b0} ccw   length 9.424777961   bulge 0.414213562373095",
    "  3  46,-300    arc to 4   center 50,-300   radius 4   180\u{b0} to 0\u{b0} cw   length 12.566370614   bulge -1",
    "  4  54,-300    arc to 5   center 60,-300   radius 6   180\u{b0} to 270\u{b0} ccw   length 9.424777961   bulge 0.414213562373095",
    "  5  60,-306    line to 6   length 46   angle 0\u{b0}",
    "  6  106,-306   line to 7   length 72   angle 90\u{b0}",
    "  7  106,-234   line to 8   length 112   angle 180\u{b0}",
    "  8  -6,-234    line to 1   length 72   angle 270\u{b0}",
    "  total length 379.415926536   area 7975.415926536",
];

#[test]
fn typed_offsets_list_their_copies_in_full_at_any_zoom() {
    let dir = out_dir("offset");
    let lines = printed_at_two_zooms(&dir, "examples/offset.cmd");
    let listed: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(listed, OFFSET_LISTED);
    // said as it went: which object, how far or through where, and what the copy is
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("Object ")).collect();
    assert_eq!(
        said,
        [
            "Object 1 (line) offset by 5: the new line is object 2.",
            "Object 1 (line) offset by 5: the new line is object 3.",
            "Object 1 (line) offset through -6,8, 10 from it: the new line is object 4.",
            "Object 5 (circle) offset by 5: the new circle is object 6.",
            "Object 5 (circle) offset by 5: the new circle is object 7.",
            "Object 5 (circle) offset through 103,24, 20 from it: the new circle is object 8.",
            "Object 9 (arc) offset by 10: the new arc is object 10.",
            "Object 9 (arc) offset by 25: the new arc is object 11.",
            "Object 12 (polyline) offset by 2: the new polyline is object 13.",
            "Object 12 (polyline) offset by 3: the new polyline is object 14.",
            "Object 15 (polyline) offset by 6: the new polyline is object 16.",
            "Object 15 (polyline) offset by 15: the new polyline is object 17. Side 2 closed up at that distance and is left out.",
            "Object 15 (polyline) offset by 6: the new polyline is object 18.",
            "Object 15 (polyline) offset through 50,-212, 12 from it: the new polyline is object 19.",
            "Object 20 (polyline) offset by 6: the new polyline is object 21. 2 corners are rounded: the sides either side of them, carried on, no longer meet.",
        ]
    );
}

#[test]
fn an_offset_that_cannot_be_made_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/offset-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/offset-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/offset-refused.cmd:28: Object 1 (circle) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.",
            "examples/offset-refused.cmd:31: Object 2 (arc) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.",
            "examples/offset-refused.cmd:36: Object 3 (polyline) offset by 30 to that side leaves nothing: every side of it has closed up by then. Nothing changed.",
            "examples/offset-refused.cmd:42: Object 4 (polyline) cannot be offset by 3 to that side: near 60,-79 the copy would pass closer than that to another part of the outline, which pinches shut or doubles back there. Nothing changed.",
            "examples/offset-refused.cmd:45: Object 5 (line) passes through that point, 220,15, so it names no side of it; give a point to one side. Nothing changed.",
            "examples/offset-refused.cmd:50: Object 1 (circle) has its center at that point, 0,0, and nothing round a center goes through it. Nothing changed.",
        ]
    );
    // the five objects as list printed them before anything was asked, and again after
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(listed.len(), 46, "{output}");
    assert_eq!(listed[..23], listed[23..]);
    assert_eq!(listed[0], "object 1 of 5: circle   center 0,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634");
    assert_eq!(listed[22], "object 5 of 5: line from 200,0 to 240,30   length 50   angle 36.869897646\u{b0}   delta 40,30");
}

#[test]
fn clicks_in_a_script_offset_and_the_copy_under_the_mouse_is_in_the_picture() {
    let dir = out_dir("offset-clicks");
    let shot = dir.join("offset.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/offset-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history.lines().filter(|l| l.starts_with("Object ") || l.starts_with("object ") || l.contains(" cen ")).collect();
    assert_eq!(
        said,
        [
            "Object 1 (polyline) offset by 5: the new polyline is object 4.",
            "Object 2 (circle) offset by 5: the new circle is object 5.",
            "Object 3 (polyline) offset by 5: the new polyline is object 6.",
            "offset - point the copy goes through: cen -50,0",
            "Object 7 (line) offset through -50,0, 60 from it: the new line is object 8.",
            "object 4 of 8: polyline, closed, 4 vertices",
            "object 5 of 8: circle   center -50,0   radius 25   diameter 50   circumference 157.079632679   area 1963.495408494",
            "object 6 of 8: polyline, closed, 4 vertices",
            "object 8 of 8: line from -100,0 to 100,0   length 200   angle 0\u{b0}   delta 200,0",
        ]
    );
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306. Offset is asking for a side, the
    // slot is picked and the mouse is inside it at 800,300. The slot is marked: its straight
    // sides run along rows 266 and 346 from column 720 to 880, and nothing else is marked.
    assert_eq!(png_size(&shot), (1280, 800));
    let marked = pixels_of(&shot, "1280x612+0+0", "#39D0FF");
    assert!((560..=620).contains(&marked), "{marked} marked pixels");
    assert_eq!(pixels_of(&shot, "260x100+670+256", "#39D0FF"), marked, "all of them on the slot");
    for row in [265, 345] {
        let side = pixels_of(&shot, &format!("162x2+720+{row}"), "#39D0FF");
        assert!((155..=170).contains(&side), "{side} marked pixels along row {row}");
    }
    // The copy a click would make is 5 inside it, dashed: its straight sides run along rows 286
    // and 326, and its round ends, drawn in softened pixels, have none of exactly this colour.
    for row in [286, 326] {
        let dashed = pixels_of(&shot, &format!("162x1+720+{row}"), "#F2C14E");
        assert!((85..=105).contains(&dashed), "{dashed} of 160 pixels of a dashed side along row {row}");
    }
    assert_eq!(pixels_of(&shot, "1280x612+0+0", "#F2C14E"), pixels_of(&shot, "260x100+670+256", "#F2C14E"));
}

#[test]
fn the_mouse_offsets_in_the_window() {
    let dir = out_dir("drive-offset");
    let run = in_xvfb(&["sh", "tests/drive_offset.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: rectangle 25.125,27.875 @100,75",
        "Command: circle 175.125,52.875 5",
        // a click on the top side of the rectangle, then one inside it
        "Command: offset 5",
        "offset - click the object to offset (or type a point on it; Enter ends): 75.125,102.375",
        "offset - click the side to put the copy on (or type a point on that side): 75.125,65.375",
        "Object 1 (polyline) offset by 5: the new polyline is object 3.",
        // the circle, with a click outside it and then with one inside it
        "offset - click the object to offset (or type a point on it, undo; Enter ends): 180.125,52.625",
        "offset - click the side to put the copy on (or type a point on that side): 190.125,52.875",
        "Object 2 (circle) offset by 5: the new circle is object 4.",
        "offset - click the object to offset (or type a point on it, undo; Enter ends): 180.125,52.625",
        "offset - click the side to put the copy on (or type a point on that side): 176.375,52.875",
        "Object 2 (circle) has a radius of 5 and cannot be offset inward by 5: nothing would be left of it. Nothing changed.",
        "offset - click the object to offset (or type a point on it, undo; Enter ends): undo",
        "Object 4 is gone again.",
        "offset - click the object to offset (or type a point on it, undo; Enter ends):",
        // through a point 10 units left of the rectangle
        "Command: offset t",
        "offset - click the object to offset (or type a point on it; Enter ends): 25.625,65.375",
        "offset - point the copy goes through: 15.125,65.375",
        "Object 1 (polyline) offset through 15.125,65.375, 10 from it: the new polyline is object 4.",
        "offset - click the object to offset (or type a point on it, undo; Enter ends):",
        "Command: list last",
        "object 4 of 4: polyline, closed, 4 vertices",
        "  1  15.125,17.875     line to 2   length 120   angle 0\u{b0}",
        "  2  135.125,17.875    line to 3   length 95   angle 90\u{b0}",
        "  3  135.125,112.875   line to 4   length 120   angle 180\u{b0}",
        "  4  15.125,112.875    line to 1   length 95   angle 270\u{b0}",
        "  total length 430   area 11400",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // With the rectangle picked and the mouse inside it, the screen marked the rectangle, 400
    // by 300 pixels, and showed the copy a click would make 20 pixels inside it, dashed: along
    // row 120 from column 120 to 480.
    let copy = dir.join("copy.png");
    let marked = pixels_of(&copy, "1000x512+0+0", "#39D0FF");
    assert!((1350..=1450).contains(&marked), "{marked} marked pixels on the screen");
    let dashed = pixels_of(&copy, "360x1+120+120", "#F2C14E");
    assert!((165..=200).contains(&dashed), "{dashed} of 360 pixels of a dashed side");
    let all = pixels_of(&copy, "1000x512+0+0", "#F2C14E");
    assert!((560..=680).contains(&all), "{all} pixels of the dashed copy on the screen");
}

/// Every object of `examples/fillet.cmd`, as `list` prints them: every end, every centre and
/// every point where an arc touches is the round one worked out by hand.
const FILLET_LISTED: [&str; 33] = [
    "object 1 of 24: line from 0,0 to 90,0   length 90   angle 0\u{b0}   delta 90,0",
    "object 2 of 24: line from 100,10 to 100,60   length 50   angle 90\u{b0}   delta 0,50",
    "object 3 of 24: arc   center 90,10   radius 10   start angle 270\u{b0}   end angle 0\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 90,0 to 100,10",
    "object 4 of 24: line from 10,100 to 100,100   length 90   angle 0\u{b0}   delta 90,0",
    "object 5 of 24: line from 6,108 to 60,180   length 90   angle 53.130102354\u{b0}   delta 54,72",
    "object 6 of 24: arc   center 10,105   radius 5   start angle 143.13010235415598\u{b0}   end angle 270\u{b0}   counterclockwise through 126.869897646\u{b0}   length 11.071487178   from 6,108 to 10,100",
    "object 7 of 24: arc   center 200,0   radius 50   start angle 53.13010235415598\u{b0}   end angle 90\u{b0}   counterclockwise through 36.869897646\u{b0}   length 32.17505544   from 230,40 to 200,50",
    "object 8 of 24: line from 239,37 to 280,37   length 41   angle 0\u{b0}   delta 41,0",
    "object 9 of 24: arc   center 239,52   radius 15   start angle 233.13010235415598\u{b0}   end angle 270\u{b0}   counterclockwise through 36.869897646\u{b0}   length 9.652516632   from 230,40 to 239,37",
    "object 10 of 24: arc   center 200,-100   radius 50   start angle 0\u{b0}   end angle 53.13010235415598\u{b0}   counterclockwise through 53.130102354\u{b0}   length 46.3647609   from 250,-100 to 230,-60",
    "object 11 of 24: line from 190,-58 to 224,-58   length 34   angle 0\u{b0}   delta 34,0",
    "object 12 of 24: arc   center 224,-68   radius 10   start angle 53.13010235415598\u{b0}   end angle 90\u{b0}   counterclockwise through 36.869897646\u{b0}   length 6.435011088   from 230,-60 to 224,-58",
    "object 13 of 24: arc   center 517,156   radius 130   start angle 233.13010235415598\u{b0}   end angle 270\u{b0}   counterclockwise through 36.869897646\u{b0}   length 83.655144143   from 439,52 to 517,26",
    "object 14 of 24: arc   center 350,120   radius 65   start angle 270\u{b0}   end angle 292.61986494804046\u{b0}   counterclockwise through 22.619864948\u{b0}   length 25.66142278   from 350,55 to 375,60",
    "object 15 of 24: arc   center 400,0   radius 65   start angle 53.13010235415598\u{b0}   end angle 112.61986494804043\u{b0}   counterclockwise through 59.489762594\u{b0}   length 67.488994852   from 439,52 to 375,60",
    "object 16 of 24: line from 0,-200 to 80,-140   length 100   angle 36.869897646\u{b0}   delta 80,60",
    "object 17 of 24: line from 100,-200 to 80,-140   length 63.245553203   angle 108.434948823\u{b0}   delta -20,60",
    "object 18 of 24: polyline, closed, 8 vertices",
    "  1  200,-250                  line to 2   length 11.547005384   angle 300\u{b0}",
    "  2  205.77350269189625,-260   line to 3   length 84.226497308   angle 0\u{b0}",
    "  3  290,-260                  arc to 4   center 290,-250   radius 10   270\u{b0} to 0\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  4  300,-250                  line to 5   length 40   angle 90\u{b0}",
    "  5  300,-210                  arc to 6   center 290,-210   radius 10   0\u{b0} to 90\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  6  290,-200                  line to 7   length 85   angle 180\u{b0}",
    "  7  205,-200                  line to 8   length 5.830951895   angle 210.963756532\u{b0}",
    "  8  200,-203                  line to 1   length 47   angle 270\u{b0}",
    "  total length 305.020381123   area 5920.71211922",
    "object 19 of 24: line from 0,-300 to 95,-300   length 95   angle 0\u{b0}   delta 95,0",
    "object 20 of 24: line from 100,-297 to 100,-240   length 57   angle 90\u{b0}   delta 0,57",
    "object 21 of 24: line from 95,-300 to 100,-297   length 5.830951895   angle 30.963756532\u{b0}   delta 5,3",
    "object 22 of 24: line from 330,-300 to 388,-300   length 58   angle 0\u{b0}   delta 58,0",
    "object 23 of 24: line from 400,-288 to 400,-240   length 48   angle 90\u{b0}   delta 0,48",
    "object 24 of 24: line from 388,-300 to 400,-288   length 16.970562748   angle 45\u{b0}   delta 12,12",
];

#[test]
fn typed_fillets_and_chamfers_list_their_touching_points_in_full_at_any_zoom() {
    let dir = out_dir("fillet");
    let lines = printed_at_two_zooms(&dir, "examples/fillet.cmd");
    let listed: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(listed, FILLET_LISTED);
    // said as it went: which objects, how, where they now end and what is between them
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("Object")).collect();
    assert_eq!(
        said,
        [
            "Objects 1 (line) and 2 (line) filleted with a radius of 10: they now end at 90,0 and 100,10, and the arc between those points, about 90,10, is object 3.",
            "Objects 4 (line) and 5 (line) filleted with a radius of 5: they now end at 10,100 and 6,108, and the arc between those points, about 10,105, is object 6.",
            "Objects 8 (line) and 7 (arc) filleted with a radius of 15: they now end at 239,37 and 230,40, and the arc between those points, about 239,52, is object 9.",
            "Objects 11 (line) and 10 (arc) filleted with a radius of 10: they now end at 224,-58 and 230,-60, and the arc between those points, about 224,-68, is object 12.",
            "Objects 13 (arc) and 14 (arc) filleted with a radius of 65: they now end at 439,52 and 375,60, and the arc between those points, about 400,0, is object 15.",
            "Objects 16 (line) and 17 (line) now end in a sharp corner at 80,-140.",
            "Object 18 (polyline) filleted with a radius of 10 between sides 1 and 2: the arc from 290,-260 to 300,-250, about 290,-250, is now side 2 of 5.",
            "Object 18 (polyline) filleted with a radius of 10 between sides 3 and 4: the arc from 300,-210 to 290,-200, about 290,-210, is now side 4 of 6.",
            "Object 18 (polyline) chamfered by 5 and 3 between sides 5 and 6: the cut from 205,-200 to 200,-203 is now side 6 of 7.",
            "Object 18 (polyline) chamfered by 10 at 30 degrees between sides 7 and 1: the cut from 200,-250 to 205.77350269189625,-260 is now side 1 of 8.",
            "Objects 19 (line) and 20 (line) chamfered by 5 and 3: they now end at 95,-300 and 100,-297, and the line between those points is object 21.",
            "Objects 22 (line) and 23 (line) chamfered by 12 at 45 degrees: they now end at 388,-300 and 400,-288, and the line between those points is object 24.",
        ]
    );
}

#[test]
fn a_fillet_or_chamfer_that_cannot_be_made_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/fillet-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/fillet-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/fillet-refused.cmd:40: Objects 1 (line) and 2 (line) are parallel: carried on they never meet, so there is no corner to round. Nothing changed.",
            "examples/fillet-refused.cmd:44: Objects 3 (line) and 4 (line) cannot be filleted with a radius of 80: the arc would touch object 4 (line) 80 from the corner at 300,0, and it ends 60 from there. Nothing changed.",
            "examples/fillet-refused.cmd:47: Sides 1 and 2 of object 10 (polyline) cannot be filleted with a radius of 80: the arc would touch side 2 80 from the corner at 400,-130, and it ends 60 from there. Nothing changed.",
            "examples/fillet-refused.cmd:53: Objects 6 (line) and 5 (arc) meet at 0,-50 running along each other, not at an angle: there is no corner there to round. Nothing changed.",
            "examples/fillet-refused.cmd:57: Objects 7 (line) and 5 (arc) cannot be filleted with a radius of 5: no arc that size fits in the corner between them. Nothing changed.",
            "examples/fillet-refused.cmd:60: Object 8 (circle) has no end to cut back or carry on: fillet works on lines, arcs and the corners of polylines. Nothing changed.",
            "examples/fillet-refused.cmd:63: Sides 1 and 3 of object 10 (polyline) do not share a corner: point at two sides that follow each other. Nothing changed.",
            "examples/fillet-refused.cmd:68: Objects 3 (line) and 4 (line) cannot be chamfered by 5 and 70: the cut would reach object 4 (line) 70 from the corner at 300,0, and it ends 60 from there. Nothing changed.",
            "examples/fillet-refused.cmd:71: Object 5 (arc) is not straight: chamfer cuts the corner between two lines, or two straight sides of a polyline. Nothing changed.",
            "examples/fillet-refused.cmd:77: Objects 3 (line) and 4 (line) cannot be chamfered by 10 at 90 degrees: a cut that leaves object 3 (line) at that angle never reaches object 4 (line). Nothing changed.",
        ]
    );
    // the ten objects as list printed them before anything was asked, and again after
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(listed.len(), 30, "{output}");
    assert_eq!(listed[..15], listed[15..]);
    assert_eq!(listed[3], "object 4 of 10: line from 300,0 to 300,60   length 60   angle 90\u{b0}   delta 0,60");
    assert_eq!(listed[14], "  total length 320   area 6000");
}

/// How many pixels of a part of a picture are more red than blue, as the dashed line of what
/// a click would draw is, softened or not, and nothing else in the drawing area but the X axis.
fn warm_pixels_of(picture: &std::path::Path, part: &str) -> u32 {
    let count = Command::new("convert")
        .arg(picture)
        .args(["-crop", part, "+repage", "-fx", "r>b+0.1", "-format", "%[fx:mean*w*h]", "info:"])
        .output()
        .expect("this test needs ImageMagick's convert");
    text(&count.stdout).trim().parse::<f64>().map_or(0, |n| n.round() as u32)
}

#[test]
fn clicks_in_a_script_fillet_and_the_arc_under_the_mouse_is_in_the_picture() {
    let dir = out_dir("fillet-clicks");
    let shot = dir.join("fillet.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/fillet-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history.lines().filter(|l| l.starts_with("Object") || l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(
        said,
        [
            "Object 1 (polyline) filleted with a radius of 15 between sides 1 and 2: the arc from 85,-50 to 100,-35, about 85,-35, is now side 2 of 5.",
            "Object 1 (polyline) filleted with a radius of 15 between sides 3 and 4: the arc from 100,35 to 85,50, about 85,35, is now side 4 of 6.",
            "Object 1 (polyline) chamfered by 10 and 20 between sides 5 and 6: the cut from -90,50 to -100,30 is now side 6 of 7.",
            "Objects 2 (line) and 3 (line) filleted with a radius of 10: they now end at 10,0 and 0,10, and the arc between those points, about 10,10, is object 4.",
            "object 1 of 4: polyline, closed, 7 vertices",
            "  1  -100,-50   line to 2   length 185   angle 0\u{b0}",
            "  2  85,-50     arc to 3   center 85,-35   radius 15   270\u{b0} to 0\u{b0} ccw   length 23.561944902   bulge 0.41421356237309503",
            "  3  100,-35    line to 4   length 70   angle 90\u{b0}",
            "  4  100,35     arc to 5   center 85,35   radius 15   0\u{b0} to 90\u{b0} ccw   length 23.561944902   bulge 0.41421356237309503",
            "  5  85,50      line to 6   length 175   angle 180\u{b0}",
            "  6  -90,50     line to 7   length 22.360679775   angle 243.434948823\u{b0}",
            "  7  -100,30    line to 1   length 80   angle 270\u{b0}",
            "  total length 579.484569579   area 19803.429173529",
            "object 2 of 4: line from 10,0 to 40,0   length 30   angle 0\u{b0}   delta 30,0",
            "object 3 of 4: line from 0,10 to 0,30   length 20   angle 90\u{b0}   delta 0,20",
            "object 4 of 4: arc   center 10,10   radius 10   start angle 180\u{b0}   end angle 270\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 0,10 to 10,0",
        ]
    );
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306. Fillet is asking for the
    // second side, the left side of the plate is pointed at and the mouse is on its bottom
    // side at 400,506. The plate is marked, and nothing else: its bottom side runs along row
    // 506 from column 240 to 980, and the cross in the middle is not marked.
    assert_eq!(png_size(&shot), (1280, 800));
    let marked = pixels_of(&shot, "1280x612+0+0", "#39D0FF");
    assert!((2150..=2350).contains(&marked), "{marked} marked pixels");
    // (less the 41 pixels the crosshair lies over)
    let side = pixels_of(&shot, "742x2+240+505", "#39D0FF");
    assert!((680..=745).contains(&side), "{side} marked pixels along the bottom side");
    assert_eq!(pixels_of(&shot, "180x140+630+180", "#39D0FF"), 0);
    // The arc a click would make is in the bottom left corner, dashed: a quarter circle of 60
    // pixels about pixel 300,446, and nothing dashed anywhere else below the X axis.
    let dashed = warm_pixels_of(&shot, "70x70+236+442");
    assert!((60..=110).contains(&dashed), "{dashed} pixels of the dashed arc");
    assert_eq!(warm_pixels_of(&shot, "1280x290+0+320"), dashed);
}

#[test]
fn the_mouse_fillets_and_chamfers_in_the_window() {
    let dir = out_dir("drive-fillet");
    let run = in_xvfb(&["sh", "tests/drive_fillet.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: line 25.125,27.875 125.125,27.875",
        "line - next point (or undo):",
        "Command: line 125.125,27.875 125.125,102.875",
        "line - next point (or undo):",
        "Command: rectangle 150.125,27.875 @75,75",
        // a click on the level line, then one on the upright
        "Command: fillet 10",
        "fillet - click the first line or arc, on the piece to keep (or type a point on it; Enter ends): 75.125,27.375",
        "fillet - click the second, on the piece to keep (or type a point on it): 125.625,65.375",
        "Objects 1 (line) and 2 (line) filleted with a radius of 10: they now end at 115.125,27.875 and 125.125,37.875, and the arc between those points, about 115.125,37.875, is object 4.",
        // the bottom and the right side of the rectangle, and undo
        "fillet - click the first line or arc, on the piece to keep (or type a point on it, undo; Enter ends): 187.625,27.375",
        "fillet - click the second, on the piece to keep (or type a point on it): 224.625,65.375",
        "Object 3 (polyline) filleted with a radius of 10 between sides 1 and 2: the arc from 215.125,27.875 to 225.125,37.875, about 215.125,37.875, is now side 2 of 5.",
        "fillet - click the first line or arc, on the piece to keep (or type a point on it, undo; Enter ends): undo",
        "Object 3 is as it was.",
        "fillet - click the first line or arc, on the piece to keep (or type a point on it, undo; Enter ends):",
        // the top and the left side of the rectangle
        "Command: chamfer 5 10",
        "chamfer - click the first line, on the piece to keep (or type a point on it; Enter ends): 187.625,102.375",
        "chamfer - click the second line, on the piece to keep (or type a point on it): 150.625,65.375",
        "Object 3 (polyline) chamfered by 5 and 10 between sides 3 and 4: the cut from 155.125,102.875 to 150.125,92.875 is now side 4 of 5.",
        "chamfer - click the first line, on the piece to keep (or type a point on it, undo; Enter ends):",
        // the two lines again, with a radius that does not fit
        "Command: fillet 80",
        "fillet - click the first line or arc, on the piece to keep (or type a point on it; Enter ends): 75.125,27.375",
        "fillet - click the second, on the piece to keep (or type a point on it): 125.625,65.375",
        "Objects 1 (line) and 2 (line) cannot be filleted with a radius of 80: the arc would touch object 2 (line) 80 from the corner at 125.125,27.875, and it ends 75 from there. Nothing changed.",
        "fillet - click the first line or arc, on the piece to keep (or type a point on it; Enter ends):",
        "Command: list last",
        "object 4 of 4: arc   center 115.125,37.875   radius 10   start angle 270\u{b0}   end angle 0\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 115.125,27.875 to 125.125,37.875",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // With the level line picked and the mouse on the upright, the screen marked both, 400 and
    // 300 pixels long, and nothing of the rectangle, and showed the arc a click would make,
    // dashed: a quarter circle of 40 pixels in the corner at pixel 500,400, and nowhere else.
    let arc = dir.join("arc.png");
    let level = pixels_of(&arc, "402x3+100+399", "#39D0FF");
    let upright = pixels_of(&arc, "3x302+499+100", "#39D0FF");
    assert!((380..=402).contains(&level) && (280..=302).contains(&upright), "{level} and {upright} marked pixels");
    assert_eq!(pixels_of(&arc, "300x300+600+100", "#39D0FF"), 0);
    let dashed = warm_pixels_of(&arc, "44x44+458+358");
    assert!((40..=75).contains(&dashed), "{dashed} pixels of the dashed arc");
    assert_eq!(warm_pixels_of(&arc, "1000x512+0+0"), dashed);
}

/// What `examples/break.cmd` lists: each object before it is broken, and its pieces after.
/// Every piece ends on the point given, or on the round point worked out by hand.
const BREAK_LISTED: [&str; 22] = [
    "object 1 of 9: line from 0,0 to 100,0   length 100   angle 0\u{b0}   delta 100,0",
    "object 1 of 10: line from 0,0 to 40,0   length 40   angle 0\u{b0}   delta 40,0",
    "object 10 of 10: line from 40,0 to 100,0   length 60   angle 0\u{b0}   delta 60,0",
    "object 2 of 10: line from 0,20 to 60,100   length 100   angle 53.130102354\u{b0}   delta 60,80",
    "object 2 of 11: line from 0,20 to 15,40   length 25   angle 53.130102354\u{b0}   delta 15,20",
    "object 11 of 11: line from 45,80 to 60,100   length 25   angle 53.130102354\u{b0}   delta 15,20",
    "object 3 of 11: line from 120,0 to 180,80   length 100   angle 53.130102354\u{b0}   delta 60,80",
    "object 3 of 12: line from 120,0 to 150,40   length 50   angle 53.130102354\u{b0}   delta 30,40",
    "object 12 of 12: line from 150,40 to 180,80   length 50   angle 53.130102354\u{b0}   delta 30,40",
    "object 5 of 12: line from 120,-80 to 150,-40   length 50   angle 53.130102354\u{b0}   delta 30,40",
    "object 5 of 13: line from 120,-80 to 135.24,-59.68   length 25.4   angle 53.130102354\u{b0}   delta 15.24,20.32",
    "object 13 of 13: line from 135.24,-59.68 to 150,-40   length 24.6   angle 53.130102354\u{b0}   delta 14.76,19.68",
    "object 6 of 13: arc   center 300,0   radius 50   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 78.53981634   from 350,0 to 300,50",
    "object 6 of 14: arc   center 300,0   radius 50   start angle 0\u{b0}   end angle 36.86989764584402\u{b0}   counterclockwise through 36.869897646\u{b0}   length 32.17505544   from 350,0 to 340,30",
    "object 14 of 14: arc   center 300,0   radius 50   start angle 36.86989764584402\u{b0}   end angle 90\u{b0}   counterclockwise through 53.130102354\u{b0}   length 46.3647609   from 340,30 to 300,50",
    "object 7 of 14: arc   center 300,-100   radius 50   start angle 0\u{b0}   end angle 180\u{b0}   counterclockwise through 180\u{b0}   length 157.079632679   from 350,-100 to 250,-100",
    "object 7 of 15: arc   center 300,-100   radius 50   start angle 0\u{b0}   end angle 36.86989764584402\u{b0}   counterclockwise through 36.869897646\u{b0}   length 32.17505544   from 350,-100 to 340,-70",
    "object 15 of 15: arc   center 300,-100   radius 50   start angle 126.86989764584402\u{b0}   end angle 180\u{b0}   counterclockwise through 53.130102354\u{b0}   length 46.3647609   from 270,-60 to 250,-100",
    "object 8 of 15: circle   center 450,0   radius 50   diameter 100   circumference 314.159265359   area 7853.981633974",
    "object 8 of 15: arc   center 450,0   radius 50   start angle 90\u{b0}   end angle 0\u{b0}   counterclockwise through 270\u{b0}   length 235.619449019   from 450,50 to 500,0",
    "object 9 of 15: circle   center 450,-120   radius 50   diameter 100   circumference 314.159265359   area 7853.981633974",
    "object 9 of 15: arc   center 450,-120   radius 50   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 78.53981634   from 500,-120 to 450,-70",
];

/// What `examples/join.cmd` lists: the pieces of each set before, and the one object after.
const JOIN_LISTED: [&str; 51] = [
    "object 1 of 18: line from 0,0 to 40,0   length 40   angle 0\u{b0}   delta 40,0",
    "object 2 of 18: line from 100,0 to 40,0   length 60   angle 180\u{b0}   delta -60,0",
    "object 1 of 17: line from 0,0 to 100,0   length 100   angle 0\u{b0}   delta 100,0",
    "object 2 of 17: line from 0,30 to 60,30   length 60   angle 0\u{b0}   delta 60,0",
    "object 3 of 17: line from 60,30 to 60,70   length 40   angle 90\u{b0}   delta 0,40",
    "object 2 of 16: polyline, open, 3 vertices",
    "  1  0,30    line to 2   length 60   angle 0\u{b0}",
    "  2  60,30   line to 3   length 40   angle 90\u{b0}",
    "  3  60,70",
    "  total length 100",
    "object 3 of 16: line from 250,10 to 250,60   length 50   angle 90\u{b0}   delta 0,50",
    "object 4 of 16: line from 150,0 to 240,0   length 90   angle 0\u{b0}   delta 90,0",
    "object 5 of 16: arc   center 240,10   radius 10   start angle 270\u{b0}   end angle 0\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 240,0 to 250,10",
    "object 6 of 16: line from 150,60 to 250,60   length 100   angle 0\u{b0}   delta 100,0",
    "object 7 of 16: line from 150,60 to 150,0   length 60   angle 270\u{b0}   delta 0,-60",
    "object 3 of 12: polyline, closed, 5 vertices",
    "  1  250,10   line to 2   length 50   angle 90\u{b0}",
    "  2  250,60   line to 3   length 100   angle 180\u{b0}",
    "  3  150,60   line to 4   length 60   angle 270\u{b0}",
    "  4  150,0    line to 5   length 90   angle 0\u{b0}",
    "  5  240,0    arc to 1   center 240,10   radius 10   270\u{b0} to 0\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  total length 315.707963268   area 5978.53981634",
    "object 4 of 12: arc   center 350,0   radius 50   start angle 0\u{b0}   end angle 36.86989764584402\u{b0}   counterclockwise through 36.869897646\u{b0}   length 32.17505544   from 400,0 to 390,30",
    "object 5 of 12: arc   center 350,0   radius 50   start angle 36.86989764584402\u{b0}   end angle 90\u{b0}   counterclockwise through 53.130102354\u{b0}   length 46.3647609   from 390,30 to 350,50",
    "object 4 of 11: arc   center 350,0   radius 50   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 78.53981634   from 400,0 to 350,50",
    "object 5 of 11: line from 0,-100 to 80,-100   length 80   angle 0\u{b0}   delta 80,0",
    "object 6 of 11: arc   center 80,-85   radius 15   start angle 270\u{b0}   end angle 90\u{b0}   counterclockwise through 180\u{b0}   length 47.123889804   from 80,-100 to 80,-70",
    "object 7 of 11: line from 80,-70 to 0,-70   length 80   angle 180\u{b0}   delta -80,0",
    "object 8 of 11: arc   center 0,-85   radius 15   start angle 90\u{b0}   end angle 270\u{b0}   counterclockwise through 180\u{b0}   length 47.123889804   from 0,-70 to 0,-100",
    "object 5 of 8: polyline, closed, 4 vertices",
    "  1  0,-100    line to 2   length 80   angle 0\u{b0}",
    "  2  80,-100   arc to 3   center 80,-85   radius 15   270\u{b0} to 90\u{b0} ccw   length 47.123889804   bulge 1",
    "  3  80,-70    line to 4   length 80   angle 180\u{b0}",
    "  4  0,-70     arc to 1   center 0,-85   radius 15   90\u{b0} to 270\u{b0} ccw   length 47.123889804   bulge 1",
    "  total length 254.247779608   area 3106.858347058",
    "object 6 of 8: polyline, open, 3 vertices",
    "  1  200,-100   line to 2   length 50   angle 0\u{b0}",
    "  2  250,-100   line to 3   length 30   angle 90\u{b0}",
    "  3  250,-70",
    "  total length 80",
    "object 7 of 8: arc   center 250,-55   radius 15   start angle 90\u{b0}   end angle 270\u{b0}   counterclockwise through 180\u{b0}   length 47.123889804   from 250,-40 to 250,-70",
    "object 6 of 7: polyline, open, 4 vertices",
    "  1  200,-100   line to 2   length 50   angle 0\u{b0}",
    "  2  250,-100   line to 3   length 30   angle 90\u{b0}",
    "  3  250,-70    arc to 4   center 250,-55   radius 15   270\u{b0} to 90\u{b0} cw   length 47.123889804   bulge -1",
    "  4  250,-40",
    "  total length 127.123889804",
    "object 7 of 7: line from 320,-100 to 350,-60   length 50   angle 53.130102354\u{b0}   delta 30,40",
    "object 7 of 8: line from 320,-100 to 335.24,-79.68   length 25.4   angle 53.130102354\u{b0}   delta 15.24,20.32",
    "object 8 of 8: line from 335.24,-79.68 to 350,-60   length 24.6   angle 53.130102354\u{b0}   delta 14.76,19.68",
    "object 7 of 7: line from 320,-100 to 350,-60   length 50   angle 53.130102354\u{b0}   delta 30,40",
];

/// What `examples/explode.cmd` lists: each polyline before, and its sides after.
const EXPLODE_LISTED: [&str; 51] = [
    "object 1 of 4: polyline, closed, 4 vertices",
    "  1  0,0      line to 2   length 100   angle 0\u{b0}",
    "  2  100,0    line to 3   length 60   angle 90\u{b0}",
    "  3  100,60   line to 4   length 100   angle 180\u{b0}",
    "  4  0,60     line to 1   length 60   angle 270\u{b0}",
    "  total length 320   area 6000",
    "object 1 of 7: line from 0,0 to 100,0   length 100   angle 0\u{b0}   delta 100,0",
    "object 5 of 7: line from 100,0 to 100,60   length 60   angle 90\u{b0}   delta 0,60",
    "object 6 of 7: line from 100,60 to 0,60   length 100   angle 180\u{b0}   delta -100,0",
    "object 7 of 7: line from 0,60 to 0,0   length 60   angle 270\u{b0}   delta 0,-60",
    "object 2 of 7: polyline, closed, 6 vertices",
    "  1  150,0    line to 2   length 90   angle 0\u{b0}",
    "  2  240,0    arc to 3   center 240,10   radius 10   270\u{b0} to 0\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  3  250,10   line to 4   length 40   angle 90\u{b0}",
    "  4  250,50   arc to 5   center 240,50   radius 10   0\u{b0} to 90\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  5  240,60   line to 6   length 90   angle 180\u{b0}",
    "  6  150,60   line to 1   length 60   angle 270\u{b0}",
    "  total length 311.415926536   area 5957.079632679",
    "object 2 of 12: line from 150,0 to 240,0   length 90   angle 0\u{b0}   delta 90,0",
    "object 8 of 12: arc   center 240,10   radius 10   start angle 270\u{b0}   end angle 0\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 240,0 to 250,10",
    "object 9 of 12: line from 250,10 to 250,50   length 40   angle 90\u{b0}   delta 0,40",
    "object 10 of 12: arc   center 240,50   radius 10   start angle 0\u{b0}   end angle 90\u{b0}   counterclockwise through 90\u{b0}   length 15.707963268   from 250,50 to 240,60",
    "object 11 of 12: line from 240,60 to 150,60   length 90   angle 180\u{b0}   delta -90,0",
    "object 12 of 12: line from 150,60 to 150,0   length 60   angle 270\u{b0}   delta 0,-60",
    "object 2 of 7: polyline, closed, 6 vertices",
    "  1  150,0    line to 2   length 90   angle 0\u{b0}",
    "  2  240,0    arc to 3   center 240,10   radius 10   270\u{b0} to 0\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  3  250,10   line to 4   length 40   angle 90\u{b0}",
    "  4  250,50   arc to 5   center 240,50   radius 10   0\u{b0} to 90\u{b0} ccw   length 15.707963268   bulge 0.41421356237309503",
    "  5  240,60   line to 6   length 90   angle 180\u{b0}",
    "  6  150,60   line to 1   length 60   angle 270\u{b0}",
    "  total length 311.415926536   area 5957.079632679",
    "object 3 of 7: polyline, closed, 4 vertices",
    "  1  0,-100    line to 2   length 80   angle 0\u{b0}",
    "  2  80,-100   arc to 3   center 80,-85   radius 15   270\u{b0} to 90\u{b0} ccw   length 47.123889804   bulge 1",
    "  3  80,-70    line to 4   length 80   angle 180\u{b0}",
    "  4  0,-70     arc to 1   center 0,-85   radius 15   90\u{b0} to 270\u{b0} ccw   length 47.123889804   bulge 1",
    "  total length 254.247779608   area 3106.858347058",
    "object 3 of 10: line from 0,-100 to 80,-100   length 80   angle 0\u{b0}   delta 80,0",
    "object 8 of 10: arc   center 80,-85   radius 15   start angle 270\u{b0}   end angle 90\u{b0}   counterclockwise through 180\u{b0}   length 47.123889804   from 80,-100 to 80,-70",
    "object 9 of 10: line from 80,-70 to 0,-70   length 80   angle 180\u{b0}   delta -80,0",
    "object 10 of 10: arc   center 0,-85   radius 15   start angle 90\u{b0}   end angle 270\u{b0}   counterclockwise through 180\u{b0}   length 47.123889804   from 0,-70 to 0,-100",
    "object 4 of 10: polyline, open, 4 vertices",
    "  1  150,-70    line to 2   length 50   angle 0\u{b0}",
    "  2  200,-70    arc to 3   center 200,-85   radius 15   90\u{b0} to 270\u{b0} cw   length 47.123889804   bulge -1",
    "  3  200,-100   line to 4   length 50   angle 180\u{b0}",
    "  4  150,-100",
    "  total length 147.123889804",
    "object 4 of 12: line from 150,-70 to 200,-70   length 50   angle 0\u{b0}   delta 50,0",
    "object 11 of 12: arc   center 200,-85   radius 15   start angle 270\u{b0}   end angle 90\u{b0}   counterclockwise through 180\u{b0}   length 47.123889804   from 200,-100 to 200,-70",
    "object 12 of 12: line from 200,-100 to 150,-100   length 50   angle 180\u{b0}   delta -50,0",
];

#[test]
fn typed_breaks_joins_and_explodes_list_the_same_ends_before_and_after_at_any_zoom() {
    let dir = out_dir("break");
    let listed = |lines: &[String]| -> Vec<String> {
        lines.iter().filter(|l| l.starts_with("object ") || (l.starts_with("  ") && !l.starts_with("  int"))).cloned().collect()
    };
    let said = |lines: &[String]| -> Vec<String> {
        lines.iter().filter(|l| l.starts_with("Object") && (l.contains(" broken ") || l.contains(" joined ") || l.contains(" exploded "))).cloned().collect()
    };
    let lines = printed_at_two_zooms(&dir, "examples/break.cmd");
    assert_eq!(listed(&lines), BREAK_LISTED);
    // said as it went: where each was broken, and what the pieces are
    assert_eq!(
        said(&lines),
        [
            "Object 1 (line) broken at 40,0: it now runs from 0,0 to 40,0, and the piece beyond, from 40,0 to 100,0, is object 10.",
            "Object 2 (line) broken between 15,40 and 45,80: it now runs from 0,20 to 15,40, and the piece beyond, from 45,80 to 60,100, is object 11.",
            "Object 3 (line) broken at 150,40: it now runs from 120,0 to 150,40, and the piece beyond, from 150,40 to 180,80, is object 12.",
            "Object 5 (line) broken at 135.24,-59.68: it now runs from 120,-80 to 135.24,-59.68, and the piece beyond, from 135.24,-59.68 to 150,-40, is object 13. 135,-59.5 is not on it, so the point of it nearest that is used, 135.24,-59.68.",
            "Object 6 (arc) broken at 340,30: it now runs from 350,0 round to 340,30, and the piece beyond, from 340,30 round to 300,50, is object 14.",
            "Object 7 (arc) broken between 340,-70 and 270,-60: it now runs from 350,-100 round to 340,-70, and the piece beyond, from 270,-60 round to 250,-100, is object 15.",
            "Object 8 (circle) broken between 500,0 and 450,50: the piece counterclockwise from the first to the second is taken out, and it is now an arc from 450,50 round to 500,0.",
            "Object 9 (circle) broken between 450,-70 and 500,-120: the piece counterclockwise from the first to the second is taken out, and it is now an arc from 500,-120 round to 450,-70.",
        ]
    );
    // the snap that the third break asked for gave the crossing itself
    assert!(lines.iter().any(|l| l == "  int at 150,40"));
    let lines = printed_at_two_zooms(&dir, "examples/join.cmd");
    assert_eq!(listed(&lines), JOIN_LISTED);
    assert_eq!(
        said(&lines),
        [
            "Objects 1 and 2 joined into one line from 0,0 to 100,0: it is object 1 of 17.",
            "Objects 2 and 3 joined into one open polyline of 2 sides: it is object 2 of 16.",
            "Objects 3, 4, 5, 6 and 7 joined into one closed polyline of 5 sides: it is object 3 of 12.",
            "Objects 4 and 5 joined into one arc from 400,0 round to 350,50, about 350,0: it is object 4 of 11.",
            "Objects 5, 6, 7 and 8 joined into one closed polyline of 4 sides: it is object 5 of 8.",
            "Objects 6 and 7 joined into one open polyline of 3 sides: it is object 6 of 7.",
            "Object 7 (line) broken at 335.24,-79.68: it now runs from 320,-100 to 335.24,-79.68, and the piece beyond, from 335.24,-79.68 to 350,-60, is object 8. 335,-79.5 is not on it, so the point of it nearest that is used, 335.24,-79.68.",
            "Objects 7 and 8 joined into one line from 320,-100 to 350,-60: it is object 7 of 7.",
        ]
    );
    let lines = printed_at_two_zooms(&dir, "examples/explode.cmd");
    assert_eq!(listed(&lines), EXPLODE_LISTED);
    assert_eq!(
        said(&lines),
        [
            "Object 1 (polyline, closed) exploded into 4 lines: side 1 is still object 1, and sides 2 to 4 are objects 5 to 7.",
            "Object 2 (polyline, closed) exploded into 4 lines and 2 arcs: side 1 is still object 2, and sides 2 to 6 are objects 8 to 12.",
            "Objects 2, 8, 9, 10, 11 and 12 joined into one closed polyline of 6 sides: it is object 2 of 7.",
            "Object 3 (polyline, closed) exploded into 2 lines and 2 arcs: side 1 is still object 3, and sides 2 to 4 are objects 8 to 10.",
            "Object 4 (polyline, open) exploded into 2 lines and 1 arc: side 1 is still object 4, and sides 2 and 3 are objects 11 and 12.",
        ]
    );
    // the plate lists the same before it is exploded and after it is joined again
    assert_eq!(EXPLODE_LISTED[10..18], EXPLODE_LISTED[24..32]);
}

#[test]
fn a_break_a_join_or_an_explode_that_cannot_be_made_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/break-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/break-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/break-refused.cmd:22: 100,0 is an end of object 1 (line), and a break there cuts nothing off. Nothing changed.",
            "examples/break-refused.cmd:26: The point of object 1 (line) nearest 120,5 is its end at 100,0, and a break there cuts nothing off. Nothing changed.",
            "examples/break-refused.cmd:29: Those two points take in the whole of object 1 (line), from end to end; delete takes an object out whole. Nothing changed.",
            "examples/break-refused.cmd:33: Object 3 (circle) cannot be broken at one point: it would still be the whole circle. Give a second point, and the piece counterclockwise from the first to the second is taken out. Nothing changed.",
            "examples/break-refused.cmd:36: Both points are at 250,0 on object 3 (circle); the piece of a circle that is taken out lies between two different points. Nothing changed.",
            "examples/break-refused.cmd:39: 200,0 is the center of object 3 (circle), as near one point of it as another; give a point on it. Nothing changed.",
            "examples/break-refused.cmd:43: Object 4 (polyline) cannot be broken: break cuts lines, arcs and circles. Explode it first, then break the side. Nothing changed.",
            "examples/break-refused.cmd:47: The point of object 2 (arc) nearest -40,130 is its end at 0,150, and a break there cuts nothing off. Nothing changed.",
        ]
    );
    // the four objects as list printed them before anything was asked, and again after
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(listed.len(), 18, "{output}");
    assert_eq!(listed[..9], listed[9..]);
    assert_eq!(listed[0], "object 1 of 4: line from 0,0 to 100,0   length 100   angle 0\u{b0}   delta 100,0");

    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/join-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/join-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/join-refused.cmd:68: Object 1 (line) ends at 100,0 and object 2 (line) at 100.001,0: those ends are 0.001 apart and do not touch. Ends are joined only where they are the same point. Nothing changed.",
            "examples/join-refused.cmd:73: Object 3 (line) ends at 100,-40 and object 4 (line) at 100.00000000000001,-40: those ends are 0.0000000000000142 apart and do not touch. Ends are joined only where they are the same point. Nothing changed.",
            "examples/join-refused.cmd:78: Object 5 (line) and object 6 (line) overlap: both run from 240,0 to 260,0. Pieces that lie over each other are not joined. Nothing changed.",
            "examples/join-refused.cmd:83: Object 7 (line) and object 8 (line) overlap: both run from 250,-40 to 300,-40. Pieces that lie over each other are not joined. Nothing changed.",
            "examples/join-refused.cmd:88: Object 9 (arc) and object 10 (arc) overlap: both run from 230,-60 to 200,-50. Pieces that lie over each other are not joined. Nothing changed.",
            "examples/join-refused.cmd:93: Object 12 (line) ends at 450,0, which is on object 11 (line) but is not an end of it; objects are joined end to end. Break object 11 there first. Nothing changed.",
            "examples/join-refused.cmd:98: 3 ends meet at 450,-60, of objects 13, 14 and 15; a join takes two ends at a point, one arriving and one leaving. Nothing changed.",
            "examples/join-refused.cmd:103: Object 16 (circle) has no end to join anything to. Nothing changed.",
            "examples/join-refused.cmd:108: Object 18 (polyline) is closed, so it has no end to join anything to. Nothing changed.",
            "examples/join-refused.cmd:113: Objects 20, 21 and 22 close up by themselves, which leaves no end for the others to join. Nothing changed.",
            "examples/join-refused.cmd:118: Object 1 (line) is one piece already; explode takes polylines apart. Nothing changed.",
        ]
    );
    // the twenty-three objects as list printed them before anything was asked, and again after
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(listed.len(), 56, "{output}");
    assert_eq!(listed[..28], listed[28..]);
    assert_eq!(listed[3], "object 4 of 23: line from 100.00000000000001,-40 to 100,-100   length 60   angle 270\u{b0}   delta 0,-60");
}

#[test]
fn clicks_in_a_script_break_explode_and_join_and_the_piece_to_go_is_in_the_picture() {
    let dir = out_dir("break-clicks");
    let shot = dir.join("break.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/break-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history.lines().filter(|l| l.starts_with("Object") || l.starts_with("object ") || l.starts_with("  ")).collect();
    assert_eq!(
        said,
        [
            "Object 2 (line) broken at 0,0: it now runs from -70,0 to 0,0, and the piece beyond, from 0,0 to 50,0, is object 5.",
            "Object 1 (polyline) selected; 1 in the selection.",
            "Object 1 (polyline, closed) exploded into 4 lines: side 1 is still object 1, and sides 2 to 4 are objects 6 to 8.",
            "Object 8 (line) dropped; 3 in the selection.",
            "Objects 1, 6 and 7 joined into one open polyline of 3 sides: it is object 1 of 6.",
            "object 1 of 6: polyline, open, 4 vertices",
            "  1  -100,-50   line to 2   length 200   angle 0\u{b0}",
            "  2  100,-50    line to 3   length 100   angle 90\u{b0}",
            "  3  100,50     line to 4   length 200   angle 180\u{b0}",
            "  4  -100,50",
            "  total length 500",
            "object 6 of 6: line from -100,50 to -100,-50   length 100   angle 270\u{b0}   delta 0,-100",
            "object 2 of 6: line from -70,0 to 0,0   length 70   angle 0\u{b0}   delta 70,0",
            "object 5 of 6: line from 0,0 to 50,0   length 50   angle 0\u{b0}   delta 50,0",
        ]
    );
    // the click near the crossing was put on it by the int snap
    assert!(history.lines().any(|l| l == "break - the point to break it at: int 0,0"), "{history}");
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306. Break is asking for its second
    // point on the circle of 80 pixels about pixel 880,226, the first is at its top and the
    // mouse at its left: the quarter between them, counterclockwise from the top, is marked,
    // and nothing else is, the rest of the circle included.
    assert_eq!(png_size(&shot), (1280, 800));
    let marked = pixels_of(&shot, "1280x612+0+0", "#39D0FF");
    assert!((90..=140).contains(&marked), "{marked} marked pixels");
    assert_eq!(pixels_of(&shot, "90x90+795+141", "#39D0FF"), marked);
}

#[test]
fn the_mouse_breaks_explodes_and_joins_in_the_window() {
    let dir = out_dir("drive-break");
    let run = in_xvfb(&["sh", "tests/drive_break.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: line 25.125,27.875 150.125,27.875",
        "line - next point (or undo):",
        "Command: line 75.125,15.375 75.125,52.875",
        "line - next point (or undo):",
        "Command: rectangle 175.125,52.875 @50,50",
        "Command: circle 200.125,22.875 15",
        // a click on the level line, a click two pixels from where the upright crosses it, and
        // the right button
        "Command: break",
        "break - click the object to break (or type a point on it; Enter ends): 50.125,27.375",
        "break - the point to break it at: int 75.125,27.875",
        "break - second point, to take out the piece between (Enter breaks at the first point only):",
        "Object 1 (line) broken at 75.125,27.875: it now runs from 25.125,27.875 to 75.125,27.875, and the piece beyond, from 75.125,27.875 to 150.125,27.875, is object 5.",
        // the piece beyond, from its middle to a point 100 pixels along, and undo
        "break - click the object to break (or type a point on it, undo; Enter ends): 125.125,27.375",
        "break - the point to break it at: mid 112.625,27.875",
        "break - second point, to take out the piece between (Enter breaks at the first point only): 137.625,27.875",
        "Object 5 (line) broken between 112.625,27.875 and 137.625,27.875: it now runs from 75.125,27.875 to 112.625,27.875, and the piece beyond, from 137.625,27.875 to 150.125,27.875, is object 6.",
        "break - click the object to break (or type a point on it, undo; Enter ends): undo",
        "Object 5 (line) is as it was, and object 6 is gone again.",
        "break - click the object to break (or type a point on it, undo; Enter ends):",
        // the circle: clicks on its outline are points of it, not its centre
        "Command: break",
        "break - click the object to break (or type a point on it; Enter ends): 185.125,22.875",
        "break - the point to break it at: 200.125,37.875",
        "break - second point; the piece counterclockwise from the first to it is taken out: 185.125,22.875",
        "Object 4 (circle) broken between 200.125,37.875 and 185.125,22.875: the piece counterclockwise from the first to the second is taken out, and it is now an arc from 185.125,22.875 round to 200.125,37.875.",
        "break - click the object to break (or type a point on it, undo; Enter ends):",
        // a click on the rectangle, explode, Shift and a click on its left side, join
        "Object 3 (polyline) selected; 1 in the selection.",
        "Command: explode",
        "Object 3 (polyline, closed) exploded into 4 lines: side 1 is still object 3, and sides 2 to 4 are objects 6 to 8.",
        "Object 8 (line) dropped; 3 in the selection.",
        "Command: join",
        "Objects 3, 6 and 7 joined into one open polyline of 3 sides: it is object 3 of 6.",
        // Escape, then the left piece of the level line and the upright, which is not end to end
        "Selection cleared.",
        "Object 1 (line) selected; 1 in the selection.",
        "Object 2 (line) selected; 2 in the selection.",
        "Command: join",
        "Object 1 (line) ends at 75.125,27.875, which is on object 2 (line) but is not an end of it; objects are joined end to end. Break object 2 there first. Nothing changed.",
        "Command: list last",
        "object 6 of 6: line from 175.125,102.875 to 175.125,52.875   length 50   angle 270\u{b0}   delta 0,-50",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // With the piece beyond picked, its middle given and the mouse 100 pixels further along,
    // the screen marked the piece a click would take out: row 400 from column 450 to 550 (less
    // what the crosshair lies over), and nothing else, the rest of the line included.
    let piece = dir.join("piece.png");
    let marked = pixels_of(&piece, "1000x512+0+0", "#39D0FF");
    assert!((70..=104).contains(&marked), "{marked} marked pixels");
    assert_eq!(pixels_of(&piece, "104x3+449+399", "#39D0FF"), marked);
}

/// What `examples/array.cmd` lists: each original before it is arrayed, and it and every copy after.
const ARRAY_LISTED: [&str; 89] = [
    "object 2 of 7: circle   center 50,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 2 of 12: circle   center 50,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 8 of 12: circle   center 25,43.30127018922193   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 9 of 12: circle   center -25,43.30127018922193   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 10 of 12: circle   center -50,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 11 of 12: circle   center -25,-43.30127018922193   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 12 of 12: circle   center 25,-43.30127018922193   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
    "object 4 of 12: circle   center 200.1,100.2   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 4 of 19: circle   center 200.1,100.2   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 13 of 19: circle   center 235.45533905932737,85.55533905932738   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 14 of 19: circle   center 250.1,50.2   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 15 of 19: circle   center 235.45533905932737,14.844660940672624   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 16 of 19: circle   center 200.1,0.2   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 17 of 19: circle   center 164.74466094067262,14.844660940672624   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 18 of 19: circle   center 150.1,50.2   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 19 of 19: circle   center 164.74466094067262,85.55533905932738   radius 4   diameter 8   circumference 25.132741229   area 50.265482457",
    "object 5 of 19: circle   center 0.3,-160.2   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 5 of 30: circle   center 0.3,-160.2   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 20 of 30: circle   center 25.7,-160.2   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 21 of 30: circle   center 51.1,-160.2   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 22 of 30: circle   center 76.5,-160.2   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 23 of 30: circle   center 0.3,-147.5   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 24 of 30: circle   center 25.7,-147.5   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 25 of 30: circle   center 51.1,-147.5   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 26 of 30: circle   center 76.5,-147.5   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 27 of 30: circle   center 0.3,-134.8   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 28 of 30: circle   center 25.7,-134.8   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 29 of 30: circle   center 51.1,-134.8   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 30 of 30: circle   center 76.5,-134.8   radius 3   diameter 6   circumference 18.849555922   area 28.274333882",
    "object 6 of 30: polyline, closed, 4 vertices",
    "  1  240,-162   line to 2   length 20   angle 0\u{b0}",
    "  2  260,-162   line to 3   length 4   angle 90\u{b0}",
    "  3  260,-158   line to 4   length 20   angle 180\u{b0}",
    "  4  240,-158   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
    "object 6 of 33: polyline, closed, 4 vertices",
    "  1  240,-162   line to 2   length 20   angle 0\u{b0}",
    "  2  260,-162   line to 3   length 4   angle 90\u{b0}",
    "  3  260,-158   line to 4   length 20   angle 180\u{b0}",
    "  4  240,-158   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
    "object 31 of 33: polyline, closed, 4 vertices",
    "  1  235.64101615137756,-141.73205080756887   line to 2   length 20   angle 30\u{b0}",
    "  2  252.96152422706632,-131.73205080756887   line to 3   length 4   angle 120\u{b0}",
    "  3  250.96152422706632,-128.26794919243113   line to 4   length 20   angle 210\u{b0}",
    "  4  233.64101615137756,-138.26794919243113   line to 1   length 4   angle 300\u{b0}",
    "  total length 48   area 80",
    "object 32 of 33: polyline, closed, 4 vertices",
    "  1  221.73205080756887,-126.35898384862246   line to 2   length 20   angle 60\u{b0}",
    "  2  231.73205080756887,-109.03847577293368   line to 3   length 4   angle 150\u{b0}",
    "  3  228.26794919243113,-107.03847577293368   line to 4   length 20   angle 240\u{b0}",
    "  4  218.26794919243113,-124.35898384862246   line to 1   length 4   angle 330\u{b0}",
    "  total length 48   area 80",
    "object 33 of 33: polyline, closed, 4 vertices",
    "  1  202,-120   line to 2   length 20   angle 90\u{b0}",
    "  2  202,-100   line to 3   length 4   angle 180\u{b0}",
    "  3  198,-100   line to 4   length 20   angle 270\u{b0}",
    "  4  198,-120   line to 1   length 4   angle 0\u{b0}",
    "  total length 48   area 80",
    "object 7 of 33: polyline, closed, 4 vertices",
    "  1  400,-162   line to 2   length 20   angle 0\u{b0}",
    "  2  420,-162   line to 3   length 4   angle 90\u{b0}",
    "  3  420,-158   line to 4   length 20   angle 180\u{b0}",
    "  4  400,-158   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
    "object 7 of 36: polyline, closed, 4 vertices",
    "  1  400,-162   line to 2   length 20   angle 0\u{b0}",
    "  2  420,-162   line to 3   length 4   angle 90\u{b0}",
    "  3  420,-158   line to 4   length 20   angle 180\u{b0}",
    "  4  400,-158   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
    "object 34 of 36: polyline, closed, 4 vertices",
    "  1  350,-112   line to 2   length 20   angle 0\u{b0}",
    "  2  370,-112   line to 3   length 4   angle 90\u{b0}",
    "  3  370,-108   line to 4   length 20   angle 180\u{b0}",
    "  4  350,-108   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
    "object 35 of 36: polyline, closed, 4 vertices",
    "  1  300,-162   line to 2   length 20   angle 0\u{b0}",
    "  2  320,-162   line to 3   length 4   angle 90\u{b0}",
    "  3  320,-158   line to 4   length 20   angle 180\u{b0}",
    "  4  300,-158   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
    "object 36 of 36: polyline, closed, 4 vertices",
    "  1  350,-212   line to 2   length 20   angle 0\u{b0}",
    "  2  370,-212   line to 3   length 4   angle 90\u{b0}",
    "  3  370,-208   line to 4   length 20   angle 180\u{b0}",
    "  4  350,-208   line to 1   length 4   angle 270\u{b0}",
    "  total length 48   area 80",
];

#[test]
fn typed_arrays_list_every_copy_in_full_at_any_zoom() {
    let dir = out_dir("array");
    let lines = printed_at_two_zooms(&dir, "examples/array.cmd");
    let listed: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("object ") || (l.starts_with("  ") && !l.starts_with("  cen") && !l.starts_with("  the middle")))
        .collect();
    assert_eq!(listed, ARRAY_LISTED);
    // the six holes on a radius of 50: the first as it was drawn, then every 60 degrees
    assert_eq!(
        ARRAY_LISTED[1..7].iter().map(|l| l.split("   ").nth(1).unwrap()).collect::<Vec<_>>(),
        [
            "center 50,0",
            "center 25,43.30127018922193",
            "center -25,43.30127018922193",
            "center -50,0",
            "center -25,-43.30127018922193",
            "center 25,-43.30127018922193"
        ]
    );
    let said: Vec<&String> = lines.iter().filter(|l| l.starts_with("Arrayed ")).collect();
    assert_eq!(
        said,
        [
            "Arrayed 1 object round 0,0, 6 in all through a full turn counterclockwise, 60\u{b0} apart, each turned as it goes: the 5 copies are objects 8 to 12.",
            "Arrayed 1 object round 200.1,50.2, 8 in all through a full turn clockwise, 45\u{b0} apart, each turned as it goes: the 7 copies are objects 13 to 19.",
            "Arrayed 1 object in 3 rows upwards, 12.7 apart, and 4 columns to the right, 25.4 apart: the 11 copies are objects 20 to 30.",
            "Arrayed 1 object round 200,-160, 4 in all through 90\u{b0} counterclockwise, 30\u{b0} apart, each turned as it goes: the 3 copies are objects 31 to 33.",
            "Arrayed 1 object round 360,-160, 4 in all through a full turn counterclockwise, 90\u{b0} apart, not turned, carried by 410,-160: the 3 copies are objects 34 to 36.",
        ]
    );
    // the center of the second flange came from its cen snap, and the middle of the last key was said
    assert!(lines.iter().any(|l| l == "  cen at 200.1,50.2"));
    assert!(lines.iter().any(|l| l == "  the middle, 410,-160"));
}

#[test]
fn an_array_that_cannot_be_made_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/array-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/array-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/array-refused.cmd:23: An array round a center needs 2 or more in all, counting the original; 1 would add nothing.",
            "examples/array-refused.cmd:26: An array round a center needs 2 or more in all, counting the original; 0 would add nothing.",
            "examples/array-refused.cmd:29: \"2.5\" is not a whole number, and objects are counted. Type one such as 4.",
            "examples/array-refused.cmd:32: The angle to fill cannot be zero; the copies would lie on top of the originals.",
            "examples/array-refused.cmd:35: The angle to fill cannot be more than 360 degrees, which is all the way round.",
            "examples/array-refused.cmd:38: That point is the center itself, so carried round it no copy would move. Give another point of the objects. Nothing changed.",
            "examples/array-refused.cmd:42: One row of one column is the objects as they are and would add nothing; give 2 columns or more.",
            "examples/array-refused.cmd:45: The distance cannot be zero; the copies would lie on top of the originals.",
            "examples/array-refused.cmd:49: 40000 places of 1 object would add 39999 objects; the most one array may add is 10000.",
            "examples/array-refused.cmd:56: Object 1 (circle) turned about 0,0 comes to lie exactly where it is, so a copy of it would be on top of it. Take it out of the selection first. Nothing changed.",
        ]
    );
    // the three objects as list printed them before anything was asked, and again after
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ")).collect();
    assert_eq!(listed.len(), 6, "{output}");
    assert_eq!(listed[..3], listed[3..]);
    assert_eq!(listed[2], "object 3 of 3: circle   center 50,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634");
}

#[test]
fn clicks_in_a_script_array_and_the_copies_to_come_are_in_the_picture() {
    let dir = out_dir("array-clicks");
    let shot = dir.join("array.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/array-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history.lines().filter(|l| l.starts_with("Arrayed ") || l.starts_with("object ") || l.contains(" cen ")).collect();
    assert_eq!(
        said,
        [
            "array - center point to go round: cen 0,0",
            "Arrayed 1 object round 0,0, 6 in all through a full turn counterclockwise, 60\u{b0} apart, each turned as it goes: the 5 copies are objects 4 to 8.",
            "object 2 of 8: circle   center 45,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            "object 4 of 8: circle   center 22.5,38.97114317029974   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            "object 5 of 8: circle   center -22.5,38.97114317029974   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            "object 6 of 8: circle   center -45,0   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            "object 7 of 8: circle   center -22.5,-38.97114317029974   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            "object 8 of 8: circle   center 22.5,-38.97114317029974   radius 5   diameter 10   circumference 31.415926536   area 78.53981634",
            "array - center point to go round: cen 0,0",
        ]
    );
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306. Array is asking for the point
    // the key is carried round by, and the mouse is on its lower left corner, 20,-4. The three
    // copies a click would make are dashed, each 40 by 32 pixels with that corner where a
    // quarter turn, a half turn and three quarters of one take it: pixels 656,226 and 560,290
    // and 624,386. Nothing else is dashed.
    assert_eq!(png_size(&shot), (1280, 800));
    let dashed = pixels_of(&shot, "1280x612+0+0", "#F2C14E");
    assert!((200..=300).contains(&dashed), "{dashed} dashed pixels");
    let copies = ["44x36+654+192", "44x36+558+256", "44x36+622+352"].map(|part| pixels_of(&shot, part, "#F2C14E"));
    assert_eq!(copies, [dashed / 3; 3], "{dashed} dashed pixels in all");
}

#[test]
fn the_mouse_arrays_in_the_window() {
    let dir = out_dir("drive-array");
    let run = in_xvfb(&["sh", "tests/drive_array.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: circle 125.125,64.125 40",
        "Command: circle 155.125,64.125 4",
        "Command: rectangle 140.125,61.125 @8,6",
        // a click on the hole, array p, a click near the middle of the flange, 6 and the right
        // button twice
        "Object 2 (circle) selected; 1 in the selection.",
        "Command: array p",
        "1 object selected.",
        "array - center point to go round: cen 125.125,64.125",
        "array - how many in all, counting the original: 6",
        "array - angle to fill, in degrees counterclockwise (negative for clockwise; Enter for 360):",
        "array - turn the copies as they go round? y or n (Enter for y):",
        "Arrayed 1 object round 125.125,64.125, 6 in all through a full turn counterclockwise, 60\u{b0} apart, each turned as it goes: the 5 copies are objects 4 to 8.",
        // Escape, a click on the key, array p, the centre again, 4, the right button, n, and a
        // click near the corner of the key
        "Selection cleared.",
        "Object 3 (polyline) selected; 1 in the selection.",
        "Command: array p",
        "1 object selected.",
        "array - center point to go round: cen 125.125,64.125",
        "array - how many in all, counting the original: 4",
        "array - angle to fill, in degrees counterclockwise (negative for clockwise; Enter for 360):",
        "array - turn the copies as they go round? y or n (Enter for y): n",
        "array - point of the objects that is carried round (Enter for the middle of them): end 140.125,61.125",
        "Arrayed 1 object round 125.125,64.125, 4 in all through a full turn counterclockwise, 90\u{b0} apart, not turned, carried by 140.125,61.125: the 3 copies are objects 9 to 11.",
        "Command: list last",
        "object 11 of 11: polyline, closed, 4 vertices",
        "  1  122.125,49.125   line to 2   length 8   angle 0\u{b0}",
        "  2  130.125,49.125   line to 3   length 6   angle 90\u{b0}",
        "  3  130.125,55.125   line to 4   length 8   angle 180\u{b0}",
        "  4  122.125,55.125   line to 1   length 6   angle 270\u{b0}",
        "  total length 28   area 48",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // With array asking for the point the key is carried by and the mouse on its corner, the
    // screen showed the three copies a click would make, dashed: 32 by 24 pixels each, their
    // lower left corners at pixels 512,196 and 440,244 and 488,316. Nothing else was dashed.
    let copies = dir.join("copies.png");
    let dashed = pixels_of(&copies, "1000x512+0+0", "#F2C14E");
    assert!((150..=220).contains(&dashed), "{dashed} dashed pixels");
    let each = ["36x28+511+170", "36x28+439+218", "36x28+487+290"].map(|part| pixels_of(&copies, part, "#F2C14E"));
    assert_eq!(each, [dashed / 3; 3], "{dashed} dashed pixels in all");
}
