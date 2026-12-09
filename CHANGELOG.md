# Changelog

Newest first. Each entry names the commit that holds it. Work before the
first entry is in the git history (`git log`).

## 2026-12-09: blocks so far: `block`, `insert` and format 2 (not committed yet)

The work on blocks is the three entries below this one: `block`, with
version 2 of the file format; `insert`; and an angle for `insert`. No
code is changed here, and none of it is committed. Measuring, the other
half of the round, has not been started.

### What it added

- `block NAME point` keeps what is selected under a name, with a base
  point. The block is a copy of the objects as they stood, each on its
  layer; the objects stay in the drawing.
- `insert NAME point` puts a block into the drawing with its base point
  on the point, as one object that refers to the block. Every other
  point of it is the point plus its distance from the base point, as
  `move` would put it.
- `insert NAME point angle` turns it about the point. A block put in at
  an angle and exploded is, to the last bit, the block put in unturned,
  exploded and rotated about the point by that angle; 90 and 180 round
  nothing. Where putting the block on its point has rounded, the turn
  carries that with it as `rotate` would. This was looked at again at
  the end and kept.
- An inserted block is selected, moved, copied, stretched, arrayed in
  rows, deleted, listed and snapped to as one object; `explode` makes
  objects of its parts. Each part is drawn as its own layer has it.
- Format 2 of the `.mcad` file: a drawing with a block says `minicad
  drawing 2` and has `block` and `part` lines and, among its objects,
  `insert "NAME" X,Y` or `insert "NAME" X,Y turned ANGLE`. A minicad
  from before the blocks refuses it as a later format. A drawing without
  a block is still written as format 1, byte for byte the file it was,
  and every format 1 file opens as it did. `tests/format-1/` keeps 63
  files written by the earlier program to hold it to that.
- Blocks and inserted blocks are left out of a DXF, and its report
  counts them.

### Checked

- The whole suite, run again at the end: 847 unit tests and 79
  real-window tests pass, and the build gives no warning. Nothing
  failed, so nothing was fixed. The round began at 809 and 76.
- `examples/` has 67 scripts and `tests/` 19 drivers; the round began
  with 63 and 18.
- `FEATURES.md`, section 9: each piece was ticked as it was made (244
  boxes ticked, 220 before), so no box was ticked now.

### Changed

- `FEATURES.md`, section 9, has four new open boxes for what came up on
  the way and was left: parts drawn on layer `0` taking the layer of
  the insert, as other programs have it; the parts of blocks counted by
  `layer list` and the layer panel; `insert` in a script with its name
  and point on lines of their own, where a command on the next line
  takes over and nothing is put in; and the time thousands of inserts
  take, which has not been measured. The box for `rotate` of an insert
  that is in the drawing says what it has to settle.
- The open box about a turned block carrying the rounding of `move` is
  gone: it is how a turned block is meant to land, and the ticked box
  for the turn says so.

### Not checked

- Speed with thousands of inserted blocks.
- A format 2 file in the hands of the earlier program beyond its first
  line: it was run against such files once, when format 2 was made, and
  not again since `turned` was added. It stops at the first line either
  way.

### Not done, listed in `FEATURES.md`

A scale for an inserted block; `rotate` and a turning array of one that
is in the drawing; the layer `0` rule; dimensions, hatches and leaders
attached to the parts of an insert, or kept attached inside a block; a
block inside a block; a list of the blocks; a block made again, renamed
or deleted, and with that a way to delete a layer or a style a block
uses; blocks and inserts in the DXF; `insert` offering the last block;
the layer of each part in `list`. Measuring (section 7) is untouched.

## 2026-12-09: an angle for `insert` (not committed yet)

![A plate with a nut on each of its four holes and one in the middle, each the block M6-NUT put there by insert, two of them a quarter of the way round](docs/insert.png)

The third piece of the blocks and measuring round. `insert NAME point
angle` puts a block in turned about its point. No scale yet.

### Added

- `insert BOLT 120,40 90` puts the block in turned 90 degrees
  counterclockwise about 120,40; a negative angle is clockwise. It
  reports `Block BOLT inserted with its base point 0,0 on 120,40, turned
  90° counterclockwise about that point: it is object 6 of 6, ...`.
- A turned block lands as `rotate` lands it. The parts are put on the
  point as before and then turned by the function `rotate` uses, so
  `insert NAME point angle` followed by `explode` leaves exactly what
  `insert NAME point`, `explode` and `rotate point angle` leave, to the
  last bit, for every angle. A quarter turn and a half turn round
  nothing: a corner drawn 8 to the right of the base point is 8 above
  the point after 90 and 8 to its left after 180.
- The angle can be a point instead of a number: the block is turned the
  way that point is from the point it is on. A click gives it, a snap
  word finds it, and with ortho on a click gives a quarter turn exactly.
- Asked for one thing at a time, `insert` asks for the angle after the
  point: `insert - angle in degrees, counterclockwise (or a point that
  way from the point it is on; Enter for 0):`. The block is shown on its
  point, dashed, turned towards the mouse. Enter is no turn.
- `list` shows the angle of an insert (`angle 90°`, and `angle 0°` for
  one that is not turned), and each part where the turn puts it.
- In the `.mcad` file a turned insert has `turned` and the angle after
  its point: `insert "BOLT" 120,40 turned 90`. One that is not turned
  is written as before. The format is still version 2, which has not
  been committed yet.
- A turned insert is drawn, pointed at, boxed, snapped to and exploded
  where it is turned to, and stays turned when it is moved, copied,
  stretched or arrayed in rows.

### Changed

- `insert NAME point` on one line still puts the block in unturned at
  once. A point that is clicked, or typed on a line of its own, is now
  followed by the angle prompt, where it used to end the command. A
  script that gives `insert` its name and point on separate lines needs
  an angle or `!enter` after them; without one the next command takes
  over and nothing is inserted. `examples/insert.cmd` had such lines and
  has `!enter` now.
- `list` of an insert has `angle N°` after its point.
- `explode` names the angle of a turned insert: `Object 4 (insert of
  block PLATE at 300,101.5, turned 90°) exploded into ...`.
- `examples/insert.cmd` turns three of its five nuts (90, 180 and -90),
  and `docs/insert.png` shows them. `examples/insert-refused.cmd` points
  at a corner of a turned nut; its refusals are at lines 9, 14, 24, 27,
  30, 34, 39, 41 and 49.
- `tests/drive_insert.sh` gives the block a tick above its rings, ends
  its first insert with Enter at the angle prompt and turns its second
  with a click straight above the point.

### Refused, with nothing changed

- A word that is neither a number nor a point where the angle is asked
  for, and the point of the block itself given for the direction.
- In a file: `turned` with no number after it, or with an angle of 0 or
  of whole turns.
- `rotate`, `scale` and an array that turns its copies still refuse an
  inserted block, turned or not.

### Decided on the way, and easy to change

- The turn is `rotate` applied to the block where `insert` put it, and
  not each part's distance from the base point turned and then added to
  the point. The two agree wherever putting the block on its point
  rounds nothing. Where it does round (a part 0.1 to the right of the
  base point, on 100.1, is kept at 100.19999999999999), the first
  carries that round with it (100.00000000000001 after a half turn) and
  matches `rotate` to the bit; the second would give 100 and would not
  match. The change would be in `Block::placed` alone.
- The angle is kept as the number given. -90 stays -90 in `list` and in
  the file; it is not made 270, because 360 minus an angle is not always
  a number that is stored exactly. Whole turns are kept as 0.
- A line that stops at the point does not ask for the angle; a point
  given by itself does. See "Changed" above.
- `rotate` does not turn an insert that is in the drawing yet, though an
  insert now has an angle it could add to.
- The angle is the word `turned` and a number in the file, so that a
  scale can follow it later.

### Checked

- 847 unit tests and 79 real-window tests pass, up from 841 and 79 (one
  real-window test drives more than it did). The build has no warnings.
- The 63 drawings of `tests/format-1`, each kept whole as a block and
  put in at 12 angles: turned and exploded against exploded and rotated,
  every number of 10,272 parts of all ten kinds the same to the bit.
- In the real program, six angles (90, 180, 270, -90, 30, -30.1): the
  file saved after `insert NUT 100.1,0.3 ANGLE` and `explode` against
  the file saved after `insert NUT 100.1,0.3`, `explode` and `rotate
  100.1,0.3 ANGLE`, the same bytes each time.
- The picture of a turned insert against the picture of the same
  objects copied and rotated, pixel for pixel, at five angles.
- With a real mouse: Enter at the angle prompt, and a click straight
  above the point, which turns the block 90 degrees; the block is shown
  turned before the click and drawn turned after it.
- Fifteen deliberate mistakes, one at a time (the turn about the base
  point, the other way round, the angle brought into 0 to 360, whole
  turns kept, a line that always or never asks, the angle lost on a
  move, a copy, an array, a hidden layer or in the file, and others):
  each failed between 1 and 15 unit tests and was taken out again.
- Not checked: speed with thousands of inserts, turned or not.

## 2026-12-09: `insert` (not committed yet)

![A plate with a nut on each of its four holes and one in the middle, each the block M6-NUT put there by insert](docs/insert.png)

The second piece of the blocks and measuring round. A block is put into
the drawing at a point, as one object. No scale and no rotation yet.

### Added

