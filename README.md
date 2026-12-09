# minicad

A 2D drafting app with exact dimensions, built from scratch. So far: a window
with a grid, pan and zoom, a command line, commands for lines, polylines,
rectangles, circles and arcs, object snaps that put a point exactly on what
is already drawn, grid snap, ortho and polar tracking for the mouse,
selecting by click, window and crossing box, `move`, `copy` and `delete` on
what is selected, `trim` and `extend` to cut lines, arcs and circles back to
boundaries or carry them on to them, `offset` to copy an object a distance to
one side of itself, `fillet` and `chamfer` to round a corner or cut it off,
`break`, `join` and `explode` to cut an object in two, make one object of
several that meet end to end and take a polyline apart into its sides,
`array` to copy what is selected in rows and columns or round a centre,
layers with a name, a colour, a lineweight in millimetres and a line type (continuous,
dashed for hidden edges, long and short dashes for centre lines) that can
be turned off, frozen and locked, `ltscale` to set how long the dashes are
in drawing units, `lwdisplay` to draw every line thin, `properties` to put what is selected on another layer or
give it a colour, a lineweight, a line type or a line type scale of its own,
with a panel that shows what the selection has, `match` to make objects
like another one in all of that or some of it, and `list` to read any of
it back in numbers.
`DESIGN.md` says how it is put together, `FEATURES.md` what is done and what
is planned, `CHANGELOG.md` what changed and when.

![The window after examples/plate.cmd](docs/plate.png)

    cargo build --offline
    ./target/debug/minicad

## Drafting

Type at the command line; nothing needs to be clicked first.

| Type | To |
|---|---|
| `line` (`l`) | draw lines; give points until Enter. `close` joins back to the start, `undo` takes back a point |
| `polyline` (`pl`) | the same, kept as one object. `a` makes the next sides arcs that carry on from the last side, `l` goes back to lines: `pl 90,17 @60,0 a @0,16 l @-60,0 a close` is a slot |
| `rectangle` (`rect`) | two opposite corners; `@80,50` for the second makes it 80 by 50 |
| `circle` (`c`) | centre, then a radius, or `d` and a diameter, or a point on the circle. `circle 2p` takes the two ends of a diameter, `circle 3p` three points on it |
| `arc` (`a`) | three points: start, a point on the way, end. `arc c` takes centre, start, end. `arc` start `e` end radius takes a radius. Both run counterclockwise from start to end. An arc ends on the very points it was given |
| `select` (`sel`) | choose objects by typing: `w` or `c` and two corners, a point on one, `all`, `last`, `none`, `r` to remove |
| `move` (`m`) | move what is selected: a base point, then the point it is to go to |
| `copy` (`co`) | the same, leaving the original where it is |
| `delete` (`del`, `erase`) | delete what is selected |
| `trim` (`tr`) | cut off pieces of lines, arcs and circles where what is selected crosses them: point at each piece |
| `extend` (`ex`) | carry the end of a line or arc on to the first selected object it meets: point near each end |
| `offset` (`o`) | copy a line, an arc, a circle or a polyline a distance to one side of itself: the distance (or `t` for through a point), then for each copy the object and the side |
| `fillet` (`f`) | round the corner between two lines or arcs, or two sides of a polyline: the radius (0 for a sharp corner), then for each corner a point on each of the two |
| `chamfer` (`cha`) | cut the corner between two lines, or two straight sides of a polyline, off with a line: two distances, or `a`, a distance and an angle, then for each corner a point on each of the two |
| `break` (`br`) | cut a line or an arc in two at a point, or take the piece between two points out of a line, an arc or a circle: the object, the point, then a second point or Enter |
| `join` (`j`) | make one object of what is selected: lines in one line become one line, arcs of one circle one arc, anything else that meets end to end one polyline |
| `explode` (`xp`) | take each selected polyline apart into its sides, lines and arcs between the same vertices |
| `array` (`ar`) | copy what is selected in rows and columns (`r`: rows, columns, the distance between rows, the distance between columns) or round a centre (`p`: the centre, how many in all, the angle they fill, and whether the copies are turned) |
| `properties` (`pr`) | what is selected: `layer` and a name to put it on another layer; `color`, `type` or `lineweight` and a value to give it one of its own in place of its layer's, or `bylayer` to give that back; `scale` and a number for a line type scale of its own; alone, what the selection has of each |
| `match` (`ma`, `matchprop`) | make objects like another one: point at the one to copy from, then at each of the others, which take its layer, colour, line type, lineweight and line type scale; `only` and some of `layer color type lineweight scale` copies those alone, `all` everything again, `undo` puts the last one back |
| `lwdisplay` (`lwt`) | `on` or `off`: lines are drawn as wide as their lineweights say, or all one pixel wide |
| `ltscale` (`lts`) | the line type scale of the drawing: a number more than 0, by which the dashes and gaps of every line type are multiplied, in drawing units |
| `layer` (`la`) | layers: `new` with a name, a colour, a lineweight and a line type, `set` the one new shapes land on (by name, or by an object on it), `color`, `lineweight`, `type`, `on`, `off`, `freeze`, `thaw`, `lock`, `unlock`, `rename`, `delete` (with the layer its objects go on, if it has any), `put` what is selected on one, `panel`, `list` |
| `list` (`li`) | print the exact geometry of an object: click it, or type `last`, or a point on it |
| `osnap` (`os`) | choose the object snaps that are always on: any of `end mid cen int per tan nea`, or `all`, `none`, `on`, `off` |
| `snap` | grid snap: `on`, `off`, a spacing such as `5`, or `grid` for the grid as shown |
| `ortho` | `on` or `off`: clicks go level or upright from the last point |
| `polar` | polar tracking: `on`, `off`, or the angle between guides such as `15` or `45` |
| `zoom` (`z`) | `extents`, `window`, `in`, `out`, or a factor such as `2` |
| `pan` (`p`) | move the drawing by `dx,dy` |
| `snapshot` (`shot`) | save the window as a PNG |
| `help`, `quit` | |

A point is `10,20` (absolute), `@5,0` (from the last point), `@50<30` (length
50 at 30 degrees from the last point), `40<60` (40 from the origin at 60
degrees), or a left click. After the first point of a command a bare number
such as `50` is a length: 50 from the last point, the way the mouse points.
Words can share a line:
`line 0,0 100,0 @0,50 close`, `circle 0,0 d 50`. While a command waits for a
point, a dashed rubber band shows what a click would draw.

A shape that cannot exist (a circle of radius 0, three points in a line, an
arc radius too small to reach between its ends, a rectangle with no height)
is refused with a message and nothing is drawn.

Enter or right-click ends a command, and repeats the last one from an empty
prompt (`delete`, `join` and `explode` excepted). Esc cancels. The wheel zooms around the mouse;
drag with the middle button to pan.

## Snapping onto what is drawn

While a drawing command asks for a point, a click near a point of an object
that is already there gives that point itself, not the pixel under the mouse:

| Snap | Gives | Marker |
|---|---|---|
| `end` | an end of a line or arc, a corner of a polyline | square |
| `mid` | the middle of a line, an arc or a side of a polyline | triangle |
| `cen` | the centre of a circle, an arc or a round side; point at the centre or anywhere on the outline | circle |
| `int` | where two objects, or two sides, meet | cross |
| `per` | where a line from the last point meets the object squarely | square corner |
| `tan` | where a line from the last point touches a circle or arc | circle under a line |
| `nea` | the point of the object nearest the mouse | hourglass |

![A line being drawn to the middle of an arc](docs/snaps.png)

Before the click, the marker and the name of the snap show on the point that
will be used, the rubber band goes to it, and the status bar reads its
coordinates. A snap reaches 10 pixels. Of the `end`, `mid`, `cen` and `int`
points in reach the nearest to the mouse wins, and of two on one spot the
one earlier in the table. With none of those in reach, the object under the
mouse gives its `per`, `tan` or `nea` point, in that order, or its centre.

`end`, `mid`, `cen` and `int` are on from the start. `osnap` changes that:
`osnap end nea` and Enter keeps just those two on, `osnap off` and `osnap on`
switch them all, and the status bar says `osnap off` while they are off. The
other three answer anywhere along an object, which is why they are not on
unless asked for.

Any snap can be asked for by name for one point, whatever is on. Type the
word and then click: the click has to find that kind of point within its 10
pixels, or it is refused. Or type the word and a point: the nearest point of
that kind to it is taken, however far away it is and whatever the zoom, so a
script that only types draws the same thing at any zoom.

    line end 99.5,0.5 @0,40          from the end nearest 99.5,0.5, then 40 up
    circle cen 81,41 8               about the centre nearest 81,41
    line mid 0.5,30.5 tan 78,47.5    from the middle of a side to touch a circle

