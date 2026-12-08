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
- [x] Script mode: `--script FILE [--shot OUT.png]`, mouse stand-ins (`!click` ...), exit status 1 on a refused line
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
- [ ] Direct distance entry: type a length, direction from the mouse
- [ ] Ortho mode (lines locked to horizontal and vertical)
- [ ] Polyline arc side by end point and radius
- [ ] Polyline arc side by centre and end point
- [ ] Point entity

## 3. Snapping

- [ ] Grid snap
- [ ] Endpoint, midpoint, centre
- [ ] Intersection
- [ ] Perpendicular, tangent, nearest
- [ ] Marker showing which snap will be used; turning snaps on and off

## 4. Selecting and editing

- [ ] Select entities for editing: by a click (found the way `list` finds them), by window
- [ ] `erase`
- [ ] Undo and redo for everything
- [ ] `move`, `copy`, `rotate`, `mirror`, `scale`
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
- [ ] `list` several objects at once: picked one after another, by window, or all
- [ ] `dist`: distance, angle and delta between two points
- [ ] `area` of a region picked by points, or of several objects together

## 8. Files

- [ ] Save and open DXF
- [ ] Ask before quitting with unsaved changes
- [ ] PDF output to scale