- `insert` (`i`): the name of a block and a point. `insert BOLT 120,40`
  is the whole of it; `insert` alone asks for each in turn. The name is
  taken whatever its capitals. The point takes snaps, snap words, `@`
  and the grid, and the block is shown at the mouse, dashed, until the
  point is given. It reports `Block BOLT inserted with its base point
  0,0 on 120,40: it is object 6 of 6, one object of 2 parts, on layer 0.
  The drawing has the block in it 2 times.`
- The block lands exactly. Its base point is on the point given, to the
  last bit, and every other point of the block is that point plus its
  distance from the base point, rounded once. This is the arithmetic
  `move` uses.
- An inserted block is one object that refers to the block. It is not a
  set of copies. A click on any part, or a box, selects all of it.
  `move`, `copy`, `delete`, `stretch` (by its point), `array` in rows
  and an array that carries its copies round act on it whole. `list`
  gives each part the numbers it has where it lies.
- Each part is drawn on its own layer, as that layer or the part itself
  says, whatever layer the insert is on. A part whose layer is off or
  frozen is not drawn, pointed at, boxed or snapped to. An insert whose
  own layer is off or frozen is not seen at all.
- What an insert is given of its own with `properties` (colour,
  lineweight, line type, line type scale) is used for all its parts in
  place of theirs.
- Object snaps find the ends, middles, centres and crossings of the
  parts of an inserted block.
- `explode` makes objects of the parts of an inserted block, where it
  had them, on their layers and looking as they did in the insert.
- In the `.mcad` file an insert is one line under its `object` line:
  `insert "BOLT" 120,40`. A file with an insert has a block, so it is
  version 2. `open` refuses an insert of a block the file has not got.
- `examples/insert.cmd` (a nut kept as a block and put on the holes of a
  plate), `examples/insert-refused.cmd` (nine refusals, run after it)
  and `tests/drive_insert.sh` (a block made and inserted with a real
  mouse). `README.md` has "Putting a block into the drawing".

### Refused, with nothing changed

- A name no block has: `There is no block NUT. The drawing has the block
  M6-NUT.` With no block in the drawing, `insert` says so and ends.
- `rotate`, `scale` and an array that turns its copies, when an inserted
  block is selected: it has a point and neither an angle nor a size.
  `array` goes on asking, and `n` carries the copies round unturned.
- `block` of a selection with an inserted block in it.
- An inserted block trimmed, extended, offset, broken, filleted or
  joined, and `dim`, `dimradius` or `dimangular` pointed at one.

### Changed

- A command that cannot start with what is selected now drops the rest
  of its typed line. Before, `rotate 0,0 90` refused in this way would
  have gone on to report `0,0` and `90` as unknown commands. Only the
  new refusals above start this way.
- `explode` with nothing to take apart now says `explode takes polylines
  and inserted blocks apart`.
- The list of kinds in the refusal of a misspelled object in a file ends
  `..., hatch, leader, insert.`
- The DXF report says `(dimensions, hatches, leaders and inserted blocks
  are not written yet)`, and counts inserts among what it left out.
- `help` names `insert`. To make room, `copy` and `offset` are listed
  without their short names `co` and `o`, and `explode` moved up a line.
- `examples/block.cmd` no longer says that nothing inserts a block.

### Decided on the way, and easy to change

- The insert goes on the current layer, and that layer only decides
  whether it is seen and whether it can be selected. Its colour is not
  used: parts keep the look of their own layers. Other programs let
  parts on layer `0` take the insert's layer; that is not done.
- An inserted block is left out of a DXF and counted in its report, as
  dimensions are. Writing its parts as plain shapes would keep the
  picture and is not done.
- Nothing is attached to the parts of an inserted block. A dimension on
  two of their corners does not follow when the insert moves.
- Nested blocks are refused, not built.
- `insert` does not offer the last block again; Enter repeats the
  command and it asks for the name.
- An insert of a block is still version 2 of the format: no committed
  build reads version 2, so it is not yet fixed.

### Not done, now listed in `FEATURES.md`

- A scale and an angle for an inserted block, and `rotate`, `scale` and
  a turning `array` of one.
- Dimensions, hatch boundaries and leaders attached to its parts.
- A block with an inserted block among its parts.
- The layer of each part in `list`, and a snap onto the insertion point.
- Still open from `block`: a list of the blocks, and a block made again,
  renamed or deleted.

### Inside

- `Entity::Insert { block: Rc<Block>, at }`. The insert shares its block
  with `Drawing`'s list. `Drawing::blocks` is now `Vec<Rc<Block>>`.
- `Block::placed`, `Entity::placed`, `Entity::is_insert`. `annotates()`
  is true of an insert.
- `Drawing::insert`, `inserts_of`, `part_look`, `shown`, `shapes`,
  `reblock`. `remove_layer`, `set_style` and `refile` change a block
  through `Rc::make_mut` and call `reblock`. `Drawing::bounds` leaves
  out parts on frozen layers.
- Picking, boxes and snaps go by `Drawing::shown` and `shapes`.
- `Cmd::Insert`, `Active::Insert { block }`; `Commands::insert_start`,
  `insert_name`, `insert_at`, `insert_exploded`, `has_inserts`;
  `Commands::balked`.
- `drawing/file.rs`: `insert` among the kinds of object, read against
  the blocks the file has.

### Checked

- 841 unit tests and 79 real-window tests pass, up from 827 and 77, and
  the build gives no warning.
- New unit tests: the command on one line and asked a thing at a time;
  a block put on 205 points, with its base point on each to the bit and
  every other point checked against the sum; the refusals of a name; an
  insert selected, boxed, moved, copied, arrayed, stretched and deleted;
  ten refusals of what cannot be done to one, the file unchanged after
  each; `explode`; parts hidden with their layers; an insert following
  a deleted layer, a changed style and a refused line; `list`, `save`,
  `open` and the DXF report; the line of an insert in the file and
  thirteen refusals of it; inserts among the 400 random drawings; both
  examples.
- The picture: a drawing with a block inserted is compared, pixel for
  pixel over the drawing area, with the same objects copied to that
  place, unselected, selected and with a layer off.
- In the real window: `insert.cmd` saved at two sizes to the same bytes,
  that file opened by another run and saved again as it was, the yellow
  of the nuts' layer in the picture, and the nine refusals of
  `insert-refused.cmd` with their lines.
- With a real mouse and keys (`xdotool`): a block made from a box
  dragged round two rings and a base point clicked near their centre;
  the block shown at the mouse; inserted by a click near the centre of
  a hole, which lands on the centre; inserted by a click on nothing; a
  click on one ring selecting the whole insert and not the other one.
  This also covers `block` with a real mouse, which was not checked
  before.
- Seven changes made to the code on purpose, each taken out again: parts
  placed by a displacement worked out first, parts drawn as the insert's
  layer has it, hidden parts still pointed at, inserts keeping a stale
  block, an insert read as the first block of the file, exploded parts
  losing what the insert had of its own, and a moved insert staying.
  Between one and three tests fail for each.

### Not checked

- How drawing and picking behave with thousands of inserts. The parts
  are worked out again each time; nothing was timed.
- The window while `insert` runs was looked at once, in the picture the
  mouse test takes; `docs/insert.png` was looked at by eye.

## 2026-12-09: `block` (not committed yet)

The first piece of the blocks and measuring round. What is selected can
be kept under a name as a block. Nothing puts a block into the drawing
yet.

### Added

- `block` (`b`): the selection, a name and a base point. `block BOLT cen
  50,30` with something selected is the whole of it; `block` alone asks
  for each in turn, and for the objects first when nothing is selected,
  as `copy` does. It reports `Block BOLT: 3 objects (2 circles and 1
  polyline), base point 50,30. They stay in the drawing as they are. The
  drawing has 1 block.`
- A block is a copy of its objects as they stood, in the order drawn,
  each on its layer with what it has of its own. The objects stay in the
  drawing and stay selected. Moved, changed or deleted afterwards, they
  leave the block as it was made.
- The base point takes snaps as the base point of a move does, and is
  kept as given. The parts keep the coordinates they were drawn with;
  nothing is moved to the origin.
- Refused, with nothing made and the command still asking: a name a
  block has already, whatever its capitals; a name with a character
  other than letters, digits, `-`, `_` and `.`, or longer than 31; a
  word that is no point where the base point is asked for.
- Blocks are in the `.mcad` file, between the lines about the whole
  drawing and the objects, a `block "NAME" X,Y` line and a `part` line
  for each object. `open` brings them back to the last bit and refuses a
  file whose blocks no drawing could hold, with the line and the reason.
  `save` and `open` count them: `Saved plate.mcad (4 objects and 2
  blocks)`.
- The file format has a version 2, which is version 1 with blocks. A
  file with blocks begins `minicad drawing 2`. A build from before the
  blocks then refuses it by its first line (`this is a drawing in format
  2, written by a later minicad; this one reads format 1.`) and not at
  its first `block` line as a line it does not know. A file without
  blocks is still `minicad drawing 1`, the same file as before byte for
  byte, and that build still opens it.
- `open` reads both versions. Every version 1 file opens as the drawing
  it was. A `block` or `part` line in a file whose first line says 1 is
  refused: `a "block" line belongs to format 2, and the first line says
  this file is format 1.`
- `tests/format-1`: 63 files written by the build before the blocks
  (commit 96df278), one for the end of each of its examples, kept so
  that a test reads them with every later build.
- `examples/block.cmd` (a nut and a slot with its label, each kept as a
  block) and `examples/block-refused.cmd` (seven refusals, run after
  it). `README.md` has a section "Blocks".
- `src/block.rs`, `src/commands/blocks.rs`.

### Changed

