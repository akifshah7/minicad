# Explode: each polyline chosen is taken apart into its sides, lines and
# arcs between the very vertices it had. The first side takes the place of
# the polyline and the others go after everything else. Each polyline is
# listed before, and its sides after. No mouse, so it does the same at any
# zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/explode.cmd --shot explode.png

# 1. a rectangle 100 x 60
rectangle 0,0 @100,60
# 2. a plate 100 x 60 with its two right-hand corners rounded at radius 10
rectangle 150,0 @100,60
fillet 10
200,0 250,30
250,30 200,60
!enter
# 3. a slot drawn as one polyline: two lines and two half circles of radius 15
polyline 0,-100 80,-100 a 80,-70 l 0,-70 a close
# 4. an open polyline with a half circle that turns clockwise, from
# 200,-70 down to 200,-100
polyline 150,-70 200,-70 a 200,-100 l 150,-100
!enter
zoom extents

# 1. Four lines round the same four corners.
list 50,0
!enter
explode 50,0
!enter
list 50,0 100,30 50,60 0,30
!enter

# 2. Four lines and two arcs. The arcs are about 240,10 and 240,50 with a
# radius of 10, and end on the vertices the polyline had: 240,0 and 250,10,
# 250,50 and 240,60.
!esc
list 200,0
!enter
explode 200,0
!enter
list 195,0 247.07,2.93 250,30 247.07,57.07 195,60 150,30
!enter

# and joined again straight away (the sides are still selected): the same
# vertices and the same bulges as before it was exploded
join
list 200,0
!enter

# 3. Two lines and two half circles about 80,-85 and 0,-85.
!esc
list 40,-100
!enter
explode 40,-100
!enter
list 40,-100 95,-85 40,-70 -15,-85
!enter

# 4. A line, an arc and a line. An arc is kept counterclockwise, so the
# half circle that the polyline went down, from 200,-70 to 200,-100, is an
# arc from 200,-100 round to 200,-70: the same two ends.
!esc
list 175,-70
!enter
explode 175,-70
!enter
list 175,-70 215,-85 175,-100
!enter
