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
| `drawing.rs` | the drawing: a list of entities in world units (line, circle, arc, polyline, the three kinds of dimension: a distance, a radius or diameter, an angle; text; hatch; and leader), their length, area and distance from a point, the layers and which one each entity is on, picking; the number each entity keeps, what each dimension is attached to, each hatch tied to and the arrow of each leader on, and bringing all three up to date with it; the blocks, with each of their parts kept on its layer and in its dimension style |
| `drawing/file.rs` | minicad's own file format: the drawing written out as text with everything it holds and every number to the last bit, and read back from it as it was, or the line at which a text is no drawing and why; writing a file whole and reading one |
| `drawing/dxf.rs` | DXF for other programs: the lines, circles, arcs, polylines and text of the drawing and its layers written as Release 12 text, every number in full, with what was left out counted |
| `region.rs` | closed areas: the map of the plane that lines, arcs and circles make where they meet, the areas they shut in with the holes in each, which area a point is in, and the gaps that keep a point from being in one |
| `hatch.rs` | a hatch: where a level line crosses its outlines, and from that whether a point is in it, the lines it is ruled with and its area |
| `block.rs` | a block: its name, its base point and the objects it is made of, each as it was drawn, with its layer and what it has of its own; the parts where they are when the block is put at a point; what the name of a block may be |
| `leader.rs` | where on the outline of a shape the arrow of a leader is, and where that place is once the shape has been moved, scaled, stretched, cut or made over |
| `stroke.rs` | the font of the drawing: each character as runs of straight strokes, how wide a text is, and the strokes of one written from a point in a direction |
| `text.rs` | a text: the strokes and the boxes of its lines from its point, height, angle and justification; the codes of the three signs; why a line or a height cannot be |
| `dimension.rs` | a dimension: what it reads, where its dimension line runs, and the strokes it is drawn with (extension lines, dimension line, arrowheads, digits); the same for a radius or a diameter and for an angle, with which of the four angles between two lines a point is in; every size and every number in it is the style's |
| `dimstyle.rs` | a dimension style: the size of the arrowheads, the height of the text, the gap, the decimals and the units; a length or an angle written as a style says, rounded in decimal, in millimetres or inches, as a decimal or a fraction; what each setting can be and why a value cannot; a step of each |
| `layer.rs` | a layer: its name, colour, lineweight, line type and whether it is on, frozen and locked; the colours that have names; what a layer name may be |
| `props.rs` | what an object has of its own in place of its layer's colour, lineweight and line type; how it is drawn with the two put together; what a selection has of each in common; the choices a step goes round |
| `lineweight.rs` | the lineweights there are, in millimetres; how a word is read as one, and why a whole number of pixels is not; how many pixels wide each is drawn |
| `linetype.rs` | the line types and their patterns in drawing units; the dashes fitted to an object of a given length at a given line type scale, how they lie for `list`, and the zoom below which they are not drawn |
| `intersect.rs` | where lines, arcs and circles meet, and where one carried on past its ends would meet another; whether an outline crosses itself |
| `snap.rs` | object snaps: the exact end, middle, centre, intersection, perpendicular, tangent or nearest point for a mouse position, or the nearest of a kind to a typed point |
| `track.rs` | grid snap, ortho and polar tracking: the point on the grid, level or upright from the last point, or on the guide the mouse is near |
| `select.rs` | what a selection window or crossing box takes, the object nearest a typed point, an entity moved from one point to another, and one with only its points in a box moved (stretch) |
| `trim.rs` | what a line, arc or circle becomes when a piece is cut off at its boundaries or an end is carried on to one, or why it cannot be done |
| `offset.rs` | the copy of a line, an arc, a circle or a polyline a distance to one side of it or through a point, or why there is none |
| `corner.rs` | what two lines or arcs, or two sides of a polyline, become when the corner between them is rounded with an arc or cut off with a line, or why it cannot be done |
| `split.rs` | what a line, an arc or a circle becomes when it is broken at a point or between two, or why it cannot be done |
| `join.rs` | the one line, arc or polyline that objects meeting end to end make, or why they make none; the sides a polyline comes apart into |
| `array.rs` | the copies that make objects into rows and columns or into so many round a centre, or why there can be none; objects turned about a point and made so many times the size, for `rotate` and `scale` |
| `exact.rs` | sums in decimal and turns worked out to about 32 digits, so that a result is rounded once: what `array.rs` works with |
| `listing.rs` | the text `list` prints for an entity |
| `view.rs` | world to pixel mapping, zoom about a pixel, pan, fit, grid spacing |
| `commands.rs` | the command line: what a typed word or a click means right now; the selection |
| `commands/props.rs` | the `properties` command and the clicks of the properties panel |
| `commands/layers.rs` | the `layer` command, the clicks of the layer panel, and the refusal every command gives for an object on a locked layer |
| `commands/matching.rs` | the `match` command: the layer and the properties of one object given to others, all of them or those named after `only` |
| `commands/dimstyles.rs` | the `dimstyle` command and the clicks of the dimension style panel |
| `commands/texts.rs` | the `text`, `mtext` and `textedit` commands |
| `commands/hatches.rs` | the `hatch` command, the gaps it rings, and what is said of a hatch that could not follow its boundary |
| `commands/leaders.rs` | the `leader` command, and what is said of a leader that was moved off its shape or whose shape is gone |
| `commands/blocks.rs` | the `block` and `insert` commands, an inserted block exploded into its parts, what is refused of one, and whose objects keep a layer or a dimension style from being deleted |
| `commands/dims.rs` | the `dim`, `dimradius`, `dimdiameter` and `dimangular` commands, `stretch`, `rotate` and `scale`, and the call that brings dimensions up to date after every word and click |
| `app.rs` | everything but the window: drawing, view, commands, typed text, mouse, the selection box being dragged, layout, the rows of the layer panel, of the dimension style panel and of the properties panel, history scrolling |
| `history.rs` | wraps history lines to the width of the panel |
| `canvas.rs` | a picture in memory: rectangles, smooth lines, circles and arcs, solid or in a pattern of dashes, text |
| `font.rs` | the 5x9 screen font of the window |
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
is one of four with two bulges of 1. A dimension is two points, a point its
dimension line goes through, and whether it measures across, up or along;
a radius or a diameter is a centre, a radius and the place of its text; an
angle is two lines, each by two points, and a point on its arc (see
Dimensions below).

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
between them. Where the name of a layer is asked for, that holds for a
word typed by itself only: a word that follows `layer` and its option on
one line is the name, whatever else it could be, so `layer delete HATCH`
is about a layer also when there is none of that name, now that `hatch`
is a command. After a mistake the rest of the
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

**Layers.** A layer is a name, a colour, a lineweight, a line type and three
switches (`layer.rs`). The drawing keeps the layers in the order they were made,
with `0` first and always there, the place of the current one, and for
each entity the place of its layer.

*Where the layer of an entity is kept.* In a list of its own beside
`entities` (`Drawing::places`), not inside `Entity`. An entity stays plain
geometry, which is what the geometry modules take and return and what
every test builds; a layer is where it is filed. The two lists are kept in
step by the only calls that add or take away (`Drawing::add`, `add_on`,
`pop`, `remove_all`), which the commands use for every change of length;
changing an entity in place, as trim and move do, leaves its layer alone
without being told. An entity that has no number yet is on layer `0`, so a
test that pushes straight onto `entities` still means what it meant, and
the next `add` brings the lists into step. A test plays every script in
`examples/` and checks after each line that every entity has its number.

*What each switch does* comes down to two questions, asked of an entity by
its place: `Drawing::seen` (its layer is on and not frozen) and
`Drawing::open` (seen, and not locked).

- Only what is seen is drawn, pointed at or snapped to. `Drawing::pick` (a
  click), `select::nearest` (a typed point), `select::in_box`, `snap::find`
  and `snap::nearest_of` pass over the rest, so every command that points
  gets this from the one place it already asked. Typed points and typed
  snap words obey it as clicks do: what is hidden is not meant.
- Only what is open is selected or changed. A box takes open objects and
  the report counts the locked ones it left. A click or a typed point may
  land on a locked object, and then the command says so in one sentence
  that names the object, its layer and the way out (`Commands::barred`)
  and changes nothing: that tells more than `Nothing there.` about an
  object in plain sight. `barred` is asked in the five places an object
  comes in by pointing: the selection (`pick_one`), `fit` for trim and
  extend, the object of `offset`, `corner_at` for fillet and chamfer, and
  `break_pick`. Everything else acts on the selection, which cannot hold a
  locked object: besides `pick_one`, `tidy` drops what is on a locked or
  frozen layer, and it runs before every typed line and every act on the
  selection, so a layer locked after its objects were selected is safe too.
- A locked object does not stand in the way. Within reach of a click an
  open object is taken before a locked one however much nearer the locked
  one is; for a typed point, which has no reach, the nearest that is seen
  is meant, and of two equally near the open one.
- `list` only reads, so it takes a locked object and marks it.
- Off and frozen differ in what still counts them. A layer that is off is
  hidden and nothing more: `select all` takes its objects (and says how
  many cannot be seen), they stay selected when it is turned off, and
  `zoom extents` shows room for them. A frozen layer is out of the drawing
  until thawed: nothing selects it and `Drawing::bounds` leaves it out.
  These are the rules AutoCAD has; the point of having both is that
  moving everything can take a hidden layer along or leave a frozen one
  behind.

*The current layer* is never off or frozen (`layer off`, `freeze` and `set`
refuse what would make it so; a star leaves it out), so that what is drawn
is seen. It may be locked: new shapes are added to it and are locked from
then on, and `layer lock` says so. Refusing that would get in the way of
the usual order, where the layer just finished is the one to lock.

*Where new objects go.* What a drawing command makes is on the current
layer. What an edit makes is on the layer of what it was made from: a
copy, each copy of an array (the copies come back from `array.rs` as the
selection over and over, so the k-th is on the layer of the k-th of the
selection, counted round), an offset, the piece beyond a trim or a break,
the sides of an exploded polyline. A joined object is in the place of the
first of its pieces and on its layer. The arc of a fillet or the line of a
chamfer is on the layer of its two objects if that is one layer, otherwise
on the current one.

*The command.* `layer` takes one option, what the option needs, and ends,
so that each line of a script begins with `layer` and the options `list`
and `delete`, which are also commands, are only ever read straight after
it. It is not one of the settings that give the running command back: a
layer locked or deleted under a half-finished `trim` would leave that
command holding objects it may no longer change. `layer new` makes the
layer as soon as it has the name and then asks for the colour, the lineweight
and the line type as changes to it, so a name alone on a line is a whole
command and the next line's command takes over from the questions. However
the words are split over lines, the making is reported once, and only when
the line it is on has been taken to its end (see below). The line type
is asked for when the lineweight was asked for, and read from the line when it
is there; a line that stops at the lineweight ends the command, as it did
before there were line types, so that `layer new DIMS green 0.18` in a script
or from habit does not leave a question behind it.

