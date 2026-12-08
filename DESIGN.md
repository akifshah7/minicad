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
| `listing.rs` | the text `list` prints for an entity |
| `view.rs` | world to pixel mapping, zoom about a pixel, pan, fit, grid spacing |
| `commands.rs` | the command line: what a typed word or a click means right now |
| `app.rs` | everything but the window: drawing, view, commands, typed text, mouse, layout, history scrolling |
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
ends the running one and starts that one. After a mistake the rest of the
typed line is dropped and the command keeps asking. `@` is measured from the
last point given to a drawing command (the origin at first); after a circle
with a typed radius that is its centre. Options belong to the command that
is asking, so `c` is `close` inside `line`, `center` inside `arc`, and
`circle` at the empty prompt.

**Rubber band.** `Commands::preview(mouse)` returns the entities a click at
the mouse would make, plus helper lines; the renderer draws them dashed like
any other entity. `Commands::anchor()` is the point the readout measures
length and angle from.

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
9 decimals. Checking is the point of the command, so a stored coordinate is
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
!enter               !esc
!pageup              !pagedown
```

`--script` may be given several times; the files are played one after
another in the same window, so one script can draw and another check.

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
worked out by hand, and one that checks the area and length formulas against
a polygon of 20000 chords per arc. Six tests in `tests/window.rs` open the
real window under `xvfb-run`: the example scripts end to end (for
`examples/list.cmd`, every line it prints, and that the picture changes only
where the slot is marked), a script with mistakes, a script of refused shapes
whose picture must not change, and `tests/drive_window.sh`, where `xdotool`
types, clicks, scrolls and drags, lists a circle by a click and scrolls the
history with PageUp and the wheel; the snapshot is compared with the X
server's copy of the window, and the screen is checked for the rubber band,
the marked circle and the scrolled history. Those six need `xvfb-run`,
`xdotool`, `xwd` and ImageMagick.

## Known limits

- A drawing cannot be saved or opened yet; a script is the only way to
  rebuild one. `quit` and the close button do not ask first.
- Every change redraws the whole window. Measured when the first window was
  built, not since: 0.3 ms empty
  and 3 ms with 2000 lines at 1280x800; 46 ms with 2000 lines visible at
  3840x2160. The drawing layer is not cached yet.
- Clicked points are the raw position under the mouse until snapping exists.
- `undo` exists only inside `line` and `polyline`.
- `snapshot` ends a half-finished command, so a picture with a rubber band in
  it can only come from `--shot`.
- `list` takes one object at a time; there is no window selection, and no
  measuring between two points yet.
- Whether an outline meets itself compares every side with every other
  (boxes first), which is fine for hundreds of sides and slow for many
  thousands.
- The history can be read and scrolled but not copied from the window;
  standard output has all of it. The typed line itself does not wrap: a long
  entry shows its end.

## What comes next

See `FEATURES.md`. The order planned: snapping and direct distance entry,
selection and editing with undo (trim among them), layers, dimensions and
text, then DXF and printing. Entities stay a plain enum in `drawing.rs`;
snapping will sit between the mouse and `Commands::click`; undo will replace
the bookkeeping `line` and `polyline` do for themselves.
