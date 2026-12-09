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
- [x] Intersection of lines, arcs, circles and polyline sides, a line that only touches a circle included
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
- [x] A second point typed as a distance (`@150,0`, `@40<30`) moves every coordinate by exactly that; a base point put on a snapped point lands on it to the last bit
- [x] `delete` (`del`, `erase`) and the Delete key
- [x] `move`, `copy` and `delete` with nothing selected ask what to act on first
- [ ] Undo and redo for everything; until then a `delete`, `move` or `copy` cannot be taken back
- [ ] `rotate`, `mirror` and `scale` of the selection
- [ ] Several copies in one run of `copy`; move or copy by a typed displacement with no base point
- [ ] A selection box that stays put on the drawing when the view is zoomed or panned while it is dragged
- [ ] Copies around a circle or in rows (bolt circles without typing each hole)
- [ ] `trim`, `extend`
- [ ] `offset`, `fillet`, `chamfer`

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
