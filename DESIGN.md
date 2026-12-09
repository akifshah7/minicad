# minicad design

A small 2D drafting program for plates, brackets and floor plans: geometry is
typed as exact coordinates and lengths, or picked with the mouse.

![The window after examples/plate.cmd](docs/plate.png)

## What it is built on

Rust's standard library, SDL2 for the window and input, zlib for PNG
compression. There are no crates. SDL2 and zlib are reached through a few
hand-declared functions (`src/sdl.rs`, `src/png.rs`); geometry, drawing of
pixels, the font, the command line and file formats are written here.

## Shape of the program

```
keys, mouse (SDL)  --window.rs-->  Event  --+
script file        --script.rs-->  Event  --+-->  App  --render.rs-->  Canvas --> window
                                                                             +--> PNG
```

| File | Holds |
|---|---|
| `geom.rs` | points, bounding boxes, exact sine and cosine, circle and arc through three points, distance to a segment or arc, number formatting |
| `coords.rs` | reading a typed point: `10,20`, `@5,0`, `@50<30`, `50<30` |
| `drawing.rs` | the drawing: a list of entities in world units (line, circle, arc, polyline), their length, area and distance from a point, picking |
| `intersect.rs` | where lines, arcs and circles meet; whether an outline crosses itself |
| `snap.rs` | object snaps: the exact end, middle, centre, intersection, perpendicular, tangent or nearest point for a mouse position, or the nearest of a kind to a typed point |
| `track.rs` | grid snap, ortho and polar tracking: the point on the grid, level or upright from the last point, or on the guide the mouse is near |
| `select.rs` | what a selection window or crossing box takes, the object nearest a typed point, an entity moved from one point to another |
| `listing.rs` | the text `list` prints for an entity |
| `view.rs` | world to pixel mapping, zoom about a pixel, pan, fit, grid spacing |
| `commands.rs` | the command line: what a typed word or a click means right now; the selection |
| `app.rs` | everything but the window: drawing, view, commands, typed text, mouse, the selection box being dragged, layout, history scrolling |
| `history.rs` | wraps history lines to the width of the panel |
| `canvas.rs` | a picture in memory: rectangles, smooth lines, circles and arcs, text |
| `font.rs` | the 5x9 screen font |
| `render.rs` | draws the whole window into a canvas |
| `png.rs` | saves a canvas as PNG |
| `sdl.rs`, `window.rs` | the SDL window: show a canvas, turn SDL input into `Event`s |
| `script.rs` | turns a script line into `Event`s |
| `main.rs` | options, the interactive loop, the script loop |

Only `window.rs` and `main.rs` know there is a window. `App` takes `Event`s
and can be drawn into any canvas, so the unit tests type, click and check
pixels with no display.

## Decisions

**One canvas, drawn in software.** The whole window is drawn into a
`Vec<u32>` and copied to the window; a snapshot writes that same buffer as
PNG. A saved picture is therefore what the window shows, and a test checks
this against the X server's own copy of the window.

**Coordinates.** World units are `f64` with no unit attached; Y is up. A
pixel coordinate is continuous: pixel `i` covers `[i, i+1)`, the mouse on
pixel `i` is at `i + 0.5`. The view is a centre point and a scale in pixels
per unit. Zooming keeps the world point under the mouse fixed.

**Exact entry.** `@50<90` goes exactly 50 up and `@50<30` rises exactly 25:
sine and cosine of multiples of 30 and 90 degrees are returned as exact
values instead of going through radians. Every angle is folded into 0 to 45
degrees first, so mirror images agree to the last bit: holes at `40<60` and
`40<300` are exactly level. Directions along the axes and diagonals come back
as exactly 0, 45, 90 and so on. Grid values are computed by dividing by a
power of ten rather than multiplying by 0.01.

