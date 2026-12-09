# A slotted bracket with the radius of a fillet, the diameter of a hole and
# the angle between its two legs written on it. Then, on a copy of it, the
# hole is scaled and one leg is rotated, and the dimensions follow.
#   xvfb-run -a target/debug/minicad --script examples/dims-bracket.cmd --shot dims-bracket.png

# the fixed leg: a strap 66 by 12 with its right-hand corners rounded,
# a hole near that end and the pivot hole at 0,0
rectangle -6,-6 60,6
fillet 4
58,-6 60,-4
58,6 60,4
!enter
circle 46,0 2.5
circle 0,0 2

# the other leg and the slot in it: drawn level on top of the first, then
# both turned 30 degrees about the pivot
rectangle -6,-6 66,6
polyline 30,-2 @24,0 a @0,4 l @-24,0 a close
select 63,-6 40,-2
rotate 0,0 30
select none

# dimensions go on a layer of their own
layer new DIMS green 0.18
layer set DIMS

# the radius of the lower fillet: a point on the arc, then where the text
# goes, counted from the center of the arc
dimradius 59,-5 @14,-12
# the diameter of the hole: a point on the circle, then the text
dimdiameter 46,2.5 @-8,-16
# the angle between the legs: a point on the top of the fixed leg, a point
# on the lower side of the other, and a place for the arc inside the angle
# to measure, 30 from where the two sides meet
dimangular 40,6 46.3,19.8 @30<15
layer set 0

# a copy of all of it, 95 to the right: the copied dimensions measure the copy
select all
copy 0,0 @95,0
select none

# 1. the hole of the copy made 1.6 times the size, about its own center
select 141,2.5
scale 141,0 1.6
select none

# 2. the slotted leg of the copy turned 15 degrees further about the pivot
select 141.3,19.8 131.4,21
rotate 95,0 15
select none

# what the dimensions of the copy read now, then those of the original:
# each is pointed at with a point on its number
list 166.8,-11.9 129.9,-16.1 139.7,18.5
71.8,-11.9 35.5,-14.8 54,14.5
!enter

zoom extents
