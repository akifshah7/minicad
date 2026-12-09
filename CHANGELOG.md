# Changelog

Newest first. Each entry names the commit that holds it. Work before the
first entry is in the git history (`git log`).

## 2026-12-09: arrays, and what turned up on the way (not committed yet)

### Added

- `array` (`ar`) copies what is selected, and asks for a selection first
  if there is none.
  - `r`: rows and columns. The number of rows, the number of columns, the
    distance from each row to the next one up and from each column to the
    next one to the right (negative for down and left). A single row or
    column asks for one distance.
  - `p`: round a centre. The centre (a point, which takes snaps), how many
    in all counting the original, the angle they fill (Enter for 360,
    negative for clockwise), and `y` or `n` for whether the copies are
    turned (Enter for `y`). Not turned, the copies stand as the original
    does and one point of it is carried round: a point given, or with
    Enter the middle of the selection.
  - All the way round, the places are 360 over the count apart and the
    last is one step short of the first. Through less, the last is at the
    far end of the angle.
- Every coordinate of a copy is the stored number nearest the true one,
  worked out from the numbers as `list` shows them: columns 25.4 apart
  from 0.3 are at 25.7, 51.1 and 76.5, and six holes on a radius of 50
  about 0,0 are at 50,0, 25,43.30127018922193, -25,43.30127018922193,
  -50,0 and the two below.
- While `array` asks for the point that carries unturned copies, the
  copies a click would make are shown dashed.
- Refused with the reason, leaving the drawing as it was: fewer than 2
  round a centre, one row of one column, a count that is not a whole
  number, a distance or angle of zero, an angle of more than 360, more
  than 10000 new objects, an object whose copy would lie exactly on it
  (a circle about the centre it is turned round), a point to carry by
  that is the centre.
- `examples/array.cmd` (typed, with every copy listed),
  `examples/array-clicks.cmd` (with the mouse) with the picture
  `docs/array.png`, and `examples/array-refused.cmd` (ten refusals, with
  the drawing listed before and after; it ends with exit status 1 on
  purpose).

### Changed

- `help` names `array`. To keep its lines within the window, `snapshot`
  is shown without its short name `shot`, which still works, and the
  settings stand closer together.

### Inside

- `src/exact.rs`: `total` adds stored numbers as the decimals they are
  listed as and rounds once; `Fine` is a pair of stored numbers (about 32
  digits) with `listed`, `plus`, `minus`, `times` and `settled`; `sin_cos`
  gives the sine and cosine of a fraction of degrees as pairs.
- `src/array.rs`: `grid` and `round` return the copies or a `Why`, and
  change nothing themselves; `step` and `middle`.
- `Commands`: `Edit::Array`, `Active::Array` with `Arrayed` for what has
  been said so far; `carried` also gives the copies to come round a
  centre.

### Checked

- Arcs from the `arc` command keep their typed points, in all three
  forms. `arc 3.7,-11.3 17.19,23.61 -41.03,8.07` lists
  `from 3.7,-11.3 to -41.03,8.07`, and `arc -7.77,13.31 e 29.03,-4.49 31.7`
  lists `from -7.77,13.31 to 29.03,-4.49`. No code changed for this.
- The whole suite: 415 unit tests and 32 window tests pass.

### Not done, now listed in `FEATURES.md`

- `arc c` with an end point off the circle ends where the direction of
  that point meets the circle, not on the point, and does not say so. An
  arc given clockwise is listed from its last point to its first.
- Undo for `array`, `join` and `explode`. The copies of an array have to
  be selected and deleted; `join` and `explode` undo only each other.
- `move` and `copy` do not use the arithmetic of `exact.rs`: 0.1 moved by
  0.2 is 0.30000000000000004. Nor do typed polar points: `50<30` is at
  43.30127018922194,25, a step above the nearest stored number.
- Rows and columns at an angle, spacings by two points, an array along a
  path; the whole array shown before its last number is typed; a closed
  outline turned onto itself is not refused.

### Documents

- `README.md` has a section on arrays, `DESIGN.md` the decisions behind
  them and behind `exact.rs`, with the new known limits, and
  `FEATURES.md` the items above.

## 2026-12-09: break, join and explode (not committed yet)

### Added

- `break` (`br`) cuts a line or an arc in two at a point, or takes the
  piece between two points out of a line, an arc or a circle. It asks for
  the object, the point, and a second point or Enter, then for the next
  object, until Enter.
  - The points take snaps. A point on the object becomes the new end as it
    stands; a point off it stands for the nearest point of the object, and
    the report gives both.
  - Of a circle, the piece counterclockwise from the first point to the
    second goes, and an arc is left.
  - The piece beyond a break is added at the end of the drawing. `undo`
    (`u`) puts back the object broken last.
