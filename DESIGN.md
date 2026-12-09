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
| `geom.rs` | points, bounding boxes, exact sine and cosine, circle and arc through three points, distance to a segment, number formatting |
| `coords.rs` | reading a typed point: `10,20`, `@5,0`, `@50<30`, `50<30` |
| `drawing.rs` | the drawing: a list of entities in world units (line, circle, arc, polyline), their length, area and distance from a point, picking |
| `intersect.rs` | where lines, arcs and circles meet, and where one carried on past its ends would meet another; whether an outline crosses itself |
| `snap.rs` | object snaps: the exact end, middle, centre, intersection, perpendicular, tangent or nearest point for a mouse position, or the nearest of a kind to a typed point |
| `track.rs` | grid snap, ortho and polar tracking: the point on the grid, level or upright from the last point, or on the guide the mouse is near |
| `select.rs` | what a selection window or crossing box takes, the object nearest a typed point, an entity moved from one point to another |
| `trim.rs` | what a line, arc or circle becomes when a piece is cut off at its boundaries or an end is carried on to one, or why it cannot be done |
| `offset.rs` | the copy of a line, an arc, a circle or a polyline a distance to one side of it or through a point, or why there is none |
| `corner.rs` | what two lines or arcs, or two sides of a polyline, become when the corner between them is rounded with an arc or cut off with a line, or why it cannot be done |
| `split.rs` | what a line, an arc or a circle becomes when it is broken at a point or between two, or why it cannot be done |
| `join.rs` | the one line, arc or polyline that objects meeting end to end make, or why they make none; the sides a polyline comes apart into |
| `array.rs` | the copies that make objects into rows and columns or into so many round a centre, or why there can be none |
| `exact.rs` | sums in decimal and turns worked out to about 32 digits, so that a result is rounded once: what `array.rs` works with |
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
clockwise is stored with its ends swapped. An arc also stores its two ends
as points. The angles say which way round it runs and how far, and are what
is drawn; the points are its ends wherever an end is listed, snapped to,
measured from or met, because an angle can only put a point within a
rounding of where it should be. Every command that makes an arc gives it
the points it was given: `arc` by three points and by start, end and radius
ends on those points, `arc c` starts on its start point and ends on its end
point when that is on the circle (otherwise the point only gives a
direction, and the end is at the radius that way). `Entity::arc`, which
makes an arc from angles alone with its ends where they put them, is left
for tests. A polyline is a list of vertices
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
`nea` excepted: `end` is a stored end or vertex, of an arc as of a line
(the same value `list` prints); `mid` is half the sum of two stored ends,
for an arc side of a polyline moved out by half the chord times the bulge,
with no trigonometry; `cen` is a stored centre; `int` comes from
`intersect::crossings`; `per` and `tan` are the foot of the perpendicular and the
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
arc's angles and a polyline's bulges are not touched, and an arc's two ends
move as its centre does, so a copy lists like its original but for its
points.

*After it.* A move leaves the same objects selected and a copy leaves the
originals selected, so the next move or copy can follow at once; the copies
go to the end of the drawing in the order of their originals. `delete`
empties the selection, since the places after a deleted object all change.
Enter at the empty prompt repeats `select`, `move` and `copy` but not
`delete`, which with something selected would delete it unasked. The
Delete key deletes the selection at the empty prompt when nothing is typed.

**Trim and extend.** Both take the selection as their boundaries and, like
`move`, ask for it first if there is none (`Active::Select` with the edit to
go on with). Then every click or typed point is one object to change, until
Enter. The geometry is in `trim.rs` and changes nothing: `trim` and `extend`
are given the drawing, the place of the object, the point it was pointed at
with and the places of the boundaries, and return a `Change` (what the
object becomes, the piece beyond a gap if the middle was cut out, the piece
cut off or added, the meeting points used) or a `Why`. `Commands::fit`
applies a `Change`; `Commands::piece` asks the same question for the mouse
as it is now, and the renderer marks the piece that would go or dashes the
piece that would be added, so what is shown before a click is what the
click does.

*Which piece.* The object's meeting points with the boundaries are put in
order along it. Trim removes what lies between the two nearest the point
on either side, or between the one there is and the end. A meeting point
within the slack of an end (a million-millionth of the size of the two
objects, `intersect::slack`) cuts nothing off and is not counted, so a line
that already ends on a boundary is not left as a line of no length. For a
circle the order runs round from the direction of the point; with one
meeting point there is no piece, and it is refused. Extend takes the end
nearer the point (along the object, if the point is beside it) and the
first meeting point ahead of that end, on the endless line or on the rest
of the circle, that the boundary itself reaches: boundaries are not carried
on. An end already on a boundary passes over it to the next. An arc is
carried on no further than its own other end. A point that is itself a
meeting point names no piece and is refused.

