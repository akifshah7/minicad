# Changelog

Newest first. Each entry names the commit that holds it. Work before the
first entry is in the git history (`git log`).

## 2026-12-09: the layers round wrapped up

The round is the seven entries below this one: layers (`20b454b`), line
types (`e9c714c`), properties (`b478885`), line type scale (`f94fd00`),
lineweights (`0b649dd`), layer housekeeping (`6c8f0e8`) and match
(`150b73e`). No code is changed here.

### Checked

- The whole suite, run again at the end: 535 unit tests and 46
  real-window tests pass, and the build gives no warning. Nothing failed,
  so nothing was fixed. Each of the 41 scripts in `examples/` is played
  by a test (40 by the window tests, `picking.cmd` by a unit test), and
  each of the 11 `tests/drive_*.sh` is run by a window test.
- `FEATURES.md` against what the round built: all of it was ticked
  already, so no box changed.

### Changed

- `match` stays as it is: it copies what the object has, so `bylayer` is
  copied as `bylayer` and not as the look it comes to. That was a choice
  of the entry below and is now decided.
- The heading of the entry below named no commit; it is in `150b73e`.

### Not done, now listed in `FEATURES.md`

- `match` takes its objects one at a time: no window, no crossing box,
  and not what is selected. This was listed already.
- `match` from an object on a locked layer puts the object changed on
  that layer, locked, where `properties layer` and `layer put` refuse a
  locked layer. It is built, tested and said in the report, and is newly
  listed as open, to be left so, refused, or done without the layer.

## 2026-12-09: match properties (`150b73e`)

### Added

- `match` (`ma`; `matchprop` is read too): makes objects like another
  one. The first object pointed at is the one to copy from, and each one
  pointed at after it, by a click or by a typed point, is put on its
  layer and given what it has of its own: colour, line type, lineweight
  and line type scale. Enter ends, and `undo` puts the last one back.
- `only` and one or more of `layer`, `color`, `type`, `lineweight` and
  `scale` copies those alone (`match 16,56 only color type 100,-20`);
  `all` copies everything again. `only` typed alone asks for the names
  until Enter. Every `match` starts by copying everything.
- What is copied is what the object has, so `bylayer` is copied as
  `bylayer`; where the object changed is on another layer than the one
  copied from, the report says what that comes to (`line type bylayer
  (continuous on DIMS)`).
- The object copied from can be on a locked layer. An object on a locked
  layer cannot be changed: it is refused, and the command goes on asking.
- Copied from an object on a locked layer, the layer goes with the rest,
  and the object changed is on the locked layer and locked afterwards;
  the report says so when the source is picked and when it happens.
  `properties layer` and `layer put` still refuse a locked layer.
- While `match` asks, the object copied from is marked, and so is the
  object a click would change.
- `examples/match.cmd`, run after `examples/layers.cmd` and
  `examples/properties.cmd`, with the picture `docs/match.png`: the two
  centre lines made like the red line of the hatching, a dimension line
  given its colour and line type only, the locked outline refused (it
  ends with exit status 1 on purpose), and a match from the locked bore
  undone.

### Changed

- `help` names `match (ma)`. To make room, `break` is on its second line
  and the second and third lines have one space between commands.
- Nothing is changed in how a wrong word is treated by the commands that
  draw and edit: `line 0,0 10,0 10,10 nowhere` says that `nowhere` is not
  a point, asks for the next point again and keeps both sides. That is
  now written down as decided, with a test of its own, and is no longer
  listed as something to come.
- The heading of the entry below named no commit; it is in `6c8f0e8`.

### Inside

- `src/commands/matching.rs`: `Matching`, `Which`, and `Commands`'
  `match_word`, `match_click`, `match_enter`. `Cmd::MatchProp`,
  `Active::Match`.
- `Prop::named`, which `properties` and `match` both read names with.
- `tests/drive_match.sh`.
- 535 unit tests and 46 real-window tests, up from 526 and 44.

## 2026-12-09: layer housekeeping, and refused lines that change nothing (`6c8f0e8`)

### Fixed

- **A refused `layer new` line no longer makes the layer.** `layer new OLD
  red 2` made OLD, red and 0.25 mm, and then refused the 2. Now a line of
  `layer`, `properties` or `ltscale` changes nothing unless every word of
  it is taken: a wrong word anywhere along it, or a word left over at its
  end that is not another command, and the layers, the current layer, the
  layer and the properties of every object, the line type scale and the
  selection are put back as they were before the line. The complaint ends
  with `The line is refused as a whole: no layer OLD was made.` or
  `... nothing was changed.` A line that had changed nothing before its
  mistake is refused in the words it was.
- This reaches further than `layer new`: `layer set B extra`, `layer
  rename B Q extra`, `properties color red extra` and `ltscale 2 extra`
  used to do their work and then complain of `extra`; `layer set A layer
  off NOPE` used to change the current layer. None of them changes
  anything now.
- **Scripts that relied on the layer being made are affected.** After a
  refused `layer new`, later lines that name the layer are refused too,
  since there is no such layer. `examples/lineweight-refused.cmd` showed
  the old behaviour and is changed: it makes no layer OLD, and its
  refusals are on lines 12, 16, 17, 18, 19, 22, 29, 30 and 31.
- Commands that draw or edit are as they were: `line 0,0 10,0 nowhere`
  draws the line and then refuses `nowhere`.

### Added

- `layer delete NAME OTHER`: what is on NAME goes on OTHER, and NAME is
  deleted. The objects are drawn as OTHER draws them, except for what
  they have of their own. `layer delete NAME` alone still deletes an
  empty layer and refuses one with objects, now saying what to type.
  Refused: layer `0`, the current layer, the layer itself or a locked
  layer as OTHER, a name that is no layer's, and a locked layer that has
  objects.
- `layer set` takes a point on an object in place of a name (`layer set
  150,60`), and typed alone it takes a click on an object: the layer of
  that object becomes the current one. The object under the mouse is
  marked while it asks; it can be on a locked layer, and is not selected.
- Three buttons at the foot of the layer panel: **Rename**, **Delete** and
  **Set by object**. Each leaves `layer` asking which layer, and a click
  anywhere in a row answers. For a layer with objects Delete asks where
  they go, and a click on a second row says. The button is lit while its
  question stands; a second click on it takes the question back.
- While any option of `layer` asks for the name of a layer, a click in a
  row of the panel is that name (`layer off`, then a row). With nothing
  asked, a click on a row does what it did.
- `examples/layers-housekeeping.cmd`, run after `examples/layers.cmd`,
  with the picture `docs/layers-housekeeping.png`: CONSTR renamed, HATCH
  deleted into HIDDEN, the current layer taken from two objects, and
  fourteen refusals (it ends with exit status 1 on purpose).

### Changed

- `layer rename` says what became of the objects (`Layer CONSTR is now
  called CONSTRUCTION; its 3 objects stay on it.`), and that a layer is
  called so already when it is.
- The prompts of `layer set`, `layer rename` and `layer delete` say that a
  row of the panel, and for `set` an object, can be clicked.
- The layer panel has one row fewer for layers, 19 in the default window,
  to make room for the buttons. In a window so low that the properties
  panel would leave it fewer than three rows, the layer panel has the
  whole column; that is now below 442 pixels high, where it was 420.
- The pictures with the layer panel in them are redrawn for its buttons:
  `docs/layers.png`, `docs/layers-thin.png`, `docs/layers-far.png`,
  `docs/layers-close.png`, `docs/ltscale-2.png`, `docs/ltscale-own.png`
  and `docs/properties.png`. Their drawing areas are unchanged.
- The heading of the entry below named no commit; it is in `0b649dd`.

### Inside

- `Drawing::filing` and `refile`, and `Filing`: how the objects are filed
  and drawn, apart from their shapes, to compare and to put back.
