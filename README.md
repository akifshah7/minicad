# minicad

A 2D drafting app with exact dimensions, built from scratch. So far: a window
with a grid, pan and zoom, a command line, commands for lines, polylines,
rectangles, circles and arcs, object snaps that put a point exactly on what
is already drawn, grid snap, ortho and polar tracking for the mouse,
selecting by click, window and crossing box, `move`, `copy` and `delete` on
what is selected, and `list` to read any of it back in numbers.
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
| `arc` (`a`) | three points: start, a point on the way, end. `arc c` takes centre, start, end. `arc` start `e` end radius takes a radius. Both run counterclockwise from start to end |
| `select` (`sel`) | choose objects by typing: `w` or `c` and two corners, a point on one, `all`, `last`, `none`, `r` to remove |
| `move` (`m`) | move what is selected: a base point, then the point it is to go to |
| `copy` (`co`) | the same, leaving the original where it is |
| `delete` (`del`, `erase`) | delete what is selected |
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
prompt (`delete` excepted). Esc cancels. The wheel zooms around the mouse;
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
the area. Numbers the drawing stores (points, radii, an arc's angles) are
printed in full, so a point that is off by a hair shows as
`37.27500000000002`, not `37.275`. So are the two ends of an arc, which are
the points an `end` snap gives. Numbers worked out from them (lengths, areas,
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
selects a plate by typed corners, copies it and lists both (`copy.cmd`), and
one that selects on that drawing with the mouse, deletes and moves
(`select-clicks.cmd`, [picture](docs/selecting.png)).

A script that only types draws the same thing at any zoom and in any window
size. Lines that stand in for the mouse (`!click`, `!move`, and for
selecting `!shiftclick`, `!press`, `!release`) are window pixels: a click
snaps or selects exactly as a click of the mouse does, and a typed length
goes the way the mouse was left pointing, so such a script sets the view
first.

## Tests

    cargo test --offline