*A refused line changes nothing.* The words of a line are handled one at
a time, and each does its work as it is read, so `layer new OLD red 2`
had made OLD, red, before the 2 was refused, and a script that went on
used a layer its author never got. Now `Commands::submit` takes a copy of
how the objects are filed (`Drawing::filing`: the layers, the current one,
each object's layer and what it has of its own, the line type scale)
when a line begins in `layer` or `properties`, or when the first of
`layer`, `properties` and `ltscale` starts on it, and puts it back
(`Commands::put_back`) if a later word of the line is refused, or if a
word is left over when the command has ended that is not another command.
The selection and `layer panel` go back with it, what was said of the
changes is taken out of the history, the prompt is the one the line began
at, and the complaint ends with what was undone. Checking each line before
doing anything would have needed every option to be written twice, once to
check and once to do; putting back needs nothing of the options, so one
added later cannot forget it. The copy is the lists of places and of
properties, not the shapes: these commands change no shape, and a command
that does ends the keeping (`Commands::start`), so a line that goes on to
draw keeps what `layer` did before it. Two filings are equal only if
nothing differs, which is what tells a line that changed nothing (its
complaint is left as it was, and the question is asked again) from one
that has to be taken back. It stops at these three commands on purpose.
A line of points is not one change but several, each valid when it was
given, and a command that draws or edits keeps what it did before a wrong
word: the word is said to be no point, the same question is asked again,
and the sides already drawn stay. That was asked about and settled so: it
is what a drafter used to AutoCAD expects of a typing mistake half way
round an outline, and taking the outline back would make every mistake
cost the whole line.

*Renaming and deleting.* A layer is deleted only when nothing is on it,
and `layer delete NAME OTHER` makes that so first: the objects of NAME go
on OTHER and then NAME goes. Deleting the objects with the layer was not
considered: a layer is a way of drawing things, and taking a way of
drawing out of the list should not take the things. Typed without OTHER
it is refused, and says what to type, since a script that deletes a layer
it thinks is empty has to be told when it is not; clicked in the panel it
asks instead, because there the next click can answer. The word after the
name is the other layer unless another command starts there, which is
known by looking one word ahead (`Commands::next_word`), so `layer delete
A NOPE` complains of NOPE as a layer and not as a command. A locked layer
neither takes objects nor gives them up, by the rule `layer put` already
had: what is on a locked layer is not changed, and the layer it is on is
part of it. A frozen or hidden one does both, and the report says what
came into view or went out of it. The objects keep what they have of
their own.

*The layer of an object.* `layer set` reads a point where it reads a
name, and takes the layer of the nearest object that is seen, as `select`
takes the nearest for a typed point; a click takes the object under the
mouse, as `list` does, locked or not, since nothing is changed in it. A
name cannot hold a comma, `<` or `@`, so a point is never mistaken for
one. It was put in `layer set` and not made a command of its own because
it answers the same question, which layer, and so the panel's rows, a
typed name, a typed point and a click are four answers to one prompt.

*The panel.* A column at the right of the drawing area, drawn by
`render.rs` from `App::layer_rows`, which is also what a click is tested
against, so a row is clicked where it is drawn. A click becomes the typed
line it stands for (`Commands::layer_click` submits `layer off HIDDEN`):
one path for the mouse, the keyboard and a script, and the history shows
what the click did. It is shown when the drawing has a layer besides `0`
(or as `layer panel` says), and then the status bar names the current
layer and `list` names each object's. A drawing with no layers of its own
therefore looks, lists and scripts exactly as it did before there were
layers: no existing script, picture or pixel in a test moved. When the
panel comes or goes the view's centre is shifted by half the change in
width, so the drawing stays where it is on the screen and the panel
covers or uncovers its right-hand part. A window narrower than twice the
panel keeps all its width for the drawing.

*Its buttons.* Rename, Delete and Set by object are one row at the foot of
the panel (`App::layer_buttons`), which costs the rows one layer and moves
none of them: a mark more in every row would have made the panel 48
pixels wider and moved the drawing area of every picture and every click
script. A button types `layer rename`, `layer delete` or `layer set` and
leaves the command asking for a name, and while `layer` asks for a name a
click anywhere in a row is that name (`Commands::layer_click`), the lamp
and the padlock included: with a question standing, the row is being
pointed at, not switched. So there is no state in the panel itself, no
row that is "selected"; what is lit is whatever the command line is
asking, and Escape, Enter and typing behave as they do for the typed
command. A second click on the lit button is Escape.

*Lineweight* is in millimetres, one of the 21 values drafting uses from
0.13 to 2.11 (`lineweight.rs`), kept in hundredths so that two of them are
equal or not without rounding. It replaced a width in pixels, 1 to 8,
which said nothing about the drawing: a weight is what a plotter and
another program read, and a pixel is neither. Only listed values are
taken. A free number would be easier to type and would let 0.26 and 0.25
sit side by side in one drawing as two weights nobody meant.

*A whole number is refused,* from 1 to 8 with no decimal point and no
`mm`, though 1 and 2 are on the list. That is how a width in pixels was
typed, in every script written before, and `layer new OUTLINE white 2`
must not turn into an outline of two millimetres without a word. So one
and two millimetres are written `1.0` or `1mm`, the refusal says so, and
it names the list. The line is refused as a whole, so an old line makes no
layer: the script ends with exit status 1 and the line to change, and
every later line that names the layer says there is none, which is the
truth. The word `width` is still read where `lineweight` is, since it
is the number that was wrong and not the word.

*On the screen* a line is 4 pixels wide for each millimetre at any zoom
(`Lineweight::pixels`), and not under 1: 0.25 mm is one pixel and 0.5 two,
which is what the plate's thin and thick lines were in pixels, so its
pictures did not change. The width is not rounded to whole pixels: the
renderer smooths a part of a pixel, and 0.35 at 1.4 pixels is a little
heavier than 0.25, where rounding would make the two the same and 0.4
suddenly twice 0.35. Everything lighter than 0.25 is one pixel, since
under that a line breaks up. A weight is not scaled with the zoom: there
is no paper yet, and a line that grew with the view would hide what is
beside it when zoomed in.

*`lwdisplay`* turns that off: every line one pixel, whatever its weight
(`Commands::drawn_width`, which is all the renderer asks). It is a
setting of the view, kept with ortho and the snaps and not in the
drawing, and typed while a command runs it leaves the command going. The
samples in the layer panel and the properties panel keep their weights
while it is off: with the drawing thin, they are where the weights can
still be told apart. A selected or marked object is drawn one pixel wider
than it is drawn otherwise, so it shows on a heavy line as it does on a
light one. A colour too dark to show on the background is refused.

**Line types.** A layer is continuous, hidden (dashes) or center (a long
dash and a short one in turn), and its lines, arcs, circles and polylines
are drawn so (`linetype.rs`). The type belongs to the layer, like colour
and width: one place to change how every hidden edge looks.

*The pattern is in drawing units, times a scale.* A hidden line's dashes
are 6 units and its gaps 3, a centre line's long dashes 15 and its short
ones and gaps 3, multiplied by the line type scale of the drawing
(`Drawing::ltscale`, set by `ltscale`) and by the object's own
(`Own::scale`, set by `properties scale`). The first version measured the
pattern in pixels, so that it never closed up or stretched, and its dashes
slid along the object and changed in number with every step of the wheel.
That is wrong for a drawing: a dash is part of it, like the line it
breaks, and a hidden edge has to show the same dashes whatever it is seen
through. So the dashes of an object depend on its length, its line type
and the two scales, and on nothing of the view (`LineType::fit`, in units
of the pattern; `LineType::on_screen` multiplies by the zoom at the end).
Panning does not move them either: the pattern is measured from the
object's own start, and `Canvas::line` clips a long line to the picture
first and keeps how much it left off. The proportions are those the pixel
patterns had: a hidden dash twice its gap, a centre line's long dash five
times its short one. The sizes suit a drawing a few hundred units across,
like the 200 unit plate of the examples, where a hidden edge a hundred
units long has about a dozen dashes; one in metres or in thousands of
units wants another scale.

*Two scales, and they multiply.* The drawing's is for the size of the
drawing; an object's is for the one centre line that is too short for the
pattern everything else has. An object's scale is kept with what else is
its own, so a copy has it, and 1 is stored as none: it is not a layer's to
give, so there is no `bylayer` for it, and a layer has no scale. A scale
is more than 0, and between a millionth and a million so that the product
with a zoom stays a number; nothing, less than nothing and words are
refused, by `ltscale` and by `properties scale` in the same sentence.
`ltscale` is a setting, like `snap`: typed while a command runs, the
command carries on.

*From too far off, unbroken.* What the pixel pattern bought was that a
dashed line never closed up. In units it does, so an object is drawn whole
once its shortest dash or gap would be under 2 pixels (`least_on_screen`):
that is the least that shows as a gap once the ends of the dashes are
smoothed, and under it a row of dashes is a gray smear that reads as
neither. Each object is judged by its own fitted pattern, so objects do
not all change at one zoom, and the change is a jump, not a fade. `list`
gives the zoom for the object it lists, since it cannot be read off the
drawing. From close to nothing is done: one dash across the window is the
drawing as it is.

*It is fitted to each object* (`LineType::fit`, from the object's length
in units of the pattern): scaled a little so that the length takes a whole
number of rounds, and for an open object one dash more, so it begins and
ends with a whole dash. Leftovers at the ends are what make dashed
drawings look careless: a line that stops in a gap looks shorter than it
is, and two centre lines must cross in a dash, which they do when each is
whole dashes and gaps either side of its middle. The number of rounds is
the one that changes the size by the smaller factor, not the nearer whole
number, which would stretch more readily than shrink; from two rounds up
the size stays within a fifth of what the pattern says. A circle or a
closed polyline takes whole rounds and begins half way along a dash, so it
closes without a seam and the first vertex is drawn from both sides. So
the dashes of an object are about what the scale says and not exactly:
doubling the scale gives about half as many, about twice as long.

*Short objects.* Below one round and a dash the pattern is shrunk, down to
a third. Under that a centre line still keeps its short dash and its gaps
at a third and takes the length out of its two end dashes, down to twice a
gap each: the crosses on small holes are the centre lines that matter
most, and at a scale that suits the rest of a drawing they would
otherwise be the first to be drawn whole. Shorter than that the object is
unbroken at any zoom. This is where the pattern does not follow the scale:
a short object at a large scale has smaller dashes than the scale says,
and that was kept because the other choice, an edge that is hidden but
drawn whole, says something false about the part. Their smaller gaps do
close up sooner as the view goes out.

*A polyline has one pattern*, laid along all of it: each side is drawn
with the pattern begun where the side before left off (`Dash::phase`). A
side that is an arc is drawn counterclockwise whichever way the outline
goes round it, so for one that turns right the pattern is laid from its
far end (`Dash::back`). Round the start of an arc the pattern is that of
just before the start, so a dash that reaches a corner from the side
before is met there. The other choice, a pattern of its own on each side,
puts a dash on every corner but breaks the rhythm at each one and leaves
short sides solid; running on was asked for, and it is what makes a slot
or a rounded outline read as one line. A corner may fall in a gap.

*A heavy line* has the pattern any other has: its width is pixels on the
screen and the pattern is the drawing's. Its gaps have to be half the
width it is drawn with before it is drawn in dashes, or they would be
nicks in it; with lineweights not shown it is one pixel wide and goes as
a light line does. The
samples in the two panels are not objects of the drawing: they are drawn
at two pixels a unit of the pattern whatever the zoom and the scales
(`LineType::sample`), a quarter longer for each pixel of width. Selected
and marked objects are
drawn over the same dashes, so the selection does not hide the line type.
Picking and snapping know nothing of dashes: a gap is part of the object.
The rubber band keeps its own even dashes, begun again on each side.

**Properties.** An object takes its colour, its lineweight and its line type
from its layer unless it has one of its own (`props::Own`, three options,
`None` for the layer's, and a fourth for its line type scale, `None` for
1). `Drawing::look` puts the two together, with the drawing's line type
scale times the object's, and it is the only thing `render.rs` asks, so
nothing drawn can forget one of them.

*Where it is kept.* In a third list beside `entities` and the layers'
places (`Drawing::owns`), for the reason the layer is: an entity stays
plain geometry. The same four calls keep it in step, and an entity with no
entry has nothing of its own. What is made from an object is filed as the
object is, layer and own together (`Drawing::add_like`, or `filed` and
`add_filed` where the copies are made after the originals may have moved):
a red line copied or arrayed gives red lines. The piece of a fillet or a
chamfer takes what its two objects both have the same
(`Own::shared_with`), by the rule that already chose its layer.

*`bylayer` is a value, not the absence of one.* A selection where every
object takes its layer's colour has one value for colour, `bylayer`, even
if the layers are of different colours; it varies only when some objects
have a colour of their own and some do not, or have different ones. That
is what can be set, so that is what is compared. What the objects look
like is a second question (`Summary::look_color` and the others), and the
panel answers it with the sample: a patch of red beside `varies` says the
objects are all drawn red though they come by it differently, and no
sample beside `bylayer` says their layers differ.

*The command* acts on the selection, as `move` does, through the same
choosing when there is none (`Edit::Properties`), so a locked object is
refused there in the sentence every command uses. One thing to change, its
value, and it ends: each line of a script is whole, as with `layer`. A
value that is none is refused and asked for again; it is an error, so a
script stops there with exit status 1.

*A locked layer takes nothing.* `properties layer` and `layer put` are one
function (`Commands::put_selection`), and it refuses a locked layer. Until
now `layer put` allowed it and dropped the objects from the selection:
that changed what was on a layer that is locked so that it is not changed.
New shapes still land on a current layer that is locked; that was left as
it is, since it is how an outline is finished and then locked. A layer
that is off or frozen still takes what is put on it, with the report
saying that it is now hidden.

*The panel* is the foot of the layer panel's column, shown with it, and
its rows are worked out once (`App::prop_rows`) for drawing and for
clicks alike. A click is the typed line it stands for
(`Commands::prop_click`), as in the layer panel: one path, and the history
says what happened. There are no fields to type in, so a value is changed
by stepping: the arrowheads go round the choices (`props::choices`), and a
click on the value itself asks at the command line for what stepping
cannot reach. A line type scale has no list to go round, so its
arrowheads double and halve it (`props::step_scale`), which reaches the
scales that are wanted in a few clicks from 1. Stepping the layer passes over layers that are off, frozen
or locked: a step onto one would be refused or would hide the selection,
and the next click would then have nothing to act on. The panel is not
shown on its own when the layer panel is not: appearing with a selection
would move the drawing area under the mouse in the middle of selecting,
and would change every picture and click script made before it.

*What is not there.* A selected object is drawn in the colour of the
selection, so a change of colour shows in the patch and not in the
drawing until the object is let go of. Drawing the selection as a rim
round the object's own colour would show it; that changes how every
selection looks, and was left for its own piece of work.

**Matching.** `match` gives objects the layer of another one and what
that one has of its own (`commands/matching.rs`). It is `properties` done
five times with the values read from an object, and the name `matchprop`
is read for those who type it from habit; `match` is the name because the
third line of `help` had room for no more.

*Source first, then targets, one at a time.* The command points at
objects the way `trim` and `offset` do, by a click or a typed point, and
keeps asking until Enter, with `undo` for the last one. It does not act
on the selection, as `properties` does: the selection would have to be
made before the source is known, and the source is the thing most likely
to be in it by mistake. A typed point takes the nearest object however
far, as `select` does, and a click the one under the mouse.

*What is copied is the setting, not the look.* A target gets the source's
`Own`, field by field, and its layer; `bylayer` is copied as `bylayer`.
With all five copied the target is filed exactly as the source is, so it
is drawn exactly as the source is, whatever the layers do later. With
some of them copied and not the layer, `bylayer` can come to something
else on the target's layer. Copying the look instead (the colour the
source is drawn in, as the target's own) would make `only color` do what
the word suggests, but it would also turn every `bylayer` into a fixed
value that no longer follows its layer, quietly, and would differ from
the program this is modelled on. So the setting is copied, and the report
says what `bylayer` comes to where the layers differ (`line type bylayer
(continuous on DIMS)`).

*Only some.* `only` and a list of names, ended by the first word that is
not a name, so that one line can say what to copy and go straight on to
the points (`match 16,56 only color type 100,-20`). Typed alone it asks
and takes names until Enter. It is a setting of the command and not of
the program: the next `match` copies everything again, so a script does
not depend on what was typed before it.

*Locks.* The source is read, and reading is what a locked layer allows,
so a locked source is taken and the mouse marks it. A target is changed,
so a locked target is refused by `Commands::barred`, like every other
change. That leaves a target sent onto a locked layer by a locked
source. `properties layer` and `layer put` refuse a locked layer, on the
rule that a locked layer takes nothing. Here the layer is copied and the
target ends up locked, because the request was that the targets take the
source's layer and that a locked source is fine, and because a match
that silently left the layer out would not look like its source. The two
differ, then, and it is said at both ends: when the source is picked,
and when a target lands on the locked layer. `undo` does not ask about
the lock, since it only takes back what this run of the command did.

*It is an edit, not a setting.* A wrong word in the middle of a line is
refused and what the line did before it stays, as with `trim`; the
keeping that `layer` and `properties` have ends when `match` starts.

**Dimensions.** A dimension is an entity like the others: it is on a
layer, has properties, is selected, moved, copied and deleted, and `list`
reads it. `Entity::Dimension` holds the two points it measures between, a
point its dimension line goes through and a `Measure` (`Level`, `Upright`,
`Aligned`). It holds no number. What it reads is worked out from the two
points (`dimension::measure`) whenever it is drawn or listed, so the
number on the drawing cannot differ from the points under it; and across
and up it is a difference of two stored numbers taken in decimal
(`exact::total`), so 0.3 less 0.1 reads 0.2. It is written as the
dimension's style says (see Dimension styles below): in `Standard`, the
style every drawing starts with, to 9 decimals, as `list` gives a
length, because that is what "exact" has meant everywhere else in the
program.

*What is drawn* is worked out in `dimension::layout`, in drawing units,
as plain segments: an extension line from 1 off each point to 1.5 past
the dimension line, the dimension line, an arrowhead at each end
(outside, with tails, when the line is shorter than three of them), and
the number in strokes, centred above the middle of the line
and read from the left or from below. The length of the arrowheads, the
height of the number and its distance from the line are the style's: 3,
3.5 and 1 in `Standard`. Picking, selection boxes, `zoom
extents` and the renderer all use those segments, so a dimension is
picked where it is drawn. The digits are a stroke font of twelve
characters (`0` to `9`, `.`, `-`) on a grid 4 by 6; letters, and with
them `text`, are still to come. Sizes are in drawing units, like the
dashes of a line type, and suit a drawing a few hundred units across. A
dimension is drawn unbroken whatever line type its layer has: dashes
would break up its digits.

*How a dimension knows what it measures.* Until now an object was known
only by its place in `entities`, which changes whenever something before
it is deleted. So every entity now has a number that it keeps for as
long as it is in the drawing and that no other entity ever gets
(`Drawing::ids`, in step with `entities` like the layers and kept by the
same calls; changing an entity in place, as trim, move and stretch do,
leaves it its number without being told). Beside each dimension the
drawing keeps, for each of its two points, a `Tie`: the number of an
object and a point of it with a name (`On`: the first or second end of a
line or an arc, the nth corner of a polyline, the centre of a circle or
an arc). A point with no tie is free. This is kept beside the entity and
not in it, for the reason the layer is: `Entity` stays plain geometry
that the geometry modules can move, copy and compare.

*When it is attached.* When the dimension is made, each point is tied to
the first object drawn, among those that are seen, that has an end or a
corner at exactly that point, or failing that a centre
(`Drawing::tie_at`). It does not matter how the point was given: a snap
hands over the object's own stored point, so a snapped click, a snap word
and the same coordinates typed in full all compare equal, to the bit. No
tolerance: a point a rounding away from a corner is not on it, which is
what `list` shows. With an object pointed at (Enter, or `o`), both points
are tied to that object's ends without looking. Ties to the middle of a
side and to a crossing were left out: the first would be easy and is
rarely wanted, the second is a tie to two objects.

*After every change* (`Drawing::follow`, called by `Commands::attach`
after every typed word, every click that is a point, Enter and the Delete
key) each tie is looked up again. The edits themselves know nothing of
dimensions; that was the point of doing it in one place, so that an edit
written later cannot forget it. For each tied point, with the place it
was at:

- The object is of the kind it was, and a polyline has as many corners as
  it had: the point goes to where that end, corner or centre is now. That
  is all a move, a stretch, a trim, an extend or a fillet of two lines
  needs. One thing is tried first when the point has moved: if an object
  made since the last time has an end or a corner on the old place, that
  object is the piece of a break or of a trim through the middle that
  kept that end, and the tie goes to it and the point stays. Only objects
  made since are looked at, so a neighbour that merely shares a corner
  does not catch a tie that should follow its own object away.
- The object has been made over (a line joined into a polyline, a
  polyline exploded into a line, a corner added or taken away by fillet
  or chamfer, so that the corners are numbered differently): the tie goes
  to whichever point of the object, or failing that of an object made
  since, is still on the old place. If none is, its corner has been cut
  away, and it goes to the nearest corner the object now has; of two
  equally near (within a billionth), to the one that changes the number
  least. That last rule is a judgement: it is what keeps the 200 across a
  plate reading 200 when a corner is rounded, where "the first of the two
  new corners" would make it 190 or leave it 200 by the order the outline
  was drawn in.
- The object is gone: the tie goes to any object that has an end, a
  corner or a centre on the old place (the line a `join` made, the
  neighbour at a shared corner), and otherwise the point comes loose. It
  stays where it is, the dimension still reads the distance between its
  two points, and the report names the dimension and the point. Deleting
  the dimension along with its object was the other choice. It was not
  taken because there is no undo for `delete` yet, and a command should
  not remove what was not selected; it is one line to change.

An end keeps its name through a move by the object's own length, where
looking for "the point that is where mine was" would find the other end;
that is why the name comes first and the place only decides when the
object has been cut or made over. All of it is exact comparison of stored
points. The ends and corners of the drawing are put in a table by their
place the first time one lookup needs it, so bringing 2000 dimensions up
to date takes half a millisecond whether nothing moved, everything moved
or everything they were on was deleted.

*Where the dimension line goes.* The drawing also keeps, beside each
dimension, its two points and the place of its line as they were the last
time it was brought up to date. If the place of the line is as it was,
nothing has moved the dimension itself, and the line goes along with the
points as far as both went the same way (`line_after`, one coordinate at
a time for level and upright): a plate that is moved takes its
dimensions with it at the distance they were put, and one that is
stretched leaves the line of its length where it was. An aligned line
whose two points went different ways stays as far to the same side of
them as it was. If the place of the line has changed, a command moved
the dimension itself (`move` with the dimension selected, or a stretch
with the middle of its line in the box) and the line is where that put
it. Without the comparison a plate moved together with its dimensions
would have had their lines moved twice, and a dimension moved alone not
at all. Tied points are not the dimension's to move: `move` shifts them
with the rest of the entity and the lookup puts them back on their
objects.

*Copies.* `copy` and `array` add the copies in the order of the
selection, so `Drawing::tie_copies` gives the copy of a dimension the
ties of its original with each object replaced by that object's copy in
the same round, and no tie where the object was not copied. In an array
round a centre, `array::placed` makes across into up for a quarter turn
and anything else aligned: a dimension can measure across, up or along
the line between its points, and nothing between.

*What cannot be done to one.* Trim, extend, offset, break, fillet,
chamfer and join refuse a dimension in a sentence (`only_measures`, and
the refusals trim and join already had for what is not a line), and it
offers no snap points: its points are other objects' points, and a second
set of ends on top of them would only make `end` ambiguous.

*The command.* `dim` asks for two points, which take snaps, and then for
the place of the dimension line, which does not: it says which side and
how far, like the side of an offset. With nothing said, the place decides
between across and up by which way it is further outside the box round
the two points (`dimension::across_or_up`); points level with each other
or straight above each other can only be measured one way. `h`, `v` and
`a` at any prompt say which instead, and a dimension that would read
nothing is refused. Enter at the first prompt asks for an object instead
of points; that is what Enter means there in AutoCAD too, and Enter
again, with nothing given, ends the command as everywhere else.

*Radius and diameter.* `Entity::Radial` holds a centre, a radius, the
place of the text, whether it is a diameter, and for an arc the two
angles it runs between. It is a kind of its own and not a `Measure` of
`Entity::Dimension` because it is not two points: a radius kept as a
centre and a point on the circle would read 14.999999999999998 where the
circle has 15, and would have to say which point of the circle is meant
after the circle is scaled. So it is attached to the circle or arc as a
whole, by the same number the points are attached by, with a tie that
names `On::Round` (a circle or an arc) or `On::Side` (the arc side of a
polyline that leaves a corner), and `Drawing::follow` copies the centre,
the radius and the sweep from that object each time (`curve_now`). The
radius it reads is then the object's own number. Three cases, as for
points: the object still has what the tie names (scaled, moved, trimmed,
broken, a polyline stretched), and that is taken whatever its radius is
now; the object has been made over (an arc joined into a polyline, a
polyline with another corner rounded, so the side has another number),
and the arc with the centre and radius this one had is looked for in it
and in objects made since; the object is gone (a polyline exploded), and
any object with that centre and radius takes over, or the dimension
comes loose and keeps what it read. The match is to within a billionth
of the size and not to the bit, which is the one place the ties are not
exact: a polyline keeps the two ends and the bulge of an arc side, so its
centre and radius are worked out, and come back from a join or an
explode a rounding away. The sweep is kept so that the drawing can carry
the arc on to an arrowhead that lies past its end, as an extension line
carries a side on.

The text is placed, not the line: the line lies along the way from the
centre to the text (`dimension::round_layout`). Outside the circle a
radius is the piece from the circle to the text with its arrowhead
pointing in, and a diameter goes right across and on to the text; inside,
a radius runs from the centre. A diameter is drawn across so that it
cannot be taken for a radius. Where the arrowheads do not fit inside they
go outside, as on a short distance. When the object changes and the
dimension was not itself moved, the text goes along with the centre and
keeps its side of the circle (`text_after`): outside, as far from the
circle as it was put; inside, as far along the radius in proportion. A
text that stayed put would end up inside a hole that grew.

*Angles.* `Entity::Angular` holds two lines, each as two points, a point
its arc goes through, and two flags. The four points are tied exactly as
the two of a distance are, to ends of lines and corners of polylines, and
looked up by the same rules, which is what makes an angle indifferent to
a trim, an extend, a break or a rounded corner (the point moves along
its line, or to the piece or the new corner that keeps the line) and
sensitive to a turn. A corner and two points are the same thing with the
corner as the first point of both lines.

Two lines make four angles. The place of the arc picks one when the
dimension is made (`dimension::sector`: the place is the corner plus so
much of the one direction and so much of the other, and the two signs
say which angle), and what is kept is those two signs: for each line,
whether the angle lies from the corner the way from the line's first
point to its second, or the other way. The alternatives were to keep the
place and work the angle out from it each time, which flips to the
neighbouring angle as soon as a line is turned past the place, or to
keep the two rays as directions, which says nothing once the lines have
moved. The flags are about the lines themselves, so they hold through
any edit, a copy or a turn of the dimension. After that the place gives
only the radius of the arc. When the lines change, the place stays as
far from the corner as it was and as far round from the first line to
the second in proportion (`arc_after`); when they only move, or are cut
shorter, it stays where it is on them. The angle is the difference of
the two directions (`Point::angle_to`, which is exact for level, upright
and diagonal lines), folded into 0 to 180, to 9 decimals.

Parallel lines are refused when they are pointed at, with the same test
`fillet` uses (`intersect::crossing`). They can still become parallel
later, by a rotate. The dimension is kept and not deleted or freed: it
has no corner to draw an arc about, so it draws its number alone at its
place, 0 or 180, and `list` says why; when the lines stop being parallel
the arc is back. An angle is never more than 180 degrees, also from a
corner and two points: the user asked for one of four angles there too,
and a fifth, reflex, one would need a second way of saying which.

*Pointing at what a dimension lies on.* The arrowhead of a radius has its
tip on the circle, and a typed point on the circle is on both. For the
four dimension commands a click takes a dimension only when nothing that
can be measured is within reach (`Drawing::pick_to_measure`), and a typed
point takes the object where a dimension is exactly as near
(`select::nearest_to_measure`). `select` and `list` are as they were: of
two equally near, the one drawn later.

*The font.* The strokes gained `R`, the diameter sign and the degree
sign (they are in `stroke.rs` now, with the letters). The window's bitmap
font gained the diameter sign too, so that the history shows `reads Ø8`
and not a box.

**Stretch.** `stretch` asks for the two corners of a box, a base point and
a second point, and `select::stretched` moves each end of a line, corner
of a polyline and centre of a circle that is in the box, edges included,
as `move` would (`moved_point`, so a typed distance is added once and a
coordinate that does not change is copied). It was built with dimensions
because a dimension that follows is only seen to follow when part of a
shape can be moved. The box is two points and not the selection: what
moves is decided point by point, and an object half in the box is the
usual case. An arc with both ends in the box moves whole; with one end
in it the arc is left alone and named, since its centre, radius and
angles would all have to be guessed. An arc side of a polyline keeps its
bulge, as it does in AutoCAD. Of a dimension the two points move if they
are in the box (tied ones are then put where their objects are) and the
line if its middle is. A box with nothing in it and a stretch that would
leave a line no length are refused. Only what is seen and not locked is
changed, and the report counts what was left for being locked.

**Rotate and scale.** `rotate` and `scale` act on the selection, asked
for first if there is none, about a base point that takes snaps. They
were built with the radius and angle dimensions for the reason `stretch`
was built with the first ones: a radius is only seen to follow when a
circle can change size, and an angle when a line can turn. The turn is
the one `array` makes round a centre (`array::turned`, with the sine and
cosine from `exact.rs`), so each coordinate is the stored number nearest
where it truly goes and a quarter turn gives round numbers. A scaling
(`array::scaled`) multiplies each distance from the base point, and each
radius, in decimal with one rounding, and leaves a coordinate that is the
base point's alone. The angle of a turn is typed, or given by a point in
that direction from the base point, which is the only one of the two a
mouse can give, and is shown dashed first. A factor has no such point:
a click while it is asked for does nothing. A turn of nothing and a factor
of 1 are refused and not carried out in silence, since they are most
likely a slip. There is no `mirror`, and no way yet to give an angle or a
factor by reference to something drawn.

**Dimension styles.** A style (`dimstyle::Style`) is five settings: the
length of the arrowheads, the height of the text, the gap between the
dimension line and the text, a number of decimals, and the units, which
are two choices, millimetres or inches and decimal or fractional. The
drawing keeps the styles under their names in the order they were made
(`Drawing::dim_styles`), the first of them `Standard`, which is always
there as layer `0` is, and which of them new dimensions are drawn in.
`Standard` has what were constants in `dimension.rs` before, 3, 3.5, 1
and 9 decimals in millimetres, so nothing that was drawn before there
were styles is drawn or written differently now, and the tests of the
three kinds of dimension did not change.

*Where the settings are kept.* Each of the three dimension entities
carries a copy of the settings of its style, with the number of the
style they are of (`Style::id`, which a style keeps when it is renamed
and no other style ever gets). The other way would have been a place in
the list of styles kept beside the entity, as its layer is. But a
dimension is drawn, boxed and pointed at through `Entity::drawn`, by
code that has an entity and nothing else (`select.rs`, `snap.rs`,
`Drawing::pick`, the rubber band), and its size is part of its shape in
a way its colour is not: with the settings in the entity all of that
goes on working without knowing there are styles, and a copy, an array
or a turned dimension is in the style of the original because it is a
copy of the entity. The cost is that the copies must never fall behind.
So the list of styles is private to `Drawing`, and the one call that
changes a style, `Drawing::set_style`, writes the new settings into
every dimension that has the style's number before it returns and says
how many. There is no moment at which a dimension shows what its style
no longer says, and nothing to bring up to date later: "straight away"
is not a redraw that could be missed. `put_in_style` gives one dimension
the settings of another style; a style with dimensions is not taken out
(`remove_style`) until they have been given another.

*Rounding.* What a dimension measures is worked out from its points each
time (`Entity::measures`), and the style turns that number into text
(`Style::length`, `Style::degrees`) and does nothing else with it. The
entity holds no number, rounded or not, so there is nothing a change of
decimals could spoil: with more decimals again the text is what it was.
`list` prints `reads 56.9 (measures 56.911688245)` whenever the two
differ (`listing::reading`). The rounding itself is done in decimal, on
the number as `list` would show it, to 9 places, as a count of the
smallest step the style writes with a half going up (`dimstyle::steps`):
2.675 is kept as 2.67499999999999982 and a rounding of that in binary
gives 2.67, which nobody who typed 2.675 expects. It is rounded once,
from those 9 places: 1.4449 to two places is 1.44. Zeros at the end are
not written, as nowhere else in the program. Nine decimals is the most a
style can have, and twelve are refused with the reason: a measurement
has about 15 digits in all, and past the ninth decimal of a length of a
few hundred there is only the noise of the arithmetic.

*Units.* The drawing has no unit of its own, but its lineweights and
line types are in millimetres, and so a style in inches divides a length
by 25.4 and writes `"` after it. A fractional style writes a whole
number and a fraction in its lowest terms. Its fineness is the same
setting as the decimals, counted as halvings, 4 for sixteenths, which is
how AutoCAD counts the precision of its fractional units: one setting
and one row in the panel, in place of two of which one is always idle.
An angle is in decimal degrees in every style, to the style's decimals;
inches and fractions say nothing about angles. The strokes gained a
space, `/` and `"` for `1 1/2"`.

*The command.* `dimstyle` takes one option and what it needs and ends,
as `layer` does, and for the same reason: a line of it reads as a
sentence and a script of them is a list of settings. Its lines are taken
back as a whole when a word in them is refused (`Kept`, with `Filing`
now holding the styles and the settings each dimension carries), so
`dimstyle text ISO 5 dimstyle arrow ISO -3` leaves the text as it was.
Two things differ from `layer`. A name that cannot be ends the command
and does not ask again, because in a script the next line would be taken
for the name and a style called `dimstyle` made of it. And `units` can
have two words, `inch fractional`: the first is held back until the
second has been read (`Ask::Units`), so the two are one change with one
report. `put` draws the selected dimensions in a style and leaves what
else is selected alone; `delete` of a style with dimensions asks which
style they take, as `layer delete` asks where the objects go. A value a
setting cannot have is refused where it is typed, and the question
stands for another.

*The panel* is in the column of the layer panel, between it and the
properties panel, when the drawing has a style besides `Standard`
(`dimstyle panel` says otherwise). It is part of that column and not a
panel of its own, so a style brings the column even to a drawing with
one layer, and `layer panel off` takes both away. It has a row for each
style, up to four with the wheel for the rest, then the five settings of
the current style, then three buttons; its foot stays where it is and
it grows upwards into the layer panel. A row sets the current style; the
arrowheads beside a setting step it (`Style::stepped`) and a click on
the value asks for it; the buttons ask for a name or a row. Each click
is turned into the line of `dimstyle` it stands for and submitted, as
the clicks of the other two panels are, so the panel can do nothing the
command cannot, the history shows what was done, and one set of
refusals serves both. The settings shown are the current style's only:
to change another style from the panel it is clicked first, which makes
it current. A setting can be changed for any style by typing.

**Text in the drawing.** `Entity::Text` is a point, a height, an angle, a
justification and a list of lines: one line for `text`, several for
`mtext`. There is one kind of entity and not two, because everything that
is done to a text (move, turn, scale, select, list, edit) is the same
whether it has one line or five, and a line added to a text makes a note
of it without making it another object.

*Strokes.* A text is drawn the way the number of a dimension is: as
straight segments worked out in drawing units (`text::layout`, from the
glyphs of `stroke.rs`), which the renderer draws like lines. So text is
any height at any angle with nothing more to it, is as sharp at any zoom
as a line is, takes the colour and lineweight of its layer, and will go
into a DXF or onto paper as the lines it is. The glyphs were the digits
in `dimension.rs`; they moved to `stroke.rs` and gained the letters and
the signs of a keyboard, with the digits as they were to the last
stroke, so no dimension is drawn differently. A glyph is a string of
points (`"0,6 0,0 4,0"` is an L) read once into a table. Each character
says how far it moves the next one on: a digit and a capital 5.5 sixths
of the height, `i` and `l` 2.5, so the font is not one width throughout
and a text is as wide as its characters (`stroke::width`).

*The point.* It is on the baseline of the first line: the left end, the
middle or the right end, as the justification says. Further lines are
1.6 heights lower each and justified about the same point, so a centred
note is centred line by line. A left-justified first line begins on the
point itself, to the bit, and the direction the text reads in is the
sine and cosine `geom::sin_cos_deg` gives, which are exact at the
quarters: a level text has level strokes.

*The rest of the line.* A typed line is split into words, and every
word is something to the running command or the name of another one.
The words of a text can be neither. So when the running command asks
for the words of a text (`Commands::text_takes_line`), `submit` hands it
the rest of the line from where the next word begins, as it was typed
(`words_at` keeps where each word began), and stops. That is what lets
`text 10,20 3.5 45 SLOT 4 WIDE` be one line, a script be the same as
typing, and a note hold `line 0,0 to 10,5`. The cost: nothing typed at
that prompt can be an option. Esc leaves; Enter on an empty line ends a
note and is refused for a text, which has to have something to read.

*The signs.* The entity holds the characters themselves, `°`, `Ø` and
`±`: `text::typed` puts them in place of `%%d`, `%%c` and `%%p` when the
line is entered, and takes `ø`, `⌀` and `º` for the signs they are typed
for (what `xdotool` sends for the diameter sign is `ø`, as some keyboards
do). The window's font gained `±`, `ø` and `º` so that the prompt and
the history show what was typed. A character the font of the drawing
has not got is refused by name: drawn as a gap it would be a text that
does not say what was typed.

*Where it is found.* `Entity::distance_to` is 0 anywhere on a line of
the text, between the letters as well, in a box that goes a third of
the height below the baseline; otherwise it is the distance to the
nearest stroke. So a click on a word finds it without having to hit a
stroke. Its bounds, which a selection window and `zoom extents` use,
are those of the strokes alone: a window drawn round what can be seen
takes it.

*Turned and scaled.* `array::placed` moves the point and adds the turn
to the angle; `array::scaled` moves the point and multiplies the height,
in decimal like a radius. A text is never turned to read from the left
as the number of a dimension is: a label is turned with the part it
labels, and upside down is where that leaves it. `stretch` moves it
whole if its point is in the box.

*What it shares with a dimension* (`Entity::annotates`): it is drawn
whole whatever its line type, gives no snap, is passed over by a
dimension command that is pointed at something beside it, and is not
cut, carried on, copied beside or rounded, each with the reason.

*The commands* (`commands/texts.rs`). `text` and `mtext` are one state
machine: point, height, angle, words. The height and the angle take a
number or a point, the point being the distance or the direction from
the text's own point, so that two clicks on the ends of a line lay a
label along it. A note is added to the drawing with its first line and
grows a line at a time, like a polyline: what has been typed is there
if the command is left. `textedit` holds the place of its text and
changes one thing at a time; every change that would change nothing is
refused, as elsewhere. It takes the selected object if that is one
text, else a click (among the texts first, `Drawing::pick_text`) or a
typed point, which means the text nearest to it however far, so that a
script does not depend on the zoom.

*Shown while it is typed.* `Commands::writing` takes what is at the
prompt and gives the line of text it would be, in its place, and the
renderer draws it dashed: the one thing drawn from the typed line
before Enter, because where a text ends and how it sits beside what it
labels cannot be seen any other way before it is written.

**Hatching.** `Entity::Hatch` is the closed outlines round an area, each a
run of corners with straight and arc sides as a closed polyline has, a
fill (solid, or lines at an angle and a spacing) and the point the lines
are laid out from. The outside of the area runs counterclockwise and each
hole clockwise, and a point is in the area when it is inside an odd number
of the outlines. The lines of a ruling are not kept: they are worked out
whenever the hatch is drawn, pointed at or listed, so nothing can get out
of step with the outlines.

*Finding the area* (`region.rs`). A flood fill over pixels would depend
on the zoom and give no outline to keep, so the area is found in the
geometry. Every line and arc that can be seen (a circle as two half
circles, a polyline as its sides) is cut where it meets another, with
`intersect::meet`, and at every end of another that lies on it. The
pieces are the edges of a map of the plane and the points where they meet
its nodes; points within a billionth of the size of the drawing of each
other are one node, which is where the first of them, an end, is to the
last bit. Round each node the pieces that leave it are put in order by
direction, and two that leave the same way (a line and an arc that
touches it) by how they curve. An area is then found by walking: along a
piece, and at its far end on along the next piece clockwise from the way
back, which keeps the area on the left. Every piece is walked once each
way. A walk with more than nothing inside it has gone round an area; the
others have gone round the outside of a group of shapes that hang
together, and each of those is a hole in the smallest area of another
group that goes round it. A piece walked both ways by one walk has the
same area on both sides and bounds nothing (an end that sticks into the
area, a line from a hole to the outline) and is left out. The area a
point is in is the one whose outlines go round it once in all, counted
exactly: seen from inside its circle an arc goes round a point the way
it turns, and seen from outside never half way.

So an area is whatever is shut in, by one closed object or by pieces of
several, and the holes are whatever is shut in inside it: no rule about
how deep holes go inside holes is needed, since what is inside a hole is
simply not in the area.

*The gap of an area that is not closed.* A point round which nothing
closes is in the area that goes on for ever. The ends that meet nothing
are then listed, each with the two other such ends nearest it and the
nearest point of a piece that is not its own; those are tried as lines
across the gaps, narrowest first, and the fewest that shut the point in
are found by halving, since one more line never opens an area. The gaps
reported are the tried lines that bound the area so made. The command
keeps them, and the renderer rings each until the next point is given.

*Tied to its boundary* (`Drawing::add_hatch`, `follow_hatches`). Beside
the hatch, as the ties of a dimension are, the drawing keeps the objects
its outlines are pieces of, by the numbers they keep; each of them as it
was when the hatch was last brought up to date; and, for the outside of
the area, each object with the way the outline runs along it. With the
area always on the left of its outline, "between these objects, each
gone along this way" names the same area however they are moved,
stretched, scaled or cut back, and tells it from the area on the other
side of the same line. After every word and click, a hatch whose objects
or whose own entity have changed is worked out again from a map of its
own objects alone: of the areas they shut in, the one whose outside
still runs along every one of those objects that way, and of several
such, the one with most of the same sides. An object drawn later inside
the area is not on that map and makes no hole.

If no area runs along them all any more, the same is tried with what has
been made since the last time (the piece beyond a break, the arc of a
fillet, the sides of an exploded polyline), and an area is also taken if
it is the very area the hatch had, to a rounding, whatever now bounds
it: that is how a boundary joined or exploded keeps its hatch. If there
is still none, the hatch is left as it is drawn. With all its objects in
the drawing it stays tied and is tried again whenever they change, so an
outline opened by a trim and closed by `undo` has its hatch back; with
one of them gone it is tied to nothing from then on. Either is said
once. A seed point alone, which is what a hatch remembers in a DXF, would
not do for this: a hole scaled up over the point would turn the hatch
inside out.

A hatch moved, turned or scaled with its boundary is first moved like
any object (its outlines, its origin, its angle, its spacing) and then
worked out from the moved boundary, which comes to the same outlines.
Moved alone, it is worked out from the boundary where that still is: it
stays in it, and only its lines have gone along, which is said. Stretch
moves a hatch whole or not at all, and the boundary decides the rest.

*Drawn and pointed at* (`hatch.rs`). The fill and the lines both come
from asking where a level line crosses the outlines (`Scan`): each side
is cut into runs that only rise or only fall, a run counts from its
lower end up to but not at its upper one, and so a corner on the line is
crossed once where the outline goes through and not at all where it only
touches. The solid fill asks for every row of pixels and fills between
the crossings in pairs. The ruling turns the outlines so that its lines
lie level, asks at each multiple of the spacing from the origin, and
turns the stretches back. Hatches are drawn before everything else, so
that a solid one lies under its own outline and under text. A ruled
hatch is pointed at on a line, a solid one anywhere in its area, and
either only when no other object is within reach, so the outline a hatch
ends at can still be clicked (`Drawing::pick`, `select::nearest`).

**Leaders.** `Entity::Leader` is two or three points, the arrow point
first, a note of one line, and the settings of the dimension style it is
drawn in, kept and brought up to date as a dimension's are. What is
drawn is worked out in `dimension::leader_layout` as strokes, like a
dimension: the stretches of the line, an arrowhead of the style's length
on the first point lying back along the line, and the note at the
style's height a gap beyond the last point. The note is always level. It
starts at the last point when the line reaches that from the left or
from straight above or below, and ends there when the line comes from
the right, so it never runs back over its own leader. Being strokes, a
leader is picked, boxed, bounded and drawn by what dimensions and text
already use, and `annotates()` keeps it out of snaps, hatch boundaries
and the cutting commands.

*Where the arrow is* (`leader.rs`). The arrow has to stay on a circle
that is scaled and on a side that is stretched, so a point of the
drawing would not do, and neither would the ends, corners and centres a
dimension holds on to: an arrow is mostly somewhere along an outline.
It is kept as a `Spot`: which side of the shape (`Entity::sides`), and
how far along it, as a part of the line, of the sweep of an arc, or of a
full turn of a circle. Beside the leader the drawing keeps the number of
the shape, the spot, and the shape as it was when the leader was last
brought up to date (`Grip`), with the leader as it then was.

*Following* (`Drawing::follow_leaders`, after every word and click).
`leader::went` compares the shape as it was with the shape as it is:

- Moved as a whole (every point by one amount, radii, angles and bulges
  as they were): the leader is moved by that amount. The amount is taken
  from whichever point of the shape gives it most plainly, so that a
  move by 12 moves the leader by 12 and not by 12.000000000000002, which
  is what two coordinates that are no round numbers differ by.
- The side the arrow is on is as it was: nothing to do. This is what
  keeps a leader still when another corner of its polyline is moved.
- That side cut short or carried on (the same line or circle, one end
  where it was): the arrow point stays if the side still has it, and
  otherwise goes to the new end. A proportion would slide the arrow
  along a line every time the line is trimmed.
- Otherwise, as many sides as before: the point at the same spot. This
  is a scale, a rotation, a stretch of one end.
- Another number of sides, or another kind of object (a corner rounded,
  a circle trimmed to an arc): the arrow point stays if it is still on
  the outline, and otherwise goes to the nearest point of it.

The whole leader is then moved by as much as its arrow point went. If
the place was cut out of the shape and an object made since has it (the
other piece of a break), the leader stays and is tied to that instead;
if the shape is gone, any object with the arrow point on its outline
takes over, one made since first (explode, join), and failing that the
leader is left as drawn, tied to nothing, which is said once.

A leader that has been changed itself (it differs from what it was when
last brought up to date) is taken where it now is: if its arrow point is
on the shape, it was moved, turned or scaled with the shape, or slid
along it, and the spot is read off again. If not, it was moved alone:
the arrow point is put back on the shape and the rest is left where it
was put, which is said. One case is told apart from that: `stretch`
moves the points in its box, so it takes the arrow point along with the
side it is on and leaves the note outside the box behind. Where only
the arrow point has gone, and has gone where its spot went, the leader
counts as untouched and goes along whole, as it would have with its
arrow outside the box. A copy is tied to the copy of its shape if that
was copied with it (`tie_copies`), and is looked at where it lies, since
it has no earlier state.

*The command* (`commands/leaders.rs`). A click for the arrow means the
shape under the mouse, as for a dimension, and then the nearest point of
it; a snap in reach is used if it is on a shape, and the centre snap is
left out while the arrow is asked for, since a centre is on no outline.
A typed point means the nearest shape however far, passing over what is
written or hatched, because a point beside a hole in a hatched plate is
nearer to a line of the hatch than to the hole. The note is taken as
`text` takes its words, as the rest of the typed line, which is why a
leader with one point after the arrow needs the word `note`, or Enter,
before it: `58,-12 Ø8` could not otherwise be told from a second point
followed by a note. `textedit` pointed at a leader asks for new words
and ends, the note being all of a leader that is written.

**Saving.** `save NAME` writes the drawing to `NAME.mcad`, a text file in
minicad's own format (`drawing/file.rs`), and `open NAME` reads one
back (see Opening below). The format has two versions, and the first
line of a file says which: 1 for a drawing with no block, 2 for one with
blocks (see *The version* below).

*What is in a file* is everything `Drawing` holds, as it stands, with
nothing worked out again on the way: the objects in the order drawn, each
with the number it keeps, its layer and what it has of its own; what each
dimension is attached to, each hatch tied to and each leader's arrow on,
with the copies kept of how the dimension, the boundary and the shape were
when they were last brought up to date; the layers and the dimension
styles, which of each is current, and the number the next style and the
next object get; the blocks, each with its name, its base point and its
parts; the line type scale. The rule is that a drawing made
again from its file is the one that was written, to the last bit of every
number, so that it does not only look the same but goes on behaving the
same: a hatch whose boundary was open when it was saved is still waiting
for it to close. Leaving the kept copies out and making them again from
the objects would be right almost always, and wrong for a drawing saved
between a change and what follows from it. `Drawing::file_text` takes the
drawing, and each thing in it, apart with every field named, so a field
added later does not compile until it is written to the file or left out
on purpose.

*What is not* is what belongs to the window and not to the drawing: the
view, the selection, the object snaps and the other aids, `lwdisplay`,
whether the panels are shown, the height of the last text and the fill
`hatch` was last given. What was still to be said of a hatch or a leader
is for the history, and is not kept either.

*The lines of a file.* One thing to a line, a keyword first, single
spaces between; the lines that belong to an object follow it, set in by
two spaces.

```
minicad drawing 1       or: minicad drawing 2
ltscale S
layer "NAME" color #RRGGBB weight W type T on|off thawed|frozen unlocked|locked
current layer PLACE
dimstyle "NAME" STYLE
current dimstyle PLACE
next dimstyle N
next object N
followed N
block "NAME" X,Y
  part layer PLACE [color #RRGGBB] [weight W] [type T] [scale S] ENTITY
object N layer PLACE [color #RRGGBB] [weight W] [type T] [scale S]
  ENTITY
  tie WHICH N ON
  settled same            or: settled ENTITY
  bound X,Y open|shut
  piece N SIDE forward|backward
  outside N forward|backward
  was N ENTITY
  grip N SIDE PART ENTITY
end COUNT
```

There is a `layer` line for each layer and a `dimstyle` line for each
style, in the order they were made; PLACE counts them from 0. W is a
lineweight as it is typed (`0.25`), T one of `continuous`, `hidden`,
`center`. `followed` is the number from which on objects have been made
since dimensions, hatches and leaders were last brought up to date. A
`block` line has the name of a block and its base point, and a `part`
line follows it for each object the block is made of: its layer, what it
has of its own, and the object itself on the same line, since a part has
nothing else kept beside it. The blocks stand between the lines about
the drawing as a whole and the objects, in the order they were made, so
that an object that one day stands for a block finds it read already. An
`object` line has the number the object keeps, its layer, and what it has
of its own; what is left out is its layer's. `tie` attaches point WHICH (0
to 3) of a dimension to ON of object N. `settled` is the object as it was
when it was last brought up to date, `same` when that is as it is now.
`bound` begins what a hatch is tied to (a point in its area, and whether
the boundary is open as things stand), and `piece`, `outside` and `was`
lines follow it: the sides its outlines run along, the objects round its
outside, and each object of the boundary as it was. `grip` is the shape
the arrow of a leader is on, the side of it and how far along, and the
shape as it was. `end` counts the objects, and is the last line: a file
that was cut short has none, or the wrong count.