- `Commands::kept`, `keep` and `put_back`; `submit` keeps, and puts back
  on a refused word or a word too many; `start` ends the keeping when a
  command that draws or edits takes over. `Commands::next_word`.
- `layers::Ask::Into`, `Commands::layer_delete_into`, `layer_of_object`,
  `layer_button`, `layer_button_lit`; `LayerButton`; `App::layer_buttons`.
- `tests/drive_layer_buttons.sh`.
- 526 unit tests and 44 real-window tests, up from 517 and 42.

## 2026-12-09: lineweights (`0b649dd`)

### Changed

- The width of a layer's lines, and of an object that has its own, is a
  lineweight in millimetres and no longer a number of pixels from 1 to 8.
  It is one of 0.13 0.15 0.18 0.20 0.25 0.30 0.35 0.40 0.50 0.53 0.60
  0.70 0.80 0.90 1.00 1.06 1.20 1.40 1.58 2.00 2.11, typed with or
  without `mm` after it (`0.5`, `0.50`, `.5mm`).
- **Scripts that give a width in pixels are refused.** A whole number from
  1 to 8 with no decimal point and no `mm` is taken for a width in pixels
  wherever a lineweight is wanted, and refused with the list, even 1 and
  2, which are on it. One and two millimetres are typed `1.0` or `1mm`,
  `2.0` or `2mm`. `layer new NAME COLOR 2` makes the layer, at 0.25 mm,
  and then refuses the 2, so such a script ends with exit status 1 and the
  number of each line to change. A number that is not on the list, such
  as 2.5 or 0.45, is refused too.
- `layer lineweight` (`lw`) and `properties lineweight` are the names of
  the options; `width` and `w` are still read as the same.
- A new layer and layer `0` are 0.25 mm, which is drawn one pixel wide as
  they were.
- A line is drawn 4 pixels wide for each millimetre of its lineweight, at
  any zoom, and never under one pixel: 0.25 mm is one pixel, 0.5 two, 1.0
  four, 2.11 a little over eight. Weights up to 0.25 mm all look the same.
- Listings give the lineweight where they gave the width: `OUTLINE: white,
  0.50 mm, continuous, ...`, `Layer A made: red, 0.25 mm, continuous.`,
  `lineweight: bylayer (0.25 mm)`, `with its own lineweight 0.50 mm`. The
  row of the properties panel is `Weight`, and its arrowheads go through
  `bylayer` and the list from lightest to heaviest.
- `examples/layers.cmd` gives its layers lineweights: the outline 0.5 mm,
  hidden edges, centre lines and hatching 0.25, construction lines and
  dimensions 0.18. The plate in its picture is drawn as it was.
  `examples/properties-refused.cmd` refuses a lineweight off the list and
  a width in pixels where it refused widths outside 1 to 8.
- `help` names `lwt`, and shows `break` without its short name `br`, which
  still works.
- The entry for `list` at the foot of this file named a commit, `7a27ad1`,
  that is not in this repository. That work is in `766bc56`, and the
  heading now says so.
- The pictures with the properties panel in them are redrawn for its row
  `Weight`: `docs/layers.png`, `docs/layers-far.png`,
  `docs/layers-close.png`, `docs/ltscale-2.png`, `docs/ltscale-own.png`
  and `docs/properties.png`.
- The heading of the entry below named no commit; it is in `f94fd00`.

### Added

- `lwdisplay` (`lwt`) `on` or `off`: off, every line is drawn one pixel
  wide whatever its lineweight is; on, as wide as it says. It is on in a
  new window, the status bar says `lwdisplay off` while it is off, and it
  is a setting: typed while another command runs, that command carries on.
  The layers and objects keep their lineweights, and the samples in the
  layer panel and the properties panel show them either way.
- `examples/lwdisplay.cmd` (the plate with every line thin, with the
  picture `docs/layers-thin.png`) and `examples/lineweight-refused.cmd`
  (widths in pixels and lineweights off the list; it ends with exit status
  1 on purpose). Both are run after `examples/layers.cmd`.

### Inside

- `src/lineweight.rs`: `Lineweight`, in hundredths of a millimetre;
  `named` reads a word and says why not (`Fault`); `pixels`; `complaint`.
- `Layer::weight`, `Own::weight`, `Look::weight`, `Prop::Weight`,
  `Summary::weight` and `look_weight` replace the fields called `width`.
- `Commands::lineweights` and `Commands::drawn_width`, which is what the
  renderer and `list` ask for the width of a line in pixels.
- `Cmd::LwDisplay`, `Active::LwDisplay`.
- 517 unit tests and 42 real-window tests, up from 509 and 40.

## 2026-12-09: line type scale (`f94fd00`)

### Changed

- The dashes of a line type are measured in drawing units, not in pixels
  on the screen. An object has the same dashes at any zoom, as many of
  them and at the same places along it; zooming makes them longer or
  shorter on the screen with the object. They used to stay the same size
  on the screen and slide along the object as the zoom changed.
- At a scale of 1 a hidden line has dashes of 6 units and gaps of 3, a
  centre line long dashes of 15 and short dashes and gaps of 3. With the
  200 unit plate of `examples/layers.cmd` filling the default window that
  is nearly twice the size the pixel pattern gave: the counterbore has 24
  dashes where it had 43.
- Seen from so far off that its shortest dash or gap would be under 2
  pixels, an object is drawn unbroken. At a scale of 1 that is below about
  0.67 pixels a unit; on the plate, between 0.64 and 0.70 for the long
  objects and 1.3 for the crosses on the holes. It used to keep its dashes
  at any distance. From close to, one dash or one gap can fill the window.
- A wide line no longer has a longer pattern. Its gaps have to be half its
  width on the screen before it is drawn in dashes.
- A short object still gets a smaller pattern before it is drawn whole,
  now by its length in the drawing: at a scale of 1 a hidden line down to
  5 units and a centre line down to 7, where it was 10 and 14 pixels.
- The properties panel has a fifth row and takes 138 rows from the layer
  panel, not 116: at 1280 by 800 the layer panel has room for 20 layers
  where it had 21. `properties` typed alone lists five things, and the
  heading of that list is the first line to scroll out of the six rows of
  the command panel.
- `help` names `ltscale`. To keep its line within the window, `snapshot`
  is shown by its short name `shot`.
- `docs/layers.png`, `docs/layers-far.png`, `docs/layers-close.png` and
  `docs/properties.png` are redrawn.
- The heading of the entry below named no commit; it is in `b478885`.

### Added

- `ltscale` (`lts`): the line type scale of the drawing, by which every
  pattern is multiplied. `ltscale 2` makes dashes and gaps twice as long.
  It is 1 in a new drawing, and the status bar shows it while it is not.
  Typed alone it says what it is and asks. It is a setting: typed while
  another command runs, that command carries on.
- `properties scale` and a number: a line type scale of their own for the
  selected objects, on top of the drawing's, so the two multiply.
  `properties scale 1` gives it up. The properties panel has a `Scale`
  row; its arrowheads double and halve the scale, and a click on the
  value asks for it. A copy, an array, an offset and the other edits take
  the scale along with the rest of what an object has of its own.
- Refused, with nothing changed: a scale of 0, a negative one, one below
  0.000001 or above 1000000, and a word, by `ltscale` and by `properties
  scale`; `bylayer` as the scale of an object, since no layer has one.
- `list` adds a line for an object with a broken line type: how many
  dashes it has, how long they and the gaps are, and the zoom below which
  it is drawn unbroken, or that it is too short for its dashes.
  `line type hidden at scale 1: 15 dashes of 5.87, gaps of 2.93; drawn
  unbroken when zoomed out below 0.681 px/unit`
