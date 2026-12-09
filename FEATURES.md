# minicad features

`[x]` is built and checked by tests in this repository. `[ ]` is not built.
The sections after the first are the plan, in the order intended.

## 1. Window, view and command line

- [x] Resizable window with the drawing area, command panel and status bar
- [x] Grid that follows the zoom by powers of ten, major line every tenth, spacing shown in the status bar
- [x] X and Y axes through the origin and a ring on the origin
- [x] Zoom around the mouse with the wheel
- [x] Pan by dragging with the middle button
- [x] `zoom` extents, window (two corners, typed or clicked), in, out, factor
- [x] `pan dx,dy`
- [x] Command line: prompt for what is wanted next, typed text with Backspace, six rows of history, errors in red
- [x] History lines longer than the window wrap onto more rows
- [x] Scroll back through the history: wheel over the panel, PageUp and PageDown, arrowheads where there is more
- [x] Enter or right-click ends a command; on an empty prompt it repeats the last drawing or view command; Esc cancels
- [x] Points typed as `10,20`, `@5,0`, `@50<30`, `50<30`, or clicked
- [x] `line` with any number of points, `close`, `undo`, and a rubber band to the mouse
- [x] Rubber band for every drawing command: what a click at the mouse would draw, dashed
- [x] Several words on one line (`line 0,0 100,0 @0,50 c`)
- [x] Coordinate readout under the mouse, with length and angle while a line is being drawn
- [x] Crosshair in the drawing area
- [x] `snapshot FILE.png` saves the window as a picture
- [x] Script mode: `--script FILE [--shot OUT.png]`, mouse stand-ins (`!click`, `!press`, `!release` ...), exit status 1 on a refused line
- [x] Several `--script` files played one after another in one window
- [x] Command history printed to standard output
- [x] `--size WxH`, `--ui-scale N`
- [x] Number of objects in the status bar
- [ ] Recall earlier entries with Up and Down; move the caret inside the typed text; paste
- [ ] Copy text out of the command panel (a listing, a coordinate) to paste elsewhere
- [ ] Pan without a middle button (keys or a held key with drag)
- [ ] Keep the drawn drawing between frames so large drawings stay smooth on large screens
- [ ] Take the screen's pixel density into account

## 2. More to draw

- [x] `circle` by centre and radius, or `d` and a diameter; the size typed or picked as a point
- [x] `circle 2p` on a diameter between two points
- [x] `circle 3p` through three points
- [x] `arc` through three points
- [x] `arc c` by centre, start and end, counterclockwise
- [x] `arc` by start, `e`, end and radius (negative radius for the long way round)
- [x] An arc ends on the very points it was given: its start and end for three points and for start, end and radius; its start, and its end point when that is on the circle, for `arc c`. Checked by listing arcs through awkward typed points: `arc 3.7,-11.3 17.19,23.61 -41.03,8.07` lists `from 3.7,-11.3 to -41.03,8.07`
- [ ] `arc c` with an end point that is not on the circle: the point only gives the direction, so the arc ends where that direction meets the circle and not on the point typed, and nothing says so
- [ ] An arc listed from the point it was started at: an arc given clockwise is kept counterclockwise, so `list` shows it `from` its last point `to` its first
- [x] `rectangle` by two corners (`@w,h` for the second), kept as one closed polyline
- [x] `polyline` as one object, with `close` and `undo`
- [x] Arc sides in a polyline: `a` for arcs that follow on from the last side, `s` for an arc through a point, `l` back to lines; a slot as one closed outline
- [x] Refusals that leave the drawing untouched: zero or negative radius, three points in a line, an arc with no radius or no turn, a radius too small to reach between two points, a polyline arc straight back on itself, an outline that encloses nothing, a rectangle with no width or height
- [x] Direct distance entry: type a length, direction from the mouse; exactly along the angle with ortho on or on a polar guide
- [x] Ortho mode: `ortho on` locks a click to level or upright from the last point
- [ ] Polyline arc side by end point and radius
- [ ] Polyline arc side by centre and end point
- [ ] Point entity

