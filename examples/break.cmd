# Break: the object, then the point to break it at, then a second point to
# take out the piece between the two, or Enter to break at the one point.
# Each object is listed before and after. Round numbers that can be checked
# by hand, and no mouse, so it does the same at any zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/break.cmd --shot break.png

# a level line; a line on a 3-4-5 slope; another such line with a level
# line across it at 150,40; a third; a quarter circle and a half circle of
# radius 50; two circles of radius 50
line 0,0 100,0
!enter
line 0,20 60,100
!enter
line 120,0 180,80
!enter
line 110,40 190,40
!enter
line 120,-80 150,-40
!enter
arc c 300,0 350,0 300,50
arc c 300,-100 350,-100 250,-100
circle 450,0 50
circle 450,-120 50
zoom extents

# 1. The level line at 40,0: two lines that both end on 40,0.
list 50,0
!enter
break 50,0 40,0
!enter
!enter
list 20,0 70,0
!enter

# 2. The sloping line between 15,40 and 45,80, two points on it: the piece
# between them goes, and a line is left on each side.
list 30,60
!enter
break 30,60 15,40 45,80
!enter
list 6,28 54,92
!enter

# 3. The second sloping line where the level line crosses it, by an int
# snap: both pieces end on 150,40, the point the snap gives.
list 135,20
!enter
break 135,20 int 152,41
!enter
!enter
list 135,20 165,60
!enter

# 4. The third sloping line at 135,-59.5, which is half a unit off it: the
# break is at the point of the line square to that, 135.24,-59.68.
list 129,-68
!enter
break 129,-68 135,-59.5
!enter
!enter
list 129,-68 144,-48
!enter

# 5. The quarter circle about 300,0 at 340,30, a point on it: two arcs
# about 300,0 with radius 50 that both end on 340,30.
list 335.36,35.36
!enter
break 335.36,35.36 340,30
!enter
!enter
list 349,10 310,49
!enter

# 6. The half circle about 300,-100 between 340,-70 and 270,-60: the piece
# over the top goes, and an arc is left on each side.
list 300,-50
!enter
break 300,-50 340,-70 270,-60
!enter
list 349,-90 251,-90
!enter

# 7. A circle between 500,0 and 450,50. The piece counterclockwise from the
# first point to the second goes: the quarter at the top right. What is
# left is an arc of 270 degrees from 450,50 round to 500,0.
list 400,0
!enter
break 400,0 500,0 450,50
!enter
list 400,0
!enter

# 8. The other circle with the same two points of it the other way round,
# 450,-70 first and 500,-120 second: now the three quarters go, and the
# quarter at the top right is left, from 500,-120 round to 450,-70.
list 400,-120
!enter
break 400,-120 450,-70 500,-120
!enter
list 485.36,-84.64
!enter