Typed, `cen` is the nearest centre (a click also takes the centre of an
outline it is on), `per` and `tan` choose among the points on every object
where a line from the last point meets it squarely or touches it, and `nea`
is the nearest point of any object. A typed snap is refused only if the
drawing has no such point at all.

`none` before a click takes that click as it is. A point typed without a snap
word is always taken exactly as typed. `per` and `tan` need a point to come
from, so they work from the second point of a command on. In `arc`, `end`
after the start point and `center` before it are the command's own options;
the snaps there are `endp` and `cen`.

## Grid snap, ortho and polar tracking

Three more aids act on clicks while a drawing command asks for a point. An
object snap in reach comes before all of them, and a typed point is never
moved by any of them.

- **Grid snap.** `snap 5` puts a click on the nearest point of a grid of 5;
  `snap grid` uses the grid as shown, which changes with the zoom; `snap off`
  and `snap on` switch it. A dot shows the grid point a click would go to.
- **Ortho.** With `ortho on`, a click after the first point of a command goes
  level with the last point or straight up or down from it, whichever way
  the mouse is further off.
- **Polar tracking.** With `polar 15`, guides leave the last point every 15
  degrees. When the mouse is within 10 pixels of one, a dashed guide line is
  drawn through to the edge with its angle beside it, and a click lands on
  the guide. Away from the guides a click is free (or goes to the grid).

![A line being drawn along the polar guide at 60 degrees](docs/tracking.png)

A length typed while ortho is on or the mouse is on a guide goes exactly
along that direction: `40` on the 30 degree guide is the point `@40<30`
gives, to the last bit, and the command panel says so (`  @40<30`). Away
from any guide the length goes towards the mouse.

Ortho and polar tracking turn each other off. The status bar names what is
on (`snap 5   polar 15°`). These three and `osnap` can be typed in the middle
of another command, which carries on afterwards: `line 0,0 10,0`, then
`ortho on`, and the line is still asking for its next point. The other
corner of a rectangle is not held by ortho or the guides.

## Selecting and editing

At the empty prompt the left button selects:

- **A click** on an object selects it (the nearest outline within 8 pixels,
  shown in blue before the click). Each click adds one.
- **A drag to the right** draws a window, with a solid blue edge. It takes
  only the objects that are wholly inside it.
- **A drag to the left** draws a crossing box, with a dashed green edge. It
  takes every object it touches.
- **Shift** with a click drops that object from the selection; with a drag
  it drops what the box takes.
- **Esc** at the empty prompt lets go of the whole selection.

What is selected is drawn in orange and counted in the status bar (`9
objects (1 selected)`). While a box is being dragged, the objects it would
take if let go are shown in blue.

![A crossing box being dragged over the corner of a plate](docs/selecting.png)

`select` does the same from the keyboard, and stays on until Enter:

    select w -60,-40 60,40      what is wholly inside the window between two corners
    select c 50,0 70,10         what a crossing box between two corners touches
    select 15,0                 the object nearest that point, however far
    select all                  or last, or none
    select r 15,0               r: from here on, what is named is dropped; a to add again

Typed, a selection does not depend on the zoom: the corners are exact, and
a point takes the nearest object without a reach in pixels. An object on
the edge of a window counts as inside it. The space inside a circle or a
closed polyline is not part of it, so a crossing box in the middle of a
circle takes nothing.

`move` and `copy` then ask for a base point and a second point, and take the
selection from the one to the other. Both are points like any other: object
snaps and snap words, grid snap, ortho, polar guides and a typed length all
work, from the base point, and a dashed outline shows where the selection
would go. `delete`, or the Delete key at the empty prompt, removes it.

    copy end -61,-41 @150,0     from the corner nearest -61,-41, 150 to the right
    move 0,0 @40<30             40 at 30 degrees
    move cen 24,14 end 99,1     the centre of a hole onto the end of a line

A second point typed as a distance (`@150,0`, `@40<30`, or a length along
ortho or a guide) adds exactly that to every coordinate, whatever the base
point: `examples/copy.cmd` copies a plate and lists both, and each number of
the copy is its original plus 150.

    object 3 of 10: circle   center 24.248711305964285,14   radius 4   diameter 8   circumference 25.132741229   area 50.265482457
    object 8 of 10: circle   center 174.2487113059643,14   radius 4   diameter 8   circumference 25.132741229   area 50.265482457

A second point that is clicked, snapped or typed in full puts the base point
exactly on it. After a move the same objects stay selected; after a copy the
originals do, and the copies are added at the end of the drawing. With
nothing selected, `move`, `copy` and `delete` ask what to act on first:
click, drag or type as in `select`, then Enter.

There is no undo yet: a deleted object has to be drawn again.

## Trimming and extending

`trim` and `extend` take the selection as their boundaries. With nothing
selected they ask for them first, the way `move` does: click, drag or type
as in `select`, then Enter or the right button. After that every click is a
piece to cut off, or an end to carry on, until Enter:

- **`trim`**: click a line, an arc or a circle. The piece under the mouse
  goes, as far as the nearest boundary on each side of the click. A piece
  cut out of the middle leaves two objects; a circle cut between two places
  becomes an arc. Before the click, the piece that would go is shown in
  blue.
- **`extend`**: click a line or an arc near one end. That end is carried
  on, straight or round, to the first boundary it comes to. Before the
  click, what would be added is shown dashed.
- **`undo`** (`u`) puts back the object changed last, as often as there is
  one, while the command is still running.

![The mouse over a piece of a circle that trim would cut off](docs/trim.png)

Typed, a point stands for a click: the object nearest to it, however far,
and the place on that object nearest the point. So a script trims the same
at any zoom:

    trim 30,60                  with nothing selected: the object nearest 30,60 is a boundary
                                (Enter)
    50,0                        the piece of the object nearest 50,0 that 50,0 is on
    select all                  everything is a boundary ...
    trim 30,60 30,-60           ... and two pieces go
    extend 151,50               the end nearer 151,50 of the object nearest it

The new end is the point where the two objects meet, the one an `int` snap
gives. A line stores its ends, so its new end is that point to the last
digit, and where the meeting point is a round number the end is that round
number, at any slope: `examples/trim.cmd` cuts a circle of radius 50 about
150,0 with a line at 45 degrees and lists

    object 4 of 7: line from 90,-70 to 120,-40   length 42.426406871   angle 45°   delta 30,30
    object 5 of 7: line from 190,30 to 220,60   length 42.426406871   angle 45°   delta 30,30

An arc stores its two ends as well, beside its angles, so the same holds for
it: the circle of radius 50 about 0,0 cut by the upright at x = 30 lists

    object 1 of 7: arc   center 0,0   radius 50   start angle 53.13010235415598°   end angle 306.86989764584405°   counterclockwise through 253.739795292°   length 221.429743559   from 30,40 to 30,-40

and an end that is not touched stays as it was, however often the arc is
trimmed or extended after that.

The awkward cases:

- **A boundary that crosses twice.** A circle is cut between the two
  crossings on the side of the click. A line or an arc carried on stops at
  the crossing it comes to first; pointed at again, it goes on to the next.
- **A line that only just touches a circle or an arc** meets it in one
  point, the foot of the centre on the line, and a line or an arc is cut
  there or carried on to there. A line that misses the circle by less than
  a million-millionth of the size of the two still counts as touching, and
  so does one that dips inside it by no more than the rounding of the
  numbers; further out it does not meet the circle, further in it crosses
  twice. A whole circle touched in one point is refused, since a piece of a
  circle lies between two.
- **Nothing to meet.** An end that reaches no boundary, a piece that no
  boundary crosses, a circle given to `extend`, a polyline given to either:
  each is refused in red with the reason, ending in `Nothing changed.`, and
  the command goes on asking. `examples/trim-refused.cmd` has six of them
  and lists the drawing before and after.

      Object 2 (line) carried on from its end at -70,60 never meets a boundary. Nothing changed.

- **A boundary at the end already.** A crossing at an end of the object cuts
  nothing off, and an end that is on a boundary is carried on past it to the
  next one.
- **In one line, or on one circle.** A line carried on to another that lies
  in the same line stops at its near end; an arc carried on to another arc
  of its own circle likewise.

The sides of a polyline (a rectangle, a slot) are boundaries like any other
object, but a polyline itself is not trimmed or extended yet. A boundary
has to be there where the end arrives: extend does not carry the boundary
on. Once the command has ended there is no undo.

## Offsetting

`offset` makes a copy of an object a set distance to one side of it: a
parallel line, a larger or smaller circle or arc about the same centre, or
an outline inside or outside a polyline. It asks three things:

1. **The distance**, a number. Or `t`, and each copy goes through a point
   instead.
2. **The object**: click it. While `offset` waits, the object under the
   mouse is shown in blue, and the one picked stays blue.
3. **The side**: click anywhere on the side of the object the copy is to
   be on. Before the click the copy is shown dashed and follows the mouse
   from one side to the other. After `t` this is the point the copy goes
   through, and a snap gives it exactly: `cen` and a click on a hole puts a
   line through the centre of the hole.

