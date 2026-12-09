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

/// How many pixels of a part of a picture are gray, yellow, red and
/// orange, in that order, by the proportions of their red, green and
/// blue: for lines on a slope, which are smoothed against the dark
/// background and have few pixels of exactly their colour. The grid and
/// the background are too dark to count as any.
fn tints(picture: &std::path::Path, part: &str) -> [u32; 4] {
    let pixels = Command::new("convert")
        .arg(picture)
        .args(["-crop", part, "+repage", "-depth", "8", "txt:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    let mut found = [0; 4];
    // one line for each pixel after a heading: `12,0: (255,80,80)  #FF5050  srgb(255,80,80)`
    for line in text(&pixels.stdout).lines().skip(1) {
        let Some(rgb) = line.split('(').nth(1).and_then(|rest| rest.split(')').next()) else { continue };
        let channel: Vec<f64> = rgb.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let [r, g, b] = channel[..] else { continue };
        if r < 90.0 {
            continue;
        }
        let which = if (r - g).abs() < 30.0 && b >= g - 10.0 {
            0
        } else if g > 0.78 * r {
            1
        } else if g < 0.5 * r {
            2
        } else {
            3
        };
        found[which] += 1;
    }
    found
}

/// How many pixels of a part of a picture are green, by the proportions of
/// their red, green and blue, for lines on a slope as `tints` is: the
/// colour the dimension scripts give the layer of their dimensions, and
/// the Y axis.
fn greens(picture: &std::path::Path, part: &str) -> u32 {
    let pixels = Command::new("convert")
        .arg(picture)
        .args(["-crop", part, "+repage", "-depth", "8", "txt:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    let mut found = 0;
    for line in text(&pixels.stdout).lines().skip(1) {
        let Some(rgb) = line.split('(').nth(1).and_then(|rest| rest.split(')').next()) else { continue };
        let channel: Vec<f64> = rgb.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let [r, g, b] = channel[..] else { continue };
        if g > 100.0 && g > 1.5 * r && g > 1.5 * b {
            found += 1;
        }
    }
    found
}

/// The lengths, in pixels, of the stretches of exactly `colour` along a
/// part of a picture one pixel high or wide, in order.
fn runs_of(picture: &std::path::Path, part: &str, colour: &str) -> Vec<u32> {
    let pixels = Command::new("convert")
        .arg(picture)
        .args(["-crop", part, "+repage", "txt:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    let mut runs = Vec::new();
    let mut run = 0;
    // one line for each pixel, in order, after a heading: `12,0: (255,80,80)  #FF5050  srgb(255,80,80)`
    for line in text(&pixels.stdout).lines().skip(1) {
        if line.contains(colour) {
            run += 1;
        } else if run > 0 {
            runs.push(std::mem::take(&mut run));
        }
    }
    if run > 0 {
        runs.push(run);
    }
    runs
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
            "examples/join-refused.cmd:118: Object 1 (line) is one piece already; explode takes polylines and inserted blocks apart. Nothing changed.",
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

#[test]
fn the_layers_script_draws_each_layer_in_its_colour_and_shows_the_panel() {
    let dir = out_dir("layers");
    let shot = dir.join("layers.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    // the six layers as they were made, and what each change at the end said
    let made: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("Layer ")).collect();
    assert_eq!(
        made,
        [
            "Layer CONSTR made: blue, 0.18 mm, continuous.",
            "Layer OUTLINE made: white, 0.50 mm, continuous.",
            "Layer CENTRE made: red, 0.25 mm, center.",
            "Layer HIDDEN made: yellow, 0.25 mm, hidden.",
            "Layer HATCH made: gray, 0.25 mm, continuous.",
            "Layer DIMS made: green, 0.18 mm, continuous.",
            "Layer OUTLINE is locked: its 6 objects can be seen and snapped to, but not selected or changed. \
             It is the current layer: new shapes still land on it, and are locked once drawn.",
            "Layer CONSTR is off: its 3 objects are hidden.",
            "Layer HATCH is frozen: its 6 objects are out of the drawing until it is thawed.",
        ]
    );
    // the window round the cross on a hole leaves the locked hole alone, and the copies are counted from the cross
    assert!(lines.contains(&"Window 9,9 to 31,31: 2 objects inside, 2 added; 2 in the selection. 1 object on locked layers is left alone."), "{history}");
    assert!(lines.contains(&"Arrayed 2 objects in 2 rows upwards, 80 apart, and 2 columns to the right, 160 apart: the 6 copies are objects 14 to 19."));
    // how the layers stand, as layer list printed it
    let at = lines.iter().position(|l| *l == "Command: layer list").expect("layer list");
    assert_eq!(
        lines[at + 1..at + 9],
        [
            "7 layers; new shapes land on DIMS.",
            "  0: white, 0.25 mm, continuous, on, 0 objects",
            "  CONSTR: blue, 0.18 mm, continuous, off, 3 objects",
            "  OUTLINE: white, 0.50 mm, continuous, on, locked, 6 objects",
            "  CENTRE: red, 0.25 mm, center, on, 10 objects",
            "  HIDDEN: yellow, 0.25 mm, hidden, on, 2 objects",
            "  HATCH: gray, 0.25 mm, continuous, on, frozen, 6 objects",
            "  DIMS: green, 0.18 mm, continuous, on, 10 objects, current",
        ]
    );

    // The picture. The drawing area is the left 931 by 612 pixels, at 3.554 pixels a unit; the
    // layer panel is the 349 to its right.
    assert_eq!(png_size(&shot), (1280, 800));
    let drawing = "931x612+0+0";
    // Level and upright lines are whole pixels of their colour; a circle or a slanted line one
    // pixel wide is smoothed and has next to none, one two pixels wide about one for each pixel
    // of its length.
    // Red centre lines: two long ones (782 and 498 pixels) and four crosses of 71 pixels a
    // stroke, 1848 pixels in all, of which long and short dashes in turn cover three quarters;
    // the pixel a dash ends in is fainter and is not counted.
    let red = pixels_of(&shot, drawing, "#FF5050");
    assert!((1385..=1420).contains(&red), "{red} red pixels");
    // The level one through the bore, 220 units in row 279: 9 rounds of a long dash, a gap, a
    // short dash and a gap, and a long dash to end with. Upright in column 438, 140 units, 5
    // rounds.
    let level = pixels_of(&shot, "931x1+0+279", "#FF5050");
    assert!((560..=590).contains(&level), "{level} red pixels in the row of the level centre line");
    let upright = pixels_of(&shot, "1x612+438+0", "#FF5050");
    assert!((360..=385).contains(&upright), "{upright} red pixels in the column of the upright centre line");
    // Yellow hidden edges: the two straight sides of the groove, 185 pixels each, of which
    // dashes cover two thirds. They are the two ends of one polyline whose dashes run on
    // round its end, so each has the same dashes as the other.
    let yellow = pixels_of(&shot, drawing, "#FFE04A");
    assert!((215..=245).contains(&yellow), "{yellow} yellow pixels");
    let sides = ["931x1+0+250", "931x1+0+307"].map(|row| pixels_of(&shot, row, "#FFE04A"));
    assert!(sides[0] == sides[1] && (105..=125).contains(&sides[0]), "{sides:?} yellow pixels along the groove");
    // six dashes of 5.9 units along each side, 20 pixels and the fainter one each ends in
    let side = runs_of(&shot, "931x1+0+250", "#FFE04A");
    assert!(side.len() == 6 && side.iter().all(|run| (19..=21).contains(run)), "{side:?}");
    // green dimensions: 711 and 426 pixels of dimension line and four extension lines of 71
    let green = pixels_of(&shot, drawing, "#4CD964");
    assert!((1400..=1440).contains(&green), "{green} green pixels");
    // the white outline, two pixels wide: 2274 pixels round the plate, 559 round the bore and
    // 536 round the four holes
    let white = pixels_of(&shot, drawing, "#F0F0F0");
    assert!((3200..=3450).contains(&white), "{white} white pixels");
    // nothing of the construction lines, which are off, nor of the hatching, which is frozen
    assert_eq!(pixels_of(&shot, drawing, "#5A8CFF"), 0, "blue in the drawing");
    assert_eq!(pixels_of(&shot, drawing, "#8C96A0"), 0, "gray in the drawing");
    // The panel: seven rows of 22 pixels from row 26. Six lamps lit and one out (CONSTR, row 2),
    // one snowflake lit (HATCH, row 6), one padlock shut (OUTLINE, row 3), and a sample line
    // of each layer's colour, 28 pixels long: long, short, long for CENTRE and two dashes for
    // HIDDEN, 22 pixels of each.
    let panel = "349x612+931+0";
    assert_eq!(pixels_of(&shot, panel, "#FFD84A"), 6 * 117);
    assert_eq!(pixels_of(&shot, "24x22+1202+48", "#FFD84A"), 0, "the lamp of CONSTR is out");
    let frozen = pixels_of(&shot, panel, "#7FD4FF");
    assert!(frozen > 30, "{frozen}");
    assert_eq!(pixels_of(&shot, "24x22+1226+136", "#7FD4FF"), frozen, "the snowflake of HATCH, and no other");
    let locked = pixels_of(&shot, panel, "#FFA040");
    assert!(locked > 100, "{locked}");
    assert_eq!(pixels_of(&shot, "24x22+1250+70", "#FFA040"), locked, "the padlock of OUTLINE, and no other");
    for (row, colour, lit) in [(1, "#5A8CFF", 28), (3, "#FF5050", 22), (4, "#FFE04A", 22), (5, "#8C96A0", 28), (6, "#4CD964", 28)] {
        let sample = format!("36x22+950+{}", 26 + 22 * row);
        assert_eq!(pixels_of(&shot, &sample, colour), lit, "the sample of row {row}");
    }
    assert_eq!(pixels_of(&shot, "36x22+950+70", "#F0F0F0"), 30, "OUTLINE, two wide: one full row, a pixel longer at each end");
    // the status bar names the current layer
    assert!(pixels_of(&shot, "1280x28+0+772", "#8E99A6") > 400);
}

#[test]
fn line_types_keep_their_dashes_at_any_zoom_and_grow_with_the_line_type_scale() {
    let dir = out_dir("layers-zoom");
    let shoot = |name: &str, scripts: &[&str]| {
        let shot = dir.join(format!("{name}.png"));
        let mut args = vec!["timeout", "60", MINICAD, "--script", "examples/layers.cmd"];
        for script in scripts {
            args.extend(["--script", script]);
        }
        args.extend(["--shot", shot.to_str().unwrap()]);
        let run = in_xvfb(&args);
        assert!(run.status.success(), "{}", text(&run.stdout));
        (shot, text(&run.stdout))
    };
    let (red, yellow) = ("#FF5050", "#FFE04A");
    // Whether the runs of one picture are those of another, `by` times as long; a pixel
    // and a half either way for the fainter pixels that dashes end in.
    let scaled = |runs: &[u32], from: &[u32], by: f64| {
        runs.len() == from.len() && runs.iter().zip(from).all(|(run, from)| (*run as f64 - *from as f64 * by).abs() <= 1.5)
    };

    // The whole plate, 3.554 pixels a unit. A side of the groove in row 250: six dashes of 20
    // pixels. The level centre line in row 279, to the right of the bore where nothing
    // crosses it: short, long, short, long, short, long, of 10 and 50 pixels.
    let (whole, _) = shoot("whole", &[]);
    let side = runs_of(&whole, "931x1+0+250", yellow);
    assert_eq!(side.len(), 6, "{side:?}");
    let level = runs_of(&whole, "931x1+0+279", red);
    let end = &level[level.len() - 6..];
    assert!(end.iter().step_by(2).all(|run| (9..=11).contains(run)) && end.iter().skip(1).step_by(2).all(|run| (49..=51).contains(run)), "{level:?}");

    // From far off, 1.066 pixels a unit, three tenths of that: the same dashes, three tenths
    // as long. The groove is in rows 289 and 306 and the centre line in row 298.
    let (far, _) = shoot("far", &["examples/layers-far.cmd"]);
    for row in ["931x1+0+289", "931x1+0+306"] {
        let far_side = runs_of(&far, row, yellow);
        assert!(scaled(&far_side, &side, 0.3), "{row}: {far_side:?} for {side:?}");
    }
    let far_level = runs_of(&far, "931x1+0+298", red);
    assert!(scaled(&far_level[far_level.len() - 6..], end, 0.3), "{far_level:?} for {level:?}");
    // the cross on the lower left hole, 21 pixels a stroke, has gaps of a pixel and a half
    // this far off, and is drawn unbroken
    for stroke in ["36x1+356+340", "1x36+372+322"] {
        assert_eq!(runs_of(&far, stroke, red), [21], "{stroke}");
    }

    // From close to, 19.12 pixels a unit: the same dashes larger, a long one of the centre
    // line 273 pixels and a short one 55, a dash of the groove 112. What is in the window of
    // the two sides of the groove, in rows 153 and 459, is the same.
    let (close, _) = shoot("close", &["examples/layers-close.cmd"]);
    let close_level = runs_of(&close, "931x1+0+306", red);
    assert!((271..=275).contains(&close_level[0]) && (53..=56).contains(&close_level[1]), "{close_level:?}");
    assert!((53..=56).contains(close_level.last().unwrap()), "{close_level:?}");
    let sides = ["931x1+0+153", "931x1+0+459"].map(|row| runs_of(&close, row, yellow));
    assert_eq!(sides[0], sides[1]);
    assert!(sides[0].len() == 2 && (110..=114).contains(&sides[0][1]), "{:?}", sides[0]);

    // The whole plate again with a line type scale of 2: dashes about twice as long and half
    // as many. Three dashes of 39 pixels and the beginning of a fourth along each side of
    // the groove; long dashes of 104 pixels and short ones of 20 on the centre line.
    let (twice, history) = shoot("twice", &["examples/ltscale.cmd"]);
    for row in ["931x1+0+250", "931x1+0+307"] {
        let side = runs_of(&twice, row, yellow);
        assert!(side.len() == 4 && side[..3].iter().all(|run| (38..=40).contains(run)), "{row}: {side:?}");
    }
    let level = runs_of(&twice, "931x1+0+279", red);
    assert!((103..=106).contains(&level[0]) && level[1] == 20 && (103..=106).contains(level.last().unwrap()), "{level:?}");
    // the status bar says so, in its dim text; the plate at 1 has no such word and fewer pixels of it
    let status = |shot: &std::path::Path| pixels_of(shot, "1280x28+0+772", "#8E99A6");
    assert!(status(&twice) > status(&whole) + 100, "{} and {}", status(&twice), status(&whole));
    // what list said of the two hidden edges before and after, and of two centre lines after
    let lines: Vec<&str> = history.lines().collect();
    let said = |line: &str| assert!(lines.contains(&line), "{line} is not in:\n{history}");
    said("Line type scale 1: the dashes of a hidden line are about 6 drawing units long and its gaps about 3.");
    said("Line type scale 2 (it was 1): the dashes of a hidden line are about 12 drawing units long and its gaps about 6.");
    said("  line type hidden at scale 1: 24 dashes of 6.11, gaps of 3.05; drawn unbroken when zoomed out below 0.655 px/unit");
    said("  line type hidden at scale 1: 15 dashes of 5.87, gaps of 2.93; drawn unbroken when zoomed out below 0.681 px/unit");
    said("  line type hidden at scale 2: 12 dashes of 12.2, gaps of 6.11; drawn unbroken when zoomed out below 0.327 px/unit");
    said("  line type hidden at scale 2: 8 dashes of 11.2, gaps of 5.61; drawn unbroken when zoomed out below 0.356 px/unit");
    said("  line type center at scale 2: 9 dashes, long 29.7 and short 5.95 in turn, gaps of 5.95; drawn unbroken when zoomed out below 0.336 px/unit");
    said("  line type center at scale 2: 3 dashes, long 7 and short 2 in turn, gaps of 2; drawn unbroken when zoomed out below 1 px/unit");

    // The groove with a scale of its own, a half, on top of the 2: its dashes are those it
    // had at 1, six of 20 pixels along each side, now in the colour of the selection, and
    // the properties panel shows the 0.5 in its brightest text.
    let (own, history) = shoot("own", &["examples/ltscale.cmd", "examples/ltscale-own.cmd"]);
    let own_side = runs_of(&own, "931x1+0+250", "#FF9838");
    assert!(scaled(&own_side, &side, 1.0), "{own_side:?} for {side:?}");
    let lines: Vec<&str> = history.lines().collect();
    let said = |line: &str| assert!(lines.contains(&line), "{line} is not in:\n{history}");
    said("1 object now has 0.5 as its own line type scale, on top of the drawing's 2.");
    said("object 21 of 37, on layer HIDDEN, with its own line type scale 0.5: polyline, open, 4 vertices");
    said("  line type hidden at scale 1: 15 dashes of 5.87, gaps of 2.93; drawn unbroken when zoomed out below 0.681 px/unit");
    said("  scale: 0.5 (times the drawing's 2: 1)");
    assert!(pixels_of(&own, "144x22+1034+588", "#FFFFFF") > 30, "the scale of the groove in the panel");
}

#[test]
fn a_line_type_scale_of_nothing_or_less_is_refused() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/ltscale-refused.cmd"]);
    let history = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{history}");
    let refused: Vec<&str> = history.lines().filter(|l| l.starts_with("examples/")).collect();
    assert_eq!(
        refused,
        [
            "examples/ltscale-refused.cmd:10: \"0\" cannot be the line type scale: it has to be more than 0. Type a number such as 0.5 or 2.",
            "examples/ltscale-refused.cmd:11: \"-2\" cannot be the line type scale: it has to be more than 0. Type a number such as 0.5 or 2.",
            "examples/ltscale-refused.cmd:12: \"double\" is not a line type scale. Type a number more than 0, such as 0.5 or 2.",
            "examples/ltscale-refused.cmd:13: \"1e9\" cannot be the line type scale: it has to be from 0.000001 to 1000000.",
            "examples/ltscale-refused.cmd:21: \"0\" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2.",
            "examples/ltscale-refused.cmd:22: \"-0.5\" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2.",
            "examples/ltscale-refused.cmd:23: \"half\" is not a line type scale. Type a number more than 0, such as 0.5 or 2; 1 is the drawing's scale as it is.",
            "examples/ltscale-refused.cmd:24: \"0.0000001\" cannot be the line type scale of an object: it has to be from 0.000001 to 1000000.",
            "examples/ltscale-refused.cmd:25: \"bylayer\" is not a line type scale. Type a number more than 0, such as 0.5 or 2; 1 is the drawing's scale as it is.",
        ]
    );
    // nothing was changed by what was refused, and what is allowed still is
    let lines: Vec<&str> = history.lines().collect();
    for line in [
        "1 object now has 0.5 as its own line type scale, on top of the drawing's 1.",
        "1 object now has no line type scale of its own: only the drawing's.",
        "Line type scale 1: the dashes of a hidden line are about 6 drawing units long and its gaps about 3.",
        "object 21 of 37, on layer HIDDEN: polyline, open, 4 vertices",
        "  line type hidden at scale 1: 15 dashes of 5.87, gaps of 2.93; drawn unbroken when zoomed out below 0.681 px/unit",
    ] {
        assert!(lines.contains(&line), "{line} is not in:\n{history}");
    }
}

#[test]
fn the_plate_is_drawn_at_its_lineweights_or_thin_and_keeps_them_either_way() {
    let dir = out_dir("lwdisplay");
    let shoot = |name: &str, scripts: &[&str]| {
        let shot = dir.join(format!("{name}.png"));
        let mut args = vec!["timeout", "60", MINICAD, "--script", "examples/layers.cmd"];
        for script in scripts {
            args.extend(["--script", script]);
        }
        args.extend(["--shot", shot.to_str().unwrap()]);
        let run = in_xvfb(&args);
        assert!(run.status.success(), "{}", text(&run.stdout));
        (shot, text(&run.stdout))
    };
    let drawing = "931x612+0+0";
    let (white, half, background) = ("#F0F0F0", "#828486", "#15181C");
    // Lineweights shown: the outline is 0.5 mm, two pixels. A level or upright line two
    // wide is one full row of its colour between two half covered ones. Across the top edge
    // of the plate in column 300 and across its left edge in row 300: background, half,
    // white, half, background.
    let (shown, history) = shoot("shown", &[]);
    for across in ["1x7+300+63", "7x1+80+300"] {
        assert_eq!(
            [pixels_of(&shown, across, background), pixels_of(&shown, across, half), pixels_of(&shown, across, white)],
            [4, 2, 1],
            "{across}"
        );
    }
    let heavy = pixels_of(&shown, drawing, white);
    assert!((3200..=3450).contains(&heavy), "{heavy} white pixels");
    assert!(pixels_of(&shown, drawing, half) > 4000);
    assert!(history.contains("  OUTLINE: white, 0.50 mm, continuous, on, locked, 6 objects"), "{history}");

    // Not shown: every line one pixel. The four sides of the plate are 2274 whole pixels of
    // white with nothing beside them; the bore and the holes are smoothed and have none.
    let (thin, history) = shoot("thin", &["examples/lwdisplay.cmd"]);
    for across in ["1x7+300+63", "7x1+80+300"] {
        assert_eq!(
            [pixels_of(&thin, across, background), pixels_of(&thin, across, half), pixels_of(&thin, across, white)],
            [6, 0, 1],
            "{across}"
        );
    }
    assert_eq!(pixels_of(&thin, drawing, white), 2274);
    assert!(pixels_of(&thin, drawing, half) < 50, "next to nothing is half covered");
    // the lines that were one pixel wide are as they were: the same red, yellow and green
    for colour in ["#FF5050", "#FFE04A", "#4CD964"] {
        assert_eq!(pixels_of(&thin, drawing, colour), pixels_of(&shown, drawing, colour), "{colour}");
    }
    // the sample of OUTLINE in the layer panel is still two wide, and the status bar says
    // that lineweights are not shown
    for shot in [&shown, &thin] {
        assert_eq!(pixels_of(shot, "36x22+950+70", white), 30);
    }
    let status = |shot: &std::path::Path| pixels_of(shot, "1280x28+0+772", "#8E99A6");
    assert!(status(&thin) > status(&shown) + 300, "{} and {}", status(&thin), status(&shown));
    let lines: Vec<&str> = history.lines().collect();
    for line in [
        "Lineweights shown: a line is drawn 4 pixels wide for each millimetre of its lineweight, and never under 1.",
        "Lineweights not shown: every line is drawn 1 pixel wide, whatever its lineweight is.",
        "  OUTLINE: white, 0.50 mm, continuous, on, locked, 6 objects",
        "  CENTRE: red, 0.25 mm, center, on, 10 objects",
        "  HIDDEN: yellow, 0.25 mm, hidden, on, 2 objects",
    ] {
        assert!(lines.contains(&line), "{line} is not in:\n{history}");
    }
}

#[test]
fn a_width_in_pixels_or_a_lineweight_off_the_list_is_refused() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/lineweight-refused.cmd"]);
    let history = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{history}");
    let list = "0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11";
    let pixels = |line: u32, word: &str, meant: &str| {
        format!(
            "examples/lineweight-refused.cmd:{line}: \"{word}\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: {list}.{meant}"
        )
    };
    let refused: Vec<&str> = history.lines().filter(|l| l.starts_with("examples/")).collect();
    assert_eq!(
        refused,
        [
            pixels(12, "2", " For 2 mm, type 2.00 or 2mm. The line is refused as a whole: no layer OLD was made."),
            pixels(16, "2", " For 2 mm, type 2.00 or 2mm."),
            pixels(17, "3", ""),
            format!("examples/lineweight-refused.cmd:18: \"0.45\" is not a lineweight. The lineweights are, in millimetres: {list}."),
            format!("examples/lineweight-refused.cmd:19: \"heavy\" is not a lineweight. The lineweights are, in millimetres: {list}."),
            pixels(22, "1", " For 1 mm, type 1.00 or 1mm."),
            pixels(29, "2", " For 2 mm, type 2.00 or 2mm."),
            format!("examples/lineweight-refused.cmd:30: \"0.3141\" is not a lineweight. The lineweights are, in millimetres: {list}."),
            pixels(31, "4", ""),
        ]
    );
    let lines: Vec<&str> = history.lines().collect();
    // the layer of the old script was not made: nowhere is it said to be
    assert!(!lines.iter().any(|line| line.contains("OLD made")), "{history}");
    // what is allowed, and the layers at the end as they were at the start
    for line in [
        "Layer DIMS: lineweight 2.00 mm (it was 0.18 mm).",
        "Layer DIMS is 2.00 mm already.",
        "Layer DIMS: lineweight 0.18 mm (it was 2.00 mm).",
        "1 object now has 0.50 mm as its own lineweight, whatever its layer has.",
        "1 object now takes its lineweight from its layer again.",
    ] {
        assert!(lines.contains(&line), "{line} is not in:\n{history}");
    }
    let at = lines.iter().rposition(|l| *l == "Command: layer list").expect("layer list");
    assert_eq!(
        lines[at + 1..],
        [
            "7 layers; new shapes land on DIMS.",
            "  0: white, 0.25 mm, continuous, on, 0 objects",
            "  CONSTR: blue, 0.18 mm, continuous, off, 3 objects",
            "  OUTLINE: white, 0.50 mm, continuous, on, locked, 6 objects",
            "  CENTRE: red, 0.25 mm, center, on, 10 objects",
            "  HIDDEN: yellow, 0.25 mm, hidden, on, 2 objects",
            "  HATCH: gray, 0.25 mm, continuous, on, frozen, 6 objects",
            "  DIMS: green, 0.18 mm, continuous, on, 10 objects, current",
        ]
    );
}

#[test]
fn the_properties_script_moves_hatching_onto_hidden_and_shows_the_mixed_selection() {
    let dir = out_dir("properties");
    let shot = dir.join("properties.png");
    let run =
        in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/properties.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    // the three lines as they were, what was done to them, and the six at the end
    let at = lines.iter().position(|l| *l == "Command: properties").expect("properties");
    assert_eq!(
        lines[at + 1..at + 7],
        [
            "Properties of the 3 objects selected:",
            "  layer: HATCH",
            "  color: bylayer (gray)",
            "  type: bylayer (continuous)",
            "  lineweight: bylayer (0.25 mm)",
            "  scale: 1",
        ]
    );
    assert_eq!(lines[at + 7], "properties - layer, color, type, lineweight or scale to change (Enter ends): layer HIDDEN");
    assert_eq!(lines[at + 8], "3 objects put on layer HIDDEN.");
    let at = lines.iter().position(|l| *l == "Command: properties color red").expect("color");
    assert_eq!(lines[at + 1], "1 object now has red as its own color, whatever its layer has.");
    assert!(lines.contains(
        &"object 23 of 37, on layer HIDDEN, with its own color red: line from 12,52 to 28,68   length 22.627416998   angle 45\u{b0}   delta 16,16"
    ));
    let at = lines.iter().rposition(|l| *l == "Command: properties").expect("properties, at the end");
    assert_eq!(
        lines[at + 1..at + 7],
        [
            "Properties of the 6 objects selected:",
            "  layer: varies (HIDDEN on 3, HATCH on 3)",
            "  color: varies (bylayer on 5, red on 1)",
            "  type: bylayer",
            "  lineweight: bylayer (0.25 mm)",
            "  scale: 1",
        ]
    );

    // The picture: the layer panel is the top 474 rows of the right-hand 349 columns and the
    // properties panel the 138 under it, with its five rows of 22 from row 500. In each row
    // the value is 144 pixels from column 1034, the sample 72 from column 1178, and there is
    // an arrowhead of 48 pixels either side of them.
    assert_eq!(png_size(&shot), (1280, 800));
    let panel = "349x138+931+474";
    assert_eq!(pixels_of(&shot, panel, "#D0D7DE"), 10 * 48, "an arrowhead before and after each of the five values");
    // layer and colour vary: the dimmest text, and no sample
    let varies = pixels_of(&shot, "216x22+1034+500", "#8E99A6");
    assert!(varies > 150, "{varies}");
    assert_eq!(pixels_of(&shot, "216x22+1034+522", "#8E99A6"), varies, "the same word in the row of the colour");
    // line type and lineweight are each object's layer's: brighter, and the same word in both rows
    let bylayer = pixels_of(&shot, "144x22+1034+544", "#C3CCD6");
    assert!(bylayer > 200, "{bylayer}");
    assert_eq!(pixels_of(&shot, "144x22+1034+566", "#C3CCD6"), bylayer);
    for row in [500, 522] {
        assert_eq!(pixels_of(&shot, &format!("216x22+1034+{row}"), "#C3CCD6") + pixels_of(&shot, &format!("216x22+1034+{row}"), "#FFFFFF"), 0);
    }
    // the line type scale of all six is 1: a figure as bright as bylayer
    let one = pixels_of(&shot, "144x22+1034+588", "#C3CCD6");
    assert!((20..bylayer).contains(&one), "{one}");
    // the two layers are both 0.25 mm, so the lineweight has a sample, in the colour of the text
    // since the colours differ; they are not of one line type, so that has none
    assert_eq!(pixels_of(&shot, "72x22+1178+566", "#C3CCD6"), 64);
    for row in [500, 522, 544, 588] {
        assert_eq!(pixels_of(&shot, &format!("72x22+1178+{row}"), "#15181C"), 0, "no sample in the row from {row}");
    }
    // nothing in the panel is the brightest text: no value here is an object's own for all six
    assert_eq!(pixels_of(&shot, panel, "#FFFFFF"), 0);
    // the layer panel above: seven lamps but CONSTR's lit, no snowflake now, OUTLINE's padlock
    assert_eq!(pixels_of(&shot, "349x474+931+0", "#FFD84A"), 6 * 117);
    assert_eq!(pixels_of(&shot, "349x474+931+0", "#7FD4FF"), 0);
    // the six lines of the hatching are selected: none of them in gray, yellow or red in the
    // rows between the groove's sides and the centre line
    // (the columns of the hatching short of the round end of the groove, which is yellow too)
    let bands = ["168x24+97+253", "168x24+97+282"];
    let hatching = |picture: &std::path::Path| -> [u32; 4] {
        let (upper, lower) = (tints(picture, bands[0]), tints(picture, bands[1]));
        [0, 1, 2, 3].map(|i| upper[i] + lower[i])
    };
    let [gray, yellow, red, orange] = hatching(&shot);
    assert!(orange > 250, "{orange} orange");
    // (where the edge of the orange is smoothed over a yellow dash underneath, the two mix)
    assert!((gray, red) == (0, 0) && yellow < orange / 3, "{gray} gray, {yellow} yellow, {red} red");

    // Let go of, they show as they now are: three gray and whole, two yellow and dashed,
    // one red and dashed.
    let more = dir.join("deselect.cmd");
    std::fs::write(&more, "select none\n!enter\n").unwrap();
    let plain = dir.join("plain.png");
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/properties.cmd", "--script",
        more.to_str().unwrap(), "--shot", plain.to_str().unwrap(),
    ]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    assert_eq!(pixels_of(&plain, panel, "#D0D7DE"), 0, "nothing selected: no arrowheads");
    let [gray, yellow, red, orange] = hatching(&plain);
    assert_eq!(orange, 0);
    // Each line crosses the 48 rows of the two bands at 45 degrees. A gray line, whole, has
    // a pixel bright enough to count in each row; the last of the three runs out of the
    // columns looked at. A dashed line has two thirds of its rows, and in yellow or red
    // both pixels of a row count: about 64 for the red one and twice that for the two yellow.
    assert!((100..=144).contains(&gray), "{gray} gray");
    assert!((50..=80).contains(&red), "{red} red");
    assert!((2 * red - 20..=2 * red + 20).contains(&yellow), "{yellow} yellow to {red} red");
}

#[test]
fn properties_refuses_a_locked_layer_and_values_that_are_none() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/properties-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/properties")).collect();
    assert_eq!(
        reported,
        [
            "examples/properties-refused.cmd:15: Layer OUTLINE is locked, so nothing can be put on it. Unlock it first: layer unlock OUTLINE.",
            "examples/properties-refused.cmd:17: \"SECTION\" is not the name of a layer. The layers are: 0, CONSTR, OUTLINE, CENTRE, HIDDEN, HATCH, DIMS.",
            "examples/properties-refused.cmd:21: \"puce\" is not a color. Type bylayer, one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000.",
            "examples/properties-refused.cmd:23: #101010 would not show against the dark background of the drawing: one of its red, green and blue has to be 55 or more.",
            "examples/properties-refused.cmd:26: \"dotted\" is not a line type. Type bylayer or one of continuous, hidden, center.",
            "examples/properties-refused.cmd:29: \"0.45\" is not a lineweight. The lineweights are, in millimetres: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.",
            "examples/properties-refused.cmd:30: \"3\" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.",
            "examples/properties-refused.cmd:31: \"wide\" is not a lineweight. Type bylayer or one of these, in millimetres: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.",
            "examples/properties-refused.cmd:34: \"length\" is not something properties changes. Type one of layer, color, type, lineweight, scale.",
            "examples/properties-refused.cmd:41: Object 5 (circle) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. \
             To change it, type layer unlock OUTLINE first.",
        ]
    );
    // the line it had selected, as list printed it before anything was asked and at the end
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ")).collect();
    assert_eq!(
        listed,
        ["object 25 of 37, on layer HATCH: line from 28,52 to 44,68   length 22.627416998   angle 45\u{b0}   delta 16,16"; 2]
    );
    // what is allowed in between is said
    let lines: Vec<&str> = output.lines().collect();
    assert!(lines.contains(&"1 object now has 0.70 mm as its own lineweight, whatever its layer has."));
    assert!(lines.contains(&"1 object now takes its lineweight from its layer again."));
}

#[test]
fn the_mouse_works_the_properties_panel_in_the_window() {
    let dir = out_dir("drive-props");
    let run = in_xvfb(&["sh", "tests/drive_props.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: layer new A red 0.5",
        "Layer A made: red, 0.50 mm, continuous.",
        "Command: layer new B green 0.25 hidden",
        "Layer B made: green, 0.25 mm, hidden.",
        "Command: zoom w 0,0 162.75,128",
        "Command: layer set A",
        "Current layer: A. New shapes land on it.",
        "Command: circle 50.125,77.875 10",
        "Command: line 100.125,27.875 140.125,27.875",
        "line - next point (or undo):",
        // a click on the line
        "Object 2 (line) selected; 1 in the selection.",
        // the arrowhead after its layer; after its colour, twice; before its lineweight
        "Command: properties layer B",
        "1 object put on layer B.",
        "Command: properties color white",
        "1 object now has white as its own color, whatever its layer has.",
        "Command: properties color red",
        "1 object now has red as its own color, whatever its layer has.",
        "Command: properties lineweight 2.11",
        "1 object now has 2.11 mm as its own lineweight, whatever its layer has.",
        // the arrowhead after its line type scale
        "Command: properties scale 2",
        "1 object now has 2 as its own line type scale, on top of the drawing's 1.",
        // a click on the value of its line type, and the answer typed
        "Command: properties type",
        "properties type - bylayer, continuous, hidden or center: continuous",
        "1 object now has continuous as its own line type, whatever its layer has.",
        "Command: select none",
        "Selection cleared.",
        "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends):",
        // a click on the line and one on the circle
        "Object 2 (line) selected; 1 in the selection.",
        "Object 1 (circle) selected; 2 in the selection.",
        // the arrowhead before the colour, which varies
        "Command: properties color gray",
        "2 objects now have gray as their own color, whatever their layers have.",
        "Command: properties list",
        "Properties of the 2 objects selected:",
        "  layer: varies (A on 1, B on 1)",
        "  color: gray",
        "  type: varies (bylayer on 1, continuous on 1)",
        "  lineweight: varies (bylayer on 1, 2.11 mm on 1)",
        "  scale: varies (1 on 1, 2 on 1)",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // What the screen showed. The drawing area is the left 651 by 512 pixels; the
    // properties panel is the 138 rows from row 374 of the 349 columns to its right.
    let drawing = "651x512+0+0";
    let panel = "349x138+651+374";
    let (values, samples) = ("144x110+754+400", "72x110+898+400");
    // The line selected: on A, and for the rest as A has it. The name of the layer is in
    // the brightest text and the word for the rest in the next brightest, as is the 1 of
    // its line type scale; the samples are a patch of A's red, a whole line and a line two
    // wide; ten arrowheads.
    let one = dir.join("one.png");
    assert_eq!(pixels_of(&one, panel, "#D0D7DE"), 10 * 48);
    assert!(pixels_of(&one, "144x22+754+400", "#FFFFFF") > 40);
    assert_eq!(pixels_of(&one, "144x88+754+422", "#FFFFFF"), 0);
    let bylayer = pixels_of(&one, "144x22+754+422", "#C3CCD6");
    assert!(bylayer > 200, "{bylayer}");
    let scale = pixels_of(&one, "144x22+754+488", "#C3CCD6");
    assert!((20..bylayer).contains(&scale), "{scale}");
    assert_eq!(pixels_of(&one, values, "#C3CCD6"), 3 * bylayer + scale);
    assert_eq!(pixels_of(&one, "72x22+898+422", "#FF5050"), 64 * 9);
    assert_eq!(pixels_of(&one, "72x22+898+444", "#FF5050"), 64);
    assert_eq!(pixels_of(&one, "72x22+898+466", "#FF5050"), 66, "two wide: one full row, a pixel longer at each end");
    // in the drawing it is in the colour of the selection, three wide
    assert!(pixels_of(&one, "200x9+380+396", "#FF9838") > 450);
    // Changed and let go of: red, though its layer B is green; 2.11 mm, a little over eight
    // pixels, though B is 0.25 mm and one (seven full rows of 161 and its round ends); whole,
    // though B is dashed. The
    // panel has nothing to show.
    let changed = dir.join("changed.png");
    let line = pixels_of(&changed, "200x14+380+393", "#FF5050");
    assert!((7 * 161..=7 * 161 + 60).contains(&line), "{line} red pixels in the line");
    assert_eq!(pixels_of(&changed, drawing, "#4CD964"), 0, "nothing is drawn in the green of B");
    assert_eq!(pixels_of(&changed, panel, "#D0D7DE") + pixels_of(&changed, panel, "#FF5050") + pixels_of(&changed, panel, "#FFFFFF"), 0);
    // The line and the circle together: every one of the five differs between them, in
    // the dimmest text. Both are drawn red and whole, so colour and line type have their
    // samples all the same; the lineweights differ, and that has none.
    let mixed = dir.join("mixed.png");
    assert_eq!(pixels_of(&mixed, panel, "#D0D7DE"), 10 * 48);
    let varies = pixels_of(&mixed, "144x22+754+400", "#8E99A6");
    assert!(varies > 150, "{varies}");
    assert_eq!(pixels_of(&mixed, values, "#8E99A6"), 5 * varies);
    assert_eq!(pixels_of(&mixed, values, "#FFFFFF") + pixels_of(&mixed, values, "#C3CCD6"), 0);
    assert_eq!(pixels_of(&mixed, "72x22+898+422", "#FF5050"), 64 * 9);
    assert_eq!(pixels_of(&mixed, "72x22+898+444", "#FF5050"), 64);
    assert_eq!(pixels_of(&mixed, samples, "#FF5050"), 64 * 9 + 64);
    assert!(pixels_of(&mixed, drawing, "#FF9838") > 1500);
}

#[test]
fn a_locked_layer_refuses_every_change_and_still_takes_snaps() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/layers-locked.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let locked = |number: usize, kind: &str| {
        format!(
            "Object {number} ({kind}) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. \
             To change it, type layer unlock OUTLINE first."
        )
    };
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/layers")).collect();
    assert_eq!(
        reported,
        [
            format!("examples/layers-locked.cmd:14: {}", locked(5, "circle")),
            format!("examples/layers-locked.cmd:26: {}", locked(4, "polyline")),
            format!("examples/layers-locked.cmd:33: {}", locked(5, "circle")),
            format!("examples/layers-locked.cmd:39: {}", locked(6, "circle")),
            format!("examples/layers-locked.cmd:41: {}", locked(4, "polyline")),
            format!("examples/layers-locked.cmd:43: {}", locked(8, "circle")),
        ]
    );
    let lines: Vec<&str> = output.lines().collect();
    // move, with nothing selected, was asking what to move, and goes on asking
    let at = lines.iter().position(|l| *l == "Command: move 117.5,77.5").expect("move");
    assert_eq!(lines[at + 1], locked(5, "circle"));
    assert_eq!(lines[at + 3], "*Cancel*");
    // the bore and a hole as list printed them before anything was asked, and again after
    let listed: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("object ")).collect();
    assert_eq!(listed.len(), 4, "{output}");
    assert_eq!(listed[..2], listed[2..]);
    assert_eq!(
        listed[0],
        "object 5 of 37, on layer OUTLINE, which is locked: circle   center 100,60   radius 25   diameter 50   circumference 157.079632679   area 1963.495408494"
    );
    // snaps onto the locked outline
    let at = lines.iter().position(|l| *l == "Command: line end 0,0 mid 90,0").expect("line");
    assert_eq!(lines[at + 1..at + 3], ["  end at 0,0", "  mid at 100,0"]);
    assert!(lines.contains(&"Deleted 1 object; 37 left."));
}

#[test]
fn a_layer_is_renamed_and_another_deleted_into_a_third_by_a_script() {
    let dir = out_dir("layers-housekeeping");
    let plain = dir.join("plain.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--shot", plain.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    let shot = dir.join("layers-housekeeping.png");
    let run = in_xvfb(&[
        "timeout", "60", MINICAD, "--script", "examples/layers.cmd", "--script", "examples/layers-housekeeping.cmd", "--shot",
        shot.to_str().unwrap(),
    ]);
    let history = text(&run.stdout);
    // the refusals are on purpose
    assert_eq!(run.status.code(), Some(1), "{history}");
    let refused: Vec<(u32, &str)> = history
        .lines()
        .filter_map(|l| l.strip_prefix("examples/layers-housekeeping.cmd:"))
        .filter_map(|l| l.split_once(": "))
        .map(|(number, what)| (number.parse().unwrap(), what))
        .collect();
    let starts = [
        (14, "Layer HATCH has 6 objects on it, and a layer is not deleted from under its objects. Say which layer they go on, as in layer delete HATCH 0, or delete them first."),
        (21, "Layer 0 is the one every drawing starts with, and cannot be deleted."),
        (22, "Layer 0 is the one every drawing starts with, and keeps its name."),
        (25, "DIMS is the current layer, the one new shapes land on, so it cannot be deleted."),
        (26, "DIMS is the current layer, the one new shapes land on, so it cannot be deleted."),
        (28, "\"HATCH\" is not the name of a layer. The layers are: 0, CONSTRUCTION, OUTLINE, CENTRE, HIDDEN, DIMS."),
        (30, "\"HATCH\" is not the name of a layer for the objects to go on. The layers are: 0, CONSTRUCTION, OUTLINE, CENTRE, HIDDEN, DIMS."),
        (33, "CENTRE is the layer being deleted, so its objects cannot stay on it. Name another layer."),
        (36, "Layer OUTLINE is locked, so nothing can be put on it. Unlock it first: layer unlock OUTLINE."),
        (38, "Layer OUTLINE is locked, so its 6 objects cannot be put on another layer, and it cannot be deleted while it has them. Unlock it first: layer unlock OUTLINE."),
        (40, "There is a layer HIDDEN already."),
        (42, "A layer name is made of letters, digits, - _ and . only; \"centre+axes\" has \"+\" in it."),
        (47, "\"2\" is a width in pixels, which lines no longer have."),
        (48, "\"now\" is one word too many: the command ends before it, and it is not the name of another. The line is refused as a whole: nothing was changed."),
    ];
    assert_eq!(refused.len(), starts.len(), "{history}");
    for ((number, what), (line, start)) in refused.iter().zip(starts) {
        assert_eq!(*number, line, "{what}");
        assert!(what.starts_with(start), "{what}");
    }
    assert!(refused[12].1.ends_with("The line is refused as a whole: no layer OLD was made."), "{}", refused[12].1);
    let lines: Vec<&str> = history.lines().collect();
    for line in [
        "Layer CONSTR is now called CONSTRUCTION; its 3 objects stay on it.",
        "Layer HATCH deleted: its 6 objects are on HIDDEN now, and drawn as HIDDEN is: yellow, 0.25 mm, hidden. HATCH was frozen, so they were not shown; now they are. 6 layers left.",
        "Object 10 (line) is on layer CENTRE.",
        "Current layer: CENTRE. New shapes land on it.",
        "Object 20 (circle) is on layer HIDDEN.",
        "Current layer: HIDDEN. New shapes land on it.",
    ] {
        assert!(lines.contains(&line), "{line} is not in:\n{history}");
    }
    let at = lines.iter().rposition(|l| *l == "Command: layer list").expect("layer list");
    assert_eq!(
        lines[at + 1..at + 8],
        [
            "6 layers; new shapes land on HIDDEN.",
            "  0: white, 0.25 mm, continuous, on, 0 objects",
            "  CONSTRUCTION: blue, 0.18 mm, continuous, off, 3 objects",
            "  OUTLINE: white, 0.50 mm, continuous, on, locked, 6 objects",
            "  CENTRE: red, 0.25 mm, center, on, 10 objects",
            "  HIDDEN: yellow, 0.25 mm, hidden, on, 8 objects, current",
            "  DIMS: green, 0.18 mm, continuous, on, 10 objects",
        ]
    );

    // The picture. Between the two sides of the groove, clear of its round end, there was
    // only the red centre line while the hatching was frozen; now its six lines are there
    // too, in the yellow of HIDDEN and none of them in the gray HATCH had.
    let inside = "170x46+90+257";
    let [gray, yellow, red, _] = tints(&plain, inside);
    assert!(gray + yellow == 0 && red > 100, "{gray} gray, {yellow} yellow, {red} red");
    let [gray, yellow, red, _] = tints(&shot, inside);
    assert!(gray == 0 && yellow > 250 && red > 100, "{gray} gray, {yellow} yellow, {red} red");
    // nothing else in the drawing moved: the outline and the dimensions are the same pixels
    for colour in ["#F0F0F0", "#4CD964"] {
        assert_eq!(pixels_of(&shot, "931x612+0+0", colour), pixels_of(&plain, "931x612+0+0", colour), "{colour}");
    }
    // The panel: six rows where there were seven, five lamps lit where there were six
    // (CONSTRUCTION is off, as CONSTR was), the padlock of OUTLINE and no snowflake lit,
    // and the row of HIDDEN, the fifth, marked as the current one where it was the seventh.
    let panel = "349x474+931+0";
    assert_eq!((pixels_of(&plain, panel, "#FFD84A"), pixels_of(&shot, panel, "#FFD84A")), (6 * 117, 5 * 117));
    assert!(pixels_of(&plain, panel, "#7FD4FF") > 30);
    assert_eq!(pixels_of(&shot, panel, "#7FD4FF"), 0);
    assert!(pixels_of(&shot, "24x22+1250+70", "#FFA040") > 100);
    let mark = |picture: &std::path::Path, row: u32| pixels_of(picture, &format!("12x22+938+{}", 26 + 22 * row), "#F2C14E");
    assert_eq!((mark(&plain, 6), mark(&plain, 4)), (48, 0));
    assert_eq!((mark(&shot, 4), mark(&shot, 5), mark(&shot, 6)), (48, 0, 0));
    // under the rows the three buttons, each in its box and none of them lit
    let buttons = "349x22+931+451";
    assert_eq!(pixels_of(&shot, buttons, "#39414A"), pixels_of(&plain, buttons, "#39414A"));
    assert!(pixels_of(&shot, buttons, "#C3CCD6") > 900, "the labels");
    assert_eq!(pixels_of(&shot, buttons, "#F2C14E") + pixels_of(&shot, buttons, "#FFFFFF"), 0);
}

#[test]
fn the_mouse_renames_and_deletes_layers_and_takes_the_current_one_from_an_object() {
    let dir = out_dir("drive-layer-buttons");
    let run = in_xvfb(&["sh", "tests/drive_layer_buttons.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: layer new A red 0.5",
        "Layer A made: red, 0.50 mm, continuous.",
        "Command: layer new B green 0.25",
        "Layer B made: green, 0.25 mm, continuous.",
        "Command: layer new C blue 0.25",
        "Layer C made: blue, 0.25 mm, continuous.",
        "Command: zoom w 0,0 162.75,128",
        "Command: layer set A",
        "Current layer: A. New shapes land on it.",
        "Command: circle 50.125,77.875 10",
        "Command: layer set B",
        "Current layer: B. New shapes land on it.",
        "Command: line 100.125,27.875 140.125,27.875",
        "line - next point (or undo):",
        "Command: layer set 0",
        "Current layer: 0. New shapes land on it.",
        // the Rename button, the lamp of A, and the name typed
        "Command: layer rename",
        "layer rename - name of the layer (or click it in the panel): A",
        "layer rename - its new name: AXES",
        "Layer A is now called AXES; its 1 object stays on it.",
        // the Delete button and the row of C
        "Command: layer delete",
        "layer delete - name of the layer (or click it in the panel): C",
        "Layer C deleted; 3 layers left.",
        // the Delete button, the row of B and the row of AXES
        "Command: layer delete",
        "layer delete - name of the layer (or click it in the panel): B",
        "Layer B has 1 object on it, and it has to go on another layer before it is deleted.",
        "layer delete - name of the layer its objects go on (or click it in the panel; Enter leaves the layer as it is): AXES",
        "Layer B deleted: its 1 object is on AXES now, and drawn as AXES is: red, 0.50 mm, continuous. 2 layers left.",
        // the Delete button and the row of layer 0
        "Command: layer delete",
        "layer delete - name of the layer (or click it in the panel): 0",
        "Layer 0 is the one every drawing starts with, and cannot be deleted.",
        // the Set by object button and a click on the line
        "Command: layer set",
        "layer set - name of the layer new shapes are to land on (or click it in the panel, or an object on it): 120.125,27.625",
        "Object 2 (line) is on layer AXES.",
        "Current layer: AXES. New shapes land on it.",
        "Command: layer list",
        "2 layers; new shapes land on AXES.",
        "  0: white, 0.25 mm, continuous, on, 0 objects",
        "  AXES: red, 0.50 mm, continuous, on, 2 objects, current",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // What the screen showed. The drawing area is the left 651 by 512 pixels, the layer
    // panel the top 374 rows to the right of it, and the three buttons are in its last 23.
    let (drawing, panel) = ("651x512+0+0", "349x374+651+0");
    let (rename, delete, by_object) = ("80x22+658+351", "80x22+742+351", "164x22+826+351");
    let line = "200x6+380+397";
    // Before: the line green, four lamps lit, each button in its box with a grey label.
    let before = dir.join("before.png");
    assert_eq!((pixels_of(&before, line, "#4CD964"), pixels_of(&before, line, "#FF5050")), (161, 0));
    assert_eq!(pixels_of(&before, panel, "#FFD84A"), 4 * 117);
    for button in [rename, delete, by_object] {
        assert!(pixels_of(&before, button, "#39414A") > 190 && pixels_of(&before, button, "#C3CCD6") > 300, "{button}");
        assert_eq!(pixels_of(&before, button, "#F2C14E") + pixels_of(&before, button, "#FFFFFF"), 0, "{button}");
    }
    // Asked where the line goes: C is gone, so three lamps; Delete is lit, its box in the
    // yellow of the prompt and its label white, and the other two are as they were; the
    // line has not moved yet.
    let asking = dir.join("asking.png");
    assert_eq!(pixels_of(&asking, panel, "#FFD84A"), 3 * 117);
    assert_eq!((pixels_of(&asking, delete, "#F2C14E"), pixels_of(&asking, delete, "#39414A")), (pixels_of(&before, delete, "#39414A"), 0));
    assert_eq!((pixels_of(&asking, delete, "#FFFFFF"), pixels_of(&asking, delete, "#C3CCD6")), (pixels_of(&before, delete, "#C3CCD6"), 0));
    for button in [rename, by_object] {
        assert_eq!(pixels_of(&asking, button, "#F2C14E") + pixels_of(&asking, button, "#FFFFFF"), 0, "{button}");
    }
    assert_eq!(pixels_of(&asking, line, "#4CD964"), 161);
    // After: two lamps, no button lit, nothing green, and the line red and two pixels
    // wide, one full row of it between two half covered ones.
    let after = dir.join("after.png");
    assert_eq!(pixels_of(&after, panel, "#FFD84A"), 2 * 117);
    for button in [rename, delete, by_object] {
        assert_eq!(pixels_of(&after, button, "#F2C14E") + pixels_of(&after, button, "#FFFFFF"), 0, "{button}");
    }
    assert_eq!(pixels_of(&after, drawing, "#4CD964"), 0);
    assert_eq!(pixels_of(&after, line, "#FF5050"), 161);
    assert!(pixels_of(&after, drawing, "#FF5050") > pixels_of(&before, drawing, "#FF5050") + 150);
    // the row of AXES, the second, is the current one
    assert_eq!(pixels_of(&after, "12x22+658+48", "#F2C14E"), 48);
}

#[test]
fn the_centre_lines_are_made_like_the_red_line_of_the_hatching_by_a_script() {
    let dir = out_dir("match");
    let before = dir.join("properties.png");
    // the plate as examples/properties.cmd leaves it, with nothing selected
    let nothing = dir.join("none.cmd");
    std::fs::write(&nothing, "select none\n!enter\n").unwrap();
    let plate = ["--script", "examples/layers.cmd", "--script", "examples/properties.cmd"];
    let mut args = vec!["timeout", "60", MINICAD];
    args.extend(plate);
    args.extend(["--script", nothing.to_str().unwrap(), "--shot", before.to_str().unwrap()]);
    let run = in_xvfb(&args);
    assert!(run.status.success(), "{}", text(&run.stdout));
    let shot = dir.join("match.png");
    let mut args = vec!["timeout", "60", MINICAD];
    args.extend(plate);
    args.extend(["--script", "examples/match.cmd", "--shot", shot.to_str().unwrap()]);
    let run = in_xvfb(&args);
    let history = text(&run.stdout);
    // the refusal is on purpose
    assert_eq!(run.status.code(), Some(1), "{history}");
    let refused: Vec<&str> = history.lines().filter(|l| l.starts_with("examples/")).collect();
    assert_eq!(
        refused,
        ["examples/match.cmd:28: Object 4 (polyline) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. \
          To change it, type layer unlock OUTLINE first."]
    );
    let lines: Vec<&str> = history.lines().collect();
    for line in [
        "Object 23 (line) is the one to copy from: layer HIDDEN, color red, line type bylayer (hidden), lineweight bylayer (0.25 mm), line type scale 1.",
        "Object 10 (line) is made like object 23: layer HIDDEN, color red, line type bylayer, lineweight bylayer, line type scale 1.",
        "Object 11 (line) is made like object 23: layer HIDDEN, color red, line type bylayer, lineweight bylayer, line type scale 1.",
        "Copying only: color, line type. The rest of each object stays as it is.",
        "Object 30 (line) is made like object 23: color red, line type bylayer (continuous on DIMS).",
        "Object 20 (circle) is made like object 5: layer OUTLINE, color bylayer, line type bylayer, lineweight bylayer, line type scale 1. It is on a locked layer now, and cannot be selected or changed until layer unlock OUTLINE.",
        "Object 20 (circle) is as it was.",
    ] {
        assert!(lines.contains(&line), "{line} is not in:\n{history}");
    }
    // what the two centre lines have, as properties says it, and the layers
    let at = lines.iter().rposition(|l| *l == "Command: properties").expect("properties");
    assert_eq!(
        lines[at + 1..at + 7],
        [
            "Properties of the 2 objects selected:",
            "  layer: HIDDEN",
            "  color: red",
            "  type: bylayer (hidden)",
            "  lineweight: bylayer (0.25 mm)",
            "  scale: 1",
        ]
    );
    let at = lines.iter().rposition(|l| *l == "Command: layer list").expect("layer list");
    assert_eq!(
        lines[at + 1..at + 9],
        [
            "7 layers; new shapes land on DIMS.",
            "  0: white, 0.25 mm, continuous, on, 0 objects",
            "  CONSTR: blue, 0.18 mm, continuous, off, 3 objects",
            "  OUTLINE: white, 0.50 mm, continuous, on, locked, 6 objects",
            "  CENTRE: red, 0.25 mm, center, on, 8 objects",
            "  HIDDEN: yellow, 0.25 mm, hidden, on, 7 objects",
            "  HATCH: gray, 0.25 mm, continuous, on, 3 objects",
            "  DIMS: green, 0.18 mm, continuous, on, 10 objects, current",
        ]
    );

    // The picture. The dimension line along the bottom, between its arrowheads, was green
    // and is red from end to end: one row of 600 pixels.
    let dimension = "600x5+140+561";
    assert_eq!((tints(&before, dimension)[2], pixels_of(&before, dimension, "#4CD964")), (0, 600));
    assert_eq!((tints(&shot, dimension)[2], pixels_of(&shot, dimension, "#4CD964")), (600, 0));
    // The two centre lines were red and are red, in other dashes: a long dash, a gap, a
    // short dash and a gap draw three quarters of a line, a dash and a gap two thirds.
    for (line, long) in [("9x498+434+31", 498.0), ("740x9+50+275", 740.0)] {
        let (was, is) = (tints(&before, line)[2] as f64, tints(&shot, line)[2] as f64);
        assert!(was > is + 30.0, "{line}: {was} red pixels before and {is} after");
        assert!((0.62..=0.72).contains(&(is / long)), "{line}: {is} of {long}");
    }
    // nothing white and nothing yellow moved: the outline and the counterbore are as they
    // were, but for the few pixels where a red dash now crosses them and a gap did before
    let drawing = "931x612+0+0";
    let near = |is: u32, was: u32| is.abs_diff(was) <= 20;
    assert!(near(pixels_of(&shot, drawing, "#F0F0F0"), pixels_of(&before, drawing, "#F0F0F0")));
    assert!(near(tints(&shot, drawing)[1], tints(&before, drawing)[1]));
    // the layer panel is the same to the pixel: no layer was made, renamed or switched
    for colour in ["#FFD84A", "#FFA040", "#F2C14E", "#C3CCD6", "#FFFFFF"] {
        assert_eq!(pixels_of(&shot, "349x474+931+0", colour), pixels_of(&before, "349x474+931+0", colour), "{colour}");
    }
}

#[test]
fn the_mouse_makes_objects_like_another_one_in_the_window() {
    let dir = out_dir("drive-match");
    let run = in_xvfb(&["sh", "tests/drive_match.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    let at = lines.iter().position(|l| *l == "Command: match").expect("match");
    let next = "match - click an object to make like it (or type a point on it; only and what to copy, all, undo; Enter ends):";
    assert_eq!(
        lines[at + 1..],
        [
            // a click near the circle
            "match - click the object to copy from (or type a point on it; only and what to copy): 60.875,77.375",
            "Object 1 (circle) is the one to copy from: layer A, color orange, line type bylayer (continuous), lineweight bylayer (0.50 mm), line type scale 1.",
            // a click on the green line
            "match - click an object to make like it (or type a point on it; only and what to copy, all; Enter ends): 120.125,27.625",
            "Object 2 (line) is made like object 1: layer A, color orange, line type bylayer, lineweight bylayer, line type scale 1.",
            // only color typed, and a click on the white line
            &format!("{next} only color"),
            "Copying only: color. The rest of each object stays as it is.",
            &format!("{next} 120.125,40.125"),
            "Object 4 (line) is made like object 1: color orange.",
            // a click on the blue line, which is locked, and the right button
            &format!("{next} 120.125,52.625"),
            "Object 3 (line) is on layer C, which is locked: it can be seen and snapped to, but not selected or changed. To change it, type layer unlock C first.",
            next,
            "Command: layer list",
            "4 layers; new shapes land on 0.",
            "  0: white, 0.25 mm, continuous, on, 1 object, current",
            "  A: red, 0.50 mm, continuous, on, 2 objects",
            "  B: green, 0.25 mm, continuous, on, 0 objects",
            "  C: blue, 0.25 mm, continuous, on, locked, 1 object",
            "Command: quit",
        ]
    );

    // What the screen showed, in the drawing area: the left 651 by 512 pixels. The three
    // lines are along rows 400, 350 and 300, from column 400 to 560.
    let drawing = "651x512+0+0";
    let (low, mid, high, circle) = ("200x6+380+397", "200x6+380+347", "200x6+380+297", "100x100+150+150");
    let (orange, green, white, blue, marked) = ("#F07820", "#4CD964", "#F0F0F0", "#5A8CFF", "#39D0FF");
    // Before: the circle orange, the lines green, white and blue, nothing marked.
    let before = dir.join("before.png");
    assert_eq!([pixels_of(&before, low, green), pixels_of(&before, mid, white), pixels_of(&before, high, blue)], [161; 3]);
    assert!(pixels_of(&before, circle, orange) > 200);
    assert_eq!(pixels_of(&before, drawing, marked), 0);
    // The circle is the one to copy from and the mouse is over the green line: both are
    // marked, and nothing else is.
    let hover = dir.join("hover.png");
    assert!(pixels_of(&hover, circle, marked) > 400, "the circle is marked");
    assert!(pixels_of(&hover, low, marked) >= 160, "the line under the mouse is marked");
    assert_eq!(pixels_of(&hover, drawing, marked), pixels_of(&hover, circle, marked) + pixels_of(&hover, low, marked));
    assert_eq!([pixels_of(&hover, mid, white), pixels_of(&hover, high, blue)], [161; 2]);
    // After: the green line is orange and two wide (one full row between two half covered
    // ones), the white line is orange and one wide, the blue line is blue, and no mark is left.
    let after = dir.join("after.png");
    assert_eq!([pixels_of(&after, low, orange), pixels_of(&after, mid, orange), pixels_of(&after, high, blue)], [161; 3]);
    assert_eq!(pixels_of(&after, drawing, green) + pixels_of(&after, drawing, white) + pixels_of(&after, drawing, marked), 0);
    let half = |part: &str| tints(&after, part)[3];
    assert!(half(low) > half(mid) + 300, "{} and {} orange pixels", half(low), half(mid));
    assert_eq!(pixels_of(&after, circle, orange), pixels_of(&before, circle, orange));
}

#[test]
fn the_mouse_works_the_layer_panel_in_the_window() {
    let dir = out_dir("drive-layers");
    let run = in_xvfb(&["sh", "tests/drive_layers.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: layer new A red 0.5",
        "Layer A made: red, 0.50 mm, continuous.",
        "Command: layer new B green 0.25",
        "Layer B made: green, 0.25 mm, continuous.",
        "Command: zoom w 0,0 162.75,128",
        // a click on the name of A in the panel, then a circle
        "Command: layer set A",
        "Current layer: A. New shapes land on it.",
        "Command: circle 50.125,77.875 10",
        // a click on the name of B, then a line
        "Command: layer set B",
        "Current layer: B. New shapes land on it.",
        "Command: line 100.125,27.875 140.125,27.875",
        "line - next point (or undo):",
        // the lamp of B, which is the current layer; the name of 0; the lamp of A
        "Command: layer off B",
        "B is the current layer, the one new shapes land on, so it cannot be turned off. Make another layer the current one first: layer set and its name.",
        "Command: layer set 0",
        "Current layer: 0. New shapes land on it.",
        "Command: layer off A",
        "Layer A is off: its 1 object is hidden.",
        // the lamp of A again, and its padlock
        "Command: layer on A",
        "Layer A is on: its 1 object is shown.",
        "Command: layer lock A",
        "Layer A is locked: its 1 object can be seen and snapped to, but not selected or changed.",
        // a click on the circle, a click on the line, the Delete key
        "Object 1 (circle) is on layer A, which is locked: it can be seen and snapped to, but not selected or changed. To change it, type layer unlock A first.",
        "Object 2 (line) selected; 1 in the selection.",
        "Deleted 1 object; 1 left.",
        // the snowflake of A
        "Command: layer freeze A",
        "Layer A is frozen: its 1 object is out of the drawing until it is thawed.",
        "Command: layer list",
        "3 layers; new shapes land on 0.",
        "  0: white, 0.25 mm, continuous, on, 0 objects, current",
        "  A: red, 0.50 mm, continuous, on, frozen, locked, 1 object",
        "  B: green, 0.25 mm, continuous, on, 0 objects",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // What the screen showed. The drawing area is the left 651 by 512 pixels.
    let drawing = "651x512+0+0";
    let panel = "349x512+651+0";
    // Both layers: the circle, 80 pixels across and two wide, in red, and the line, from column
    // 400 to column 560, in green; three lamps lit.
    let both = dir.join("both.png");
    let red = pixels_of(&both, drawing, "#FF5050");
    assert!((200..=520).contains(&red), "{red} red pixels on the screen");
    assert_eq!(pixels_of(&both, "200x5+380+398", "#4CD964"), 161);
    assert_eq!(pixels_of(&both, panel, "#FFD84A"), 3 * 117);
    // A turned off: no red in the drawing, the line still there, and the lamp of A out
    let off = dir.join("off.png");
    assert_eq!(pixels_of(&off, drawing, "#FF5050"), 0);
    assert_eq!(pixels_of(&off, "200x5+380+398", "#4CD964"), 161);
    assert_eq!(pixels_of(&off, panel, "#FFD84A"), 2 * 117);
    assert_eq!(pixels_of(&off, "24x22+922+48", "#FFD84A"), 0);
    // A locked and frozen, and the line deleted: nothing in the drawing, the padlock and the
    // snowflake of A lit
    let frozen = dir.join("frozen.png");
    assert_eq!(pixels_of(&frozen, drawing, "#FF5050") + pixels_of(&frozen, drawing, "#4CD964"), 0);
    assert!(pixels_of(&frozen, "24x22+946+48", "#7FD4FF") > 30);
    assert!(pixels_of(&frozen, "24x22+970+48", "#FFA040") > 100);
    assert_eq!(pixels_of(&frozen, panel, "#FFD84A"), 3 * 117, "the lamp of A is lit again");
}


/// What `examples/dims.cmd` says of its dimensions: the four it makes, then the width and the cut
/// corner of the copy that was moved and stretched, and the width of the original.
const DIMS_SAID: [&str; 7] = [
    "Dimension, level, reads 100: object 4.",
    "Dimension, upright, reads 60: object 5.",
    "Dimension, level, reads 60: object 6.",
    "Dimension, aligned, reads 25: object 7.",
    "object 11 of 14, on layer DIMS: dimension, level, reads 125   from 150,-110 to 275,-110   dimension line from 150,-122 to 275,-122",
    "object 14 of 14, on layer DIMS: dimension, aligned, reads 40   from 275,-74 to 243,-50   dimension line from 282.92,-63.44 to 250.92,-39.44",
    "object 4 of 14, on layer DIMS: dimension, level, reads 100   from 0,0 to 100,0   dimension line from 0,-12 to 100,-12",
];

#[test]
fn a_dimensioned_plate_is_moved_and_stretched_and_its_dimensions_follow_at_any_zoom() {
    let dir = out_dir("dims");
    let lines = printed_at_two_zooms(&dir, "examples/dims.cmd");
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("Dimension") || l.starts_with("object ")).collect();
    assert_eq!(said, DIMS_SAID);
    for line in [
        "  first point 0,60 is attached to vertex 5 of object 1 (polyline)",
        "  first point 20,30 is attached to the center of object 2 (circle)",
        "Copied 7 objects by 0,-110: the copies are objects 8 to 14.",
        "Moved 3 objects by 150,0.",
        "Box 245,-115 to 270,-70: 3 objects with an end, a corner or a center in it.",
        "Stretched 3 objects by 25,0.",
        // the dimensions of the copy are attached to the copy
        "  first point 150,-110 is attached to vertex 1 of object 8 (polyline)",
        "  second point 275,-110 is attached to vertex 2 of object 8 (polyline)",
        "  first point 275,-74 is attached to vertex 3 of object 8 (polyline)",
        "  second point 243,-50 is attached to vertex 4 of object 8 (polyline)",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line} is not in:\n{}", lines.join("\n"));
    }

    // The picture: the original at the upper left and the copy at the lower right, each with
    // its four dimensions in the green of their layer, and about as much green in each half.
    let shot = dir.join("dims.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dims.cmd", "--shot", shot.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    assert_eq!(png_size(&shot), (1280, 800));
    let upper_left = pixels_of(&shot, "465x306+0+0", "#4CD964");
    let lower_right = pixels_of(&shot, "465x306+465+306", "#4CD964");
    assert!((800..=1200).contains(&upper_left), "{upper_left} green pixels round the original");
    assert!((800..=1300).contains(&lower_right), "{lower_right} green pixels round the copy");
    assert_eq!(pixels_of(&shot, "930x612+0+0", "#4CD964"), upper_left + lower_right, "and none anywhere else");
}

#[test]
fn clicks_in_a_script_dimension_and_stretch_and_the_dimension_under_the_mouse_is_in_the_picture() {
    let dir = out_dir("dims-clicks");
    let shot = dir.join("dims-clicks.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dims-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history
        .lines()
        .filter(|l| ["Dimension", "object ", "Object ", "Box ", "Stretched"].iter().any(|start| l.starts_with(start)) || l.contains(": end ") || l.contains(": cen "))
        .collect();
    assert_eq!(
        said,
        [
            // a click near a corner is the corner
            "dim - first point (Enter to point at a line or a side instead; a for aligned): end -100,-40",
            "dim - second point: end 20,-40",
            "Dimension, level, reads 120: object 3.",
            // a click on the right-hand side
            "Object 1 (polyline): from 20,-40 to 20,20.",
            "Dimension, upright, reads 60: object 4.",
            "dim, aligned - first point (Enter to point at a line or a side instead): end 20,20",
            "dim - second point: cen 80,-10",
            "Dimension, aligned, reads 67.082039325: object 5.",
            "Box 15.125,-43.625 to 25.125,26.375: 4 objects with an end, a corner or a center in it.",
            "stretch - base point: end 20,-40",
            "Stretched 4 objects by 20,0.",
            // the plate is 20 wider and its corner 20 nearer the hole, and the third dimension
            // line is as far beside the two points as it was put, 16.938
            "object 3 of 5: dimension, level, reads 140   from -100,-40 to 40,-40   dimension line from -100,-53.625 to 40,-53.625",
            "object 4 of 5: dimension, upright, reads 60   from 40,-40 to 40,20   dimension line from 55.125,-40 to 55.125,20",
            "object 5 of 5: dimension, aligned, reads 50   from 40,20 to 80,-10   dimension line from 50.162928958,33.550571944 to 90.162928958,3.550571944",
            "dim - first point (Enter to point at a line or a side instead; a for aligned): end -100,20",
            "dim - second point: end 40,20",
        ]
    );
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306. The width is written on row
    // 520 from column 240 to column 800, and the height on column 860, which went 20 units to
    // the right with the side it measures, from row 226 to row 466.
    assert_eq!(png_size(&shot), (1280, 800));
    let width = pixels_of(&shot, "561x1+240+520", "#F0F0F0");
    assert!((550..=561).contains(&width), "{width} pixels of the width's dimension line");
    let height = pixels_of(&shot, "1x241+860+226", "#F0F0F0");
    assert!((230..=241).contains(&height), "{height} pixels of the height's dimension line");
    assert_eq!(pixels_of(&shot, "1x241+780+226", "#F0F0F0"), 2, "where the height was written its two extension lines cross, and no more");
    // The dimension a click would make along the top is dashed on row 170, where the mouse is,
    // with its number over it and an extension line up from each corner.
    let dashed = pixels_of(&shot, "561x1+240+170", "#F2C14E");
    assert!((280..=340).contains(&dashed), "{dashed} dashed pixels along the top");
    let all = pixels_of(&shot, "1280x612+0+0", "#F2C14E");
    assert!((400..=480).contains(&all), "{all} dashed pixels in all");
    assert_eq!(pixels_of(&shot, "1280x386+0+226", "#F2C14E"), 0, "and none below the top of the plate");
}

#[test]
fn the_mouse_dimensions_a_plate_and_the_dimensions_follow_it_in_the_window() {
    let dir = out_dir("drive-dims");
    let run = in_xvfb(&["sh", "tests/drive_dims.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: rectangle 25.125,27.875 @100,75",
        // two clicks near the lower corners, and one below the plate
        "Command: dim",
        "dim - first point (Enter to point at a line or a side instead; a for aligned): end 25.125,27.875",
        "dim - second point: end 125.125,27.875",
        "dim - where the dimension line goes: above or below for across, beside for up (or h, v, a): 75.125,15.375",
        "Dimension, level, reads 100: object 2.",
        "  first point 25.125,27.875 is attached to vertex 1 of object 1 (polyline)",
        "  second point 125.125,27.875 is attached to vertex 2 of object 1 (polyline)",
        // Enter, a click on the right-hand side, and one beside it
        "Command: dim",
        "dim - first point (Enter to point at a line or a side instead; a for aligned):",
        "dim - click the line, the arc or the side of a polyline to measure (or type a point on it): 125.125,65.375",
        "Object 1 (polyline): from 125.125,27.875 to 125.125,102.875.",
        "dim - where the dimension line goes: above or below for across, beside for up (or h, v, a): 140.125,65.375",
        "Dimension, upright, reads 75: object 3.",
        "  first point 125.125,27.875 is attached to vertex 2 of object 1 (polyline)",
        "  second point 125.125,102.875 is attached to vertex 3 of object 1 (polyline)",
        // a box round the right-hand side, the corner for a base point, 25 to the right
        "Command: stretch",
        "stretch - first corner of a box round the ends, corners and centers to move: 120.125,20.375",
        "stretch - other corner: 130.125,110.375",
        "Box 120.125,20.375 to 130.125,110.375: 3 objects with an end, a corner or a center in it.",
        "stretch - base point: end 125.125,27.875",
        "stretch - second point: @25,0",
        "Stretched 3 objects by 25,0.",
        // the plate alone, 5 up
        "Object 1 (polyline) selected; 1 in the selection.",
        "Command: move",
        "1 object selected.",
        "move - base point: 0,0",
        "move - second point: @0,5",
        "Moved 1 object by 0,5.",
        "Selection cleared.",
        // the width reads 125 on a line that went up with the plate, the height 75 on one
        // that went right with its side
        "Command: list",
        "list - click an object (or type last, or a point on one): 75.125,20.375",
        "object 2 of 3: dimension, level, reads 125   from 25.125,32.875 to 150.125,32.875   dimension line from 25.125,20.375 to 150.125,20.375",
        "  first point 25.125,32.875 is attached to vertex 1 of object 1 (polyline)",
        "  second point 150.125,32.875 is attached to vertex 2 of object 1 (polyline)",
        "list - click an object (or type last, or a point on one): 165.125,70.375",
        "object 3 of 3: dimension, upright, reads 75   from 150.125,32.875 to 150.125,107.875   dimension line from 165.125,32.875 to 165.125,107.875",
        "  first point 150.125,32.875 is attached to vertex 2 of object 1 (polyline)",
        "  second point 150.125,107.875 is attached to vertex 3 of object 1 (polyline)",
        "list - click an object (or type last, or a point on one):",
        // the plate deleted: both dimensions stay, attached to nothing
        "Object 1 (polyline) selected; 1 in the selection.",
        "Deleted 1 object; 2 left.",
        "Dimension 1 is no longer attached to anything: what its two points, 25.125,32.875 and 150.125,32.875, were on is gone. It stays where it is.",
        "Dimension 2 is no longer attached to anything: what its two points, 150.125,32.875 and 150.125,107.875, were on is gone. It stays where it is.",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // What the screen showed while the first dimension was being placed: the dimension a click
    // would make, dashed, on the row the mouse is on, 450, from column 100 to column 500.
    let placing = dir.join("placing.png");
    let dashed = pixels_of(&placing, "401x1+100+450", "#F2C14E");
    assert!((170..=240).contains(&dashed), "{dashed} dashed pixels below the plate");
    assert_eq!(pixels_of(&placing, "1000x380+0+0", "#F2C14E"), 0, "and none above its lower side");
    // And at the end: the width on row 430, 5 units higher than it was put, from column 100
    // to column 600; the height on column 660, 25 units to the right of where it was put.
    let followed = dir.join("followed.png");
    let width = pixels_of(&followed, "501x1+100+430", "#F0F0F0");
    assert!((490..=501).contains(&width), "{width} pixels of the width's dimension line");
    let height = pixels_of(&followed, "1x301+660+80", "#F0F0F0");
    assert!((290..=301).contains(&height), "{height} pixels of the height's dimension line");
    assert_eq!(pixels_of(&followed, "501x1+100+450", "#F0F0F0"), 0, "nothing is left on row 450");
    assert_eq!(pixels_of(&followed, "1x301+560+80", "#F0F0F0"), 2, "and on column 560 the two extension lines of the height, no more");
}

#[test]
fn a_dimension_or_a_stretch_that_cannot_be_made_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dims-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/dims-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/dims-refused.cmd:14: Those two points are straight above each other, so there is nothing to measure across. Type v for an upright dimension, or a for an aligned one.",
            "examples/dims-refused.cmd:19: Object 2 (circle) has no ends to measure between; dimradius (dra) and dimdiameter (ddi) measure a circle. Point at a line, an arc or a side of a polyline.",
            "examples/dims-refused.cmd:23: Object 4 (dimension) is not measured itself. Point at a line, an arc or a side of a polyline.",
            "examples/dims-refused.cmd:24: Object 4 is a dimension and cannot be offset: it measures other objects and follows them. Nothing changed.",
            "examples/dims-refused.cmd:25: Object 4 is a dimension and cannot be broken: it measures other objects and follows them. Nothing changed.",
            "examples/dims-refused.cmd:26: Object 4 is a dimension and cannot be filleted: it measures other objects and follows them. Nothing changed.",
            "examples/dims-refused.cmd:27: Object 4 is a dimension and cannot be chamfered: it measures other objects and follows them. Nothing changed.",
            "examples/dims-refused.cmd:29: Object 4 (dimension) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed.",
            "examples/dims-refused.cmd:32: Box 300,300 to 400,400: no end, corner or center of an object is in it, so there is nothing to stretch. Give the other corner again.",
            "examples/dims-refused.cmd:35: That would put the two ends of object 3 (line) on one point and leave it no length. Nothing changed; give a different second point.",
        ]
    );
    // the four objects at the end: what was drawn, and the one dimension, still on the plate
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ")).collect();
    assert_eq!(
        listed,
        [
            "object 1 of 4: polyline, closed, 4 vertices",
            "object 2 of 4: circle   center 150,30   radius 10   diameter 20   circumference 62.831853072   area 314.159265359",
            "object 3 of 4: line from 0,100 to 50,100   length 50   angle 0\u{b0}   delta 50,0",
            "object 4 of 4: dimension, level, reads 100   from 0,0 to 100,0   dimension line from 0,-12 to 100,-12",
        ]
    );
    let end: Vec<&str> = output.lines().rev().take(2).collect();
    assert_eq!(
        end,
        ["  second point 100,0 is attached to vertex 2 of object 1 (polyline)", "  first point 0,0 is attached to vertex 1 of object 1 (polyline)"]
    );
}

/// What `examples/dims-bracket.cmd` says of its dimensions: the three it makes, then those of
/// the copy whose hole was scaled and whose leg was rotated, and those of the original.
const BRACKET_SAID: [&str; 9] = [
    "Dimension, radius, reads R4: object 6.",
    "Dimension, diameter, reads \u{d8}5: object 7.",
    "Dimension, angle, reads 30\u{b0}: object 8.",
    "object 14 of 16, on layer DIMS: dimension, radius, reads R4   center 151,-2   text at 165,-14",
    "object 15 of 16, on layer DIMS: dimension, diameter, reads \u{d8}8   center 141,0   text at 132.329179607,-17.341640786",
    "object 16 of 16, on layer DIMS: dimension, angle, reads 45\u{b0}   between the lines 151,6 to 89,6 and 95,-8.48528137423857 to 145.91168824543144,42.42640687119285   corner 109.485281374,6   arc radius 30",
    "object 6 of 16, on layer DIMS: dimension, radius, reads R4   center 56,-2   text at 70,-14",
    "object 7 of 16, on layer DIMS: dimension, diameter, reads \u{d8}5   center 46,0   text at 38,-16",
    "object 8 of 16, on layer DIMS: dimension, angle, reads 30\u{b0}   between the lines 56,6 to -6,6 and -2.196152422706632,-8.196152422706632 to 60.15767664977295,27.803847577293368   corner 22.392304845,6   arc radius 30",
];

#[test]
fn a_bracket_has_its_hole_scaled_and_a_leg_rotated_and_its_dimensions_follow_at_any_zoom() {
    let dir = out_dir("dims-bracket");
    let lines = printed_at_two_zooms(&dir, "examples/dims-bracket.cmd");
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| l.starts_with("Dimension") || l.starts_with("object ")).collect();
    assert_eq!(said, BRACKET_SAID);
    for line in [
        "Rotated 2 objects by 30\u{b0} counterclockwise about 0,0.",
        "Object 1 (polyline): center 56,-2, radius 4.",
        "  attached to the arc from vertex 2 to vertex 3 of object 1 (polyline)",
        "  attached to object 2 (circle)",
        "  They meet at 22.392305,6.",
        "  first line, 56,6 to -6,6, is attached to vertices 5 and 6 of object 1 (polyline)",
        "Copied 8 objects by 95,0: the copies are objects 9 to 16.",
        "Scaled 1 object by 1.6 about 141,0.",
        "Rotated 2 objects by 15\u{b0} counterclockwise about 95,0.",
        // the dimensions of the copy are attached to the copy
        "  attached to the arc from vertex 2 to vertex 3 of object 9 (polyline)",
        "  attached to object 10 (circle)",
        "  first line, 151,6 to 89,6, is attached to vertices 5 and 6 of object 9 (polyline)",
        "  second line, 95,-8.48528137423857 to 145.91168824543144,42.42640687119285, is attached to vertices 1 and 2 of object 12 (polyline)",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line} is not in:\n{}", lines.join("\n"));
    }

    // The picture: the original on the left and the copy on the right, each with its three
    // dimensions in the green of their layer and about as much green in each. The Y axis,
    // which is green too, is on column 85, left of all of them.
    let shot = dir.join("dims-bracket.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dims-bracket.cmd", "--shot", shot.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    assert_eq!(png_size(&shot), (1280, 800));
    let original = greens(&shot, "365x612+100+0");
    let copy = greens(&shot, "465x612+465+0");
    assert!((800..=1050).contains(&original), "{original} green pixels round the original");
    assert!((800..=1050).contains(&copy), "{copy} green pixels round the copy");
    // The angle, its arc, its arrowheads and its number with the degree sign, between the
    // legs: more of it round the copy, where the arc is half as long again.
    let between = greens(&shot, "100x110+290+260");
    let wider = greens(&shot, "100x150+680+220");
    assert!((320..=420).contains(&between), "{between} green pixels between the legs of the original");
    assert!(wider > between && wider <= 470, "{wider} green pixels between the legs of the copy");
    // and nothing green above the brackets but the Y axis
    assert_eq!(greens(&shot, "830x130+100+0"), 0);
}

#[test]
fn clicks_in_a_script_write_a_radius_a_diameter_and_an_angle_and_the_angle_under_the_mouse_is_in_the_picture() {
    let dir = out_dir("dims-bracket-clicks");
    let shot = dir.join("dims-bracket-clicks.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dims-bracket-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let said: Vec<&str> = history
        .lines()
        .filter(|l| ["Dimension", "object ", "Object ", "Rotated", "Scaled", "  They", "  attached"].iter().any(|start| l.starts_with(start)) || l.contains(": end ") || l.contains(": cen "))
        .collect();
    assert_eq!(
        said,
        [
            "Object 1 (arc): center -100,20, radius 40.",
            "Dimension, radius, reads R40: object 5.",
            "  attached to object 1 (arc)",
            "Object 2 (circle): center 80,-10, radius 15.",
            "Dimension, diameter, reads \u{d8}30: object 6.",
            "  attached to object 2 (circle)",
            "Object 3 (line): from -100,-60 to 20,-60.",
            "Object 4 (line): from -100,-60 to -40,0.",
            "  They meet at -100,-60.",
            "Dimension, angle, reads 45\u{b0}: object 7.",
            // a click on the sloping line selects it, and a click near the corner is the corner
            "Object 4 (line) selected; 1 in the selection.",
            "rotate - base point: end -100,-60",
            "Rotated 1 object by 45\u{b0} counterclockwise about -100,-60.",
            // a click on the hole is its centre
            "Object 2 (circle) selected; 1 in the selection.",
            "scale - base point: cen 80,-10",
            "Scaled 1 object by 1.6 about 80,-10.",
            // the radius is what it was; the diameter is 1.6 times 30, with its text as far
            // outside the hole as it was put; the angle is 90 degrees, on an arc as far from
            // the corner as it was put
            "object 5 of 7: dimension, radius, reads R40   center -100,20   text at -39.875,64.875",
            "  attached to object 1 (arc)",
            "object 6 of 7: dimension, diameter, reads \u{d8}48   center 80,-10   text at 121.511648732,31.216192157",
            "  attached to object 2 (circle)",
            "object 7 of 7: dimension, angle, reads 90\u{b0}   from the corner -100,-60 to 20,-60 and to -100,24.852813742385703   arc radius 53.921528632",
            "Object 3 (line): from -100,-60 to 20,-60.",
            "Object 4 (line): from -100,-60 to -100,24.852813742385703.",
            "  They meet at -100,-60.",
        ]
    );
    // The picture, at 4 pixels a unit with 0,0 at pixel 640,306: the corner of the two lines
    // is at pixel 240,546. The three dimensions are drawn in the white of layer 0.
    assert_eq!(png_size(&shot), (1280, 800));
    let [radius, ..] = tints(&shot, "140x110+360+20");
    assert!((380..=470).contains(&radius), "{radius} pixels of the radius, its arrowhead and R40");
    let [angle, ..] = tints(&shot, "215x215+242+330");
    assert!((570..=700).contains(&angle), "{angle} pixels of the angle between the lines");
    // the sloping line is upright now, on column 240 up to row 207; the dashed arc of the
    // angle under the mouse ends on it and covers a pixel or two of it
    let upright = pixels_of(&shot, "1x339+240+207", "#F0F0F0");
    assert!((334..=339).contains(&upright), "{upright} pixels of the line that was turned");
    assert_eq!(tints(&shot, "30x30+445+311")[0], 0, "nothing is left where it sloped");
    // The angle a click would make, to the left of the upright line, is dashed: a quarter
    // circle about the corner through the mouse, its number, and an extension line to the left.
    let [_, dashed, ..] = tints(&shot, "241x612+0+0");
    assert!((440..=600).contains(&dashed), "{dashed} dashed pixels beside the upright line");
    assert_eq!(tints(&shot, "1039x612+241+0")[1], 0, "and none to the right of it");
    let level = pixels_of(&shot, "175x1+65+546", "#F2C14E");
    assert!((80..=120).contains(&level), "{level} dashed pixels of the extension line");
}

#[test]
fn the_mouse_writes_a_diameter_a_radius_and_an_angle_and_they_follow_in_the_window() {
    let dir = out_dir("drive-dim-angles");
    let run = in_xvfb(&["sh", "tests/drive_dim_angles.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: circle 50.125,77.875 15",
        "Command: line 125.125,27.875 @100,0",
        "line - next point (or undo):",
        "Command: line 125.125,27.875 @50,50",
        "line - next point (or undo):",
        // a click on the hole, and one beside it
        "Command: dimdiameter",
        "dimdiameter - click the circle or the arc to measure (or type a point on it): 65.125,77.875",
        "Object 1 (circle): center 50.125,77.875, radius 15.",
        "dimdiameter - where the text goes: 82.625,95.375",
        "Dimension, diameter, reads \u{d8}30: object 4.",
        "  attached to object 1 (circle)",
        "Command: dimradius",
        "dimradius - click the arc or the circle to measure (or type a point on it): 50.125,62.875",
        "Object 1 (circle): center 50.125,77.875, radius 15.",
        "dimradius - where the text goes: 27.625,45.375",
        "Dimension, radius, reads R15: object 5.",
        "  attached to object 1 (circle)",
        // a click on each line, and one between them
        "Command: dimangular",
        "dimangular - click the first line (or type a point on it; Enter for a corner and two points): 175.125,27.875",
        "Object 2 (line): from 125.125,27.875 to 225.125,27.875.",
        "dimangular - click the second line (or type a point on it): 150.125,52.875",
        "Object 3 (line): from 125.125,27.875 to 175.125,77.875.",
        "  They meet at 125.125,27.875.",
        "dimangular - where the arc goes: a point inside the one of the four angles to measure: 160.125,37.875",
        "Dimension, angle, reads 45\u{b0}: object 6.",
        "  first line, 125.125,27.875 to 225.125,27.875, is attached to object 2 (line)",
        "  second line, 125.125,27.875 to 175.125,77.875, is attached to object 3 (line)",
        // the sloping line alone, 45 degrees further about the corner
        "Object 3 (line) selected; 1 in the selection.",
        "Command: rotate",
        "1 object selected.",
        "rotate - base point: end 125.125,27.875",
        "rotate - angle in degrees, counterclockwise (or a point that way from the base point): 45",
        "Rotated 1 object by 45\u{b0} counterclockwise about 125.125,27.875.",
        "Selection cleared.",
        // the hole alone, 1.6 times the size about its centre
        "Object 1 (circle) selected; 1 in the selection.",
        "Command: scale",
        "1 object selected.",
        "scale - base point: cen 50.125,77.875",
        "scale - factor, a number more than 0 such as 2 or 0.5: 1.6",
        "Scaled 1 object by 1.6 about 50.125,77.875.",
        "Selection cleared.",
        // the diameter and the radius read the hole as it now is, each with its text as far
        // outside it as it was put; the angle reads 90 degrees on an arc as far from the
        // corner as it was put
        "Command: list",
        "list - click an object (or type last, or a point on one): 90.625,99.625",
        "object 4 of 6: dimension, diameter, reads \u{d8}48   center 50.125,77.875   text at 90.549239899,99.641898407",
        "  attached to object 1 (circle)",
        "list - click an object (or type last, or a point on one): 22.625,37.875",
        "object 5 of 6: dimension, radius, reads R24   center 50.125,77.875   text at 22.502110191,37.975270275",
        "  attached to object 1 (circle)",
        "list - click an object (or type last, or a point on one): 156.125,47.125",
        "object 6 of 6: dimension, angle, reads 90\u{b0}   from the corner 125.125,27.875 to 225.125,27.875 and to 125.125,98.58567811865476   arc radius 36.400549446",
        "  first line, 125.125,27.875 to 225.125,27.875, is attached to object 2 (line)",
        "  second line, 125.125,27.875 to 125.125,98.58567811865476, is attached to object 3 (line)",
        "list - click an object (or type last, or a point on one):",
        // the hole deleted: both its dimensions stay, attached to nothing
        "Object 1 (circle) selected; 1 in the selection.",
        "Deleted 1 object; 5 left.",
        "Dimension 3 is no longer attached to anything: the circle or arc it measured is gone. It stays where it is and reads \u{d8}48 still.",
        "Dimension 4 is no longer attached to anything: the circle or arc it measured is gone. It stays where it is and reads R24 still.",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // What the screen showed while the diameter was being placed: the dimension a click would
    // make, dashed, across the hole and out to the mouse at pixel 330,130, and nowhere else.
    let placing = dir.join("placing.png");
    let [_, dashed, ..] = tints(&placing, "230x140+130+100");
    assert!((340..=460).contains(&dashed), "{dashed} dashed pixels across the hole");
    assert_eq!(tints(&placing, "1000x512+0+0")[1], dashed, "and none anywhere else");
    // And at the end, with the corner of the two lines at pixel 500,400: the line that sloped
    // is upright on column 500, and the angle is a quarter circle from the one to the other
    // with 90 and a degree sign outside it.
    let followed = dir.join("followed.png");
    let upright = pixels_of(&followed, "1x282+500+118", "#F0F0F0");
    assert!((278..=282).contains(&upright), "{upright} pixels of the line that was turned");
    assert_eq!(tints(&followed, "40x40+630+230")[0], 0, "nothing is left where it sloped");
    let [angle, ..] = tints(&followed, "150x150+501+249");
    assert!((450..=560).contains(&angle), "{angle} pixels of the angle");
    // the hole is 192 pixels across now, and the line of its diameter goes right across it
    let [across, ..] = tints(&followed, "300x180+100+80");
    assert!((1100..=1400).contains(&across), "{across} pixels of the hole and its diameter");
    let [radius, ..] = tints(&followed, "90x100+60+280");
    assert!((300..=400).contains(&radius), "{radius} pixels of the radius and R24");
}

#[test]
fn a_radius_an_angle_a_turn_or_a_scaling_that_cannot_be_made_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dims-bracket-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/dims-bracket-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/dims-bracket-refused.cmd:17: Objects 1 (line) and 2 (line) are parallel: carried on they never meet, so there is no angle between them to measure. Point at another second line.",
            "examples/dims-bracket-refused.cmd:20: Those two sides of object 5 (polyline) are parallel: carried on they never meet, so there is no angle between them to measure. Point at another second line.",
            "examples/dims-bracket-refused.cmd:23: Object 4 (circle) is not straight, and an angle is measured between two lines. Point at a line or a straight side of a polyline.",
            "examples/dims-bracket-refused.cmd:27: That point is on one of the two lines, or on one of them carried on, where two of the four angles meet, so it does not say which to measure. Give a point between the lines.",
            "examples/dims-bracket-refused.cmd:32: The corner and those two points are in one straight line, so the two sides make no angle to measure. Give another point.",
            "examples/dims-bracket-refused.cmd:36: Object 1 (line) is straight, so it has no radius. Point at a circle, an arc or an arc side of a polyline.",
            "examples/dims-bracket-refused.cmd:37: The side of object 5 (polyline) nearest that point, from vertex 1 to vertex 2, is straight, so it has no radius. Point at a circle, an arc or an arc side of a polyline.",
            "examples/dims-bracket-refused.cmd:40: That is the center itself, which gives the text no side of the circle to be on. Give any other point.",
            "examples/dims-bracket-refused.cmd:46: A turn of 360\u{b0} leaves everything where it is. Give another angle.",
            "examples/dims-bracket-refused.cmd:48: 0 cannot be the scale factor: it has to be more than 0. Type a number such as 2 or 0.5.",
            "examples/dims-bracket-refused.cmd:49: -1 cannot be the scale factor: it has to be more than 0. Type a number such as 2 or 0.5.",
            "examples/dims-bracket-refused.cmd:50: A factor of 1 leaves everything the size it is. Give another factor.",
        ]
    );
    // the five objects at the end: what was drawn, and no dimension
    let listed: Vec<&str> = output.lines().filter(|l| l.starts_with("object ")).collect();
    assert_eq!(
        listed,
        [
            "object 1 of 5: line from 0,0 to 100,0   length 100   angle 0\u{b0}   delta 100,0",
            "object 2 of 5: line from 0,40 to 100,40   length 100   angle 0\u{b0}   delta 100,0",
            "object 3 of 5: line from 20,-20 to 60,60   length 89.4427191   angle 63.434948823\u{b0}   delta 40,80",
            "object 4 of 5: circle   center 150,20   radius 10   diameter 20   circumference 62.831853072   area 314.159265359",
            "object 5 of 5: polyline, closed, 4 vertices",
        ]
    );
}

/// What `examples/dimstyle.cmd` says of its styles, of the two edits and of its dimensions.
const STYLES_SAID: [&str; 42] = [
    // the slotted leg as it is first drawn, 30 degrees up
    "Rotated 2 objects by 30\u{b0} counterclockwise about 0,0.",
    "Style MM made, a copy of Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. New dimensions are still drawn in Standard; dimstyle set MM changes that.",
    "Style MM: arrow 2.5 (it was 3); no dimension is drawn in it yet.",
    "Style MM: text 2.5 (it was 3.5); no dimension is drawn in it yet.",
    "Style MM: gap 0.6 (it was 1); no dimension is drawn in it yet.",
    "Style MM: decimals 1 (it was 9); no dimension is drawn in it yet.",
    "Current dimension style: MM. New dimensions are drawn in it: arrow 2.5, text 2.5, gap 0.6, 1 decimal, mm decimal.",
    // the five dimensions, as MM writes them: the height of the tip to one decimal
    "Dimension, radius, reads R4: object 6.",
    "Dimension, diameter, reads \u{d8}5: object 7.",
    "Dimension, angle, reads 30\u{b0}: object 8.",
    "Dimension, level, reads 66: object 9.",
    "Dimension, upright, reads 44.2: object 10.",
    // the second style, a copy of the first, in inches as fractions
    "Style INCH made, a copy of MM: arrow 2.5, text 2.5, gap 0.6, 1 decimal, mm decimal. New dimensions are still drawn in MM; dimstyle set INCH changes that.",
    "Style INCH: units inch fractional (it was mm decimal); no dimension is drawn in it yet. Lengths are written to the nearest 1/2. The drawing is in millimetres: a length is divided by 25.4 to be written.",
    "Style INCH: decimals 4 (it was 1); no dimension is drawn in it yet. Lengths are written to the nearest 1/16.",
    "5 dimensions put in style INCH: arrow 2.5, text 2.5, gap 0.6, to 1/16, inch fractional. The 5 other objects selected are not dimensions and are as they were.",
    // a setting changed is given to all five at once
    "Style INCH: text 4 (it was 2.5); its 5 dimensions are redrawn.",
    "Style INCH: arrow 3.5 (it was 2.5); its 5 dimensions are redrawn.",
    "Style INCH: gap 1 (it was 0.6); its 5 dimensions are redrawn.",
    // before the edits: the hole of 5 and the legs 30 degrees apart, as INCH writes them
    "object 17 of 20, on layer DIMS, in style INCH: dimension, diameter, reads \u{d8}3/16\" (measures 5)   center 156,0   text at 146,-20",
    "object 18 of 20, on layer DIMS, in style INCH: dimension, angle, reads 30\u{b0}   between the lines 166,6 to 104,6 and 107.80384757729337,-8.196152422706632 to 170.15767664977295,27.803847577293368   corner 132.392304845,6   arc radius 30",
    // the hole of each bracket scaled and the slotted leg of each turned
    "Scaled 1 object by 1.6 about 46,0.",
    "Scaled 1 object by 1.6 about 156,0.",
    "Rotated 2 objects by 15\u{b0} counterclockwise about 0,0.",
    "Rotated 2 objects by 15\u{b0} counterclockwise about 110,0.",
    // and the dimensions follow in both styles: the hole is 8 and the angle 45 degrees
    "object 6 of 20, on layer DIMS, in style MM: dimension, radius, reads R4   center 56,-2   text at 72,-16",
    "object 7 of 20, on layer DIMS, in style MM: dimension, diameter, reads \u{d8}8   center 46,0   text at 35.329179607,-21.341640786",
    "object 8 of 20, on layer DIMS, in style MM: dimension, angle, reads 45\u{b0}   between the lines 56,6 to -6,6 and 0,-8.485281374238571 to 50.91168824543142,42.42640687119285   corner 14.485281374,6   arc radius 30",
    "object 9 of 20, on layer DIMS, in style MM: dimension, level, reads 66   from -6,-6 to 60,-2   dimension line from -6,-44 to 60,-44",
    "object 10 of 20, on layer DIMS, in style MM: dimension, upright, reads 56.9 (measures 56.911688245)   from -6,-6 to 42.42640687119285,50.91168824543142   dimension line from -16,-6 to -16,50.911688245",
    "object 16 of 20, on layer DIMS, in style INCH: dimension, radius, reads R3/16\" (measures 4)   center 166,-2   text at 182,-16",
    "object 17 of 20, on layer DIMS, in style INCH: dimension, diameter, reads \u{d8}5/16\" (measures 8)   center 156,0   text at 145.329179607,-21.341640786",
    "object 18 of 20, on layer DIMS, in style INCH: dimension, angle, reads 45\u{b0}   between the lines 166,6 to 104,6 and 110,-8.48528137423857 to 160.91168824543144,42.42640687119285   corner 124.485281374,6   arc radius 30",
    "object 19 of 20, on layer DIMS, in style INCH: dimension, level, reads 2 5/8\" (measures 66)   from 104,-6 to 170,-2   dimension line from 104,-44 to 170,-44",
    "object 20 of 20, on layer DIMS, in style INCH: dimension, upright, reads 2 1/4\" (measures 56.911688245)   from 104,-6 to 152.42640687119285,50.91168824543142   dimension line from 94,-6 to 94,50.911688245",
    // rounded to no decimals and to one again: what is measured is the same each time
    "Style MM: decimals 0 (it was 1); its 5 dimensions are redrawn. Only what is written changes: what they measure is as it was.",
    "object 10 of 20, on layer DIMS, in style MM: dimension, upright, reads 57 (measures 56.911688245)   from -6,-6 to 42.42640687119285,50.91168824543142   dimension line from -16,-6 to -16,50.911688245",
    "Style MM: decimals 1 (it was 0); its 5 dimensions are redrawn. Only what is written changes: what they measure is as it was.",
    "3 dimension styles; new dimensions are drawn in MM.",
    "  Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal, no dimensions",
    "  MM: arrow 2.5, text 2.5, gap 0.6, 1 decimal, mm decimal, 5 dimensions, current",
    "  INCH: arrow 3.5, text 4, gap 1, to 1/16, inch fractional, 5 dimensions",
];

#[test]
fn a_bracket_is_dimensioned_side_by_side_in_two_styles_at_any_zoom() {
    let dir = out_dir("dimstyle");
    let lines = printed_at_two_zooms(&dir, "examples/dimstyle.cmd");
    let said: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|l| {
            ["Dimension", "Style ", "object ", "Current dimension", "3 dimension", "  Standard:", "  MM:", "  INCH:", "5 dimensions", "Scaled ", "Rotated "]
                .iter()
                .any(|start| l.starts_with(start))
        })
        .collect();
    assert_eq!(said, STYLES_SAID);

    // The picture: the bracket in MM on the left and in INCH on the right, the dimensions of
    // both in the green of their layer. Those on the right have text 4 high and arrowheads
    // 3.5 long where those on the left have 2.5 and 2.5, and write fractions: about twice
    // as much green. The Y axis, green too, is on column 122, left of both parts counted.
    let shot = dir.join("dimstyle.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dimstyle.cmd", "--shot", shot.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    assert_eq!(png_size(&shot), (1280, 800));
    let mm = greens(&shot, "340x612+130+0");
    let inch = greens(&shot, "450x612+480+0");
    assert!((1150..=1450).contains(&mm), "{mm} green pixels round the bracket in MM");
    assert!((2350..=2900).contains(&inch), "{inch} green pixels round the bracket in INCH");
    // The panel under the layer panel: three styles, the mark of the current one against
    // MM, the second, and against no other.
    let marks = [252, 274, 296].map(|y| pixels_of(&shot, &format!("12x22+938+{y}"), "#F2C14E"));
    assert_eq!(marks, [0, 48, 0]);
    // its ground is the panel's, from the foot of the layer panel to the properties panel
    let ground = pixels_of(&shot, "349x248+931+226", "#0E1013");
    assert!(ground > 349 * 248 * 3 / 4, "{ground} pixels of the panel's ground");
}

#[test]
fn clicks_in_a_script_work_the_dimension_style_panel_and_the_setting_asked_for_is_lit() {
    let dir = out_dir("dimstyle-clicks");
    let shot = dir.join("dimstyle-clicks.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dimstyle-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let from = history.lines().position(|l| l == "Command: zoom extents").expect("the script zooms before it clicks");
    let said: Vec<&str> = history.lines().skip(from + 1).filter(|l| !l.starts_with("Saved ")).collect();
    assert_eq!(
        said,
        [
            // a click on the row of SHOP
            "Command: dimstyle set SHOP",
            "Current dimension style: SHOP. New dimensions are drawn in it: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal.",
            "Command: select all",
            "All 5 objects: 5 added; 5 in the selection.",
            // the row again, where put asks for a name
            "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends): dimstyle put",
            "dimstyle put - name of the style the selected dimensions are to be drawn in (or click it in the panel): SHOP",
            "3 dimensions put in style SHOP: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. The 2 other objects selected are not dimensions and are as they were.",
            "Command: select none",
            "Selection cleared.",
            "*Cancel*",
            // the arrowheads
            "Command: dimstyle text SHOP 4",
            "Style SHOP: text 4 (it was 3.5); its 3 dimensions are redrawn.",
            "Command: dimstyle text SHOP 4.5",
            "Style SHOP: text 4.5 (it was 4); its 3 dimensions are redrawn.",
            "Command: dimstyle arrow SHOP 2.5",
            "Style SHOP: arrow 2.5 (it was 3); its 3 dimensions are redrawn.",
            "Command: dimstyle units SHOP mm fractional",
            "Style SHOP: units mm fractional (it was mm decimal); its 3 dimensions are redrawn. Lengths are written to the nearest 1/512. \
             Only what is written changes: what they measure is as it was.",
            "Command: dimstyle units SHOP inch decimal",
            "Style SHOP: units inch decimal (it was mm fractional); its 3 dimensions are redrawn. \
             The drawing is in millimetres: a length is divided by 25.4 to be written. Only what is written changes: what they measure is as it was.",
            "Command: dimstyle units SHOP inch fractional",
            "Style SHOP: units inch fractional (it was inch decimal); its 3 dimensions are redrawn. Lengths are written to the nearest 1/512. \
             Only what is written changes: what they measure is as it was.",
            // the value of Decimals, typed
            "Command: dimstyle decimals SHOP",
            "dimstyle decimals - how many decimals are written, 0 to 9 (in a fractional style 4 is to the nearest 1/16): 3",
            "Style SHOP: decimals 3 (it was 9); its 3 dimensions are redrawn. Lengths are written to the nearest 1/8. \
             Only what is written changes: what they measure is as it was.",
            // the buttons
            "Command: dimstyle new",
            "dimstyle new - name of the new style, which starts as a copy of the current one: SPARE",
            "Style SPARE made, a copy of SHOP: arrow 2.5, text 4.5, gap 1, to 1/8, inch fractional. New dimensions are still drawn in SHOP; dimstyle set SPARE changes that.",
            "Command: dimstyle rename",
            "dimstyle rename - name of the style (or click it in the panel): SPARE",
            "dimstyle rename - its new name: ROUGH",
            "Style SPARE is now called ROUGH.",
            "Command: dimstyle delete",
            "dimstyle delete - name of the style (or click it in the panel): ROUGH",
            "Style ROUGH deleted; 2 styles left.",
            // the value of Gap, left asked for
            "Command: dimstyle gap SHOP",
        ]
    );
    // The picture: SHOP is the current style, in the second of two rows, and the row of
    // Gap, the third of the five settings, is lit from edge to edge while its value is
    // asked for. The row of Arrow is not.
    assert_eq!(png_size(&shot), (1280, 800));
    assert_eq!([274, 296].map(|y| pixels_of(&shot, &format!("12x22+938+{y}"), "#F2C14E")), [0, 48]);
    let lit = pixels_of(&shot, "348x21+932+384", "#1B1F24");
    assert!(lit > 348 * 21 * 9 / 10, "{lit} pixels of the row of Gap are lit");
    assert_eq!(pixels_of(&shot, "348x21+932+340", "#1B1F24"), 0);
    // the three dimensions are written in inches, larger than they were: the white of the
    // plate, the hole and the dimensions in the drawing area
    let white = pixels_of(&shot, "931x612+0+0", "#F0F0F0");
    assert!((3700..=4600).contains(&white), "{white} white pixels in the drawing area");
}

#[test]
fn the_mouse_works_the_dimension_style_panel_in_the_window() {
    let dir = out_dir("drive-dimstyle");
    let run = in_xvfb(&["sh", "tests/drive_dimstyle.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: line 20,40 120,40",
        "line - next point (or undo):",
        "Command: circle 70,85 15",
        "Command: dim 20,40 120,40 70,22",
        "Dimension, level, reads 100: object 3.",
        "  first point 20,40 is attached to the start of object 1 (line)",
        "  second point 120,40 is attached to the end of object 1 (line)",
        "Command: dimdiameter 85,85 @18,18",
        "Object 2 (circle): center 70,85, radius 15.",
        "Dimension, diameter, reads \u{d8}30: object 4.",
        "  attached to object 2 (circle)",
        "Command: dimstyle new SHOP",
        "Style SHOP made, a copy of Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. New dimensions are still drawn in Standard; dimstyle set SHOP changes that.",
        // a click on the row of SHOP
        "Command: dimstyle set SHOP",
        "Current dimension style: SHOP. New dimensions are drawn in it: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal.",
        "Command: select all",
        "All 4 objects: 4 added; 4 in the selection.",
        // put asks for a name, and the row is clicked
        "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends): dimstyle put",
        "dimstyle put - name of the style the selected dimensions are to be drawn in (or click it in the panel): SHOP",
        "2 dimensions put in style SHOP: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. The 2 other objects selected are not dimensions and are as they were.",
        "Selection cleared.",
        // the arrowheads beside Text, Arrow and Units
        "Command: dimstyle text SHOP 4",
        "Style SHOP: text 4 (it was 3.5); its 2 dimensions are redrawn.",
        "Command: dimstyle text SHOP 4.5",
        "Style SHOP: text 4.5 (it was 4); its 2 dimensions are redrawn.",
        "Command: dimstyle arrow SHOP 2.5",
        "Style SHOP: arrow 2.5 (it was 3); its 2 dimensions are redrawn.",
        "Command: dimstyle units SHOP mm fractional",
        "Style SHOP: units mm fractional (it was mm decimal); its 2 dimensions are redrawn. Lengths are written to the nearest 1/512. \
         Only what is written changes: what they measure is as it was.",
        "Command: dimstyle units SHOP inch decimal",
        "Style SHOP: units inch decimal (it was mm fractional); its 2 dimensions are redrawn. \
         The drawing is in millimetres: a length is divided by 25.4 to be written. Only what is written changes: what they measure is as it was.",
        "Command: dimstyle units SHOP inch fractional",
        "Style SHOP: units inch fractional (it was inch decimal); its 2 dimensions are redrawn. Lengths are written to the nearest 1/512. \
         Only what is written changes: what they measure is as it was.",
        // the value of Decimals clicked, and typed
        "Command: dimstyle decimals SHOP",
        "dimstyle decimals - how many decimals are written, 0 to 9 (in a fractional style 4 is to the nearest 1/16): 4",
        "Style SHOP: decimals 4 (it was 9); its 2 dimensions are redrawn. Lengths are written to the nearest 1/16. \
         Only what is written changes: what they measure is as it was.",
        // New and a name; Rename, the row and a name
        "Command: dimstyle new",
        "dimstyle new - name of the new style, which starts as a copy of the current one: SPARE",
        "Style SPARE made, a copy of SHOP: arrow 2.5, text 4.5, gap 1, to 1/16, inch fractional. New dimensions are still drawn in SHOP; dimstyle set SPARE changes that.",
        "Command: dimstyle rename",
        "dimstyle rename - name of the style (or click it in the panel): SPARE",
        "dimstyle rename - its new name: ROUGH",
        "Style SPARE is now called ROUGH.",
        // the row of Standard; then Delete, the row of SHOP and the row its dimensions go to
        "Command: dimstyle set Standard",
        "Current dimension style: Standard. New dimensions are drawn in it: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal.",
        "Command: dimstyle delete",
        "dimstyle delete - name of the style (or click it in the panel): SHOP",
        "Style SHOP has 2 dimensions drawn in it, and they have to be drawn in another style before it is deleted.",
        "dimstyle delete - name of the style its dimensions are drawn in from now on (or click it in the panel; Enter leaves the style as it is): ROUGH",
        "Style SHOP deleted: its 2 dimensions are drawn in ROUGH now: arrow 2.5, text 4.5, gap 1, to 1/16, inch fractional. 2 styles left.",
        "Command: dimstyle delete",
        "dimstyle delete - name of the style (or click it in the panel): ROUGH",
        "Style ROUGH has 2 dimensions drawn in it, and they have to be drawn in another style before it is deleted.",
        "dimstyle delete - name of the style its dimensions are drawn in from now on (or click it in the panel; Enter leaves the style as it is): Standard",
        "Style ROUGH deleted: its 2 dimensions are drawn in Standard now: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal. 1 style left.",
        // back in Standard the length reads what it read, and no style is named
        "Command: list 70,22",
        "object 3 of 4: dimension, level, reads 100   from 20,40 to 120,40   dimension line from 20,22 to 120,22",
        "  first point 20,40 is attached to the start of object 1 (line)",
        "  second point 120,40 is attached to the end of object 1 (line)",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);

    // What the screen showed. With the second style the panel came, under the layer panel
    // in a column 349 wide: the mark of the current style against Standard, the first row.
    let before = dir.join("before.png");
    let marks = |picture: &std::path::Path| [174, 196].map(|y| pixels_of(picture, &format!("12x22+658+{y}"), "#F2C14E"));
    assert_eq!(marks(&before), [48, 0]);
    let ground = |picture: &std::path::Path| pixels_of(picture, "349x226+651+148", "#0E1013");
    assert!(ground(&before) > 349 * 226 * 3 / 4, "{} pixels of the panel's ground", ground(&before));
    // Both dimensions in SHOP: the mark is against SHOP, and with text 4.5 high where it
    // was 3.5, and fractions of inches where there were whole millimetres, there is more
    // white in the drawing area.
    let styled = dir.join("styled.png");
    assert_eq!(marks(&styled), [0, 48]);
    let white = |picture: &std::path::Path| pixels_of(picture, "651x512+0+0", "#F0F0F0");
    assert!(white(&styled) > white(&before) + 80, "{} white pixels styled, {} before", white(&styled), white(&before));
    // With SHOP and ROUGH deleted the panel is gone, and the column with it; the dimensions
    // are drawn as they were at the start, pixel for pixel.
    let gone = dir.join("gone.png");
    assert_eq!((ground(&gone), marks(&gone)), (0, [0, 0]));
    assert_eq!(white(&gone), white(&before));
}

#[test]
fn a_setting_a_dimension_style_cannot_have_says_so_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/dimstyle-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/dimstyle-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/dimstyle-refused.cmd:16: \"-3\" cannot be the arrow size of a style: it has to be more than 0. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:18: \"0\" cannot be the arrow size of a style: it has to be more than 0. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:21: \"0\" cannot be the text height of a style: it has to be more than 0. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:23: \"-2.5\" cannot be the text height of a style: it has to be more than 0. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:26: \"-1\" cannot be the gap of a style: it cannot be less than 0. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:29: \"5000\" cannot be the arrow size of a style: the most it can be is 1000, in drawing units. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:32: 12 decimals are more than a dimension can show: a measurement is kept to about 15 digits in all, so past 9 decimals \
             there is nothing true left to write. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:34: A number cannot have -1 decimals. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:36: \"2.5\" is not a whole number. The decimals of a style are a whole number from 0 to 9. Style ISO is as it was.",
            "examples/dimstyle-refused.cmd:39: \"big\" is not a number, so it cannot be the text height of a style.",
            "examples/dimstyle-refused.cmd:41: \"feet\" is not what a style writes lengths in. Type mm or inch, decimal or fractional, or one of each as in inch fractional.",
            "examples/dimstyle-refused.cmd:44: \"DIN\" is not the name of a dimension style. The styles are: Standard, ISO.",
            "examples/dimstyle-refused.cmd:46: \"colour\" is not something dimstyle does. Type one of new, set, arrow, text, gap, decimals, units, rename, delete, put, panel, list.",
            "examples/dimstyle-refused.cmd:49: There is a style ISO already.",
            "examples/dimstyle-refused.cmd:50: The name of a style is made of letters, digits, - _ and . only; \"1/16\" has \"/\" in it.",
            "examples/dimstyle-refused.cmd:52: Style Standard is the one every drawing starts with, and keeps its name. Its settings can be changed.",
            "examples/dimstyle-refused.cmd:53: Style Standard is the one every drawing starts with, and cannot be deleted.",
            "examples/dimstyle-refused.cmd:56: ISO is the current style, the one new dimensions are drawn in, so it cannot be deleted. \
             Make another style the current one first: dimstyle set and its name.",
            "examples/dimstyle-refused.cmd:58: Style ISO has 1 dimension drawn in it, and a style is not deleted from under its dimensions. \
             Say which style they are drawn in instead, as in dimstyle delete ISO Standard.",
            "examples/dimstyle-refused.cmd:60: Nothing is selected. Select the dimensions first, then type dimstyle put and the name of the style.",
            "examples/dimstyle-refused.cmd:62: The object selected is not a dimension, and only a dimension or a leader has a style. Select the dimensions first.",
            "examples/dimstyle-refused.cmd:65: \"extra\" is one word too many: the command ends before it, and it is not the name of another. \
             The line is refused as a whole: no style SPARE was made.",
            "examples/dimstyle-refused.cmd:67: \"-3\" cannot be the arrow size of a style: it has to be more than 0. Style ISO is as it was. \
             The line is refused as a whole: nothing was changed.",
        ]
    );
    // And at the end the styles and the dimension are as they were before the first refusal,
    // but for Standard being the current style, which line 57 asked for and got.
    let lines: Vec<&str> = output.lines().collect();
    let at = lines.iter().position(|l| *l == "Command: dimstyle list").expect("the script lists the styles at the end");
    assert_eq!(
        lines[at + 1..at + 6],
        [
            "2 dimension styles; new dimensions are drawn in Standard.",
            "  Standard: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal, no dimensions, current",
            "  ISO: arrow 3, text 3.5, gap 1, 2 decimals, mm decimal, 1 dimension",
            "Command: list 50,-15",
            "object 2 of 2, in style ISO: dimension, level, reads 100   from 0,0 to 100,0   dimension line from 0,-15 to 100,-15",
        ]
    );
}

/// What `examples/text.cmd` says of its label, its note and what it does to them.
const TEXT_SAID: [&str; 30] = [
    "Text \"SLOT 4 WIDE\", 2.4 high at 0\u{b0}, justified centre: object 6.",
    "Rotated 3 objects by 30\u{b0} counterclockwise about 0,0.",
    "Dimension, radius, reads R4: object 7.",
    "Dimension, diameter, reads \u{d8}5: object 8.",
    "Dimension, angle, reads 30\u{b0}: object 9.",
    "Scaled 1 object by 1.6 about 46,0.",
    "Rotated 3 objects by 15\u{b0} counterclockwise about 0,0.",
    "Note, 3 high at 0\u{b0}, justified left: object 10.",
    "  line 1: \"NOTES\"",
    "  line 2: \"1. Hole \u{d8}8 \u{b1}0.1 through\"",
    "  line 3: \"2. Leg set at 45\u{b0} to the strap\"",
    "  line 4: \"3. Break all edges\"",
    "Note of 4 lines, 3 high at 0\u{b0}, justified left: object 10.",
    "Object 10 (text) selected; 1 in the selection.",
    "Moved 1 object by 0,-4.",
    "Scaled 1 object by 0.8 about 62,36.",
    "Object 10 (text) is a note of 4 lines, 2.4 high at 0\u{b0}, justified left:",
    "  line 1: \"NOTES\"",
    "  line 2: \"1. Hole \u{d8}8 \u{b1}0.1 through\"",
    "  line 3: \"2. Leg set at 45\u{b0} to the strap\"",
    "  line 4: \"3. Break all edges\"",
    "Object 10 (text): line 4 now reads \"3. Break all edges 0.5 max\" (it read \"3. Break all edges\").",
    "Object 10 (text): line 5 added, \"4. Finish: zinc plated\". It is a note of 5 lines.",
    "object 6 of 10, on layer TEXT: text \"SLOT 4 WIDE\"   at 27.577164466275356,31.81980515339464   justified centre   height 2.4   angle 45\u{b0}   width 21.2",
    "object 10 of 10, on layer TEXT: note of 5 lines   at 62,36   justified left   height 2.4   angle 0\u{b0}   width 54",
    "  line 1: \"NOTES\"",
    "  line 2: \"1. Hole \u{d8}8 \u{b1}0.1 through\"",
    "  line 3: \"2. Leg set at 45\u{b0} to the strap\"",
    "  line 4: \"3. Break all edges 0.5 max\"",
    "  line 5: \"4. Finish: zinc plated\"",
];

#[test]
fn a_label_is_written_along_the_leg_and_a_note_beside_the_bracket_at_any_zoom() {
    let dir = out_dir("text");
    let lines = printed_at_two_zooms(&dir, "examples/text.cmd");
    let said: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|l| ["Text ", "Note", "  line ", "object ", "Rotated ", "Scaled ", "Moved ", "Dimension", "Object 10"].iter().any(|start| l.starts_with(start)))
        .collect();
    assert_eq!(said, TEXT_SAID);

    // The picture: the label and the note are in the yellow of their layer. The label lies
    // along the slotted leg, up and to the right at 45 degrees, in a box of 200 by 180
    // pixels round the slot; the note is to the right of the leg, five lines of it.
    let shot = dir.join("text.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/text.cmd", "--shot", shot.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    assert_eq!(png_size(&shot), (1280, 800));
    let yellow = |part: &str| tints(&shot, part)[1];
    let (label, note) = (yellow("200x180+200+130"), yellow("420x140+500+140"));
    assert!((400..=620).contains(&label), "{label} yellow pixels along the leg");
    assert!((3000..=4100).contains(&note), "{note} yellow pixels in the note");
    // the label goes up to the right: it begins in the lower left quarter of its box, most
    // of it is in the upper two, and none of it is in the lower right one
    let quarter = |x: u32, y: u32| yellow(&format!("100x90+{}+{}", 200 + x, 130 + y));
    let quarters = [quarter(0, 0), quarter(100, 0), quarter(0, 90), quarter(100, 90)];
    assert!(quarters[2] > 60 && quarters[1] > quarters[2] && quarters[0] > quarters[2] && quarters[3] == 0, "{quarters:?}");
    // the five lines of the note: five bands of rows with yellow in them
    let rows: Vec<bool> = (0..140).map(|y| yellow(&format!("420x1+500+{}", 140 + y)) > 0).collect();
    let bands = rows.windows(2).filter(|pair| !pair[0] && pair[1]).count() + rows[0] as usize;
    assert_eq!(bands, 5, "{rows:?}");
    // and nothing yellow anywhere else in the drawing area but a few smoothed pixels
    let all = yellow("930x612+0+0");
    assert!(all - label - note < 60, "{all} in all");
}

#[test]
fn clicks_in_a_script_lay_a_label_along_a_line_and_change_it_after() {
    let dir = out_dir("text-clicks");
    let shot = dir.join("text-clicks.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/text-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    let from = lines.iter().position(|l| *l == "Command: text").expect("the script writes a text");
    assert_eq!(
        lines[from..lines.len() - 1],
        [
            "Command: text",
            "text - where it starts: the left end of its baseline (or centre, right): end -100,-40",
            "text - height (or a point that far off; Enter for the last height): 5",
            "text - angle in degrees (or a point that way; Enter for 0): end 20,50",
            "  angle 36.869897646\u{b0}",
            "text - the text: RISE 3 IN 4",
            "Text \"RISE 3 IN 4\", 5 high at 36.86989764584402\u{b0}, justified left: object 3.",
            "Command: snap 2",
            "Grid snap on: a click goes to the nearest point of a grid of 2.",
            "Command: mtext centre",
            "mtext - where its middle is: the middle of its first baseline (or left, right): 90,10",
            "mtext - height (or a point that far off; Enter for the last height): 90,14",
            "  height 4",
            "mtext - angle in degrees (or a point that way; Enter for 0):",
            "  angle 0\u{b0}",
            "mtext - the first line of the note: PLATE",
            "Note, 4 high at 0\u{b0}, justified centre: object 4.",
            "  line 1: \"PLATE\"",
            "mtext - the next line (Enter alone ends the note): 100 x 60",
            "  line 2: \"100 x 60\"",
            "mtext - the next line (Enter alone ends the note):",
            "Note of 2 lines, 4 high at 0\u{b0}, justified centre: object 4.",
            "Command: snap off",
            "Grid snap off.",
            "Command: textedit",
            "textedit - click the text to change (or type a point on it): -85.125,-26.625",
            "Object 3 (text) reads \"RISE 3 IN 4\", 5 high at 36.86989764584402\u{b0}, justified left.",
            "textedit - text, line, add, remove, height, angle, justify (Enter ends): text RISE 3 IN 4 (36.87%%d)",
            "Object 3 (text): it now reads \"RISE 3 IN 4 (36.87\u{b0})\" (it read \"RISE 3 IN 4\").",
            "textedit - text, line, add, remove, height, angle, justify (Enter ends): height 6",
            "Object 3 (text): height 6 (it was 5).",
            "textedit - text, line, add, remove, height, angle, justify (Enter ends):",
            "Object 4 (text) selected; 1 in the selection.",
            "Command: scale",
            "1 object selected.",
            "scale - base point: mid",
            "scale - base point: mid 90,20",
            "scale - factor, a number more than 0 such as 2 or 0.5: 1.5",
            "Scaled 1 object by 1.5 about 90,20.",
            "Selection cleared.",
            "Object 4 (text) selected; 1 in the selection.",
            "Command: move",
            "1 object selected.",
            "move - base point: end 140,20",
            "move - second point: @0,-10",
            "Moved 1 object by 0,-10.",
            "Selection cleared.",
            "Command: list",
            "list - click an object (or type last, or a point on one): -85.125,-26.625",
            "object 3 of 4: text \"RISE 3 IN 4 (36.87\u{b0})\"   at -100,-40   justified left   height 6   angle 36.86989764584402\u{b0}   width 86.5",
            "list - click an object (or type last, or a point on one): 90.125,-2.125",
            "object 4 of 4: note of 2 lines   at 90,-5   justified centre   height 6   angle 0\u{b0}   width 37.5",
            "  line 1: \"PLATE\"",
            "  line 2: \"100 x 60\"",
            "list - click an object (or type last, or a point on one):",
            "Command: textedit",
        ]
    );
    assert!(lines[lines.len() - 1].starts_with("Saved "));
    // The picture: textedit is asking, with the mouse on the note in the plate, so the note
    // is in the colour of what a click would take and the label along the line is not.
    assert_eq!(png_size(&shot), (1280, 800));
    let marked = pixels_of(&shot, "200x110+900+290", "#39D0FF");
    assert!((600..=800).contains(&marked), "{marked} pixels of the note marked");
    assert_eq!(pixels_of(&shot, "700x612+0+0", "#39D0FF"), 0);
    // the label, white on layer 0, along the line that rises 3 in 4
    let label = tints(&shot, "460x400+220+90")[0];
    assert!((1500..=2000).contains(&label), "{label} pixels of the line and its label");
}

#[test]
fn text_is_typed_in_the_window_with_spaces_and_signs_and_shown_before_it_is_entered() {
    let dir = out_dir("drive-text");
    let run = in_xvfb(&["sh", "tests/drive_text.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: line 20,20 140,110",
        "line - next point (or undo):",
        "Command: text",
        "text - where it starts: the left end of its baseline (or centre, right): end 20,20",
        "text - height (or a point that far off; Enter for the last height): 6",
        "text - angle in degrees (or a point that way; Enter for 0): end 140,110",
        "  angle 36.869897646\u{b0}",
        "text - the text: RISE 3 IN 4, \u{f8}8 \u{b1}0.1 hole",
        "Text \"RISE 3 IN 4, \u{d8}8 \u{b1}0.1 hole\", 6 high at 36.86989764584402\u{b0}, justified left: object 2.",
        "Command: mtext right 240,40 5 0",
        "mtext - the first line of the note: NOTE",
        "Note, 5 high at 0\u{b0}, justified right: object 3.",
        "  line 1: \"NOTE\"",
        "mtext - the next line (Enter alone ends the note): Leg at 45%%d, hole %%c8 %%p0.1",
        "  line 2: \"Leg at 45\u{b0}, hole \u{d8}8 \u{b1}0.1\"",
        "mtext - the next line (Enter alone ends the note):",
        "Note of 2 lines, 5 high at 0\u{b0}, justified right: object 3.",
        "Command: textedit",
        "textedit - click the text to change (or type a point on it): 232.125,41.875",
        "Object 3 (text) is a note of 2 lines, 5 high at 0\u{b0}, justified right:",
        "  line 1: \"NOTE\"",
        "  line 2: \"Leg at 45\u{b0}, hole \u{d8}8 \u{b1}0.1\"",
        "textedit - text, line, add, remove, height, angle, justify (Enter ends): line 1 NOTES:",
        "Object 3 (text): line 1 now reads \"NOTES:\" (it read \"NOTE\").",
        "textedit - text, line, add, remove, height, angle, justify (Enter ends): height 6",
        "Object 3 (text): height 6 (it was 5).",
        "textedit - text, line, add, remove, height, angle, justify (Enter ends):",
        "Command: list last",
        "object 3 of 3: note of 2 lines   at 240,40   justified right   height 6   angle 0\u{b0}   width 106",
        "  line 1: \"NOTES:\"",
        "  line 2: \"Leg at 45\u{b0}, hole \u{d8}8 \u{b1}0.1\"",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);
    // While the label was being typed it was shown along the line, dashed in the colour of
    // the rubber band, and nowhere else; once entered it is drawn like the line.
    let (typing, done) = (dir.join("typing.png"), dir.join("done.png"));
    assert_eq!((png_size(&typing), png_size(&done)), ((1000, 700), (1000, 700)));
    let along = "460x380+60+60";
    let [line, dashed, ..] = tints(&typing, along);
    assert!((900..=1300).contains(&dashed), "{dashed} pixels of the label being typed");
    assert_eq!(tints(&typing, "1000x512+0+0")[1], dashed);
    let [written, none, ..] = tints(&done, along);
    assert_eq!(none, 0);
    assert!(written > line + 1000, "{written} against {line}");
    // the note, at the right, was not there yet and is now
    let beside = "480x120+520+300";
    assert!(tints(&done, beside)[0] > tints(&typing, beside)[0] + 1000);
}

#[test]
fn a_text_that_cannot_be_written_or_changed_so_says_why_and_changes_nothing() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/text-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/text-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/text-refused.cmd:20: A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0. Nothing is written yet.",
            "examples/text-refused.cmd:22: The height is that of a capital, in drawing units, and must be more than 0. Nothing is written yet.",
            "examples/text-refused.cmd:25: That is the point of the text again, which is no distance from it: give a point as far from it as a capital is to be high, or type the height.",
            "examples/text-refused.cmd:28: That is the point of the text again, which gives no direction: give a point the way the text is to read, or type the angle.",
            "examples/text-refused.cmd:32: There is nothing to write: a text with no characters could not be seen or pointed at. Type it, or press Esc to leave the command. Nothing is written yet.",
            "examples/text-refused.cmd:36: There is nothing to write: a note with no lines could not be seen or pointed at. Type its first line, or press Esc to leave the command. Nothing is written yet.",
            "examples/text-refused.cmd:39: \"\u{e9}\" cannot be written: the font of the drawing has the letters A to Z and a to z, the digits, the signs of a keyboard, and \u{b0} \u{d8} \u{b1} (also typed %%d %%c %%p). Nothing changed.",
            "examples/text-refused.cmd:43: Line 1 of object 1 reads \"SLOT 4 WIDE\" already. Nothing changed.",
            "examples/text-refused.cmd:46: Object 1 is 3.5 high already. Nothing changed.",
            "examples/text-refused.cmd:48: A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0. Nothing changed.",
            "examples/text-refused.cmd:51: Object 1 reads at 0\u{b0} already. Nothing changed.",
            "examples/text-refused.cmd:54: Object 1 is justified left already. Nothing changed.",
            "examples/text-refused.cmd:57: Object 1 has one line, and a text with none could not be seen or pointed at: delete takes the whole text out. Nothing changed.",
            "examples/text-refused.cmd:60: \"2\" is not the number of a line: the text has one line, number 1.",
            "examples/text-refused.cmd:63: Object 2 has 3 lines: say which to change with line and its number, such as line 2.",
            "examples/text-refused.cmd:66: \"4\" is not the number of a line: the text has 3 lines, numbered 1 to 3.",
            "examples/text-refused.cmd:72: Object 1 (text) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed.",
            "examples/text-refused.cmd:75: Object 1 (text) cannot be extended: extend carries on lines and arcs. Nothing changed.",
            "examples/text-refused.cmd:78: Object 1 is a text and cannot be offset: it is written, not an outline. It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed.",
            "examples/text-refused.cmd:80: Object 1 is a text and cannot be broken: it is written, not an outline. It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed.",
            "examples/text-refused.cmd:82: Object 1 is a text and cannot be filleted: it is written, not an outline. It can be moved, copied, rotated and scaled, and textedit changes it. Nothing changed.",
            "examples/text-refused.cmd:85: Object 1 (text) is written, not an outline, so it has no radius. Point at a circle, an arc or an arc side of a polyline.",
        ]
    );
    // And at the end the label, the note and the two lines are as they were written.
    let lines: Vec<&str> = output.lines().collect();
    let at = lines.iter().rposition(|l| l.ends_with("list 12,21 101,51 0,20 60,20")).expect("the script lists the four at the end");
    assert_eq!(
        lines[at + 1..at + 8],
        [
            "object 1 of 4: text \"SLOT 4 WIDE\"   at 10,20   justified left   height 3.5   angle 0\u{b0}   width 30.916666667",
            "object 2 of 4: note of 3 lines   at 100,50   justified left   height 3   angle 0\u{b0}   width 39.75",
            "  line 1: \"NOTES\"",
            "  line 2: \"1. Break all edges\"",
            "  line 3: \"2. Zinc plated\"",
            "object 3 of 4: line from 0,0 to 0,40   length 40   angle 90\u{b0}   delta 0,40",
            "object 4 of 4: line from 60,0 to 60,40   length 40   angle 90\u{b0}   delta 0,40",
        ]
    );
}

/// How many pixels of a part of a picture are the gray-blue that the
/// hatch example gives the layer of its hatching, by the proportions of
/// their red, green and blue, for lines on a slope as `tints` is. The
/// grid is bluish too, but far less.
fn blues(picture: &std::path::Path, part: &str) -> u32 {
    let pixels = Command::new("convert")
        .arg(picture)
        .args(["-crop", part, "+repage", "-depth", "8", "txt:-"])
        .output()
        .expect("this test needs ImageMagick's convert");
    let mut found = 0;
    for line in text(&pixels.stdout).lines().skip(1) {
        let Some(rgb) = line.split('(').nth(1).and_then(|rest| rest.split(')').next()) else { continue };
        let channel: Vec<f64> = rgb.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let [r, g, b] = channel[..] else { continue };
        if b - r > 28.0 && g > r && b >= g {
            found += 1;
        }
    }
    found
}

/// What `examples/hatch.cmd` says of its two hatches.
const HATCH_SAID: [&str; 6] = [
    "Hatch, solid: area 148.903758858 inside objects 1 (polyline) and 4 (polyline), clear of object 3 (circle): object 10.",
    "object 10 of 10, on layer HATCH: hatch, solid   area 148.903758858   outline of 8 sides, 1 hole left clear",
    "  tied to objects 1 (polyline), 3 (circle) and 4 (polyline): it fills what they shut in, and follows when they change",
    "Hatch, lines at 135\u{b0}, 2 apart: area 561.04388228 inside objects 1 (polyline) and 4 (polyline), clear of object 2 (circle): object 11.",
    "object 11 of 11, on layer HATCH: hatch, lines at 135\u{b0}, 2 apart   area 561.04388228   outline of 8 sides, 1 hole left clear   drawn as 28 lines, laid out from 0,0",
    "  tied to objects 1 (polyline), 2 (circle) and 4 (polyline): it fills what they shut in, and follows when they change",
];

#[test]
fn the_bracket_is_hatched_round_its_hole_and_the_hatch_follows_when_the_hole_is_scaled() {
    let dir = out_dir("hatch");
    let lines = printed_at_two_zooms(&dir, "examples/hatch.cmd");
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|l| ["Hatch", "object 1", "  tied "].iter().any(|start| l.starts_with(start))).collect();
    assert_eq!(said, HATCH_SAID);

    // The two pictures: the bracket hatched, and the same after the hole is scaled from a
    // diameter of 8 to 10. At 7.71 pixels a unit the hole is about 563,423 in the window,
    // 31 pixels in radius before and 39 after.
    let (before, after) = (dir.join("hatch.png"), dir.join("hatch-scaled.png"));
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/hatch.cmd", "--shot", before.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    let scaled = ["timeout", "60", MINICAD, "--script", "examples/hatch.cmd", "--script", "examples/hatch-scaled.cmd", "--shot", after.to_str().unwrap()];
    let run = in_xvfb(&scaled);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    assert_eq!((png_size(&before), png_size(&after)), ((1280, 800), (1280, 800)));
    // what the second script says: the hole scaled, and the hatch with less area for it
    let lines: Vec<&str> = history.lines().collect();
    let at = lines.iter().position(|l| l.ends_with("scale 46,0 1.25")).expect("the second script scales the hole");
    assert_eq!(lines[at + 2], "Scaled 1 object by 1.25 about 46,0.");
    let listed = lines.iter().rposition(|l| l.starts_with("object 11 of 11")).unwrap();
    assert_eq!(
        lines[listed..listed + 2],
        [
            "object 11 of 11, on layer HATCH: hatch, lines at 135\u{b0}, 2 apart   area 532.769548398   outline of 8 sides, 1 hole left clear   drawn as 29 lines, laid out from 0,0",
            "  tied to objects 1 (polyline), 2 (circle) and 4 (polyline): it fills what they shut in, and follows when they change",
        ]
    );
    assert!(lines.iter().any(|l| l.contains("reads \u{d8}8")) && !lines.iter().any(|l| l.contains("Hatch 1")));

    let about_hole = |half: u32| format!("{}x{}+{}+{}", 2 * half, 2 * half, 563 - half, 423 - half);
    // before: no line of the hatch within 20 pixels of the middle of the hole, lines in
    // the corners of a box 30 either way, which reach past its edge
    assert_eq!(blues(&before, &about_hole(20)), 0);
    let corners = blues(&before, &about_hole(30));
    assert!(corners > 15, "{corners} pixels of hatch just outside the hole of 8");
    // after: the same box is clear, for the hole is larger, and the hatch goes on round it
    assert_eq!(blues(&after, &about_hole(30)), 0);
    let (round_before, round_after) = (blues(&before, &about_hole(45)), blues(&after, &about_hole(45)));
    assert!(round_after > 150 && round_before > round_after + 60, "{round_before} before, {round_after} after");
    // the strap is ruled from the leg to its rounded end, in both
    for picture in [&before, &after] {
        let ruled = blues(picture, "330x100+330+373");
        assert!(ruled > 1500, "{ruled} pixels of the lines across the strap");
    }
    // the part where the leg lies over the strap is filled in, the same in both, with the
    // pivot hole clear in it: nothing of the hatch within 10 pixels of 208,423
    let solid = blues(&before, "160x120+160+365");
    assert!((8500..=9300).contains(&solid), "{solid} pixels filled round the pivot");
    assert_eq!(blues(&after, "160x120+160+365"), solid);
    assert_eq!(blues(&before, "20x20+198+413"), 0);
    // and no hatching anywhere else: none in the leg, where the slot and the label are
    assert_eq!(blues(&before, "340x250+330+100"), 0);
}

#[test]
fn clicks_in_a_script_hatch_the_areas_they_are_in_and_the_mouse_shows_the_next() {
    let dir = out_dir("hatch-clicks");
    let shot = dir.join("hatch-clicks.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/hatch-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    let from = lines.iter().position(|l| *l == "Command: hatch").expect("the script hatches");
    let lines_asked = "hatch - a point inside the area to rule with lines (or angle, spacing, solid, undo):";
    let solid_asked = "hatch - a point inside the area to fill in (or lines, undo):";
    assert_eq!(
        lines[from..lines.len() - 1],
        [
            "Command: hatch".to_string(),
            format!("{lines_asked} -79.875,24.875"),
            "Hatch, lines at 45\u{b0}, 3 apart: area 10290.973596447 inside object 1 (polyline), clear of objects 2 (circle) and 3 (circle): object 6.".to_string(),
            format!("{lines_asked} solid"),
            "Hatching with solid.".to_string(),
            format!("{solid_asked} 85.125,-0.125"),
            "Hatch, solid: area 1304.877840746 inside objects 4 (circle) and 5 (circle): object 7.".to_string(),
            format!("{solid_asked} lines"),
            "Hatching with lines at 45\u{b0}, 3 apart.".to_string(),
            format!("{lines_asked} angle 0"),
            "Hatching with lines at 0\u{b0}, 3 apart.".to_string(),
            format!("{lines_asked} spacing 6"),
            "Hatching with lines at 0\u{b0}, 6 apart.".to_string(),
            format!("{lines_asked} 30.125,-0.125"),
            "Hatch, lines at 0\u{b0}, 6 apart: area 3721.670404998 inside objects 4 (circle) and 5 (circle): object 8.".to_string(),
            lines_asked.to_string(),
            "Object 2 (circle) selected; 1 in the selection.".to_string(),
            "Command: scale".to_string(),
            "1 object selected.".to_string(),
            "scale - base point: cen".to_string(),
            "scale - base point: cen -100,-10".to_string(),
            "scale - factor, a number more than 0 such as 2 or 0.5: 0.5".to_string(),
            "Scaled 1 object by 0.5 about -100,-10.".to_string(),
            "Selection cleared.".to_string(),
            "Command: list".to_string(),
            "list - click an object (or type last, or a point on one): -119.875,19.875".to_string(),
            "object 6 of 8: hatch, lines at 45\u{b0}, 3 apart   area 11233.451392524   outline of 8 sides, 2 holes left clear   drawn as 67 lines, laid out from 0,0".to_string(),
            "  tied to objects 1 (polyline), 2 (circle) and 3 (circle): it fills what they shut in, and follows when they change".to_string(),
            "list - click an object (or type last, or a point on one): 85.125,3.875".to_string(),
            "object 7 of 8: hatch, solid   area 1304.877840746   outline of 2 sides".to_string(),
            "  tied to objects 4 (circle) and 5 (circle): it fills what they shut in, and follows when they change".to_string(),
            "list - click an object (or type last, or a point on one): 30.125,-0.125".to_string(),
            "object 8 of 8: hatch, lines at 0\u{b0}, 6 apart   area 3721.670404998   outline of 3 sides   drawn as 13 lines, laid out from 0,0".to_string(),
            "  tied to objects 4 (circle) and 5 (circle): it fills what they shut in, and follows when they change".to_string(),
            "list - click an object (or type last, or a point on one):".to_string(),
            "Command: hatch".to_string(),
        ]
    );
    assert!(lines[lines.len() - 1].starts_with("Saved "));
    // The picture, at 4 pixels a unit with 0,0 at 640,306. The part of both circles, between
    // columns 920 and 1040, is filled in white: 1304.88 square units of it, 16 pixels each.
    assert_eq!(png_size(&shot), (1280, 800));
    let filled = pixels_of(&shot, "124x254+918+179", "#F0F0F0");
    assert!((20300..=21300).contains(&filled), "{filled} pixels filled where the circles overlap");
    // the left circle alone is ruled with level lines 24 pixels apart, the one through 0,0
    // on row 306: thirteen of them down the column through 58,0, and none in the right circle
    assert_eq!(runs_of(&shot, "1x304+872+154", "#F0F0F0"), [1; 13]);
    assert_eq!(pixels_of(&shot, "150x200+1060+206", "#F0F0F0"), 0);
    // hatch is asking with the mouse in the right circle outside the left: the outline of
    // that part is dashed in the colour of the rubber band, and nothing else is
    let shown = tints(&shot, "330x330+915+141")[1];
    assert!((800..=1500).contains(&shown), "{shown} pixels of the outline a click would hatch");
    // (clear of the X axis, whose red smoothed into the white of a line counts as neither)
    assert_eq!(tints(&shot, "900x290+0+0")[1] + tints(&shot, "900x290+0+322")[1], 0);
    // the plate is ruled round its two holes: the larger was made half the size, and the
    // hatch has closed in round it. It is 40 pixels in radius about 240,346 now.
    let was_hole = tints(&shot, "150x150+165+271")[0];
    assert!(was_hole > 1800, "{was_hole} pixels where the hole was 80 in radius");
    assert_eq!(tints(&shot, "50x50+215+321")[0], 0);
}

#[test]
fn hatch_shows_its_area_under_the_real_mouse_and_rings_the_gap_of_an_open_one() {
    let dir = out_dir("drive-hatch");
    let run = in_xvfb(&["sh", "tests/drive_hatch.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: rectangle 20,20 120,100",
        "Command: circle 70,60 15",
        "Command: line 140,20 230,20 230,100 140,100 140,24",
        "line - next point (or close, undo):",
        "Command: hatch",
        "hatch - a point inside the area to rule with lines (or angle, spacing, solid, undo): 40.125,39.875",
        "Hatch, lines at 45\u{b0}, 3 apart: area 7293.141652942 inside object 1 (polyline), clear of object 2 (circle): object 7.",
        "hatch - a point inside the area to rule with lines (or angle, spacing, solid, undo): solid",
        "Hatching with solid.",
        "hatch - a point inside the area to fill in (or lines, undo): 70.125,59.875",
        "Hatch, solid: area 706.858347058 inside object 2 (circle): object 8.",
        "hatch - a point inside the area to fill in (or lines, undo): 185.125,59.875",
        "The area round 185.125,59.875 is not closed. There is a gap 4 wide, from the end of object 3 (line) at 140,20 to the end of object 6 (line) at 140,24. \
         It is ringed in the drawing; close it and hatch again. Nothing was hatched.",
        "*Cancel*",
        "Command: list last",
        "object 8 of 8: hatch, solid   area 706.858347058   outline of 2 sides",
        "  tied to object 2 (circle): it fills what that shuts in, and follows when it changes",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);
    let [hover, done, gap] = ["hover.png", "done.png", "gap.png"].map(|name| dir.join(name));
    for picture in [&hover, &done, &gap] {
        assert_eq!(png_size(picture), (1000, 700));
    }
    // 4 pixels a unit with 0,0 at the bottom left of the drawing area, which is 512 high.
    // With the mouse in the plate and nothing clicked, the outline of the plate and of its
    // hole are in the colour of the rubber band, and nothing is hatched.
    let plate = "420x340+70+102";
    let shown = tints(&hover, plate)[1];
    assert!((500..=1500).contains(&shown), "{shown} pixels of the outline a click would hatch");
    assert_eq!(tints(&hover, "440x512+540+0")[1], 0);
    let unruled = tints(&hover, plate)[0];
    // Clicked, the plate is ruled and the outline is no longer shown; the hole, 60 pixels
    // in radius about 280,272, is filled in by the second click.
    let [ruled, shown, ..] = tints(&done, plate);
    assert_eq!(shown, 0);
    assert!(ruled > unruled + 15000, "{ruled} against {unruled}");
    let filled = pixels_of(&done, "124x124+218+210", "#F0F0F0");
    assert!((11000..=11700).contains(&filled), "{filled} pixels of the hole filled");
    // The click in the square that does not close hatches nothing and rings the gap, which
    // is from 560,432 to 560,416: a ring 28 pixels in radius, red, and nowhere else.
    let ring = "70x70+525+389";
    let ringed = tints(&gap, ring)[2];
    assert!((400..=900).contains(&ringed), "{ringed} pixels of the ring round the gap");
    assert_eq!(tints(&gap, "1000x500+0+0")[2], ringed);
    assert_eq!(tints(&done, "1000x500+0+0")[2], 0);
    assert_eq!(tints(&gap, "330x280+580+125")[0], 0);
}

#[test]
fn an_area_that_is_not_closed_and_a_hatch_that_is_cut_are_refused_and_the_gap_is_ringed() {
    let dir = out_dir("hatch-refused");
    let shot = dir.join("hatch-gap.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/hatch-refused.cmd", "--shot", shot.to_str().unwrap()]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/hatch-refused.cmd:")).collect();
    let cannot = |line: u32, done: &str| {
        format!("examples/hatch-refused.cmd:{line}: Object 3 is a hatch and cannot be {done}: it fills the area inside its boundary and follows that. Change the boundary, or delete the hatch and hatch again. Nothing changed.")
    };
    let no_spacing = |line: u32, spacing: &str| {
        format!("examples/hatch-refused.cmd:{line}: Lines {spacing} apart would lie on top of each other: the spacing has to be more than 0. Type one such as 3, or solid at the next prompt to fill the area in.")
    };
    assert_eq!(
        reported,
        [
            "examples/hatch-refused.cmd:16: Nothing shuts an area in round 70,60: no outline goes round it, and no gaps closed would make one. Nothing was hatched.".to_string(),
            "examples/hatch-refused.cmd:18: 60,10 is on object 1 (polyline), not inside an area. Give a point inside the area to hatch.".to_string(),
            "examples/hatch-refused.cmd:19: 45,20 is on object 2 (circle), not inside an area. Give a point inside the area to hatch.".to_string(),
            "examples/hatch-refused.cmd:21: The area round 10,10 is hatched already, with lines at 45\u{b0}, 5 apart: object 3. Nothing was hatched.".to_string(),
            no_spacing(23, "0"),
            no_spacing(24, "-2"),
            "examples/hatch-refused.cmd:26: \"wide\" is not a spacing. Type a number more than 0, such as 3 or 0.5.".to_string(),
            "examples/hatch-refused.cmd:28: Lines 0.001 apart would be 70711 lines across the area round 10,10, and a hatch is ruled with 5000 at most. Give a wider spacing. Nothing was hatched.".to_string(),
            "examples/hatch-refused.cmd:31: \"steep\" is not an angle. Type a number of degrees such as 45 or 135.".to_string(),
            "examples/hatch-refused.cmd:40: Object 3 (hatch) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed.".to_string(),
            "examples/hatch-refused.cmd:43: Object 3 (hatch) cannot be extended: extend carries on lines and arcs. Nothing changed.".to_string(),
            cannot(46, "offset"),
            cannot(48, "broken"),
            cannot(50, "filleted"),
            "examples/hatch-refused.cmd:54: Object 3 (hatch) fills an area and has no ends to measure between. Point at a line, an arc or a side of a polyline.".to_string(),
            "examples/hatch-refused.cmd:56: Object 3 (hatch) fills an area and has no radius of its own. Point at a circle, an arc or an arc side of a polyline.".to_string(),
            "examples/hatch-refused.cmd:58: Object 3 (hatch) fills an area, and an angle is measured between two lines. Point at a line or a straight side of a polyline.".to_string(),
            "examples/hatch-refused.cmd:66: The area round 130,20 is not closed. There is a gap 1.5 wide, from the end of object 5 (line) at 90,0 to the end of object 8 (line) at 90,1.5. \
             It is ringed in the drawing; close it and hatch again. Nothing was hatched."
                .to_string(),
        ]
    );
    // The picture, at 5.1 pixels a unit: the first plate is hatched as it was, the second
    // is not, and the gap at its lower left corner, about 742,404, is ringed in red.
    assert_eq!(png_size(&shot), (1280, 800));
    // (the X axis, which is red too, runs through the ring)
    let ringed = tints(&shot, "70x70+707+369")[2];
    assert!((600..=1100).contains(&ringed), "{ringed} pixels of the ring round the gap");
    assert_eq!(tints(&shot, "70x70+707+250")[2], 0);
    let lines = tints(&shot, "290x190+292+212")[0];
    assert!(lines > 3000, "{lines} pixels of the hatch of the first plate");
    // in the second there is its hole, and nothing else
    let inside = tints(&shot, "290x190+750+210")[0];
    assert!(inside < 400, "{inside} pixels inside the plate that was not hatched");
}

/// What `examples/leader.cmd` says of its leader.
const LEADER_SAID: [&str; 4] = [
    "Object 2 (circle): the arrow is on it at 48.82842712474619,-2.8284271247461903.",
    "Leader \"\u{d8}8 THRU 2 PLACES\" from 48.82842712474619,-2.8284271247461903 on object 2 (circle) to 58,-12 and 62,-12, arrowhead 3, note 3.5 high: object 11.",
    "object 11 of 11, on layer DIMS: leader \"\u{d8}8 THRU 2 PLACES\"   arrow at 48.82842712474619,-2.8284271247461903   then to 58,-12 and 62,-12   length 16.970562748   arrowhead 3   text height 3.5",
    "  its arrow is on object 2 (circle): moved or changed, that takes the leader and its note along",
];

#[test]
fn the_bracket_has_a_leader_to_its_hole_and_the_leader_goes_along_when_the_hole_is_moved() {
    let dir = out_dir("leader");
    let lines = printed_at_two_zooms(&dir, "examples/leader.cmd");
    let said: Vec<&str> =
        lines.iter().map(String::as_str).filter(|l| ["Object 2 (circle): the arrow", "Leader", "object 11", "  its arrow"].iter().any(|start| l.starts_with(start))).collect();
    assert_eq!(said, LEADER_SAID);

    // The two pictures: the bracket with its leader, and the same after the hole is moved
    // 12 to the left. At 6.65 pixels a unit, with 50,10 in the middle of the drawing area
    // at 466,306, the hole is about 439,372 before and 360,372 after, the arrow point
    // about 458,391 before and 378,391 after, and the note begins at 552 and at 473, on
    // rows 441 to 464.
    let (before, after) = (dir.join("leader.png"), dir.join("leader-moved.png"));
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/leader.cmd", "--shot", before.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    let moved = ["timeout", "60", MINICAD, "--script", "examples/leader.cmd", "--script", "examples/leader-moved.cmd", "--shot", after.to_str().unwrap()];
    let run = in_xvfb(&moved);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    assert_eq!((png_size(&before), png_size(&after)), ((1280, 800), (1280, 800)));
    // what the second script says: the hole moved, and the leader 12 further left, point
    // for point; nothing is said of the leader or of the hatch, which simply went along
    let lines: Vec<&str> = history.lines().collect();
    let at = lines.iter().position(|l| l.ends_with("move 0,0 @-12,0")).expect("the second script moves the hole");
    assert_eq!(lines[at + 2], "Moved 1 object by -12,0.");
    let listed = lines.iter().rposition(|l| l.starts_with("object 11 of 11")).unwrap();
    assert_eq!(
        lines[listed..listed + 2],
        [
            "object 11 of 11, on layer DIMS: leader \"\u{d8}8 THRU 2 PLACES\"   arrow at 36.82842712474619,-2.8284271247461903   then to 46,-12 and 50,-12   length 16.970562748   arrowhead 3   text height 3.5",
            "  its arrow is on object 2 (circle): moved or changed, that takes the leader and its note along",
        ]
    );
    assert!(!lines.iter().any(|l| l.starts_with("Leader 11") || l.starts_with("Hatch 1")));

    // the arrowhead and the start of the line: where the arrow point was before, and where it is after
    let (was, is) = ("24x24+447+380", "24x24+367+380");
    let (there, gone) = (greens(&before, was), greens(&after, was));
    assert!(there > 20 && gone == 0, "{there} pixels of the arrow before, {gone} after");
    let (not_yet, here) = (greens(&before, is), greens(&after, is));
    assert!(here > 20 && not_yet == 0, "{here} pixels of the arrow after, {not_yet} before");
    // the note: its last letters are past 815 before and not after; its first is at 473
    // after, where before there is nothing
    let (end_before, end_after) = (greens(&before, "70x36+815+434"), greens(&after, "70x36+815+434"));
    assert!(end_before > 60 && end_after == 0, "{end_before} pixels of the end of the note before, {end_after} after");
    let (start_before, start_after) = (greens(&before, "24x30+476+438"), greens(&after, "24x30+476+438"));
    assert!(start_after > 20 && start_before == 0, "{start_after} pixels of the start of the note after, {start_before} before");
    // the whole of it is as much green in both: it went along, and was not redrawn otherwise
    let (all_before, all_after) = (greens(&before, "560x100+350+380"), greens(&after, "560x100+350+380"));
    assert!(all_before > 800 && all_before.abs_diff(all_after) < 100, "{all_before} before, {all_after} after");
    // and the hatch of the strap went with the hole: ruled where the hole was, clear where it is
    assert_eq!((blues(&before, "30x30+424+358"), blues(&after, "30x30+345+358")), (0, 0));
    assert!(blues(&after, "30x30+424+358") > 10 && blues(&before, "30x30+345+358") > 10);
}

#[test]
fn clicks_in_a_script_draw_leaders_and_the_one_to_come_is_in_the_picture() {
    let dir = out_dir("leader-clicks");
    let shot = dir.join("leader-clicks.png");
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/leader-clicks.cmd", "--shot", shot.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    let from = lines.iter().position(|l| *l == "Command: leader").expect("the script draws a leader");
    let arrow_asked = "leader - click the shape the arrow is to point at (or type a point on it):";
    let next_asked = "leader - the next point of the line (or undo):";
    let more_asked = "leader - one more point, or Enter to write the note here (or note, undo):";
    let list_asked = "list - click an object (or type last, or a point on one):";
    let tied = |object: &str| format!("  its arrow is on object {object}: moved or changed, that takes the leader and its note along");
    assert_eq!(
        lines[from..lines.len() - 1],
        [
            "Command: leader".to_string(),
            format!("{arrow_asked} -68.625,1.125"),
            "Object 2 (circle): the arrow is on it at -69.27620909397596,0.4881031938037328.".to_string(),
            format!("{next_asked} -54.875,39.875"),
            format!("{more_asked} -44.875,39.875"),
            "leader - the note: BORE 30".to_string(),
            "Leader \"BORE 30\" from -69.27620909397596,0.4881031938037328 on object 2 (circle) to -54.875,39.875 and -44.875,39.875, arrowhead 3, note 3.5 high: object 3.".to_string(),
            "Command: leader".to_string(),
            format!("{arrow_asked} end 0,30"),
            "Object 1 (polyline): the arrow is on it at 0,30.".to_string(),
            format!("{next_asked} 15.125,13.875"),
            more_asked.to_string(),
            "leader - the note: CORNER".to_string(),
            "Leader \"CORNER\" from 0,30 on object 1 (polyline) to 15.125,13.875, arrowhead 3, note 3.5 high: object 4.".to_string(),
            "Object 2 (circle) selected; 1 in the selection.".to_string(),
            "Command: move".to_string(),
            "1 object selected.".to_string(),
            "move - base point: 15.125,-23.625".to_string(),
            "move - second point: 30.125,-13.625".to_string(),
            "Moved 1 object by 15,10.".to_string(),
            "Selection cleared.".to_string(),
            "Command: list".to_string(),
            format!("{list_asked} -34.875,49.875"),
            "object 3 of 4: leader \"BORE 30\"   arrow at -54.276209093975964,10.488103193803733   then to -39.875,49.875 and -29.875,49.875   length 51.937125121   arrowhead 3   text height 3.5".to_string(),
            tied("2 (circle)"),
            format!("{list_asked} 22.625,13.875"),
            "object 4 of 4: leader \"CORNER\"   arrow at 0,30   then to 15.125,13.875   length 22.108397726   arrowhead 3   text height 3.5".to_string(),
            tied("1 (polyline)"),
            list_asked.to_string(),
            "Command: leader".to_string(),
            format!("{arrow_asked} 0.375,-20.125"),
            "Object 1 (polyline): the arrow is on it at 0,-20.125.".to_string(),
        ]
    );
    // The picture, 4 pixels a unit with 0,0 at 640,306. leader is asking for the next
    // point of the third, with the mouse at 760,440: the leader from 640,386 to there is
    // dashed in the colour of the rubber band, and nothing else is.
    assert_eq!(png_size(&shot), (1280, 800));
    let shown = tints(&shot, "130x64+636+380")[1];
    assert!((40..=250).contains(&shown), "{shown} pixels of the leader a click would make");
    // (clear of the plate, which is marked, and whose colour smoothed into the white of
    // a leader that crosses it counts as neither)
    let elsewhere = ["1280x175+0+0", "150x612+0+0", "620x180+650+192", "1280x90+0+515"];
    assert_eq!(elsewhere.iter().map(|part| tints(&shot, part)[1]).sum::<u32>(), 0);
    // the plate its arrow is on is marked, all round
    let marked = blues(&shot, "490x330+155+181");
    assert!(marked > 1500, "{marked} pixels of the plate marked");
    // the first leader went with the bore: its note is at -28.875,49.875 now, from 524
    // on rows 100 to 113, and nothing of it is where it was drawn, 60 further left and 40 lower
    let note = tints(&shot, "100x18+522+98")[0];
    assert!(note > 150, "{note} pixels of the note of the first leader");
    assert_eq!(tints(&shot, "80x18+480+138")[0], 0);
    // the second stayed with the corner of the plate: its note is beside 15.125,13.875
    let corner = tints(&shot, "90x18+702+242")[0];
    assert!(corner > 120, "{corner} pixels of the note of the second leader");
}

#[test]
fn a_leader_is_drawn_and_its_hole_moved_with_the_real_mouse() {
    let dir = out_dir("drive-leader");
    let run = in_xvfb(&["sh", "tests/drive_leader.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let expected = [
        "Command: zoom w 0,0 250,128",
        "Command: rectangle 20,20 120,100",
        "Command: circle 70,60 15",
        "Command: leader",
        "leader - click the shape the arrow is to point at (or type a point on it): 81.625,71.375",
        "Object 2 (circle): the arrow is on it at 80.72125754100163,70.49069286270053.",
        "leader - the next point of the line (or undo): 110.125,112.875",
        "leader - one more point, or Enter to write the note here (or note, undo): 125.125,112.875",
        "leader - the note: \u{f8}30 THRU",
        "Leader \"\u{d8}30 THRU\" from 80.72125754100163,70.49069286270053 on object 2 (circle) to 110.125,112.875 and 125.125,112.875, arrowhead 3, note 3.5 high: object 3.",
        "Object 2 (circle) selected; 1 in the selection.",
        "Command: move",
        "1 object selected.",
        "move - base point: 175.125,27.875",
        "move - second point: 185.125,17.875",
        "Moved 1 object by 10,-10.",
        "Selection cleared.",
        "Command: list last",
        "object 3 of 3: leader \"\u{d8}30 THRU\"   arrow at 90.72125754100163,60.49069286270053   then to 120.125,102.875 and 135.125,102.875   length 66.584974189   arrowhead 3   text height 3.5",
        "  its arrow is on object 2 (circle): moved or changed, that takes the leader and its note along",
        "list - click an object (or type last, or a point on one):",
        "Command: quit",
    ];
    assert_eq!(history.lines().collect::<Vec<_>>(), expected);
    let [hover, placing, typing, done, moved] = ["hover.png", "placing.png", "typing.png", "done.png", "moved.png"].map(|name| dir.join(name));
    for picture in [&hover, &placing, &typing, &done, &moved] {
        assert_eq!(png_size(picture), (1000, 700));
    }
    // 4 pixels a unit with 0,0 at the bottom left of the drawing area, which is 512 high:
    // the hole is 60 pixels in radius about 280,272. With the mouse beside it and nothing
    // clicked it is marked as the shape the arrow would be on, and nothing is shown yet.
    let hole = "140x140+210+202";
    let marked = blues(&hover, hole);
    assert!(marked > 300, "{marked} pixels of the hole marked");
    assert_eq!(tints(&hover, "1000x512+0+0")[1], 0);
    // Clicked, the leader from the hole to the mouse, at 440,60, is in the colour of the
    // rubber band, dashed, and the hole stays marked.
    let shown = tints(&placing, "125x180+320+55")[1];
    assert!((60..=400).contains(&shown), "{shown} pixels of the leader to the mouse");
    assert!(blues(&placing, hole) > 300);
    // While the note is typed it is shown at the end of the leader, from 504 on rows 53
    // to 67, with the mouse far off; the leader has its level stretch on row 60 now.
    let typed = tints(&typing, "110x24+500+48")[1];
    assert!(typed > 60, "{typed} pixels of the note as it is typed");
    assert!(tints(&typing, "60x5+440+58")[1] > 15);
    // Entered, it is drawn whole and nothing is shown or marked any more.
    assert_eq!((tints(&done, "1000x512+0+0")[1], blues(&done, hole)), (0, 0));
    let note = tints(&done, "110x24+500+48")[0];
    assert!(note > 150, "{note} pixels of the note");
    assert!(tints(&done, "60x5+440+58")[0] > 50);
    // The hole moved 40 pixels right and 40 down: the leader and its note are 40 right
    // and 40 down too, and nothing of them is left where they were.
    assert_eq!(tints(&moved, "110x24+500+48")[0] + tints(&moved, "60x5+440+58")[0], 0);
    let there = tints(&moved, "110x24+540+88")[0];
    assert!(there.abs_diff(note) < 30, "{there} pixels of the note after, {note} before");
    assert!(tints(&moved, "60x5+480+98")[0] > 50);
}

#[test]
fn a_leader_that_cannot_be_drawn_and_one_that_is_cut_are_refused_with_the_reason() {
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/leader-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/leader-refused.cmd:")).collect();
    let no_second = "A leader needs a second point: the arrow point alone gives no line to draw and no place for the note.";
    let cannot = |line: u32, done: &str| {
        format!(
            "examples/leader-refused.cmd:{line}: Object 4 is a leader and cannot be {done}: it is a line drawn from its arrow to its note, and follows the shape the arrow is on. \
             It can be moved, copied, rotated and scaled, and textedit changes its note. Nothing changed."
        )
    };
    assert_eq!(
        reported,
        [
            format!("examples/leader-refused.cmd:18: {no_second} Give the next point, or press Esc to leave the command. Nothing is drawn yet."),
            format!("examples/leader-refused.cmd:19: {no_second} Give the next point first."),
            "examples/leader-refused.cmd:21: That point has been given already; pick a different one.".to_string(),
            "examples/leader-refused.cmd:25: A leader needs a note: a line with an arrow and nothing written at its end says nothing. Type the note, or press Esc to leave the command. Nothing is drawn yet."
                .to_string(),
            "examples/leader-refused.cmd:27: \"\u{e9}\" cannot be written: the font of the drawing has the letters A to Z and a to z, the digits, the signs of a keyboard, \
             and \u{b0} \u{d8} \u{b1} (also typed %%d %%c %%p). Nothing is drawn yet: type the note again."
                .to_string(),
            "examples/leader-refused.cmd:31: \"here\" is not a shape. Click a line, an arc, a circle or a polyline, or type a point on it such as 10,20.".to_string(),
            "examples/leader-refused.cmd:33: \"there\" is not a point. Type 10,20 or @5,0 or @50<30, or click; undo takes the arrow point back.".to_string(),
            "examples/leader-refused.cmd:36: There is no point of the leader to take back yet.".to_string(),
            cannot(41, "offset"),
            cannot(43, "broken"),
            cannot(45, "filleted"),
            cannot(47, "chamfered"),
            "examples/leader-refused.cmd:50: Object 4 (leader) cannot be trimmed: trim cuts lines, arcs and circles. Nothing changed.".to_string(),
            "examples/leader-refused.cmd:53: Object 4 (leader) cannot be extended: extend carries on lines and arcs. Nothing changed.".to_string(),
            "examples/leader-refused.cmd:57: Object 4 (leader) is one piece already; explode takes polylines and inserted blocks apart. Nothing changed.".to_string(),
            "examples/leader-refused.cmd:61: Object 4 (leader) points at a shape and is not measured itself. Point at a line, an arc or a side of a polyline.".to_string(),
            "examples/leader-refused.cmd:63: Object 4 (leader) points at a shape and has no radius of its own. Point at a circle, an arc or an arc side of a polyline.".to_string(),
            "examples/leader-refused.cmd:65: Object 4 (leader) points at a shape and is not measured itself. Point at a line or a straight side of a polyline.".to_string(),
            "examples/leader-refused.cmd:70: The note of object 4 reads \"HOLE 10\" already. Nothing changed.".to_string(),
        ]
    );
}

/// The lines of a drawing file that begin an object.
fn objects_in(file: &str) -> usize {
    file.lines().filter(|line| line.starts_with("object ")).count()
}

/// The names of the files in a directory, in order.
fn files_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn save_writes_the_drawing_as_it_stands_and_the_same_at_any_window_size() {
    let dir = out_dir("save");
    let mut saved = Vec::new();
    for (size, sub) in [("1280x800", "large"), ("640x480", "small")] {
        let to = dir.join(sub);
        std::fs::create_dir(&to).unwrap();
        let to = to.display().to_string();
        let script = dir.join(format!("{sub}.cmd"));
        // The bracket with its hatch, its dimensions and its leader, saved, saved again over
        // itself, and saved under another name once the hole has been moved.
        std::fs::write(&script, format!("save {to}/bracket\nsave {to}/bracket.mcad\nselect 46,4\nmove 0,0 @-12,0\nselect none\nsave {to}/moved\n")).unwrap();
        let run = in_xvfb(&["timeout", "60", MINICAD, "--size", size, "--script", "examples/leader.cmd", "--script", script.to_str().unwrap()]);
        let history = text(&run.stdout);
        assert!(run.status.success(), "{history}");
        let said: Vec<&str> = history.lines().filter(|line| line.starts_with("Saved ")).collect();
        assert_eq!(
            said,
            [
                format!("Saved {to}/bracket.mcad (11 objects)"),
                format!("Saved {to}/bracket.mcad (11 objects), in place of the file that was there"),
                format!("Saved {to}/moved.mcad (11 objects)"),
            ],
            "{history}"
        );
        // nothing is left beside the two files: what a save writes to first has taken the name
        assert_eq!(files_in(std::path::Path::new(&to)), ["bracket.mcad", "moved.mcad"]);
        let read = |name: &str| std::fs::read_to_string(format!("{to}/{name}")).unwrap();
        saved.push((read("bracket.mcad"), read("moved.mcad")));
    }
    // typed, the bracket is the same drawing at any size of window, to the last digit of its file
    assert_eq!(saved[0], saved[1]);
    let (bracket, moved) = &saved[0];
    for file in [bracket, moved] {
        assert!(file.starts_with("minicad drawing 1\nltscale 1\nlayer \"0\" color #f0f0f0 weight 0.25 type continuous on thawed unlocked\n"), "{file}");
        assert!(file.ends_with("\nend 11\n"), "{file}");
        assert_eq!(objects_in(file), 11, "{file}");
        for layer in ["DIMS", "TEXT", "HATCH"] {
            assert!(file.contains(&format!("\nlayer \"{layer}\" color #")), "{file}");
        }
    }
    // the hole, the hatch tied to it and the leader with its arrow on it, before the move and after
    for (file, x, tip) in [(bracket, 46, "48.82842712474619,-2.8284271247461903 58,-12 62,-12"), (moved, 34, "36.82842712474619,-2.8284271247461903 46,-12 50,-12")] {
        assert!(file.contains(&format!("\nobject 1 layer 0\n  circle {x},0 4\n")), "{file}");
        assert!(file.contains(&format!("\n  was 1 circle {x},0 4\n")), "{file}");
        assert!(file.contains(&format!("\n  leader {tip} style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal \"\u{d8}8 THRU 2 PLACES\"\n  settled same\n  grip 1 0 0.875 circle {x},0 4\n")), "{file}");
    }
    assert_ne!(bracket, moved);
}

/// The chart of `examples/dxf.cmd`, saved as a DXF by the program in a real
/// window: the file is `docs/dxf.dxf`, the one kept to be tried in other
/// programs, to the byte and at either size of window, and the history says
/// what is not in it.
#[test]
fn the_chart_is_saved_as_the_dxf_kept_in_docs_at_any_window_size() {
    let dir = out_dir("save-dxf");
    let kept = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/dxf.dxf")).unwrap();
    for (size, sub) in [("1280x800", "large"), ("640x480", "small")] {
        let to = dir.join(sub);
        std::fs::create_dir(&to).unwrap();
        let to = to.display().to_string();
        let script = dir.join(format!("{sub}.cmd"));
        std::fs::write(&script, format!("save {to}/chart.dxf\nsave {to}/chart.dxf\nopen {to}/chart.dxf\n")).unwrap();
        let run = in_xvfb(&["timeout", "60", MINICAD, "--size", size, "--script", "examples/dxf.cmd", "--script", script.to_str().unwrap()]);
        let history = text(&run.stdout);
        // the open at the end is refused, and nothing before it
        assert_eq!(run.status.code(), Some(1), "{history}");
        let name = script.display().to_string();
        let said: Vec<&str> = history.lines().filter(|line| line.starts_with("Saved ") || line.starts_with("Not in ") || line.starts_with(&name) || line.contains("is not")).collect();
        let losses = "Not in the DXF: 1 dimension (dimensions, hatches, leaders and inserted blocks are not written yet); lineweights; the line type scale 1 object has of its own. 2 texts of several lines are written as a text for each line. 1 colour is written as the nearest of the 255 a DXF of this kind has.";
        assert_eq!(
            said,
            [
                format!("Saved {to}/chart.dxf as DXF (30 of 31 objects)"),
                losses.to_string(),
                format!("Saved {to}/chart.dxf as DXF (30 of 31 objects), in place of the file that was there"),
                losses.to_string(),
                format!("{name}:3: \"{to}/chart.dxf\" is a DXF file by its name, and open reads minicad's own format, .mcad: DXF is written, by save, but not read yet."),
            ],
            "{history}"
        );
        assert_eq!(files_in(std::path::Path::new(&to)), ["chart.dxf"]);
        let written = std::fs::read_to_string(format!("{to}/chart.dxf")).unwrap();
        assert!(written == kept, "{size}: the file is not docs/dxf.dxf");
    }
}

#[test]
fn a_save_that_cannot_be_written_says_why_and_takes_the_quit_after_it_with_it() {
    let dir = out_dir("save-refused");
    let to = dir.display().to_string();
    let script = dir.join("refused.cmd");
    // a folder has the name the third save wants
    std::fs::create_dir(dir.join("taken.mcad")).unwrap();
    std::fs::write(
        &script,
        format!(
            "line 0,0 10,0\nsave {to}/kept\nline 0,5 10,5\nsave {to}/none/x quit\nsave {to}/taken\nsave {to}/plate.png\n!esc\nsave {to}/after\n"
        ),
    )
    .unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", script.to_str().unwrap()]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let name = script.display().to_string();
    let reported: Vec<&str> = output.lines().filter(|line| line.starts_with(&name)).collect();
    assert_eq!(reported.len(), 3, "{output}");
    let not_saved = "Nothing is saved, and a file of that name is as it was.";
    assert_eq!(reported[0], format!("{name}:4: Cannot save {to}/none/x.mcad: No such file or directory (os error 2). {not_saved}"));
    assert!(reported[1].starts_with(&format!("{name}:5: Cannot save {to}/taken.mcad: ")) && reported[1].ends_with(not_saved), "{output}");
    assert_eq!(
        reported[2],
        format!("{name}:6: \"{to}/plate.png\" would not be a picture: save writes the drawing itself, as .mcad or as .dxf. For a picture of the window, type snapshot.")
    );
    // it did not quit: the script went on to its last line, which saved both lines
    assert_eq!(output.lines().last(), Some(format!("Saved {to}/after.mcad (2 objects)").as_str()), "{output}");
    assert!(output.contains(&format!("Saved {to}/kept.mcad (1 object)\n")), "{output}");
    // the file saved before is as it was, the folder is still a folder, and nothing else is left
    assert_eq!(files_in(&dir), ["after.mcad", "kept.mcad", "refused.cmd", "taken.mcad"]);
    assert!(dir.join("taken.mcad").is_dir());
    let kept = std::fs::read_to_string(dir.join("kept.mcad")).unwrap();
    assert!(kept.ends_with("object 0 layer 0\n  line 0,0 10,0\nend 1\n"), "{kept}");
    let after = std::fs::read_to_string(dir.join("after.mcad")).unwrap();
    assert!(after.ends_with("object 0 layer 0\n  line 0,0 10,0\nobject 1 layer 0\n  line 0,5 10,5\nend 2\n"), "{after}");
}

#[test]
fn a_drawing_is_saved_opened_and_refused_from_the_keyboard() {
    let dir = out_dir("drive-save");
    let to = dir.display().to_string();
    let run = in_xvfb(&["sh", "tests/drive_save.sh", MINICAD, &to]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let from: Vec<&str> = history.lines().skip_while(|line| !line.starts_with("Command: save")).collect();
    let expected = [
        format!("Command: save {to}/plate"),
        format!("Saved {to}/plate.mcad (1 object)"),
        // the save that fails takes the quit after it with it, and goes on asking for a name
        format!("Command: save {to}/none/plate quit"),
        format!("Cannot save {to}/none/plate.mcad: No such file or directory (os error 2). Nothing is saved, and a file of that name is as it was."),
        "save - name of the drawing file (.mcad, or .dxf for other programs): circle 100,60 20".to_string(),
        format!("Command: save {to}/plate.mcad"),
        format!("Saved {to}/plate.mcad (2 objects), in place of the file that was there"),
        // a file that is not there, then the command typed again in full with one that is
        format!("Command: open {to}/missing"),
        format!("Cannot open {to}/missing.mcad: No such file or directory (os error 2). Nothing changed."),
        format!("open - name of the drawing file (.mcad): open {to}/first"),
        format!("Opened {to}/first.mcad (1 object), in place of the 2 objects that were drawn"),
        "Command: list last".to_string(),
        "object 1 of 1: line from 20.625,20.375 to 139.625,109.375   length 148.600134589   angle 36.792783588\u{b0}   delta 119,89".to_string(),
        "list - click an object (or type last, or a point on one):".to_string(),
        "Command: quit".to_string(),
    ];
    assert_eq!(from, expected, "{history}");
    // The line is where the two clicks put it, in the file of the first save and of the second.
    let first = std::fs::read_to_string(dir.join("first.mcad")).unwrap();
    assert!(first.ends_with("next object 1\nfollowed 1\nobject 0 layer 0\n  line 20.625,20.375 139.625,109.375\nend 1\n"), "{first}");
    let plate = std::fs::read_to_string(dir.join("plate.mcad")).unwrap();
    assert!(plate.ends_with("object 0 layer 0\n  line 20.625,20.375 139.625,109.375\nobject 1 layer 0\n  circle 100,60 20\nend 2\n"), "{plate}");
    assert_eq!(files_in(&dir), ["first.mcad", "history.txt", "opened.png", "plate.mcad", "saved.png"]);
    // On the screen (4 pixels a unit until the file is opened): the circle is there after
    // the second save, 160 pixels across, and gone once the first file is opened; the line,
    // which ended 74 rows down, is seen whole then and reaches up into the top 60 rows.
    let (saved, opened) = (dir.join("saved.png"), dir.join("opened.png"));
    let white = |picture: &std::path::Path, part: &str| tints(picture, part)[0];
    let circle = white(&saved, "170x170+315+187") - white(&saved, "100x100+350+222");
    assert!(circle > 400, "{circle} pixels of the circle");
    assert_eq!(white(&saved, "1000x60+0+0"), 0);
    let top = white(&opened, "1000x60+0+0");
    assert!(top > 20, "{top} pixels of the line in the top rows");
    let (with, without) = (white(&saved, "1000x512+0+0"), white(&opened, "1000x512+0+0"));
    assert!(with > without + 200, "{with} pixels with the circle, {without} without");
}

#[test]
fn a_saved_drawing_is_opened_by_another_run_as_it_was_to_the_byte_and_the_pixel() {
    let dir = out_dir("open");
    let to = dir.display().to_string();
    let (saving, opening) = (dir.join("saving.cmd"), dir.join("opening.cmd"));
    let (was, now) = (dir.join("was.png"), dir.join("now.png"));
    // The bracket with its layers, text, dimensions, hatch and leader, saved and then seen whole.
    std::fs::write(&saving, format!("save {to}/bracket\nzoom extents\n")).unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/leader.cmd", "--script", saving.to_str().unwrap(), "--shot", was.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    // Another run of the program, which has drawn nothing: it opens the file, saves what it
    // has under another name, and then does to it what examples/leader-moved.cmd does.
    std::fs::write(&opening, format!("open {to}/bracket\nsave {to}/again\nsnapshot {}\n", now.display())).unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", opening.to_str().unwrap(), "--script", "examples/leader-moved.cmd"]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let lines: Vec<&str> = history.lines().collect();
    assert_eq!(lines[..4], [format!("Command: open {to}/bracket"), format!("Opened {to}/bracket.mcad (11 objects)"), format!("Command: save {to}/again"), format!("Saved {to}/again.mcad (11 objects)")]);
    // the same file, byte for byte
    let (bracket, again) = (std::fs::read(dir.join("bracket.mcad")).unwrap(), std::fs::read(dir.join("again.mcad")).unwrap());
    assert!(bracket.len() > 2500 && bracket == again);
    // the same picture: the drawing area and the layer panel beside it, pixel for pixel,
    // seen whole without being asked
    assert_eq!(drawing_area_difference(&was, &now, 1280, 612), "0", "the opened drawing is not drawn as the saved one was");
    assert!(greens(&now, "1280x612+0+0") > 500 && tints(&now, "1280x612+0+0")[0] > 3000, "the picture is not blank");
    // and it goes on as the bracket itself does: the hole moved takes the leader and
    // the hatch with it, and what the script lists is what it lists after examples/leader.cmd
    let straight = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/leader.cmd", "--script", "examples/leader-moved.cmd"]);
    let straight = text(&straight.stdout);
    let listed = |history: &str| history.lines().skip_while(|line| *line != "Command: select 46,4").map(str::to_string).collect::<Vec<_>>();
    assert!(listed(&history).len() > 8 && listed(&history).iter().any(|line| line.contains("leader \"\u{d8}8 THRU 2 PLACES\"   arrow at 36.82842712474619,-2.8284271247461903")), "{history}");
    assert_eq!(listed(&history), listed(&straight));
}

#[test]
fn a_broken_file_is_refused_by_its_line_and_the_window_is_as_it_was() {
    let dir = out_dir("open-refused");
    let to = dir.display().to_string();
    let (saving, opening) = (dir.join("saving.cmd"), dir.join("opening.cmd"));
    let (before, after) = (dir.join("before.png"), dir.join("after.png"));
    std::fs::write(&saving, format!("save {to}/plate\n")).unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/plate.cmd", "--script", saving.to_str().unwrap(), "--shot", before.to_str().unwrap()]);
    assert!(run.status.success(), "{}", text(&run.stdout));
    let good = std::fs::read_to_string(dir.join("plate.mcad")).unwrap();
    let circle = good.find("  circle ").expect("the plate has a circle");
    let line_of_circle = good[..circle].lines().count() + 1;
    // cut off in the middle of its first circle; with that circle's first word misspelt;
    // with its last line gone; with a version this program does not know; and not a drawing
    std::fs::write(dir.join("cut.mcad"), &good[..circle + 9]).unwrap();
    std::fs::write(dir.join("word.mcad"), good.replacen("  circle ", "  circel ", 1)).unwrap();
    std::fs::write(dir.join("short.mcad"), &good[..good.rfind("end ").unwrap()]).unwrap();
    std::fs::write(dir.join("later.mcad"), good.replacen("minicad drawing 1", "minicad drawing 3", 1)).unwrap();
    std::fs::write(dir.join("script.mcad"), std::fs::read_to_string("examples/plate.cmd").unwrap()).unwrap();
    std::fs::write(
        &opening,
        format!("open {to}/cut\nopen {to}/word quit\nopen {to}/short\nopen {to}/later\nopen {to}/script\nopen {to}/nothing\nopen {to}/plate.dxf\n!esc\n"),
    )
    .unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/plate.cmd", "--script", opening.to_str().unwrap(), "--shot", after.to_str().unwrap()]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let name = opening.display().to_string();
    let reported: Vec<&str> = output.lines().filter(|line| line.starts_with(&name)).collect();
    let last = good.lines().count();
    assert_eq!(
        reported,
        [
            format!("{name}:1: Cannot open {to}/cut.mcad: line {line_of_circle}: the line ends where the centre should be. Nothing changed."),
            format!(
                "{name}:2: Cannot open {to}/word.mcad: line {line_of_circle}: \"circel\" is no kind of object: the kinds are line, circle, arc, polyline, dimension, radial, angular, text, hatch, leader, insert. Nothing changed."
            ),
            format!("{name}:3: Cannot open {to}/short.mcad: line {}: the file stops here, before its last line, \"end\" and the number of its objects: it was cut short. Nothing changed.", last - 1),
            format!("{name}:4: Cannot open {to}/later.mcad: line 1: this is a drawing in format 3, written by a later minicad; this one reads formats 1 and 2. Nothing changed."),
            format!("{name}:5: Cannot open {to}/script.mcad: line 1: the file does not begin with \"minicad drawing 1\" or \"minicad drawing 2\": it is not a minicad drawing. Nothing changed."),
            format!("{name}:6: Cannot open {to}/nothing.mcad: No such file or directory (os error 2). Nothing changed."),
            format!("{name}:7: \"{to}/plate.dxf\" is a DXF file by its name, and open reads minicad's own format, .mcad: DXF is written, by save, but not read yet."),
        ],
        "{output}"
    );
    // the window is as the plate script left it, to the pixel, and the files are as they were
    assert_eq!(drawing_area_difference(&before, &after, 1280, 612), "0", "something on the screen changed");
    assert_eq!(std::fs::read_to_string(dir.join("plate.mcad")).unwrap(), good);
}

/// `examples/block.cmd` in a real window: the two blocks it makes are in
/// the file `save` writes, the same to the byte at either size of window,
/// and another run of the program opens that file with its blocks and
/// saves it again as it was. `examples/block-refused.cmd` after it is
/// refused seven times, each with its line.
#[test]
fn blocks_are_made_saved_and_opened_again_in_the_window() {
    let dir = out_dir("blocks");
    let mut saved = Vec::new();
    for (size, sub) in [("1280x800", "large"), ("640x480", "small")] {
        let to = dir.join(sub);
        std::fs::create_dir(&to).unwrap();
        let to = to.display().to_string();
        let script = dir.join(format!("{sub}.cmd"));
        std::fs::write(&script, format!("save {to}/blocks\n")).unwrap();
        let run = in_xvfb(&["timeout", "60", MINICAD, "--size", size, "--script", "examples/block.cmd", "--script", script.to_str().unwrap()]);
        let history = text(&run.stdout);
        assert!(run.status.success(), "{history}");
        let said: Vec<&str> = history.lines().filter(|line| line.starts_with("Block ") || line.starts_with("Saved ")).collect();
        assert_eq!(
            said,
            [
                "Block M6-NUT: 2 objects (1 polyline and 1 circle), base point 0,0. They stay in the drawing as they are. The drawing has 1 block.".to_string(),
                "Block SLOT-30x10: 2 objects (1 polyline and 1 text), base point 40,0. They stay in the drawing as they are. The drawing has 2 blocks.".to_string(),
                format!("Saved {to}/blocks.mcad (4 objects and 2 blocks)"),
            ],
            "{history}"
        );
        saved.push(std::fs::read_to_string(format!("{to}/blocks.mcad")).unwrap());
    }
    assert_eq!(saved[0], saved[1]);
    let file = &saved[0];
    assert_eq!(objects_in(file), 4, "{file}");
    // a file with blocks says it is format 2, which a minicad from before them refuses as later
    assert!(file.starts_with("minicad drawing 2\nltscale 1\n"), "{file}");
    // the blocks stand between what is said of the whole drawing and its objects; the nut
    // in its block is where it was drawn, and in the drawing 40 further up
    let nut = file.find("\nblock \"M6-NUT\" 0,0\n  part layer 0 polyline closed 10,0 ").expect("the nut is in the file");
    let slot = file.find("\nblock \"SLOT-30x10\" 40,0\n  part layer 0 polyline closed 30,-5 50,-5,1 50,5 30,5,1\n  part layer 0 text left 30,8 3.5 0 \"SLOT 30x10\"\n").expect("the slot is in the file");
    let objects = file.find("\n  polyline closed 10,40 ").expect("the objects are in the file");
    assert!(file.find("\nfollowed ").unwrap() < nut && nut < slot && slot < objects, "{file}");
    assert!(file.contains("\n  part layer 0 circle 0,0 3\n") && file.contains("\n  circle 0,40 3\n"), "{file}");

    // opened by another run, and saved again at once
    let to = dir.display().to_string();
    let again = dir.join("again.cmd");
    std::fs::write(&again, format!("open {to}/large/blocks\nsave {to}/again\n")).unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", again.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    assert!(history.lines().any(|line| line == format!("Opened {to}/large/blocks.mcad (4 objects and 2 blocks)")), "{history}");
    assert_eq!(&std::fs::read_to_string(dir.join("again.mcad")).unwrap(), file);

    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/block.cmd", "--script", "examples/block-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/block-refused.cmd:")).collect();
    assert_eq!(
        reported,
        [
            "examples/block-refused.cmd:9: There is a block M6-NUT already, of 2 objects. Give another name: a block cannot be made again or deleted yet.",
            "examples/block-refused.cmd:11: The name of a block is made of letters, digits, - _ and . only; \"M6/NUT\" has \"/\" in it.",
            "examples/block-refused.cmd:13: \"THE-NUT-THAT-GOES-ON-THE-BOLT-OF-THE-PLATE\" has 42 characters; the name of a block has at most 31.",
            "examples/block-refused.cmd:15: The name of a block is made of letters, digits, - _ and . only; \"0,0\" has \",\" in it.",
            "examples/block-refused.cmd:17: \"here\" is not a point. Type 10,20 or @5,0 or @50<30, or click.",
            "examples/block-refused.cmd:20: \"NUT\" does not select anything. Click or drag, or type w or c and two corners, a point on an object, all, last or none.",
            "examples/block-refused.cmd:33: Layer HOLES has 1 object of the block HOLE-8 on it, and a block cannot be changed or deleted yet, so the layer cannot be deleted.",
        ],
        "{output}"
    );
}

/// `examples/insert.cmd` in a real window: the nut is put on the plate
/// five times and drawn there in the colour of its own layer; the file
/// `save` writes has each as a line with the name of the block and its
/// point, the same to the byte at either size of window, and another run
/// of the program opens it and saves it again as it was.
/// `examples/insert-refused.cmd` after it is refused nine times, each
/// with its line.
#[test]
fn a_block_is_inserted_saved_and_opened_again_in_the_window() {
    let dir = out_dir("inserts");
    let shot = dir.join("insert.png");
    let mut saved = Vec::new();
    for (size, sub) in [("1280x800", "large"), ("640x480", "small")] {
        let to = dir.join(sub);
        std::fs::create_dir(&to).unwrap();
        let to = to.display().to_string();
        let script = dir.join(format!("{sub}.cmd"));
        std::fs::write(&script, format!("save {to}/nuts\n")).unwrap();
        let picture = dir.join(format!("{sub}.png"));
        let run = in_xvfb(&["timeout", "60", MINICAD, "--size", size, "--script", "examples/insert.cmd", "--script", script.to_str().unwrap(), "--shot", picture.to_str().unwrap()]);
        let history = text(&run.stdout);
        assert!(run.status.success(), "{history}");
        let said: Vec<&str> = history.lines().filter(|line| line.starts_with("Block M6-NUT inserted") || (line.starts_with("Saved ") && line.ends_with(".mcad (11 objects and 1 block)"))).collect();
        let put = |at: &str, object: usize, times: &str| {
            format!("Block M6-NUT inserted with its base point 0,0 on {at}: it is object {object} of {object}, one object of 2 parts, on layer 0. The drawing has the block in it {times}.")
        };
        let turned = |at: &str, how: &str, object: usize, times: &str| put(&format!("{at}, turned {how} about that point"), object, times);
        assert_eq!(
            said,
            [
                put("55,25", 5, "once"),
                turned("145,25", "90\u{b0} counterclockwise", 6, "2 times"),
                turned("145,-25", "180\u{b0} counterclockwise", 7, "3 times"),
                turned("55,-25", "90\u{b0} clockwise", 8, "4 times"),
                put("100.1,0.3", 9, "5 times"),
                format!("Saved {to}/nuts.mcad (11 objects and 1 block)"),
            ],
            "{history}"
        );
        assert!(history.lines().any(|line| line == "  cen at 55,25"), "{history}");
        saved.push(std::fs::read_to_string(format!("{to}/nuts.mcad")).unwrap());
        if sub == "large" {
            std::fs::rename(&picture, &shot).unwrap();
        }
    }
    assert_eq!(saved[0], saved[1]);
    let file = &saved[0];
    assert_eq!(objects_in(file), 11, "{file}");
    // the file has blocks, so it says format 2; the block comes before the objects, and each
    // insert is the name of the block and the point it is on
    assert!(file.starts_with("minicad drawing 2\nltscale 1\n"), "{file}");
    let block = file.find("\nblock \"M6-NUT\" 0,0\n  part layer 1 polyline closed 8,0 ").expect("the block is in the file");
    let inserts: Vec<&str> = file.lines().filter(|line| line.starts_with("  insert ")).collect();
    assert_eq!(
        inserts,
        ["  insert \"M6-NUT\" 55,25", "  insert \"M6-NUT\" 145,25 turned 90", "  insert \"M6-NUT\" 145,-25 turned 180", "  insert \"M6-NUT\" 55,-25 turned -90", "  insert \"M6-NUT\" 100,0"]
    );
    assert!(block < file.find("\n  insert ").unwrap(), "{file}");
    // the nut on 145,25 is drawn in the yellow of the layer NUTS, though the insert is on
    // layer 0; between the nuts there is none of it
    assert_eq!(png_size(&shot), (1280, 800));
    assert!(pixels_of(&shot, "100x90+760+135", "#FFE04A") > 100);
    assert_eq!(pixels_of(&shot, "60x60+680+380", "#FFE04A"), 0);

    // opened by another run, and saved again at once
    let to = dir.display().to_string();
    let again = dir.join("again.cmd");
    std::fs::write(&again, format!("open {to}/large/nuts\nsave {to}/again\n")).unwrap();
    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", again.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    assert!(history.lines().any(|line| line == format!("Opened {to}/large/nuts.mcad (11 objects and 1 block)")), "{history}");
    assert_eq!(&std::fs::read_to_string(dir.join("again.mcad")).unwrap(), file);

    let run = in_xvfb(&["timeout", "60", MINICAD, "--script", "examples/insert.cmd", "--script", "examples/insert-refused.cmd"]);
    let output = text(&run.stdout);
    assert_eq!(run.status.code(), Some(1), "{output}");
    let reported: Vec<&str> = output.lines().filter(|l| l.starts_with("examples/insert-refused.cmd:")).collect();
    let whole = "it is its block, whole, put at a point. It can be moved, copied and deleted, and explode makes objects of its parts. Nothing changed.";
    let leave = "Leave inserted blocks out of the selection, or explode them first. Nothing changed.";
    assert_eq!(
        reported,
        [
            "examples/insert-refused.cmd:9: There is no block NUT. The drawing has the block M6-NUT.".to_string(),
            "examples/insert-refused.cmd:14: \"here\" is not a point. Type 10,20 or @5,0 or @50<30, or click.".to_string(),
            format!("examples/insert-refused.cmd:24: Object 8 is an inserted block, and an inserted block cannot be rotated yet. {leave}"),
            format!("examples/insert-refused.cmd:27: Object 8 is an inserted block, and an inserted block cannot be scaled yet. {leave}"),
            format!("examples/insert-refused.cmd:30: Object 8 is an inserted block, and an inserted block cannot be made part of a block yet. {leave}"),
            "examples/insert-refused.cmd:34: Object 8 is an inserted block, and an inserted block cannot be turned as it goes round yet. Type n to carry the copies round as they stand. Nothing changed.".to_string(),
            format!("examples/insert-refused.cmd:39: Object 8 is an inserted block and cannot be offset: {whole}"),
            format!("examples/insert-refused.cmd:41: Object 8 is an inserted block and cannot be broken: {whole}"),
            "examples/insert-refused.cmd:49: Object 8 (insert) is a block, and a dimension is not attached to a part of one. Give the two points themselves: a snap finds the ends and corners of its parts.".to_string(),
        ],
        "{output}"
    );
}

/// A block made and put into the drawing with a real mouse and real keys
/// (`tests/drive_insert.sh`): the rings and the tick above them chosen
/// with a box dragged round them and the base point clicked near their
/// centre; the block carried at the mouse, dashed, until a click near the
/// centre of a hole puts it on that centre, and Enter where the angle is
/// asked for leaves it as it was made; a click on nothing and a click
/// straight above that put another where the first click was, a quarter
/// of the way round, shown so before the second click; and a click on
/// one ring of an insert selects all of it and nothing else.
#[test]
fn a_block_is_made_and_inserted_with_the_mouse() {
    let dir = out_dir("insert-clicks");
    let run = in_xvfb(&["sh", "tests/drive_insert.sh", MINICAD, dir.to_str().unwrap()]);
    let history = text(&run.stdout);
    assert!(run.status.success(), "{history}");
    let to = dir.display();
    let expected = [
        "Command: block".to_string(),
        "Window 25.125,22.875 to 57.625,55.375: 3 objects inside, 3 added; 3 in the selection.".to_string(),
        "block - select objects: click, drag, or type w, c, all, last, r (Enter when done):".to_string(),
        "3 objects selected.".to_string(),
        "block - name of the block: RING".to_string(),
        "block - base point: cen 40,40".to_string(),
        "Block RING: 3 objects (2 circles and 1 line), base point 40,40. They stay in the drawing as they are. The drawing has 1 block.".to_string(),
        "Command: select none".to_string(),
        "Selection cleared.".to_string(),
        "select - click, drag, or type w, c, all, last, none, r to remove (Enter ends): insert".to_string(),
        "insert - name of the block: RING".to_string(),
        "insert - point to put the base point of the block on: cen 150,60".to_string(),
        "insert - angle in degrees, counterclockwise (or a point that way from the point it is on; Enter for 0):".to_string(),
        "Block RING inserted with its base point 40,40 on 150,60: it is object 5 of 5, one object of 3 parts, on layer 0. The drawing has the block in it once.".to_string(),
        "Command: insert ring".to_string(),
        "insert - point to put the base point of the block on: 200.125,90.375".to_string(),
        "insert - angle in degrees, counterclockwise (or a point that way from the point it is on; Enter for 0): 200.125,112.875".to_string(),
        "Block RING inserted with its base point 40,40 on 200.125,90.375, turned 90\u{b0} counterclockwise about that point: it is object 6 of 6, one object of 3 parts, on layer 0. The drawing has the block in it 2 times.".to_string(),
        "Command: select".to_string(),
        "Object 5 (insert) selected; 1 in the selection.".to_string(),
        format!("select - click, drag, or type w, c, all, last, none, r to remove (Enter ends): save {to}/rings"),
        format!("Saved {to}/rings.mcad (6 objects and 1 block)"),
        "Command: quit".to_string(),
    ];
    let from = history.lines().position(|line| line == "Command: block").expect("block was typed");
    assert_eq!(history.lines().skip(from).collect::<Vec<_>>(), expected, "{history}");
    let file = std::fs::read_to_string(dir.join("rings.mcad")).unwrap();
    assert!(file.contains("\nblock \"RING\" 40,40\n  part layer 0 circle 40,40 10\n  part layer 0 circle 40,40 6\n  part layer 0 line 40,50 40,55\n"), "{file}");
    assert!(file.ends_with("object 4 layer 0\n  insert \"RING\" 150,60\nobject 5 layer 0\n  insert \"RING\" 200.125,90.375 turned 90\nend 6\n"), "{file}");
    // before the click the two rings are at the mouse, dashed in the colour of what a click
    // would draw, and nowhere else: round the hole there is only the hole
    let carried = dir.join("carried.png");
    let at_mouse = tints(&carried, "100x100+350+150")[1];
    assert!((100..400).contains(&at_mouse), "{at_mouse} pixels of the block at the mouse");
    assert_eq!(tints(&carried, "100x100+550+222")[1], 0);
    // asked for the angle with the mouse straight above the point, the block is on the point,
    // dashed, a quarter of the way round: its tick, which was drawn above the rings, is to
    // their left, and nothing of it is to their right
    let turning = dir.join("turning.png");
    let rings = tints(&turning, "100x100+750+100")[1];
    assert!((100..500).contains(&rings), "{rings} pixels of the block on its point");
    let (tick, none) = (tints(&turning, "16x9+741+146")[1], tints(&turning, "16x9+844+146")[1]);
    assert!(tick >= 6 && none == 0, "{tick} pixels of the tick to the left, {none} to the right");
    // selected, both rings of the insert on the hole are lit, and the other insert is not
    let selected = dir.join("selected.png");
    let lit = pixels_of(&selected, "100x100+550+222", "#FF9838");
    assert!(lit > 300, "{lit} pixels of the selected insert");
    assert_eq!(pixels_of(&selected, "100x100+750+100", "#FF9838"), 0);
    assert!(pixels_of(&selected, "100x100+750+100", "#F0F0F0") > 0);
    // and that other one is in the drawing as it was shown: its tick to the left of its
    // rings, level with its point, and none above them, where it was drawn in the block
    let (left, above) = (tints(&selected, "16x9+741+146")[0], tints(&selected, "9x16+796+90")[0]);
    assert!(left >= 12 && above == 0, "{left} pixels of the tick to the left, {above} above");
}
