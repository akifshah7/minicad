# Trim and extend with the mouse: two roads crossing inside a roundabout.
# The lines starting with ! stand in for the mouse, in window pixels, so the
# view is set first: 4 pixels a unit with 0,0 at pixel 640,306 in the default
# 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/trim-clicks.cmd --shot trim.png
zoom w -160,-76.5 160,76.5

line -70,20 70,20
line -70,-20 70,-20
line -20,-70 -20,70
line 20,-70 20,70
circle 0,0 60

# the boundaries: a box dragged to the left inside the circle is a crossing
# box, and takes the four lines it touches but not the circle round it. The
# right button says that is all.
trim
!press 760 186
!release 520 426
!rclick 100 100

# the middle of each line, between the two that cross it: the crossroads
# opens, and each line becomes two
!click 640 226
!click 640 386
!click 560 306
!click 720 306

# the circle is no boundary but is cut by the boundaries all the same: the
# pieces of it that lie across the roads to the east, the west and the north
!click 880 306
!click 400 306
!click 640 66
!rclick 100 100

# a stop line across the road to the east, drawn short and extended both
# ways to the edges of the road
line 30,5 30,15
extend
!click 760 250
!click 760 282
!rclick 100 100

# what the clicks made: the stop line, one piece of a road, and one of the
# three arcs left of the circle
list last -45,20 42.43,42.43
!enter

# trim again, with the mouse left over the piece of the circle across the
# road to the south: it is marked as what a click would cut off
trim
!move 640 546
