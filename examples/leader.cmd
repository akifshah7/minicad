# The slotted bracket with a leader to the hole in its strap: an arrow on
# the hole, a bend, a short level stretch and the note at its end.
#   xvfb-run -a target/debug/minicad --script examples/leader.cmd --shot leader.png
# With examples/leader-moved.cmd played after it the hole is moved, and
# the leader and its note go along:
#   xvfb-run -a target/debug/minicad --script examples/leader.cmd --script examples/leader-moved.cmd --shot leader-moved.png

# the bracket of examples/hatch.cmd, drawn as it is there: a strap with
# rounded corners and a hole 8 across, a leg with a slot in it turned 45
# degrees about the pivot, and the label along the leg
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

# two of its dimensions, the radius of a corner and the angle between the
# strap and the leg, and its hatching
layer set DIMS
dimradius 59,5 @14,12
dimangular 40,6 39.6,31.1 @30<22.5
layer set HATCH
hatch solid 1,3.5
!enter
hatch lines angle 135 spacing 2 30,3
!enter

# the leader, with the dimensions: 49,-3 is a point beside the hole, and
# the arrow lands on the point of the hole nearest to it. From there to
# 58,-12, on to 62,-12, and the rest of the line is the note. Its
# arrowhead and the height of its note are those of the dimension style.
layer set DIMS
leader 49,-3 58,-12 62,-12 Ø8 THRU 2 PLACES
# list says what it is and which object its arrow is on
list last
!enter
layer set 0

zoom w -20,-36 120,56