## 3. Snapping

- [x] Endpoint, midpoint, centre: ends of lines and arcs, vertices and side middles of polylines, centres of circles, arcs and round sides
- [x] Intersection of lines, arcs, circles and polyline sides, a line that only touches a circle included; a crossing at round numbers comes out as those numbers at any slope
- [x] Perpendicular and tangent from the last point given, nearest point on the object under the mouse
- [x] The point used is the object's own, to the last bit, for a click in the window and a `!click` in a script alike; a typed point is never snapped
- [x] A snap word before a typed point takes the nearest point of that kind anywhere in the drawing, so a typed script draws the same at any zoom
- [x] Marker of its own shape for each snap, with its name, on the point a click would give; rubber band and readout follow it
- [x] A snap word (`end mid cen int per tan nea`) before a click or a typed point, for that one point; `none` for one click unsnapped
- [x] `osnap`: choose the snaps that are always on, `all`, `none`, `on`, `off`; `osnap off` shown in the status bar
- [x] A snap asked for by name that is not there refuses the point and draws nothing
- [x] Grid snap: `snap 5` for a spacing, `snap grid` for the grid as shown, with a dot on the grid point a click would go to
- [x] Polar tracking: `polar 15` for guides every 15 degrees from the last point, with the guide line and its angle shown when the mouse is near one
- [x] `osnap`, `snap`, `ortho` and `polar` can be typed in the middle of a command, which then carries on; the status bar names the aids that are on
- [ ] Perpendicular and tangent for the first point of a line, and onto a line carried on past its end
- [ ] Quadrant points of circles and arcs
- [ ] Keys to turn object snaps, grid snap, ortho and polar tracking on and off without typing the command
- [ ] Polar tracking from points other than the last one, and extra guide angles

## 4. Selecting and editing