- `join` (`j`) makes one object of the selection: one line of lines in one
  line, one arc of arcs of one circle, otherwise one polyline, closed if
  the pieces come back to where they started. Lines, arcs and open
  polylines, in any order and drawn either way round. Ends are joined only
  where they are the same point to the last digit, and none is moved.
- `explode` (`xp`) takes each selected polyline apart into lines and arcs
  between the vertices it had. An arc gets back a centre and radius of
  nine decimals or fewer exactly.
- What `join` and `explode` make stays selected, so each undoes the other.
- While `break` asks for its second point, the piece a click would take
  out is shown in blue.
- Refused with the reason, leaving the drawing as it was: for `join`, ends
  that do not touch (the nearest two and the gap between them are named),
  pieces that lie over each other (from where to where), an end on the
  middle of another object, more than two ends on one point, a circle or a
  closed polyline, fewer than two objects, pieces that close up and leave
  others over; for `break`, a point at an end, two points that take in the
  whole object, a circle with one point, the centre of a circle or arc, a
  polyline; for `explode`, a selection with no polyline in it.
- `examples/break.cmd`, `examples/join.cmd` and `examples/explode.cmd`
  (typed, with everything listed before and after),
  `examples/break-clicks.cmd` (all three with the mouse) with the picture
  `docs/break.png`, and `examples/break-refused.cmd` and
  `examples/join-refused.cmd` (eight and eleven refusals, with the drawing
  listed before and after; they end with exit status 1 on purpose).

### Changed

- `help` names `break`, `join` and `explode` on a second line of editing
  commands, together with the settings (now under `Set:`). To keep to six
  lines, `Enter/right-click ends, Esc cancels` moved to the last line, and
  `Esc lets go` and `Wheel zooms` are no longer in it; the README has both.
- While `break` asks for a point, the `cen` snap acts only when typed: a
  click on a circle would otherwise give its centre, which is no place to
  break it.
- Enter at the empty prompt does not repeat `join` or `explode`, as it
  does not repeat `delete`.

### Inside

- `src/split.rs`: `split` returns a `Change` (what the object becomes, the
  piece beyond, the piece taken out, the points given and the points used)
  or a `Why`, and changes nothing itself.
- `src/join.rs`: `join` returns the shape and the order of the pieces or a
  `Why`, with `explain` to put that into words; `explode` returns the
  sides of a polyline.
- `Commands`: `Active::Break`; `Edit::Join` and `Edit::Explode` beside
  `Edit::Delete`; `fit_undo` serves break too; `piece` also gives the
  piece a break would take out. `Modes::without`.
- `corner::bulge_on` is shared with `join.rs`.

## 2026-12-09: fillet and chamfer (not committed yet)

### Added

- `fillet` (`f`) rounds the corner between two objects with an arc of a
  given radius that touches both, and cuts both back or carries them on to
  end where it touches. It asks for the radius, then for two objects at a
  time, until Enter.
  - Two lines; a line and an arc; two arcs; or two sides of one polyline
    that share a corner, where the arc becomes a side of the polyline.
  - Where an object runs on past the corner, the piece pointed at stays
    and the piece beyond the corner goes.
  - A radius of 0 ends both on the corner and adds nothing.
- `chamfer` (`cha`) cuts the corner off with a line: two distances, the
  first along the object pointed at first, or `a` and a distance and an
  angle. Lines and straight sides of a polyline; 0 and 0 is a sharp corner.
- The points where an arc touches come out round between round numbers (a
  line at y = 37 and an arc of radius 50 about 0,0: radius 15 touches at
  39,37 and 30,40), and the object and the arc store the same point.
- Typed, a point stands for each click, and the object nearest it is
  taken, so the same corners are made at any zoom. `undo` (`u`) takes back
  the corner made last.
- While it asks for the second object, the first and the one under the
  mouse are shown in blue and the arc or line a click would make is shown
  dashed.
- Refused with the reason, leaving the drawing as it was: parallel lines
  and whatever else never meets; a radius or a distance that reaches past
  the end of one of the two (it says how far along and how long); an arc
  with no room inside another; a line that only touches an arc, and sides
  of a polyline that join smoothly; a circle; the same object twice; sides
  of a polyline that share no corner, or a side with another object; an
  arc given to `chamfer`; an angle at which the cut never reaches.
- `examples/fillet.cmd` (typed, nine corners with round numbers, every
  object listed), `examples/fillet-clicks.cmd` (a plate and a cross with
  the mouse) with the picture `docs/fillet.png`, and
  `examples/fillet-refused.cmd` (ten refusals, with the drawing listed
  before and after; it ends with exit status 1 on purpose).

### Changed

- `help` names `fillet` and `chamfer` on the line of editing commands. To
  make room, `select (sel)` moved to the last line, which is about
  selecting, and `help (?)` is no longer listed in its own output.

