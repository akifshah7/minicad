# Fillet and chamfer: a radius, or two distances, then for each corner a
# point on each of the two objects, on the piece of it that is to stay.
# Round numbers that can be checked by hand, and no mouse, so it does the
# same at any zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/fillet.cmd --shot fillet.png

# 1. Two lines that meet square at 100,0. The arc of radius 10 in that
# corner is about 90,10 and touches the lines at 90,0 and 100,10.
line 0,0 100,0
line 100,0 100,60
fillet 10
50,0 100,30
!enter

# 2. Two lines that both stop short of their corner at 0,100, one level and
# one on a 3-4-5 slope. Both are carried on to an arc of radius 5 about
# 10,105, which touches each 10 from the corner: at 10,100 and at 6,108.
line 20,100 100,100
line 30,140 60,180
fillet 5
50,100 45,160
!enter

# 3. A quarter circle of radius 50 about 200,0 and a level line across it,
# 37 above its centre. Outside the quarter circle and above the line, an arc
# of radius 15 about 239,52 touches the line at 239,37 and the quarter
# circle at 230,40.
arc c 200,0 250,0 200,50
line 210,37 280,37
fillet 15
260,37 214,48
!enter

# 4. The same quarter circle about 200,-100 and a level line 42 above its
# centre. Inside the quarter circle and below the line, an arc of radius 10
# about 224,-68 touches the line at 224,-58 and the quarter circle at
# 230,-60.
arc c 200,-100 250,-100 200,-50
line 190,-58 280,-58
fillet 10
200,-58 248,-86
!enter

# 5. Two arcs that cross, of radius 130 about 517,156 and of radius 65 about
# 350,120. Outside both, an arc of radius 65 about 400,0 touches the first
# at 439,52 and the second at 375,60.
arc c 517,156 405,90 517,26
arc c 350,120 350,55 410,95
fillet 65
485,30 366,57
!enter

# 6. Radius 0: two lines that stop short of where they would meet, 80,-140.
# Both are carried on to end there, and nothing is added.
line 0,-200 40,-170
line 100,-200 90,-170
fillet 0
20,-185 95,-185
!enter

# 7. A plate 100 x 60 as one polyline. Radius 10 at its two right-hand
# corners: the arcs become sides of the polyline, from 290,-260 to 300,-250
# and from 300,-210 to 290,-200.
rectangle 200,-260 @100,60
fillet 10
250,-260 300,-230
300,-230 250,-200
!enter

# The corner at its top left cut off 5 along the top side and 3 down the
# left side: from 205,-200 to 200,-203.
chamfer 5 3
250,-200 200,-230
!enter

# The corner at its bottom left cut off from 10 up the left side at 30
# degrees to that side: the cut meets the bottom side 10 tan 30 from the
# corner, at 205.7735...,-260.
chamfer a 10 30
200,-230 250,-260
!enter

# 8. Two lines that meet square at 100,-300, chamfered 5 along the first
# and 3 along the second: a new line from 95,-300 to 100,-297.
line 0,-300 100,-300
line 100,-300 100,-240
chamfer 5 3
50,-300 100,-270
!enter

# 9. Two lines that cross at 400,-300 and run on past it, chamfered from 12
# along the first at 45 degrees: both are cut back, to 388,-300 and to
# 400,-288, and the pieces beyond the corner go.
line 330,-300 420,-300
line 400,-320 400,-240
chamfer a 12 45
350,-300 400,-260
!enter
zoom extents

# every object, by a point on it, in the order they were made
list
50,0
100,30
96,2
50,100
45,160
5,105
214,48
260,37
234.8,37.6
248,-86
200,-58
226.8,-58.4
485,30
366,57
400,65
20,-185
95,-185
250,-260
50,-300
100,-270
97.5,-298.5
350,-300
400,-260
394,-294
!enter