*Where the end lands.* On the point `intersect::crossings` gives for the
object and the boundary, with the one drawn first named first: the same
call, in the same order, as a typed `int` snap, so the trimmed end and the
snap are one point. A line's end is stored, so it is that point to the last
bit. For that to mean a round number where the crossing is round, the
meeting points of two lines, of a line and a circle and of two circles are
worked out multiplied out over one divisor and divided once, with no square
root of a length on the way: a line through 120,-40 and 190,30 of a circle
of radius 50 is cut at exactly those points whatever its slope and however
far past them it runs. (Dividing by the length of the line first, as before,
gave the round number in about half of such cases and one a rounding or a
few away in the rest.) A level or upright line keeps its Y or X by copying, as for
snaps. A tangent stays one point: the foot of the centre on the line.

*Arcs.* An arc stores its ends as points beside its angles, so its new end
is the meeting point to the last bit too, and its angle there is the
direction of that point from the centre. The angle alone could not do it:
the circle about 0,0 of radius 50 cut at 30,-40 has its end at 306.87
degrees, where the nearest any angle puts a point is
`30.000000000000014,-39.999999999999986`. The end that is not touched keeps
its point and its angle as they were, copied and not worked out again,
through any number of trims and extends.

*Where things go.* The object keeps its place in the drawing. The piece
beyond a gap is added at the end, so every other place, and with them the
selection, stays as it was; it joins the boundaries if the object was one.
A circle cut between two places becomes an arc in the circle's place.

*Undo.* The command keeps what it changed (`Fitted`: the place, the object
as it was, whether a piece was added) and `undo` puts the last one back.
Nothing else adds to the drawing while the command runs, so a piece that
was added is still the last object. This is the same private bookkeeping
`line` has, and goes when there is undo for everything.

*Pointing.* A click takes the object under the mouse, as `list` does,
within 8 pixels. A typed point takes the nearest object however far, as in
`select`, and the place on it nearest the point, so a script trims the same
at any zoom. Snaps do not apply: the point says which piece, not where to
cut.

**Offset.** `offset` asks for a distance, then for each copy an object and
a side of it. The distance comes first and holds for the whole command, as
for a row of parallel lines. `t` in its place makes each copy go through a
point. `offset::offset` is given the object, the distance or "through", and
the point that names the side, and returns the copy (`Made`) or the reason
there is none (`Why`). It changes nothing; the command adds the copy to the
end of the drawing and leaves the original alone.

*Pointing.* The object is picked as for trim: a click takes the one under
the mouse, a typed point the nearest however far. The side is wherever the
next click or typed point is, as it is: it says which side, not where, so
no snap applies. The point a copy is to go through is a point of the
drawing, and takes snaps like any other. After a refusal the command asks
for an object again, not for another side, so that in a script every copy
is one object and one point whatever happened to the copy before.

*Lines, circles and arcs.* A line moves along its left or right normal. A
level or upright line has the distance added to one coordinate and the
rest copied; any other has the move multiplied out and divided once by its
length, so a 3-4-5 slope moved by 5 moves by 3 and 4. A circle or an arc
keeps its centre and angles, and the stored ends of an arc are scaled about
the centre, also multiplied before dividing: 30,40 on a radius of 50 moved
out to 60 is 36,48. Through a point, a level or upright line takes the
point's own coordinate, and a circle the distance of the point from its
centre.

*Polylines.* Each side is moved as a line or an arc would be (an arc side
keeps its centre and has its radius changed), and each pair of neighbours
is joined again:

- Sides that left each other smoothly still do: the moved end of one is the
  moved start of the next, and that point is the join. An arc between two
  such joins keeps its bulge as it was, so half circles stay bulge 1.
- Two straight sides meet at the corner they had, moved by the distance
  times a vector worked out from their two directions
  (`Run::corner`). The moved lines are not intersected: their ends carry
  the rounding of the move, and a corner that should be 94,9 came out
  94,8.999999999999996 that way.
- A straight side and an arc, or two arcs, meet where the moved line and
  circle cross, the crossing nearer the two moved ends. The arc's new bulge
  is its rise over half its chord, taken from where the centre lies beside
  the chord, with no angle.
- If they no longer cross (an arc drawn in from the corner, its neighbour
  drawn away), and the corner is on the outside of the turn, the gap is
  closed with an arc about the corner itself: every point of it is the
  distance from the corner, so the copy stays that far away. This is the
  only place a copy gets a side the original did not have, and the report
  counts them. Sharp corners are otherwise left sharp, however far the
  point is carried.

