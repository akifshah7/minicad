# What break says when what is asked cannot be done, and that the drawing
# is left as it was. Eight lines here are refused on purpose, so this
# script ends with exit status 1 and each refusal is also reported with its
# line number:
#   xvfb-run -a target/debug/minicad --script examples/break-refused.cmd

# a line; a quarter circle of radius 50 about 0,100; a circle of radius 50;
# a plate 100 x 60
line 0,0 100,0
!enter
arc c 0,100 50,100 0,150
circle 200,0 50
rectangle 300,0 @100,60
zoom extents

# the four objects before
list 50,0 35.36,135.36 150,0 350,0
!enter

# refused: 100,0 is an end of the line, so nothing would be cut off
break 50,0 100,0
!enter

# refused: the point of the line nearest 120,5 is that same end
50,0 120,5
!enter

# refused: from past one end to past the other is the whole line
50,0 -10,0 110,0

# refused: a circle broken at one point is still the whole circle
150,0 250,0
!enter

# refused: 250,0 and 300,0 both stand for the point 250,0 of the circle
150,0 250,0 300,0

# refused: the centre of the circle is no nearer one point of it than another
150,0 200,0
!esc

# refused: a polyline is not broken; its sides are, once it is exploded
break 350,0

# refused: -40,130 is off the end of the quarter circle at 0,150
35.36,135.36 -40,130
!enter
!enter

# the four objects after: the same, number for number
list 50,0 35.36,135.36 150,0 350,0
!enter