**Entities.** A line is two points; a circle is a centre and radius; an arc
is a centre, radius and two angles in degrees and always runs
counterclockwise from the first to the second (as in DXF), so an arc picked
clockwise is stored with its ends swapped. A polyline is a list of vertices
and a closed flag, and stays one object. Each vertex carries the shape of the
side that leaves it as a DXF "bulge": 0 for a straight side, otherwise the
tangent of a quarter of the angle the arc side turns through, positive for
counterclockwise, so 1 is a half circle. Bulges are worked out from the
points without trigonometry, which keeps half and quarter circles between
round points exact. A rectangle is a closed polyline of four vertices; a slot
is one of four with two bulges of 1.

**Nothing is drawn until it is a real shape.** Refused with a message, with
the command still asking for that answer and the drawing untouched: a circle
with no radius or with both ends of its diameter on one point; three points
in a line (for a circle, an arc or an arc side of a polyline); an arc whose
start is on its centre or whose end is in the same direction as its start; an
arc whose radius is less than half the distance between its ends; a polyline
arc to a point straight behind the side it follows; closing a polyline that
would enclose nothing; and a rectangle with no width or height. Three points
count as in a line when the sine of the angle between them is under 1e-9. A
polyline enters the drawing at its second vertex; one point alone leaves
nothing behind.

**Which arc.** `arc c` runs counterclockwise from the start to the direction
of the end. `arc` start, `e`, end, radius also runs counterclockwise from
start to end: the short way round for a positive radius, the long way for a
negative one. In a polyline, `a` makes the next sides arcs that leave in the
direction the last side arrived (so a slot's end is one point: straight
across from the last corner); `s` gives an arc through a point on it instead,
which is also how a polyline can start with an arc; `l` goes back to straight
sides. `close` closes with whichever kind is current.

**Commands are small state machines fed one word at a time.** A command asks
for one thing (a point, an option, a file name). A typed line is split at
spaces and each word answers the current question, so `line 0,0 10,0` on one
line equals three separate entries. A click answers a question that wants a
point. A word that the running command cannot use but that names a command
ends the running one and starts that one (the four settings `osnap`, `snap`,
`ortho` and `polar` excepted, which give the command back afterwards). So
`select w 0,0 100,60` followed by `copy` on the next line needs no Enter
between them. After a mistake the rest of the
typed line is dropped and the command keeps asking. `@` is measured from the
last point given to a drawing command (the origin at first); after a circle
with a typed radius that is its centre. Options belong to the command that
is asking, so `c` is `close` inside `line`, `center` inside `arc`, and
`circle` at the empty prompt.

**Rubber band.** `Commands::preview(point)` returns the entities a click
that gives `point` would make, plus helper lines; the renderer draws them
dashed like any other entity. The point is the one a click would really
give (`Commands::aim_at`): where an object snap, ortho, a polar guide or the
snap grid puts it, otherwise the one under the mouse. `Commands::anchor()`
is the point the readout measures length and angle from.

**Object snaps.** `snap::find` is given the position of the mouse, a reach
in world units, the last point of the running command and a set of kinds,
and returns a kind and a point. The
point is worked out from the stored geometry and never from the position,
`nea` excepted: `end` is a stored end or vertex, or for an arc the point
its centre, radius and angle give (`Point::polar`, the same value `list`
prints and the renderer draws to); `mid` is half the sum of two stored ends,
for an arc side of a polyline moved out by half the chord times the bulge,
with no trigonometry; `cen` is a stored centre; `int` comes from
`intersect::meet`; `per` and `tan` are the foot of the perpendicular and the
touching point of a line from the command's last point. Where a line is
exactly level or upright, the coordinate it fixes is copied, not computed:
a level line crosses an upright one at exactly the X of one and the Y of the
other, and the foot of a perpendicular onto a level line has the X of the
point it came from. A line that touches a circle, or two circles that touch,
meet in one point (the foot of the centre on the line); solving for two
crossings there would give two points a ten-millionth of the radius or
more apart.

*Which snap.* `end`, `mid`, `cen` and `int` are points to point at: the
nearest to the mouse within reach wins, and where two are the same distance
away to a millionth of the reach (an end that is also a crossing) the kind
listed first, then the object drawn first. Only when none of those is in
reach does the object under the mouse decide, nearest object first: `per`,
then `tan`, then `nea`, then the centre of a circle or arc whose outline is
pointed at. So with everything on, a perpendicular hides the nearest point
of a line; turn `per` off or ask for `nea` by name. Intersections are looked
for among the 48 objects nearest the mouse, so a view zoomed out until
thousands are under it does not stall.

