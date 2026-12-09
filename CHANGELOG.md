# Changelog

Newest first. Each entry names the commit that holds it. Work before the
first entry is in the git history (`git log`).

## 2026-12-08: selecting, move, copy and delete (not committed yet)

### Added

- Selecting with the left button at the empty prompt:
  - A click selects the object under the mouse (nearest outline within 8
    pixels). Each click adds one object.
  - A drag to the right draws a window, which takes the objects wholly
    inside it, its own edges included.
  - A drag to the left draws a crossing box, which takes every object any
    part of which is in it.
  - Shift with a click drops that object; Shift with a drag drops what the
    box takes.
  - Esc at the empty prompt, with nothing typed, lets go of the selection.
- The selection is drawn in orange, two pixels wide, and counted in the
  status bar (`9 objects (1 selected)`). A window is drawn with a solid blue
  edge, a crossing box with a dashed green one, each with its name at the
  mouse. The object a click would pick, and the objects a box would take if
  let go, are shown in the blue `list` uses.
- `select` (`sel`) selects from the keyboard and keeps asking until Enter:
  `w` or `c` and two corners, a point (the nearest object, however far
  away), `all`, `last`, `none`, and `r` to drop what is named next (`a` to
  add again). The same objects are taken at any zoom.
- `move` (`m`) and `copy` (`co`, `cp`): a base point, then a second point.
  Object snaps, snap words, grid snap, ortho, polar guides and typed lengths
  work for both points, from the base point. The selection is shown dashed
  where it would go.
  - A second point typed as a distance (`@150,0`, `@40<30`, a length along
    ortho or a guide) adds exactly that to every coordinate.
  - Any other second point puts the base point exactly on it.
  - A move keeps the objects selected; a copy keeps the originals selected
    and adds the copies at the end of the drawing.
- `delete` (`del`, `erase`) and the Delete key remove what is selected.
- With nothing selected, `move`, `copy` and `delete` first ask what to act
  on (click, drag, or type as in `select`), and go on at Enter.
- Script lines `!shiftclick X Y`, `!press X Y`, `!shiftpress X Y`,
  `!release X Y` and `!delete`.
- `examples/copy.cmd` (a plate selected by typed corners, copied 150 to the
  right and listed) and `examples/select-clicks.cmd` (selecting with the
  mouse, delete, a move along a polar guide, and a crossing box left half
  dragged) with the picture `docs/selecting.png`.

### Changed

- A left click at the empty prompt used to do nothing. It now selects, on
  release of the button. A `!click` in a script at the empty prompt selects
  too.
- At the empty prompt the object under the mouse is shown in blue, as it
  already was while `list` asked.
- Esc at the empty prompt with something typed only clears what is typed;
  pressed again it lets go of the selection.
- `help` prints six lines instead of five, so the line that asked for it
  scrolls out of the panel. The lines about the wheel, the middle button and
  PageUp gave way to the ones about selecting and editing.
- A script line that is not known now names the five new `!` lines in its
  message.

### Inside

- `src/select.rs`: `inside` and `touches` for a box, `in_box`, `nearest`,
  and `moved`, an entity taken from one point to another.
- `Commands` holds the selection (`selection()`), `pick_at` and `pick_box`
  for the mouse, and `carried`, the selection where a click would put it.
- `App` holds the left button while it is down (`selection_box`, `marked`).
  `Event::MouseDown` has a `shift` field and there is `Event::Delete`; the
  window reads Shift from `SDL_GetModState`.
- `Commands::start`, `enter` and `other_command_or` are given the drawing,
  since `delete` typed during another command acts at once.
- `Canvas::tint_rect` lays a colour thinly over a rectangle, for the inside
  of a selection box.
- `tests/drive_select.sh` selects, moves and deletes in the real window with
  `xdotool`.
- 264 unit tests and 12 real-window tests, up from 234 and 9.

### Not done, now listed in `FEATURES.md`

- Undo: a `delete`, `move` or `copy` cannot be taken back.
- `rotate`, `mirror` and `scale` of the selection.
- `list` using the selection, and `list` with a typed point taking the
  nearest object at any zoom.
- Keys to turn object snaps, grid snap, ortho and polar tracking on and off.

## 2026-12-08: object snaps, grid snap, ortho and polar tracking (not committed yet)

### Added

- Object snaps. While a drawing command asks for a point, a click near a
  point of an object already drawn gives that exact point instead of the one
  under the mouse:
  - `end`: an end of a line or arc, a vertex of a polyline.
  - `mid`: the middle of a line, an arc or a side of a polyline.
  - `cen`: the centre of a circle, an arc or an arc side of a polyline, by
    pointing at the centre or anywhere on the outline.
  - `int`: where two lines, arcs, circles or polyline sides meet.
  - `per`: where a line from the last point given meets the object squarely.
  - `tan`: where a line from the last point given touches a circle or arc.
  - `nea`: the point of the object nearest the mouse.
- A marker on the point a click would give, with a shape for each snap
  (square, triangle, circle, cross, square corner, circle under a line,
  hourglass) and the snap's name beside it. The rubber band ends on that
  point and the status bar reads its coordinates.