- [x] Select by a click (found the way `list` finds them); Shift and a click drops one; Esc at the empty prompt lets go of all
- [x] Select by a box dragged with the left button: to the right a window that takes what is wholly inside, to the left a crossing box that takes what it touches; Shift drops what the box takes
- [x] The selection drawn in its own colour and counted in the status bar; the object a click would pick, and those a box would take, marked before the button comes up
- [x] `select`: `w` or `c` and two typed corners, a typed point for the nearest object, `all`, `last`, `none`, `r` to remove; the same at any zoom
- [x] `move` and `copy` by a base point and a second point, with object snaps, grid snap, ortho, polar guides and typed lengths; the selection shown where it would go
- [x] A second point typed as a distance (`@150,0`, `@40<30`) is added to every coordinate with one rounding and no detour by way of the base point; a base point put on a snapped point lands on it to the last bit
- [ ] `move` and `copy` by the exact arithmetic `array` uses (`exact.rs`): they add a typed distance to each coordinate as the numbers are stored, so 0.1 moved by 0.2 is 0.30000000000000004 and not 0.3
- [ ] Typed polar points (`50<30`, `@40<60`) by the same arithmetic: `50<30` is 50 times the cosine as the machine has it, 43.30127018922194, a step above the stored number nearest the true 43.3012701892219323...
- [x] `delete` (`del`, `erase`) and the Delete key
- [x] `move`, `copy` and `delete` with nothing selected ask what to act on first
- [ ] Undo and redo for everything; until then a `delete`, `move` or `copy` cannot be taken back, nor a `trim`, `extend`, `offset`, `fillet`, `chamfer` or `break` once its command has ended
- [ ] Undo for `array`, `join` and `explode`, which have none of their own: the copies of an array have to be selected and deleted (the report names them), and `join` and `explode` are taken back only by each other
- [ ] `rotate`, `mirror` and `scale` of the selection
- [ ] Several copies in one run of `copy`; move or copy by a typed displacement with no base point
- [ ] A selection box that stays put on the drawing when the view is zoomed or panned while it is dragged
- [x] `trim`: the selection is the boundaries (asked for first if there is none); each click or typed point cuts the piece under it off a line, an arc or a circle, back to the nearest boundary on each side
- [x] `extend`: the same boundaries; each click or typed point near an end carries a line or an arc on to the first boundary it meets
- [x] A boundary that crosses twice, a line that only touches, ends already on a boundary, lines in one line and arcs on one circle; the sides of polylines as boundaries
- [x] The new end of a line is the meeting point to the last bit, the one an `int` snap gives; round crossings come out round at any slope; an arc stores its two ends beside its angles, so its new end is that point to the last bit too
- [x] What cannot be done (nothing to meet, nothing crossing, one touching point on a circle, a polyline) is refused with the reason and changes nothing
- [x] The piece a click would cut off is marked and the piece it would add is dashed before the click; `undo` inside `trim` and `extend`
- [ ] Trim and extend polylines
- [ ] Extend to where a boundary would be if carried on; trim or extend several objects with one fence or box
- [x] `offset`: a distance, then for each copy an object and the side of it; lines, arcs, circles and polylines with arc sides; `t` for a copy through a point, which takes snaps
- [x] A polyline's copy stays joined up: sharp corners stay sharp, smooth joins stay smooth, and a corner whose sides no longer meet is rounded about the corner
- [x] Sides of a polyline that close up are left out in the order they close, and named; a copy that would come nearer the original than the distance, cross itself or be on the wrong side is refused, not returned
- [x] Refused with the reason, changing nothing: a circle or arc inward by its radius or more, an outline of which nothing is left, an outline that pinches shut, a point on the object, a copy through a centre
- [x] The object picked is marked and the copy a click would make is dashed before the click; `undo` inside `offset`
- [ ] Offset of an outline that comes apart into several outlines, or cuts a hole off from itself (refused now)
- [ ] A limit at which a very sharp corner of an offset is cut off; rounded corners by choice
- [ ] Offset to both sides at once; a distance given by two points; erasing the original
- [x] `fillet`: a radius, then two objects at a time; two lines, a line and an arc, two arcs, or two sides of one polyline that share a corner. Both are cut back or carried on to end where the arc touches them
- [x] `chamfer`: two distances, or `a`, a distance and an angle, then two lines or two straight sides of a polyline at a time
- [x] The piece of each object that stays is the one pointed at, where the object runs on past the corner; a radius of 0, or distances of 0 and 0, ends both on the corner and adds nothing
- [x] The touching points come out round between round numbers, and are stored once: the object and the arc end on the same point to the last bit
- [x] In a polyline the arc or the cut becomes a side; every arc that rounds a square corner has the same bulge; a side can be used up to its far end
- [x] Refused with the reason, changing nothing: parallel lines, a radius or a distance that does not fit, a line that only touches an arc, sides that join smoothly, a circle, one object twice, sides that share no corner, an arc for `chamfer`, an angle that never reaches
- [x] Both objects are marked and the arc or line a click would make is dashed before the click; `undo` inside `fillet` and `chamfer`
- [ ] Fillet of a line and an arc, or two arcs, that do not meet; of a circle, which stays whole
- [ ] Fillet or chamfer of a polyline with another object, joining them; of every corner of a polyline at once; across a side of a polyline, to change a corner that is already rounded
- [ ] Fillet and chamfer that leave the two objects as they are and only add the arc or the line
- [x] `break`: the object, a point, then Enter to cut a line or an arc in two there, or a second point to take the piece between out of a line, an arc or a circle (counterclockwise from the first point to the second)
- [x] A break point takes snaps; a point on the object becomes the new end as it stands, a point off it stands for the nearest point of the object, and the report says which; the pieces of an arc keep its centre and radius
- [x] `join`: the selection becomes one object. Lines in one line make one line, arcs of one circle one arc, and lines, arcs and open polylines that meet end to end one polyline, closed if it comes back to its start; drawn in any order and either way round
- [x] Ends are joined only where they are the same point to the last bit, and no end is moved; a line or an arc broken anywhere and joined again is what it was
- [x] `explode`: each selected polyline becomes its sides, lines and arcs between the very vertices it had; an arc about a centre of nine decimals or fewer gets that centre and radius back
- [x] Refused with the reason, changing nothing: ends that do not touch (the two nearest named, with the gap), pieces that overlap (with the stretch), an end on the middle of another object, more than two ends on a point, a circle or closed polyline in a join, a break at an end or of the whole object, a circle broken at one point, a polyline given to `break`, nothing but single pieces given to `explode`
- [x] The object picked for `break` is marked, and then the piece a second click would take out; `undo` inside `break`; what `join` and `explode` make stays selected, so each undoes the other
- [ ] Break of a polyline in place; join with a distance within which a gap is closed; join of several runs into several objects in one go
- [ ] Explode and join that keep the centre and radius of an arc to the last bit when they are not round numbers (a polyline stores only the ends and the bulge of an arc side)
- [x] `array r`: copies of the selection in rows and columns, by the number of each and the distance from row to row and from column to column, negative for down and left
- [x] `array p`: copies round a centre, by the centre (which takes snaps), how many in all and the angle they fill, negative for clockwise; turned as they go, or left standing with one point of them carried round
- [x] All the way round the last copy is one step short of the original, not on top of it; through less than 360 degrees the last is at the far end of the angle
- [x] Every coordinate of a copy is the stored number nearest the true one, worked out from the numbers as `list` shows them: exact spacings in decimal, and bolt circles with 25, 50 and 0 exact and the rest right to the last digit
- [x] Refused with the reason, changing nothing: fewer than 2 round a centre, one row of one column, a count that is no whole number, a distance or angle of zero, more than 360 degrees, more than 10000 new objects, a circle turned about its own centre, a point to carry by that is the centre
- [x] The copies that would be carried round unturned are dashed before the click that carries them
- [ ] The whole array shown dashed before its last number is given
- [ ] Rows and columns at an angle; spacings given by two points; an array along a path
- [ ] A closed outline turned onto itself (a square about its own middle by quarter turns) refused like a circle about the centre; its copies now lie on it unnoticed

