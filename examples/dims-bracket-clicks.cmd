# Radius, diameter and angle dimensions with the mouse, and the shapes they
# measure then turned and scaled. The lines starting with ! stand in for
# the mouse, in window pixels, so the view is set first: 4 pixels a unit
# with 0,0 at pixel 640,306 in the default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/dims-bracket-clicks.cmd --shot dims-bracket-clicks.png
zoom w -160,-76.5 160,76.5

# a quarter circle, a hole, and two lines from one corner, 45 degrees apart
arc c -100,20 -60,20 -100,60
circle 80,-10 15
line -100,-60 20,-60
!enter
line -100,-60 -40,0
!enter

# the radius: a click on the arc, and a click where the text goes
dimradius
!click 353 113
!click 480 46

# the diameter: a click on the hole, and a click for the text outside it
dimdiameter
!click 900 346
!click 1100 206

# the angle: a click on each line, and a click between them
dimangular
!click 480 546
!click 360 426
!click 440 466

# the sloping line turned 45 degrees further about the corner: a click
# selects it, a click near the corner takes the corner for the base point
!click 360 426
rotate
!click 242 544
45
!esc

# the hole made 1.6 times the size about its center: a click on it selects
# it, and a click on it again takes its center for the base point
!click 960 286
scale
!click 960 286
1.6
!esc

# what the three read now: a click on each
list
!click 480 46
!click 1125 181
!click 396 398
!enter

# another angle, between the same two lines: both clicked, and the mouse
# left to the left of the upright one, in the angle beside the first
dimangular
!click 480 546
!click 240 386
!move 120 426