*Which side.* Which side of a polyline a point is on is told from the side
of the polyline nearest to it: the point is to its left or to its right.
Beyond an end of an arc side the arc's
circle no longer says (a point past the far side of the circle is outside
it but on the centre's side), so the direction the arc is heading at that
end does. Out past a corner two sides are equally near and, carried on,
may disagree; such a point is always on the outside of the turn the
outline makes at that corner, and that is what is used.

*Sides that close up.* Joining can leave a side with no length or pointing
backwards: it has closed up. Which sides are in the copy is found the way
the outline would get there if it were moved over little by little. For
each side that has closed up at the full distance, the part of the way at
which it first does is found by halving (`closes_at`); the side that goes
first is taken out, its neighbours become neighbours of each other (two
straight ones in one line become one side), and only they are looked at
again. This repeats until no side is closed up. Taking them all out at
once is wrong: one side going can leave the next one standing. Where
neighbours close up together, the one to go is the one whose going leaves
most of the sides around it standing (`shut_beside`); a tab whose two
walls differ in length keeps the stub of the longer wall as a step. An arc
side moved in to its centre or past it has closed up.

*Checked before it is given back.* That order is right for sides closing
up one by one. It does not see an outline that pinches shut somewhere, or
comes apart into several. So every copy of a polyline is checked, and
refused if it fails:

- No side of the copy is nearer any side of the original than the distance
  (`gap`: the least distance between two lines or arcs is zero where they
  meet, or from an end of one to the other, or along a line square to
  both). This catches a passage that has closed and a side that has passed
  through another.
- The copy does not cross or touch itself (`intersect::meets_itself`).
- A copy made inside a closed outline is inside it and one made outside
  goes round it (one point tested against the other outline, with arcs in
  chords finer than a quarter of the distance).
- A side that was left out has no part, moved over, that is still clear of
  every other side (16 places along it are tried). If one is, the outline
  has come apart and this copy is only a piece of it.

The first three are exact; the last is a sample. Together with the random
test below they are why a wrong outline is not expected to get through,
and why a refusal is the answer wherever the copy would not be one outline.
What a full treatment would add is copies that come apart into several
outlines; that is listed in `FEATURES.md`.

*Through a point, for a polyline.* The distance is that of the point from
the nearest side carried on, which is the copy that has the point on a
side when the point is out past a corner (the nearer of the two would miss
it). If two sides are equally near, the further one carried on is tried
first and the copy that does go through the point is kept. The side the
point is beside, if level or upright, takes the point's own coordinate.

*Undo.* As for trim: `Active::Offset` counts the copies this run has
added, which are the last objects of the drawing, and `undo` removes the
last.

**Fillet and chamfer.** Both ask for a size (a radius; two distances, or a
distance and an angle) and then for two objects at a time, each with the
point it was pointed at with, until Enter. `corner::fit` is given the
drawing, the two places and points and the `Cut`, and returns a `Change`
(what the objects become, the arc or line for the corner, the corner, the
two points where it touches, the centre) or a `Why`. It changes nothing;
`Commands::corner_at` applies it, and `Commands::piece` asks the same
question for the mouse as it is now, so that the dashed arc before the
click is the arc the click makes.

*The corner.* Where the two meet when both are carried on:
`intersect::both_carried`, with the one drawn first named first, which is
the point an `int` snap and a trim give. A line and an arc, or two arcs,
can meet twice; the corner is the one nearer to the two points they were
pointed at with (the sum of the two distances, each from the place on the
object nearest its point). Lines that are parallel or in one line, arcs on
one circle and whatever else never meets have no corner and are refused.
An arc between a line and an arc that do not meet (there can be one) is
not made: there would be no corner for a radius of 0 to end them on, and
no saying which of several arcs was meant.

*Which piece stays.* Each object is a leg (`Leg`) that leaves the corner
for the end it keeps. If the corner is on the object, between its ends,
that end is the one on the side the object was pointed at; the place
pointed at may itself be on the bit the arc replaces, since it is compared
with the corner and not with the arc. If the object stops short of the
corner or ends on it, the far end is kept and the point has no say. An arc
that stops short is carried on from whichever end has less far to go round
to the corner. A point that is the corner itself, on an object that runs
on both ways, names no piece and is refused. Two sides of a polyline leave
their shared vertex along themselves and need no telling.

*The arc.* It lies between the two legs: to the left or right of each,
whichever the other leg leaves the corner on. Each leg's line or circle is
moved over by the radius to that side (a line with `offset::beside`, a
circle by adding to or taking from its radius), and where the two moved
shapes meet is the centre. Of two meeting places the one taken is that
whose touching points are ahead of the corner on both legs and nearest to
it. The arc touches a line at the foot of the centre on it and a circle on
the line through the two centres. All of this is multiplied out and
divided once, as the meeting points in `intersect.rs` are, and a level or
upright line keeps its own coordinate, so a corner between round numbers
gives a round centre and round touching points: a line at y = 37 and an
arc of radius 50 about 0,0 take an arc of radius 15 about 39,52 that
touches at 39,37 and 30,40. Each touching point is then stored as the new
end of the object and as an end of the arc, the same number in both. The
arc is the short way round between them and its angles are the directions
of those points from its centre.

*What does not fit.* The touching point has to come before the far end of
each leg, or the object would have no length left: refused, saying how far
along it would be and how long the leg is from the corner. In a polyline
a side may be used up to its far vertex exactly (within the slack of
`intersect::slack`); the arc then ends on that vertex and the side is left
out. A circle moved in to its centre or past, or two moved shapes that do
not meet, mean no arc of that radius fits in that corner at all. Two legs
that leave the corner along each other, the same way or opposite ways (a
line that touches an arc, sides of a polyline that join smoothly), have no
corner between them; the sine of the angle between them has to be over
1e-9, as for three points in a line.

*A radius of 0, and chamfers.* With a radius of 0, or distances of 0 and
0, both objects end on the corner and nothing is added; if both already
do, to the bit, it is refused as nothing to do. A chamfer's ends are the
corner plus the distance along each leg, multiplied before dividing by the
leg's length. With a distance and an angle, the second distance is the
first times `sin a / sin(a + c)` for the corner's own angle `c`, taken
from the legs' directions with no angle worked out, so that 45 degrees in
a square corner gives the same distance exactly; an angle at which the
cut never reaches the second leg is refused.

*In a polyline.* The corner's vertex is replaced by the two touching
points, the first carrying the bulge of the new arc (0 for a chamfer). That
bulge is the tangent of a quarter of the angle between the directions the
outline has where it enters and leaves the arc, taken from those two
directions by half-angle formulas, not from the arc's points: every arc
that rounds a square corner then has the same bulge to the bit, whatever
its radius, and it is the nearest number there is to the true one. An arc
side next to the corner keeps its circle and gets a new bulge for its new
end, worked out from its centre without the subtraction that loses digits
for a short arc of a large circle. Since a polyline keeps no centre for an
arc side, only its ends and its bulge, a touching point on an arc side is
right to the rounding of that centre and not to the bit.

*Undo.* As for trim: `Active::Corner` keeps what each corner changed (the
objects as they were, and whether an arc or line was added, which is then
the last object) and `undo` puts the last one back.

**Break, join and explode.** `break` asks for an object and then for one
point or two; `join` and `explode` act on the selection, as `delete` does,
and ask for one first if there is none. `split::split`, `join::join` and
`join::explode` say what the objects would become, or why not, and change
nothing; `Commands::break_at`, `join_selected` and `explode_selected` apply
the answer and report it.

*Where a break lands.* A point for a break is a point of the drawing and
takes snaps, so it can be an `int` or a `mid` of something else. If it is
on the object to within 16 roundings of the largest number the object has,
it becomes the new end as it stands: both pieces store that very point. A
point that is further off stands for the point of the object nearest it:
on a line the foot of the perpendicular, multiplied out and divided once
(15,20.5 by a line from 0,0 to 30,40 gives 15.24,20.32), with a level or
upright line keeping its own coordinate; on a circle the point straight out
or in from it. A point past an end stands for that end. The report gives
the point used, and the point given too when they differ. The pieces of an
arc keep its centre and radius, and the angle at the new end is the
direction of the point from the centre, as for a trimmed end.

*What a break makes.* One place between the ends: two pieces. Two places:
the piece between them goes, whichever was given first, and one or two
pieces are left; both ends, and nothing would be left, which is refused. A
break at an end cuts nothing off and is refused. A circle has no ends, so
one point leaves it whole (refused) and two points have two pieces between
them: the one counterclockwise from the first point to the second goes, the
rule AutoCAD has, and the prompt says so. The object keeps its place with
the piece that has its start; the piece beyond goes to the end of the
drawing, as for trim, and `undo` works the same way (`Fitted`).

*No centre snap for a break.* With the usual snaps on, pointing at the
outline of a circle with nothing nearer in reach gives its centre, which
for a break is the one point that cannot be used. While `break` asks for a
point, `cen` is left out of the snaps that are always on; typed, it is
still honoured.

*What joins.* Lines, arcs and open polylines, each a run of vertices with
two ends. Two ends meet only when they are the same point bit for bit (a
negative zero counts as zero). There is no tolerance: an end is never
moved by a join, and ends that are a rounding apart are a place where the
drawing is not what it looks like, which is what `list` is there to show.
The refusal names the two nearest ends that would have to meet and how far
apart they are. Every point has to have one end or two on it, and the runs
have to hang together through the shared ends: then they are one run with
two free ends, or one ring with none. Anything else is refused and
described: three or more ends on a point; a free end lying on another
object away from its ends (looked for before the nearest ends are named,
unless two ends all but touch); runs that close into a ring and leave
others over.

*Overlap.* Before any of that, every side of every object is compared
with every side of every other: two lines in one line, or two arcs of one
circle, that share a stretch longer than `intersect::slack` are refused,
with the stretch named by the two ends it lies between. That catches lines
whose ends do meet where one doubles back over the other, which would
otherwise join into a polyline that runs over itself.

*The result.* The runs are walked from a free end (or from the first
object, for a ring), each entered by one end and left by the other, turned
round where needed (a turned arc side has the negative of its bulge), and
then the whole is turned so that the object drawn first runs its own way.
Each vertex of the result is an end of a piece, unchanged. An arc becomes
an arc side with the bulge `corner::bulge_on` gives for its centre, radius
and ends. If every piece is a line and every vertex is within 16 roundings
of the line through the two outer ends, the result is that one line; if
every piece is an arc and they have one centre and radius (within the same
rounding), one arc with the first one's start and the last one's end. So a
line or an arc broken anywhere and joined again is, bit for bit, what it
was. The result takes the place of the first object, the others are taken
out as `delete` takes them, and the result is selected.

*Explode.* The sides of the polyline as `Entity::sides` gives them, each
between its two vertices; an arc side that turns clockwise is an arc from
its second vertex to its first, since arcs are kept counterclockwise. The
first side takes the polyline's place and the rest are added at the end, so
no other object changes its number, and all the sides are selected. A
polyline has only the ends and the bulge of an arc side, which fix its
centre and radius to within about one rounding of numbers the size of the
radius and no better. Where a number of nine decimals or fewer lies within
16 roundings of what the bulge gives, the arc gets that number (`settled`):
the number `list` showed for the side. That brings back a radius of 5 for
the quarter circle about 0,0 from 3,4 to -4,3, where the plain sum gives
5.000000000000001, and it moves nothing by more than those 16 roundings,
which is the order of what the bulge leaves open. A centre that is not
such a number comes back to a rounding. In the other direction, a bulge
that goes out through `explode` and back through `join` returned bit for
bit for about six in ten of the random sides tried, and within a few
roundings otherwise (more for a short side far from the origin, whose
centre is kept to the rounding of the coordinates, not of the side).

*Enter.* `join` and `explode` with something selected act at once, so, like
`delete`, they are not what Enter repeats at the empty prompt. `explode`
has the short name `xp` and not `x`: one letter typed by mistake should
not take the selection apart.

**Arrays.** `array` acts on the selection, as `copy` does, and asks for one
first if there is none. `array::grid` and `array::round` return the copies
or say why there can be none, and change nothing; `Commands::array_grid` and
`array_round` add them at the end of the drawing, in order, and report
which objects they are. The originals stay selected.

*Counting.* Every count includes the original: 3 rows are the objects' own
row and two more, and 6 round a centre are five copies. All the way round,
the places are the angle over the count apart, so the last is one step
short of the first and nothing lands on the original. Through less than
360 degrees they are the angle over one less than the count apart, so the
first is at one end of the angle and the last at the other.

*From the original.* The k-th copy is the original moved by k spacings or
turned by k steps, never the copy before it moved once more, so nothing
adds up along a row or round a circle.

*Rounded once (`exact.rs`).* A stored number has 53 binary digits, and
every sum and product on such numbers rounds again. 0.1 and 0.2 make
0.30000000000000004; 10.1 and three times 12.7 make 48.199999999999996;
50 times the sine of 60 degrees as the machine has it is
43.30127018922194, one step above the stored number nearest the true
43.3012701892219323... A bolt circle listed with such numbers is not
exact, so arrays are worked out further than a stored number goes and
rounded at the end only:

- A stored number stands for the decimal `list` shows for it, the shortest
  that reads back as the same number, which for a typed number is the
  number typed. `total` adds such decimals in whole numbers (`i128`) and
  rounds the sum once: that is all a row or a column needs.
- A turn is worked out on pairs of stored numbers (`Fine`, about 32
  digits): the decimal a number stands for as a pair (`Fine::listed`), the
  angle as the fill angle times k over the number of steps, folded into
  0 to 45 degrees while it is still a fraction (so mirror-image steps have
  the very same sine and cosine, and quarter turns give 0 and 1 and
  nothing else), then sine and cosine by their series, the products and
  sums, and the centre added back. The first of the pair is then the
  stored number nearest the true result.
- A result within two roundings of a round number is put on it
  (`Fine::settled`). The numbers given are right only to half a step each:
  a hole typed as `50<30` is stored at 43.30127018922194,25, which is not
  quite on the 30 degree line, and turned by 60 degrees it truly comes to
  0.000000000000004,50.00000000000001. It is meant at 0,50. Round means at
  most nine decimals, and fewer for longer distances from the centre, so
  that round numbers lie a hundred thousand times further apart than the
  reach: a number that is not meant to be round is then taken for one two
  times in a hundred thousand, and moved by at most two roundings.

46000 random turns (centres and points of up to six decimals, up to
100000 from the origin, 2 to 100 places, angles such as 360, 22.5, 133.7
and 0.1) were compared with the same turns worked out to 60 and 70 digits
in Python's `decimal`: every coordinate was the stored number nearest the
true one. 56 of them are kept in the tests of `array.rs`, and ten sines
and cosines to 30 digits in those of `exact.rs`.

*Turned or not.* A turned copy has every point of the object turned about
the centre; radii and bulges stay, and the angles of an arc go on by the
step itself (0 becomes 60, not what `angle_to` would make of its turned
end). A copy that is not turned is the object moved as it stands so that
one point of it goes where a turn takes that point: the point given, or
the middle of the box around the selection. The move is kept as a pair, so
the point carried lands exactly where a turned point would, and a circle
carried by its own centre is the same as a turned one.

*What meets still meets.* Where a point goes depends on that point alone,
so two ends that were one point before are one point in every copy.

*Refused.* Fewer than 2 round a centre; one row of one column; a count
that is not a whole number; a distance or an angle of zero; an angle of
more than 360 degrees; more than 10000 new objects (the window redraws
everything each frame); a point to carry by that is the centre itself; and
an object a copy of which would be the object over again in the same
place, which is a circle about the centre it is turned round, or a line
through the centre turned half way. That last check compares the copy
with the original as stored (a line also end for end), which is exact for
those two; it ends the command, since only another selection helps.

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
angles and its two ends, bulges) are printed with the shortest text that
reads back as exactly the stored value. Numbers worked out from them
(lengths, a line's angle, areas, the centre and radius of a polyline's arc
side) are rounded to 9 decimals. An arc's ends are the points an `end` snap
hands to whatever is drawn onto them, so a line snapped to an arc can be
compared with it digit for digit. Checking is the point of the command, so a stored coordinate is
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
a polygon of 20000 chords per arc, one that checks that round crossings come
out round (136000 crossings of lines and circles through whole-number
points, at all slopes and about five centres), and for snaps and the other
aids: every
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
snapped point where adding the difference would miss it. For trim and
extend: each case by hand (a boundary that crosses twice, a touching line,
a line a billionth inside and outside a circle, ends already on boundaries,
arcs through 0 degrees, polyline sides, lines in one line and arcs on one
circle, every refusal); 40000 random pairs of lines, arcs and circles, some
15000 of which can be trimmed or extended, with every meeting point
measured against the object and the boundary in twice the program's digits (on both within two roundings of the
largest number about), every new end of a line or an arc compared with it
to the last bit, and every arc's angles with its ends; an arc trimmed,
trimmed again and extended back, keeping its ends; trimmed ends
compared with the `int` snap; the command through its prompts, clicks,
typed points, refusals and `undo`; the marked piece and the dashed addition
in the drawn picture; and the four example scripts, the two typed ones at
three zooms. For offset: each case by hand (lines level, upright and on a
slope; circles and arcs in and out, and in by the radius; rectangles drawn
either way round; a slot; a D whose arc and chord meet at a corner; a
corner cut off that closes up at a known distance; a rounded corner; a
tab, and a tab at a step; a round bite whose corners have to be rounded;
two rooms and a passage; open polylines; every refusal; through a point
beside a side, past a corner and beside an arc); the least distance
between two sides against cases worked by hand; 3000 random closed
outlines of three to eight sides, three in ten of them arcs, with corners
20 to 100 from their middle, offset inside and outside by up to 30, some
2300 of which give a copy
(380 with sides closed up, 540 corners rounded): every copy is checked not
to cross itself, to be nowhere nearer the outline than the distance, to
have every point exactly the distance from some side carried on or some
corner, to be the larger or the smaller as asked, and against 300 points
each, where a point inside the outline and clear of every side carried on
must be inside the copy and a point outside a copy made round the outline
must be clear of the outline; the command through its prompts, clicks,
typed points, snaps, refusals and `undo`; and the three example scripts,
the typed one at three zooms. For fillet and chamfer: each case by hand
(lines square and on a 3-4-5 slope; each of the four corners of two lines
that cross; lines that stop short and that run past; a line and an arc
outside and inside it, and an arc that stops short; two arcs; a radius of
0; parallel lines; radii that do and do not fit; a touching line; the
corners of a polyline, its first vertex included, drawn either way round;
a side used up whole; a corner next to an arc side; chamfers by two
distances and by an angle; every refusal and its wording); 23000 arcs
made backwards from whole-number centres and touching points (15600
between two lines, 6600 between a line and an arc, 1550 between two
arcs), where asking for the arc has to give those very numbers; 60000 random pairs of lines and arcs with four cuts
each, of which some 90000 can be made: every touching point and the corner
are measured against the lines and circles the objects lie on (within 4
roundings of the largest number about), each object must end on its
touching point to the bit with its other end as it was, the arc must be
its radius from both touching points and head into each object there
with no kink, and a chamfer must have its lengths and its angle; 16000
random corners of polylines with arc sides, where every other side must
be as it was to the bit, an arc side cut back must stay on its circle and
the outline must run through the new arc without a kink; the command
through its prompts, clicks, typed points, refusals and `undo`; and the
three example scripts, the typed one at three zooms. For break, join and
explode: each case by hand (a line and an arc at a point and between two,
either way round; points on, off and past the object; a circle both ways
round; every refusal and its wording; lines in one line, arcs of one
circle, a plate and a slot from loose pieces in any order and direction, an
arc travelled backwards, open polylines joined on; gaps of a thousandth
and of one bit; overlaps of every kind; branches, rings with something
left over); 60000 random lines and arcs broken at the point nearest a
random point, of which 30000 can be: the two pieces share that point, keep
the ends the object had, and join back into the object bit for bit, in
either order; 20000 arcs between whole-number points about whole-number
centres, joined to a line at each end and exploded again, which have to
come back with the very centre, radius and ends; 20000 random polylines
with arc sides, exploded, shuffled, with lines turned round, and joined
again, 17000 of which make a polyline again (the others have a single side
or sides over each other): the vertices are the same bit for bit in the
same order, either way round, and the bulges the same to a rounding; the
commands through their prompts, clicks, typed points, snaps, refusals and
`undo`; and the six example scripts, the typed ones at three zooms. For
arrays: sums in decimal against the decimals themselves (12000 columns of
six rows of numbers, and 18000 of random ones); ten sines and cosines
against values worked out to 80 digits, to 30 digits; the steps of every
circle of 2 to 60 places against their mirror images, bit for bit; six
holes on a radius of 50 about the origin and about 100.1,50.2 against the
numbers nearest the true ones; 56 turned points against the same worked
out to 80 digits; every count from 2 to 400 all the way round (so many
different places, none on the original, each the mirror image of its
opposite number, each 50 from the centre to a rounding); rows and columns
in every direction, with lines, arcs and polylines; turned and unturned
copies of a key, and a circle carried by its centre against a turned one;
each refusal; 2000 random closed runs of lines, every copy of which has
to be closed bit for bit; the command through its prompts, defaults,
snaps, clicks and refusals; and the three example scripts, the typed one
at three zooms. Thirty-two tests in `tests/window.rs` open the real window under
`xvfb-run`: the example
scripts end to end (for `examples/list.cmd`, every line it prints, and that
the picture changes only where the slot is marked; `examples/snaps.cmd` at
two zooms 25000 times apart, with everything printed compared line for
line; `examples/snap-clicks.cmd` and `examples/tracking.cmd`, with what they
list and the marker and the guide in their pictures; `examples/copy.cmd` at
two zooms, with what it lists compared line for line;
`examples/select-clicks.cmd`, with the crossing box, the marked and the
selected objects in its picture; `examples/trim.cmd` and
`examples/extend.cmd` at two zooms, with every line they list;
`examples/trim-refused.cmd`, with its six refusals, its exit status and the
drawing listed the same before and after; `examples/trim-clicks.cmd`, with
what it says and the marked piece and the boundaries in its picture;
`examples/offset.cmd` at two zooms, with every line it lists;
`examples/offset-refused.cmd`, with its six refusals, its exit status and
the drawing listed the same before and after; `examples/offset-clicks.cmd`,
with what it says and the marked slot and the dashed copy in its picture;
`examples/fillet.cmd` at two zooms, with every line it lists;
`examples/fillet-refused.cmd`, with its ten refusals, its exit status and
the drawing listed the same before and after; `examples/fillet-clicks.cmd`,
with what it says and the marked plate and the dashed arc in its picture;
`examples/break.cmd`, `examples/join.cmd` and `examples/explode.cmd` at two
zooms, with every line they list before and after;
`examples/break-refused.cmd` and `examples/join-refused.cmd`, with their
eight and eleven refusals, their exit status and the drawing listed the
same before and after; `examples/break-clicks.cmd`, with what it says and
the marked quarter of the circle in its picture; `examples/array.cmd` at
two zooms, with every line it lists; `examples/array-refused.cmd`, with
its ten refusals, its exit status and the drawing listed the same before
and after; `examples/array-clicks.cmd`, with what it says and the three
dashed copies in its picture), a
script with
mistakes, a script of refused shapes whose picture must not change,
`tests/drive_select.sh`, where `xdotool` clicks an object, Shift-clicks it,
drags a window and a crossing box (the screen is checked while the button
is down), moves by a snapped click and presses Delete and Escape,
`tests/drive_trim.sh`, where `xdotool` clicks two boundaries, ends the
choosing with the right button, trims a line and a circle and extends a
line with clicks (the screen is checked for the marked piece and for the
dashed addition), `tests/drive_offset.sh`, where `xdotool` clicks an
object and a side, is refused a circle offset inward by its radius, undoes
and offsets through a clicked point (the screen is checked for the marked
object and the dashed copy), `tests/drive_fillet.sh`, where `xdotool`
fillets two lines and a corner of a rectangle with clicks, undoes,
chamfers another corner and is refused a radius that does not fit (the
screen is checked for the two marked lines and the dashed arc),
`tests/drive_break.sh`, where `xdotool` breaks a line at a crossing with
two clicks and the right button, takes a piece out of it and undoes,
breaks a circle, selects a rectangle with a click, explodes it, drops a
side with Shift and joins the rest, and is refused a join that is not end
to end (the screen is checked for the marked piece),
`tests/drive_array.sh`, where `xdotool` selects a hole with a click, gives
the centre of the flange with a click, types 6 and takes the rest with the
right button, then carries a key round unturned by a clicked corner (the
screen is checked for the three dashed copies), and
`tests/drive_window.sh`, where `xdotool` types, clicks, scrolls and drags,
snaps a click onto the corner of a rectangle, types a length with the mouse
on a polar guide, lists a circle by a click and scrolls the history with
PageUp and the wheel; the snapshot is compared with the X server's copy of
the window, and the screen is checked for the rubber band, the snap marker,
the polar guide, the marked circle and the scrolled history. Those thirty-two need
`xvfb-run`, `xdotool`, `xwd` and ImageMagick.

