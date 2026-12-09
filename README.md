# minicad

A 2D drafting app with exact dimensions, built from scratch. So far: a window
with a grid, pan and zoom, a command line, commands for lines, polylines,
rectangles, circles and arcs, object snaps that put a point exactly on what
is already drawn, grid snap, ortho and polar tracking for the mouse,
selecting by click, window and crossing box, `move`, `copy` and `delete` on
what is selected, `stretch` to move the ends and corners that are in a box,
`rotate` and `scale` to turn what is selected or make it another size,
`trim` and `extend` to cut lines, arcs and circles back to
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
like another one in all of that or some of it, `dim` for dimensions across,
up or along, `dimradius`, `dimdiameter` and `dimangular` for a radius, a
diameter and the angle between two lines, all of which stay attached to
what they measure and read it as it now is, `dimstyle` for named dimension
styles that say how large the arrowheads and the text are and how the
number is written (how many decimals, millimetres or inches, a decimal
or a fraction), with a panel to see and change them, `text` and `mtext`
to write a line of text or a note of several lines at any height and
angle, `textedit` to change what is written, `hatch` to fill the area a
point is in, solid or ruled with lines, round whatever lies inside it,
tied to the objects that bound it so that it follows them, `leader` for a
note at the end of a line whose arrow is on a shape and goes along with
it, `list` to read any of it back in numbers, `save` and `open` to
write the drawing to a file and read it back with everything in it as it
was drawn, `block` to keep what is selected under a name, with a
base point, and `insert` to put such a block into the drawing at a point,
turned by an angle if one is given, as often as it is wanted.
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
| `stretch` (`str`) | move the ends, corners and centres that are in a box: its two corners, a base point, then the point that is to go to |
| `rotate` (`ro`) | turn what is selected about a base point: the point, then the angle in degrees, counterclockwise, or a point in that direction |
| `scale` (`sc`) | make what is selected so many times the size about a base point: the point, then the factor |
| `dim` (`dli`), `dal` | a dimension between two points, or the two ends of an object: across, up, or with `dal` along the line between them |
| `dimradius` (`dra`), `dimdiameter` (`ddi`) | the radius or the diameter of a circle, an arc or an arc side of a polyline: point at it, then where the text goes |
| `dimangular` (`dan`) | the angle between two lines or straight sides: point at each, then inside the one of the four angles to measure; Enter first for a corner and a point on each side |
| `dimstyle` (`dst`) | dimension styles: `new` with a name (a copy of the current one), `set` the one new dimensions are drawn in, `arrow`, `text`, `gap`, `decimals` or `units` with the name of a style and a value, `rename`, `delete` (with the style its dimensions take, if it has any), `put` the selected dimensions and leaders in one, `panel`, `list` |
| `text` (`dt`) | one line of text: the point it is written from, its height, the angle it reads at, then the text, which is the rest of the line as typed. `left`, `centre` or `right` before the point says which point of the baseline it is |
| `mtext` (`mt`) | a note of several lines: the same, then a line of the note for each line typed, until Enter on an empty line |
| `textedit` (`ted`, `ed`) | change a text: point at it, then `text` or `line 2` and new words, `add` and a line, `remove 2`, `height 5`, `angle 30`, `left`, `centre` or `right`; Enter ends. Pointed at a leader, it asks for the new words of its note |
| `hatch` (`h`, `bh`) | fill the area a point is in, leaving clear what is closed inside it: `solid`, or `lines` with `angle` and `spacing`, then a point in each area, clicked or typed; `undo` takes the last one back |
| `leader` (`le`) | a note with an arrow to a shape: point at the shape, give the next point of the line and one more or Enter, then the note, which is the rest of the line as typed; `note` after one point goes on to the note, `undo` takes a point back |
| `delete` (`del`, `erase`) | delete what is selected |
| `trim` (`tr`) | cut off pieces of lines, arcs and circles where what is selected crosses them: point at each piece |
| `extend` (`ex`) | carry the end of a line or arc on to the first selected object it meets: point near each end |
| `offset` (`o`) | copy a line, an arc, a circle or a polyline a distance to one side of itself: the distance (or `t` for through a point), then for each copy the object and the side |
| `fillet` (`f`) | round the corner between two lines or arcs, or two sides of a polyline: the radius (0 for a sharp corner), then for each corner a point on each of the two |
| `chamfer` (`cha`) | cut the corner between two lines, or two straight sides of a polyline, off with a line: two distances, or `a`, a distance and an angle, then for each corner a point on each of the two |
| `break` (`br`) | cut a line or an arc in two at a point, or take the piece between two points out of a line, an arc or a circle: the object, the point, then a second point or Enter |
| `join` (`j`) | make one object of what is selected: lines in one line become one line, arcs of one circle one arc, anything else that meets end to end one polyline |
| `explode` (`xp`) | take each selected polyline apart into its sides, lines and arcs between the same vertices, and each inserted block into its parts |
| `array` (`ar`) | copy what is selected in rows and columns (`r`: rows, columns, the distance between rows, the distance between columns) or round a centre (`p`: the centre, how many in all, the angle they fill, and whether the copies are turned) |
| `block` (`b`) | keep a copy of what is selected under a name, as a block: the name, then its base point |
| `insert` (`i`) | put a block into the drawing: its name, the point its base point goes on, and the angle it is turned by about that point (`insert NAME 120,40 90`; a line that stops at the point leaves it unturned). It is one object, with every part as far from that point as it is from the base point in the block |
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
| `save` | write the drawing to a file of minicad's own format: `save plate` writes `plate.mcad`; `save plate.dxf` writes its shapes, text and layers as a DXF for other programs |
| `open` | read a drawing back from such a file, in place of the one in the window: `open plate` |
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

`stretch` (`str`) moves part of what is drawn. It asks for the two corners
of a box, a base point and a second point, and every end of a line, corner
of a polyline and centre of a circle that is in the box goes from the one
point to the other; what is outside the box stays, so a side with one end
in the box gets longer or shorter. The box is a box and nothing is snapped
to its corners; the base point and the second point take snaps, and a
second point typed as a distance adds exactly that, as for `move`. What
would move is shown dashed before the second point is given.

    stretch 180,-40 240,140 0,0 @50,0     the right-hand end of a plate, 50 to the right
    stretch -10,100 @300,40 end 200,120 @0,30

An arc moves whole when both its ends are in the box and is left as it is,
and named, with one end in it: moving one end would make it another arc. An
arc side of a polyline keeps its bulge. What is on a locked layer is left
alone and counted. Refused, with nothing changed: a box with no end, corner
or centre in it, and a stretch that would put both ends of a line on one
point. `stretch` does not use the selection: the box says what moves.

`rotate` (`ro`) turns what is selected about a base point, and `scale`
(`sc`) makes it so many times the size about one. Both ask what to act on
first if nothing is selected, as `move` does, and the base point takes
snaps.

    rotate 0,0 30            30 degrees counterclockwise about 0,0; -30 for clockwise
    rotate end 20,0 100,50   a point for the angle: the way to it from the base point
    scale cen 46,0 1.6       1.6 times the size, about the center of a hole

The angle of `rotate` is typed in degrees, or given by a point, typed or
clicked, in which case what is selected is shown dashed where a click
would turn it to. Every coordinate lands on the stored number nearest
where the turn truly takes it, as the copies of `array` do: a quarter turn
of 50,0 about the origin is 0,50, and a turn of 30 degrees puts it at
43.30127018922193,25. The factor of `scale` is a number more than 0. Every
distance from the base point, and every radius, is multiplied in decimal
and rounded once, so 12.7 scaled by 3 is 38.1. Arcs keep their angles and
arc sides of polylines their bulge. Refused, with nothing changed: a turn
of 0 or of a whole number of full turns, a factor of 0 or less, and a
factor of 1.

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
drawing has a layer besides `0`, or a dimension style besides `Standard`
(`layer panel on`, `off` or `auto` says otherwise), with the dimension
style panel under it when there are styles, and the properties panel
under that. Each row is one layer: an arrowhead before the current one, a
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

**The properties panel** is at the foot of the column the layer panel
is in, and is there whenever that is. Its heading says how much is selected, and its five rows are the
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

## Dimensions

`dim` writes the distance between two points beside the drawing, and keeps
writing it: a dimension is attached to the points it measures between, and
reads what they are apart now, after any edit.

