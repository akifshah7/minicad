# Object snaps with the mouse, on the drawing that examples/snaps.cmd makes.
# Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/snaps.cmd --script examples/snap-clicks.cmd --shot snaps.png
# A click reaches 10 pixels, so where it lands depends on the view; the view
# is set first: 7.65 pixels per unit in the default 1280 x 800 window.
zoom w -20,-10 120,70

# two clicks a few pixels off: the end of the left side at 0,60, then the
# middle of the post at 50,30
line
!click 254 73
!click 643 303
!enter
list last
!enter

# a line left half drawn with the mouse near the middle of the arc: the
# marker is on the point a click would give, and the rubber band goes to it
line 30,15
!move 982 126
