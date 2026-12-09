# Trim: pick the boundaries, then point at each piece to cut off. Every
# crossing here is a round number that can be checked by hand (3-4-5
# triangles in circles of radius 50), and nothing uses the mouse, so it does
# the same at any zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/trim.cmd --shot trim.png

# 1. A boundary that crosses a circle twice: the upright at x = 30 crosses
# the circle about 0,0 at 30,40 and at 30,-40.
circle 0,0 50
line 30,-70 30,70

# the upright is the boundary (the object nearest 30,60); the piece of the
# circle pointed at, right of it, goes, and what is left is an arc from 30,40
# round the left to 30,-40
trim 30,60
!enter
50,0
!enter

# now everything is a boundary: the two tails of the upright outside the arc
# go, and it ends where it meets the arc
select all
trim 30,60 30,-60

# 2. A sloping line through a circle about 150,0, which it crosses at 120,-40
# and at 190,30. With the circle as the boundary, the part inside it goes:
# the line becomes two, the piece beyond the circle a new object at the end.
circle 150,0 50
line 90,-70 220,60
select none 150,50
trim 150,-10

# with the two pieces as boundaries, the circle between their ends, round the
# bottom, goes too
select all
trim 150,-50

# 3. A line that only just touches an arc: the upper half of a circle about
# 300,0 and a line square to its radius at 330,40. They meet in that one
# point. The line is cut there, by the arc ...
arc c 300,0 350,0 250,0
line 370,10 270,85
select none 300,50
trim 290,70

# ... and the arc by what is left of the line, which now ends on it
select none 350,25
trim 260,30
!enter
zoom extents

# every object, by a point on it: the arc and the chord that were a circle
# and an upright, the three pieces of the second figure, the arc and the line
# of the third
list
-50,0
30,0
150,50
100,-60
200,40
340,30
350,25
!enter
