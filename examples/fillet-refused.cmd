# What fillet and chamfer say when what is asked cannot be done, and that
# the drawing is left as it was. Ten lines here are refused on purpose, so
# this script ends with exit status 1 and each refusal is also reported with
# its line number:
#   xvfb-run -a target/debug/minicad --script examples/fillet-refused.cmd

# two parallel lines; two lines that meet square at 300,0, the upright one
# 60 long; the upper half of a circle of radius 50 about 0,-100 with a line
# that only touches its top and a line 8 below that; a circle with a line
# across it; a plate 100 x 60
line 0,0 100,0
line 0,20 100,20
line 200,0 300,0
line 300,0 300,60
arc c 0,-100 50,-100 -50,-100
line -40,-50 40,-50
line -40,-58 40,-58
circle 200,-100 20
line 150,-90 250,-90
rectangle 300,-130 @100,60
zoom extents

# the ten objects before
list
50,0
50,20
250,0
300,30
50,-100
20,-50
20,-58
220,-100
240,-90
350,-130
!enter

fillet 80

# refused: parallel lines never meet, so there is no corner
50,0 50,20

# refused: an arc of radius 80 would touch the upright 80 from the corner,
# and it is 60 long
250,0 300,30

# refused: the same for the plate, whose right side is 60 long
350,-130 400,-100
!enter
fillet 5

# refused: the line only touches the half circle, at 0,-50, and runs along
# it there
-20,-50 30,-60

# refused: the line 8 below cuts a cap 8 high off the circle, and an arc of
# radius 5 does not fit between the line and the cap
0,-58 14,-52

# refused: a circle has no end
240,-90 220,-100

# refused: the bottom and the top of the plate share no corner
350,-130 350,-70
!enter
chamfer 5 70

# refused: 70 along the upright, which is 60 long
250,0 300,30

# refused: chamfer is for straight lines
0,-58 -30,-60
!enter
chamfer a 10 90

# refused: a cut square to the level line runs beside the upright and never
# reaches it
250,0 300,30
!enter

# the ten objects after: the same, digit for digit
list
50,0
50,20
250,0
300,30
50,-100
20,-50
20,-58
220,-100
240,-90
350,-130
!enter