*The version.* Version 2 is version 1 with `block` and `part` lines, and
`insert` among the objects, and nothing else changed. A drawing is written as version 2 only when it has
a block; without one it is written as version 1, the file it was before
there were blocks, byte for byte. The reason is the minicad from before
the blocks, which reads version 1 alone. Had the blocks been added to
version 1, it would have refused such a file at its first `block` line
as a line the format has not got, which reads as a damaged file. As it
is, it refuses the first line: `this is a drawing in format 2, written
by a later minicad`. And since a drawing without blocks is still version
1, the older program goes on opening everything it can hold, whichever
of the two wrote it. `open` reads both versions and holds a file to the
one it names: a `block` or a `part` line in a file whose first line says
1 is refused as belonging to format 2, and so is an `insert`, where taking it would make
`minicad drawing 1` mean two things. A version 2 file with no block in
it is read (nothing writes one), and saved again it is version 1. The
next version is for the next thing an older minicad could not hold, and
the rule is the same: a file names the lowest version that has
everything in it.

```
STYLE    style ID arrow A text H gap G decimals D mm|inch decimal|fractional
ON       end first | end second | corner NTH of COUNT | centre | round | side NTH of COUNT
VERTEX   X,Y  or  X,Y,BULGE
ENTITY   line X,Y X,Y
         circle X,Y RADIUS
         arc X,Y RADIUS START END X,Y X,Y
         polyline open|closed VERTEX ...
         dimension level|upright|aligned X,Y X,Y X,Y STYLE
         radial radius|diameter X,Y RADIUS X,Y whole|sweep START END STYLE
         angular X,Y X,Y X,Y X,Y ahead|back ahead|back X,Y STYLE
         text left|centre|right X,Y HEIGHT ANGLE "LINE" ...
         hatch solid|lines ANGLE SPACING X,Y loop VERTEX ... loop VERTEX ...
         leader X,Y X,Y ... STYLE "NOTE"
         insert "NAME" X,Y  or  insert "NAME" X,Y turned ANGLE
```

