# Offset with the mouse: a plate with a hole and a slot, and a border round
# each. The lines starting with ! stand in for the mouse, in window pixels,
# so the view is set first: 4 pixels a unit with 0,0 at pixel 640,306 in the
# default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/offset-clicks.cmd --shot offset.png
zoom w -160,-76.5 160,76.5

rectangle -100,-50 @200,100
circle -50,0 20
polyline 20,-10 @40,0 a @0,20 l @-40,0 a close

# 5 from each: a click on the object, then a click on the side of it the
# copy is to be on. Inside the plate, outside the hole, outside the slot.
# The right button says that is all.
offset 5
!click 640 506
!click 640 470
!click 520 306
!click 560 306
!click 800 266
!click 800 250
!rclick 100 100

# a centre line for the hole: a line above the plate, and a copy of it
# through the centre of the hole. The point a copy goes through is a point
# of the drawing, so a snap gives it exactly.
line -100,60 100,60
offset t
!click 640 66
cen
!click 520 306
!rclick 100 100

# what the clicks made: the three borders and the centre line
list -95,20 -50,25 40,15 90,0
!enter

# offset again, with the slot picked and the mouse left inside it: the slot
# is marked, and the copy a click would make there is shown dashed
offset 5
!click 800 346
!move 800 300
