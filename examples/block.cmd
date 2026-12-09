# Two blocks made of what is drawn: a nut seen from above, and a slot with
# its label. A block is a copy of the objects that were selected, kept
# under a name with a base point; the objects themselves stay in the
# drawing as they are. The blocks are kept with the drawing and saved with
# it. insert puts one into the drawing: see insert.cmd.
#   xvfb-run -a target/debug/minicad --script examples/block.cmd

# a nut: a hexagon 20 across its corners and a hole of radius 3, about 0,0
polyline 10<0 10<60 10<120 10<180 10<240 10<300 close
circle 0,0 3

# both are selected and kept as the block M6-NUT. Its base point is the
# centre of the hole: cen takes the centre nearest the typed point
select all
block M6-NUT cen 1,1

# a slot 30 long and 10 wide, and its label
select none
polyline 30,-5 50,-5 a 50,5 l 30,5 a close
text 30,8 3.5 0 SLOT 30x10

# block typed with nothing selected asks for the objects first: a window
# round the slot and its label, then Enter
block
w 20,-12 80,16
!enter
# then for the name, and then for the base point: the middle of the slot
SLOT-30x10
40,0

# the nut is moved once its block is made: the block is as the nut was
select none
select w -11,-11 11,11
move 0,0 @0,40
select none
zoom extents