## 5. Layers

- [ ] Layers with name and colour; current layer
- [ ] Layer on/off and lock
- [ ] Line types (dashed, centre line) and line widths

## 6. Dimensions and text

- [ ] Stroke font for text inside the drawing
- [ ] `text`
- [ ] Linear and aligned dimensions
- [ ] Radius, diameter and angle dimensions
- [ ] Dimension style (text height, arrow size, decimals)

## 7. Measuring

- [x] `list`: click an object, or type `last` or a point on it; stays on for the next one
- [x] Line: ends, length, angle, delta. Circle: centre, radius, diameter, circumference, area. Arc: centre, radius, start and end angles, angle turned, length, ends
- [x] Polyline: each vertex and the side leaving it (an arc side with centre, radius, angles, length, bulge), total length, area if closed
- [x] Stored numbers printed in full, worked-out ones to 9 decimals
- [x] A click on empty space says `Nothing there.`; the object under the mouse and the one listed are marked
- [x] An outline that crosses or touches itself is reported instead of given an area
- [ ] `list` using the selection: every selected object listed at once, so a window or `select all` can be read back
- [ ] `list` with a typed point taking the nearest object at any zoom, as `select` does (it reaches 8 pixels now)
- [ ] `dist`: distance, angle and delta between two points
- [ ] `area` of a region picked by points, or of several objects together

## 8. Files

- [ ] Save and open DXF
- [ ] Ask before quitting with unsaved changes
- [ ] PDF output to scale