`insert` is an inserted block: the name of a block the file has, spelled
as its `block` line spells it, and the point it is put at. One that is
turned has `turned` and its angle after the point, the number as it was
given; one that is not has nothing there, so `turned` with an angle of
0 or of whole turns is refused, and a drawing has one way to be written.
The angle is a word with a name and not a third number so that a scale
can come after it later without the two being told apart by their
place. It stands only under an `object` line: a part of a block is no
insert, and nothing is kept beside another object as one. Version 2 has
not left this working copy, so the angle is part of it and not a
version 3; a file with no turned insert in it is the file it was before
there were angles.

Each entity has what `Entity` has, in the order it has it: an arc its
centre, radius, two angles and two ends; a dimension its two points and
the point its line goes through; a radius or a diameter its centre, its
radius, the place of its text and the two angles of an arc; an angle the
two points of each line, which way along each the angle lies, and a point
on its arc; a hatch the point one of its lines goes through and then its
outlines. Every dimension and leader carries the settings of its style
in full, as it does in the program.

*Numbers* are written as the shortest text that reads back as the very
same value, as `list` prints them, with two differences. A negative zero
is written `-0`: `list` shows it as `0`, the two are equal, and they are
not the same bits (the bracket of `examples/leader.cmd` has one, as the
bulge of a side of its hatch). And a number of 1e16 or more, or under
0.00001, has an exponent (`2.5e-7`), where the plain form can run to
hundreds of digits. A straight side's bulge of 0 is left out of its
corner.

