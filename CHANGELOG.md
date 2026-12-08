# Changelog

Newest first. Each entry names the commit that holds it. Work before the
first entry is in the git history (`git log`).

## 2026-12-08: list, and a command panel that wraps and scrolls (`7a27ad1`)

### Added

- `list` (`li`) prints the exact geometry of an object in the command panel
  and on standard output. Pick the object with a click, with `last`, or with
  a typed point on it such as `25,0`. It keeps asking until Enter, so several
  objects can be checked in a row.
  - Line: both ends, length, angle, delta.
  - Circle: centre, radius, diameter, circumference, area.
  - Arc: centre, radius, start and end angles, angle turned, length, both ends.
  - Polyline: each vertex with the side that leaves it (an arc side gives
    centre, radius, angles, direction, length and bulge), total length, and
    the area if it is closed.
- Numbers the drawing stores are printed in full, so `37.27500000000002` is
  not shown as `37.275`. Numbers worked out from them are rounded to 9
  decimals.
- A click picks the object whose outline is nearest the mouse, within 4
  pixels times the text scale (8 by default). The inside of a circle or
  closed polyline is empty space. A miss prints `Nothing there.` and is not
  counted as a mistake, so a script does not fail on it.
- While `list` is asking, the object under the mouse and the one listed last
  are drawn in blue.
- A closed polyline that crosses, touches or runs back along itself prints
  `area not given: the outline crosses or touches itself` instead of an area.
- The wheel over the command panel, PageUp and PageDown scroll the history.
  Arrowheads at the right edge of the panel show when there is more above or
  below. Anything newly printed brings the end back into view.
- `--script` can be given more than once; the files are played one after
  another in the same window.
- Script lines `!pageup` and `!pagedown`.
- `examples/list.cmd`, which checks the plate drawn by `examples/plate.cmd`,
  and its picture `docs/list.png`.
- `help` lists `list` and says how to scroll the panel.

### Changed

- The command panel shows six rows of history instead of three. At the
  default text size the drawing area is 66 pixels shorter.
- Because the drawing area is shorter, a new window shows a different part of
  the drawing. A script that clicks at window pixels (`!click X Y`) before
  setting the view lands on different world points than it did.
- Over the command panel the wheel now scrolls the history instead of
  zooming.
- `help` prints five lines instead of three.
- The pictures in `docs/` were made again for the taller panel.

### Fixed

- A history line longer than the window was cut off on screen. It now wraps
  onto more rows, at a space where it can, with the following rows set in.
- The comment describing a polyline's bulge said a positive bulge swells to
  the left of the way to the next vertex. It swells to the right; the code
  was already correct.

### Inside

- `src/listing.rs` (what `list` prints), `src/intersect.rs` (where lines,
  arcs and circles meet; whether an outline meets itself), `src/history.rs`
  (wrapping).
- `Entity::length`, `Entity::area`, `Entity::distance_to`, `Drawing::pick`.
- 167 unit tests and 6 real-window tests, up from 127 and 5.
