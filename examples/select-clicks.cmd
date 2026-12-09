# Selecting with the mouse, then delete and move, on the two plates that
# examples/copy.cmd makes. Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/copy.cmd --script examples/select-clicks.cmd --shot selecting.png
# The mouse works in pixels, so the view is set first: 4 pixels per unit in
# the default 1280 x 800 window, with 0,0 at pixel 300,306.
zoom w -75,-76.5 245,76.5

# Escape at the empty prompt lets go of the selection the copy was made from
!esc

# a window, dragged from left to right, takes only what is wholly inside
# it: the two small holes of the copy, not the bore it cuts across
!press 780 225
!release 1020 275
# Shift and a click drops one of them again: the left hole
!shiftclick 803 234
# delete what is left selected, the right hole
delete

# a click selects the object under the mouse: the copy's slot, two pixels
# off its lower side
!click 900 428
# move it: the base point is its lower left corner, by a click a few pixels
# off that snaps to the end; then, with polar tracking every 90 degrees and
# the mouse near the guide that goes straight up, a typed length
move
!click 823 423
polar 90
!move 825 300
55
polar off
list 130,25
!enter

# a crossing box, dragged from right to left and not let go yet: it would
# take whatever it touches, here the copy's outline and bore
!press 1180 500
!move 880 330