- A layer that a block has a part on, and a dimension style that a part
  is drawn in, cannot be deleted, with or without a layer or a style
  named to take what is on it: `Layer HOLES has 1 object of the block
  HOLE-8 on it, and a block cannot be changed or deleted yet, so the
  layer cannot be deleted.` This holds also when nothing in the drawing
  is on the layer, and there is no way yet to free it.
- The report after a DXF save names the blocks it left out: `Not in the
  DXF: ...; the 2 blocks.`
- Two sentences of `open` name both versions: `the file does not begin
  with "minicad drawing 1" or "minicad drawing 2": it is not a minicad
  drawing.` and `this is a drawing in format 3, written by a later
  minicad; this one reads formats 1 and 2.`
- `help` names `block`. To make room, `rotate` is listed without its
  short name `ro`, and `join` has moved up a line.

### Decided on the way, and easy to change

- The objects stay in the drawing as they are. They are not taken out,
  and nothing in the drawing stands for the block.
- A name that is taken is refused. The block is not made again in its
  place.
- A dimension, a hatch or a leader is in a block as it stood, attached
  to nothing: what it was attached to is not written down in the block.
  The report says how many parts that is true of.
- A version 2 file with no block in it is read, though nothing writes
  one, and saved again it is version 1.
- A file that says version 1 and has a block is refused, not read as if
  it said 2. Only a build of this work from before the version changed
  could have written one, and such a file opens once its first line is
  made `minicad drawing 2`.
- The name of a block may be 31 characters long, where a layer's may be
  16: there is no panel it has to fit in, and 31 is what a name can be
  in the kind of DXF `save` writes.
- `block` is repeated by Enter at the empty prompt, as `move` and `copy`
  are, and `@` is measured from its base point afterwards.
- The parts of a block are not counted among the objects of a layer in
  `layer list` and the layer panel, so a layer can show `0 objects` and
  still be kept by a block.

### Not done, now listed in `FEATURES.md`

- A block put into the drawing.
- A list of the blocks. They show in the report of `block` and in the
  counts of `save` and `open`, and nowhere in the window.
- A block made again, renamed or deleted, which is also what would let
  a layer or a style it uses be deleted.
- Dimensions, hatches and leaders kept attached inside a block.
- Blocks in the DXF.

### Inside

- `block::Block` (name, base, parts), `block::Part` (entity, layer,
  own), `block::name_fault`.
- `Drawing::blocks`, `find_block`, `add_block`, `blocks_on`,
  `blocks_in_style`, `is_tied`. `remove_layer` and `remove_style` refuse
  a layer or a style a part uses; `remove_layer` moves the layers of the
  parts up with those of the objects; `set_style` restyles the
  dimensions in blocks; `Filing` holds the layer and the style of every
  part, and `refile` puts them back.
- `Cmd::Block`, `Edit::Block`, `Active::Block { name }`;
  `Commands::block_name`, `block_make`, `of_blocks`; `holding` for the
  counts of `save` and `open`.
- `drawing/file.rs`: `block` and `part` lines; what an object has of its
  own is written and read by one function each for objects and parts.
  `dxf::Report::blocks`.

### Checked

- 827 unit tests and 77 real-window tests pass, up from 809 and 76,
  and the build gives no warning.
- New: the command typed on one line and asked a thing at a time, with
  clicks and snaps for the base point; every refusal by its sentence;
  the blocks unchanged by a move, a stretch and the deleting of every
  object; a layer and a style a block uses refused to `layer delete`
  and `dimstyle delete`; a layer deleted before a part's, renames and a
  changed style reaching the parts, and a refused line putting them
  back; the blocks of a file line for line, 29 refusals of block lines
  by line and sentence, a file with blocks cut after each of its bytes;
  blocks of any parts among the 400 drawings put together at random;
  the block examples among the scripts written and read back after
  every line and among the files damaged at random; `block.cmd` at
  three zooms giving the same file.
- In the real window: `block.cmd` saved at two sizes of window to the
  same bytes, that file opened by another run and saved again as it
  was, and the seven refusals of `block-refused.cmd` with their lines.
- Five changes made to the code on purpose, each taken out again: the
  layers of parts not moved up when a layer is deleted, a changed style
  not given to parts, what a part has of its own not written to the
  file, a part filed on layer `0`, and the layer of a part not put back
  after a refused line. Between two and eight tests fail for each.

- The version, against the build before the blocks (commit 96df278),
  built beside this one. Both played all 63 of its examples and wrote
  the drawing after every line: 715 files, the same from both, byte for
  byte, all version 1. That build, run in a window, refused the version
  2 file of `block.cmd` with the sentence above, and opened a version 1
  file this build had saved and saved it again to the same bytes. This
  build opened two of that build's files in a window and saved them to
  the same bytes.
- Three more changes made on purpose and taken out: a drawing with
  blocks written as version 1, every drawing written as version 2, and
  a block taken in a version 1 file. Seven, five and one tests fail.

### Not checked

- `block` with a real mouse and keys through `xdotool`. Its clicks are
  checked through the events the window sends, in the unit tests, and
  the real window only by scripts.
- There is no picture of it: a block changes nothing that is drawn.

## 2026-12-09: files so far: `save`, `open` and DXF (not committed yet)

The day's work on files is the four entries below this one: `save` and
minicad's own file format; `open`; DXF save for lines, circles, arcs,
polylines and layers; and text in the DXF. No code is changed here, and
none of it is committed.

### What it added

- `save NAME` writes the drawing to `NAME.mcad`, a text file that holds
  everything: every object with every number to its last bit, layers,
  dimension styles, properties, and what each dimension, hatch and
  leader is tied to. It is written whole or not at all.
- `open NAME` reads it back as it was saved, to the byte if saved again,
  and shows it whole. A file that is broken anywhere is refused with its
  line and the reason, and the window is left as it was.
- `save NAME.dxf` writes a DXF of the Release 12 kind for other
  programs: lines, circles, arcs, polylines and text, their layers with
  colour, line type and state, and the line type scale. It says what is
  not in the file: dimensions, hatches and leaders, lineweights, the
  line type scale of single objects, colours that are only the nearest
  of 255, and notes written as a text for each line.
- `examples/dxf.cmd`, `docs/dxf.dxf` and `docs/dxf.png`: a chart with
  one of everything the DXF holds, to try in another program, with what
  to look for in `README.md` ("DXF").
- Fixed on the way: a line very far off followed by `zoom extents` took
  the program down (`canvas.rs`).

### Checked

- The whole suite, run again at the end: 809 unit tests and 76
  real-window tests pass, and the build gives no warning. Nothing
  failed, so nothing was fixed. The day began at 779 and 70.
- `examples/` has 63 scripts and `tests/` 18 drivers; the day began with
  62 and 17.
- `FEATURES.md`: each piece was ticked as it was made (220 boxes ticked,
  199 before), so no box was ticked now.

### Not checked, and it matters

- **No DXF from minicad has been opened in LibreCAD, AutoCAD or anything
  else.** Nothing on this machine reads one, and the format is written
  from memory of its reference. The tests show that every file is what
  the format was taken to be; they cannot show that it was taken
  rightly. The chart is to be tried in LibreCAD on another machine.

### Changed

- `FEATURES.md`, section 8, has three new open boxes for what that trial
  has to settle: layer names written with small letters and dots, where
  Release 12 itself had capitals only; `%%%` for a percent sign, which
  LibreCAD may not read, and which the chart does not have in it; and
  the other places listed in `DESIGN.md` ("DXF"). The box for opening a
  DXF says what it has to deal with and that a drawing saved only as a
  DXF cannot be had back now.

### Not done, listed in `FEATURES.md`

Dimensions, hatches and leaders in the DXF; opening a DXF; a later kind
of DXF with lineweights and any colour; a file named at startup; `save`
under the last name; names with spaces; a question before a file or an
unsaved drawing is replaced, and before quitting; the view and the aids
in the file; PDF.

## 2026-12-09: text in the DXF (not committed yet)

The fourth piece of the files round. `save NAME.dxf` writes text too.
**The file has still not been opened in another program.**

### Added

- Every text is in the DXF as a `TEXT` at its point, with its height and
  its angle, and justified as here: one centred on a point or ending at
  one is written so, with that point as the one it is placed by.
- A text of several lines is a `TEXT` for each line, each where the
  window draws it, since this kind of DXF has no text of several lines.
  The report says how many: `2 texts of several lines are written as a
  text for each line.`
- The degree, diameter and plus-or-minus signs are written as `%%d`,
  `%%c` and `%%p`. A percent sign is written so that it is read as one:
  as itself, or as `%%%` where it would otherwise begin a code.
- The chart (`examples/dxf.cmd`, `docs/dxf.dxf`, `docs/dxf.png`) has
  seven texts: level, upright and at 30 degrees, justified each way,
  with the signs, and two notes. Each has a tick that ends on its point.
  `README.md` says what to look for.
- `text::line_origin`: where a line of a text begins. The window draws
  from it and the DXF writes it, so the two cannot differ.
- One more test in `drawing/dxf.rs` (11 now), and the second reading of
  the format takes `TEXT`: each line is compared with the box the window
  draws it in. Five more broken files, 25 in all.

### Changed

- The report after a DXF save says `(dimensions, hatches and leaders are
  not written yet)` where it said only lines, circles, arcs and
  polylines were written.

### Not in it, and not known

- The width of a text: the other program writes it in its own font, so
  it is as long as that makes it. Its point, height and angle are kept.
