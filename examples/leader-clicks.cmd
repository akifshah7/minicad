# Leaders with the mouse: a click on a shape puts the arrow on the point
# of it nearest the click, two more clicks give the line, and the note is
# typed. The lines starting with ! stand in for the mouse, in window
# pixels, so the view is set first: 4 pixels a unit with 0,0 at pixel
# 640,306 in the default 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/leader-clicks.cmd --shot leader-clicks.png
zoom w -160,-76.5 160,76.5

# a plate with a bore in it
rectangle -120,-50 0,30
circle -80,-10 15

# a click just outside the bore, up and to the right of it: the arrow
# lands on the bore. A click for the bend, one for the end of the level
# stretch, and the note.
leader
!click 365 301
!click 420 146
!click 460 146
BORE 30

# a click near the top right corner of the plate takes the corner itself,
# by the end snap. One more point, Enter, and the note.
leader
!click 638 189
!click 700 250
!enter
CORNER

# the bore moved 15 right and 10 up: a click on its lower edge selects it,
# and two clicks away from everything give the move. The first leader goes
# along, the second stays with the plate.
!click 320 406
move
!click 700 400
!click 760 360
!esc

# what the two leaders are now: a click on each
list
!click 500 106
!click 730 250
!enter

# a third leader begun on the right side of the plate, with the mouse
# where its next point would go: it is shown dashed, arrowhead and all
leader
!click 641 386
!move 760 440
