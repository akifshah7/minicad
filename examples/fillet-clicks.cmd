# Fillet and chamfer with the mouse: a plate with a cross in it. The lines
# starting with ! stand in for the mouse, in window pixels, so the view is
# set first: 4 pixels a unit with 0,0 at pixel 640,306 in the default
# 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/fillet-clicks.cmd --shot fillet.png
zoom w -160,-76.5 160,76.5

rectangle -100,-50 @200,100
line -60,0 40,0
line 0,-30 0,30

# radius 15 at the two right-hand corners of the plate: a click on each of
# the two sides at the corner. The right button says that is all.
fillet 15
!click 880 506
!click 1040 386
!click 1040 226
!click 880 106
!rclick 100 100

# the top left corner cut off, 10 along the top and 20 down the left side
chamfer 10 20
!click 400 106
!click 240 226
!rclick 100 100

# the two lines cross: a click on the right of one and on the top of the
# other keeps those pieces, joined by an arc of radius 10, and the pieces
# on the other side of the crossing go
fillet 10
!click 760 306
!click 640 226
!rclick 100 100

# what the clicks made: the plate, the two lines and the arc between them
list -100,-20 30,0 0,25 last
!enter

# fillet again, with the left side of the plate picked and the mouse left
# over its bottom side: both are marked, and the arc a click would make
# there is shown dashed
fillet 15
!click 240 386
!move 400 506