- `examples/ltscale.cmd` (the plate at a scale of 2, with the picture
  `docs/ltscale-2.png`), `examples/ltscale-own.cmd` (run after it: the
  groove at half the scale of its own, `docs/ltscale-own.png`) and
  `examples/ltscale-refused.cmd` (what is refused; it ends with exit
  status 1 on purpose). All are run after `examples/layers.cmd`.

### Inside

- `LineType::pattern` is in drawing units. `fit` takes a length in units
  of the pattern and knows nothing of pixels or widths; `on_screen`
  scales its dashes by the line type scale and the zoom and gives none
  below `least_on_screen`; `laid` is what `list` prints; `sample` is the
  fixed size the panels draw.
- `Drawing::ltscale`; `Own::scale`, `scaled`; `Look::scale` is the two
  multiplied; `Prop::Scale`, `Summary::scale`, `props::step_scale`.
- `Cmd::LtScale`, `Active::LtScale`; `Entity::comes_round`; `Dash::by`,
  `parts`, `shortest`.
- 509 unit tests and 40 real-window tests, up from 498 and 39.

## 2026-12-09: properties (`b478885`)

### Added

- An object can have a colour, a width and a line type of its own in place
  of its layer's. It keeps them whatever its layer has and on whichever
  layer it is put, until `bylayer` gives them back.
- `properties` (`pr`, `props`) acts on what is selected, and asks for the
  objects first when nothing is:
  - `layer NAME`: the selection goes on that layer.
  - `color`, `type`, `width` and a value: the selection's own. `bylayer`:
    the layer's again.
  - alone, or `list`: what the selection has of each of the four. `varies`
    where the objects differ, with how many have which; after `bylayer`,
    what the layers give when they all give the same.
- A properties panel under the layer panel: the layer, colour, line type
  and width of the selection. `varies` is in the dimmest text, `bylayer`
  brighter, a value that is the objects' own brightest. A patch of the
  colour, a line of the line type and a line of the width follow when
  everything selected is drawn with the same. Arrowheads before and after
  each value step through the choices, and a click on the value asks for
  it at the command line. Each click is the `properties` line it stands
  for.
- Refused, with the drawing and the selection left as they were: a locked
  layer as the layer to put things on; an object on a locked layer; a
  colour, a line type or a width that is none; a colour too dark to show.
- What is made from an object has what the object has of its own: a copy,
  the copies of an array, an offset, the piece beyond a trim or a break,
  the sides of an exploded polyline. The arc of a fillet or the line of a
  chamfer has what its two objects both have the same.
- `list` names what an object has of its own:
  `object 23 of 37, on layer HIDDEN, with its own color red: line ...`
- `examples/properties.cmd` (three lines of the plate's hatching put on
  HIDDEN, one of them made red, all six selected at the end, with the
  picture `docs/properties.png`) and `examples/properties-refused.cmd`
  (what is refused; it ends with exit status 1 on purpose). Both are run
  after `examples/layers.cmd`.

### Changed

- `layer put` onto a locked layer is refused: `Layer OUTLINE is locked, so
  nothing can be put on it. Unlock it first: layer unlock OUTLINE.` It
  used to put the objects there and let go of them. `properties layer` is
  the same thing and refuses the same.
- The layer panel gives up its last 116 rows to the properties panel, in
  a window high enough for both: at 1280 by 800 it has room for 21 layers
  where it had 26. `docs/layers.png`, `docs/layers-far.png` and
  `docs/layers-close.png` are redrawn with the properties panel in them.
- `help` names `properties`. To keep its lines within the window, `join`,
  `explode` and `array` are shown without their short names `j`, `xp` and
  `ar`, which still work, and the label `Set:` is gone from before
  `osnap snap ortho polar`.
- The wheel does nothing over the properties panel; it does not zoom the
  drawing from there.
- The heading of the entry below named no commit; it is in `e9c714c`. The
  commits of the two entries below were made as another author; they are
  now by the author of the rest, which changed their names: layers is
  `20b454b` where it was `6a4f462`.

### Inside

- `src/props.rs`: `Own`, `Look`, `Prop`, `Summary` (what a selection has
  in common, and how it is drawn), `choices` and `step`.
- `Drawing` has, beside `entities`, what each has of its own, kept in
  step as the layers' places are; `own`, `set_own`, `look`, `filed`,
  `add_filed`, `add_like`. The commands that add what they make from an
  object use `add_like`.
- `src/commands/props.rs`: `Active::Props`, `Edit::Properties`,
  `Commands::prop_click`. `Commands::put_selection` is what `layer put`
  did, shared. `Commands::chosen` is the selection as `tidy` leaves it.
- `Layout::props`; `App::prop_rows` and `prop_heading`. `render.rs` draws
  each object by `Drawing::look`, and the panel.

### Checked

- The whole suite: 498 unit tests and 39 window tests pass, among them
  `tests/drive_props.sh`, which clicks through the properties panel in
  the real window.

### Not done, now listed in `FEATURES.md`

- The properties panel is shown only with the layer panel: in a drawing
  with no layer besides `0`, type the command or `layer panel on`.
- A selected object is drawn in the colour of the selection, so a new
  colour shows in the panel at once and in the drawing when the object is
  let go of.
- Properties cannot be copied from one object to another, and objects
  cannot be selected by what they have. Nothing here can be undone but by
  doing the opposite.

### Documents

- `README.md` has a section on properties with the picture, `DESIGN.md`
  the decisions behind them and the known limits, `FEATURES.md` the items
  above.

## 2026-12-09: line types (`e9c714c`)

### Added

- A layer has a line type: `continuous`, `hidden` (dashes twice as long as
  the gaps between them) or `center` (a long dash and a short one in
  turn). Every line, arc, circle and polyline on the layer is drawn that
  way. `solid`, `dashed` and `centre` are read as the same three.
- `layer type NAME TYPE` (also `linetype`, `lt`, `t`) sets it, and a
  fourth word after `layer new NAME COLOR WIDTH` gives it to a new layer.
  A name that is no line type is refused, the layer keeps the type it has
  and the question is asked again:
  `"dotted" is not a line type. Type one of continuous, hidden, center.`
- The pattern is measured in pixels on the screen: 12 and 6 for a hidden
  line, 30, 6, 6, 6 for a centre line, a quarter more for each pixel of
  width over one. It is the same size at any zoom, from the whole drawing
  as a speck to a million pixels a unit.
- The pattern is fitted to each object. A line or an arc begins and ends
  with a whole dash. A circle or a closed polyline takes whole rounds and
  closes without a seam. A polyline has one pattern from end to end, which
  runs on through its corners and round its arc sides, whichever way they
  turn.
- A short object gets a smaller pattern, down to gaps of 2 pixels: a
  hidden line keeps two dashes down to 10 pixels on the screen, a centre
  line its long, short, long down to 14. Shorter than that it is drawn
  whole.
- The sample line of each layer in the panel is drawn in its line type,
  and selected and marked objects keep their dashes.
- `examples/layers-far.cmd` and `examples/layers-close.cmd`, each run after
  `examples/layers.cmd`: the plate at a third of the size and 18 times
  closer, with the pictures `docs/layers-far.png` and
  `docs/layers-close.png`.

### Changed

- `layer` alone and `layer list` name the line type of each layer after
  its width, and so does the report of a new layer:
  `Layer DIMS made: green, width 1, continuous.`
- `layer new` with a name alone asks for the line type after the colour
  and the width; Enter keeps continuous. With the name, the colour and the
  width on one line it ends there, as before.
- `examples/layers.cmd`: CENTRE is made `centre` and HIDDEN `hidden`, and
  the groove is one polyline with a round end, where it was three lines,
  so that its dashes run on round the end. The last line of the hatching
  stops at that end. The plate has 37 objects, where it had 39, 2 of them
  on HIDDEN; `docs/layers.png` is redrawn. The object numbers that
  `examples/layers-locked.cmd` refuses are as they were.
- The heading of the entry below named no commit; it is in `20b454b`.

