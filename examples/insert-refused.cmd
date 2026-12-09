# What insert refuses, and what is refused of a block once it is in the
# drawing. Run after insert.cmd, which leaves five nuts on the plate, each
# an insert of the block M6-NUT. Every refusal says why, and nothing in
# the drawing changes. The script ends with exit status 1, as any script
# does that had a line refused.
#   xvfb-run -a target/debug/minicad --script examples/insert.cmd --script examples/insert-refused.cmd

# refused: there is no block of that name; the blocks there are, are named
insert NUT 100,0
!esc

# refused: the word after the name is no point. insert goes on asking
# for one, and Esc leaves it
insert M6-NUT here
!esc

# the nut on 55,-25, which was put in a quarter of the way round, is
# selected by the corner of its hexagon below its hole
select 55,-33

# refused: an inserted block is turned when it is put in, by the angle
# after its point, and rotate does not turn one that is in the drawing;
# the rest of the line is dropped with the command
rotate 55,-25 90

# refused: nor has it a size of its own
scale 55,-25 2

# refused: a block is not made of inserted blocks
block FOUR-NUTS 0,0

# refused: an array that turns its copies as they go round. array goes on
# asking, and n would carry the nut round as it stands; Esc leaves it
array p 100,0 4 360 y
!esc
select none

# refused: an inserted block is not offset or broken
offset 2 55,-33
!esc
break 55,-33
!esc

# refused: dim pointed at an inserted block. A dimension is attached to
# objects of the drawing, and the parts of a block are none; its two
# points can be given, and a snap finds the corners of the hexagon
dim
!enter
55,-33
!esc