## Known limits

- A drawing cannot be saved or opened yet; a script is the only way to
  rebuild one. `quit` and the close button do not ask first.
- Every change redraws the whole window. Measured when the first window was
  built, not since: 0.3 ms empty
  and 3 ms with 2000 lines at 1280x800; 46 ms with 2000 lines visible at
  3840x2160. The drawing layer is not cached yet.
- An arc ends on the points it was given, but its centre and radius are
  worked out from them, so those points can be a few parts in 10^15 off the
  circle the centre and radius describe (`list` shows all of them in full).
  The arc is drawn from its centre, radius and angles; the difference is
  far below a pixel at any zoom the view allows.
- `offset` gives back one outline or none. A polyline whose copy would
  come apart into several (two rooms once the passage between them has
  closed) or would have a hole cut off from it is refused, not split. The
  check that a side left out has really closed up tries 16 places along
  it, so a piece shorter than a sixteenth of a side could be missed there;
  the other checks are exact.
- A sharp corner of a polyline stays sharp in a copy outside it, however
  far that carries the point: at a corner of 10 degrees the point is 11
  times the distance away. There is no limit at which it is cut off.
- A polyline's copy through a point goes through it exactly only where the
  side beside the point is level or upright; otherwise to a rounding.
- While `offset` asks for a side, the copy is worked out on each mouse
  move: 1 to 2 ms for a polyline of 200 sides, 50 to 70 ms for one of 2000
  sides and 240 ms when 800 of those close up, measured in a test build.
  `undo` reaches back only as far as the running command.
