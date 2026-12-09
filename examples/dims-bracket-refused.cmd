# Radius, diameter and angle dimensions, turns and scalings that cannot be
# made: each is refused with the reason and changes nothing. The script
# ends with exit status 1 on purpose, and says which lines were refused.
#   xvfb-run -a target/debug/minicad --script examples/dims-bracket-refused.cmd

# objects 1 to 5: two level lines, a line across them, a hole and a plate
line 0,0 100,0
!enter
line 0,40 100,40
!enter
line 20,-20 60,60
!enter
circle 150,20 10
rectangle 200,0 @80,40

# parallel lines never meet, so there is no angle between them
dimangular 50,0 80,40
!esc
# nor between two opposite sides of the plate
dimangular 240,0 240,40
!esc
# a circle is not straight
dimangular 50,0 160,20
# the arc has to be put inside one of the four angles: a point on one of
# the two lines is in none of them
30,-5
70,0
!esc
# a corner and two points that are all in one straight line
dimangular
!enter
0,0 50,0 100,0
!esc

# a line has no radius, and neither has a straight side of the plate
dimradius 50,0
240,0
!esc
# the text of a diameter cannot be on the center of its circle
dimdiameter 160,20 150,20
!esc

# a turn all the way round, and a factor of nothing, less, or 1
select 160,20
!enter
rotate 150,20 360
!esc
scale 150,20 0
-1
1
!esc
select none

# all five are as they were
list 50,0 80,40 40,20 160,20 240,0