### Inside

- `src/corner.rs`: `fit` returns a `Change` (what the objects become, the
  arc or line, the corner, the touching points, the centre, and for a
  polyline which sides) or a `Why`, and changes nothing itself; `explain`
  puts a `Why` into words for the objects it was asked about.
- `Commands`: `Active::Corner` holds the size being asked for or the
  `Cut`, the first object and what this run has changed; `corner_at`
  makes a corner, `corner_undo` takes one back; `piece` also gives the arc
  or line a click would make.
- `offset::beside` and `offset::nearest_on` are shared with `corner.rs`.

## 2026-12-09: offset, and arcs that keep their points (not committed yet)

### Added

- `offset` (`o`) copies a line, an arc, a circle or a polyline a distance
  to one side of itself. It asks for the distance, then for each copy an
  object and the side of it, until Enter. The original is left alone; the
  copy is added at the end of the drawing.
  - A line moves square to itself; a circle or an arc keeps its centre and
    angles and changes its radius; a polyline has every side moved, arc
    sides included, and is joined up again at every corner.
  - `t` in place of the distance: each copy goes through a point, which
    takes object snaps (`offset t`, a click on a line, `cen`, a click on a
    hole: a centre line).
  - Typed, a point stands for each click: the object nearest the first
    point, however far, and the side the second point is on. The same
    copies are made at any zoom.
  - `undo` (`u`) takes back the copy made last.
  - While it asks for an object, the one under the mouse is shown in blue;
    once one is picked it stays blue and the copy a click would make is
    shown dashed, following the mouse from side to side.
- Each offset says what it made (`Object 15 (polyline) offset by 6: the new
  polyline is object 16.`), and for a polyline which sides closed up and
  how many corners were rounded.
- The awkward cases:
  - A circle or an arc offset inward by its radius or more is refused.
  - A side of a polyline that closes up (a corner cut off, a rounded
    corner, a tab) is left out and its neighbours are joined to each other.
    Sides go in the order they would close if the outline moved over little
    by little.
  - An outline of which nothing is left, or which would pinch shut and
    come apart into several, is refused with the reason and, for a pinch,
    the place.
  - A corner whose two sides, carried on, no longer meet is closed with an
    arc about the corner.
  - A point on the object names no side, and nothing goes through the
    centre of a circle: refused.
- Every copy of a polyline is checked before it is added: nowhere nearer
  the original than the distance, not crossing itself, on the side asked
  for, and with nothing left over of the sides it leaves out.
- `examples/offset.cmd` (typed, with round numbers that can be checked by
  hand, and listed), `examples/offset-clicks.cmd` (borders round a plate, a
  hole and a slot with the mouse) with the picture `docs/offset.png`, and
  `examples/offset-refused.cmd` (six refusals, with the drawing listed
  before and after; it ends with exit status 1 on purpose).

### Changed

- An arc drawn with `arc` ends on the very points it was given. Before,
  its ends were where its centre, radius and angles put them, which for
  `arc 12.7,-3.3 e 55.1,9.9 40` was `12.699999999999996,-3.3000000000000043`
  and not 12.7,-3.3. `arc c` ends on its end point when that point is on
  the circle; otherwise the point gives the direction only, as before.
- `help` names `offset`. To make room, `zoom` and `pan` moved to the first
  line beside `list` under `See:`, and `help (?)` to the line with the
  editing commands.

### Inside

- `src/offset.rs`: `offset` returns a `Made` (the copy, how far it is, the
  sides that closed up, the corners rounded) or a `Why`, and changes
  nothing itself.
- `src/intersect.rs`: `both_carried`, where two shapes meet when both are
  carried on past their ends.
- `Commands`: `Active::Offset` holds the distance or "through", the object
  picked and how many copies this run has made; `offset_to` adds a copy,
  `offset_undo` takes one back; `carried` also gives the copy a click would
  make, which the renderer draws dashed.
- `Entity::arc`, an arc from angles alone, is for tests only now;
  `geom::turns_left`.
- `tests/drive_offset.sh` offsets in the real window with `xdotool`.
- 329 unit tests and 20 real-window tests, up from 299 and 16.

### Not done, now listed in `FEATURES.md`

- Offset of an outline that comes apart into several, or cuts a hole off
  from itself.
- Cutting off a very sharp corner of an offset; rounded corners by choice.
- Offset to both sides at once; a distance given by two points.

## 2026-12-09: trim and extend (not committed yet)

### Added