### Fixed

- Round the start of a dashed arc, the part of its rounded end that lies
  before the start took its dash or gap from most of a turn further on,
  so it could be drawn where the arc began with a gap. On the rubber
  band, one pixel wide, that was a pixel at most; a pattern that has to
  meet the side before it could not have it.

### Inside

- `src/linetype.rs`: `LineType`, its names and patterns, and `fit`, which
  gives the dashes for an object of a length on the screen, open or
  closed.
- `canvas::Dash` is a pattern of up to two dashes and two gaps with the
  place in it where a stroke begins (`phase`) and whether it is laid from
  the far end (`back`); `Dash::even` is what `Dash { on, off }` was.
  `Canvas::line` and `Canvas::arc` draw any such pattern.
- `render.rs`: `draw_entity` takes how the outline is broken (not, evenly
  for the rubber band, or as a line type breaks a line of a width) and
  gives each side of a polyline the pattern where the side before left
  it.
- `Layer::line_type`; `Op::Type` and `Ask::Type` in `commands/layers.rs`.

### Checked

- The whole suite: 478 unit tests and 36 window tests pass. The new ones
  count dashes and gaps pixel by pixel in the drawn picture, at zooms from
  0.004 to a million pixels a unit; walk polylines with sharp corners and
  with arc sides that turn either way against the one pattern fitted to
  their length; and, in the real window, measure the same centre line and
  the same groove in the plate from far off and from close to.
- Taking out the line that hands each side of a polyline the place the
  pattern has reached, or the one that lays it from the far end of an arc
  that turns right, makes two of those tests fail.

### Not done, now listed in `FEATURES.md`

- More line types, a line type for one object, a scale for the pattern,
  and a pattern in millimetres for printing.
- A corner of a dashed polyline can fall in a gap: that is what one
  pattern running on round the corners means.
- The dashes slide along an object while the zoom changes, since they are
  measured on the screen. Panning does not move them.

### Documents

- `README.md` has line types in its section on layers, with the two
  pictures; `DESIGN.md` the decisions behind them and the known limits;
  `FEATURES.md` the items above.

## 2026-12-09: layers (`20b454b`)

### Added

- Every object is on a layer. A layer has a name (up to 16 letters, digits,
  `-`, `_` and `.`), a colour (white, red, yellow, green, cyan, blue,
  magenta, orange, gray, or `#rrggbb`), a line width of 1 to 8 pixels, and
  is on or off, frozen or thawed, locked or unlocked. A drawing starts with
  layer `0`, white and 1 wide.
- `layer` (`la`) takes one option and what it needs, then ends:
  - `new NAME [COLOR [WIDTH]]`; with the name alone the colour and the
    width are asked for, and Enter keeps white and 1.
  - `set NAME`: the current layer, which new shapes land on.
  - `color NAME COLOR`, `width NAME N`, `rename OLD NEW`, `delete NAME`
    (an empty layer, not `0`, not the current one).
  - `on`, `off`, `freeze`, `thaw`, `lock`, `unlock` and a name, or `*` for
    every layer (for `off` and `freeze`, every layer but the current one).
  - `put NAME`: what is selected goes on that layer.
  - `panel on`, `off` or `auto`.
  - alone, or `list`: every layer with its colour, width, state and number
    of objects.
- Objects are drawn in the colour and width of their layer. A layer that
  is off or frozen is not drawn, cannot be pointed at by a click, a box or
  a typed point, and gives no snaps. Off, it is still counted by
  `select all` (which says how many of what it took cannot be seen) and
  `zoom extents`; frozen, by neither.
- A locked layer is drawn and gives every snap, and `list` reads it.
  Nothing on it is selected or changed: a click or a typed point on one of
  its objects, in `select`, `move`, `copy`, `delete`, `trim`, `extend`,
  `offset`, `fillet`, `chamfer`, `break`, `join`, `explode` and `array`,
  is refused with `Object 5 (circle) is on layer OUTLINE, which is locked:
  it can be seen and snapped to, but not selected or changed. To change
  it, type layer unlock OUTLINE first.` A window or crossing box and
  `select all` leave such objects out and say how many. Locking or
  freezing a layer drops what was selected on it.
- New shapes land on the current layer, which cannot be turned off or
  frozen. A copy, the copies of an array, an offset, the piece beyond a
  trim or a break and the sides of an exploded polyline are on the layer
  of the object they come from; a joined object on that of its first
  piece; the arc of a fillet or the line of a chamfer on the layer its two
  objects share, or else on the current one.
- A layer panel at the right of the drawing area, shown when the drawing
  has a layer besides `0`: for each layer an arrowhead if it is the
  current one, a line in its colour and width, its name, a lamp (lit: on),
  a snowflake (lit: frozen) and a padlock (shut and lit: locked). A click
  on the name makes the layer current and a click on a mark switches it;
  the command line shows the `layer` line each click stands for. The
  wheel over the panel scrolls it when there are more layers than rows.
- With a layer besides `0` in the drawing, the status bar names the
  current layer and `list` names the layer of the object
  (`object 5 of 39, on layer OUTLINE, which is locked: circle ...`).
- `examples/layers.cmd` (a plate on six layers, one off, one frozen, one
  locked, with the picture `docs/layers.png`) and
  `examples/layers-locked.cmd` (what the locked layer refuses and what it
  still allows; it ends with exit status 1 on purpose).

### Changed

- A drawing that has only layer `0` is drawn, listed and scripted as
  before: no panel, no layer in the status bar or in `list`. The examples
  and pictures that were there are unchanged.
- An object that is selected or marked is drawn one pixel wider than its
  layer draws it. On a layer 1 wide that is the 2 pixels it always was.
- `select last` and `list last` take the last object that can be seen.
- `help` names `layer`. To keep its lines within the window, `osnap` and
  `quit` are shown without their short names `os` and `q`, which still
  work.
- The headings of the five entries below named no commit; they are in
  `e90b0f4`.

### Inside

- `src/layer.rs`: `Layer`, the named colours, `parse_color`, `color_name`,
  `too_dark`, `name_fault`.
- `Drawing` has `layers`, `current` and, beside `entities`, the layer of
  each entity. `add`, `add_on`, `pop` and `remove_all` are now the only
  ways the commands change how many entities there are; `layer_of`,
  `seen`, `open`, `put_on`, `remove_layer`, `last_seen`. `Drawing::of`
  takes the place of `Drawing { entities }`.
- `Drawing::pick`, `select::nearest`, `select::in_box`, `snap::find` and
  `snap::nearest_of` pass over what is not seen; `pick` and `nearest` put
  a locked object after an unlocked one; `select::locked_in_box`.
  `Drawing::bounds` leaves out frozen layers.
- `src/commands/layers.rs`: `Active::Layer` with `Ask` and `Op`,
  `Commands::barred` (the refusal for a locked object), `layer_click`,
  `panel_shown`. `Commands::tidy` also drops what is on a locked or
  frozen layer.
- `Layout::with_layers` and `Layout::layers`; `App::layer_rows`,
  `layer_heading` and the scrolling; `App::handle` settles the layout
  after every event. `render.rs` draws the panel.

### Checked

- The whole suite: 457 unit tests and 35 window tests pass, among them
  `tests/drive_layers.sh`, which clicks through the panel in the real
  window.

### Not done, now listed in `FEATURES.md`

- Line types. Hidden edges and centre lines differ from the outline by
  colour and width only.
- A locked object cannot be a boundary for `trim` or `extend`.
- `layer`, typed or clicked in the panel, ends the command that is
  running; the current layer cannot be changed between two points.
- The panel is not shown while layer `0` is the only one, cannot be made
  narrower, and cannot make, rename or recolour a layer.
- Locked layers are not drawn fainter; an object has no colour or width
  of its own; widths are pixels, not millimetres.

