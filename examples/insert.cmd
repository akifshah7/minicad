# A block put into the drawing: a nut drawn once, kept as the block
# M6-NUT, and inserted on the four holes of a plate. `insert`, the name
# of the block and a point put the block there as one object, with its
# base point on that point and every part as far from it as it is from
# the base point in the block. An angle after the point turns the block
# about that point, as `rotate` would turn its parts.
#   xvfb-run -a target/debug/minicad --script examples/insert.cmd --shot insert.png

# the nut, drawn once on a layer of its own: a hexagon 16 across its
# corners and the hole through it, about 0,0
layer new NUTS yellow 0.35
layer set NUTS
polyline 8<0 8<60 8<120 8<180 8<240 8<300 close
circle 0,0 3

# kept as a block with the centre of its hole as the base point
select all
block M6-NUT cen 1,1
select none

# the plate beside it, on layer 0, and one of its four holes
layer set 0
rectangle 40,-40 160,40
circle 55,25 3.3

# the block is put on the hole that is drawn: cen takes the centre of the
# circle nearest the typed point, and the base point of the nut lands on it
insert M6-NUT cen 56,26

# then on a typed point, turned a quarter of the way round: the angle, in
# degrees and counterclockwise, comes after the point. The corner of the
# hexagon that was drawn 8 to the right of the hole is 8 above it, exactly
insert M6-NUT 145,25 90

# twice more by how far from the last one, turned half way round and a
# quarter of the way clockwise
insert M6-NUT @0,-50 180
insert M6-NUT @-90,0 -90

# insert typed by itself asks for the name, for the point and for the
# angle, and Enter where the angle is asked for leaves the block as it was
# made. This one goes on a point with digits to it: list shows the centre
# of its hole on 100.1,0.3 and every corner of its hexagon that far from
# where it was drawn
insert
m6-nut
100.1,0.3
!enter
list last

# an inserted block is one object: a point on its hexagon selects all of
# it, and it is moved and copied whole
select 108.1,0.3
move 100.1,0.3 100,0
copy 100,0 @0,20

# explode makes objects of the parts of the copy, each on the layer and
# with the look it had in the block; the other five stay blocks
select none
select last
explode
select none
zoom extents
