# Hatching with the mouse: a click inside an area hatches it, and before
# the click the outline of the area the mouse is in is shown dashed. The
# lines starting with ! stand in for the mouse, in window pixels, so the
# view is set first: 4 pixels a unit with 0,0 at pixel 640,306 in the
# default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/hatch-clicks.cmd --shot hatch-clicks.png
zoom w -160,-76.5 160,76.5

# a plate with two holes, and beside it two circles that overlap
rectangle -140,-60 -20,40
circle -100,-10 20
circle -50,10 12
circle 60,0 40
circle 110,0 40

# a click in the plate, clear of both holes: the plate is ruled with the
# lines hatch starts out with, at 45 degrees and 3 apart, round the holes
hatch
!click 320 206
# solid, and a click where the two circles overlap: only that part is
# filled, the part that is inside both
solid
!click 980 306
# level lines 6 apart, and a click in the left circle outside the right one
lines
angle 0
spacing 6
!click 760 306
!enter

# the larger hole made half the size: a click on its edge selects it, and
# cen before a click near that edge takes its centre for the base point.
# The hatch of the plate closes in round it.
!click 320 346
scale
cen
!click 322 350
0.5
!esc

# what the three hatches are now: a click on a line of the first, in the
# second, and on a line of the third
list
!click 160 226
!click 980 290
!click 760 306
!enter

# hatch again, with the mouse in the right circle outside the left one:
# the outline of the area a click would hatch is shown dashed
hatch
!move 1160 306