*Names and text* are between double quotes, with `\"` and `\\` for those
two characters and `\u{..}` for any that could end a line. A layer name
needs none of that as `layer` makes them, but a file should not depend on
what a command lets through, and a text has spaces at its ends that count.

*By place and by number.* A layer and a style are meant by their place in
the file, as they are in the program; an object by the number it keeps,
which is what dimensions, hatches and leaders are tied by already and
survives the deleting of objects before it. Entities pushed straight onto
the list, which have no number yet, are written with the ones they get the
moment anything is asked of the drawing.

*When it is written.* At the word that names the file, there and then,
by `drawing/file.rs` (`file::save`), as every other word acts when it is
typed. So what the rest of a typed line draws is not in the file, the
report stands in the history where the word was, and `save a open a` on
one line reads what it has just written. The text goes to
`NAME.mcad.part` first, which takes the name once all of it is on the
disk: a save that fails part of the way leaves the file that was there as
it was. A file of that name is replaced without a question, as a save
over one's own file has to be, and the report says that one was there. A
save that cannot be written is a refused answer like any other: the
command goes on asking for a name, and the rest of the typed line is
dropped, so that `save plate quit` does not quit with the drawing
unsaved. (A snapshot is still handed to `main.rs` as an `Effect`, since
only that has the picture. The first `save` was handed on in the same
way, with the text made at its word; `open` could not be, because the
words after it on a line are about the drawing it opens.)

*The name* is one word, like the name of a snapshot, and `.mcad` is put
after it unless it ends in that already. A name ending in `.dxf` is
saved as a DXF (see DXF below); `open` refuses one, since it reads only
its own format. A name ending in `.png` is refused by both, since the
file would not be a picture, and the command goes on asking. On the line of `save` or `open` the word after it is the name,
whatever else it could be. Typed by itself where the name is asked for, a
word that names a command is that command, as where the name of a layer
is asked for: after a refusal, `open plate` typed again in full is `open`
and a name, not a file called `open.mcad`. `save` ends the command it is
typed in, changes nothing in the drawing or the selection, and is not
repeated by Enter.

**Opening.** `open NAME` reads `NAME.mcad` and puts the drawing it holds
in the place of the one there is (`Drawing::from_file_text`,
`file::open`). The name is taken as `save` takes it.

*All of it or none of it.* The file is read from its first line to its
last into a drawing of its own, and only when that is whole is the
drawing of the window exchanged for it. Until then nothing of the window
is touched, so a file that is refused at its last line leaves the drawing,
the selection, the view and the history of what was drawn as they were,
and there is no half-opened state to put back. A refusal names the file,
the line and what is wrong there (`Cannot open plate.mcad: line 14:
"circel" is no kind of object: ...`), the command goes on asking for a
name, and the rest of the typed line is dropped.

*As the file has it.* What is read is what was written, with nothing
worked out again: every number to the bit, every object under its own
number, every tie and every kept copy. Even the bringing up to date
that follows every other word is left out after `open`. Mostly it would
find nothing to do. But a drawing can be saved with something waiting (a
text entered or a style changed since the last time: 16 of the 650
states the examples pass through are so), and that then waits for the
next word in the opened drawing as it did in the saved one. So a drawing
opened and saved again at once is the same file, and one opened and
worked on goes on as the one that was saved would have.

*What is refused.* First, anything that is not the format: a first line
that is not `minicad drawing 1` or `minicad drawing 2` (with a number
above 2, the file is said to be of a later minicad); a `block`, a
`part` or an `insert` line in a file of version 1; an `insert` of a
block the file has not got, or where a part or a kept copy should be, or `turned` by nothing or by no number; a line that begins with no keyword of the
format, or comes where it cannot (a `layer` among the objects, a `tie`
before any object, a `part` before any block, a `block` among the
objects, a `layer` among the blocks, an object with no entity or with
two); a word that
is not what its place asks for, a word missing or one left over; a text
with no closing quote; a second `ltscale`, `settled`, `bound` or `grip`;
anything after `end`. A file with no `end` line, or with another number
of objects than its `end` says, was cut short. A number has to be one a
drawing holds: digits with a sign, a point and an exponent if it needs
them, so `inf`, `NaN` and `1e999` are none.

Then, what no drawing could hold, each by the rule the command that
makes it applies (`layer::name_fault`, `dimstyle::size_fault`,
`text::fault` and the rest), so that the file and the commands cannot
drift apart: a layer or a style with a name it could not have, or the
name of another; a first layer that is not `0` and a first style that is
not `Standard`; a current layer or style, or the layer of an object, that
is not in the file; two objects or two styles with one number, or a
number that is still to be given; a line type scale that is not more
than 0; a lineweight that is not on the list; a radius or a text height
of 0 or less; a polyline or an outline of a hatch with fewer than two
corners; a hatch with no outline or a spacing of 0 or less; a text with
no line, an empty line or a character the font has not got; a leader
with fewer than two points or more than three; a style with a size it
cannot have; a block with a name it could not have (`block::name_fault`)
or the name of another, a block with no part, a part on a layer that is
not in the file. The kept copies and the parts of blocks are held to the
same rules as the objects.

What is not looked into is whether the drawing makes sense beyond that:
a tie to an object that is not there, an arc whose ends are not on its
circle, a dimension whose settings are not those of its style. Those
are taken as the file has them, since nothing is worked out again; a
tie to nothing comes loose at the next word, as it does when the object
is deleted. The rules above are the ones without which the program could
not draw or bring up to date what it was given.

*What it reads the same.* Line ends of either kind, a byte order mark at
the beginning, spaces at the ends of lines and any number of them
between words or at the beginning of a line, and empty lines. `save`
writes none of these; an editor or another system may.

*In the window.* The selection is let go, since it was of the other
drawing; `@` is measured from the origin again; the command `open` was
typed in has ended. The view is not in the file, so the drawing is shown
whole, as `zoom extents` shows it. That fit is made at the word, in the
drawing area as it then is. If the drawing brings a layer panel or a
style panel that takes part of that area, or takes one away, `App` fits
it again once the window is laid out (`Commands::take_fitted`), unless
the typed line has gone on to move the view itself, which is known by
the view no longer being the one `open` left. The drawing that was there
is replaced without a question, as `quit` ends without one; the report
says how many objects it had.

**DXF.** `save NAME.dxf` writes the shapes of the drawing and their
layers as a DXF, the file other drafting programs read (`drawing/dxf.rs`,
`Drawing::dxf_text`). It is `save` under a name with another ending:
written at its word, whole or not at all, in place of a file of that
name. minicad does not read it back. The drawing itself is kept as
`.mcad`, which holds all of it; a DXF is a copy for somewhere else.

*Which DXF.* The text kind as AutoCAD Release 12 wrote it (`AC1009`), and
of that the least that is a whole file: a header of two settings, the
table of line types, the table of layers, and the objects. A DXF is pairs
of lines, a number that says what the next line is (a "group code") and
the value. A later kind (Release 2000 and on) would hold lineweights and
any colour, but it is refused by AutoCAD unless every object has a
handle and an owner, the tables are all there with their records, and
there is a dictionary of objects behind them. Nothing on this machine
opens a DXF, so whatever is written goes untried in the programs it is
for. Of two kinds that cannot be tried, the one with the least in it to
get wrong is written, and it is the kind every program has read the
longest.

    SECTION HEADER      $ACADVER AC1009, $LTSCALE
    SECTION TABLES
      TABLE LTYPE       CONTINUOUS, HIDDEN, CENTER, each with its dashes
      TABLE LAYER       each layer: name, colour, line type, off, frozen, locked
    SECTION ENTITIES    LINE, CIRCLE, ARC, POLYLINE with its VERTEXes and SEQEND,
                        TEXT for each line of a text
    EOF

*What is in it.* Every line, circle, arc, polyline and text in the order
drawn, each naming its layer (group 8), and its line type (6) and colour
(62) only if it has one of its own: without, they are the layer's, as
here. A line is its two points; a circle its centre and radius; an arc
its centre, radius and two angles in degrees, counterclockwise from the
first to the second, which is how the drawing keeps one. A polyline is a
`POLYLINE` that says its corners follow (66) and whether it is closed
(70), a `VERTEX` for each corner with its bulge (42) if the side leaving
it is an arc, and a `SEQEND`; the bulge is the number the drawing keeps,
unchanged. Every point has its z, which is 0. A layer is its name as it
is spelled, its colour, its line type, 1 if it is frozen plus 4 if it is
locked (70), and a minus before its colour if it is off. The line types
are written with the dashes they have here (hidden 6 and 3, centre 15, 3,
3 and 3) and `$LTSCALE` is the line type scale of the drawing, so a dash
is as long there as here. A number is written in full, with a decimal
point always, so that it reads back as the same value to the last bit; no
number is rounded on the way out. Only an arc can differ by a rounding:
the file has its angles and not the two end points the drawing also
keeps.

*Text in it.* A `TEXT` holds one line: where the line begins (10, 20),
the height of a capital (40), what it says (1) and the angle it reads at
(50), which are the point, the height and the angle the text has here.
A text of several lines is a `TEXT` for each line, each where the window
draws it, 1.6 heights below the one before: this kind of DXF has no text
of several lines (that came with the next one), so in the other program
a note is as many objects as it has lines. The first point of a `TEXT`
is the left end of its baseline as it is drawn here
(`text::line_origin`, which the window draws from too). A text justified
left has only that, and it is the point of the text to the bit. One
justified about its middle or from its right end says so (72: 1 or 2)
and has the point it is justified about as a second point (11, 21),
which is the one a program goes by then, as it has to: its letters are
not the width of these, and the middle or the right end is what was
placed. So a text is where it is here, as high and at the same angle,
and as long as the font of the other program makes it. No style is
named and none is written, which leaves each program its standard one.

The three signs are written as the codes every program reads them from,
which are the ones they are typed with here: `%%d`, `%%c`, `%%p`. A
percent sign is itself, `100%`, except where a program would take it for
the beginning of a code, beside another percent sign or before one of
the three signs: there it is `%%%`, the code for one. With that the file
stays ASCII and no text can switch underlining on by accident (`%%u`).

*What is not.* Dimensions, hatches and leaders: they are left out
whole. Lineweights and the line type scale
of a single object, which this kind of DXF has no place for. The current
layer. The blocks: nothing in the drawing stands for one yet, and the
file has no `BLOCKS` section. A colour is one of 255 numbers: a colour that has a name here is
written as the colour of that name there (red is 1, though red there is
255,0,0 and here 255,80,80; orange is 30 and gray 8), and any other as
the nearest of the 255 by red, green and blue, the lower number of two
as near. The program does not fit a line type to each object as minicad
does, so dashes begin and end differently. `save` says each of these
when it happens, in a second line after `Saved NAME.dxf as DXF (30 of 31
objects)`: how many objects of which kinds are not in the file, that
lineweights are not, how many objects have a scale of their own, how
many texts of several lines are a text for each line there, how many
colours are only the nearest, and how many blocks the drawing has.
Nothing is dropped without a word.

*How it is known to be right, and what is not known.* It has not been
opened in LibreCAD, AutoCAD or anything else: there is nothing here to
open it with, and no copy of the DXF reference either, so the format is
written as it is remembered. What stands in for that:

- The file of a small drawing is compared pair for pair with one worked
  out by hand, so what is written is what was meant.
- A second reading of the format in the tests, sharing nothing with the
  writing, takes every file apart by the rules as strictly as they can
  be put: pairs, a value of the kind its code says, the sections and
  tables in order and ended, the line types before the layers, every
  count right, every layer and line type an object names in its table,
  no name twice whatever its capitals, a `POLYLINE` followed by its
  corners on its own layer and a `SEQEND`, an angle from 0 up to 360, a
  radius and a text height above 0, a `TEXT` with a second point if it
  is justified and without if not, no `%%` in a text but the four codes
  that are meant, nothing left over after an object. Then it compares
  what it read with the drawing, every number by its bits; a text it
  compares with the box the window draws that line in, which it gets
  from the layout and not from the writing. It is run on every example
  after every line and on drawings of any numbers at all, and on 25
  files each broken in one way, which it has to refuse.
  It found an arc written with an angle of `-0.0`; reading the first
  file by eye had found a pattern length of `-0.0` before that.
- `docs/dxf.dxf` is `examples/dxf.cmd` saved, a chart with one of
  everything a DXF from here holds, and `README.md` lists what to look
  for with it open in another program. A test keeps it the file the
  program writes now, to the byte.

The second reading shows that the file is what the format was taken to
be, in every case. It cannot show that the format was taken rightly: it
was set down by the same hand from the same memory. Only the chart
opened in the programs shows that, and it has not been. The places where
that memory is least to be leant on:

- Layer names are written as they are spelled, `Holes.2`. Release 12
  itself had capitals, digits, `$`, `-` and `_` only; the programs since
  take small letters and a dot, as far as is remembered, though LibreCAD
  when it writes this kind of file is remembered to put names in
  capitals.
- There is no `BLOCKS` section and there are only two of the tables. The
  format lets any section be left out, and files like this are common;
  it is still the first thing to add if a program wants more.
- Lines end in one new-line character, as on this system, not the two
  AutoCAD writes.
- The line types are called `HIDDEN` and `CENTER`, the names AutoCAD's
  own have, with the dashes written in the table. LibreCAD is remembered
  to draw a line type from a list of its own by its name, and to know
  these two names; a name it does not know it would draw unbroken.
- A colour or line type of its own is on the `POLYLINE` and not repeated
  on each `VERTEX`.
- A `TEXT` names no style and there is no table of styles: each program
  is taken to have a standard one. If text comes out missing or in an
  odd font, a `STYLE` table with `STANDARD` in it is the thing to add.
- A justified `TEXT` is taken to be placed by its second point. That is
  what the reference says; the first point is there because it has to
  be, and is right only for letters as wide as these.
- `%%%` for a percent sign is AutoCAD's; whether LibreCAD reads it is
  not remembered. It is written only where two percent signs meet or one
  stands before a sign, which is seldom.
- A line of text longer than 255 characters is written whole. Release 12
  itself read no line longer than that; the kinds since read 2049.
- A number too large or too small to write out has a power of ten,
  `1.5E-7`; no drawing of ordinary size has one.
- The colours the numbers from 10 to 249 stand for are worked out from
  the rule the table follows (24 hues, five strengths, each also mixed
  half with white) and the six grays at the end are as remembered. The
  programs differ by a shade in the dark and gray ones themselves. This
  touches only which number is nearest to a colour that has no name.

**Blocks.** `block` keeps a copy of what is selected under a name, with
a base point (`block.rs`, `Drawing::add_block`, `commands/blocks.rs`),
and `insert` puts a block into the drawing at a point. The blocks are
kept in `Drawing` beside the layers and the styles and saved with them.

*The command.* `block` acts on the selection, as `copy` does, and asks
for it first, with the prompts and the mouse of `select`, when there is
none. Then it asks for the name and then for the base point: `block BOLT
cen 50,30` with something selected is the whole of it. The base point is
a point of the drawing like the base point of a move: snap words, object
snaps under the mouse and the grid apply, a typed point is taken as
typed, and `@` is measured from it afterwards. The objects stay in the
drawing as they are and stay selected, so the next command can go on
with them. The report says what the block holds and how many blocks the
drawing has, which until there is a list of them is the only place they
show, with the reports of `save` and `open` (`4 objects and 2 blocks`).