- `trim` (`tr`) cuts pieces off lines, arcs and circles where boundaries
  cross them. The boundaries are what is selected; with nothing selected
  `trim` asks for them first (click, drag, or type as in `select`, then
  Enter or the right button). After that each click on an object cuts off
  the piece under the mouse, back to the nearest boundary on each side,
  until Enter.
  - A piece cut out of the middle leaves two objects: the first keeps its
    place in the drawing, the piece beyond the gap is added at the end and
    is a boundary too if the object was one.
  - A circle cut between two places becomes an arc.
  - A crossing at an end of the object cuts nothing off.
- `extend` (`ex`) carries the end of a line or an arc on to the first
  boundary it meets, with the same boundaries. Each click near an end
  carries that end on; an end that is already on a boundary goes on to the
  next one. An arc goes round its own circle, no further than its other end.
- Typed, a point stands for the click: the object nearest it, however far
  away, and the place on it nearest the point (`trim 30,60`, Enter,
  `50,0`). The same pieces go at any zoom.
- `undo` (`u`) inside `trim` and `extend` puts back the object changed
  last, as many times as the command has changed something.
- While `trim` asks, the piece a click would cut off is shown in blue;
  while `extend` asks, the piece a click would add is shown dashed.
- Each trim and extend says where the new end is, in full
  (`Object 4 (line) trimmed between 120,-40 and 190,30; the piece beyond is
  object 5.`). The new end is that point to the last bit, for an arc as
  for a line: the circle of radius 50 about 0,0 cut by the upright at
  x = 30 lists `from 30,40 to 30,-40`.
- The awkward cases:
  - A boundary that crosses a circle twice cuts it between the two
    crossings on the side pointed at. A line or arc carried on towards a
    boundary it would cross twice stops at the first crossing.
  - A line that only touches a circle or an arc meets it in one point, and
    a line or an arc is trimmed there or extended to there. A whole circle
    touched in one point is refused.
  - A line carried on to another in the same line stops at its near end,
    and an arc carried on to another arc of its own circle likewise.
  - The sides of a polyline are boundaries.
- What cannot be done is refused in red, ends in `Nothing changed.`, and
  leaves the drawing as it was, with the command still asking: an end that
  meets no boundary, an object no boundary crosses, a circle given to
  `extend`, a polyline given to either, a point that is itself a crossing.
- `examples/trim.cmd` and `examples/extend.cmd` (typed, with round numbers
  that can be checked by hand, and listed), `examples/trim-clicks.cmd` (a
  crossroads inside a roundabout opened with the mouse) with the picture
  `docs/trim.png`, and `examples/trim-refused.cmd` (six refusals, with the
  drawing listed before and after; it ends with exit status 1 on purpose).

### Changed

- Where two lines, a line and a circle, or two circles cross at round
  numbers, the crossing is now those numbers whatever the slope. Before, a
  line from -70,-60 to 70,80 met the circle of radius 50 about 0,0 at
  `-40,-29.999999999999996` instead of -40,-30. This is the point an `int`
  snap gives, so some snapped intersections differ in their last digit from
  what they were.
- An arc stores its two ends as points beside its angles. `list`, the `end`
  snap, selection boxes, `move` and `copy` use the stored ends; the arc
  side of a polyline ends on its vertices. Arcs drawn with `arc` list as
  before.
- `help` names `trim` and `extend`. To make room, `snapshot` moved to the
  line with the aids, and that line ends `Enter/right-click ends, Esc
  cancels.`

### Inside

- `src/trim.rs`: `trim` and `extend` return a `Change` (what the object
  becomes, the piece beyond a gap, the piece cut off or added, the meeting
  points) or a `Why`, and change nothing themselves.
- `Entity::Arc` has `from` and `to`, its ends; `Entity::arc` makes one from
  angles alone. `geom::dist_to_arc` went into `Entity::distance_to`, and
  `geom::arc_bounds` is given the ends.
- `src/intersect.rs`: the meeting points of two lines, a line and a circle
  and two circles are multiplied out and divided once; `crossings` (the
  points an `int` snap and a trim use), `carried_on` (where a shape carried
  on past its ends meets another), `slack`, and `extent` and `squared`,
  which moved here from `snap.rs`.
- `Commands`: `Active::Fit` is trim or extend asking; `fit` applies a
  change, `fit_undo` takes one back, `piece` is what a click at the mouse
  would cut off or add. `App::piece` passes it to the renderer.
- `tests/drive_trim.sh` trims and extends in the real window with
  `xdotool`.
- 299 unit tests and 16 real-window tests, up from 264 and 12.

### Not done, now listed in `FEATURES.md`

- Trimming and extending polylines.
- Extending to where a boundary would be if it were carried on, and
  trimming or extending several objects with one fence or box.
- Undo after the command has ended.

## 2026-12-08: selecting, move, copy and delete (`aa8dc22`)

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

## 2026-12-08: object snaps, grid snap, ortho and polar tracking (`aa8dc22`)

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