Then it asks for the next object, until Enter. `undo` (`u`) takes back the
copy made last. The original stays as it is; the copy is a new object at
the end of the drawing.

![A slot picked for offset, with the copy a click would make](docs/offset.png)

Typed, a point stands for each click: the object nearest the first point,
however far, and the side the second point is on. So a script offsets the
same at any zoom:

    offset 5                    5 to one side
    20,15 0,30                  the object nearest 20,15, on the side 0,30 is on
    20,15 40,0                  the same object, on its other side
                                (Enter)
    offset t 20,15 -6,8         the object nearest 20,15, through -6,8

What each kind of object becomes:

- **A line** moves square to itself. A level or upright line has the
  distance added to one coordinate and nothing else touched; a line on a
  3-4-5 slope moved by 5 moves by exactly 3 and 4.
- **A circle or an arc** keeps its centre and its angles; the radius grows
  outside and shrinks inside, and the ends of an arc move straight out or
  in.
- **A polyline** has every side moved over, straight or round, and the
  sides are joined up again where they meet, carried on if need be: sharp
  corners stay sharp, and an arc that left its neighbours smoothly still
  does. A slot offset by 2 is a slot 2 bigger all round, with two half
  circles about the same centres.

`examples/offset.cmd` does all of these with round numbers and lists the
copies:

    object 2 of 21: line from -3,4 to 37,34   length 50   angle 36.869897646°   delta 40,30
    object 10 of 21: arc   center 200,0   radius 60   start angle 53.13010235415598°   end angle 143.13010235415598°   counterclockwise through 90°   length 94.247779608   from 236,48 to 152,36
    object 13 of 21: polyline, closed, 4 vertices
      1  90,-82    line to 2   length 60   angle 0°
      2  150,-82   arc to 3   center 150,-72   radius 10   270° to 90° ccw   length 31.415926536   bulge 1
      3  150,-62   line to 4   length 60   angle 180°
      4  90,-62    arc to 1   center 90,-72   radius 10   90° to 270° ccw   length 31.415926536   bulge 1
      total length 182.831853072   area 1514.159265359

The awkward cases:

- **Inward by the radius or more.** A circle or an arc offset towards its
  centre by its radius or more would have nothing left, and is refused:

      Object 1 (circle) has a radius of 5 and cannot be offset inward by 8: nothing would be left of it. Nothing changed.

- **A side that closes up.** Inside a plate with a corner cut off, the short
  side gets shorter the further in the copy is, until nothing is left of
  it. From then on it is left out, the sides either side of it are joined
  to each other, and the report names it. The plate in the example is 100
  by 60 with a corner cut off by a side 10 long, which closes up at 12:

      Object 15 (polyline) offset by 6: the new polyline is object 16.
      Object 15 (polyline) offset by 15: the new polyline is object 17. Side 2 closed up at that distance and is left out.

      object 16 of 21: polyline, closed, 5 vertices
        1  6,-194    line to 2   length 84   angle 0°
        2  90,-194   line to 3   length 5   angle 36.869897646°
        3  94,-191   line to 4   length 45   angle 90°
        4  94,-146   line to 5   length 88   angle 180°
        5  6,-146    line to 1   length 48   angle 270°
        total length 270   area 4218
      object 17 of 21: polyline, closed, 4 vertices
        1  15,-185   line to 2   length 70   angle 0°
        2  85,-185   line to 3   length 30   angle 90°
        3  85,-155   line to 4   length 70   angle 180°
        4  15,-155   line to 1   length 30   angle 270°
        total length 200   area 2100

  A rounded corner offset inward past its radius goes the same way and
  leaves a sharp corner; a tab narrower than twice the distance goes
  whole.
- **Everything closes up.** A plate 60 across offset 30 inward has nothing
  left, and is refused saying so.
- **An outline that would come apart.** Two rooms joined by a passage 4
  wide, offset 3 inward: the passage has closed and what is left is two
  rooms, which is not one outline. This is refused, with the place:

      Object 4 (polyline) cannot be offset by 3 to that side: near 60,-79 the copy would pass closer than that to another part of the outline, which pinches shut or doubles back there. Nothing changed.

- **A corner whose sides no longer meet.** Outside a round bite in the side
  of a plate, the bite's arc shrinks and the side beside it moves away; far
  enough out the two no longer meet however far they are carried on. The
  corner is then rounded, with an arc about where the corner was, so the
  copy stays joined up and stays the distance away all the way round. The
  report says how many corners that was done to.
- **A point that names no side.** A point on the object itself, or for `t`
  the centre of a circle, is refused.

A refusal ends in `Nothing changed.`, leaves the drawing as it was, and the
command asks for an object again. `examples/offset-refused.cmd` has six of
them and lists the drawing before and after. Whatever copy of a polyline is
given back has been checked: no part of it is nearer the original than the
distance, it does not cross itself, and it is on the side asked for.

An outline that comes apart into several is refused, not split. A copy that
goes through a point goes through it exactly where the side beside the
point is level or upright, and to the last digit or so otherwise. Once the
command has ended there is no undo.

## Rounding and cutting corners

`fillet` puts an arc of a given radius in the corner between two objects,
touching both, and cuts both back or carries them on so that they end
where it touches. `chamfer` does the same with a straight line. Both ask
for a size and then, until Enter, for two objects at a time:

1. **The size.** For `fillet` a radius; 0 makes a sharp corner. For
   `chamfer` two distances from the corner, the first along the object
   pointed at first; or `a`, then one distance and the angle the cut makes
   with the first object. `chamfer 0 0` is a sharp corner too.
2. **The first object**, with a click on the piece of it that is to stay.
3. **The second**, the same way. Before the click, both are shown in blue
   and the arc or the line the click would make is shown dashed.

![The left side of a plate picked for fillet, with the arc a click on its bottom side would make](docs/fillet.png)

The corner is where the two meet, carried on if they stop short. Where an
object runs on past the corner (two lines that cross), the click says which
side of the corner stays, and the piece on the other side goes. Where it
stops short of the corner, or ends on it, the click only names the object.
Typed, a point stands for each click, and the object nearest it is taken,
however far, so a script does the same at any zoom:

    fillet 10                   radius 10
    50,0 100,30                 the objects nearest 50,0 and 100,30
                                (Enter)
    fillet 0 20,-185 95,-185    both carried on or cut back to their corner
    chamfer 5 3 50,0 100,30     5 along the first from the corner, 3 along the second
    chamfer a 10 30 50,0 100,30 from 10 along the first, at 30 degrees to it

What can be given:

- **Two lines.** The arc and the two lines' new ends are three objects:
  the lines keep their places in the drawing and the arc (or the chamfer's
  line) is added at the end.
- **A line and an arc, or two arcs** (`fillet` only). An arc is carried on
  or cut back round its own circle. Where the line crosses the arc there
  are four corners; the two clicks say which one, inside the arc or
  outside it.
- **Two sides of one polyline that share a corner**, straight or round
  (`chamfer`: straight). The arc or the cut becomes a side of the polyline,
  which stays one object. A side may be used up to its far end: a plate 16
  wide with both corners of an end rounded at 8 has a half-round end.

The points where the arc touches are worked out so that round numbers come
out round, and each is stored once and used for both the end of the object
and the end of the arc. `examples/fillet.cmd` makes nine corners with
numbers that can be checked by hand, and lists every object:

    Objects 1 (line) and 2 (line) filleted with a radius of 10: they now end at 90,0 and 100,10, and the arc between those points, about 90,10, is object 3.
    Objects 8 (line) and 7 (arc) filleted with a radius of 15: they now end at 239,37 and 230,40, and the arc between those points, about 239,52, is object 9.

    object 1 of 24: line from 0,0 to 90,0   length 90   angle 0°   delta 90,0
    object 2 of 24: line from 100,10 to 100,60   length 50   angle 90°   delta 0,50
    object 3 of 24: arc   center 90,10   radius 10   start angle 270°   end angle 0°   counterclockwise through 90°   length 15.707963268   from 90,0 to 100,10
    object 7 of 24: arc   center 200,0   radius 50   start angle 53.13010235415598°   end angle 90°   counterclockwise through 36.869897646°   length 32.17505544   from 230,40 to 200,50
    object 8 of 24: line from 239,37 to 280,37   length 41   angle 0°   delta 41,0
    object 9 of 24: arc   center 239,52   radius 15   start angle 233.13010235415598°   end angle 270°   counterclockwise through 36.869897646°   length 9.652516632   from 230,40 to 239,37

The awkward cases:

- **A radius of 0** adds nothing: both objects end on the corner itself,
  the point an `int` snap gives for them. Two that already end there are
  left alone, and it says so.
