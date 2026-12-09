# What offset says when what is asked cannot be done, and that the drawing
# is left as it was. Six lines here are refused on purpose, so this script
# ends with exit status 1 and each refusal is also reported with its line
# number:
#   xvfb-run -a target/debug/minicad --script examples/offset-refused.cmd

# a circle of radius 5; a quarter circle of radius 5; a plate 100 x 60; two
# rooms 40 square joined by a passage 4 wide; a line
circle 0,0 5
arc c 40,0 45,0 40,5
rectangle 60,-30 @100,60
polyline 0,-100 40,-100 40,-82 60,-82 60,-100 100,-100 100,-60 60,-60 60,-78 40,-78 40,-60 0,-60 close
line 200,0 240,30
zoom extents

# the five objects before
list
5,0
45,0
60,0
0,-80
200,0
!enter

offset 8

# refused: inward by 8, more than the radius of the circle
5,0 1,0

# refused: the same for the arc
45,0 41,1
!enter
offset 30

# refused: the plate is 60 across, so 30 inside it nothing is left
60,0 110,0
!enter
offset 3

# refused: 3 inside the rooms the passage, 4 wide, has closed, and what is
# left is two rooms, not one outline
0,-80 20,-80

# refused: a point on the line is on neither side of it
220,15 220,15
!enter
offset t

# refused: nothing round the circle's centre goes through that centre
5,0 0,0
!enter

# the five objects after: the same, digit for digit
list
5,0
45,0
60,0
0,-80
200,0
!enter
