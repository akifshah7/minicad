# Object snaps by name: every point below that is not typed in full is taken
# from the drawing itself. A snap word (end mid cen int per tan nea) before a
# point gives the nearest point of that kind to it, however far off, so this
# script draws the same thing whatever the zoom:
#   xvfb-run -a target/debug/minicad --script examples/snaps.cmd --shot snaps.png

# typed in full: the left side and the base
line 0,60 0,0 100,0

# the right side starts on the end of the base: "end" and a point near it
line end 99.5,0.5 @0,40

# a quarter circle about 80,40 that starts on the end of the right side
arc c 80,40 end 100.4,40.6 80,60

# the top: from the end of the arc to the end of the left side
line end 80.5,60.5 end 0.5,59.5

# a hole about the centre of the arc
circle cen 81,41 8

# a brace from the middle of the left side to where it touches the hole
line mid 0.5,30.5 tan 78,47.5

# a post from the middle of the base, square onto the top
line mid 50.5,0.5 per 49,60

# a stay from where the brace crosses the post to a point on the right side
line int 50.4,41.1 nea 100.4,22

# Every object in the order it was drawn: the ends that were snapped are the
# same numbers, digit for digit, as the points they were snapped to. Each is
# picked by a point exactly on it (0,30 is on the left side and on the brace;
# of two the one drawn later is listed), the stay as the last one drawn.
list
0,15
25,0
100,10
96,52
20,60
80,32
0,30
50,20
last
!enter