*Where it acts.* Snapping sits in `Commands::click`: a click is given the
mouse position and the command gets the point `Commands::aim_at` makes of
it, which is the snapped point if `Commands::snap_at` finds a snap. `App::aim`
asks the same question for the mouse as it is now, and the renderer uses the
answer for the marker, the rubber band and the readout, so what is shown
before a click is what the click does.
Snaps apply while a drawing command asks for a point; `list` picks an object
and `zoom window` looks around, and both take clicks as they are. The reach
is 5 pixels times the text scale (10 by default), a little more than the
pick distance, in `Commands::snap_px`.

*Running and one-shot.* The kinds in `Commands::osnap` act on every click
while `osnap_on` is set; the `osnap` command edits both, and the first kind
named in a run of it replaces the old choice. A snap word typed where a
point is wanted holds for the next point only and overrides the running
set. With a click it must find its kind of point within the click's reach,
or the click is refused. With a typed point it means the nearest point of
that kind to the typed one, anywhere in the drawing (`snap::nearest_of`);
the point found is reported in full (`  end at 100,40`), and it is refused
only if the drawing has no such point. `none` takes one click as it is. A
typed point with no snap word is never snapped: `10,20` means exactly that.

*Typed means the same at any zoom.* A reach in pixels is right for a mouse,
which cannot be put down exactly; applied to a typed point it made the same
script line find its point at one zoom and miss it, or find another, at
the next. So nothing typed depends on the view: a typed point is itself, a
snap word with a typed point is the nearest of its kind, and of two equally
near the object drawn first. For `end`, `mid`, `cen` and `int` the
candidates are all such points of the drawing; `cen` is therefore the
nearest centre, without the mouse's second route by way of an outline. For
`per` and `tan` they are the points on every object where a line from the
command's last point meets it squarely or touches it. `nea` is the nearest
point of any object. Typed `int` tries every pair of objects whose boxes
overlap, not just the 48 nearest. Lines that stand in for the mouse
(`!click`, `!move`) are pixels and depend on the view, as the mouse does. The options of the asking command are matched before
snap words, as before any other word, which is why `arc` keeps `end` and
`center` for itself where it offers them.

*The point just given can be snapped to again.* A second click on the end a
line starts from comes back as that very end and is refused by the command
(`That is the point the line starts from`); before snapping it drew a line
a fraction of a pixel long. Only `per` and `tan` leave it out, since a
perpendicular or tangent from a point to itself is no line.

**Grid snap, ortho, polar tracking.** `Commands::aim_at` turns the mouse
position into the point a click gives, by the first of these that applies
while a drawing command asks for a point: an object snap in reach; ortho,
from the command's last point; the polar guide the mouse is within reach
of, from that point; the snap grid; the mouse position itself. A snap word
or `none` typed for the point leaves only the first and the last. A typed
point goes through none of this. The geometry is in `track.rs`:

- *Grid snap* rounds both coordinates to a spacing kept as a whole number
  over a power of ten (`track::Step`), so the grid points of a spacing of
  0.1 are exact decimals: 0.3, not 0.30000000000000004. With no spacing set
  the grid is the one shown, which follows the zoom; a set spacing does not.
- *Ortho* keeps the last point's Y or X, copied, and takes the other
  coordinate from the mouse (or from the grid point, if grid snap is on).
  Which of the two is decided by where the mouse is further off.
- *Polar tracking* has guides at 0 degrees and every step after it, short of
  the full turn. The guide nearest the mouse's direction is used if the
  mouse is within reach of it (the snap reach, 10 pixels), measured square
  to the guide; the point is the foot of the mouse on the guide, worked out
  as `Point::polar` from the last point with the guide's angle, the same
  arithmetic as a typed `@length<angle`. Near the last point every guide is
  within reach and the nearest wins. A guide comes before the grid, so with
  both on the grid acts between the guides.

