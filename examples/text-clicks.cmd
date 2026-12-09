# Text with the mouse: a label laid along a line by two clicks, a note
# whose height is pointed out, and both changed afterwards. The lines
# starting with ! stand in for the mouse, in window pixels, so the view is
# set first: 4 pixels a unit with 0,0 at pixel 640,306 in the default
# 1280x800 window.
#   xvfb-run -a target/debug/minicad --script examples/text-clicks.cmd --shot text-clicks.png
zoom w -160,-76.5 160,76.5

# a sloping line, 150 long, and a plate 100 by 60
line -100,-40 20,50
!enter
rectangle 40,-40 140,20

# a label along the line: a click near its lower end takes that end for
# the point of the text, the height is typed, and a click near its upper
# end gives the way it reads
text
!click 242 468
5
!click 718 108
RISE 3 IN 4

# a note in the plate, centred on a point clicked in it; a second click 4
# above the first says how high, and Enter that it reads level. With the
# snap grid on at 2, both clicks land on round numbers.
snap 2
mtext centre
!click 1000 266
!click 1000 250
!enter
PLATE
100 x 60
!enter
snap off

# the label changed: textedit, a click on it, then what to change
textedit
!click 299 412
text RISE 3 IN 4 (36.87%%d)
height 6
!enter

# the note made 1.5 times the size about the middle of the top of the
# plate: a click on it selects it, and mid before a click near that middle
# takes it for the base point
!click 1000 258
scale
mid
!click 1000 228
1.5
!esc

# and moved down by 10: a click selects it, a click near the upper right
# corner of the plate takes that corner for the base point, and the place
# 10 below the corner is typed
!click 1000 278
move
!click 1198 228
@0,-10
!esc

# what they are now: a click on each
list
!click 299 412
!click 1000 314
!enter

# textedit again, with the mouse on the note: the text a click would take
# is marked
textedit
!move 1000 314
