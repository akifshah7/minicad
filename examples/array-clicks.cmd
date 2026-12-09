# Array with the mouse: six holes round a flange, then a key round it that
# is not turned. The lines starting with ! stand in for the mouse, in window
# pixels, so the view is set first: 4 pixels a unit with 0,0 at pixel
# 640,306 in the default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/array-clicks.cmd --shot array.png
zoom w -160,-76.5 160,76.5

circle 0,0 60
circle 45,0 5
rectangle 20,-4 @10,8

# six holes: a click on the hole selects it; for the center a click near the
# middle of the flange, which the cen snap puts on 0,0 itself; 6 is typed,
# and the right button twice takes 360 degrees and turned copies
!click 840 306
array p
!click 643 303
6
!rclick 100 100
!rclick 100 100

# what the clicks made: holes on a radius of 45, at 22.5 and 45 exactly
!esc
list 50,0 27.5,38.97 -17.5,38.97 -40,0 -17.5,-38.97 27.5,-38.97
!enter

# the key, four times round and not turned: with the mouse left near its
# lower left corner, which the end snap would give, the three copies that a
# click there would make are shown, each with that corner carried round
!click 760 300
array p
!click 643 303
4
!rclick 100 100
n
!move 722 320