- **Parallel lines** never meet, so there is no corner, whatever the
  radius:

      Objects 1 (line) and 2 (line) are parallel: carried on they never meet, so there is no corner to round. Nothing changed.

- **A radius too big to fit.** The arc has to touch each object before the
  end it keeps. Where it would not, it says how far along it would touch:

      Objects 3 (line) and 4 (line) cannot be filleted with a radius of 80: the arc would touch object 4 (line) 80 from the corner at 300,0, and it ends 60 from there. Nothing changed.

  Touching at the very end would leave a line of no length and is refused
  as well, except in a polyline, where the side is then left out. Inside
  an arc, a radius that the space between the line and the arc has no
  room for is refused (`no arc that size fits in the corner between
  them`).
- **A line that only touches an arc**, or two sides of a polyline that
  leave each other smoothly, make no corner: refused, though a radius of 0
  still ends a line and an arc on the point where they touch.
- **What has no corner to give**: a circle, the same object twice, a side
  of a polyline with anything but the side next to it, a line and an arc
  that never meet.
- **A chamfer** needs straight lines, distances that both fit, and an
  angle at which the cut does reach the second line.

A refusal ends in `Nothing changed.`, leaves the drawing as it was, and the
command asks for a first object again. `examples/fillet-refused.cmd` has
ten of them and lists the drawing before and after. `undo` (`u`) takes back
the corner made last; once the command has ended there is no undo. Lines
that are filleted a second time with another radius are moved to the new
arc, and the old arc stays in the drawing to be deleted.

Not there yet: an arc between a line and an arc that do not meet, a circle
as one of the two, a polyline joined to another object, all the corners of
a polyline at once, and changing the radius of a corner of a polyline that
is already rounded. In a corner of a polyline next to an arc side, the
touching points are right to a rounding but not to the last digit: a
polyline keeps no centre for its arc sides, only their ends and how far
they bulge.

## Breaking, joining and exploding

`break` cuts one object; `join` makes one object of several; `explode`
takes a polyline apart. The three undo each other: a line broken at a
point and joined again is the line it was, and a polyline exploded and
joined again has the vertices it had.

**`break`** asks for the object, then for the point to break it at, then
for a second point. Enter (or the right button) in place of the second
point breaks at the first: two lines, or two arcs with the same centre and
radius, that both end on that point. With a second point the piece between
the two is taken out. Then it asks for the next object, until Enter.

![A circle picked for break, its top given as the first point, with the quarter a click at its left would take out](docs/break.png)

    break 50,0 40,0                 then Enter: the line through 50,0 is cut at 40,0
    break 30,60 15,40 45,80         the piece from 15,40 to 45,80 is taken out
    break 135,20 int 152,41         then Enter: cut where another object crosses it
    break 400,0 500,0 450,50        a circle: the quarter from 500,0 round to 450,50 goes

- **The points take snaps**, clicked or with a snap word, so a break can be
  put on a crossing, a middle or an end of something else. A point that is
  on the object becomes the new end as it stands. A point that is not
  stands for the point of the object nearest it, and the report says which
  that is: `135,-59.5 is not on it, so the point of it nearest that is
  used, 135.24,-59.68.`
- **A second point at or past an end** takes the piece out up to that end,
  and one piece is left.
- **A circle** needs two points. The piece counterclockwise from the first
  to the second goes, and what is left is an arc; give them the other way
  round for the other piece.
- **The piece beyond the break** becomes the last object of the drawing, so
  every other object keeps its number. While the second point is asked for,
  the piece a click would take out is shown in blue. `undo` (`u`) puts the
  object broken last back.
- A click on a circle or an arc gives the point under the mouse here, not
  the centre as it does for other commands; type `cen` to ask for a centre.

`examples/break.cmd` breaks nine objects and lists each before and after:

    object 3 of 11: line from 120,0 to 180,80   length 100   angle 53.130102354°   delta 60,80
    Object 3 (line) broken at 150,40: it now runs from 120,0 to 150,40, and the piece beyond, from 150,40 to 180,80, is object 12.
    object 3 of 12: line from 120,0 to 150,40   length 50   angle 53.130102354°   delta 30,40
    object 12 of 12: line from 150,40 to 180,80   length 50   angle 53.130102354°   delta 30,40

Refused, with the reason: a point that is an end of the object (nothing
would be cut off), two points that take in the whole of it, a circle with
one point or with two that are one, the centre of a circle or an arc as a
point, and a polyline (explode it first, then break the side).

**`join`** acts on what is selected, or asks for it first and joins at
Enter. Lines, arcs and open polylines can be joined. Two ends meet when
they are the same point, to the last digit, and every end has to meet
exactly one other, so that the pieces make one run, or one ring.

- **Lines in one line** become one line from the first end to the last.
- **Arcs of one circle** become one arc.
- **Anything else** becomes one polyline through the same points, with each
  arc as an arc side between the ends it had. It is closed if the last
  piece comes back to the start of the first.

The pieces can be drawn in any order and either way round; the result runs
the way the earliest drawn of them does, and takes its place. The objects
after the others move up, and the new object is what is selected.

    Objects 3, 4, 5, 6 and 7 joined into one closed polyline of 5 sides: it is object 3 of 12.
    object 3 of 12: polyline, closed, 5 vertices
      1  250,10   line to 2   length 50   angle 90°
      2  250,60   line to 3   length 100   angle 180°
      3  150,60   line to 4   length 60   angle 270°
      4  150,0    line to 5   length 90   angle 0°
      5  240,0    arc to 1   center 240,10   radius 10   270° to 0° ccw   length 15.707963268   bulge 0.41421356237309503

Refused, with the reason and the numbers, leaving the drawing and the
selection as they were:

- **Ends that do not touch.** It names the two ends that come nearest and
  says how far apart they are, however little that is:
  `Object 3 (line) ends at 100,-40 and object 4 (line) at
  100.00000000000001,-40: those ends are 0.0000000000000142 apart and do
  not touch.` (`fillet` with a radius of 0 brings two such ends onto one
  point.)
- **Pieces that overlap**: two lines in one line, or two arcs of one
  circle, that share a stretch, a line that doubles back along the one
  before it included. It says from where to where.
- **An end on the middle of another object**, which is not end to end:
  break that object there first.
- **More than two ends on one point**, a circle or a closed polyline (no
  ends), fewer than two objects, and pieces that close up by themselves
  with others left over.

**`explode`** acts on the selection in the same way. Each polyline becomes
its sides: a line or an arc between the very vertices the side had. The
first side takes the place of the polyline and the others go to the end of
the drawing, so every other object keeps its number; the sides are what is
selected, so `join` straight after puts the polyline back. An arc is kept
counterclockwise, so a side that turned clockwise is an arc between the
same two ends named the other way round. Lines, arcs and circles in the
selection are one piece already and are left alone.

    Object 2 (polyline, closed) exploded into 4 lines and 2 arcs: side 1 is still object 2, and sides 2 to 6 are objects 8 to 12.
    object 8 of 12: arc   center 240,10   radius 10   start angle 270°   end angle 0°   counterclockwise through 90°   length 15.707963268   from 240,0 to 250,10

A polyline keeps the two ends of an arc side and how far it bulges, not its
centre. The ends are kept to the last digit through `join` and `explode`.
The centre and the radius are worked out again: they come back as the
number they were when that has nine decimals or fewer (a centre at 240,10,
a radius of 10), and to a rounding of it otherwise (the centre of an arc
drawn through three arbitrary points can change in its last digit or two).
A bulge that goes out through `explode` and back through `join` came back
the same for about six in ten of the random sides tried, and differed in
its last digit or two otherwise.

`examples/join.cmd`, `examples/explode.cmd` and `examples/break.cmd` list
everything before and after; `examples/join-refused.cmd` and
`examples/break-refused.cmd` have the refusals. Once `join` or `explode` is
done there is no undo for it but the other of the two.

## Arrays

`array` copies what is selected (it asks for a selection first if there is
none), either in rows and columns or round a centre.

![Six holes arrayed round a flange, and a key about to be carried round it unturned: its three copies dashed](docs/array.png)

    array r 3 4 12.7 25.4       3 rows 12.7 apart, 4 columns 25.4 apart
    array r 1 6 -20             one row of 6, each 20 to the left of the one before
    array p 0,0 6 360 y         6 in all round 0,0, all the way round, turned as they go
    array p cen 131,50 8        then Enter twice: 360 degrees, turned
    array p 200,-160 4 90 y     4 through 90 degrees: 30 apart, the last at 90
    array p 360,-160 4 360 n    then Enter: not turned, carried by the middle

**Rows and columns** (`r`): the number of rows, the number of columns, the
distance from each row to the next one up and from each column to the next
one to the right. Negative distances go down and to the left. The counts
include the row and the column the objects are in, and a single row or
column is asked for one distance only.

**Round a centre** (`p`): the centre (a point, which takes snaps), how many
there are to be in all, the original among them, and the angle they fill,
counterclockwise, or clockwise if it is negative; Enter is 360.

