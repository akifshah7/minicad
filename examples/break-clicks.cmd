# Break, explode and join with the mouse: a plate with a cross and a hole
# in it. The lines starting with ! stand in for the mouse, in window pixels,
# so the view is set first: 4 pixels a unit with 0,0 at pixel 640,306 in the
# default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/break-clicks.cmd --shot break.png
zoom w -160,-76.5 160,76.5

rectangle -100,-50 @200,100
line -70,0 50,0
line 0,-30 0,20
circle 60,20 20

# the level line broken where the upright crosses it: a click on the line,
# then a click near the crossing, which the int snap puts on 0,0 itself. The
# right button in place of a second point breaks at that one point, and the
# right button again says that is all.
break
!click 480 306
!click 643 303
!rclick 100 100
!rclick 100 100

# the plate taken apart: a click on it selects it, and explode makes four
# lines of it, which stay selected
!click 640 506
explode

# its left side dropped from the selection with Shift and a click, and the
# other three joined into one open polyline
!shiftclick 240 306
join

# what the clicks made: the three-sided polyline, the left side on its own,
# and the two pieces of the level line
!esc
list 0,-50 -100,0 -40,0 25,0
!enter

# break again, the circle picked and the point at its top given, with the
# mouse left at its left: the piece a click there would take out, the
# quarter counterclockwise from the first point to the mouse, is marked
break
!click 800 226
!click 880 146
!move 800 226