- A note is separate texts in the other program, not one object.
- No style table is written, and `%%%` is AutoCAD's code. `DESIGN.md`
  ("DXF") lists these with the other places the format is least sure.
- Dimensions, hatches and leaders are still left out.

## 2026-12-09: DXF save, first piece (not committed yet)

The third piece of the files round. The shapes of a drawing and their
layers can be written as a DXF for other programs. **The file has not
been opened in any of them**: nothing on this machine reads a DXF.

### Added

- `save NAME.dxf` writes a DXF: text, of the kind AutoCAD Release 12
  wrote (`AC1009`), with a header, the line types, the layers and the
  objects. It is saved as any `save` is, at its word and whole or not at
  all. A name that does not end in `.dxf` is saved as `.mcad` as before.
- In it: every line, circle, arc and polyline in the order drawn, a
  polyline with its closing and the bulge of each arc side; the layer of
  each, and a colour or a line type of its own; every layer with its
  name as spelled, colour, line type and whether it is off, frozen or
  locked; the three line types with their dashes and the line type scale
  of the drawing. Every number is written in full.
- The report: `Saved plate.dxf as DXF (16 of 18 objects)`, and when
  something is not in the file a second line that says what: the objects
  left out by kind, lineweights, objects with a line type scale of their
  own, and colours written as the nearest of 255.
- `examples/dxf.cmd`, a chart with one of everything a DXF from here
  holds; `docs/dxf.dxf`, that chart saved, to be tried in LibreCAD and
  AutoCAD; `docs/dxf.png`, how minicad shows it. `README.md` ("DXF")
  lists what to look for.
- `drawing/dxf.rs`, with 10 tests, among them a second reading of the
  format that shares nothing with the writing and is run on every
  example after every line; one test of the command; one of the real
  window, which saves the chart at two sizes to the bytes of
  `docs/dxf.dxf`.

### Changed

- `save` no longer refuses a name ending in `.dxf`, and its prompt reads
  `save - name of the drawing file (.mcad, or .dxf for other programs):`.
  `open` still refuses one, and now says DXF is written but not read.
  The refusal of a `.png` name by `save` names both kinds of file.
- `file::save` hands the writing to `file::write_whole`, which the DXF
  uses too.

### Not in it, and not known

- Dimensions, text, hatches and leaders are left out, and counted in the
  report. Lineweights and the line type scale of a single object have no
  place in this kind of DXF. A colour is one of 255.
- Whether LibreCAD and AutoCAD read the file is not known. The tests
  show that it is what the format was taken to be; the format was
  written down from memory, twice, by the same hand. `DESIGN.md` ("DXF")
  lists where that is least to be leant on: layer names with small
  letters and a dot, no `BLOCKS` section, line ends of one character.
- minicad does not open a DXF.

## 2026-12-09: `open` (not committed yet)

The second piece of the files round. A saved drawing can be opened, and
comes back as it was saved.

### Added

- `open NAME` reads `NAME.mcad` and puts its drawing in the place of the
  one in the window. It reports `Opened NAME.mcad (11 objects)`, and
  what was replaced: `, in place of the 3 objects that were drawn`.
  The name is taken as `save` takes it.
- The drawing is the one that was saved: every object under its own
  number, every coordinate to its last bit, layers, styles and
  properties, and every dimension, hatch and leader tied as it was.
  Saved again at once it is the same file byte for byte. Worked on, it
  goes on as the saved one would have: a hole that is moved takes its
  leader and its hatch along.
- It is shown whole, as `zoom extents` shows it, in the drawing area the
  layer panel and the style panel it brings leave. Nothing is selected,
  and `@` is measured from the origin.
- A file is read to its end before anything in the window is changed. A
  file that is broken anywhere is refused with its name, the line and
  what is wrong there, and the drawing, the selection and the view stay
  as they were. The command goes on asking for a name and the rest of
  the typed line is dropped.
- Refused: a file that is not there, is a folder or is not text; one
  that does not begin `minicad drawing 1`, with a later format named as
  one; one that was cut short anywhere; a line the format has not got
  or in the wrong place; a word missing, wrong or left over; `inf`,
  `NaN` and numbers too large to hold.
- Refused also, by the rules the commands themselves apply: an object
  on a layer the file has not got, two objects with one number, a
  radius or a text height of 0 or less, a polyline of one corner, a
  hatch with no outline or no spacing, a text with a character the font
  has not got, a leader of one point, a layer name or a style setting
  that cannot be, a lineweight not on the list.
- Read the same: either kind of line end, a byte order mark, spaces at
  the ends of lines and more of them between words, empty lines.
- `docs/open.png` ([picture](docs/open.png)): the bracket of
  `examples/leader.cmd`, saved by one run and opened by another.

### Fixed

- A view whose origin is far off to the right of the window brought the
  program down: `line -1000000,0 -999990,0` and `zoom extents` ended it
  with `range start index 115200064 out of range`. `Canvas::fill_rect`
  and `tint_rect` began a row beyond the end of the picture for a
  rectangle wholly to the right of it; they now draw nothing. It was
  there before files and had nothing to do with them, but `open` shows
  a drawing whole, so a drawing far from the origin would have ended
  the program as it was opened. Found by the test that opens damaged
  files.

### Changed

- `save` now writes its file at the word that names it, where it used
  to hand the text on to be written once the typed line was done. The
  report stands where the word was, and `save a open a` on one line
  reads what was just written. `Effect::Save` is gone.
- A save that cannot be written is a refused answer like any other: it
  now goes on asking for a name, and its report ends `Nothing is saved,
  and a file of that name is as it was.` The rest of the line is
  dropped as before, a `quit` with it; the line `Not quitting: the
  drawing is not saved.` is no longer said.
- Where `save` asks for a name, a word typed by itself that names a
  command is now that command. It used to be the name, so that `save
  plate` typed again after a refusal wrote `save.mcad`. On the line of
  `save` the word after it is still the name.
- `help` names `open`. To make room, `scale` is listed without its
  short name `sc`, and `break` has moved up a line.
- `DESIGN.md`: the Saving section says when a file is written as it
  now is, and an Opening section follows it.

### Decided on the way, and easy to change

- `open` replaces the drawing in the window without a question, as
  `quit` ends without one. There is no record yet of whether a drawing
  has changes that are not saved, by which to ask only when it matters.
- An opened drawing is shown whole, since the view is not in the file.
- `open` leaves the drawing exactly as its file has it, and does not
  bring it up to date as every other word does. A drawing can be saved
  with something waiting (16 of the 650 states the examples pass
  through are), and that waits for the next word as it did when it was
  saved.
- What `open` checks is that the file is the format and that the
  drawing can be drawn and worked on. It does not check that it makes
  sense beyond that: a dimension attached to an object the file has
  not got is taken, and comes loose at the next word.
- A later format is refused, not read as far as it is understood.
- Tabs between words are not taken for spaces.

### Not done, now listed in `FEATURES.md`

- A file named when the program is started.
- A question before `open` replaces a drawing with unsaved changes,
  with the one before quitting.
- A file checked for making sense beyond what the program needs.

### Inside

- `drawing/file.rs`: `Drawing::from_file_text`, `Fault` (a line and a
  sentence), `file::open`, `file::save`. The reader takes a flag for
  whether the drawing has to be sound; without it anything the format
  can say is read, which only the tests of the format use.
- The reader that was kept in the tests is gone: the tests read with
  the one the program has.
- `Cmd::Open`, `Active::Open`; `Commands::open_from`, `save_as`,
  `command_for_name`, `take_fitted`; `drawing_path`; `FIT_MARGIN`.
- `App::handle` fits an opened drawing again if the panels it brings
  change the drawing area.
- `tests/drive_save.sh` goes on to open a file.

### Checked

- Every example script, after the scripts it follows: the drawing
  written and read as `open` reads it after every line (650 drawings),
  each found sound and the same to the bit.
- The 18 examples that follow others, each played twice, straight on
  and with a save and an open in between: the same file and the same
  history after every line.
- Six drawings opened in a window that has seen nothing: drawn as in
  the window they were saved from, to the pixel.
- About 120 refusals by their line and sentence; the bracket cut after
  each of its bytes; 4000 files damaged at random, each refused or
  drawn without the program going down.
- With the reader made to forget what a leader's arrow is on, or how a
  dimension was, six tests fail each time; with the second fit taken
  out, the test of the view fails. All three were put back.
- In the real window: a file saved by one run opened by another to the
  same bytes and the same picture; five broken files refused with the
  window as it was to the pixel; `xdotool` typing `open` after a
  refused one.
- 797 unit tests and 75 real-window tests, up from 789 and 73.

## 2026-12-09: `save`, and a file format of minicad's own (not committed yet)

The first piece of the files round. A drawing can be written to a file;
opening one comes next.

### Added

- `save NAME` writes the drawing to `NAME.mcad` and says `Saved
  NAME.mcad (14 objects)`. `save` alone asks for the name. `.mcad` is
  put after the name unless it ends in it; a path is taken as typed.
- The file is text, in a format of minicad's own, version 1. It holds
  everything the drawing holds, as it stands: the objects in the order
  drawn, each with the number it keeps, its layer and what it has of
  its own; what each dimension is attached to, each hatch tied to and
  the arrow of each leader on, with how each was when it was last
  brought up to date; the layers, the dimension styles, which of each
  is current, and the line type scale.
- Every number is written as the shortest text that reads back as the
  same value to the last bit. A negative zero is written `-0`.
- A file is written whole or not at all: to `NAME.mcad.part` first,
  which takes the name once all of it is on the disk. A save that
  fails leaves the file that was there as it was.