*The name* is one word of letters, digits, `-`, `_` and `.`, as a layer's
is, of at most 31 characters, the longest a name can be in the kind of
DXF `save` writes; two names that differ only by their capitals are one
name. On the line of `block` the word after it is the name whatever
else it could be (`block line 0,0` makes a block called `line`); typed
by itself where the name is asked for, a word that names a command is
that command, as where a file name is asked for, so that after a refusal
`block BOLT 0,0` can be typed again in full. A name that a block has
already is refused: there is no way yet to make a block again, to rename
one or to delete one, and replacing it unasked would lose it.

*What a block is.* Its parts are the selected objects as they stood at
the word that gave the base point, in the order they are in the drawing,
each with its layer and with the colour, lineweight, line type and line
type scale it has of its own. They are copies: moving, changing or
deleting the objects afterwards does nothing to the block. Nothing is
moved to put the base point on the origin. The parts keep the
coordinates they were drawn with and the block keeps its base point,
because taking the base point away from every coordinate would round
each of them once, and adding the point of insertion would round them
again; kept as drawn, a part can be taken from the base point to that
point the way `move` takes an object (`select::moved_point`), with the
base point landing on it to the last bit.

*What it does not keep.* A dimension, a hatch or a leader in the
drawing follows what it is attached to, by the numbers objects keep. A
part has no number, and its copy in a block is attached to nothing: it
is as it stood when the block was made, and the report says how many
parts that is true of. What it was attached to is not written down in
the block. An inserted block draws such a part as it stands in the
block, moved with the rest: a dimension among the parts reads what it
read, since its two points go the same way. To attach it again to the
other parts, its points could be looked up among them as `dim` looks
them up (`Drawing::tie_at`); the boundary of a hatch and the shape of a
leader would have to be found again, or kept in the block after all.

*Layers and styles.* A part is on a layer by its place in the list, as
an object is, and a dimension or a leader among the parts carries the
settings of its style. So the parts are kept in step with both: when a
layer is deleted the places of the layers after it change for the parts
as for the objects (`Drawing::remove_layer`); a style that is changed is
given to the dimensions in blocks as to those in the drawing
(`Drawing::set_style`); and what a refused line of `layer`, `properties`
or `dimstyle` puts back includes the layer and the style of every part
(`Filing`). A layer that a part is on, and a style that a part is drawn
in, cannot be deleted, also when nothing in the drawing uses them:
`layer delete NAME OTHER` puts the objects of NAME on OTHER, but the
parts of a block are not in the drawing to be put anywhere, and to
change a block behind its name is what there is no command for yet. The
refusal names the blocks and counts their objects. Parts are not counted
among the objects of a layer by `layer list` or the panel.

*A block in the drawing.* `insert NAME POINT` adds one object,
`Entity::Insert { block, at }`: the block and the point its base point
is put on. It is a reference and not a copy of the parts, because that
is what a block is for (one definition, drawn in many places, in a file
that says so) and what a scale and an angle can be added to later
without changing what is stored for the parts. The parts are worked out
where they are wanted: `Block::placed(at, angle)` gives each part moved by
`select::moved` from the base point to `at`, so a point `p` of the block
lies at `at + (p - base)`, rounded once, the base point lies on `at`
itself, and a coordinate for which `at` and the base point agree is
copied. Taking the difference `at - base` first and adding it to every
point would round twice and can miss the point by a bit; the test that
puts a block on 205 points shows it does.

*A block put in turned.* `insert NAME POINT ANGLE` keeps the angle in the
insert, `Entity::Insert { block, at, angle }`, and `Block::placed` then
turns the parts it has moved about `at` with `array::turned`, the very
function `rotate` calls. That is the whole of it, and it is chosen for
what it promises: a block put in at an angle and exploded is, to the
last bit of every number, the block put in as it is, exploded, and
rotated about its point by that angle. A test holds it to that for the
63 drawings of `tests/format-1`, each kept whole as a block, at twelve
angles and four pairs of base point and point: 10,272 parts of all ten
kinds. What comes with `rotate` comes with it: a quarter turn swaps
the two distances of a point from the centre and a half turn changes
their signs, with no sine or cosine rounded; a text reads turned, a
level dimension measures upright after a quarter turn and along its
points after any other, the lines of a hatch run turned, the note of a
leader stays level. The base point is the centre of the turn, so it
stays on `at`.

The other way to do it was to turn each point's distance from the base
point and add that to `at` in one working, rounded once. It gives
cleaner numbers where `move` has rounded: put on 100.1,0.3, a point 0.1
to the right of the base point is kept at 100.19999999999999 (the
nearest number to the sum of the two numbers stored, which is not the
nearest to 100.2), and turned half round about 100.1 that is
100.00000000000001, where the one working gives 100. It was not taken
because the turned block would then not be what `rotate` makes of the
unturned one whenever the move rounds, which with corners such as
6.928203230275509 is often, and "as `rotate` does" would have needed a
footnote. An unturned insert has the same numbers either way, and where
the point and the base point are round numbers so has a turned one. If
the cleaner numbers are wanted, the change is in `Block::placed` alone,
and it should then be made for the unturned insert too.

The angle is kept as the number given and not brought into 0 to 360:
-30.1 and 329.9 are the same turn, but 360 − 30.1 is not a number that
is stored exactly, and the turn worked out from its neighbour can differ
in a last bit from what `rotate -30.1` gives. Any number of whole turns
is kept as 0 (`block::turn`), which is how an insert that is not turned
is told: it is then moved and nothing more, and written without an
angle.

*What `insert` asks.* The name, the point, the angle; the angle is a
number, or a point that way from the point of the block, and Enter for
0. A typed line that has the name and the point on it and ends there, or
goes on with another command, does not ask for the angle
(`Commands::insert_line_ends`, by `named_here`, which is set by the word
that names the block and cleared when its line has been handled):
`insert BOLT 120,40` was the whole command before there were angles, and
scripts and habit have it. Where the point is clicked, or typed on a
line of its own, the command is being answered a thing at a time and
asks for the angle next. While it does, `anchor` is the point of the
block, so ortho and the polar guides hold the mouse to their angles and
a click gives a quarter turn exactly, and the preview is the block
turned towards the mouse with the line that says which way. `@` goes on
being measured from the point of the block after a point has given the
angle. Another command typed where the angle is asked for takes over
and nothing is put in, as with `rotate` at its angle.

Every other `Entity` has in itself all that is needed to draw it, bound
it and point at it, and the code that does so is given an entity and
nothing else. An insert keeps to that by holding the block itself, as an
`Rc<Block>` shared with the list of blocks in `Drawing`, and not a name
or a place in that list. The blocks change in two ways only (the place
of a part's layer when a layer before it is deleted, and the settings of
a dimension among the parts when its style changes), and a refused line
puts both back; each of those makes a new copy of the block
(`Rc::make_mut`), and `Drawing::reblock` then gives every insert the
block of its name as it now is. So does reading a file, where an insert
is a name. A block cannot be made again or deleted yet; when it can,
`reblock` is where its inserts follow.

To the rest of the program an insert is its parts, by recursion:
`distance_to` is that of the nearest part, `bounds` the box round all of
them, a crossing box touches it where it touches one, and `list` gives
each part the lines it would have as an object there. Where the layers
matter the drawing is asked: `Drawing::shown(index)` is an entity as far
as it is on the screen, which for an insert means without the parts
whose own layers are off or frozen, and nothing at all when its own
layer is, or every part's. Picking, boxes and snaps go by that
(`Drawing::shapes` is what a snap may find a point of, the shapes among
the parts of inserts included), and so does the picture.
`Drawing::part_look` says how a part is drawn: what the insert has of
its own, then what the part has, then what the part's layer has, with
the two line type scales multiplied. An insert with nothing of its own,
which is how `insert` makes it, is therefore drawn exactly as the
objects the block was made of, and a test compares the two pictures
pixel for pixel. The layer of the insert decides whether it is seen at
all and whether it can be selected; its colour is not used. This is
simpler than the rule of other programs, where parts on layer `0` take
the layer of the insert, and it can be changed in `part_look` alone.

An insert `annotates`, as a dimension or a text does: it is not a shape
that is cut, carried on, offset, rounded or joined, no hatch takes it
for a boundary and no leader is tied to it. `dim` pointed at one is
refused, and a dimension given points on its parts is attached to
nothing, since what a dimension is attached to is an object and a point
of it by name. It moves by its point (`select::moved`), and a stretch
takes it when that point is in the box. It has no size, and its angle
is given when it is put in and not changed afterwards, so `rotate`,
`scale` and an array that turns its copies still refuse a selection
that has one; `array::placed` moves its point and leaves its angle,
which is what an array in rows and one that carries its copies needs.
`rotate` of an insert would be its point turned and the angle added to;
it is left for when that is asked for, since the sum of two angles is
one more place where a number is rounded. `block` refuses a selection with an insert in it: a block made of
inserts would have to be kept in step with the blocks under it, and
that waits until blocks can be made again. `explode` makes objects of
the parts, the first in the place of the insert and the rest at the end
of the drawing, each on its part's layer and with the look `part_look`
gave it.

A command that cannot start with what is selected (`rotate` with an
insert) says so and sets `Commands::balked`, and `submit` then drops the
rest of the typed line as it does after any word that is refused; before
this the words after such a command were taken for commands themselves.

**Picking.** A click picks the entity whose outline is nearest among those
that are seen, if that is
within 4 pixels times the text scale (8 pixels by default); of two equally
near, the one drawn later; one on a locked layer only if no other is in reach, and a hatch only if nothing else that is not locked is. The inside of a circle or closed polyline is empty
space; the inside of a solid hatch is the hatch. The distance is measured exactly: to the segment, to the circle, to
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
from `!press` to `!release` takes what is under those pixels. A `!click`
on a row of the layer panel is a click on that row, whose place depends on
the size of the window and of the text; `layer` typed does the same at any
size.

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