- **All the way round**, the places are 360 over the count apart, and the
  last is one step short of the first: six holes are 60 degrees apart and
  there is no seventh on top of the first.
- **Through less than 360**, the first is at one end of the angle and the
  last at the other: 4 through 90 are 30 apart.
- **Turned or not**: `y` (or Enter) turns each copy about the centre with
  its place, so a key that points away from the centre goes on pointing
  away from it. `n` leaves every copy standing as the original stands and
  carries one point of it round the centre: a point you give (it takes
  snaps, and the copies a click would make are shown dashed), or with Enter
  the middle of the box around what is selected. For a circle carried by
  its own centre the two come to the same.

**Every copy is worked out from the original**, never from the copy before
it, and the working is carried to about 32 digits before it is rounded
(`src/exact.rs`), so each coordinate is the stored number nearest the true
one:

- Stored numbers are taken as the decimals `list` shows for them. Three
  spacings of 12.7 on from 10.1 is 48.2, where adding the numbers as they
  are stored gives 48.199999999999996.
- Six holes on a radius of 50 about 0,0, the first at 50,0, are at 25 and
  50 exactly and at 43.30127018922193: 25 times the root of 3 is
  43.3012701892219323..., and that is the stored number nearest it.
- Eight holes on a radius of 50 about 200.1,50.2 have 250.1 and 150.1
  across and 100.2 and 0.2 up exactly, and 235.45533905932737 for
  200.1 plus 25 times the root of 2.
- A point that comes within two roundings of a round number is put on it,
  so a hole typed as `50<30` and turned by 60 degrees is at 0,50, not at
  0.000000000000004,50.00000000000001.

`list` after `examples/array.cmd`:

    object 2 of 12: circle   center 50,0   radius 5   diameter 10   ...
    object 8 of 12: circle   center 25,43.30127018922193   radius 5   diameter 10   ...
    object 9 of 12: circle   center -25,43.30127018922193   radius 5   diameter 10   ...
    object 10 of 12: circle   center -50,0   radius 5   diameter 10   ...
    object 11 of 12: circle   center -25,-43.30127018922193   radius 5   diameter 10   ...
    object 12 of 12: circle   center 25,-43.30127018922193   radius 5   diameter 10   ...

The copies go to the end of the drawing in order, row by row or round the
centre, and the report says which objects they are. The originals stay
selected.

Refused, with the reason, and nothing changed: fewer than 2 round a centre,
one row of one column, a count that is not a whole number, a distance or an
angle of zero, an angle of more than 360, more than 10000 new objects in
one array, an object that would have a copy exactly on top of it (a circle
about the very centre it is turned round; take it out of the selection),
and a point to carry by that is the centre itself.
`examples/array-refused.cmd` has them. There is no undo for an array yet:
the report names the copies, and `select` and `delete` take them out.

## Layers

Every object is on a layer, and a layer says how its objects are drawn and
what can be done with them: a name, a colour, a lineweight, a line type,
and whether it is on, frozen or locked. A drawing starts with the one layer
`0`, white, 0.25 mm and continuous, and as long as that is the only
one nothing on the screen or in a listing mentions layers.

![A plate on six layers: centre lines in long and short dashes, hidden edges dashed, the outline locked, the construction lines off and the hatching frozen](docs/layers.png)

    layer new DIMS green 0.18     a layer: its name, its colour, its lineweight in millimetres
    layer new HIDDEN yellow 0.25 hidden
                                  and its line type, when it is not continuous
    layer set HIDDEN              new shapes land on it from now on
    layer set 150,60              the same for the layer of the object at that point; layer set alone takes a click on one
    layer color HIDDEN #ff8000    a colour by name or as #rrggbb
    layer lineweight OUTLINE 0.5  one of the list below (lw for short; width is read as the same word)
    layer type CENTRE center      continuous, hidden or center
    layer off CONSTR              hidden; layer on CONSTR shows it again
    layer freeze HATCH            out of the drawing; layer thaw HATCH brings it back
    layer lock OUTLINE            seen and snapped to, not selected or changed; layer unlock
    layer off *                   every layer but the current one (also freeze, and on, thaw, lock, unlock)
    layer put DIMS                what is selected goes on DIMS (the same as properties layer DIMS)
    layer rename DIMS DIMENSIONS  its objects stay on it
    layer delete HATCH            when nothing is on it
    layer delete HATCH HIDDEN     what is on HATCH goes on HIDDEN, then HATCH is deleted
    layer                         lists the layers, then asks what to do

`layer` takes one of these at a time and then ends; typed alone it lists the
layers and asks. `layer new` with only a name makes the layer white, 0.25
mm and continuous and asks for the colour, the lineweight and the line
type, where Enter keeps each. With the name, the colour and the lineweight
on one line it asks nothing more. A name has up to 16 letters, digits, `-`,
`_` and `.`, and is found whatever the case of its letters. The colours
with names are white, red, yellow, green, cyan, blue, magenta, orange and
gray.

**A line that is refused changes nothing.** A line of `layer`,
`properties` or `ltscale` is carried out only if every word of it is
taken. A wrong word anywhere along it, or a word left over at its end that
is not another command, and what the words before it did is put back: the
layers, which of them is current, the layer and the properties of every
object, the line type scale and the selection are as they were before the
line, and the complaint ends by saying so.

    Command: layer new OLD red 2
    "2" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11. For 2 mm, type 2.00 or 2mm. The line is refused as a whole: no layer OLD was made.
    Command: layer rename DIMS DIMENSIONS now
    "now" is one word too many: the command ends before it, and it is not the name of another. The line is refused as a whole: nothing was changed.

Two commands on one line are one line: `layer set A layer off NOPE`
leaves the current layer where it was. A layer made by a line of its own
(`layer new OLD`, Enter) is made, and a wrong answer to the questions
that follow is asked for again. This holds for these three commands. A
command that draws or edits keeps what it did before a wrong word, on
purpose: a point that is no point is said to be none and asked for again,
and the sides drawn before it stay.

    Command: line 0,0 10,0 10,10 nowhere
    "nowhere" is not a point. Type 10,20 or @5,0 or @50<30, or click.
    line - next point (or close, undo):

**Renaming and deleting.** `layer rename` gives a layer another name, and
everything on it stays on it. Layer `0` keeps its name, and a name another
layer has is refused. `layer delete` takes a layer out of the list. Layer
`0` and the current layer are refused. A layer with objects on it is
refused too, unless the layer they are to go on is named after it:

    Command: layer delete HATCH
    Layer HATCH has 6 objects on it, and a layer is not deleted from under its objects. Say which layer they go on, as in layer delete HATCH 0, or delete them first.
    Command: layer delete HATCH HIDDEN
    Layer HATCH deleted: its 6 objects are on HIDDEN now, and drawn as HIDDEN is: yellow, 0.25 mm, hidden. HATCH was frozen, so they were not shown; now they are. 6 layers left.

The objects take the colour, the lineweight and the line type of their
new layer, except what they have of their own, which they keep. They
cannot go on the layer that is being deleted or on a locked one, and a
locked layer gives up none: it is unlocked first. If the new layer is off
or frozen they are hidden with it, and the report says so.

**The layer of an object as the current one.** `layer set` takes a point
where it takes a name (no name can have a comma in it): the object
nearest that point is found, and its layer becomes the current one.
`layer set` alone asks, and a click on an object answers; the object
under the mouse is marked while it asks. The object is only read, as
`list` reads one, so it can be on a locked layer, and it is not selected.

    Command: layer set 150,60
    Object 10 (line) is on layer CENTRE.
    Current layer: CENTRE. New shapes land on it.

![The plate after housekeeping: CONSTR is called CONSTRUCTION, HATCH is gone and its six lines are yellow dashes on HIDDEN, which is the current layer](docs/layers-housekeeping.png)

`examples/layers-housekeeping.cmd`, run after `layers.cmd`, renames
CONSTR, deletes HATCH once its lines have HIDDEN to go on, makes the
layers of two objects current by a point and by a click, and tries
fourteen things that are refused (it ends with exit status 1 on purpose).

**Lineweights.** A layer's lines have a weight in millimetres, as they
would on paper, and it is one of these and nothing between them:

    0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11

It is typed as a number with or without `mm` after it: `0.5`, `0.50`,
`.5mm`. On the screen a line is 4 pixels wide for each millimetre, at any
zoom, and never under one pixel:

| Lineweight | 0.13 to 0.25 | 0.30 | 0.35 | 0.40 | 0.50 | 0.70 | 1.00 | 1.40 | 2.00 | 2.11 |
|---|---|---|---|---|---|---|---|---|---|---|
| Pixels | 1 | 1.2 | 1.4 | 1.6 | 2 | 2.8 | 4 | 5.6 | 8 | 8.4 |