### Documents

- `README.md` has a section on layers, `DESIGN.md` the decisions behind
  them with the new known limits, and `FEATURES.md` the items above.

## 2026-12-09: arrays, and what turned up on the way (`e90b0f4`)

### Added

- `array` (`ar`) copies what is selected, and asks for a selection first
  if there is none.
  - `r`: rows and columns. The number of rows, the number of columns, the
    distance from each row to the next one up and from each column to the
    next one to the right (negative for down and left). A single row or
    column asks for one distance.
  - `p`: round a centre. The centre (a point, which takes snaps), how many
    in all counting the original, the angle they fill (Enter for 360,
    negative for clockwise), and `y` or `n` for whether the copies are
    turned (Enter for `y`). Not turned, the copies stand as the original
    does and one point of it is carried round: a point given, or with
    Enter the middle of the selection.
  - All the way round, the places are 360 over the count apart and the
    last is one step short of the first. Through less, the last is at the
    far end of the angle.
- Every coordinate of a copy is the stored number nearest the true one,
  worked out from the numbers as `list` shows them: columns 25.4 apart
  from 0.3 are at 25.7, 51.1 and 76.5, and six holes on a radius of 50
  about 0,0 are at 50,0, 25,43.30127018922193, -25,43.30127018922193,
  -50,0 and the two below.
- While `array` asks for the point that carries unturned copies, the
  copies a click would make are shown dashed.
- Refused with the reason, leaving the drawing as it was: fewer than 2
  round a centre, one row of one column, a count that is not a whole
  number, a distance or angle of zero, an angle of more than 360, more
  than 10000 new objects, an object whose copy would lie exactly on it
  (a circle about the centre it is turned round), a point to carry by
  that is the centre.
- `examples/array.cmd` (typed, with every copy listed),
  `examples/array-clicks.cmd` (with the mouse) with the picture
  `docs/array.png`, and `examples/array-refused.cmd` (ten refusals, with
  the drawing listed before and after; it ends with exit status 1 on
  purpose).

### Changed

- `help` names `array`. To keep its lines within the window, `snapshot`
  is shown without its short name `shot`, which still works, and the
  settings stand closer together.

### Inside

- `src/exact.rs`: `total` adds stored numbers as the decimals they are
  listed as and rounds once; `Fine` is a pair of stored numbers (about 32
  digits) with `listed`, `plus`, `minus`, `times` and `settled`; `sin_cos`
  gives the sine and cosine of a fraction of degrees as pairs.
- `src/array.rs`: `grid` and `round` return the copies or a `Why`, and
  change nothing themselves; `step` and `middle`.
- `Commands`: `Edit::Array`, `Active::Array` with `Arrayed` for what has
  been said so far; `carried` also gives the copies to come round a
  centre.

### Checked

- Arcs from the `arc` command keep their typed points, in all three
  forms. `arc 3.7,-11.3 17.19,23.61 -41.03,8.07` lists
  `from 3.7,-11.3 to -41.03,8.07`, and `arc -7.77,13.31 e 29.03,-4.49 31.7`
  lists `from -7.77,13.31 to 29.03,-4.49`. No code changed for this.
- The whole suite: 415 unit tests and 32 window tests pass.

### Not done, now listed in `FEATURES.md`

- `arc c` with an end point off the circle ends where the direction of
  that point meets the circle, not on the point, and does not say so. An
  arc given clockwise is listed from its last point to its first.
- Undo for `array`, `join` and `explode`. The copies of an array have to
  be selected and deleted; `join` and `explode` undo only each other.
- `move` and `copy` do not use the arithmetic of `exact.rs`: 0.1 moved by
  0.2 is 0.30000000000000004. Nor do typed polar points: `50<30` is at
  43.30127018922194,25, a step above the nearest stored number.
- Rows and columns at an angle, spacings by two points, an array along a
  path; the whole array shown before its last number is typed; a closed
  outline turned onto itself is not refused.

### Documents

- `README.md` has a section on arrays, `DESIGN.md` the decisions behind
  them and behind `exact.rs`, with the new known limits, and
  `FEATURES.md` the items above.

## 2026-12-09: break, join and explode (`e90b0f4`)

### Added

- `break` (`br`) cuts a line or an arc in two at a point, or takes the
  piece between two points out of a line, an arc or a circle. It asks for
  the object, the point, and a second point or Enter, then for the next
  object, until Enter.
  - The points take snaps. A point on the object becomes the new end as it
    stands; a point off it stands for the nearest point of the object, and
    the report gives both.
  - Of a circle, the piece counterclockwise from the first point to the
    second goes, and an arc is left.
  - The piece beyond a break is added at the end of the drawing. `undo`
    (`u`) puts back the object broken last.
- `join` (`j`) makes one object of the selection: one line of lines in one
  line, one arc of arcs of one circle, otherwise one polyline, closed if
  the pieces come back to where they started. Lines, arcs and open
  polylines, in any order and drawn either way round. Ends are joined only
  where they are the same point to the last digit, and none is moved.
- `explode` (`xp`) takes each selected polyline apart into lines and arcs
  between the vertices it had. An arc gets back a centre and radius of
  nine decimals or fewer exactly.
- What `join` and `explode` make stays selected, so each undoes the other.
- While `break` asks for its second point, the piece a click would take
  out is shown in blue.
- Refused with the reason, leaving the drawing as it was: for `join`, ends
  that do not touch (the nearest two and the gap between them are named),
  pieces that lie over each other (from where to where), an end on the
  middle of another object, more than two ends on one point, a circle or a
  closed polyline, fewer than two objects, pieces that close up and leave
  others over; for `break`, a point at an end, two points that take in the
  whole object, a circle with one point, the centre of a circle or arc, a
  polyline; for `explode`, a selection with no polyline in it.
- `examples/break.cmd`, `examples/join.cmd` and `examples/explode.cmd`
  (typed, with everything listed before and after),
  `examples/break-clicks.cmd` (all three with the mouse) with the picture
  `docs/break.png`, and `examples/break-refused.cmd` and
  `examples/join-refused.cmd` (eight and eleven refusals, with the drawing
  listed before and after; they end with exit status 1 on purpose).

### Changed

- `help` names `break`, `join` and `explode` on a second line of editing
  commands, together with the settings (now under `Set:`). To keep to six
  lines, `Enter/right-click ends, Esc cancels` moved to the last line, and
  `Esc lets go` and `Wheel zooms` are no longer in it; the README has both.
- While `break` asks for a point, the `cen` snap acts only when typed: a
  click on a circle would otherwise give its centre, which is no place to
  break it.
- Enter at the empty prompt does not repeat `join` or `explode`, as it
  does not repeat `delete`.

### Inside

- `src/split.rs`: `split` returns a `Change` (what the object becomes, the
  piece beyond, the piece taken out, the points given and the points used)
  or a `Why`, and changes nothing itself.
- `src/join.rs`: `join` returns the shape and the order of the pieces or a
  `Why`, with `explain` to put that into words; `explode` returns the
  sides of a polyline.
- `Commands`: `Active::Break`; `Edit::Join` and `Edit::Explode` beside
  `Edit::Delete`; `fit_undo` serves break too; `piece` also gives the
  piece a break would take out. `Modes::without`.
- `corner::bulge_on` is shared with `join.rs`.

## 2026-12-09: fillet and chamfer (`e90b0f4`)

### Added

- `fillet` (`f`) rounds the corner between two objects with an arc of a
  given radius that touches both, and cuts both back or carries them on to
  end where it touches. It asks for the radius, then for two objects at a
  time, until Enter.
  - Two lines; a line and an arc; two arcs; or two sides of one polyline
    that share a corner, where the arc becomes a side of the polyline.
  - Where an object runs on past the corner, the piece pointed at stays
    and the piece beyond the corner goes.
  - A radius of 0 ends both on the corner and adds nothing.