- A save that cannot be written says why, counts as a refused line in
  a script, and takes whatever the line asked for after it with it:
  `save plate quit` does not quit when the save failed, and says `Not
  quitting: the drawing is not saved.`
- A name that ends in `.dxf` or `.png` is refused with the reason, and
  the command goes on asking.

### Changed

- `help` names `save`, before `quit`. To make room its second line no
  longer begins with `Edit:`, and `chamfer` has moved up onto it.
- `README.md` has a section on saving where it said `There is no saving
  yet.`
- Known limits in `DESIGN.md` no longer say that layers and the line
  type scale are not saved.

### Decided on the way, and easy to change

- The file name ends in `.mcad`.
- A file of the same name is replaced without a question, and the
  report says `in place of the file that was there`. There is no
  notion yet of the file a drawing belongs to, by which a save over
  one's own file could be told from a save over another drawing.
- The file is the drawing as it stood at the word that named it. What
  the rest of the typed line draws is not in it, though the report of
  the save comes after that line's other reports.
- The view, the selection and the drafting aids (`osnap`, `snap`,
  `ortho`, `polar`, `lwdisplay`) are not in the file: they are the
  window's.
- Nothing in the file is left out to be worked out again when it is
  opened, not even the copies a dimension, a hatch and a leader keep
  of how things were, which nearly always equal what is there. A
  dimension carries the settings of its style in full, as it does in
  the program. The file is longer for it and needs no rule about what
  may be made again.
- Layers and styles are meant by their place in the file, objects by
  the number they keep. Names and text are between quotes.
- `save` is not repeated by Enter and has no short name.

### Not done, now listed in `FEATURES.md`

- Opening a saved drawing, by `open` and by a name given when the
  program is started.
- `save` alone under the last name; the name shown in the window.
- A file name with spaces.
- A question before a file is replaced by a drawing that did not come
  from it.
- The view and the drafting aids kept with the drawing.

### Inside

- `drawing/file.rs`: `Drawing::file_text`, `HEADER`, `EXTENSION`. It
  is a child of `drawing.rs` so that it can read what a drawing keeps
  to itself, and takes each thing apart with every field named.
- `Effect::Save { path, text, objects }`; `Cmd::Save`, `Active::Save`,
  `save_path` in `commands.rs`. `Commands` and `App` still write
  nothing to the disk.
- `main.rs`: `Session::save`, `write_whole`. A failed save stops the
  effects after it.
- A reader of the format is kept in the tests of `drawing/file.rs`
  only. It is not the `open` command: it stops at the first thing it
  does not know and says nothing a person could use.
- `tests/drive_save.sh`.

### Checked

- A drawing written and read back by the reader in the tests is the
  drawing that was written, with every field compared and a zero told
  from a negative zero: after every line of each of the 62 scripts in
  `examples/`, each played after the scripts it follows (650
  drawings), and for 400 drawings put together at random with any
  numbers and any characters in them.
- With the writer made to write a negative zero as `0`, four of those
  tests fail, the examples among them; with `followed` written wrong,
  four fail. Both changes were taken out again.
- In the real window: the bracket of `examples/leader.cmd` saved at
  two sizes of window gives the same file byte for byte; saves that
  cannot be written; and `xdotool` typing `save` in the window, with
  a failed save and `quit` on one line leaving the window open.
- 789 unit tests and 73 real-window tests, up from 779 and 70. Of
  three runs of the window tests, one failed
  `a_leader_is_drawn_and_its_hole_moved_with_the_real_mouse`, an
  `xdotool` test this entry does not touch; the same test then passed
  four times by itself and in the next run of all of them. What it
  tripped over was not found out.

## 2026-12-09: the dimensions, text, hatching and leaders round wrapped up (`12718f2`)

The round is the six entries below this one: linear and aligned
dimensions with `stretch`; radius, diameter and angle dimensions with
`rotate` and `scale`; dimension styles (those three in `12ff937`); text
(`143d5f1`); hatching (`5a35a38`); and leaders (`12718f2`), committed
with this entry. No code is changed here.

### What the round added

- Dimensions: `dim` across, up or aligned, `dimradius`, `dimdiameter`
  and `dimangular`. The number is worked out from the drawing each time
  it is drawn, and a dimension is attached to what it measures, so it
  follows a move, a stretch, a trim or a scale.
- Dimension styles: `dimstyle`, with arrow size, text height, gap,
  decimals and units (millimetres or inches, decimal or fractional), and
  a panel for them.
- `stretch`, `rotate` and `scale`.
- Text: a stroke font inside the drawing, `text`, `mtext` for a note of
  several lines, and `textedit`.
- Hatching: `hatch` finds the area a point is in, leaves holes clear,
  rules it with lines or fills it, and stays tied to its boundary. An
  area that is open is refused with its gaps named and ringed.
- Leaders: `leader`, an arrow on a shape, one or two more points and a
  note, in the current dimension style, tied to the shape so that the
  leader and its note go where the shape goes.

### Checked

- The whole suite, run again at the end: 779 unit tests and 70
  real-window tests pass, and the build gives no warning. Nothing failed,
  so nothing was fixed. The round began at 535 and 46.
- Each of the 62 scripts in `examples/` is played by a test (60 by the
  window tests, `picking.cmd` and `hatch-stretched.cmd` by unit tests),
  and each of the 17 `tests/drive_*.sh` is run by a window test. The
  round began with 41 scripts and 11 drivers.
- `FEATURES.md` against what the round built: each piece was ticked as
  it was made (199 boxes ticked, 130 before the round), so no box
  changed now.
- Four of the open boxes tried in the program, to see that they are
  open: `mirror` is no command; `dimangular` pointed at an arc is
  refused; `undo` after a leader and after a `rotate` is no command; a
  line of a script that begins with `#` is skipped where a text is asked
  for.

### Changed

- Section 6 of `FEATURES.md` is headed `Dimensions, text, hatching and
  leaders`; it was `Dimensions and text`.
- Two sentences under Known limits in `DESIGN.md` were out of date and
  are put right: `undo` is inside eleven commands, not only `line` and
  `polyline`, and of `rotate`, `mirror` and `scale` only `mirror` is
  missing.

### Not done, now listed in `FEATURES.md`

Listed already, each when its piece was made: the angle an arc spans
and angles of more than 180 degrees; a leader note of several lines; the
fill, angle or spacing of a hatch changed afterwards. With them, what
the six entries below name under this heading.

Newly listed, in twelve new boxes and one that was widened. Each of
these was written down in `DESIGN.md` or in an entry below as a limit
or a choice, and had no box:

- Undo for `rotate`, `scale`, `stretch`, a dimension, a text, a
  `textedit` and a change to a dimension style; a hatch is taken back
  only until `hatch` ends, and a leader not at all once its note is
  typed.
- `help` with room for every command and its short name. Short names
  were left out of its six lines four times in this round.
- A dimension on a corner that two objects share follows the one drawn
  first, and a width measured to the corner of two separate lines reads
  less once `fillet` rounds that corner.
- Dimensions are laid out again whenever they are drawn or pointed at:
  5 ms a mouse move with 2000 of them.
- Two arcs of one circle are not told apart when a radius or a diameter
  looks for its arc after a join or an explode.
- An angle with one of its lines deleted keeps the end on a shared
  corner attached to the line that is left.
- A unit for the drawing: a style in inches takes it to be in
  millimetres.
- A number is rounded from the 9 decimals `list` shows, not from the
  whole measurement.
- The dimension style panel leaves the layer panel rows for eight layers
  where it had nineteen.
- The style of a leader, with that of a dimension, in `match` and the
  properties panel.
- In a script, a text that begins with `#` or `!` has to be on the line
  of its command.
- A ruling that has grown past 5000 lines is drawn with every second or
  third line.
- An arrowhead is drawn its full length on a first stretch of a leader
  that is shorter than it.

## 2026-12-09: leaders (`12718f2`)

### Added

- `leader` (`le`): a note with an arrow to a shape. The shape is pointed
  at, then the next point of the line is given, then one more or Enter,
  then the note, which is the rest of the typed line as it is. `leader
  49,-3 58,-12 62,-12 Ø8 THRU 2 PLACES` on one line does the same; with
  one point after the arrow the word `note` goes on to the note. `undo`
  takes a point back.
- The arrow lands on the point of the shape's outline nearest the click
  or the typed point. A snap in reach that is on a shape is taken
  exactly. A typed point means the nearest line, arc, circle or
  polyline, however far, past any text, dimension or hatching.
- The leader is drawn in the current dimension style: the arrowhead as
  long, the note as high and the gap before the note as wide as the
  style says. It stays in that style, changes when the style does, and
  `dimstyle put`, `dimstyle list` and `dimstyle delete` treat it as they
  treat a dimension, counting it as a leader.
- The note is level, beside the last point: to its right, or ending at
  it when the line comes from the right.
- While the shape is asked for, the one under the mouse is marked; then
  the leader is shown dashed to the next point, and with its note while
  that is typed.
- The arrow is tied to the shape. Moved, scaled, rotated or stretched,
  the shape takes the whole leader along by as much as the arrow point
  went; a move takes it by the same amount to the digit. A trim or an
  extend that leaves the spot leaves the leader; one that cuts the spot
  away takes the arrow to the new end. Broken, exploded, joined or with
  a corner rounded, the shape keeps its leader on the piece that has
  the spot.
- A leader moved on its own keeps its arrow on the shape and has the
  rest where it was put, and says so. Copied or arrayed with its shape,
  the copy is tied to the copy. When the shape is deleted the leader
  stays as drawn, tied to nothing, and says so once.