So everything up to 0.25 mm looks the same, and the usual pair of 0.25
and 0.5 is one pixel and two. A part of a pixel is drawn fainter, which is
how 0.35 is told from 0.25. `lwdisplay off` (`lwt off`) draws every line
one pixel wide whatever its weight, for a drawing too crowded to read
with them, and `lwdisplay on` shows them again; the status bar says
`lwdisplay off` meanwhile. Nothing in the drawing changes with it: the
layer list and the samples in the layer panel show the weights either
way.

| ![The plate with its outline at 0.5 mm, two pixels wide](docs/layers.png) | ![The same with lwdisplay off: every line one pixel wide](docs/layers-thin.png) |
|---|---|
| `layers.cmd`: outline 0.5 mm, hidden and centre lines 0.25 | `lwdisplay.cmd`: the same, `lwdisplay off` |

Widths used to be whole numbers of pixels, 1 to 8. Such a number is
refused wherever a lineweight is wanted, even 1 and 2, which the list
has: a script written for pixels would otherwise get lines of one and two
millimetres without a word. One and two millimetres are typed `1.0` or
`1mm`, `2.00` or `2mm`. A number that is not on the list is refused too.
A layer there is keeps the weight it has, and a layer that the refused
line would have made is not made:

    Command: layer new OUTLINE white 2
    "2" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11. For 2 mm, type 2.00 or 2mm. The line is refused as a whole: no layer OUTLINE was made.
    Command: layer lineweight CENTRE 0.45
    "0.45" is not a lineweight. The lineweights are, in millimetres: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.

A script that fails this way ends with exit status 1 and names the line
of each number it has to change (`examples/lineweight-refused.cmd` is one).

**Line types.** A layer is `continuous`, `hidden` or `center`, and every
line, arc, circle and polyline on it is drawn that way: `hidden` in dashes
twice as long as the gaps between them, `center` in a long dash and a short
one in turn. `solid`, `dashed` and `centre` are read as the same three. Any
other name is refused and the layer keeps the type it has:

    Command: layer type HIDDEN dotted
    "dotted" is not a line type. Type one of continuous, hidden, center.
    layer type - continuous, hidden (dashes) or center (long and short dashes in turn):

The pattern is measured in drawing units, as the drawing is: a hidden
line's dashes are 6 units and its gaps 3, a centre line's long dashes 15
and its short dashes and gaps 3. All of them are multiplied by the **line
type scale** of the drawing, which is 1 in a new one:

    ltscale 2                     every pattern twice the size: hidden dashes of 12, gaps of 6
    ltscale                       says what the scale is, then asks (lts for short)

An object can have a scale of its own on top of that (`properties scale`,
in the next section): its pattern is the drawing's scale times its own.
The status bar shows the drawing's scale while it is not 1. A scale is more
than 0, from 0.000001 to 1000000. Anything else is refused and the scale
stays what it was:

    Command: ltscale 0
    "0" cannot be the line type scale: it has to be more than 0. Type a number such as 0.5 or 2.
    ltscale - line type scale of the drawing, a number more than 0 such as 0.5 or 2:

| ![The plate with a line type scale of 2, at the zoom of the picture above](docs/ltscale-2.png) | ![The same with the groove at half the scale, selected](docs/ltscale-own.png) |
|---|---|
| `ltscale.cmd`: scale 2, the zoom of the picture above | `ltscale-own.cmd`: the groove at a half of its own |

Since the pattern is part of the drawing, an object has the same dashes at
any zoom: as many of them, at the same places along it. Zooming in makes
them longer on the screen, as it makes the object longer, until one dash
fills the window. `list` says how they lie:

    Command: list 26,52
    object 21 of 37, on layer HIDDEN: polyline, open, 4 vertices
      ...
      line type hidden at scale 1: 15 dashes of 5.87, gaps of 2.93; drawn unbroken when zoomed out below 0.681 px/unit

**From far off** an object is drawn unbroken, once its shortest dash or
gap would be less than 2 pixels on the screen: closer together than that,
dashes cannot be told from a whole line or from each other. (For a line
drawn more than 4 pixels wide, which is one heavier than 1 mm, it is half
its width, since a narrower gap is a nick in the line.) At a scale of 1 the gaps of a hidden or a centre line
are 3 units, so that is below about 0.67 pixels a unit, and in proportion
at another scale: about 0.33 at 2, 1.33 at a half. Each object goes by its
own gaps, which the fitting described below makes a little more or less
than 3, so the objects of a drawing do not all go at the same zoom. On the
plate, 200 units wide, the two hidden edges go below 0.66 and 0.68 pixels
a unit and the two long centre lines below 0.64 and 0.70, which is when
the plate is about 135 pixels wide; the short crosses on the corner holes
go first, below 1.3. The last line of `list` gives the zoom for the object.

| ![The plate at 1.07 pixels a unit](docs/layers-far.png) | ![The round end of its groove at 19 pixels a unit](docs/layers-close.png) |
|---|---|
| `layers-far.cmd`: a third of the size, the same dashes; the crosses are unbroken | `layers-close.cmd`: 18 times closer, the same dashes larger |

The pattern is laid along the whole of each object and made a little
longer or shorter, by a fifth at most on anything longer than two rounds
of it, so that the object takes a whole number of rounds:

- **A line or an arc** begins and ends with a whole dash, a centre line
  with a long one, so two centre lines that cross at their middles cross
  in a dash.
- **A polyline** has one pattern from its first vertex to its last. It
  runs on through every corner and round every arc side where the side
  before left off; it does not begin again on each side. A corner can
  therefore fall in a gap.
- **A circle or a closed polyline** takes whole rounds only, so the
  pattern comes back to where it began without a short dash or a long gap
  there, and a dash is centred on the first vertex.
- **A short object** gets a smaller pattern, down to a third of the size,
  to keep at least two dashes: at a scale of 1 a hidden line down to 5
  units long. A centre line shorter than 13 units keeps its short dash and
  gives up length at its two ends, down to 7 units: the cross on a small
  hole stays long, short, long. Anything shorter than that is drawn whole,
  since it is no longer than a dash, and `list` says so. At another scale
  those lengths are that many times as much, so a larger scale leaves more
  short objects whole; a scale of its own brings one back.

The samples in the layer panel and the properties panel are not part of
the drawing and are always the same size.

Selected and marked objects keep their dashes, in the colour of the
selection or the mark. A gap is part of the object: a click or a snap on it
finds the object as it does on a dash.

**The current layer** is the one new shapes land on: lines, polylines,
rectangles, circles and arcs. What an edit makes goes with what it was made
from, whatever the current layer is: a copy, an array's copies and an
offset are on the layer of their original; the piece beyond a trim or a
break and the sides of an exploded polyline stay on the layer of the
object; a joined object is on the layer of the first of its pieces; the arc
of a fillet or the line of a chamfer is on the layer of the two objects if
they share one, and on the current layer if they do not. The current layer
cannot be turned off or frozen, so what is drawn is always seen: make
another one current first.

**What each state means:**

| The layer is | Drawn | Click, box, typed point | Snaps | `select all` | `zoom extents` | Can be changed |
|---|---|---|---|---|---|---|
| on | yes | yes | yes | yes | yes | yes |
| off | no | no | no | yes, and says how many | yes | yes, if selected with `all` or before it was turned off |
| frozen | no | no | no | no | no | no |
| locked | yes | no, and says why | yes | no | yes | no |

Off only hides: the layer is still part of the drawing, so moving
everything with `select all` takes it along. Frozen takes it out until it
is thawed. Locked keeps it in sight and in reach of every snap, for drawing
onto, but nothing selects it and no command changes it:

    Command: move 117.5,77.5
    Object 5 (circle) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not
      selected or changed. To change it, type layer unlock OUTLINE first.
    move - select objects: click, drag, or type w, c, all, last, r (Enter when done):

The same is said by `select`, `copy`, `delete`, `trim`, `extend`, `offset`,
`fillet`, `chamfer`, `break`, `join`, `explode` and `array`, for a click and
for a typed point alike, and the drawing is left as it was. A window or a
crossing box takes what it can and says how many objects on locked layers
it left alone. The mouse over a locked object marks nothing, and where a
locked and an unlocked object are both within reach of a click the
unlocked one is taken. `list` reads a locked object like any other, and
names its layer. Locking or freezing a layer lets go of whatever was
selected on it. A locked layer can still be the current one: new shapes
land on it and are locked once drawn.

**The layer panel** is at the right of the drawing area whenever the
drawing has a layer besides `0` (`layer panel on`, `off` or `auto` says
otherwise), with the properties panel under it. Each row is one layer: an arrowhead before the current one, a
line in its colour, lineweight and line type, its name, and three marks. The lamp is lit
while the layer is on and a ring while it is off; the snowflake is lit
while it is frozen; the padlock is shut and lit while it is locked. A
click on the name makes the layer the current one, and a click on a mark
switches it. Each click is the `layer` line it stands for, which the
command line shows, so it ends a command that is running, as typing
another command does. With more layers than rows the wheel over the panel
scrolls it, and its heading says which are in view. The status bar names
the current layer.