- `chamfer` (`cha`) cuts the corner off with a line: two distances, the
  first along the object pointed at first, or `a` and a distance and an
  angle. Lines and straight sides of a polyline; 0 and 0 is a sharp corner.
- The points where an arc touches come out round between round numbers (a
  line at y = 37 and an arc of radius 50 about 0,0: radius 15 touches at
  39,37 and 30,40), and the object and the arc store the same point.
- Typed, a point stands for each click, and the object nearest it is
  taken, so the same corners are made at any zoom. `undo` (`u`) takes back
  the corner made last.
- While it asks for the second object, the first and the one under the
  mouse are shown in blue and the arc or line a click would make is shown
  dashed.
- Refused with the reason, leaving the drawing as it was: parallel lines
  and whatever else never meets; a radius or a distance that reaches past
  the end of one of the two (it says how far along and how long); an arc
  with no room inside another; a line that only touches an arc, and sides
  of a polyline that join smoothly; a circle; the same object twice; sides
  of a polyline that share no corner, or a side with another object; an
  arc given to `chamfer`; an angle at which the cut never reaches.
- `examples/fillet.cmd` (typed, nine corners with round numbers, every
  object listed), `examples/fillet-clicks.cmd` (a plate and a cross with
  the mouse) with the picture `docs/fillet.png`, and
  `examples/fillet-refused.cmd` (ten refusals, with the drawing listed
  before and after; it ends with exit status 1 on purpose).

### Changed

- `help` names `fillet` and `chamfer` on the line of editing commands. To
  make room, `select (sel)` moved to the last line, which is about
  selecting, and `help (?)` is no longer listed in its own output.

### Inside

- `src/corner.rs`: `fit` returns a `Change` (what the objects become, the
  arc or line, the corner, the touching points, the centre, and for a
  polyline which sides) or a `Why`, and changes nothing itself; `explain`
  puts a `Why` into words for the objects it was asked about.
- `Commands`: `Active::Corner` holds the size being asked for or the
  `Cut`, the first object and what this run has changed; `corner_at`
  makes a corner, `corner_undo` takes one back; `piece` also gives the arc
  or line a click would make.
- `offset::beside` and `offset::nearest_on` are shared with `corner.rs`.

## 2026-12-09: offset, and arcs that keep their points (`e90b0f4`)

### Added

- `offset` (`o`) copies a line, an arc, a circle or a polyline a distance
  to one side of itself. It asks for the distance, then for each copy an
  object and the side of it, until Enter. The original is left alone; the
  copy is added at the end of the drawing.
  - A line moves square to itself; a circle or an arc keeps its centre and
    angles and changes its radius; a polyline has every side moved, arc
    sides included, and is joined up again at every corner.
  - `t` in place of the distance: each copy goes through a point, which
    takes object snaps (`offset t`, a click on a line, `cen`, a click on a
    hole: a centre line).
  - Typed, a point stands for each click: the object nearest the first
    point, however far, and the side the second point is on. The same
    copies are made at any zoom.
  - `undo` (`u`) takes back the copy made last.
  - While it asks for an object, the one under the mouse is shown in blue;
    once one is picked it stays blue and the copy a click would make is
    shown dashed, following the mouse from side to side.
- Each offset says what it made (`Object 15 (polyline) offset by 6: the new
  polyline is object 16.`), and for a polyline which sides closed up and
  how many corners were rounded.
- The awkward cases:
  - A circle or an arc offset inward by its radius or more is refused.
  - A side of a polyline that closes up (a corner cut off, a rounded
    corner, a tab) is left out and its neighbours are joined to each other.
    Sides go in the order they would close if the outline moved over little
    by little.
  - An outline of which nothing is left, or which would pinch shut and
    come apart into several, is refused with the reason and, for a pinch,
    the place.
  - A corner whose two sides, carried on, no longer meet is closed with an
    arc about the corner.
  - A point on the object names no side, and nothing goes through the
    centre of a circle: refused.
- Every copy of a polyline is checked before it is added: nowhere nearer
  the original than the distance, not crossing itself, on the side asked
  for, and with nothing left over of the sides it leaves out.
- `examples/offset.cmd` (typed, with round numbers that can be checked by
  hand, and listed), `examples/offset-clicks.cmd` (borders round a plate, a
  hole and a slot with the mouse) with the picture `docs/offset.png`, and
  `examples/offset-refused.cmd` (six refusals, with the drawing listed
  before and after; it ends with exit status 1 on purpose).

### Changed

- An arc drawn with `arc` ends on the very points it was given. Before,
  its ends were where its centre, radius and angles put them, which for
  `arc 12.7,-3.3 e 55.1,9.9 40` was `12.699999999999996,-3.3000000000000043`
  and not 12.7,-3.3. `arc c` ends on its end point when that point is on
  the circle; otherwise the point gives the direction only, as before.
- `help` names `offset`. To make room, `zoom` and `pan` moved to the first
  line beside `list` under `See:`, and `help (?)` to the line with the
  editing commands.

### Inside

- `src/offset.rs`: `offset` returns a `Made` (the copy, how far it is, the
  sides that closed up, the corners rounded) or a `Why`, and changes
  nothing itself.
- `src/intersect.rs`: `both_carried`, where two shapes meet when both are
  carried on past their ends.
- `Commands`: `Active::Offset` holds the distance or "through", the object
  picked and how many copies this run has made; `offset_to` adds a copy,
  `offset_undo` takes one back; `carried` also gives the copy a click would
  make, which the renderer draws dashed.
- `Entity::arc`, an arc from angles alone, is for tests only now;
  `geom::turns_left`.
- `tests/drive_offset.sh` offsets in the real window with `xdotool`.
- 329 unit tests and 20 real-window tests, up from 299 and 16.

### Not done, now listed in `FEATURES.md`

- Offset of an outline that comes apart into several, or cuts a hole off
  from itself.
- Cutting off a very sharp corner of an offset; rounded corners by choice.
- Offset to both sides at once; a distance given by two points.

## 2026-12-09: trim and extend (`e90b0f4`)

### Added

- `trim` (`tr`) cuts pieces off lines, arcs and circles where boundaries
  cross them. The boundaries are what is selected; with nothing selected
  `trim` asks for them first (click, drag, or type as in `select`, then
  Enter or the right button). After that each click on an object cuts off
  the piece under the mouse, back to the nearest boundary on each side,
  until Enter.
  - A piece cut out of the middle leaves two objects: the first keeps its
    place in the drawing, the piece beyond the gap is added at the end and
    is a boundary too if the object was one.
  - A circle cut between two places becomes an arc.
  - A crossing at an end of the object cuts nothing off.
- `extend` (`ex`) carries the end of a line or an arc on to the first
  boundary it meets, with the same boundaries. Each click near an end
  carries that end on; an end that is already on a boundary goes on to the
  next one. An arc goes round its own circle, no further than its other end.
- Typed, a point stands for the click: the object nearest it, however far
  away, and the place on it nearest the point (`trim 30,60`, Enter,
  `50,0`). The same pieces go at any zoom.
- `undo` (`u`) inside `trim` and `extend` puts back the object changed
  last, as many times as the command has changed something.
- While `trim` asks, the piece a click would cut off is shown in blue;
  while `extend` asks, the piece a click would add is shown dashed.
- Each trim and extend says where the new end is, in full
  (`Object 4 (line) trimmed between 120,-40 and 190,30; the piece beyond is
  object 5.`). The new end is that point to the last bit, for an arc as
  for a line: the circle of radius 50 about 0,0 cut by the upright at
  x = 30 lists `from 30,40 to 30,-40`.