- `end`, `mid`, `cen` and `int` are on from the start. `osnap` (`os`) chooses
  which are always on (`osnap end nea` and Enter), or takes `all`, `none`,
  `on`, `off`.
- A snap word typed where a point is wanted holds for the next point only,
  whatever is on. Long names work too (`endpoint`, `midpoint`, `center`,
  `intersection`, `perpendicular`, `tangent`, `nearest`).
  - Followed by a click, the click has to find that kind of point within its
    10 pixels, or it is refused and nothing is drawn.
  - Followed by a typed point (`line end 99.5,0.5 @0,40`), it gives the
    nearest point of that kind to the typed one, however far away, so the
    zoom has no say and a script that only types draws the same thing at any
    zoom. It is refused only if the drawing has no such point. The point
    found is printed in full (`  end at 100,40`).
- `none` (`non`) before a click takes that one click as it is.
- The snap typed for the next point is shown after the prompt (`end of`)
  until the point is given.
- Grid snap. `snap 5` puts a click on the nearest point of a grid of 5,
  `snap grid` on the grid as shown, `snap off` and `snap on` switch it. A dot
  shows the grid point a click would go to. Grid points of a decimal spacing
  are exact decimals.
- Ortho. With `ortho on` a click after the first point of a command goes
  level with the last point or upright from it.
- Polar tracking. With `polar 15` guides leave the last point every 15
  degrees. Within 10 pixels of one, a dashed guide line is drawn to the edge
  of the drawing area with a cross on it and its angle beside it, and a
  click lands on the guide. Ortho and polar tracking turn each other off.
- A typed length. After the first point of a command a bare number such as
  `50` is a length from the last point, the way the mouse points. With ortho
  on or the mouse on a polar guide it goes exactly along that angle and is
  the point `@50<45` gives, to the last bit; the panel prints that entry.
- `osnap`, `snap`, `ortho` and `polar` can be typed in the middle of another
  command, which carries on when they are done.
- The status bar names the aids that are on or switched off (`osnap off`,
  `snap 5`, `ortho`, `polar 15°`), and keeps them when it has no room for
  the object count, grid and zoom beside the readout.
- `examples/snaps.cmd` (nine objects drawn onto each other with typed snap
  words and listed, the same at any zoom), `examples/snap-clicks.cmd` (two
  clicks onto that drawing) with the picture `docs/snaps.png`, and
  `examples/tracking.cmd` (grid snap, ortho, polar tracking and typed
  lengths) with the picture `docs/tracking.png`.

### Changed

- A click within 10 pixels of an end, a middle, a centre or an intersection
  now lands on it, and a click on the outline of a circle or arc with none
  of those in reach lands on its centre. This goes for `!click` in scripts
  too: a script that clicked near existing objects draws different points
  than it did. Type `none` before a click, or `osnap off`, for the old
  behaviour. Typed points are unchanged.
- The echo of a click that snapped names the snap and gives the point in
  full (`line - first point: end 80,60`) instead of the mouse position to
  six decimals.
- A second click on the end a line was just drawn to is now refused (`That
  is the point the line starts from`). It used to draw a line a fraction of
  a pixel long.
- A bare number typed where a next point is wanted used to be refused as
  not a point. It is now a length, and is refused only when the mouse is
  not over the drawing to give it a direction.
- `list` prints the two ends of an arc in full instead of rounded to 9
  decimals, since they are the points an `end` snap gives. An arc whose ends
  are not round numbers now shows them as they are, for example
  `12.699999999999996,-3.3000000000000043` for an arc drawn to `12.7,-3.3`.
- `help` still prints five lines, reworded to make room for the aids: the
  line about scrolling the panel is now the end of the line about Enter and
  Esc.
- In `arc`, `end` after the start point and `center` before it remain the
  command's own options; the snaps there are typed `endp` and `cen`.

### Fixed

- Where a line only touches a circle, or two circles touch, the meeting
  point was worked out as two crossings and could come out a ten-millionth
  of the radius or more to either side. It is now the one point where they
  touch. This is used by the `int` snap and by the check for outlines that
  meet themselves.

### Inside

- `src/snap.rs`: `find` returns the snap for a mouse position, a reach and a
  set of kinds; `nearest_of` the nearest point of one kind to a typed point.
- `src/track.rs`: grid points, ortho, polar guides, and `Aim`, the point a
  click would give and how it comes about.
- `Commands::aim_at` and `App::aim` work that point out for the running
  command; `Commands::click`, the rubber band and the readout use it.
  `Commands::pointer` is where the mouse is, for the direction of a typed
  length; `Commands::resume` holds the command a setting was typed during.
- `intersect::circle_of` is public.
- `tests/drive_window.sh` types `none` before its two clicks on an existing
  end, so that they still print where the mouse was, and has new steps that
  snap a real click onto a rectangle's corner and type a length with the
  mouse on a polar guide.
- 234 unit tests and 9 real-window tests, up from 167 and 6.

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