At the foot of the panel are three buttons. Each types the start of a
`layer` line and leaves it asking which layer, and a click anywhere in a
row is the answer:

- **Rename**, then a row: the new name is typed at the command line.
- **Delete**, then a row: an empty layer goes at once. For one with
  objects on it the panel asks where they go, and a click on a second row
  says; Enter or Escape leaves the layer as it is. Layer `0` and the
  current layer are refused, as when typed.
- **Set by object**, then a click on an object in the drawing: its layer
  becomes the current one. A click on a row still names that layer.

The button is lit while its question stands, and a second click on it
takes the question back. The rows answer any other option of `layer` that
is waiting for a name in the same way (`layer off`, then a click on a
row). While nothing is asked, a click on a row is what it was.

`examples/layers.cmd` draws the plate above on six layers and prints how
they stand; `examples/layers-locked.cmd`, run after it, tries to move,
delete, trim, offset, fillet and break the locked outline (it ends with
exit status 1 on purpose), then snaps a line onto it and lists it.
`examples/layers-far.cmd` and `examples/layers-close.cmd`, each run after
`layers.cmd`, show the plate from far off and from close to, for the
pictures of the line types above. `examples/ltscale.cmd`, run after
`layers.cmd`, doubles the line type scale and lists the hidden edges
before and after; `examples/ltscale-own.cmd`, run after those two, gives
the groove half the scale of its own; `examples/ltscale-refused.cmd`, run
after `layers.cmd`, is what `ltscale` and `properties scale` refuse (it
ends with exit status 1 on purpose).

There are the three types only, and a layer has no scale of its own: the
drawing has one and each object can.

## Properties: changing what is selected

An object takes its colour, its lineweight and its line type from its layer:
each is `bylayer`. `properties` changes that for what is selected. It puts
the selection on another layer, or gives it a colour, a lineweight or a line
type of its own, which it then keeps whatever its layer has and whichever
layer it is put on, until `bylayer` gives it back. It also gives the
selection a line type scale of its own, on top of the drawing's.

![The six lines of the hatching selected, three of them on another layer and one with a colour of its own: the properties panel says where they differ](docs/properties.png)

    properties layer HIDDEN       what is selected goes on HIDDEN, and is drawn as HIDDEN is
    properties color red          its own colour, by name or as #rrggbb
    properties type center        its own line type: continuous, hidden or center
    properties lineweight 0.7     its own lineweight, one of the list (lw for short)
    properties color bylayer      the layer's again; the same for type and lineweight
    properties scale 0.5          its own line type scale: dashes half the size the drawing's scale gives
    properties scale 1            none of its own again
    properties                    says what the selection has of each, then asks what to change

`properties` (`pr`) acts on the selection, as `move` and `delete` do, and
with nothing selected it asks for the objects first. It takes one thing to
change and its value, then ends. Typed alone it lists the five:

    Command: properties
    Properties of the 6 objects selected:
      layer: varies (HIDDEN on 3, HATCH on 3)
      color: varies (bylayer on 5, red on 1)
      type: bylayer
      lineweight: bylayer (0.25 mm)
      scale: 1
    properties - layer, color, type, lineweight or scale to change (Enter ends):

A value is the one all the selected objects have. `bylayer` means each
takes its layer's, and is followed by what that is when their layers all
give the same: here both layers are 0.25 mm, but one is dashed and the
other is not. `varies` means the objects differ, and the listing says how
many have which. `list` names what an object has of its own:

    object 23 of 37, on layer HIDDEN, with its own color red: line from 12,52 to 28,68   length 22.627416998   angle 45°   delta 16,16