- The awkward cases:
  - A boundary that crosses a circle twice cuts it between the two
    crossings on the side pointed at. A line or arc carried on towards a
    boundary it would cross twice stops at the first crossing.
  - A line that only touches a circle or an arc meets it in one point, and
    a line or an arc is trimmed there or extended to there. A whole circle
    touched in one point is refused.
  - A line carried on to another in the same line stops at its near end,
    and an arc carried on to another arc of its own circle likewise.
  - The sides of a polyline are boundaries.
- What cannot be done is refused in red, ends in `Nothing changed.`, and
  leaves the drawing as it was, with the command still asking: an end that
  meets no boundary, an object no boundary crosses, a circle given to
  `extend`, a polyline given to either, a point that is itself a crossing.
- `examples/trim.cmd` and `examples/extend.cmd` (typed, with round numbers
  that can be checked by hand, and listed), `examples/trim-clicks.cmd` (a
  crossroads inside a roundabout opened with the mouse) with the picture
  `docs/trim.png`, and `examples/trim-refused.cmd` (six refusals, with the
  drawing listed before and after; it ends with exit status 1 on purpose).

### Changed

- Where two lines, a line and a circle, or two circles cross at round
  numbers, the crossing is now those numbers whatever the slope. Before, a
  line from -70,-60 to 70,80 met the circle of radius 50 about 0,0 at
  `-40,-29.999999999999996` instead of -40,-30. This is the point an `int`
  snap gives, so some snapped intersections differ in their last digit from
  what they were.
- An arc stores its two ends as points beside its angles. `list`, the `end`
  snap, selection boxes, `move` and `copy` use the stored ends; the arc
  side of a polyline ends on its vertices. Arcs drawn with `arc` list as
  before.
- `help` names `trim` and `extend`. To make room, `snapshot` moved to the
  line with the aids, and that line ends `Enter/right-click ends, Esc
  cancels.`

### Inside

- `src/trim.rs`: `trim` and `extend` return a `Change` (what the object
  becomes, the piece beyond a gap, the piece cut off or added, the meeting
  points) or a `Why`, and change nothing themselves.
- `Entity::Arc` has `from` and `to`, its ends; `Entity::arc` makes one from
  angles alone. `geom::dist_to_arc` went into `Entity::distance_to`, and
  `geom::arc_bounds` is given the ends.
- `src/intersect.rs`: the meeting points of two lines, a line and a circle
  and two circles are multiplied out and divided once; `crossings` (the
  points an `int` snap and a trim use), `carried_on` (where a shape carried
  on past its ends meets another), `slack`, and `extent` and `squared`,
  which moved here from `snap.rs`.
- `Commands`: `Active::Fit` is trim or extend asking; `fit` applies a
  change, `fit_undo` takes one back, `piece` is what a click at the mouse
  would cut off or add. `App::piece` passes it to the renderer.
- `tests/drive_trim.sh` trims and extends in the real window with
  `xdotool`.
- 299 unit tests and 16 real-window tests, up from 264 and 12.

### Not done, now listed in `FEATURES.md`

- Trimming and extending polylines.
- Extending to where a boundary would be if it were carried on, and
  trimming or extending several objects with one fence or box.
- Undo after the command has ended.

## 2026-12-08: selecting, move, copy and delete (`aa8dc22`)

### Added

- Selecting with the left button at the empty prompt:
  - A click selects the object under the mouse (nearest outline within 8
    pixels). Each click adds one object.
  - A drag to the right draws a window, which takes the objects wholly
    inside it, its own edges included.
  - A drag to the left draws a crossing box, which takes every object any
    part of which is in it.
  - Shift with a click drops that object; Shift with a drag drops what the
    box takes.
  - Esc at the empty prompt, with nothing typed, lets go of the selection.
- The selection is drawn in orange, two pixels wide, and counted in the
  status bar (`9 objects (1 selected)`). A window is drawn with a solid blue
  edge, a crossing box with a dashed green one, each with its name at the
  mouse. The object a click would pick, and the objects a box would take if
  let go, are shown in the blue `list` uses.
- `select` (`sel`) selects from the keyboard and keeps asking until Enter:
  `w` or `c` and two corners, a point (the nearest object, however far
  away), `all`, `last`, `none`, and `r` to drop what is named next (`a` to
  add again). The same objects are taken at any zoom.
- `move` (`m`) and `copy` (`co`, `cp`): a base point, then a second point.
  Object snaps, snap words, grid snap, ortho, polar guides and typed lengths
  work for both points, from the base point. The selection is shown dashed
  where it would go.
  - A second point typed as a distance (`@150,0`, `@40<30`, a length along
    ortho or a guide) adds exactly that to every coordinate.
  - Any other second point puts the base point exactly on it.
  - A move keeps the objects selected; a copy keeps the originals selected
    and adds the copies at the end of the drawing.
- `delete` (`del`, `erase`) and the Delete key remove what is selected.
- With nothing selected, `move`, `copy` and `delete` first ask what to act
  on (click, drag, or type as in `select`), and go on at Enter.
- Script lines `!shiftclick X Y`, `!press X Y`, `!shiftpress X Y`,
  `!release X Y` and `!delete`.
- `examples/copy.cmd` (a plate selected by typed corners, copied 150 to the
  right and listed) and `examples/select-clicks.cmd` (selecting with the
  mouse, delete, a move along a polar guide, and a crossing box left half
  dragged) with the picture `docs/selecting.png`.

### Changed

- A left click at the empty prompt used to do nothing. It now selects, on
  release of the button. A `!click` in a script at the empty prompt selects
  too.
- At the empty prompt the object under the mouse is shown in blue, as it
  already was while `list` asked.
- Esc at the empty prompt with something typed only clears what is typed;
  pressed again it lets go of the selection.
- `help` prints six lines instead of five, so the line that asked for it
  scrolls out of the panel. The lines about the wheel, the middle button and
  PageUp gave way to the ones about selecting and editing.
- A script line that is not known now names the five new `!` lines in its
  message.

### Inside

- `src/select.rs`: `inside` and `touches` for a box, `in_box`, `nearest`,
  and `moved`, an entity taken from one point to another.
- `Commands` holds the selection (`selection()`), `pick_at` and `pick_box`
  for the mouse, and `carried`, the selection where a click would put it.
- `App` holds the left button while it is down (`selection_box`, `marked`).
  `Event::MouseDown` has a `shift` field and there is `Event::Delete`; the
  window reads Shift from `SDL_GetModState`.
- `Commands::start`, `enter` and `other_command_or` are given the drawing,
  since `delete` typed during another command acts at once.
- `Canvas::tint_rect` lays a colour thinly over a rectangle, for the inside
  of a selection box.
- `tests/drive_select.sh` selects, moves and deletes in the real window with
  `xdotool`.
- 264 unit tests and 12 real-window tests, up from 234 and 9.

### Not done, now listed in `FEATURES.md`

- Undo: a `delete`, `move` or `copy` cannot be taken back.
- `rotate`, `mirror` and `scale` of the selection.
- `list` using the selection, and `list` with a typed point taking the
  nearest object at any zoom.
- Keys to turn object snaps, grid snap, ortho and polar tracking on and off.

## 2026-12-08: object snaps, grid snap, ortho and polar tracking (`aa8dc22`)

### Added

- Object snaps. While a drawing command asks for a point, a click near a
  point of an object already drawn gives that exact point instead of the one
  under the mouse:
  - `end`: an end of a line or arc, a vertex of a polyline.
  - `mid`: the middle of a line, an arc or a side of a polyline.
  - `cen`: the centre of a circle, an arc or an arc side of a polyline, by
    pointing at the centre or anywhere on the outline.
  - `int`: where two lines, arcs, circles or polyline sides meet.
  - `per`: where a line from the last point given meets the object squarely.
  - `tan`: where a line from the last point given touches a circle or arc.
  - `nea`: the point of the object nearest the mouse.
