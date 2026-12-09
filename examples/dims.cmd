# A plate with its dimensions, then a copy of it moved and stretched: the
# dimensions of the copy follow it, and those of the original stay.
#   xvfb-run -a target/debug/minicad --script examples/dims.cmd --shot dims.png

# the plate: 100 x 60 with one corner cut off, and two holes
polyline 0,0 100,0 100,36 93,60 0,60 close
circle 20,30 6
circle 80,30 6

# dimensions go on a layer of their own
layer new DIMS green 0.18
layer set DIMS

# the width: two corners, then where the dimension line goes, 12 below
dim 0,0 100,0 @-50,-12
# the height: Enter, and the left-hand side is pointed at instead
dim
!enter
0,30
@-12,30
# from hole to hole: a snap word takes the nearest center
dim cen 20,30 cen 80,30 @-30,-16
# the cut corner, measured along it
dal 100,36 93,60 @12,6
layer set 0

# a copy of all of it, 110 lower: the copied dimensions measure the copy
select all
copy 0,0 @0,-110
select none

# 1. move the copy 150 to the right. Only the outline and the two holes
#    are selected; the four dimensions go with what they are attached to.
select 50,-110 20,-74 80,-74
move 0,-110 @150,0

# 2. stretch its right-hand end 25 longer: a box round the two right-hand
#    corners, a base point, and how far
stretch 245,-115 270,-70 250,-110 @25,0

# what the dimensions read now: the width and the cut corner of the copy,
# then the width of the original
list 200,-122
last
50,-12
!enter

select none
zoom extents