**Text on screen.** The window's text is a bitmap font kept in `font.rs`,
drawn at a whole-number scale (`--ui-scale`). Text inside drawings is
drawn in strokes that scale and turn with the drawing (`stroke.rs`): the
number of a dimension at the height its style gives, and what `text` and
`mtext` write.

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
at three zooms. For layers: the bookkeeping (an entity added, popped, taken
out, put on another layer, a layer deleted from the middle of the list,
entities pushed past it); what is seen and what is open; `pick`, a box and
a typed point against layers that are off, frozen and locked; every option
of `layer` with its report and its refusals, word by word and all on one
line; fifteen lines of `layer`, `properties` and `ltscale` that each end
in a word too many, two commands on one line among them, and lines
refused in the middle, each with the filing of the drawing, the selection
and the prompt compared before and after, beside the lines that change
nothing and keep their old complaint and the line that is right to its
end; a layer deleted into another with objects that have something of
their own, from a frozen layer, onto one that is off and one that is
frozen, and every refusal of it; the rows of the panel answering the
questions of rename, delete and off, with the lamp and the padlock
clicked and not switched; the layer of an object by a typed point on it
and off it, by a click, on a locked layer and on a hidden one; the
buttons' places under the rows in a tall window and a low one, their
clicks, and their boxes and labels in the drawn picture, lit and not;
all twelve commands that select or change, pointed at a locked
object by a typed point and by a click, each refused in the same sentence
with the drawing compared before and after; the layer of what each edit
makes; snaps onto locked layers and past hidden ones, typed and clicked;
`zoom extents` with layers off and frozen; the panel's rows, its clicks,
its scrolling and its coming and going with the drawing held still; the
colours, lineweights and marks in the drawn picture; and every script in
`examples/` played with the two lists checked to be in step after each
line. For line types: the dashes fitted to lengths from nothing to a
million million rounds, with the size of the pattern and the whole number
of rounds checked at each; the same dashes, to a tenth of a unit, for an
object at zooms from 0.75 to a million pixels a unit; fewer and longer
ones at a larger scale, and none on an object too short for the scale; the
zoom below which each is drawn whole, for a short object and a wide line
too, and nothing odd at the ends of what a scale and a zoom can be; a
pattern taken up part way and laid from the far end, on a line and on an
arc; in the drawn picture, the dashes and gaps of a hidden and of a centre
line counted pixel by pixel; a line of 200 units with its 23 dashes
counted at five zooms that show all of it, and looked at in the middle of
a dash and of a gap up to the closest view there is; the same line whole
just below 0.68 pixels a unit and in dashes just above, sooner when it is
6 pixels wide and later at a scale of 4; two lines at the drawing's scale
and at one of their own; polylines with sharp corners, with an arc side
that turns left and one that turns right, open and closed, at four zooms
each, walked a quarter of a pixel at a time against the one pattern
fitted to their whole length (each of these fails if the pattern is begun
again on a side, or laid along an arc from the wrong end); a polyline and
the same drawn from its other end, compared pixel for pixel; whole dashes
round a circle and at both ends of an arc; a pan, which moves the dashes
with the line; selected and marked objects over the same dashes; the
samples in the panel; `layer type` with every refusal; and `ltscale`
through its prompt, as a setting in the middle of another command, with
what `list` then says of a broken line and every refusal. For
properties: what an object has of its own through adding, popping, taking
out and moving to another layer; what a selection has in common, with
layers that give the same and layers that do not; each choice of each
property stepped forwards and back, from `varies` and from a lineweight
in the middle of the list; the command through its prompts, with every report word by
word and every refusal (a locked layer by `properties layer` and by `layer
put`, a locked object, colours, line types, lineweights and line type
scales that are none, a width in pixels), each leaving the drawing as it was; a line type scale of
its own given, multiplied with the drawing's, stepped by the arrowheads to
the most it can be, taken along by a copy and given back with 1; what a copy, an array, an offset, a
break and a fillet give what they make; in the drawn picture, an object
in its own colour, lineweight and line type against its layer's and back, and
the panel with nothing, one object and two that differ selected: the
brightness of each value, the arrowheads and which way they point, and
each sample or its absence; clicks on every part of every row; and the
two example scripts played after the plate. For lineweights: the list,
each of its values read with and without `mm` and with more or fewer
decimals, numbers beside the list, and every whole number from 1 to 8
refused with what it says; the pixels each is drawn with, none under one
and no two alike from 0.25 up; `layer new` and `layer lineweight` with a
weight, a width in pixels and a number off the list, each leaving the
layer as it was; `lwdisplay` through its prompt and in the middle of
another command; in the drawn picture, a line of 1 mm four pixels wide,
one pixel with lineweights not shown and eight at 2 mm when they are
shown again, with the sample in the panel the same throughout; and the
zoom below which a heavy dashed line is drawn whole, shown and not. For
matching: a target filed exactly as its source after a full match, and
drawn the same; each of the five copied alone and in groups, with the
rest of the target compared before and after; `only` on the line, alone
over several lines, before the source, ended by a point, by a wrong word,
by Enter with nothing named and by a click; `bylayer` copied as `bylayer`
onto another layer, with the colour that then comes out; a locked target
refused by a typed point and by a click with the filing unchanged, a
locked source read, and a target that follows it onto the locked layer
and out of the selection; `undo` back through three changes in order;
what the mouse marks at each step; a wrong word that leaves the earlier
targets changed; and a point that is none after two sides of a line,
which leaves both sides and asks again. For dimensions and stretch: what a
dimension reads across, up and along, in decimal; where its line runs
and each stroke of it, with arrowheads inside and outside; the number an
object keeps through deletes; a point attached to an end, a corner or a
centre and to nothing a rounding away; each rule of the lookup on its
own (an end that moves, a line moved by its own length and turned end
for end, a piece made since that kept the point, a neighbour that only
shares it, a polyline with a corner more, a corner cut off unevenly and
evenly, a polyline become a line, an object deleted with and without
another on the spot); the dimension line after its points went the same
way, different ways, and after it was moved itself; copies tied to
copies; what a stretch makes of each kind of object and of a dimension;
the commands through their prompts, options, clicks, snaps and refusals;
a plate with two dimensions moved, stretched, trimmed, broken, joined,
exploded, filleted, chamfered, copied, arrayed and deleted, with what
each dimension reads and is attached to after every step and after
`undo`; a dimension on a locked and on a frozen layer; a dimension in
the drawn picture, selected, and dashed before the click that places it;
and the three example scripts, the typed one at three zooms with every
dimension compared to the bit. For radius, diameter and angle dimensions,
rotate and scale: each stroke of a radius and of a diameter with the text
inside and outside and on a circle too small for the arrowheads, and the
arc carried on past either end; the corner of two lines, the four angles
by the place of the arc and the places that are in none, the arc, its
arrowheads, its extension lines and its number outside it, and the
number alone for parallel lines; a radius following its circle through a
scaling, a move and a cut down to an arc, with its text outside and
inside; a radius on an arc side through another corner cut off, an
explode, a join in place and a stretch; a radius whose circle is deleted
with and without another on the spot; an angle through a turn of one
line, a cut, a turn past the other line, a move of both, parallel and
back, a deleted line that shares the corner and one that does not, and a
rounded corner between two sides; copies of both; a turn and a scaling
to the stored number (10 at 30 degrees, 12.7 times 3); the commands
through their prompts, clicks, snaps and every refusal; what is picked
where a dimension lies on its object; the two rubber bands; and the
bracket script at three zooms with every dimension checked; a length
and an angle written at every number of decimals, in inches, and as
fractions down to 1/512, with the halves that go up and the numbers a
binary rounding gets wrong; a style changed and every dimension of it,
and no other, drawn in the new sizes there and then; the measurements
bit for bit the same after any change of decimals or units, and a
scaling worked out from what is measured, not from what was written;
every value a setting cannot have, refused with the style and the
dimensions as they were; a style made, set, renamed and deleted with
and without dimensions; `put`; a line with a mistake taken back whole;
the panel's rows, its clicks, its steps to both ends, its buttons and
its list scrolled, and its picture; and the two-style script at three
zooms with every reading and every measurement. For text: the font
(printable ASCII and the three signs, each glyph within its width and no
two alike, capitals six high on the baseline); a line written from its
point as it is justified and at any angle, the lines of a note, where a
click finds it and what bounds it; the codes of the signs and what is no
line and no height; `text` and `mtext` a word at a time and on one line,
with the height and the angle typed, pointed out and snapped; a text
whose words are `line 0,0 to 10, 5 @ c`; every refusal with the drawing
as it was; `textedit` for each thing it changes and each it refuses;
move, copy, rotate, scale, stretch, array and delete of a text, and
trim, extend, offset, break, fillet and the three dimension commands
refused; the strokes in the drawn picture, whole on a layer of dashes,
and dashed while they are typed; and `examples/text.cmd` at three zooms,
with the label 0.2 from the slot at both ends. For hatching: the areas
that a closed outline, crossing lines, lines and arcs end to end,
overlapping outlines, a ring in a plate, a circle standing on a line and
lines drawn twice shut in, each with its size worked out by hand, and
the strap of the bracket between its rounded corners and the leg; ends
that stick out and lines between shapes passed over; one gap, a line
that stops short, and of several gaps those round the point; where a
level line crosses straight and round sides, a point in and out of an
area and its holes, level, upright and slanted rulings with every line
ending on the outline, and a ruling too fine thinned out; a hatch
following a hole scaled, moved out and back, an outline stretched, both
moved together, itself moved alone; a hole and an outline deleted; a
boundary opened and closed again, also by `undo` in `trim`; overlapping
outlines moved apart and back; a boundary exploded, filleted, broken and
joined; copies and arrays tied to their own copies; picking after what
bounds it; every setting of the command, `undo`, the outline shown under
the mouse, every refusal with the drawing as it was, and the cutting and
measuring commands refused; the fill, the lines, the tint and the ring
round a gap in the drawn picture; a layer name on the line of its option
that is also a command; and `examples/hatch.cmd` with the two scripts
after it at three zooms, the area of the strap worked out by hand at
each step. For leaders: the nearest point and the spot on a line, a
circle, an arc and a polyline, and each spot giving its point back;
where the spot goes when the shape is moved, scaled, pulled by one end,
stretched by a side, trimmed beyond the arrow and from under it, given a
cut corner and cut from a circle to an arc; the strokes, the side the
note is on and the box it is pointed at in; a leader following a hole
moved, scaled and rotated and a plate stretched, moved with its shape,
moved alone, copied and arrayed with and without it, left by a shape
that is deleted and kept by one that is exploded, trimmed, broken,
joined and filleted; the command a thing at a time and on one line, with
clicks, with an end snap and without the centre snap, the shape marked,
the leader and the note shown beforehand, `undo`, and every refusal with
the drawing as it was; a leader in a style of its own, counted, put in
another and listed; `textedit` on its note; the cutting and measuring
commands refused; the line, the arrowhead and the note in the drawn
picture, dashed while the note is typed; and `examples/leader.cmd` with
the script after it at three zooms, every point of the leader 12 to the
left of where it was. For saving and opening: a number written and read
back to the last bit, the awkward ones by hand and 200000 with every bit
drawn at random, and what is no number refused; a text read back
whatever is in it; the file of a small drawing compared line for line;
every script in `examples/` played after the scripts it follows, with
the drawing written, read back as `open` reads it and compared after
every line that changes it, 650 drawings in all, every field with a zero
told from a negative zero, each written the same a second time and none
with anything to say when it is brought up to date, and the 16 of them
that have something waiting opened by the command and found as their
files have them; 400 drawings put together at random such as no command
makes, with any numbers, quotes and line ends in names and texts,
objects numbered out of order and kept copies that differ from what they
are copies of, read back as the format alone has them; a kept copy that
differs by the sign of a zero; entities with no number yet; every
refusal of a file, about 120 of them, each by its line and its sentence, and the
bracket cut after each of its bytes in turn, no part of it a drawing;
a file with other line ends, a byte order mark, spaces and empty lines
read the same; 4000 files damaged at random (lines lost, doubled and out
of order, a word from elsewhere, a character or a number changed, the
file cut anywhere), each refused or a drawing that is then fitted,
selected, listed, drawn and saved again without the program going down;
for DXF: a number written in full with its decimal point and read back
to the last bit, the awkward ones by hand and 200000 at random; the
colours the numbers stand for at 35 places, each colour with a name as
its namesake and 2000 colours at random each as the nearest there is;
the file of a small drawing pair for pair against one worked out by
hand; a second reading of the format that shares nothing with the
writing, run on every example after every line that changes its file
(577 files, with 171 texts in them, 36 of several lines, each line
found where the window draws it, and dimensions, hatches and leaders
counted as left out), on 400 drawings of any numbers, layers,
properties and texts at all, and
on an empty one, and on 25 files each broken in one way, every one
of which it refuses; a line of text written with its codes and read back
as it was, thirteen by hand and 20000 of percent signs and signs in any
run; `docs/dxf.dxf` the file `examples/dxf.cmd` writes,
to the byte, with one of everything in it; the file on the disk, over
itself, and into a folder that is not there; and by the command, what it
says of a file with everything in it, of one with objects left out, a
lineweight, a scale and a colour that is only near, and of one that
cannot be written;
a file written whole, over another and not at all, and one that is not
there, a folder, a picture and a script refused; each example that
follows others played twice, straight on and with the drawing saved and
opened in between, with the two drawings the same file and the two
histories the same after every line; six drawings opened in a window
that has seen nothing, drawn as in the window they were saved from to
the pixel, with their panels, and seen whole in the area the panels
leave; both commands through their prompts, the names they make and
refuse, a save and an open on one line, the words after an open acting
on the opened drawing, the drawing, the selection and the view untouched
by every refusal, and the rest of a refused line dropped. For blocks:
a block made of a selection typed on one line and asked for a thing at
a time, with the objects chosen first when there are none; its parts
compared with the objects, layer and properties and all, and the
objects, the selection and the file but for its block lines as they
were; a base point by a click near a centre, by a snap word and typed
with every digit; the blocks unchanged by a move, a stretch and the
deleting of everything; every refusal of a name, with the question left
standing and the rest of the line dropped; a layer and a style that a
block uses refused to `layer delete` and `dimstyle delete`, with and
without a layer or a style to take the rest; a layer deleted before a
part's, a rename and a changed style reaching the parts, and a refused
line putting all of it back; the blocks of a file line for line, the
refusals of block lines each by its line and sentence, a file with
blocks cut after each of its bytes, and blocks of anything at all among
the 400 drawings put together at random; the first line of a file, 1
before a drawing's first block and 2 after it with nothing else in the
file changed, a block refused in a file that says 1, and the 63 files of
`tests/format-1`, which the minicad from before the blocks wrote at the
end of each of its examples, each read and written again byte for byte; `examples/block.cmd` at three
zooms with the same file, and `examples/block-refused.cmd` after it.
For `insert`: the command on one line and asked a thing at a time, with a
click that snaps and the block shown at the mouse; a block put on 205
points, awkward ones and random ones, with its base point on each to the
bit and every other point the point plus its distance from the base
point; the refusals of a name; an insert selected, boxed, moved, copied,
arrayed, stretched and deleted as one object; ten things refused of one,
each by its sentence with the file unchanged; `explode` with the layers
and the look of the parts; parts hidden with their layers, for a click,
a box and a snap, and an insert following a deleted layer, a changed
style and a refused line; the picture of an insert against the picture of
the same objects copied there, pixel for pixel, unselected, selected and
with a layer off; its line in the file, twenty-two refusals of it, and
inserts among the 400 drawings put together at random, half of them
turned;
`examples/insert.cmd` at three zooms and `examples/insert-refused.cmd`.
For the angle: the three things asked for one at a time, with Enter, a
number, a click and a typed point for the angle, the block shown turned
towards the mouse, and Escape and another command putting nothing in; a
line that stops at the point, or goes on with a command, an angle, a
point or a snap word; whole turns kept as none; the corners of a plate
after a quarter, a half and three quarters of a turn, to the bit; the 63
drawings of `tests/format-1` as blocks, turned and exploded against
exploded and rotated; a turned insert listed, pointed at, boxed, snapped
to, moved, copied, arrayed, stretched, saved, opened and exploded; and
its picture against that of the same objects copied and rotated, pixel
for pixel at five angles.
Seventy-nine
tests are in `tests/window.rs`, and seventy-four of them open the real window under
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
dashed copies in its picture; `examples/layers.cmd`, with what it says of
its six layers and, in its picture, each layer's colour in the drawing
area, the dashes of the centre lines and of the two sides of the groove,
none of the layer that is off or the one that is frozen, and the lamps,
the snowflake, the padlock and the sample lines of the panel, two of them
in dashes; `examples/layers-far.cmd` and `examples/layers-close.cmd` after
it, where the dashes of the same centre line and the same groove are
measured in the three pictures and are the same ones, three tenths as
long from far off and 5.4 times as long from close to, with the crosses
on the holes whole from far off; `examples/ltscale.cmd` after it, with
what `list` says of the hidden edges at 1 and at 2 and their dashes twice
as long in its picture; `examples/ltscale-own.cmd` after that, where the
groove alone has the dashes it had at 1; `examples/ltscale-refused.cmd`,
with its nine refusals, its exit status and both scales as they were;
`examples/lwdisplay.cmd` after the plate, where the outline is one full
row of white between two half covered ones with lineweights shown and one
row alone without, the lines that were one pixel wide are the same pixel
for pixel, and the panel's sample of the outline is unchanged;
`examples/lineweight-refused.cmd`, with its nine refusals, its exit status,
no layer OLD and the layers listed as they were;
`examples/layers-housekeeping.cmd` after the plate, with its fourteen
refusals by line number, its exit status, the six layers it lists and, in
its picture, the hatching in yellow where there was none, the outline and
the dimensions pixel for pixel as they were, six rows, five lamps, no
snowflake and the fifth row marked;
`examples/match.cmd` after the plate and `examples/properties.cmd`, with
its one refusal by line number, its exit status, what `properties` says
of the two centre lines, the layers it lists and, in its picture, the
dimension line red from end to end where it was green, both centre lines
with two thirds of their length drawn where three quarters were, and the
layer panel the same to the pixel;
`examples/layers-locked.cmd` after it, with its six refusals, its exit
status, the outline listed the same before and after and the snaps that
still land on it; `examples/properties.cmd` after the plate, with what it
says, the panel in its picture and, in a second picture taken after
letting go, the hatching counted by colour: three gray lines, two yellow
dashed and one red dashed; `examples/properties-refused.cmd`, with its ten
refusals, its exit status and the line listed the same before and after;
`examples/dims.cmd` at two zooms, with what its seven dimensions read
before and after the copy is moved and stretched and what they are
attached to, and in its picture the green of the dimensions round the
original and round the copy and nowhere else; `examples/dims-clicks.cmd`,
with the corners and the centre its clicks snapped to, what the three
dimensions read after the stretch, and in its picture the two dimension
lines where they went and the dashed dimension under the mouse;
`examples/dims-refused.cmd`, with its ten refusals by line number, its
exit status and the four objects listed as they were;
`examples/dims-bracket.cmd` at two zooms, with what its six dimensions
read and are attached to, and in its picture the green of the dimensions
round the original and round the copy, more of it between the legs of the
copy, where the arc is longer; `examples/dims-bracket-clicks.cmd`, with
what its clicks pointed at and snapped to, what the three dimensions read
after the turn and the scaling, and in its picture the line where it was
turned to and the dashed angle under the mouse;
`examples/dims-bracket-refused.cmd`, with its twelve refusals by line
number, its exit status and the five objects listed as they were;
`examples/dimstyle.cmd` at two zooms, with everything it says of its
styles and its ten dimensions before and after the hole is scaled and the
leg rotated, and in its picture about twice the green
round the bracket in the style with the larger text, the mark of the
current style in the second row of the panel and no other;
`examples/dimstyle-clicks.cmd`, with the line each click stood for, and
in its picture the row of the setting that is asked for lit;
`examples/dimstyle-refused.cmd`, with its twenty-three refusals by line
number, its exit status and the styles and the dimension as they were;
`examples/text.cmd` at two zooms, with what it says of its label and its
note as they are written, turned, moved, scaled and changed, and in its
picture the yellow of the label going up to the right along the leg and
five bands of it for the five lines of the note;
`examples/text-clicks.cmd`, with every line of its history from the
first `text` on, and in its picture the note under the mouse marked and
the label not; `examples/text-refused.cmd`, with its twenty-two refusals
by line number, its exit status and the four objects listed as they
were; `examples/leader.cmd` with a script after it that saves the
bracket, saves it again over itself and saves it under another name once
the hole is moved, at two sizes of window, with what each save says, the
files the same byte for byte at both sizes, nothing left beside them, and
in them the hole, the hatch tied to it and the leader on it before the
move and after; a script whose saves cannot be written, into a folder
that is not there and onto a name a folder has, with what is said of
each by line number, its exit status, the `quit` after the first not
carried out, the file saved before as it was and the one saved after
whole; the bracket saved by one run of the program and opened by
another that has drawn nothing, which saves it again to the same bytes,
shows it whole in a picture that is the first run's to the pixel, layer
panel and all, and lists the leader after `examples/leader-moved.cmd` as
the first does; `examples/dxf.cmd` saved as a DXF at two sizes of
window, the file `docs/dxf.dxf` to the byte at both, with what the
history says is not in it and the `open` of it refused; five broken
files, a missing one and a `.dxf` asked for
after `examples/plate.cmd`, each refused by its line number in the
script and in the file, with the exit status and the picture of the
window as it was to the pixel),
a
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
screen is checked for the three dashed copies),
`tests/drive_layers.sh`, where `xdotool` clicks names in the layer panel to
choose the layer for a circle and a line, is refused the lamp of the
current layer, turns a layer off and on, locks it, is refused a click on
its circle, deletes the line and freezes the layer (the screen is checked
for each layer's colour, for the layer that is off and for the marks of
the panel),
`tests/drive_layer_buttons.sh`, where `xdotool` clicks Rename and the lamp
of a layer and types its new name, clicks Delete and an empty layer,
Delete and a layer with a line on it and then the layer the line goes on,
Delete and layer 0, which is refused, and Set by object and the line (the
screen is checked for the lit button while the question stands, for the
lamps of the layers that are left, and for the line, green and one wide
before, red and two wide after),
`tests/drive_dims.sh`, where `xdotool` gives a dimension two corners and
a place with three clicks, another a side and a place after Enter,
stretches the plate with two clicks for the box and one for the base
point, moves the plate alone, lists both dimensions by clicks where
their lines have gone, and deletes the plate with the Delete key (the
screen is checked for the dashed dimension before the click that places
it, and for both dimension lines where they went),
`tests/drive_dim_angles.sh`, where `xdotool` gives a diameter and a
radius a hole and a place with two clicks each and an angle two lines and
a place with three, selects one line with a click and rotates it about a
corner it clicks near, selects the hole and scales it about the centre a
click on it gives, lists all three by clicks where they have gone, and
deletes the hole with the Delete key (the screen is checked for the
dashed diameter before the click that places it, and for the turned line,
the quarter-circle arc of the angle and both dimensions of the hole
where they went),
`tests/drive_dimstyle.sh`, where `xdotool` clicks the row of a style to
make it current, puts two dimensions in it by a click on its row where
`dimstyle put` asks, steps its text, its arrowheads and its units by the
arrowheads of the panel, clicks the value of its decimals and types it,
makes a style with New, renames it with Rename and a click on its row,
and deletes both styles with Delete and clicks on the rows the
dimensions go to (the screen is checked for the panel and the mark of
the current style when it comes and after the first click, for more
white in the drawing once the text is larger, and for the panel gone and
the drawing pixel for pixel as it was when only `Standard` is left),
`tests/drive_text.sh`, where `xdotool` clicks the two ends of a line for
the point and the direction of a label, types it with its spaces, a
diameter sign and a plus-or-minus sign, types a note with the codes of
the signs, clicks the note and changes it (the screen is checked for the
label dashed along the line while it is typed and for nothing dashed
once it is entered),
`tests/drive_leader.sh`, where `xdotool` holds the mouse beside a hole,
clicks it for the arrow, clicks two more points, types the note with a
diameter sign, and then selects the hole by a click and moves it with
two more (the screen is checked for the hole marked before the click,
the leader dashed to the mouse after it, the note dashed while it is
typed, all of it drawn whole once entered, and the leader and its note
40 pixels right and 40 down once the hole is, with nothing left where
they were),
`tests/drive_save.sh`, where `xdotool` draws a line with two clicks, types
`save` and a name, types a save into a folder that is not there with
`quit` after it on the line, adds a circle and saves under the first name
again, asks for a file that is not there, and opens the first file by
typing the command again in full (the window is still open after the save
that failed, the two files have the line where the clicks put it and then
the circle as well, and the screen is checked for the circle after the
second save and, once the first file is opened, for the circle gone and
the line seen whole),
`tests/drive_match.sh`, where `xdotool` types `match`, clicks an orange
circle to copy from and a green line to change, types `only color` and
clicks a white line, clicks a locked line, which is refused, and ends
with the right button (the screen is checked for the circle and the line
under the mouse being marked, and for the green line orange and two wide
and the white line orange and one wide afterwards),
`tests/drive_props.sh`, where `xdotool` selects a line by a click and, by
clicks on the arrowheads of the properties panel, puts it on another
layer and gives it a colour, a lineweight and a line type scale of its own, clicks on the value of
its line type and types the answer, then selects it together with a
circle and steps their colour from `varies` (the screen is checked for
the panel with one object, with none and with two that differ, and for
the line red, eight wide and whole on a layer that is green, one wide and
dashed), and
`tests/drive_window.sh`, where `xdotool` types, clicks, scrolls and drags,
snaps a click onto the corner of a rectangle, types a length with the mouse
on a polar guide, lists a circle by a click and scrolls the history with
PageUp and the wheel; the snapshot is compared with the X server's copy of
the window, and the screen is checked for the rubber band, the snap marker,
the polar guide, the marked circle and the scrolled history. Those seventy-four need
`xvfb-run`, `xdotool`, `xwd` and ImageMagick.