- A marker on the point a click would give, with a shape for each snap
  (square, triangle, circle, cross, square corner, circle under a line,
  hourglass) and the snap's name beside it. The rubber band ends on that
  point and the status bar reads its coordinates.
- `end`, `mid`, `cen` and `int` are on from the start. `osnap` (`os`) chooses
  which are always on (`osnap end nea` and Enter), or takes `all`, `none`,
  `on`, `off`.
- A snap word typed where a point is wanted holds for the next point only,
  whatever is on. Long names work too (`endpoint`, `midpoint`, `center`,
  `intersection`, `perpendicular`, `tangent`, `nearest`).
  - Followed by a click, the click has to find that kind of point within its
    10 pixels, or it is refused and nothing is drawn.
  - Followed by a typed point (`line end 99.5,0.5 @0,40`), it gives the
    nearest point of that kind to the typed one, however far away, so the
    zoom has no say and a script that only types draws the same thing at any
    zoom. It is refused only if the drawing has no such point. The point
    found is printed in full (`  end at 100,40`).
- `none` (`non`) before a click takes that one click as it is.
- The snap typed for the next point is shown after the prompt (`end of`)
  until the point is given.
- Grid snap. `snap 5` puts a click on the nearest point of a grid of 5,
  `snap grid` on the grid as shown, `snap off` and `snap on` switch it. A dot
  shows the grid point a click would go to. Grid points of a decimal spacing
  are exact decimals.
- Ortho. With `ortho on` a click after the first point of a command goes
  level with the last point or upright from it.
- Polar tracking. With `polar 15` guides leave the last point every 15
  degrees. Within 10 pixels of one, a dashed guide line is drawn to the edge
  of the drawing area with a cross on it and its angle beside it, and a
  click lands on the guide. Ortho and polar tracking turn each other off.
- A typed length. After the first point of a command a bare number such as
  `50` is a length from the last point, the way the mouse points. With ortho
  on or the mouse on a polar guide it goes exactly along that angle and is
  the point `@50<45` gives, to the last bit; the panel prints that entry.
- `osnap`, `snap`, `ortho` and `polar` can be typed in the middle of another
  command, which carries on when they are done.
- The status bar names the aids that are on or switched off (`osnap off`,
  `snap 5`, `ortho`, `polar 15°`), and keeps them when it has no room for
  the object count, grid and zoom beside the readout.
- `examples/snaps.cmd` (nine objects drawn onto each other with typed snap
  words and listed, the same at any zoom), `examples/snap-clicks.cmd` (two
  clicks onto that drawing) with the picture `docs/snaps.png`, and
  `examples/tracking.cmd` (grid snap, ortho, polar tracking and typed
  lengths) with the picture `docs/tracking.png`.

### Changed

- A click within 10 pixels of an end, a middle, a centre or an intersection
  now lands on it, and a click on the outline of a circle or arc with none
  of those in reach lands on its centre. This goes for `!click` in scripts
  too: a script that clicked near existing objects draws different points
  than it did. Type `none` before a click, or `osnap off`, for the old
  behaviour. Typed points are unchanged.
- The echo of a click that snapped names the snap and gives the point in
  full (`line - first point: end 80,60`) instead of the mouse position to
  six decimals.
- A second click on the end a line was just drawn to is now refused (`That
  is the point the line starts from`). It used to draw a line a fraction of
  a pixel long.
- A bare number typed where a next point is wanted used to be refused as
  not a point. It is now a length, and is refused only when the mouse is
  not over the drawing to give it a direction.
- `list` prints the two ends of an arc in full instead of rounded to 9
  decimals, since they are the points an `end` snap gives. An arc whose ends
  are not round numbers now shows them as they are, for example
  `12.699999999999996,-3.3000000000000043` for an arc drawn to `12.7,-3.3`.
- `help` still prints five lines, reworded to make room for the aids: the
  line about scrolling the panel is now the end of the line about Enter and
  Esc.
- In `arc`, `end` after the start point and `center` before it remain the
  command's own options; the snaps there are typed `endp` and `cen`.

### Fixed

- Where a line only touches a circle, or two circles touch, the meeting
  point was worked out as two crossings and could come out a ten-millionth
  of the radius or more to either side. It is now the one point where they
  touch. This is used by the `int` snap and by the check for outlines that
  meet themselves.

### Inside

- `src/snap.rs`: `find` returns the snap for a mouse position, a reach and a
  set of kinds; `nearest_of` the nearest point of one kind to a typed point.
- `src/track.rs`: grid points, ortho, polar guides, and `Aim`, the point a
  click would give and how it comes about.
- `Commands::aim_at` and `App::aim` work that point out for the running
  command; `Commands::click`, the rubber band and the readout use it.
  `Commands::pointer` is where the mouse is, for the direction of a typed
  length; `Commands::resume` holds the command a setting was typed during.
- `intersect::circle_of` is public.
- `tests/drive_window.sh` types `none` before its two clicks on an existing
  end, so that they still print where the mouse was, and has new steps that
  snap a real click onto a rectangle's corner and type a length with the
  mouse on a polar guide.
- 234 unit tests and 9 real-window tests, up from 167 and 6.

## 2026-12-08: list, and a command panel that wraps and scrolls (`766bc56`)

### Added

- `list` (`li`) prints the exact geometry of an object in the command panel
  and on standard output. Pick the object with a click, with `last`, or with
  a typed point on it such as `25,0`. It keeps asking until Enter, so several
  objects can be checked in a row.
  - Line: both ends, length, angle, delta.
  - Circle: centre, radius, diameter, circumference, area.
  - Arc: centre, radius, start and end angles, angle turned, length, both ends.
  - Polyline: each vertex with the side that leaves it (an arc side gives
    centre, radius, angles, direction, length and bulge), total length, and
    the area if it is closed.
- Numbers the drawing stores are printed in full, so `37.27500000000002` is
  not shown as `37.275`. Numbers worked out from them are rounded to 9
  decimals.
- A click picks the object whose outline is nearest the mouse, within 4
  pixels times the text scale (8 by default). The inside of a circle or
  closed polyline is empty space. A miss prints `Nothing there.` and is not
  counted as a mistake, so a script does not fail on it.
- While `list` is asking, the object under the mouse and the one listed last
  are drawn in blue.
- A closed polyline that crosses, touches or runs back along itself prints
  `area not given: the outline crosses or touches itself` instead of an area.
- The wheel over the command panel, PageUp and PageDown scroll the history.
  Arrowheads at the right edge of the panel show when there is more above or
  below. Anything newly printed brings the end back into view.
- `--script` can be given more than once; the files are played one after
  another in the same window.
- Script lines `!pageup` and `!pagedown`.
- `examples/list.cmd`, which checks the plate drawn by `examples/plate.cmd`,
  and its picture `docs/list.png`.
- `help` lists `list` and says how to scroll the panel.

### Changed

- The command panel shows six rows of history instead of three. At the
  default text size the drawing area is 66 pixels shorter.
- Because the drawing area is shorter, a new window shows a different part of
  the drawing. A script that clicks at window pixels (`!click X Y`) before
  setting the view lands on different world points than it did.
- Over the command panel the wheel now scrolls the history instead of
  zooming.
- `help` prints five lines instead of three.
- The pictures in `docs/` were made again for the taller panel.

### Fixed

- A history line longer than the window was cut off on screen. It now wraps
  onto more rows, at a space where it can, with the following rows set in.
- The comment describing a polyline's bulge said a positive bulge swells to
  the left of the way to the next vertex. It swells to the right; the code
  was already correct.

### Inside

- `src/listing.rs` (what `list` prints), `src/intersect.rs` (where lines,
  arcs and circles meet; whether an outline meets itself), `src/history.rs`
  (wrapping).
- `Entity::length`, `Entity::area`, `Entity::distance_to`, `Drawing::pick`.
- 167 unit tests and 6 real-window tests, up from 127 and 5.