![A plate with four dimensions, and a copy of it moved and stretched: the copy's width reads 125 where the original's reads 100, and its cut corner 40 where the original's reads 25](docs/dims.png)

    dim 0,0 200,0 @-100,-20          two points, then where the dimension line goes
    dim cen 40,60 cen 160,60 100,30  from hole to hole: a snap word takes the nearest centre
    dim                              then Enter and a click on a line, an arc or a side
    dal 200,72 186,120 @20,10        aligned: along the line between the two points
    dim 0,0 200,120 v 230,60         v: up, wherever the line is put; h: across; a: aligned

**What it measures.** Put above or below the two points, a dimension
measures how far apart they are across; put beside them, how far apart
they are up. `h`, `v` and `a`, typed at any of its prompts, say which
instead: level, upright, or aligned, which measures along the line from
one point to the other and runs beside it. `dal` (`dimaligned`) starts
out aligned. After Enter at the first prompt (or `o`) an object is
pointed at instead of two points, by a click or a typed point: a line or
an arc gives its two ends, a polyline the two ends of the side pointed at.
While the place of the dimension line is asked for, the dimension a click
would make is shown dashed.

**What it shows.** The number is never stored. It is worked out from the
two points whenever the dimension is drawn or listed, and written as the
dimension's style says ([Dimension styles](#dimension-styles)). In the
style `Standard`, which every dimension is in until another is made, that
is to 9 decimals with no zeros at the end, as `list` gives a length: 200
reads `200` and a diagonal of 1 by 1 reads `1.414213562`. Across and up,
the difference is taken in decimal, so from 0.1 to 0.3 is `0.2`. In
`Standard` the digits are 3.5 drawing units high and the arrowheads 3
long, drawn from strokes; a dimension shorter than three arrowheads has
them outside. A dimension is drawn in the colour and lineweight of its
layer, or its own, and always unbroken.

**What it is attached to.** Each of the two points is attached to the end
of a line or an arc, the corner of a polyline, or the centre of a circle or
an arc that it is on, to the last bit, however the point was given: by a
snap, a typed point, or an object pointed at. A point that is on none of
those is free, and the report says so:

    Command: dim 0,0 100,0 @-50,-12
    Dimension, level, reads 100: object 4.
      first point 0,0 is attached to vertex 1 of object 1 (polyline)
      second point 100,0 is attached to vertex 2 of object 1 (polyline)

It is attached to the object itself, not to the object's place in the
drawing, and after every command each attached point is looked up again:

- **Moved, stretched, trimmed, extended:** the point goes where that end,
  corner or centre is now, and the number is the new distance.
- **Cut in two** (a break, a trim that takes the middle out, an explode)
  **or joined:** the point is still there, as an end or a corner of one of
  the pieces. The dimension is attached to that piece and nothing moves.
- **Its corner rounded or cut off** (fillet or chamfer of a polyline): the
  point goes to the nearer of the two new corners, and of two equally near
  to the one that leaves the number as it was, so a plate that read 200
  across still reads 200 with a rounded corner.
- **Deleted:** if another object has an end, a corner or a centre on that
  very spot, the dimension is attached to it. Otherwise the point is free
  from then on: the dimension stays where it is, still reads the distance
  between its two points, and the report says which point came loose.
  Nothing you did not select is deleted.

**Where its line goes.** When both points go the same way, the dimension
line goes with them: a plate that is moved takes its dimensions along,
each as far from the plate as it was put, whether they were selected or
not. When one point goes and the other stays, the line of a level or an
upright dimension stays where it was put, and an aligned one stays as far
beside its two points as it was. A dimension that is moved by itself has
its line moved; its attached points stay on their objects. In a stretch,
a dimension line goes along if its middle is in the box.

**Copies.** A dimension copied or arrayed together with what it measures is
attached to the copies, each to the one of its own place. Copied without,
the copy is free. Turned by a quarter in an array round a centre, across
becomes up; turned by any other angle it becomes aligned.

`list` says what a dimension reads and what each point is on. From
`examples/dims.cmd`, which draws the plate above, copies it with its
dimensions, moves the copy 150 to the right with only its outline and
holes selected, and stretches its right-hand end by 25:

    object 11 of 14, on layer DIMS: dimension, level, reads 125   from 150,-110 to 275,-110   dimension line from 150,-122 to 275,-122
      first point 150,-110 is attached to vertex 1 of object 8 (polyline)
      second point 275,-110 is attached to vertex 2 of object 8 (polyline)
    object 14 of 14, on layer DIMS: dimension, aligned, reads 40   from 275,-74 to 243,-50   dimension line from 282.92,-63.44 to 250.92,-39.44
    object 4 of 14, on layer DIMS: dimension, level, reads 100   from 0,0 to 100,0   dimension line from 0,-12 to 100,-12

A dimension is selected, moved, copied, deleted, put on a layer and given
properties like any other object; a click anywhere on its lines or its
number picks it. It gives no snap points of its own, and it follows its
objects whatever layer it is on, locked, off or frozen. It is not trimmed,
extended, offset, broken, filleted, chamfered or joined: each of those
says so and changes nothing. Also refused: two points on one spot, a
level dimension of two points straight above each other (and an upright
one of two that are level), and a circle or a dimension pointed at as the
object to measure. `examples/dims-refused.cmd` has them.

### Radius, diameter and angle

`dimradius` (`dra`) and `dimdiameter` (`ddi`) write the radius or the
diameter of a circle or an arc, and `dimangular` (`dan`) the angle between
two lines. They stay attached as `dim` does, and read what is there now.

![A slotted bracket with the radius of a fillet, the diameter of a hole and the angle between its legs, and a copy of it whose hole was scaled and whose slotted leg was rotated: the copy reads Ø8 and 45° where the original reads Ø5 and 30°](docs/dims-bracket.png)

    dimradius 59,-5 @14,-12          a point on the arc, then where the text goes
    dimdiameter 46,2.5 @-8,-16       the same for a diameter; @ is counted from the center
    dimangular 40,6 46.3,19.8 @30<15 a point on each line, then a place inside the angle
    dimangular                       then Enter, the corner, and a point on each side

**A radius or a diameter** is pointed at: a circle, an arc, or an arc
side of a polyline, such as a corner that `fillet` rounded. A click takes
what is under the mouse and a typed point the nearest object. Then the
text is placed. The line lies along the way from the centre to the text:
outside the circle a radius runs from the circle to the text and a
diameter right across it and on to the text; inside, a radius runs from
the centre to the circle. The number has an `R` or a `Ø` in front of it.
Where the line meets the circle past the end of an arc, the arc is
carried on to there.

**An angle** is between two lines, or two straight sides of polylines,
each pointed at; they need not touch, and the corner is where they meet
when carried on. Two lines make four angles, and the place of the arc
says which: the one the point is in. The number is in degrees, to as
many decimals as its style has (9 in `Standard`), with a `°` after it,
and is never more than 180. After Enter
at the first prompt (or `c`) the corner and a point on each side are
given instead, with snaps, and the place again picks one of the four.
A line that does not reach the arc gets an extension line to it.

**What they are attached to.** A radius or a diameter is attached to the
circle or arc itself, and reads its radius whatever becomes of it:

    Command: dimradius 59,-5 @14,-12
    Object 1 (polyline): center 56,-2, radius 4.
    Dimension, radius, reads R4: object 6.
      attached to the arc from vertex 2 to vertex 3 of object 1 (polyline)

- **Scaled, moved, stretched, trimmed, broken:** it is the same object,
  and the dimension reads the radius it has now.
- **Joined into a polyline, exploded out of one, or another corner of its
  polyline rounded:** the dimension goes to the arc that has the centre
  and the radius this one had, in that object or in one made since.
- **Deleted:** another circle or arc on the very same place takes it
  over; otherwise the dimension stays, reads what it read, and the report
  says it came loose.

An angle is attached by four points, two on each line: the ends of a line,
or the two corners of the side of a polyline. Each is looked up as the
points of `dim` are, so a line that is trimmed, extended, broken or has
its corner rounded is still the same line and the angle does not change,
and a line that is rotated changes it. The dimension remembers which of
the four angles it is by which way along each line the angle lies from the
corner, so it is the same one however the lines turn afterwards.

    Command: dimangular 40,6 46.3,19.8 @30<15
    Object 1 (polyline): from 56,6 to -6,6.
    Object 4 (polyline): from -2.196152422706632,-8.196152422706632 to 60.15767664977295,27.803847577293368.
      They meet at 22.392305,6.
    Dimension, angle, reads 30°: object 8.
      first line, 56,6 to -6,6, is attached to vertices 5 and 6 of object 1 (polyline)
      second line, -2.196152422706632,-8.196152422706632 to 60.15767664977295,27.803847577293368, is attached to vertices 1 and 2 of object 4 (polyline)

If an edit makes the two lines parallel there is no corner to draw an arc
about: the dimension stays, shows its number alone (0° or 180°), and has
its arc again when they are no longer parallel.

**Where the text and the arc go.** The text of a radius or a diameter goes
along with the centre. When the radius changes it keeps its side: outside
the circle it stays as far from it as it was put, inside as far along the
radius in proportion. The arc of an angle stays as far from the corner as
it was put, and as far round from the one line to the other in
proportion. Moved by itself, either is where it is put.

From `examples/dims-bracket.cmd`, which draws the bracket above, copies it
with its dimensions, scales the hole of the copy by 1.6 and rotates its
slotted leg 15 degrees further:

    object 14 of 16, on layer DIMS: dimension, radius, reads R4   center 151,-2   text at 165,-14
      attached to the arc from vertex 2 to vertex 3 of object 9 (polyline)
    object 15 of 16, on layer DIMS: dimension, diameter, reads Ø8   center 141,0   text at 132.329179607,-17.341640786
      attached to object 10 (circle)
    object 16 of 16, on layer DIMS: dimension, angle, reads 45°   between the lines 151,6 to 89,6 and 95,-8.48528137423857 to 145.91168824543144,42.42640687119285   corner 109.485281374,6   arc radius 30

When one of these commands asks for an object, a click on a spot where a
dimension lies on what it measures, such as an arrowhead on a circle,
means the object. Refused, with the reason and nothing changed: two
lines that are parallel (and two opposite sides of a plate), the first
line again, a circle or an arc as a line of an angle, a corner and two
points in one straight line, a place for the arc that is on one of the
lines or on the corner, a line or a straight side as the thing to take a
radius of, and text put on the centre. `examples/dims-bracket-refused.cmd`
has them.

Not there yet: the angle an arc spans, and angles of more than 180
degrees; a centre mark; a point attached to the middle of a
side or to a crossing (it is free); a way to attach a free point again
other than by drawing the dimension anew; dimensions that follow in the
dashed outline of a move, a rotation or a stretch before the click;
`mirror`.

### Dimension styles

A dimension style is a name for how dimensions are drawn and how their
numbers are written. Every dimension is drawn in one, and a change to a
style shows at once in every dimension drawn in it.

![The same bracket dimensioned twice: on the left in a style of millimetres to one decimal with small text, on the right in a style of inches as fractions to a sixteenth with larger text and arrowheads. The hole of each has been scaled and the slotted leg of each rotated since, and the dimensions followed: the hole reads Ø8 on the left and Ø5/16" on the right, the angle between the legs 45° on both, the height of the tip 56.9 and 2 1/4". The dimension style panel, under the layer panel, lists the styles Standard, MM and INCH and shows the settings of MM](docs/dimstyle.png)

A style has five settings:

| setting | what it is | what it can be |
|---|---|---|
| `arrow` | the length of an arrowhead, in drawing units; its back is a third as wide | more than 0, up to 1000 |
| `text` | the height of the number | more than 0, up to 1000 |
| `gap` | the space between the dimension line and the foot of the number | 0 to 1000 |
| `decimals` | how many decimals the number is rounded to; in a fractional style, how many times a unit is halved, so 4 is to the nearest sixteenth | a whole number, 0 to 9 |
| `units` | what a length is written in: `mm` or `inch`, and `decimal` or `fractional` | one of each |

A drawing starts with the style `Standard`: arrow 3, text 3.5, gap 1, 9
decimals, mm decimal, which is how dimensions were drawn before there
were styles. It can be changed, but not renamed or deleted.

    dimstyle new MM                    a style, a copy of the current one
    dimstyle arrow MM 2.5              one setting of it
    dimstyle decimals MM 1
    dimstyle units INCH inch fractional
    dimstyle set MM                    new dimensions are drawn in it from now on
    dimstyle put INCH                  the selected dimensions are drawn in INCH
    dimstyle rename MM METRIC
    dimstyle delete INCH Standard      its dimensions are drawn in Standard, and it goes
    dimstyle                           lists the styles, and asks what to do

Each line does one thing, as with `layer`. A new style is a copy of the
current one and does not become the current one by being made: `dimstyle
set` does that. Typed with less than it needs, `dimstyle` asks for the
rest.

**A change shows at once.** Each dimension carries the settings of its
style, and the drawing writes them into every dimension of a style the
moment the style is changed, so a style and its dimensions never differ:

    Command: dimstyle text INCH 4
    Style INCH: text 4 (it was 2.5); its 5 dimensions are redrawn.

A copy of a dimension is in the style of the original. A dimension on a
locked layer is redrawn like any other: it is the style that changes.

**Rounding is in the writing only.** A dimension measures what its points
say, every time it is drawn, and its style rounds that on the way to the
text. Nothing rounded is ever kept, so fewer decimals lose nothing: with
more again, the number is what it was. `list` gives both when they
differ:

    object 10 of 20, on layer DIMS, in style MM: dimension, upright, reads 56.9 (measures 56.911688245)   from -6,-6 to 42.42640687119285,50.91168824543142   dimension line from -16,-6 to -16,50.911688245
    Command: dimstyle decimals MM 0
    Style MM: decimals 0 (it was 1); its 5 dimensions are redrawn. Only what is written changes: what they measure is as it was.
    Command: list -16,16
    object 10 of 20, on layer DIMS, in style MM: dimension, upright, reads 57 (measures 56.911688245)   from -6,-6 to 42.42640687119285,50.91168824543142   dimension line from -16,-6 to -16,50.911688245

A half goes up: 0.125 to two decimals is `0.13`. The rounding is done in
decimal, on the number as `list` shows it, so 2.675 to two decimals is
`2.68` although the nearest number a computer keeps is a little less.
Zeros at the end are not written: `5`, not `5.00`.

**Inches and fractions.** The drawing is in millimetres, as its
lineweights are. A style in `inch` writes a length divided by 25.4, with
`"` after it: 66 reads `2.598"` to three decimals. A `fractional` style
writes a whole number and a fraction in its lowest terms, to the nearest
of as many halvings as it has decimals: with 4, sixteenths, so 66 mm
reads `2 5/8"` and 8 mm `5/16"`. An angle is in decimal degrees in every
style, to the style's number of decimals.

    object 20 of 20, on layer DIMS, in style INCH: dimension, upright, reads 2 1/4" (measures 56.911688245)   from 104,-6 to 152.42640687119285,50.91168824543142   dimension line from 94,-6 to 94,50.911688245

**A dimension follows what it measures in any style.** The style says how
the number is written and nothing else, so an edit to the object measured
shows in the dimension as it did before there were styles. In the picture
above the hole of each bracket was drawn 5 across and the legs 30° apart;
then, with the dimensions already in MM and INCH, each hole was scaled by
1.6 and each slotted leg rotated 15° further:

    object 17 of 20, on layer DIMS, in style INCH: dimension, diameter, reads Ø3/16" (measures 5)   center 156,0   text at 146,-20
    Scaled 1 object by 1.6 about 156,0.
    Rotated 2 objects by 15° counterclockwise about 110,0.
    object 7 of 20, on layer DIMS, in style MM: dimension, diameter, reads Ø8   center 46,0   text at 35.329179607,-21.341640786
    object 8 of 20, on layer DIMS, in style MM: dimension, angle, reads 45°   between the lines 56,6 to -6,6 and 0,-8.485281374238571 to 50.91168824543142,42.42640687119285   corner 14.485281374,6   arc radius 30
    object 17 of 20, on layer DIMS, in style INCH: dimension, diameter, reads Ø5/16" (measures 8)   center 156,0   text at 145.329179607,-21.341640786
    object 18 of 20, on layer DIMS, in style INCH: dimension, angle, reads 45°   between the lines 166,6 to 104,6 and 110,-8.48528137423857 to 160.91168824543144,42.42640687119285   corner 124.485281374,6   arc radius 30

**The panel.** Once there is a style besides `Standard` the dimension
style panel is shown under the layer panel (`dimstyle panel on`, `off`
or `auto` says otherwise; it is part of the same column, so `layer panel
off` hides both).

![The dimension style panel after examples/dimstyle-clicks.cmd: SHOP is the current style, and the row of Gap is lit while its value is asked for at the prompt](docs/dimstyle-clicks.png)

- **A row for each style**, with what it writes lengths in. A click on a
  row makes that style the current one; the mark is before it and its
  name is bright. With more than four styles the wheel moves the list.
- **The five settings of the current style.** The arrowheads before and
  after a value step it down and up: the arrow and the text by a half,
  the gap by a quarter, the decimals by one, the units round `mm
  decimal`, `mm fractional`, `inch decimal`, `inch fractional`. A click
  on the value asks for it at the prompt, and the row is lit until it is
  given.
- **New, Rename, Delete** at the foot. New asks for a name; Rename and
  Delete ask for a style, and a click on its row answers. A style with
  dimensions asks which style they take, and the next row clicked says.

Every click is the line of `dimstyle` it stands for, typed for you, and
the history shows it.

**Refused**, with the reason and nothing changed: an arrow or a text
height of 0 or less; a gap of less than 0; any of the three above 1000;
decimals that are not a whole number from 0 to 9 (`12 decimals are more
than a dimension can show: a measurement is kept to about 15 digits in
all, so past 9 decimals there is nothing true left to write`); a unit
that is not one of the four words; a name that is taken or has a
character a name cannot have; renaming or deleting `Standard`; deleting
the current style, or one with dimensions without saying which style
they take; `put` with no dimension selected. A line with a mistake in it
changes nothing, as for `layer`: what its earlier words did is taken
back. `examples/dimstyle-refused.cmd` has them.

Not there yet: a style of its own for one dimension without making a
named one; `match` to copy the style of one dimension to another; a row
for the style in the properties panel; zeros kept at the end (`5.00`); a
separate number of decimals for angles; feet and inches; the offsets of
the extension lines as settings; a scale for all the sizes of a style at
once.

## Text

`text` writes one line and `mtext` a note of several. Both are drawn in
strokes, like the numbers of dimensions, so text is lines like the rest
of the drawing: any height, any angle, the colour and lineweight of its
layer.

![The bracket with SLOT 4 WIDE written along its slotted leg at 45 degrees and a note of five lines beside it, both in the yellow of the layer TEXT; the note has a diameter sign, a plus-or-minus sign and a degree sign in it](docs/text.png)

    text 10,20 3.5 45 SLOT 4 WIDE

A text is asked for in this order, and all of it fits on one line:

1. **The point it is written from.** The left end of its baseline, unless
   `left`, `centre` or `right` is typed first: `text centre 42,3 ...` is
   centred on 42,3, and `text right ...` ends there.
2. **Its height**: that of a capital, in drawing units. A point as far
   from the first as the text is to be high does as well, and Enter gives
   the height of the last text (3.5 to begin with).
3. **The angle it reads at**, in degrees counterclockwise, or a point
   that way from the first: with a click on each end of a line, the text
   lies along the line. Enter gives 0.
4. **The text.** Once the angle is known, the rest of the typed line is
   the text as it was typed, spaces and all. No word of it is an option,
   a point or a command: `text 0,0 3 0 line 0,0 to 10,5` writes
   `line 0,0 to 10,5`. Only the spaces before and after it are dropped.

While the text is typed it is shown dashed in the drawing, where it will
be written.

`mtext` asks the same, then takes a line of the note for every line
typed, and ends at Enter on an empty line. The note is in the drawing
from its first line on, so Esc leaves what has been typed. Each further
line is 1.6 heights below the one before and justified about the same
point as the first.

    Command: mtext 62,40 3 0
    mtext - the first line of the note: NOTES
    Note, 3 high at 0°, justified left: object 10.
      line 1: "NOTES"
    mtext - the next line (Enter alone ends the note): 1. Hole %%c8 %%p0.1 through
      line 2: "1. Hole Ø8 ±0.1 through"
    mtext - the next line (Enter alone ends the note):
    Note of 2 lines, 3 high at 0°, justified left: object 10.

**The signs.** `°`, `Ø` and `±` can be typed as they are, on a keyboard
that has them, or as `%%d`, `%%c` and `%%p` (in either case; `%%%` is a
percent sign). What some keyboards give in their place is taken for
them: `ø` and `⌀` for the diameter sign, `º` for the degree sign. The
text is kept, listed and edited with the signs themselves.

**The letters.** The font of the drawing has the capitals and small
letters A to Z, the digits, the signs of a keyboard, and those three. A
capital is as high as the height says and four sixths as wide; small
letters are two thirds as high, with `g`, `p` and the like hanging a
third below the baseline. A character it has not got is refused, by
name, and nothing is written.

**Changing it afterwards.** `textedit` is pointed at a text (a click, a
typed point, or the one text that is selected) and then changes one thing
at a time until Enter:

    textedit 64,37 line 4 3. Break all edges 0.5 max
    Object 10 (text): line 4 now reads "3. Break all edges 0.5 max" (it read "3. Break all edges").
    add 4. Finish: zinc plated
    Object 10 (text): line 5 added, "4. Finish: zinc plated". It is a note of 5 lines.

| typed | does |
|---|---|
| `text` and words | gives a text of one line new words |
| `line 2` and words | gives line 2 of a note new words |
| `add` and words | adds a line under the last; a text of one line becomes a note |
| `remove 2` | takes line 2 out; the last line left cannot be taken out |
| `height 5` | makes it 5 high |
| `angle 30`, or `angle` and a point | makes it read at 30 degrees, or towards the point |
| `left`, `centre`, `right` | justifies it so; its point stays where it is |

The words are typed anew: the old ones are not put in the command line
to be corrected.

**Like everything else.** A text is selected by a click on any of its
lines (between its letters as well), by a window round what is written or
a crossing box that touches a stroke, and then moved, copied, deleted,
arrayed, put on a layer and given properties like any object. `rotate`
turns its point about the base point and adds the angle to its own, so
a label written beside a part turns with the part, and one turned half
way round is upside down. `scale` moves its point and multiplies its
height. `stretch` moves it whole when its point is in the box. In the
picture above the label was written level over the slot and turned 45
degrees with the leg, and the note was moved 4 down and made 0.8 times
the size:

    object 6 of 10, on layer TEXT: text "SLOT 4 WIDE"   at 27.577164466275356,31.81980515339464   justified centre   height 2.4   angle 45°   width 21.2
    object 10 of 10, on layer TEXT: note of 5 lines   at 62,36   justified left   height 2.4   angle 0°   width 54
      line 1: "NOTES"
      line 2: "1. Hole Ø8 ±0.1 through"
      line 3: "2. Leg set at 45° to the strap"
      line 4: "3. Break all edges 0.5 max"
      line 5: "4. Finish: zinc plated"

Like a dimension, a text is drawn whole whatever the line type of its
layer, gives the object snaps no point, and is not trimmed, extended,
offset, broken, filleted, chamfered, joined or exploded: each says why.

![A label laid along a sloping line by two clicks and a note in a plate, after examples/text-clicks.cmd: textedit is asking for the text to change, and the note under the mouse is marked](docs/text-clicks.png)

**Refused, with the reason, changing nothing:**

    Command: text 0,-20 0 0 NO HEIGHT
    A text 0 high could not be seen: the height is that of a capital, in drawing units, and must be more than 0. Nothing is written yet.
    text - the text:
    There is nothing to write: a text with no characters could not be seen or pointed at. Type it, or press Esc to leave the command. Nothing is written yet.

A height of 0 or less; Enter with no text typed, or a note with no line;
a character the font has not got; for `textedit`, words, a height, an
angle or a justification the text has already, a line number it has not
got, its only line taken out, and anything that is not a text. After a
refusal the command is still asking for what was refused.

Not there yet: the old words put in the command line to correct; an
empty line inside a note; text that wraps to a width; top and middle
justification; other fonts, bold, underline, and letters with accents;
an object snap onto the point of a text; the height and angle of a text
in the properties panel; a note taken apart into single lines.

## Hatching

`hatch` fills the area a point is in: solid, or ruled with lines at an
angle. Nothing is selected first. The area is found from the point: it
reaches as far as the lines, arcs, circles and polylines that can be seen
shut it in, and whatever closed shapes lie inside it are left clear.

| ![The bracket with its strap ruled with lines at 135 degrees round the hole of diameter 8, and the part where the leg lies over the strap filled in solid round the pivot hole](docs/hatch.png) | ![The same after the hole is scaled to a diameter of 10: the lines of the hatch stop at the larger hole, and the diameter dimension reads 10](docs/hatch-scaled.png) |
|---|---|

    Command: hatch lines angle 135 spacing 2 30,3
    Hatch, lines at 135°, 2 apart: area 561.04388228 inside objects 1 (polyline) and 4 (polyline), clear of object 2 (circle): object 11.

On the left, `examples/hatch.cmd`: 30,3 is a point in the strap, to the
right of the leg. The strap and the leg are two closed polylines that
cross, and the area round the point is shut in by the strap and, on its
left, by the edge of the leg; the hole is inside it and is left clear.
The part where the leg lies over the strap is another area, filled in
solid by `hatch solid 1,3.5`, clear of the pivot hole. On the right,
`examples/hatch-scaled.cmd` played after it: the hole alone was selected
and scaled by 1.25, and the hatch followed.

**The command.** `hatch` (`h`, `bh`) asks for a point, clicked or typed,
hatches the area it is in and asks for the next, until Enter. A click is
taken where it is, with no snap. Before the click, the outline of the
area the mouse is in is shown dashed, holes and all, so it is plain what
a click would hatch; where nothing closes round the mouse nothing is
shown. Before a point:

| typed | does |
|---|---|
| `solid` (`s`) | the next areas are filled in |
| `lines` (`l`) | they are ruled with lines again, at the angle and the spacing last set |
| `angle 135` (`a`) | the lines run at 135 degrees, counterclockwise from level; 180 is level again |
| `spacing 2` (`sp`) | the lines are 2 apart, measured square to them |
| `undo` (`u`) | takes back the last hatch this run of the command made |

What is set stays set for the next area and the next `hatch`: lines at
45 degrees, 3 apart, to begin with. One line of the ruling, carried on,
goes through 0,0, so the hatches of two areas side by side line up.

**What an area is.** The lines, arcs, circles and sides of polylines are
cut where they meet, and the area is what lies between the pieces round
the point. They may cross, touch or meet end to end, and may run on past
where they meet: four lines laid like a `#` shut in the square in the
middle. A line that only sticks into the area, or joins a hole to the
outline, bounds nothing and is passed over. Everything closed inside the
area is a hole, and what is inside a hole is left out with it: hatching
a plate that has a ring in it stops at the ring, and a second point,
inside the ring, hatches the ring up to whatever is inside that. Text,
dimensions, other hatches and what is on a layer that is off or frozen
bound nothing. Two ends nearer to each other than a billionth of the
size of the drawing meet: a ten-millionth of a unit in a drawing 100
across. Anything wider is a gap.

**Tied to its boundary.** The hatch remembers which objects its outline
runs along and which way, and after every word and click it is worked
out again from those objects as they now are, the way a dimension is.
`list` says what it is tied to:

    object 11 of 11, on layer HATCH: hatch, lines at 135°, 2 apart   area 532.769548398   outline of 8 sides, 1 hole left clear   drawn as 29 lines, laid out from 0,0
      tied to objects 1 (polyline), 2 (circle) and 4 (polyline): it fills what they shut in, and follows when they change

- A hole scaled, moved or stretched: the hatch stops at it where it now
  is. Moved out of the area it is no hole; moved back in it is one again.
- The outline stretched, moved, trimmed or extended: the hatch fills
  what it shuts in now. `examples/hatch-stretched.cmd` pulls the end of
  the strap out by 12, and the area goes from 532.77 to 676.77.
- The boundary exploded, joined, broken, or a corner of it rounded: the
  hatch is tied to the pieces and the arc that now go round the same
  area.
- The hatch moved, rotated or scaled together with its boundary goes
  with it; `rotate` turns its lines by the same angle and `scale`
  multiplies their spacing. A copy or an array of both is tied to the
  copies.
- The hatch moved on its own stays in its boundary, and says so; only
  its lines go along. Copied on its own, the copy is free.
- A hole deleted: the hatch fills where it was.
- The outline opened (a side trimmed away, a line moved off its
  corner, two outlines that overlapped moved apart): the hatch cannot
  follow, and says so. It is left as it is drawn, tied still, and
  follows again as soon as the same objects shut an area in between
  them; `undo` inside `trim` brings it straight back.

      Hatch 5 cannot follow: objects 1 (line), 2 (line), 3 (line) and 4 (line) no longer shut its area in. It stays as it is drawn, tied to them still, and follows again once they do.

- An object of the outline deleted: the area is no more. The hatch is
  left as it is drawn, tied to nothing from then on, and the report says
  so:

      Hatch 4 is no longer tied to a boundary: an object of its boundary is gone, and what is left does not shut its area in. It stays as it is drawn and follows nothing from now on.

A circle drawn inside a hatched area afterwards is not a hole in it: the
hatch is tied to what bounded it when it was made. Delete the hatch and
hatch again to take it in.

**Like everything else, mostly.** A hatch is on the current layer and
takes its colour and lineweight; it is listed, deleted, put on a layer
and given properties like any object. A ruled one is pointed at on one
of its lines, a solid one anywhere in its area. Where a click is within
reach of a hatch and of another object, the other object is meant: the
outline a hatch ends at and the hole in a solid one can still be
clicked. Hatches are drawn first, under the outlines and under what is
written on them, and a solid one that is selected is tinted, not painted
over. Like a dimension or a text, a hatch gives the object snaps no
point and is not trimmed, extended, offset, broken, filleted, chamfered,
joined, exploded or measured: each says why.

| ![Three areas hatched by clicks after examples/hatch-clicks.cmd: a plate ruled round its two holes, the part two circles share filled in, the rest of the left circle ruled with level lines; hatch is asking again, and the rest of the right circle, where the mouse is, is outlined in dashes](docs/hatch-clicks.png) | ![A plate drawn as four lines, the last of which stops short of the first: hatch was refused, and the gap at the lower left corner is ringed in red](docs/hatch-gap.png) |
|---|---|

**An area that is not closed** is refused, and the gap is found: the
ends that meet nothing are tried against each other and against the
nearest object, narrowest first, until what is round the point closes.
The message gives each gap that had to be closed, and each is ringed in
red in the drawing, with a line across it, until the next point is given
or the command is left. The ring is never less than 28 pixels in radius
(at the usual size of the window's text), so a gap too small to see at
the zoom is still found.

    Command: hatch 130,20
    The area round 130,20 is not closed. There is a gap 1.5 wide, from the end of object 5 (line) at 90,0 to the end of object 8 (line) at 90,1.5. It is ringed in the drawing; close it and hatch again. Nothing was hatched.

A line that stops short of another one is a gap too (`from the end of
object 1 (line) at 58,0 to object 2 (line) at 60,0`), and several gaps
are numbered. A point with nothing round it that gaps could close says
so instead.

**Refused, with the reason, changing nothing:** a point round which
nothing closes; a point that is on an object; an area that already has
a hatch of the same fill; a spacing of 0 or less, or one so fine that it
would take more than 5000 lines across the area; an angle or a spacing
that is no number. After a refusal the command is still asking.

Not there yet: a hatch changed afterwards (its angle, its spacing, solid
or lines; delete it and hatch again, or rotate or scale it by itself,
which turns and spreads its lines); named patterns, crossed lines and
dashed ones; an area given by selecting its outline instead of a point;
a hatch that takes in an object drawn inside it later; a hatch tied to
a boundary again once an object of its outline has been deleted; text
and dimensions kept clear of the lines that run through them; a start
for the lines other than 0,0.

## Leaders

`leader` draws a line with an arrowhead on a shape, one or two more
points, and a note written at its far end. The arrow is tied to the
shape: move the shape, scale it or stretch it, and the whole leader goes
along, note and all.

| ![The hatched bracket with a leader from the hole in its strap, down and to the right, to the note Ø8 THRU 2 PLACES](docs/leader.png) | ![The same after the hole is moved 12 to the left: the leader and its note are 12 further left too, and the hatch is ruled round the hole where it now is](docs/leader-moved.png) |
|---|---|

    Command: leader 49,-3 58,-12 62,-12 Ø8 THRU 2 PLACES
    Object 2 (circle): the arrow is on it at 48.82842712474619,-2.8284271247461903.
    Leader "Ø8 THRU 2 PLACES" from 48.82842712474619,-2.8284271247461903 on object 2 (circle) to 58,-12 and 62,-12, arrowhead 3, note 3.5 high: object 11.

On the left, `examples/leader.cmd`: 49,-3 is a point beside the hole,
and the arrow lands on the point of the hole nearest to it. On the right,
`examples/leader-moved.cmd` played after it: the hole alone was selected
and moved by -12,0, and every point of the leader went by as much.

**The command.** `leader` (`le`) asks for four things, one after
another:

| Asked for | What is given |
|---|---|
| the shape the arrow is to point at | a click on a line, an arc, a circle or a polyline, or a typed point |
| the next point of the line | a point, clicked or typed, with snaps, ortho and the guides as for any point |
| one more point | a point, or Enter (or the word `note`) to do without |
| the note | the rest of the typed line as it is, spaces and all |

All of it fits on one line, as above. With only one point after the
arrow, `note` says that the points are all given: `leader 49,-3 58,-12
note Ø8 THRU`. No word of the note is an option, a point or the name of
a command, and the signs are typed as in a text: `Ø` as it is or as
`%%c`, `°` as `%%d`, `±` as `%%p`. `undo` (`u`) takes back the last
point, the arrow point last.

While the shape is asked for, the one under the mouse is marked. Once
the arrow is on it, the shape stays marked and the leader is shown
dashed to where a click would put its next point; while the note is
typed it shows at the end of the leader.

**Where the arrow lands.** A click means the shape under the mouse,
within 8 pixels, and the arrow lands on the point of its outline nearest
the click. If an object snap is in reach and is on a shape (an end, a
middle, a crossing), the arrow is on that point exactly; the centre of a
circle is not on the circle and is not offered. A typed point means the
shape nearest to it, however far, and again the nearest point of that;
text, dimensions and hatching are passed over, so a point beside a hole
in a hatched plate means the hole. A typed point that is on a shape is
the arrow point to the last digit.

**How it is drawn.** In the current dimension style, which gives the
length of the arrowhead, the height of the note and the gap between the
end of the line and the note. The leader stays in that style as a
dimension does: change the style and it is redrawn, `dimstyle put` puts
it in another, and `dimstyle list` counts it (`1 dimension and 1
leader`). The note is level, with the middle of its capitals on the
level of the last point: to the right of that point when the line comes
to it from the left or straight from above or below, and to the left of
it, ending there, when the line comes from the right. Like any object it
is on the current layer.

**Tied to its shape.** The leader remembers which object its arrow is
on, and where on it: how far along that side of it, or how far round
the circle. `list` says which:

    object 11 of 11, on layer DIMS: leader "Ø8 THRU 2 PLACES"   arrow at 48.82842712474619,-2.8284271247461903   then to 58,-12 and 62,-12   length 16.970562748   arrowhead 3   text height 3.5
      its arrow is on object 2 (circle): moved or changed, that takes the leader and its note along

After every word and every click the arrow point is looked up again, and
if it has gone anywhere every other point of the leader goes by as much:

- The shape moved: the leader moves by the same amount, to the digit.
- The shape scaled, rotated or stretched: the arrow is as far along its
  side as it was, or as far round its circle, and the rest goes along.
  A hole made larger pushes its leader out by as much as its edge went.
- The shape trimmed or extended: the leader stays where it is, if the
  spot its arrow is on is still there. If that part was cut off, the
  arrow goes to the new end.
- The shape broken, exploded, joined or given a rounded corner: the
  leader stays, tied to the piece that has the spot now; an arrow on a
  corner that was rounded away lands on the arc.
- The leader moved, rotated or scaled together with its shape goes
  where the shape goes.
- The leader moved on its own keeps its arrow on the shape, and says so;
  its other points and its note go where they were put. That is the way
  to put the note somewhere else.
- Copied or arrayed with its shape, the copy is tied to the copy. Copied
  on its own, the copy is tied to nothing.
- The shape deleted: the leader stays as it is drawn, tied to nothing
  from then on, and says so once.

**Like everything else, mostly.** A leader is selected by a click on its
line or its note, moved, copied, deleted, arrayed, listed, put on a
layer and given properties like any object. `rotate` turns its points
and leaves the note level; `scale` moves its points and leaves the
arrowhead and the note the size its style gives them; `stretch` moves
those of its points that are in the box, and the note with the last.
`textedit` pointed at a leader asks for the new words of its note. Like
a dimension or a text, a leader gives the object snaps no point, bounds
no hatch, and is not trimmed, extended, offset, broken, filleted,
chamfered, joined, exploded or measured: each says why.

![Two leaders drawn with clicks after examples/leader-clicks.cmd: one to a bore, which was then moved and took its leader along, one to the corner of the plate; a third is begun on the right side of the plate, which is marked, and is shown dashed to where the mouse is](docs/leader-clicks.png)

**Refused, with the reason, changing nothing:** Enter, or the word
`note`, before there is a second point; Enter with no note; a point that
is the one before it again; an arrow point on a text, a dimension, a
hatch or another leader with no shape in reach, or a snap point that is
on no shape; a note with a character the font of the drawing has not
got; for `textedit`, the note it has already. After a refusal the
command is still asking, and Esc leaves it with nothing drawn.

    Command: leader 40,10
    Object 2 (circle): the arrow is on it at 40,15.
    leader - the next point of the line (or undo):
    A leader needs a second point: the arrow point alone gives no line to draw and no place for the note. Give the next point, or press Esc to leave the command. Nothing is drawn yet.

Not there yet: a note of several lines; a leader that points at nothing,
or at a text or a dimension; a level stretch before the note added by
itself; arrowheads of other shapes, a dot or none; a leader whose arrow
was pushed to the new end by a trim going back when that trim is undone;
a leader tied to a shape again after the shape was deleted; the leader
following in the dashed outline of a move before the click.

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

## Saving and opening

    save plate

writes the drawing to `plate.mcad` in the folder minicad was started in,
and says so:

    Saved plate.mcad (5 objects)

`save` alone asks for the name. The name is one word; `.mcad` is put after
it unless it ends in that already, and a path such as `work/plate` is
taken as it is. A file of that name is replaced, and the report then ends
`, in place of the file that was there`. `save` ends the command it is
typed in and leaves the drawing and the selection alone. The file is
written at that word, with the drawing as it then stands.

    open plate

reads `plate.mcad` back, in place of whatever is in the window:

    Opened plate.mcad (5 objects), in place of the 3 objects that were drawn

![The bracket of examples/leader.cmd, saved by one run of the program and opened by another](docs/open.png)

The drawing comes back as it was saved, not as near as makes no
difference: every coordinate to its last digit, every object on its
layer with what it has of its own, and every dimension, hatch and leader
still tied to what it was tied to, so that a hole moved after opening
takes its leader and its hatch along as it did before saving. Saved
again at once, it is the same file byte for byte. The view is not in the
file, so an opened drawing is shown whole, as `zoom extents` shows it;
nothing is selected, and `@` is measured from the origin.

A file that is not a whole and sound drawing is refused, and the window
is left as it was: the drawing, the selection and the view. The file is
read to its end before anything is changed, so one that is broken on its
last line is refused as wholly as one broken on its first. The refusal
names the line and what is wrong there:

    Cannot open plate.mcad: line 14: "circel" is no kind of object: the kinds are line, circle, arc, polyline, dimension, radial, angular, text, hatch, leader, insert. Nothing changed.
    Cannot open plate.mcad: line 22: the file stops here, before its last line, "end" and the number of its objects: it was cut short. Nothing changed.
    Cannot open plate.mcad: line 14: a radius of 0 is none: it has to be more than 0. Nothing changed.
    Cannot open notes.mcad: line 1: the file does not begin with "minicad drawing 1" or "minicad drawing 2": it is not a minicad drawing. Nothing changed.
    Cannot open plate.mcad: No such file or directory (os error 2). Nothing changed.

So are a file cut short anywhere, a line the format has not got, a word
missing or left over, a number that is none (`inf`, `1e999`), an object on
a layer the file has not got, two objects with one number, and whatever
no command would have drawn: a polyline of one corner, a text 0 high or
with a character the font has not got. After a refusal `open` goes on
asking for a name, and the rest of the typed line is dropped. A file with
the line ends of another system, or with spaces at the ends of its lines,
reads the same.

`open` replaces the drawing in the window without asking, so save first
what is to be kept; the report says how many objects were there.

The file is text, in minicad's own format. Everything in the drawing is
in it as it stands: every object in the order drawn, with its layer and
whatever colour, lineweight, line type or line type scale it has of its
own; what each dimension is attached to, each hatch is tied to and the
arrow of each leader is on; the layers and the dimension styles, with
which of each is current; and the line type scale. Every number is written
in full, as `list` prints the ones the drawing stores, so a coordinate
comes back to its last digit: `0.30000000000000004` is not saved as `0.3`.
This is the file of a line, a circle on a locked layer with a colour and a
line type scale of its own, a dimension attached to the two ends of the
line, a text and a slot-ended outline, at a line type scale of 2:

    minicad drawing 1
    ltscale 2
    layer "0" color #f0f0f0 weight 0.25 type continuous on thawed unlocked
    layer "CENTER" color #ffe04a weight 0.18 type center on thawed locked
    current layer 0
    dimstyle "Standard" style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal
    current dimstyle 0
    next dimstyle 1
    next object 8
    followed 8
    object 0 layer 0
      line 0,0 100,0
    object 1 layer 1 color #ff5050 scale 0.5
      circle 50,30 12.5
    object 2 layer 0
      dimension level 0,0 100,0 50,-12 style 0 arrow 3 text 3.5 gap 1 decimals 9 mm decimal
      tie 0 0 end first
      tie 1 0 end second
      settled same
    object 3 layer 0
      text left 10,40 3.5 0 "Ø25 \"BORE\""
    object 7 layer 0
      polyline closed 0,60 20,60,1 20,70 0,70
    end 5

`DESIGN.md` has every line of the format. What is not in the file is what
belongs to the window: the view, the selection, and the settings of
`osnap`, `snap`, `ortho`, `polar` and `lwdisplay`.

A save that cannot be written says why (`Cannot save none/plate.mcad: No
such file or directory (os error 2). Nothing is saved, and a file of that
name is as it was.`), goes on asking for a name, and drops the rest of
its line: `save plate quit` does not quit if the save failed. A name that
ends in `.png` is refused by `save` and by `open`, because the file is
no picture; one that ends in `.dxf` is saved as a DXF (below) and
refused by `open`, which reads only minicad's own format. Where either asks for a name, a command typed by itself
is that command, so after a refusal `open plate` can be typed again in
full.

Not built: a file named when the program is started, `save` with no name
to save under the last one, a name with spaces in it, and a question
before quitting, or before `open` replaces a drawing, with changes
unsaved.

## Blocks

A block is a group of objects kept under a name, to be put into the
drawing wherever it is wanted. `block` makes one, and `insert` puts it
in (below, under "Putting a block into the drawing").

    select w -11,-11 11,11
    block M6-NUT cen 1,1

keeps what the window took (the nut of `examples/block.cmd`, a hexagon
and its hole) as the block `M6-NUT`, with the centre nearest to 1,1 as
its base point, and says what it holds:

    2 objects selected.
      cen at 0,0
    Block M6-NUT: 2 objects (1 polyline and 1 circle), base point 0,0. They stay in the drawing as they are. The drawing has 1 block.

`block` acts on what is selected, like `copy`, and with nothing selected
asks for the objects first. Then it asks for the name and for the base
point, which is the point of the block that will go on the point it is
put at. The base point is a point like any other: a click snaps to what
is drawn, a snap word such as `cen` or `end` takes that point of an
object, and a typed point is taken as typed.

The block is a copy. The objects it was made of stay where they are,
still selected, and can be moved, changed or deleted afterwards without
the block changing. Each part of it is the object as it stood, on its
layer and with whatever colour, lineweight, line type or line type scale
it had of its own, at the coordinates it was drawn with. A dimension, a
hatch or a leader is in the block as it stood too, attached to nothing,
and the report says so:

    Block PLATE: 3 objects (1 polyline, 1 circle and 1 dimension), base point 0,0. They stay in the drawing as they are. 1 of them is attached to an object; in the block it is as it stands now, attached to nothing. The drawing has 2 blocks.

A name is one word of letters, digits, `-`, `_` and `.`, of at most 31
characters, and capitals make no difference between two names. A name
that a block has already is refused, since a block cannot be made again
yet, and so are a name that cannot be one and a word that is no point
where the base point is asked for; `block` then goes on asking and the
rest of the typed line is dropped:

    There is a block M6-NUT already, of 2 objects. Give another name: a block cannot be made again or deleted yet.
    The name of a block is made of letters, digits, - _ and . only; "M6/NUT" has "/" in it.

Blocks are kept with the drawing. `save` writes them to the file and
`open` reads them back as they were, and both count them: `Saved
plate.mcad (4 objects and 2 blocks)`. In the file each block has a line
with its name and base point and a line for each part, before the
objects:

    block "M6-NUT" 0,0
      part layer 0 polyline closed 10,0 5,8.660254037844387 -5,8.660254037844387 -10,0 -5,-8.660254037844387 5,-8.660254037844387
      part layer 0 circle 0,0 3

A file with blocks begins `minicad drawing 2`, and a file without any
begins `minicad drawing 1` as it always has, and is the same file a
minicad from before the blocks would write. That older minicad opens the
second kind as before, and says of the first:

    Cannot open plate.mcad: line 1: this is a drawing in format 2, written by a later minicad; this one reads format 1. Nothing changed.

This minicad opens both. Every file saved before there were blocks opens
as the drawing it was.

A DXF does not hold blocks or inserted blocks, and `save NAME.dxf` says
how many of each it left out.

While a block has a part on a layer, or a dimension in a dimension
style, that layer or style cannot be deleted, also when nothing in the
drawing is on it any more:

    Layer HOLES has 1 object of the block HOLE-8 on it, and a block cannot be changed or deleted yet, so the layer cannot be deleted.

A change to the style, and a new name for either, reach the block as
they reach the drawing.

### Putting a block into the drawing

![A plate with a nut on each of its four holes and one in the middle, each the block M6-NUT put there by insert, two of them a quarter of the way round, and the nut the block was made of beside it](docs/insert.png)

    insert M6-NUT cen 56,26

puts the block `M6-NUT` into the drawing with its base point on the
centre of the hole at 55,25, and says where it is:

    Block M6-NUT inserted with its base point 0,0 on 55,25: it is object 5 of 5, one object of 2 parts, on layer 0. The drawing has the block in it once.

An angle after the point turns the block about that point, in degrees,
counterclockwise, or clockwise for a negative angle:

    insert M6-NUT 145,25 90
    Block M6-NUT inserted with its base point 0,0 on 145,25, turned 90° counterclockwise about that point: it is object 6 of 6, one object of 2 parts, on layer 0. The drawing has the block in it 2 times.

`insert` (`i`) asks for the name, for the point and for the angle, or
takes them on its line. The name is a block of the drawing, whatever its
capitals. The point is a point like any other: a click snaps to what is
drawn, a snap word takes that point of an object, `@` is measured from
the last point, and while the point is asked for the block is shown at
the mouse as a click would put it. Enter at the empty prompt is `insert`
again.

The angle is a number, or a point: the block is turned the way that
point is from the point it is on, so a click gives it, and with `ortho`
on the click gives a quarter turn exactly. While the angle is asked for
the block is shown on its point, turned towards the mouse. Enter there
is 0, the block as it was made. A typed line that has the name and the
point on it and stops there does not ask: `insert M6-NUT 145,25` puts
the block in unturned at once, as it did before there were angles. The
angle is asked for when the point is clicked, or typed on a line by
itself:

    insert - name of the block: m6-nut
    insert - point to put the base point of the block on: 100.1,0.3
    insert - angle in degrees, counterclockwise (or a point that way from the point it is on; Enter for 0):

The angle is kept as the number that was given: -90 is not made 270,
and `list` and the file have it as it was typed. Any number of whole
turns (0, 360, -720) is no turn.

The block lands exactly. Its base point is on the point given, to the
last digit, and every other point of it is that point plus its distance
from the base point, worked out once and not in two steps: this is how
`move` takes an object from one point to another. `list` shows each part
where it lies:

    object 9 of 9, on layer 0: insert of block M6-NUT   at 100.1,0.3   angle 0°   base point 0,0   2 parts
      part 1 of 2: polyline, closed, 6 vertices
      1  108.1,0.3                  line to 2   length 8   angle 120°
      2  104.1,7.2282032302755095   line to 3   length 8   angle 180°
      ...
      part 2 of 2: circle   center 100.1,0.3   radius 3   diameter 6   circumference 18.849555922   area 28.274333882

A block put in at an angle is turned exactly as `rotate` turns objects:
it is the block put on the point as above, with every part then turned
about that point by the same working `rotate` uses, so a quarter turn
and a half turn move each point by whole swaps of its two distances from
the point and nothing else. The corner of the nut that was drawn 8 to
the right of its hole is at 145,33 after `insert M6-NUT 145,25 90`, at
137,-25 after `180` on 145,-25 and at 55,-33 after `-90` on 55,-25, with
no digits after them. And for any angle, `insert NAME point angle` and
then `explode` leave the very objects that `insert NAME point`,
`explode` and `rotate point angle` leave, to the last digit of every
number: a text in the block reads turned by as much, the lines of a
hatch run turned, and a dimension is turned as `rotate` turns one (after
a quarter turn it measures up what it measured across). So what
`move` rounds when it puts the block on a point such as 100.1,0.3 (a
part 0.1 to the right of the base point is kept at 100.19999999999999)
is turned as it stands, as `rotate` would turn it.

An inserted block is one object, not a copy of the parts. It holds the
block, the point and the angle, and its parts are drawn from the block
each time, so the file has one line for it (`insert "M6-NUT" 55,25`
under its `object` line, or `insert "M6-NUT" 145,25 turned 90`) however
much is in the block. A click on any part of it, or a box, selects all
of it. `move`, `copy`, `delete`, `stretch` (by the point it is put at)
and `array` in rows act on it whole and leave it turned as it was, and
an object snap finds the ends, middles, centres and crossings of its
parts where they are.

Each part is drawn on its own layer, with that layer's colour, lineweight
and line type or its own, whatever layer the insert is on: the nuts above
are yellow, as the layer `NUTS` they were drawn on is, though the inserts
are on layer `0`. A part whose layer is off or frozen is not seen, and
not pointed at; an insert whose own layer is off or frozen is not seen
at all, and one on a locked layer cannot be selected. What the insert is
given of its own with `properties` (a colour, a lineweight, a line type,
a line type scale) goes before what its parts have.

`explode` makes objects of the parts again, where the insert had them
and turned as it had them, each on the layer of its part and drawn as it
was in the insert:

    Object 10 (insert of block M6-NUT at 100,20) exploded into 2 objects (1 polyline and 1 circle): part 1 is still object 10, and part 2 is object 11.

What an inserted block cannot do yet is refused, with nothing changed. It
is turned when it is put in and has no size of its own: `rotate`, `scale`
and an array that turns its copies refuse a selection with one in it
(`array` goes on asking, and `n` carries it round as it stands). It is not
trimmed, extended, offset, broken, filleted or joined, a block is not
made of inserted blocks, and `dim` pointed at one is refused: a
dimension given two points on its parts measures between them, attached
to nothing. A hatch does not take its parts for a boundary, and a leader
is not tied to them.

    There is no block NUT. The drawing has the block M6-NUT.
    Object 8 is an inserted block, and an inserted block cannot be rotated yet. Leave inserted blocks out of the selection, or explode them first. Nothing changed.
    Object 8 is an inserted block and cannot be offset: it is its block, whole, put at a point. It can be moved, copied and deleted, and explode makes objects of its parts. Nothing changed.

`examples/insert.cmd` draws the plate above, and
`examples/insert-refused.cmd`, run after it, has the refusals.

Not built: an inserted block scaled, or turned by `rotate` once it is in
the drawing; a list of the blocks; and making a block again, renaming it
or deleting it.

## DXF

    save plate.dxf

writes the shapes and the text of the drawing and their layers as a DXF,
for LibreCAD, AutoCAD and other programs, and says what the file holds:

    Saved plate.dxf as DXF (30 of 31 objects)
    Not in the DXF: 1 dimension (dimensions, hatches, leaders and inserted blocks are not written yet); lineweights; the line type scale 1 object has of its own. 2 texts of several lines are written as a text for each line. 1 colour is written as the nearest of the 255 a DXF of this kind has.

The second line is there only when something is not in the file as it is
in the drawing. The name has to end in `.dxf`, in either case of letters;
any other name is saved in minicad's own format. Keep the drawing as
`.mcad` as well: minicad does not open a DXF, and a DXF does not hold all
of a drawing.

In the file: every line, circle, arc and polyline, a polyline with its
arc sides and whether it is closed; every text; the layer of each, and a
colour or a line type of its own if it has one; every layer with its name
as it is spelled, its colour, its line type, and whether it is off,
frozen or locked; the line types with the dashes they have here, and the
line type scale of the drawing. Coordinates are written in full, not
rounded.

A text is at its point, as high as here and at the same angle, and
justified as here: one that is centred on a point or ends at one is
centred on it or ends at it there. It is written in the font of the
other program, so it is not to the last letter as long as on the screen
here. A text of several lines is a text for each line, each where it is
drawn here, because this kind of DXF has no text of several lines; in
the other program they are separate objects. The signs `°`, `Ø` and `±`
are written as `%%d`, `%%c` and `%%p`, which every program reads as
those signs.

Not in it: dimensions, hatches and leaders (not written yet);
lineweights and the line type scale of a single object, which this kind
of DXF, the Release 12 kind, has no place for. It has 255 colours: red,
yellow, green, cyan, blue, magenta, white, orange and gray are written
as the colours of those names, and a colour given as `#rrggbb` as the
nearest of the 255.

**This file has not been opened in LibreCAD, AutoCAD or any other
program.** The machine minicad is built on has nothing that reads a DXF.
The format is written from memory of its reference, in the oldest and
plainest kind because that is the kind with the least to get wrong, and
every file the tests write is read back by a second reading of the
format and compared with the drawing, each text with the place the
window draws it at. That shows the file is what was meant. It does not
show that another program agrees, and until one has opened it that is
not known.

`docs/dxf.dxf` is there to find out. It is `examples/dxf.cmd` saved, a
chart with one of everything, and this is how minicad shows it:

![The DXF chart: a plate with a slot, an open polyline, two holes with centre lines, two arcs and three short marks, text below it and beside it with a tick at the point of each, and the layer panel](docs/dxf.png)

Opened in another program it should show this:

- It opens with no complaint. If there is one, the line of the file it
  names is the thing to report.
- Nine layers: `0`, `PLATE`, `Holes.2` (spelled so, with small letters
  and the dot), `CENTRE`, `HIDDEN`, `OFF`, `FROZEN`, `LOCKED`, `TEXT`.
  `OFF` is off, `FROZEN` frozen and `LOCKED` locked, so the lines above
  the plate at the left and in the middle are not seen until their
  layers are turned on and thawed. `PLATE` is white (black on a white
  background), `Holes.2` a light blue (colour 161), `CENTRE` red with a
  centre line type, `HIDDEN` yellow and dashed, `OFF` magenta, `FROZEN`
  cyan, `LOCKED` green, `TEXT` yellow.
- 15 lines, 3 circles, 2 arcs, 3 polylines and 10 texts. No dimension.
- The plate is one closed polyline from 0,0 to 200,100. The slot is one
  closed polyline whose ends are half circles that swell outwards, from
  x 20 to x 80. The open polyline runs from 110,90 to 130,90, turns
  right through a quarter circle of radius 20 about 130,70 down to
  150,70, and ends at 150,60.
- The large arc, centre 150,30 and radius 25, is the right-hand half of
  its circle, from 150,5 round through 175,30 to 150,55; if it is the
  left-hand half, the angles are being read the other way round. The
  small arc, radius 10, is the upper left quarter, from 150,40 to 140,30.
- The circles: radius 12 at 50,30 and radius 8 at 100,30 on `Holes.2`,
  and radius 4 at 150,30 on `PLATE`.
- The two centre lines through the first hole are long and short dashes
  in turn, and the large arc is dashed. Where the program draws line
  types from the file, as AutoCAD does, a dash of the arc is 3 long and
  a gap 1.5, with the line type scale of 0.5 the file sets. LibreCAD is
  remembered to draw them from a list of its own, by name, so there the
  dashes need only be dashes.
- Three objects on `PLATE` are not as their layer is: the short line
  from 180,10 to 190,10 is green, the circle of radius 4 is dashed, and
  the short line from 180,20 to 190,20 is red and dashed.
- Each text says where it is, and a short tick ends on its point:
  - `LEFT END AT 0,-40`, 5 high, begins at the top of the tick at 0,-40
    and stands on that level.
  - `Ø12 ±0.1 45° 100%`, 5 high, ends at the top of the tick at 200,-40.
    The three signs are signs, not `%%c`, `%%p` and `%%d`.
  - `CENTRED ON 100,-52`, 4 high, has the tick at 100,-52 under its
    middle.
  - `READS UPWARDS FROM 212,0`, 4 high, is turned a quarter turn, begins
    at the right end of the tick at 212,0 and reads up the page.
  - `AT 30 DEGREES`, 4 high, begins at the top of the tick at 120,-80
    and rises to the right.
  - The note of three lines, 3 high: the first begins at the right end
    of the tick at 0,-64, and each next line is 4.8 lower, the third on
    y -73.6. They are three texts.
  - The two lines that read upwards beside the plate end level with its
    top, y 100: the first ends at the bottom of the tick at 222,100,
    with its baseline on x 222, and the second is 4.8 to the right.
  - A capital of the 5 high texts is 5 high: `LEFT END` reaches from
    y -40 to y -35.

To write the chart again after a change to the program (a test fails
until it is):

    printf 'save docs/dxf.dxf\n' > scratch/save.cmd
    xvfb-run -a target/debug/minicad --script examples/dxf.cmd --script scratch/save.cmd --shot docs/dxf.png
    rm scratch/save.cmd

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
purpose),
and three for dimensions and `stretch`: a plate with four dimensions, and
a copy of it moved and stretched with its dimensions following (`dims.cmd`,
[picture](docs/dims.png)), dimensions and a stretch made with the mouse
(`dims-clicks.cmd`, [picture](docs/dims-clicks.png)), and what is refused
(`dims-refused.cmd`, exit status 1 on purpose),
and three for radius, diameter and angle dimensions, `rotate` and `scale`:
a bracket with one of each, and a copy of it whose hole is scaled and
whose leg is rotated with its dimensions following (`dims-bracket.cmd`,
[picture](docs/dims-bracket.png)), the same kinds made with the mouse
(`dims-bracket-clicks.cmd`, [picture](docs/dims-bracket-clicks.png)), and
what is refused (`dims-bracket-refused.cmd`, exit status 1 on purpose),
and three for dimension styles: the bracket dimensioned side by side in a
style of millimetres and a style of inches as fractions, its hole then
scaled and its leg rotated with the dimensions following (`dimstyle.cmd`,
[picture](docs/dimstyle.png)), the dimension style panel worked with the
mouse (`dimstyle-clicks.cmd`, [picture](docs/dimstyle-clicks.png)), and
what is refused (`dimstyle-refused.cmd`, exit status 1 on purpose),
and three for text: the bracket with a label along its slotted leg and a
note beside it (`text.cmd`, [picture](docs/text.png)), a label laid along
a line and a note placed with the mouse and both changed after
(`text-clicks.cmd`, [picture](docs/text-clicks.png)), and what is refused
(`text-refused.cmd`, exit status 1 on purpose),
and five for hatching: the bracket with its strap ruled round its hole
and the pivot filled in (`hatch.cmd`, [picture](docs/hatch.png)), the hole
scaled after it (`hatch-scaled.cmd`, [picture](docs/hatch-scaled.png)) and
the strap stretched after that (`hatch-stretched.cmd`,
[picture](docs/hatch-stretched.png)), three areas hatched with the mouse
(`hatch-clicks.cmd`, [picture](docs/hatch-clicks.png)), and what is
refused, the last of it an outline with a gap, which is ringed
(`hatch-refused.cmd`, [picture](docs/hatch-gap.png), exit status 1 on
purpose),
and four for leaders: the bracket with a leader to the hole in its strap
(`leader.cmd`, [picture](docs/leader.png)), the hole moved after it
(`leader-moved.cmd`, [picture](docs/leader-moved.png)), two leaders drawn
with the mouse and a third begun (`leader-clicks.cmd`,
[picture](docs/leader-clicks.png)), and what is refused
(`leader-refused.cmd`, exit status 1 on purpose),
and four for blocks: a nut and a slot with its label each kept as a block
(`block.cmd`), and, run after it, what is refused (`block-refused.cmd`,
exit status 1 on purpose); a nut kept as a block and inserted on the
holes of a plate (`insert.cmd`, [picture](docs/insert.png)), and, run
after it, what is refused of `insert` and of an inserted block
(`insert-refused.cmd`, exit status 1 on purpose).

In a script, a line that begins with `#` or `!` is a comment or a mouse
line whatever is being asked, so a text that begins with one of them is
given on the line of its command: `text 0,0 3 0 #4 screw`.

A script that only types draws the same thing at any zoom and in any window
size. Lines that stand in for the mouse (`!click`, `!move`, and for
selecting `!shiftclick`, `!press`, `!release`) are window pixels: a click
snaps or selects exactly as a click of the mouse does, and a typed length
goes the way the mouse was left pointing, so such a script sets the view
first.

## Tests

    cargo test --offline