- `textedit` pointed at a leader, or started with one selected, asks for
  the new words of its note.
- `list` prints a leader with its note, its points, its length, the
  sizes its style gives it, and the object its arrow is on.
- `examples/leader.cmd` ([picture](docs/leader.png)): the hatched
  bracket with a leader to the hole in its strap.
  `examples/leader-moved.cmd` ([picture](docs/leader-moved.png)), played
  after it: the hole moved 12 to the left, the leader with it.
  `examples/leader-clicks.cmd` ([picture](docs/leader-clicks.png)): two
  leaders drawn with the mouse, a bore moved, a third leader begun.
  `examples/leader-refused.cmd`: nineteen refusals; exit status 1 on
  purpose.

### Changed

- `help` names `leader`. To make room its first line no longer begins
  with `Draw:`; the second still begins with `Edit:`.
- `dimstyle put` with nothing it can change now says `only a dimension
  or a leader has a style`, where it said `only a dimension has a
  style`.
- `textedit` pointed at an object that is neither a text nor a leader
  says that it changes what `text` and `mtext` have written `and the
  note of a leader`.

### Decided on the way, and easy to change

- An arrow has to be on a line, an arc, a circle or a polyline. A click
  on a text, a dimension, a hatch or another leader, with no shape in
  reach, is refused; a click on empty space says `Nothing there.`
- A typed arrow point means the nearest shape however far, as a typed
  point does for `dimradius`. Of two shapes equally near, the one drawn
  later.
- The whole leader goes along with its shape. It is not pulled out of
  shape with the note left where it was.
- The same holds for `stretch` when only the arrow point is in the box
  with the side it is on: the note goes along. With a bend or the note
  in the box and the shape out of it, those points move and the arrow
  stays.
- A leader moved alone keeps its arrow where it was on the shape. If it
  is moved so that its arrow point is again on the shape (slid along a
  side), the arrow is taken to be there.
- The note is one line and always level; `rotate` leaves it level.
  `scale` leaves the arrowhead and the note at the sizes of the style.
- An arrowhead is drawn its full length also on a first stretch that is
  shorter than it.
- `textedit` on a leader changes the words and ends; the height is the
  style's.

### Not done, now listed in `FEATURES.md`

- A note of several lines, a level stretch added by itself, other
  arrowheads.
- A leader that points at nothing or at a text; one tied again after its
  shape was deleted.
- An arrow that goes back when the trim that cut its spot away is
  undone inside `trim`.
- Leaders shown following in the dashed outline of a move or a stretch.

### Inside

- `leader.rs`: `Spot` (a side of a shape and how far along it),
  `nearest`, `at`, `shift` (a shape moved as a whole, and by how much),
  `went` (where the spot is once the shape has changed), `fault`.
- `dimension::leader_layout`, `leader_text_at`.
- `Entity::Leader { points, text, style }`; `Entity::is_leader`;
  `annotates`, `style` and `restyle` cover it. `Drawing::tie_leader`,
  `leader_on`, `leader_notes`; `follow` brings leaders up to date after
  hatches (`follow_leaders`); `tie_copies` ties a copy to the copy of
  its shape.
- `commands/leaders.rs`: `Cmd::Leader`, `Active::Leader`.
- `Drawing::pick_text` takes leaders too, for `textedit`.
- `tests/drive_leader.sh`.
- 779 unit tests and 70 real-window tests, up from 747 and 66.

## 2026-12-09: hatching (`5a35a38`)

### Added

- `hatch` (`h`, `bh`): a point, clicked or typed, and the area it is in
  is hatched; then the next, until Enter. `hatch lines angle 135 spacing
  2 30,3` on one line does the same.
- The area is found from the point: as far as the lines, arcs, circles
  and polylines that can be seen shut it in. They may cross, touch or
  meet end to end and may run on past where they meet. Whatever is
  closed inside the area is left clear, with all that is inside it.
- `solid` fills the area in; `lines` rules it, at the angle `angle`
  gives and as far apart as `spacing` gives, measured square to the
  lines. What is set stays set: lines at 45 degrees, 3 apart, to begin
  with. `undo` takes back the last hatch of this run.
- Before a click, the outline of the area the mouse is in is shown
  dashed, holes and all.
- A hatch is tied to the objects its outline runs along and is worked
  out again from them after every word and click. A hole scaled or
  moved, an outline stretched, trimmed or extended: the hatch follows.
  Moved, rotated or scaled with its boundary it goes along (`rotate`
  turns its lines, `scale` spreads them); copied or arrayed with it, the
  copy is tied to the copies. A boundary exploded, joined, broken or
  filleted keeps its hatch.
- An area that is not closed is refused, and the message gives each gap:
  how wide, and from the end of which object to what. The gaps are
  ringed in red in the drawing until the next point or the end of the
  command.
- `list` prints a hatch with its fill, its area, how many sides and
  holes its outline has, how many lines it is drawn as, and what it is
  tied to.
- `examples/hatch.cmd` ([picture](docs/hatch.png)): the bracket with its
  strap ruled round the hole of diameter 8 and the part under the leg
  filled in. `examples/hatch-scaled.cmd`
  ([picture](docs/hatch-scaled.png)), played after it: the hole scaled
  to 10. `examples/hatch-stretched.cmd`
  ([picture](docs/hatch-stretched.png)), after that: the strap pulled
  out by 12. `examples/hatch-clicks.cmd`
  ([picture](docs/hatch-clicks.png)): three areas hatched with the
  mouse. `examples/hatch-refused.cmd` ([picture](docs/hatch-gap.png)):
  eighteen refusals, the last a gap that is ringed; exit status 1 on
  purpose.

### Changed

- A word that follows `layer` and its option on one line is the name of
  a layer, whatever else it could be. `layer delete HATCH`, with no
  layer of that name, used to say so; since `hatch` became a command it
  would have started that command instead. The same goes for the layer
  the objects of a deleted layer go on: after a layer that has objects,
  the next word of the line is that layer. Typed by itself at the
  prompt, the name of a command still starts the command.
  `examples/layers-housekeeping.cmd` says what it said.
- A click within reach of a hatch and of another object means the other
  object, and a typed point as near to both does too.
- `help` names `hatch`. To make room its first line no longer gives the
  short names of `circle` and `arc` (`c`, `a`), which work as before.

### Decided on the way, and easy to change

- A hatch whose boundary is opened is left as it is drawn and stays tied:
  it follows again once the same objects shut an area in, so `undo`
  inside `trim` gives it back. Only when an object of its outline is
  deleted is it tied to nothing for good.
- A hole deleted is filled. A hole moved out of the area is no hole,
  and is one again when it is moved back.
- A hatch moved, rotated or scaled without its boundary stays in the
  boundary and says so; its lines go along, turn or spread.
- An object drawn inside a hatched area afterwards is not a hole in it.
- The lines are laid out from 0,0, so that hatches side by side line up.
- An area that has a hatch of the same fill already is refused; one of
  another fill is hatched over it.
- A ruling of more than 5000 lines across its area is refused.
- Two ends nearer than a billionth of the size of the drawing meet.
- Hatches are drawn first, under everything else. A selected solid one
  is tinted, not painted in the selection colour.
- A window takes a hatch when its whole area is inside; a crossing box
  takes a ruled one where a line of it is and a solid one anywhere in it.
- `stretch` moves a hatch whole when all of it is in the box, and
  otherwise leaves it to follow its boundary.

### Not done, now listed in `FEATURES.md`

- Changing the fill, angle or spacing of a hatch that is there.
- Named patterns, crossed lines, dashed lines; an origin for the lines.
- An area given by its objects; a hatch that takes in what is drawn in
  it later, or is tied again after an object of its outline is deleted.
- Text and dimensions kept clear of the lines of a hatch.

### Inside

- `region.rs`: `Map::of` cuts the shapes where they meet and walks the
  areas; `Area` (`loops` of `Piece`s, `size`, `holds`, `objects`);
  `Map::area_at`, `Map::gaps`.
- `hatch.rs`: `Fill`, `outline`, `Scan` (where a level line crosses the
  outlines), `inside`, `inner_point`, `strokes`, `lines_across`, `area`,
  `holes`.
- `Entity::Hatch { loops, fill, origin }`; `Entity::is_hatch`;
  `annotates` covers it. `Drawing::outlines`, `add_hatch`,
  `boundary_of`, `hatch_waits`, `hatch_notes`; `follow` brings hatches
  up to date before dimensions (`follow_hatches`, `area_again`).
- `commands/hatches.rs`: `Cmd::Hatch`, `Active::Hatch`;
  `Commands::hatch_gaps`; the map is kept between points and made again
  when the drawing differs.
- `render.rs`: `fill_area`, the ring round a gap; hatches drawn before
  the other objects.
- `tests/drive_hatch.sh`.
- 747 unit tests and 66 real-window tests, up from 694 and 62.

## 2026-12-09: text (`143d5f1`)

### Added

- `text` (`dt`): one line of text. It asks for the point it is written
  from, its height, the angle it reads at and then the text, and all of
  it fits on one line: `text 10,20 3.5 45 SLOT 4 WIDE`. Once the angle is
  known the rest of the typed line is the text as it was typed, spaces
  and all; no word of it is an option, a point or a command.
- `left`, `centre` or `right` before the point says which point of the
  baseline it is. The height and the angle can be pointed out: a point
  as far from the first as the text is high, and a point the way it
  reads, so two clicks on the ends of a line lay a label along it. Enter
  gives the height of the last text and no angle.