**The scale** is the line type scale of the objects themselves. It is not
a layer's to give, so it is never `bylayer`: it is a number, 1 unless an
object has been given another, and the dashes of the object are the size
the drawing's scale times this one makes them. With the drawing at 2, an
object at 0.5 has the dashes it would have in a drawing at 1, and the
listing says what the two come to:

    Command: properties scale 0.5
    1 object now has 0.5 as its own line type scale, on top of the drawing's 2.
    Command: properties
    Properties of the 1 object selected:
      ...
      scale: 0.5 (times the drawing's 2: 1)

It changes nothing that can be seen in an object whose line type is
continuous, and the answer says so.

**The properties panel** is under the layer panel, and is there whenever
that is. Its heading says how much is selected, and its five rows are the
layer, the colour, the line type, the lineweight and the line type scale of the
selection:

- **The value** is `varies` in the dimmest text where the objects differ,
  `bylayer` where each takes its layer's, and the value itself in the
  brightest text where it is the objects' own. The layer is its name. A
  scale is its number, brightest when it is not 1.
- **A sample** follows the value when everything selected is drawn with
  the same: a patch of the colour, a line of the line type, a line as
  wide as the lineweight is drawn. It shows how the objects are drawn, so after `bylayer` it shows
  what the layer gives, and it is missing where the objects are drawn
  differently, as for the line type above.
- **The arrowheads** before and after the value step through the choices:
  for a colour `bylayer` and the nine that have names, for a line type
  `bylayer` and the three, for a lineweight `bylayer` and the list from
  lightest to heaviest, for the layer
  the layers the objects can be put on and still be seen and selected
  (not one that is off, frozen or locked). From `varies` a step on goes to
  the first choice and a step back to the last. For the scale a step on
  doubles it and a step back halves it, and from `varies` either gives 1.
- **A click on the value** asks for it at the command line, for a colour
  by number, a lineweight far down the list or a scale that is not a
  power of two.

Each click is the `properties` line it stands for, which the command line
shows, as with the layer panel. With nothing selected the rows are empty
and a click does nothing. A selected object is drawn in the colour of the
selection, so a new colour shows in the panel's patch at once and in the
drawing when the object is let go of; a new lineweight or line type shows in
the drawing straight away.

**What is refused**, with the selection and the drawing left as they were:

    Command: properties layer OUTLINE
    Layer OUTLINE is locked, so nothing can be put on it. Unlock it first: layer unlock OUTLINE.
    Command: properties color puce
    "puce" is not a color. Type bylayer, one of white, red, yellow, green, cyan, blue, magenta, orange, gray, or a number such as #ff8000.
    Command: properties type dotted
    "dotted" is not a line type. Type bylayer or one of continuous, hidden, center.
    Command: properties lineweight 0.45
    "0.45" is not a lineweight. The lineweights are, in millimetres: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.
    Command: properties lineweight 3
    "3" is a width in pixels, which lines no longer have. A lineweight is in millimetres, one of: 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60 0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11.
    Command: properties scale 0
    "0" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2.
    Command: properties scale -0.5
    "-0.5" cannot be the line type scale of an object: it has to be more than 0. Type a number such as 0.5 or 2.

A locked layer takes nothing, by `properties layer` or by `layer put`,
which is the same thing. What is on a locked layer cannot be selected, so
it cannot be changed either: a point on it is refused as in every other
command. A colour too dark to show on the background is refused, as for a
layer. After a value that is refused the question is asked again.

What is made from an object has what the object has of its own: a copy,
the copies of an array, an offset, the piece beyond a trim or a break, the
sides of an exploded polyline. The arc of a fillet or the line of a
chamfer has what its two objects both have the same.

`examples/properties.cmd`, run after `examples/layers.cmd`, puts three
lines of the plate's hatching on HIDDEN, makes one of them red and ends
with all six selected, as in the picture. Let go of, two of them are
yellow dashes, one is red dashes and three are gray and whole.
`examples/properties-refused.cmd`, also run after `layers.cmd`, is what
`properties` refuses (it ends with exit status 1 on purpose).

## Matching: making objects like another one

`match` (`ma`; `matchprop` is read too) copies from one object to others
what `properties` sets one thing at a time. The first object pointed at
is the one to copy from; each one pointed at after it is put on that
object's layer and given what that object has of its own: its colour,
its line type, its lineweight and its line type scale. Enter ends.

![The plate with the two centre lines through the bore in red dashes, like the red line of the hatching, and the dimension line along the bottom red](docs/match.png)

    match                 click the object to copy from, then the others; Enter ends
    match 16,56 150,60 100,110
                          the same by points: the object at 16,56, then those at 150,60 and 100,110
    match 16,56 only color type 100,-20
                          only its colour and its line type, for the object at 100,-20
    only layer            (while it asks) from now on only the layer; all gives everything back
    undo                  (while it asks) the last object changed is as it was

A click takes the object under the mouse, and a typed point the object
nearest to it, however far, with how far said. While the command asks,
the object copied from is marked, and so is the one a click would change.
Nothing is selected by it, and what was selected stays selected.

    Command: match 16,56 150,60 100,110
    Object 23 (line) is the one to copy from: layer HIDDEN, color red, line type bylayer (hidden), lineweight bylayer (0.25 mm), line type scale 1.
    Object 10 (line) is made like object 23: layer HIDDEN, color red, line type bylayer, lineweight bylayer, line type scale 1.
    Object 11 (line) is made like object 23: layer HIDDEN, color red, line type bylayer, lineweight bylayer, line type scale 1.

**What is copied is what the object has, not what it looks like.** An
object that takes its colour from its layer has the colour `bylayer`, and
that is what the others get. With the layer copied too they are on the
same layer and so look the same. With `only color` they are `bylayer` on
their own layers, and take the colour of those; the report says what
that comes to:

    Command: match 16,56 only color type 100,-20
    Copying only: color, line type. The rest of each object stays as it is.
    Object 30 (line) is made like object 23: color red, line type bylayer (continuous on DIMS).

**Only some of it.** `only` is followed by one or more of `layer`,
`color`, `type`, `lineweight` and `scale` (the short names `properties`
reads are read here: `la`, `c`, `lt`, `lw`, `s`). On a line the list ends
at the first word that is not one of them, which is read for what it is,
usually the next point. `only` alone asks, on as many lines as it takes,
until Enter. It can be said before the object to copy from, and it holds
until `all` or the end of the command.

**Locked layers.** The object copied from is only read, so it can be on a
locked layer. An object on a locked layer cannot be made like another: it
is refused in the sentence every command has for it, and the command goes
on asking.

    Command: match 16,56 50,0
    Object 4 (polyline) is on layer OUTLINE, which is locked: it can be seen and snapped to, but not selected or changed. To change it, type layer unlock OUTLINE first.

Copied from an object on a locked layer, the layer goes with the rest:
the object changed is on the locked layer afterwards and locked with it,
and the report says so. (`properties layer` and `layer put` still refuse
a locked layer; `match` does not, because the object pointed at says
which layer is meant, lock and all.) `undo` puts it back.

A wrong word is refused and what was done before it stays, as in the
other commands that edit. `examples/match.cmd`, run after `layers.cmd`
and `properties.cmd`, makes the two centre lines like the red line of the
hatching, gives a dimension line its colour and line type only, is
refused the locked outline (it ends with exit status 1 on purpose), and
copies from the locked bore and undoes it.

## Checking the numbers

`list` asks for an object and prints what it is, in the command panel and on
standard output. A click picks the object whose outline is nearest the mouse,
within 8 pixels; that object is shown in blue before the click and stays blue
after it. `list` keeps asking until Enter, so several can be checked in a row.
A click on nothing says `Nothing there.`

![list after a click on the plate's slot](docs/list.png)

    object 9 of 16: polyline, closed, 4 vertices
      1  90,17    line to 2   length 60   angle 0°
      2  150,17   arc to 3   center 150,25   radius 8   270° to 90° ccw   length 25.132741229   bulge 1
      3  150,33   line to 4   length 60   angle 180°
      4  90,33    arc to 1   center 90,25   radius 8   90° to 270° ccw   length 25.132741229   bulge 1
      total length 170.265482457   area 1161.06192983

A line gives its ends, length, angle and delta; a circle its centre, radius,
diameter, circumference and area; an arc its centre, radius, start and end
angles, the angle it turns through, its length and its two ends; a polyline
each vertex with the side that leaves it, the total length and, if closed,
the area. Numbers the drawing stores (points, radii, an arc's angles and its
two ends) are printed in full, so a point that is off by a hair shows as
`37.27500000000002`, not `37.275`. Numbers worked out from them (lengths, areas,
the centre of a polyline's arc) are rounded to 9 decimals. What was snapped
can therefore be checked digit for digit: `examples/snaps.cmd` draws nine
objects onto each other and lists them, with the same output at any zoom.

    object 3 of 9: line from 100,0 to 100,40   length 40   angle 90°   delta 0,40
    object 4 of 9: arc   center 80,40   radius 20   start angle 0°   end angle 90°   counterclockwise through 90°   length 31.415926536   from 100,40 to 80,60
    object 5 of 9: line from 80,60 to 0,60   length 80   angle 180°   delta -80,0

The panel shows six rows of history. Lines too long for the window wrap onto
more rows. The wheel over the panel, or PageUp and PageDown, scrolls back;
small arrowheads at the right show when there is more above or below.

There is no saving yet.

## Without a screen

    xvfb-run -a target/debug/minicad --script examples/plate.cmd --shot plate.png

types each line of the script at the command line in a real window, saves a
picture of it and exits. `--script` can be given several times; the files run
one after another in the same window, which is how `examples/list.cmd` checks
the plate that `examples/plate.cmd` draws:

    xvfb-run -a target/debug/minicad --script examples/plate.cmd --script examples/list.cmd --shot list.png

`minicad --help` lists the options; the script format is in `DESIGN.md`.
`examples/` also has a bracket ([picture](docs/first-window.png)), a script
that picks points with the mouse ([picture](docs/picking.png)), one that
draws with typed object snaps and one that clicks onto its drawing
(`snaps.cmd` and `snap-clicks.cmd`, [picture](docs/snaps.png)), one for
grid snap, ortho and polar tracking ([picture](docs/tracking.png)), one that
selects a plate by typed corners, copies it and lists both (`copy.cmd`),
one that selects on that drawing with the mouse, deletes and moves
(`select-clicks.cmd`, [picture](docs/selecting.png)), two that trim and
extend by typed points and list the new ends (`trim.cmd`, `extend.cmd`), one
that does both with the mouse (`trim-clicks.cmd`,
[picture](docs/trim.png)), one of trims and extends that cannot be done
(`trim-refused.cmd`, which ends with exit status 1 on purpose), and three
for offset: by typed points with the copies listed (`offset.cmd`), with the
mouse (`offset-clicks.cmd`, [picture](docs/offset.png)), and offsets that
cannot be made (`offset-refused.cmd`, exit status 1 on purpose), and three
for fillet and chamfer: by typed points with every object listed
(`fillet.cmd`), with the mouse (`fillet-clicks.cmd`,
[picture](docs/fillet.png)), and corners that cannot be made
(`fillet-refused.cmd`, exit status 1 on purpose), and six for break,
join and explode: each by typed points with everything listed before and
after (`break.cmd`, `join.cmd`, `explode.cmd`), all three with the mouse
(`break-clicks.cmd`, [picture](docs/break.png)), and what is refused
(`break-refused.cmd`, `join-refused.cmd`, exit status 1 on purpose), and
three for array: bolt circles, rows and columns and keys by typed numbers
with every copy listed (`array.cmd`), with the mouse (`array-clicks.cmd`,
[picture](docs/array.png)), and arrays that cannot be made
(`array-refused.cmd`, exit status 1 on purpose), and four for layers: a
plate on six layers with dashed hidden edges and centre lines
(`layers.cmd`, [picture](docs/layers.png)), what its locked outline
refuses (`layers-locked.cmd`, exit status 1 on purpose), and the plate
from far off and from close to (`layers-far.cmd`, `layers-close.cmd`,
[pictures](docs/layers-far.png)), where each object has the dashes it had,
one for layer housekeeping, run after `layers.cmd`: a layer renamed,
another deleted into a third, the current layer taken from an object, and
what is refused (`layers-housekeeping.cmd`,
[picture](docs/layers-housekeeping.png), exit status 1 on purpose),
three for the line type scale, each run after `layers.cmd`: the plate at a
scale of 2 (`ltscale.cmd`, [picture](docs/ltscale-2.png)), its groove at
half of that of its own (`ltscale-own.cmd`, run after `ltscale.cmd`,
[picture](docs/ltscale-own.png)), and what is refused
(`ltscale-refused.cmd`, exit status 1 on purpose),
two for lineweights, each run after `layers.cmd`: the plate with every
line drawn thin (`lwdisplay.cmd`, [picture](docs/layers-thin.png)), and
widths in pixels and lineweights off the list refused
(`lineweight-refused.cmd`, exit status 1 on purpose),
two for properties, each run after `layers.cmd`: lines of the hatching
put on another layer and one made red (`properties.cmd`,
[picture](docs/properties.png)), and what is refused
(`properties-refused.cmd`, exit status 1 on purpose),
and one for matching, run after `layers.cmd` and `properties.cmd`: the
centre lines made like the red line of the hatching, and the locked
outline refused (`match.cmd`, [picture](docs/match.png), exit status 1 on
purpose).

A script that only types draws the same thing at any zoom and in any window
size. Lines that stand in for the mouse (`!click`, `!move`, and for
selecting `!shiftclick`, `!press`, `!release`) are window pixels: a click
snaps or selects exactly as a click of the mouse does, and a typed length
goes the way the mouse was left pointing, so such a script sets the view
first.

## Tests

    cargo test --offline