## Known limits

- A leader has one line of note, level, and an arrowhead of one shape.
  Its arrow has to be on a line, an arc, a circle or a polyline: there
  is none that points at nothing, at a text or into an area. It is tied
  by a place along one side of one object, so an arrow on a circle that
  is turned about its own centre stays where it is (the circle is the
  same circle), unless the leader is turned with it. An arrow pushed to the new
  end by a trim that cut its spot away does not go back when the trim is
  undone inside `trim`, and a leader whose shape was deleted cannot be
  tied again. The dashed outline of a move or a stretch does not show
  the leaders that will follow.
- A hatch is solid or one set of parallel lines: there are no named
  patterns, crossed lines or dashes, and the lines are laid out from 0,0
  always. What is set when it is made cannot be changed afterwards but
  by rotating or scaling the hatch on its own, which turns and spreads
  its lines; otherwise it is deleted and made again. Its area is found
  from a point only, not from objects selected for it. It is tied to the
  objects that bounded it when it was made: one drawn inside it later is
  no hole until the hatch is made again, and once an object of its
  outline has been deleted it is tied to nothing and cannot be tied
  again. Text and dimensions do not keep the lines of a hatch off them.
  Finding an area cuts every seen object against every other whose box
  it overlaps, each time `hatch` is given a drawing that has changed:
  fine for thousands of objects, not for hundreds of thousands. A ruling
  that comes to need more than 5000 lines after its boundary has grown
  is drawn with every second or third line only. Two ends nearer than a
  billionth of the size of the drawing count as meeting; a gap wider
  than that, however small, is a gap.
- A text is typed anew to be changed: `textedit` does not put the old
  words in the command line, where they could only be rubbed out from the
  end in any case. A note cannot have an empty line, since Enter on one
  ends it, and does not wrap to a width. The point of a text is on the
  baseline of its first line, at the left, the middle or the right: there
  is no top or middle justification. There is one font, with no accents;
  a character it has not got is refused, not replaced. Nothing typed at
  the prompt for the words of a text can be an option, so a text cannot
  begin with `#` or `!` in a script unless it is on the line of its
  command. A text gives no object snap, not even its own point, and its
  height and angle are not in the properties panel.
- A distance is measured across, up or along the line between its two
  points and no other way, so one turned by 30 degrees, in an array or by
  `rotate`, becomes aligned. The
  number sits over the middle of its line whether or not it fits between
  the extension lines, and two dimensions put on one line overlap.
- A dimension style has five settings and no more: the extension lines
  begin 1 from their points and run 1.5 past the dimension line in every
  style, and there is no scale for all the sizes at once. Zeros at the
  end of a number are never written, an angle has the decimals of its
  style and no number of its own, and inches are not split into feet. A
  dimension has no setting of its own apart from its style: to make one
  differ, a style is made for it. `match` does not copy a style, and the
  properties panel has no row for it. The panel shows the settings of
  the current style only. An inch style takes the drawing to be in
  millimetres; a drawing made in inches would have to be scaled by 25.4
  first. The number written is rounded from the measurement as `list`
  shows it, to 9 decimals, so a length that differs from a half step
  only past its ninth decimal is rounded as if it were the half step.
- An angle is between two lines or straight sides, and is one of the four
  they make: never more than 180 degrees, and not the angle an arc spans.
  Its number is outside the middle of its arc and cannot be moved along
  it. A radius or a diameter has no centre mark, and its text lies along
  its line, not level.
- An angle whose two lines share a corner and whose one line is deleted
  keeps the corner end of that line attached to the other line, which has
  an end there too, as the rule for points says; only its far end comes
  loose. If the line that is left is then moved, that corner end goes
  with it and the angle changes, though half of it is on nothing.
- A radius or a diameter finds its arc again after a join or an explode
  by its centre and radius, to within a billionth of its size. Two arcs
  of one circle, such as the two pieces of a broken one, cannot be told
  apart that way, and the first drawn is taken. Fillet of two separate
  lines makes a new arc that nothing is attached to; a dimension is put
  on it afterwards.
- `rotate` and `scale` take a typed angle or factor, or for the angle a
  point; not a reference angle or length taken from the drawing. There is
  no `mirror`.
- A dimension point is attached only where it is exactly on an end, a
  corner or a centre when the dimension is made. A point on the middle of
  a side or on a crossing is free, and a free point is never attached
  later, not even to an end drawn onto it: the dimension has to be made
  again. The report and `list` say which points are free; nothing in the
  drawing shows it.
- Where two objects share a corner, a dimension on it is attached to the
  one drawn first, and follows that one if they part. Filleting two lines
  takes the dimension to the new end of its line, so a width measured
  corner to corner reads less; in a polyline the reading is kept (the
  nearer new corner, or of two equally near the one that changes the
  number least), which can be the corner at the far side of the cut.
- Deleting what a dimension is on leaves the dimension, with that point
  free. It reads the distance between its two points, which is true, but
  one of them is on nothing.
- The dashed outline of a move, a copy, a rotation or a stretch shows
  what is moved itself. Dimensions that will follow because their objects
  move are shown where they are until the click.
- `stretch` leaves an arc with one end in its box as it is, and moves an
  arc side of a polyline by its two corners with its bulge kept, so a
  quarter circle stays a quarter circle of another radius. It does not
  use the selection, has no way to add or take away objects after the
  box, and counts a dimension among the objects it reports. A typed
  length along ortho or a polar guide goes by way of the base point, not
  as a displacement of its own as in `move`.
- Each dimension is laid out again whenever it is drawn, pointed at or
  bounded: about 2.4 microseconds, so 5 ms a mouse move at the empty
  prompt with 2000 dimensions in the drawing, measured in a test build.
  Bringing 2000 dimensions up to date takes 0.3 to 0.6 ms after every
  word and click.
- A lineweight is drawn 4 pixels to the millimetre at any zoom and any
  size of screen: there is no paper yet, and no setting for how heavy the
  weights look. Everything from 0.13 to 0.25 mm is one pixel wide and
  cannot be told apart in the drawing. `lwdisplay` has no button: it is
  typed. The dashes of a line type are drawing units, with no size in
  millimetres either.
- The properties panel is shown only with the layer panel, so in a drawing
  with no layer besides `0` the typed command is the way, or `layer panel
  on`. A selected object is drawn in the colour of the selection, so its
  own colour is seen in the panel's patch and, in the drawing, once it is
  let go of. Stepping the layer in the panel moves the selection to each
  layer passed on the way. Nothing a `properties` or a `layer` line does
  can be undone but by doing the opposite; a deleted layer is made again
  with `layer new` and its objects put back on it by hand.
- A refused line changes nothing only for `layer`, `properties` and
  `ltscale`. A command that draws or edits keeps what it did before a
  wrong word on the same line, on purpose: `line 0,0 10,0 nowhere` has
  drawn the line, `circle 0,0 5 extra` the circle, and `match` has changed
  the objects before the wrong word.
- `match` takes its targets one at a time: there is no window or crossing
  box for them, and it does not act on the selection. It copies what the
  source has, so `only color` from an object that is `bylayer` gives
  `bylayer`, which on another layer is another colour. Copied from an
  object on a locked layer, the target lands on that layer and is locked,
  where `properties layer` and `layer put` refuse a locked layer. What
  is copied is asked for anew by every `match`; it is not remembered.
  There is no button for it in a panel.
- `layer delete` moves the objects of one layer to one other; they cannot
  be shared out, and several layers cannot be deleted in one line. A typed
  point after `layer set` takes the nearest object however far off it is,
  and says how far.
- There are three line types, and a layer has no line type scale of its
  own. An object goes from dashes to whole at one zoom, with no fading
  between, and the objects of a drawing do not all go at the same zoom.
  Seen from very close, one dash or one gap can fill the window, and in a
  gap nothing shows that an object is there. The dashes of an object are
  fitted to it, so they are about the size the scale says and not exactly;
  an object too short for the scale has smaller ones, down to a third,
  before it is drawn whole. A corner of a dashed polyline can fall in a
  gap.
- Where a straight side of a polyline meets an arc side, the two can be up
  to half a pixel apart on the screen: level and upright lines are moved
  onto whole pixels to stay sharp and arcs are not. It was so before line
  types; a dash that runs through such a join shows it more than a solid
  line did.
- A locked object cannot be a boundary for `trim` or `extend`, since the
  boundaries are the selection and the selection never holds a locked
  object. To trim against a locked outline, unlock it, trim, lock it again.
- `layer` ends the command it is typed in, and so does a click in the
  layer panel: the current layer cannot be changed between two points of a
  line. There is no undo for a `layer` change other than the opposite one.
- A layer's colour can be one the program uses for a mark of its own: the
  rubber band is a yellow, what a click would pick a light blue, the
  selection an orange, a snap marker a pink, a polar guide a green. Those
  marks are wider or dashed, but a layer in the same colour is harder to
  tell from them.
- `select all` takes objects on layers that are off, and they can then be
  moved or deleted unseen; the report says how many there are. Objects on
  a layer that is off also still act as boundaries or join if they were
  selected that way.
- The layer panel has a fixed width with room for the longest name, takes
  that width from the drawing area, and is not shown in a window less than
  twice as wide. Its rows are in the order the layers were made; they
  cannot be sorted or dragged, and a layer cannot be made or recoloured
  there, only by `layer`. A layer is renamed there by a click on Rename
  and on its row, but the new name is typed at the command line; there is
  no box to type in beside the row.
- A block can be made and inserted, and no more: no command lists the
  blocks, or makes one again, renames it or deletes it. Until one of the
  last three is there, a layer that a block has a part on and a
  dimension style that a part is drawn in cannot be deleted. The blocks
  of a drawing show in the reports of `block` and `insert` (which names
  them when asked for one that is not there) and in the counts `save`
  and `open` give, and nowhere in the window. A part that was a
  dimension, a hatch or a leader is attached to nothing. Blocks and
  inserted blocks are not in a DXF; its report counts them, so a
  drawing with inserts loses what they show.
- An inserted block has a point and an angle and no size: it is not
  scaled, and `rotate` and an array that turns its copies do not turn
  one that is in the drawing; it is turned by the angle `insert` is
  given, or exploded first. Put on a point where `move` rounds, a turned
  block carries that rounding round with it, as `rotate` would. A typed
  point by itself is followed by the angle, so a script that gives
  `insert` its name and its point on lines of their own needs an angle
  or `!enter` after them. Nothing is attached to its parts: a
  dimension on two of their corners does not follow when the insert
  moves, a hatch does not take them for a boundary, and a leader is not
  tied to them. A block cannot have an inserted block among its parts.
  Its parts are worked out again each time it is drawn or pointed at;
  what that costs with thousands of inserts of a large block has not
  been measured. `list` does not say which layer a part
  is on, and `insert` does not offer the last block again.
- `save` and `open` want a name every time: the program does not know
  which file a drawing came from or went to, so `save` alone does not
  save it again, the window does not show its name, and no file can be
  named when the program is started. The name is one word, so it has no
  spaces. `save` replaces a file of that name, and `open` the drawing in
  the window, without a question; each says afterwards what was there.
  `quit` and the close button do not ask first either, saved or not.
- The view, the selection and the drafting aids are not in a file: an
  opened drawing is shown whole, with the aids as the window has them.
- `open` checks that a file is a drawing the program can draw and work
  on, not that it makes sense: a dimension attached to an object that is
  not in the file is taken and comes loose at the next word, and a
  dimension whose settings are not those of its style keeps them until
  the style is next changed. A file `save` wrote has neither.
- A DXF has not been opened in any other program: nothing here can.
  What was done instead, and where it is most likely to be wrong, is
  under DXF above. It holds lines, circles, arcs, polylines, text and
  layers; not dimensions, hatches or leaders, not lineweights or the
  line type scale of a single object, and a colour only as one of 255.
  A text of several lines is a text for each line there, and a text is
  as long as the other program's font makes it: its point, height and
  angle are kept, its width is not. An arc
  that goes all the way round (its two angles the same) is written with
  those angles, and a program may take it for a full circle or for
  nothing. minicad does not read a DXF, its own or another's.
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
- `undo` exists only inside a command, for what that command has done
  so far (`line`, `polyline`, `trim`, `extend`, `offset`, `fillet`,
  `chamfer`, `break`, `match`, `hatch`, `leader`). A `delete`, a `move`
  and a `copy` cannot be taken back; a move can be made again the other way
  (`move 0,0 @-150,0`), a deleted object has to be drawn again.
- A click adds to the selection and never replaces it; Escape at the empty
  prompt empties it. `copy` makes one copy per run (Enter starts it again
  with the same objects). There is no `mirror` yet.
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
editing (mirror; rotate and scale by reference), the rest of dimensions (the
angle of an arc, zeros kept at the end, a style matched from one dimension to
another), the rest of text (the old words to correct, a snap onto its point,
its height in the properties panel), the rest of hatching (changing one
that is there, patterns), the rest of leaders (a note of several lines,
other arrowheads, one that points at nothing), then DXF and printing. Files
have been taken up ahead of that order: `save` and `open` write and read
minicad's own format, and `save NAME.dxf` writes the shapes and layers as a
DXF, now with text. Next for DXF: the chart tried in LibreCAD and AutoCAD,
then dimensions in it. Blocks and measuring have been taken up next:
`block` keeps a selection under a name with a base point, and `insert`
puts a block into the drawing at a point and at an angle; a scale for
it, `rotate` of one that is in the drawing, and measuring, come after. Entities stay a plain enum in `drawing.rs`; undo will replace
the bookkeeping each command does for itself, and has to restore
the selection along with the drawing.