- `mtext` (`mt`): a note of several lines, one for each line typed,
  ended by Enter on an empty line. It is in the drawing from its first
  line on. Lines are 1.6 heights apart and justified about the point.
- `°`, `Ø` and `±`, typed as they are or as `%%d`, `%%c` and `%%p`. `ø`,
  `⌀` and `º` are taken for the signs they are typed for.
- The font of the drawing has the capitals, the small letters, the
  digits and the signs of a keyboard, in strokes, each as wide as it is.
  A character it has not got is refused by name.
- While it is typed, a text is shown dashed where it will be written.
- `textedit` (`ted`, `ed`): a text is pointed at (or is the one object
  selected), then `text` or `line 2` and new words, `add` and a line,
  `remove 2`, `height 5`, `angle 30` or `angle` and a point, `left`,
  `centre` or `right`, one after another until Enter.
- A text is selected, moved, copied, rotated, scaled, stretched,
  arrayed, deleted, listed, put on a layer and given properties like any
  object. `rotate` adds to its angle and `scale` multiplies its height.
- `list` prints a text with what it says, its point, justification,
  height, angle and width, and a note with a line for each of its own.
- `examples/text.cmd` ([picture](docs/text.png)): the bracket with a
  label written level over its slot and turned 45 degrees with the leg,
  and a note of five lines that is moved, scaled and changed.
  `examples/text-clicks.cmd` ([picture](docs/text-clicks.png)): a label
  laid along a line and a note placed with the mouse, and both changed.
  `examples/text-refused.cmd`: twenty-two refusals, exit status 1 on
  purpose.

### Changed

- `help` names `text`, `mtext` and `textedit`. To make room its first two
  lines no longer give the short names of `polyline`, `rectangle`, `trim`
  and `extend` (`pl`, `rec`, `tr`, `ex`), which work as before and are in
  the table of `README.md`.
- The window's own font has `±`, `ø` and `º`.
- The messages that refuse to break, offset, fillet or chamfer a
  dimension have one for a text beside them.

### Decided on the way, and easy to change

- A text of one line and a note are one kind of object: a line added to
  a text makes a note of it.
- The height is that of a capital. Lines of a note are 1.6 heights
  apart.
- A text turned half way round is upside down: it is not turned back to
  read from the left as the number of a dimension is.
- Enter with no text typed is refused and the command keeps asking; Esc
  leaves. For a note Enter ends it once it has a line.
- `textedit` refuses a change that changes nothing (the same words, the
  same height), as `rotate` refuses a turn of nothing.
- In `textedit`, `line` is the option, not the command `line`: any other
  command name typed there ends `textedit` and starts that command.
- A typed point given to `textedit` means the text nearest to it,
  however far, so that a script does not depend on the zoom.
- A window takes a text when what is written is inside it; a click finds
  it anywhere on one of its lines, a third of the height below the
  baseline included.

### Not done, now listed in `FEATURES.md`

- The old words put in the command line by `textedit` to be corrected.
- An empty line in a note, a note wrapped to a width, top and middle
  justification.
- Other fonts, accents, text styles.
- A snap onto the point of a text; its height and angle in the
  properties panel and in `match`; a note exploded into lines.

### Inside

- `stroke.rs`: the glyphs, moved from `dimension.rs` and written as
  strings of points read once into a table; `has`, `width`, `write`. The
  digits and the signs dimensions use are stroke for stroke as they
  were.
- `text.rs`: `Justify`, `Layout`, `layout`, `line_point`, `width`,
  `typed` (the codes), `fault`, `height_fault`, `turned`.
- `Entity::Text { at, height, angle, justify, lines }`; `Entity::is_text`,
  `annotates`, `written`, `strokes`; `Drawing::pick_text`. `annotates`
  takes the place of `is_dimension` where a dimension and a text are
  treated alike: snaps, line types, what a dimension command passes
  over.
- `commands/texts.rs`: `Cmd::Text`, `MText`, `TextEdit`, `Active::Text`;
  `Commands::writing`. `submit` hands the rest of a line to a command
  that asks for the words of a text (`words_at`, `text_takes_line`).
- `tests/drive_text.sh`.
- 694 unit tests and 62 real-window tests, up from 665 and 58.

## 2026-12-09: dimension styles (`12ff937`)

### Added

- Dimension styles. A style has a name and five settings: the length of
  the arrowheads, the height of the text, the gap between the dimension
  line and the text, a number of decimals, and units, which are
  millimetres or inches and decimal or fractional. Every dimension is
  drawn in one. `Standard` is always there and is how dimensions were
  drawn until now: arrow 3, text 3.5, gap 1, 9 decimals, mm decimal.
- `dimstyle` (`dst`), one option to a line as with `layer`: `new` and a
  name makes a copy of the current style; `set` says which style new
  dimensions are drawn in; `arrow`, `text`, `gap`, `decimals` and `units`
  take the name of a style and a value; `rename`; `delete`, with the
  style its dimensions take if it has any; `put` draws the selected
  dimensions in a style; `panel on`, `off` or `auto`; `list`. Alone it
  lists the styles and asks.
- A style changed is given at once to every dimension drawn in it, and
  the report says how many. A copy of a dimension is in the style of the
  original.
- Rounding is in the writing only. A dimension measures what its points
  say each time it is drawn; its style rounds that to write it, a half
  going up, in decimal on the number as `list` shows it. With more
  decimals again the number is what it was. `list` gives both when they
  differ: `reads 56.9 (measures 56.911688245)`.
- Inches: the length divided by 25.4, with `"` after it. Fractions: a
  whole number and a fraction in its lowest terms, to the nearest of as
  many halvings as the style has decimals, so 4 is sixteenths: `2 5/8"`.
  An angle is in decimal degrees in every style.
- The dimension style panel, under the layer panel once the drawing has
  a style besides `Standard`: a row for each style, which a click makes
  the current one; the five settings of the current style, each between
  arrowheads that step it and with a value that is asked for when
  clicked; and the buttons New, Rename and Delete. Each click is the
  line of `dimstyle` it stands for.
- `list` names the style of a dimension once there is more than one
  style: `object 20 of 20, on layer DIMS, in style INCH: ...`.
- `examples/dimstyle.cmd` ([picture](docs/dimstyle.png)): the bracket
  dimensioned side by side in a style of millimetres to one decimal and
  a style of inches as fractions to a sixteenth with larger text and
  arrowheads; then the hole of each is scaled by 1.6 and the slotted leg
  of each rotated 15° further, as in `examples/dims-bracket.cmd`, and the
  dimensions follow in both styles: `Ø8` and `Ø5/16"`, `45°` and `45°`.
  `examples/dimstyle-clicks.cmd`
  ([picture](docs/dimstyle-clicks.png)): the panel worked by clicks.
  `examples/dimstyle-refused.cmd`: twenty-three refusals, exit status 1
  on purpose.

### Changed

- The layer panel is shown when the drawing has a dimension style
  besides `Standard`, as well as when it has a layer besides `0`: the
  dimension style panel is part of its column. `layer panel off` hides
  both.
- With the dimension style panel shown the layer panel is that much
  lower: at 1280 by 800 and three styles it has rows for eight layers
  where it had nineteen.
- `help` names `dimstyle` on its third line, which has lost its indent
  and the short name of `layer` to make room.
- The messages of a radius or an angle that has come loose give what it
  reads as its style writes it.

### Decided on the way, and easy to change

- The drawing is taken to be in millimetres, so a style in inches
  divides by 25.4.
- "Gap" is the space between the dimension line and the text. The
  offsets of the extension lines are the same in every style.
- In a fractional style the decimals count halvings, as AutoCAD's
  precision does: one setting, not two.
- Zeros at the end of a number are not written, as before.
- A new style is not made the current one: `dimstyle set` does that, as
  `layer set` does for a new layer.
- After a name that cannot be, `dimstyle new` and `dimstyle rename` end;
  `layer new` asks again. Asked again, the next line of a script would
  be taken for the name.
- A change to a style redraws its dimensions on a locked layer like any
  others: it is the style that is changed, not the objects.

### Not done, now listed in `FEATURES.md`

- A setting of its own for one dimension; `match` and the properties
  panel for the style of a dimension.
- Zeros kept at the end, decimals of their own for angles, feet and
  inches, tolerances.
- The offsets of the extension lines as settings, and a scale for a
  whole style.

### Inside

- `dimstyle.rs`: `Style`, `Named`, `Setting`, `Unit`, `Form`;
  `Style::length`, `degrees`, `stepped`, `text`; `size_fault`,
  `decimals_named`, `unit_named`, `name_fault`.
- The three dimension entities have a field `style`, a copy of the
  settings of their style with its number; `Entity::style`, `restyle`,
  `measures`. Every function of `dimension.rs` that writes a number or
  lays out a dimension takes the style; the constants `TEXT_HEIGHT` and
  `ARROW` are gone. The strokes gained a space, `/` and `"`.
- `Drawing`: `dim_styles`, `dim_current`, `style_now`, `styled`,
  `find_style`, `style_of`, `drawn_in`, `add_style`, `set_dim_current`,
  `rename_style`, `set_style`, `put_in_style`, `remove_style`. `Filing`
  holds the styles and the settings of each dimension, so a refused line
  puts them back.
- `commands/dimstyles.rs`: `Cmd::DimStyle`, `Active::Style`,
  `style_click`, `setting_click`, `style_button`; `Commands::preview`
  shows a dimension in the style that was current when its command
  began.