- `fillet` and `chamfer` take two lines or arcs, or two sides of one
  polyline that share a corner. A circle, a polyline together with another
  object, and a line and an arc that do not meet (where an arc between
  them could still be drawn) are refused. There is no way to do all the
  corners of a polyline at once, nor to change the radius of a corner of a
  polyline that is already rounded: its two straight sides no longer share
  a corner. Lines filleted a second time leave the first arc behind.
- The points where a fillet touches are right to the rounding of the
  largest number about and come out round where the corner is between
  round numbers. Two cases are known to the less: an arc that fits inside
  another with nearly the same radius, whose touching point depends on the
  direction between two centres that are close together; and a corner of a
  polyline next to an arc side, whose centre is itself worked out from the
  side's ends and bulge.
- `undo` in fillet and chamfer reaches back only as far as the running
  command.
- `break` cuts lines, arcs and circles, not polylines: a polyline has to
  be exploded first and the side broken. `undo` in break reaches back only
  as far as the running command; `join` and `explode` have no undo but
  each other.
- `array` has no undo: the report names the copies, and `select` and
  `delete` take them out. Rows and columns run along X and Y only. Nothing
  is shown before an array is made except the copies that are carried
  round unturned, while their point is asked for. A closed outline turned
  onto itself (a square about its own middle by quarter turns) is not
  noticed, and its copies lie on it; only a circle about the centre and a
  line through it are refused.