Ortho and polar tracking both say which way a point lies from the last one,
so turning one on turns the other off. The other corner of a rectangle is
left alone by both: level with the first it would be no rectangle.

*A typed length.* Where a next point is wanted, a bare number is a length
from the command's last point in the direction of the point a click would
give (`Commands::length`; the window tells `Commands` where the mouse is in
`pointer`). With ortho on or the mouse on a guide that direction is the
exact angle, the point is `Point::polar(length, angle)`, bit for bit what
`@length<angle` gives, and the panel prints that entry (`  @40<30`). Away
from a guide it is the direction of the mouse, or of the snap or grid point
under it. Where a number already means something (a circle's radius) it
still does, and with the mouse off the drawing a length is refused, since it
has no direction.

*Settings do not end the command they are typed in.* `osnap`, `snap`,
`ortho` and `polar` put the running command aside (`Commands::resume`) and
give it back when they have their answer, or on Enter or Escape, so an aid
can be switched between two points of a line. Any other command still takes
over for good. A setting typed alone prints how things stand before it
asks; typed with its answer, only how they stand after.

*What is shown.* The guide is a dashed line from the last point through to
the edge of the drawing area, with a small cross on the point a click would
give and the guide's angle beside it; grid snap shows a dot on the grid
point; ortho shows in the rubber band. The status bar names the aids that
are on (`snap 5   polar 15°`), and when there is no room for its whole right
half, as while a line is being measured, keeps those names and drops the
rest.

*Markers.* A square for `end`, a triangle for `mid`, a circle for `cen`, a
cross for `int`, a square corner for `per`, a circle hanging from a line for
`tan`, an hourglass for `nea`, 20 pixels across at the default text scale,
centred on the pixel the snapped point falls in, in a colour used for
nothing else, with the name of the snap beside it.

**Selecting.** The selection is a list of places in the drawing, kept in
`Commands`. It is not tied to a command: it is made at the empty prompt or
in `select`, stays through whatever is drawn or looked at next, and ends
with Escape at the empty prompt, `select none`, or `delete`. Selected
objects are drawn two pixels wide in a colour of their own, and the status
bar counts them.

*With the mouse.* Where the mouse picks objects (`Commands::picks`: the empty
prompt, `select`, and an editing command that is still asking what to act
on) the left button means nothing until it comes up. Released less than 4
pixels (2 times the text scale) from where it went down it is a click: the
object picked as `list` picks (nearest outline within 8 pixels) joins the
selection, or leaves it if Shift was held as the button went down. Moved
further at any time while it was down, it is a box, drawn while
the button is held: ended to the right of where it began it is a window and
takes the objects wholly inside it; ended to the left it is a crossing box
and takes every object any part of which is in it. With Shift, what the box
takes leaves the selection. A click adds; it never replaces the selection,
so a slip of the mouse cannot lose one. Everywhere else a left click is a
point, used as the button goes down, as before.

*What a box takes* is in `select.rs`. Inside means the object's bounding
box, edges included, lies in the window, so a window from corner to corner
of an outline takes it. Touching is worked out per side: a segment against
the box by clipping, a circle by whether the box reaches as near its centre
as the radius and as far, an arc by its ends and by where it meets the four
edges. The space inside a circle or closed polyline is not the object: a
crossing box wholly inside a circle takes nothing.

*What is shown.* The object a click would pick is drawn in the marking
colour `list` uses, and so are the objects the box being dragged would take
if let go now. A window has a solid edge and a crossing box a dashed one,
each in a colour of its own and with that colour laid thinly over what it
covers, and its name beside the mouse (`window`, `crossing`, with
`, dropping` when Shift was held).

*Typed.* `select` takes `w` or `c` and two corners, in either order, the
second with `@` measured from the first; a point, which means the object
nearest to it; `all`, `last`, `none`; and `r`, after which what is picked is
taken out of the selection until `a`. It keeps asking, like `list`, so
several can be given in a row, and the mouse works in it as at the empty
prompt. Nothing typed depends on the view: corners are exact, the two tests
above have no tolerance in pixels, and a typed point takes the nearest
object however far away (the history says how far), for the reason a typed
snap word takes the nearest point: a reach in pixels would make the same
line select at one zoom and miss at the next. Of two objects equally near,
the one drawn later, as for a click.

*Escape* undoes the nearest thing to hand: a box being dragged; else what is
typed, together with the running command; else, with nothing typed and no
command running, the selection.

**Move, copy, delete.** `move` and `copy` ask for a base point and a second
point and take the selection from the one to the other; `delete` removes
it. With nothing selected each first asks what to act on, with the prompts
and the mouse of `select`, and goes on at Enter. Both points are points of
a drawing command: object snaps, snap words, grid snap, ortho, polar guides
and a typed length all apply, measured from the base point.

*Where things land.* `select::moved_point` takes `p` to `to + (p - from)`,
one coordinate at a time, and copies a coordinate when `to` and `from` agree
in it. So the base point itself lands on the second point to the last bit
(a hole moved by its centre onto a snapped end is on that end), and a move
straight up leaves every X as it was. Adding the difference `to - from`
instead would miss the target by a rounding where the numbers are awkward.
When the second point is typed as a distance (`@150,0`, `@40<30`, or a
length along ortho or a polar guide) the base point drops out: `from` is
the origin and `to` the typed distance, so every coordinate is itself plus
that distance, rounded once, whatever the base point was. A radius, an
arc's angles and a polyline's bulges are not touched, so a copy lists like
its original but for its points.

*After it.* A move leaves the same objects selected and a copy leaves the
originals selected, so the next move or copy can follow at once; the copies
go to the end of the drawing in the order of their originals. `delete`
empties the selection, since the places after a deleted object all change.
Enter at the empty prompt repeats `select`, `move` and `copy` but not
`delete`, which with something selected would delete it unasked. The
Delete key deletes the selection at the empty prompt when nothing is typed.

**Picking.** A click picks the entity whose outline is nearest, if that is
within 4 pixels times the text scale (8 pixels by default); of two equally
near, the one drawn later. The inside of a circle or closed polyline is empty
space. The distance is measured exactly: to the segment, to the circle, to
the swept part of an arc or its nearer end.

**List.** `list` prints an entity's geometry and keeps asking, so several
can be checked in a row. It takes a click, `last`, or a typed point (which
picks as a click there would, so its reach depends on the zoom). While it
asks, the entity under the mouse and the one listed last are drawn in a
marking colour, so it is clear what was hit. Listing changes nothing, not
even the point `@` measures from. Missing is a plain answer (`Nothing
there.`), not a refusal, so a script that lists does not fail on it.

**What list prints.** Numbers the drawing stores (points, radii, an arc's
angles, bulges) are printed with the shortest text that reads back as
exactly the stored value. Numbers worked out from them (lengths, a line's
angle, areas, the centre and radius of a polyline's arc side) are rounded to
9 decimals. The two ends of an arc are worked out too, but they are the
points an `end` snap hands to whatever is drawn onto them, so they are
printed in full: a line snapped to an arc can be compared with it digit for
digit. Checking is the point of the command, so a stored coordinate is
never rounded into looking right. The area of a closed polyline is the
polygon through its vertices plus or minus the sliver between each arc side
and its chord. If the outline crosses, touches or runs back along itself
(`intersect::meets_itself`), the listing says so instead of giving an area,
because that sum would let loops running opposite ways cancel. Where two
sides join, the second place they meet is worked out from the first, without
a square root, so a tangent arc is never mistaken for a crossing.

**History panel.** Six rows above the prompt. A line longer than the window
is wrapped (`history::wrap`): at a space, for choice at a gap of several
spaces in the second half of the row, and inside a word only if the word
alone is too long; rows after the first are set in. Only the lines in view
are wrapped each frame. The wheel over the panel (2 rows a notch) and PageUp
and PageDown (5 rows) scroll; arrowheads at the right edge show that there is
more above or below. Anything newly printed brings the end back into view.

**Scripts are typed input.** Each script line is typed at the prompt and
entered, through the same `Event`s as the keyboard. Lines starting with `!`
stand in for the mouse and two keys, in window pixels:

```
# comment (blank lines are skipped too)
!move X Y            !click X Y        !rclick X Y
!wheel X Y NOTCHES   !drag X1 Y1 X2 Y2 (middle button)
!shiftclick X Y      (left click with Shift held)
!press X Y           !shiftpress X Y   (left button down, and held)
!release X Y         (mouse to there, then left button up)
!enter               !esc              !delete (the key)
!pageup              !pagedown
```

A script that ends between `!press` and `!release` leaves the selection box
on the screen for `--shot`.

`--script` may be given several times; the files are played one after
another in the same window, so one script can draw and another check.

A script that only types draws the same thing at any zoom and window size:
typed points are exact and a snap word with a typed point does not use a
reach in pixels. A `!click` snaps exactly as a click of the mouse does, and
a typed length goes the way a `!move` left the mouse pointing, since they
are the same `Event`s; both depend on the view, so a script that uses them
sets the view first. The same goes for selecting: `select` with typed
corners or points takes the same objects at any zoom, a `!click` or a box
from `!press` to `!release` takes what is under those pixels.

Script mode opens the real window, ignores real keys and mouse while the
script runs, saves the picture named by `--shot` and exits: status 0, or 1 if
any line was refused (each is reported as `file:line: message`). The command
history goes to standard output in both modes. Run under `xvfb-run -a` when
there is no screen; `xvfb-run` merges the error output into standard output.

**Grid.** Spacing is the smallest power of ten that is at least 10 pixels;
every tenth line is a major line. How strongly a line is drawn depends only
on its spacing in pixels, so nothing jumps when the spacing changes decade.
The spacing is shown in the status bar.

**Lines on screen.** Lines are clipped to the drawing area first, so far-away
endpoints cost nothing, then drawn with smooth edges. Exactly horizontal and
vertical lines are moved onto one pixel row or column so they stay sharp and
line up with the grid.

**Curves on screen.** Circles and arcs are not broken into straight pieces.
Row by row, only the pixels within a pixel of the radius are visited, and
each is lit by its distance from the true curve (or from the arc's nearest
end). The cost follows the visible length, so a circle a billion pixels
across is as cheap as a line.

**Text.** The window's text is a bitmap font kept in `font.rs`, drawn at a
whole-number scale (`--ui-scale`). Text inside drawings (dimensions, notes)
will need a separate stroke font that scales and rotates.

## Checking it

`cargo test --offline` runs unit tests for every module, among them one
that plays `examples/plate.cmd` and compares every entity with the numbers
worked out by hand, one that checks the area and length formulas against
a polygon of 20000 chords per arc, and for snaps and the other aids: every
kind of snap against points known beforehand, compared to the last bit;
each marker's shape, the polar guide and the grid dot in the drawn picture;
`examples/snaps.cmd` played at three zooms, with the drawings compared and
its tangent point checked to be on the circle and square to the radius; and
a length typed on a guide compared with the typed `@length<angle`. For
selecting and editing: what a window and a crossing box take of lines,
circles, arcs and polylines, edge cases included; clicks, Shift and drags
in both directions through the same events the window sends; the box, the
marked and the selected objects in the drawn picture; `examples/copy.cmd`
played at three zooms with each object of the copy compared with its
original plus 150 by plain addition; and a move whose base point lands on a
snapped point where adding the difference would miss it. Twelve
tests in `tests/window.rs` open the real window under `xvfb-run`: the example
scripts end to end (for `examples/list.cmd`, every line it prints, and that
the picture changes only where the slot is marked; `examples/snaps.cmd` at
two zooms 25000 times apart, with everything printed compared line for
line; `examples/snap-clicks.cmd` and `examples/tracking.cmd`, with what they
list and the marker and the guide in their pictures; `examples/copy.cmd` at
two zooms, with what it lists compared line for line;
`examples/select-clicks.cmd`, with the crossing box, the marked and the
selected objects in its picture), a script with
mistakes, a script of refused shapes whose picture must not change,
`tests/drive_select.sh`, where `xdotool` clicks an object, Shift-clicks it,
drags a window and a crossing box (the screen is checked while the button
is down), moves by a snapped click and presses Delete and Escape, and
`tests/drive_window.sh`, where `xdotool` types, clicks, scrolls and drags,
snaps a click onto the corner of a rectangle, types a length with the mouse
on a polar guide, lists a circle by a click and scrolls the history with
PageUp and the wheel; the snapshot is compared with the X server's copy of
the window, and the screen is checked for the rubber band, the snap marker,
the polar guide, the marked circle and the scrolled history. Those twelve need
`xvfb-run`, `xdotool`, `xwd` and ImageMagick.

## Known limits

- A drawing cannot be saved or opened yet; a script is the only way to
  rebuild one. `quit` and the close button do not ask first.
- Every change redraws the whole window. Measured when the first window was
  built, not since: 0.3 ms empty
  and 3 ms with 2000 lines at 1280x800; 46 ms with 2000 lines visible at
  3840x2160. The drawing layer is not cached yet.
- An arc is stored as centre, radius and two angles, so its ends are worked
  out, and an arc drawn through a point, typed or snapped, can end a few
  parts in 10^15 off it (`list` shows the ends in full). A snap onto the arc
  gives the arc's own end, so what is drawn onto an arc matches it exactly;
  what the arc was drawn from may not. Round geometry, as in
  `examples/snaps.cmd`, comes out exact.
- `per` and `tan` need a point to come from, so they cannot give the first
  point of a line; and they land only on the object itself, not on a line
  carried on past its end. There are no snaps for quadrants of a circle or
  for a line carried on.
- No key turns an aid on or off; the commands `osnap`, `snap`, `ortho` and
  `polar` do, and can be typed in the middle of another command.
- Polar guides start only from the last point of the running command; there
  is no tracking from other points of the drawing, and no extra guide
  angles beside the multiples of the step. A click on a guide takes its
  length from the mouse; only a typed length is exact.
- `list` picks a typed point's object as a click there would, within 8
  pixels, so a script that lists by points depends on the zoom unless the
  points are exactly on the objects, as in `examples/snaps.cmd`.
- A snap is looked for among all objects every time the mouse moves while a
  command asks for a point: 0.4 ms for 2000 lines, measured in a test build.
  A typed `int` tries every pair of objects whose boxes overlap: 18 ms for
  2000 short lines and 140 ms for 2000 lines that cross all over, measured
  the same way.
- `undo` exists only inside `line` and `polyline`. A `delete`, a `move`
  and a `copy` cannot be taken back; a move can be made again the other way
  (`move 0,0 @-150,0`), a deleted object has to be drawn again.
- A click adds to the selection and never replaces it; Escape at the empty
  prompt empties it. `copy` makes one copy per run (Enter starts it again
  with the same objects). There is no rotate, mirror or scale yet.
- The object under the mouse is looked for among all objects on every
  mouse move at the empty prompt, and so are the objects in a box being
  dragged: about 0.15 ms each for 2000 lines, circles and rectangles,
  measured in a test build.
- A selection box starts at a pixel, so zooming or panning with the button
  held moves its first corner over the drawing.
- `snapshot` ends a half-finished command, so a picture with a rubber band in
  it can only come from `--shot`.
- `list` takes one object at a time and does not use the selection, and
  there is no measuring between two points yet.
- Whether an outline meets itself compares every side with every other
  (boxes first), which is fine for hundreds of sides and slow for many
  thousands.
- The history can be read and scrolled but not copied from the window;
  standard output has all of it. The typed line itself does not wrap: a long
  entry shows its end.

## What comes next

See `FEATURES.md`. The order planned: undo for everything, the rest of
editing (rotate, mirror, scale, trim), layers, dimensions and text, then DXF
and printing. Entities stay a plain enum in `drawing.rs`; undo will replace
the bookkeeping `line` and `polyline` do for themselves, and has to restore
the selection along with the drawing.