- `app.rs`: `Layout::with_panels` and `Layout::styles`; `style_rows`,
  `setting_rows`, `style_buttons`. `render.rs`: `draw_styles`, and
  `draw_button` shared with the layer panel. `listing::reading`.
- `tests/drive_dimstyle.sh`.
- 665 unit tests and 58 real-window tests, up from 622 and 54.

## 2026-12-09: radius, diameter and angle dimensions, rotate and scale (`12ff937`)

### Added

- `dimradius` (`dra`) and `dimdiameter` (`ddi`): a circle, an arc or an
  arc side of a polyline is pointed at, then the text is placed. The
  number has `R` or `Ø` before it. The line lies along the way from the
  centre to the text: outside the circle a radius runs from the circle to
  the text and a diameter right across it; inside, a radius runs from the
  centre. An arc is carried on to an arrowhead that lies past its end.
- `dimangular` (`dan`): two lines or straight sides of polylines are
  pointed at, then the arc is placed, and the place says which of the
  four angles between them is measured. After Enter, or `c`, a corner
  and a point on each side are given instead. The number is in degrees,
  to 9 decimals, with `°` after it, outside the middle of the arc.
- Both stay attached. A radius or a diameter is tied to the circle or arc
  itself and reads its radius as it now is; after a join, an explode or
  another rounded corner it goes to the arc with the same centre and
  radius; when that is deleted it stays, reads what it read, and the
  report says so. An angle is tied by four points, two on each line, by
  the rules the points of `dim` have, and remembers which of the four
  angles it is by the way along each line from the corner.
- Lines made parallel after the angle was drawn leave the dimension its
  number, 0° or 180°, without an arc, until they are no longer parallel.
- The text of a radius goes along with its circle and stays outside it
  when the circle grows; the arc of an angle stays as far from the corner
  and as far round in proportion.
- `rotate` (`ro`): the selection turned about a base point by a typed
  angle, or by a point in that direction, shown dashed before the click.
  `scale` (`sc`): the selection made so many times the size about a base
  point. Both ask what to act on first if nothing is selected.
- `list` on these says what they read, their centre or corner, and what
  they are attached to.
- `examples/dims-bracket.cmd` ([picture](docs/dims-bracket.png)): a
  slotted bracket with a radius, a diameter and an angle, and a copy of
  it whose hole is scaled and whose leg is rotated, with the dimensions
  following: Ø5 becomes Ø8 and 30° becomes 45°.
  `examples/dims-bracket-clicks.cmd`
  ([picture](docs/dims-bracket-clicks.png)): the same kinds by clicks.
  `examples/dims-bracket-refused.cmd`: twelve refusals, exit status 1 on
  purpose.

### Changed

- `dim` pointed at a circle now names `dimradius` and `dimdiameter` in
  its refusal, where it said they were not built.
- When `dim` asks for an object, a click on a spot where a dimension lies
  on something that can be measured takes that, and so does a typed point
  that is on both. Before, the dimension was taken and refused.
- `help` names `dra`, `ddi`, `dan`, `rotate` and `scale`. To make room in
  its six lines, `list`, `zoom`, `pan`, `delete`, `fillet`, `chamfer`,
  `properties` and `match` are shown without their short names, and
  `chamfer` is on the third line.
- The window's font has `Ø`.
- What is kept beside a dimension has room for four ties where it had
  two, and keeps the dimension as it was last brought up to date in place
  of three points (`Hold`); `Drawing::ties` gives four.
- The test that plays every example alone expects layers from
  `dims-bracket.cmd` too.

### Decided on the way, and easy to change

- An angle is one of the four between two lines, a corner and two points
  included: never more than 180 degrees.
- A radius or a diameter is a kind of dimension of its own, tied to a
  whole circle or arc, and not two points: the number is the object's own
  radius, and stays right when the object is scaled.
- Deleting one of two lines that share a corner leaves the corner end of
  the angle attached to the line that is left, by the rule for points.
- `rotate` and `scale` refuse a turn of nothing and a factor of 1.

### Not done, now listed in `FEATURES.md`

- The angle an arc spans, and angles of more than 180 degrees.
- A centre mark, level text on a bent line, a number moved along its arc.
- `mirror`; `rotate` and `scale` by reference.
- A dimension style, as before.

### Inside

- `Entity::Radial`, `Entity::Angular`, `Curve`, `On::Round`, `On::Side`;
  `Entity::drawn`, `reads`, `is_dimension`, `curve_on`, `curves`.
- `Drawing::follow` for the three kinds, `curve_now`, `text_after`,
  `arc_after`, `tie_to_curve`, `pick_to_measure`;
  `select::nearest_to_measure`.
- `dimension.rs`: `round_layout`, `angle_layout`, `corner`, `sector`,
  `angle`, `arc_of`, `place_in_angle`, `placed_in_angle`, and the strokes
  of `R`, `Ø` and `°`.
- `array::turned`, `array::scaled`; `intersect::crossing` is public.
- `commands/dims.rs`: `round_pick`, `round_place`, `angle_pick`,
  `angle_point`, `angle_place`, `turn`, `resize`; `Cmd::DimRadius`,
  `DimDiameter`, `DimAngular`, `Rotate`, `Scale`; `Active::DimRound`,
  `DimAngle`, `Turn`, `Resize`; `Edit::Rotate`, `Edit::Scale`.
- `tests/drive_dim_angles.sh`.
- 622 unit tests and 54 real-window tests, up from 580 and 50.

## 2026-12-09: linear and aligned dimensions, and stretch (`12ff937`)

### Added

- `dim` (`dli`, `dimlinear`): two points, then where the dimension line
  goes. Put above or below the points it measures across, beside them
  up; `h`, `v` and `a` say level, upright or aligned instead, at any
  prompt. `dal` (`dimaligned`) starts aligned. After Enter at the first
  prompt, or `o`, a line, an arc or a side of a polyline is pointed at
  and its two ends are measured.
- The number is not stored: it is the distance between the two points
  whenever the dimension is drawn or listed, to 9 decimals with no zeros
  at the end, and across and up it is taken in decimal.
- A dimension stays attached. Each point is tied to the end, corner or
  centre it is exactly on, of an object that is known by a number it
  keeps for good and not by its place in the drawing. After every word
  and click each tie is looked up again: the point goes where its end,
  corner or centre went; stays, on the piece that has it, after a break,
  a trim through the middle, an explode or a join; goes to the nearer new
  corner, and of two equally near to the one that keeps the number, when
  its corner is rounded or cut off; and comes loose, with a report and
  the dimension left where it is, when what it was on is deleted and
  nothing else is on the spot.
- The dimension line goes along with a shape that is moved, selected or
  not, and stays where it was put when the shape is only stretched; an
  aligned one stays as far beside its two points as it was.
- A dimension copied or arrayed with what it measures is attached to the
  copies. Turned a quarter in an array, across becomes up.
- `list` on a dimension says what it reads, its points, its dimension
  line and what each point is attached to, or that it is free.
- `stretch` (`str`): the two corners of a box, a base point and a second
  point. Ends, corners and centres in the box move; an arc with one end
  in it is left and named; what is locked is left and counted. What would
  move is shown dashed.
- `examples/dims.cmd` ([picture](docs/dims.png)): a plate with four
  dimensions, and a copy of it moved and stretched with its dimensions
  following. `examples/dims-clicks.cmd`
  ([picture](docs/dims-clicks.png)): the same kind of thing by clicks.
  `examples/dims-refused.cmd`: ten refusals, exit status 1 on purpose.

### Changed

- `help` names `dim` and `stretch`. To make room, `break` is on its third
  line, `shot` is on the first and `quit` ends the third, the first line
  has one space between commands, and `rectangle` is shown with its short
  name `rec`.
- The test that plays every example alone now expects layers from
  `dims.cmd` as well as from `layers.cmd`: it puts its dimensions on one.

### Decided on the way, and easy to change

- Deleting what a dimension is on leaves the dimension, with that point
  free, and says so. It does not delete the dimension: there is no undo
  for `delete`, and nothing that was not selected is removed.
- A point is attached wherever it is exactly on an end, a corner or a
  centre, typed points included; a typed point is still never moved.
- The number has up to 9 decimals, as `list` has for a length. The number
  of decimals belongs to a dimension style, which is not built.
- `stretch` has no one-letter name: `s` is an option of `polyline`, and
  typed in the middle of a polyline it must go on being refused there
  and not start another command.

### Not done, now listed in `FEATURES.md`

- Radius, diameter and angle dimensions; a style; letters for `text`.
- Points attached to the middle of a side or to a crossing, and a way to
  attach a free point again.
- Dimensions shown following in the dashed outline of a move before the
  click.
- `stretch` of an arc by one end, or acting on the selection.

### Inside

- `Entity::Dimension`, `src/dimension.rs` (`Measure`, `measure`, `feet`,
  `across_or_up`, `layout`, the digits).
- `Drawing`: `ids`, `holds` (`Tie`, `On`, and the points as last brought
  up to date), `tie_at`, `tie_to`, `tie_copies`, `follow`, `line_after`.
- `select::stretched`; `src/commands/dims.rs` (`attach`, `dim_pick`,
  `dim_place`, `stretch`); `Cmd::Dim`, `Cmd::DimAligned`, `Cmd::Stretch`,
  `Active::Dim`, `Active::Stretch`.
- `listing::attached`; `tests/drive_dims.sh`.
- 580 unit tests and 50 real-window tests, up from 535 and 46.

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
