# minicad

A 2D drafting app with exact dimensions, built from scratch. So far: a window
with a grid, pan and zoom, a command line, commands for lines, polylines,
rectangles, circles and arcs, and `list` to read any of them back in numbers.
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
| `list` (`li`) | print the exact geometry of an object: click it, or type `last`, or a point on it |
| `zoom` (`z`) | `extents`, `window`, `in`, `out`, or a factor such as `2` |
| `pan` (`p`) | move the drawing by `dx,dy` |
| `snapshot` (`shot`) | save the window as a PNG |
| `help`, `quit` | |

A point is `10,20` (absolute), `@5,0` (from the last point), `@50<30` (length
50 at 30 degrees from the last point), `40<60` (40 from the origin at 60
degrees), or a left click. Words can share a line:
`line 0,0 100,0 @0,50 close`, `circle 0,0 d 50`. While a command waits for a
point, a dashed rubber band shows what a click would draw.

A shape that cannot exist (a circle of radius 0, three points in a line, an
arc radius too small to reach between its ends, a rectangle with no height)
is refused with a message and nothing is drawn.

Enter or right-click ends a command, and repeats the last one from an empty
prompt. Esc cancels. The wheel zooms around the mouse; drag with the middle
button to pan.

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
`37.27500000000002`, not `37.275`. Numbers worked out from them (lengths,
areas, the centre of a polyline's arc) are rounded to 9 decimals.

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
`examples/` also has a bracket ([picture](docs/first-window.png)) and a script
that picks points with the mouse ([picture](docs/picking.png)).

## Tests

    cargo test --offline
