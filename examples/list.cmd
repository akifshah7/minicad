# Checking the plate by its numbers instead of by eye. Run it after the
# script that draws the plate:
#   xvfb-run -a target/debug/minicad --script examples/plate.cmd --script examples/list.cmd --shot list.png
# Everything list prints is also in the program's output.

list

# the centre bore and the bolt hole at 40<60, each by a point on it
25,0
25,34.64

# the chord of the arched opening, then the arc over it
120,-50
120,-30

# the outline of the plate: a rectangle is a closed polyline of four corners
-80,0

# a click on empty space (window pixels, for the default 1280 x 800 window)
!click 300 80

# the slot, by a click on its bottom side
!click 918 238