- Only `array` works in decimal and rounds once. `move` and `copy` add a
  typed distance to each coordinate as the numbers are stored (0.1 moved
  by 0.2 is 0.30000000000000004), and a point typed as `50<30` is 50 times
  the cosine as the machine has it, 43.30127018922194, a step above the
  nearest to the true number.
- `join` joins ends that are the same point bit for bit and has no
  distance within which it closes a gap. It makes one object of the whole
  selection or nothing: it does not pick out the pieces that do join, nor
  make several objects of several runs. It joins end to end only, so two
  lines that cross are not broken for it.
- A polyline keeps no centre for an arc side. An arc that goes into a
  polyline by `join` and comes out by `explode` has its ends bit for bit,
  and its centre and radius bit for bit if they are numbers of nine
  decimals or fewer; otherwise to a rounding. A polyline that revisits a
  point (an open one brought back onto its first vertex, a figure of
  eight) does not come back from its sides as it was: the first joins as a
  closed outline, the second is refused for the four ends on one point.
- Meeting points are right to the rounding of the largest coordinate about
  (measured: within two such roundings of both objects), not to the
  rounding of the point itself. A short line trimmed at 1,1 by a boundary
  whose ends are a million away is cut within a few times 1e-10 of the true
  place.
- Trim and extend change lines, arcs and circles. A polyline can be a
  boundary but is not trimmed or extended. A boundary has to reach the
  place where the end arrives: there is no carrying on of the boundary
  itself. A piece is pointed at one click at a time; there is no fence or
  box over several.
- `undo` in trim and extend reaches back only as far as the running
  command. After Enter a trim cannot be taken back, like a delete.
- While trim or extend asks, the piece under the mouse is worked out
  against every boundary on each mouse move: 0.6 to 0.9 ms with 2000
  boundaries, measured in a test build.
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
editing (rotate, mirror, scale), layers, dimensions and text, then DXF
and printing. Entities stay a plain enum in `drawing.rs`; undo will replace
the bookkeeping `line` and `polyline` do for themselves, and has to restore
the selection along with the drawing.
