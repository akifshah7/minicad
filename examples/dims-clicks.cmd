# Dimensions with the mouse: a plate and a hole beside it, measured by
# clicks, and the plate then stretched. The lines starting with ! stand in
# for the mouse, in window pixels, so the view is set first: 4 pixels a unit
# with 0,0 at pixel 640,306 in the default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/dims-clicks.cmd --shot dims-clicks.png
zoom w -160,-76.5 160,76.5

rectangle -100,-40 @120,60
circle 80,-10 15

# the width: a click near each lower corner takes the corner itself, and a
# click below the plate puts the dimension line there
dim
!click 243 463
!click 716 468
!click 480 520

# the height: Enter, a click on the right-hand side, and a click beside it
dim
!enter
!click 720 340
!click 780 340

# from the upper right corner to the middle of the hole, along the line
# between them
dal
!click 722 228
!click 958 349
!click 900 240

# stretch: a box round the right-hand side by two clicks, a click on the
# lower right corner for the base point, and 20 to the right
stretch
!click 700 480
!click 740 200
!click 722 464
@20,0

# what the three read now
list -40,-53.5
!click 860 346
last
!enter

# a fourth, along the top: both corners clicked, and the mouse left above
# the plate, where a click would put the dimension line
dim
!click 243 229
!click 797 229
!move 520 170
