# The slotted bracket hatched: the strap ruled with lines, with its hole
# left clear, and the part where the leg lies over the strap filled in
# solid round the pivot hole. Neither area is an object: each is what the
# strap, the leg and a hole shut in between them.
#   xvfb-run -a target/debug/minicad --script examples/hatch.cmd --shot hatch.png
# With examples/hatch-scaled.cmd played after it the hole is made larger,
# and with examples/hatch-stretched.cmd after that the strap longer; the
# hatch follows both:
#   xvfb-run -a target/debug/minicad --script examples/hatch.cmd --script examples/hatch-scaled.cmd --shot hatch-scaled.png

# the bracket of examples/text.cmd, drawn as it ended up there: a strap
# with rounded corners and a hole 8 across, a leg with a slot in it turned
# 45 degrees about the pivot, and the label along the leg
rectangle -6,-6 60,6
fillet 4
58,-6 60,-4
58,6 60,4
!enter
circle 46,0 4
circle 0,0 2
rectangle -6,-6 66,6
polyline 30,-2 @24,0 a @0,4 l @-24,0 a close
layer new DIMS green 0.18
layer new TEXT yellow 0.18
layer new HATCH #6f8fa8 0.13
layer set TEXT
text centre 42,3 2.4 0 SLOT 4 WIDE
layer set 0
select 63,-6 40,-2 42,4
rotate 0,0 45
select none

# its three dimensions: the radius of a corner, the hole, and the angle
# between the strap and the leg
layer set DIMS
dimradius 59,-5 @14,-12
dimdiameter 46,4 @-8,-18
dimangular 40,6 39.6,31.1 @30<22.5

# the hatching goes on a layer of its own. First a point beside the pivot,
# where the leg lies over the strap: that area, which is inside both, is
# filled in solid, clear of the pivot hole.
layer set HATCH
hatch solid 1,3.5
!enter
list last
!enter
# then a point in the strap, to the right of the leg: the area it is in is
# shut in by the strap and, on the left, by the edge of the leg that
# crosses it, and the hole in it is left clear. Lines at 135 degrees, 2
# apart. list says what the hatch is and what it is tied to.
hatch lines angle 135 spacing 2 30,3
!enter
list last
!enter
layer set 0

zoom extents
