# Join: the objects chosen become one. Lines in one line become one longer
# line, arcs of one circle one longer arc, and anything else that meets end
# to end one polyline, closed if it comes back to where it started. Every
# piece is listed before, and the one object after. Round numbers that can
# be checked by hand, and no mouse, so it does the same at any zoom.
#   xvfb-run -a target/debug/minicad --script examples/join.cmd --shot join.png

# 1. two lines in one line, the second drawn towards the first
line 0,0 40,0
!enter
line 100,0 40,0
!enter
# 2. two lines that meet at a corner
line 0,30 60,30
!enter
line 60,30 60,70
!enter
# 3. a plate 100 x 60 with one corner rounded at radius 10, as four lines
# and an arc, drawn in no particular order or direction
line 250,10 250,60
!enter
line 150,0 240,0
!enter
arc c 240,10 240,0 250,10
line 150,60 250,60
!enter
line 150,60 150,0
!enter
# 4. two arcs of one circle, of radius 50 about 350,0, that meet at 390,30
arc c 350,0 400,0 390,30
arc c 350,0 390,30 350,50
# 5. a slot: two lines and two half circles of radius 15
line 0,-100 80,-100
!enter
arc c 80,-85 80,-100 80,-70
line 80,-70 0,-70
!enter
arc c 0,-85 0,-70 0,-100
# 6. an open polyline, and a half circle of radius 15 that ends where the
# polyline ends
polyline 200,-100 250,-100 250,-70
!enter
arc c 250,-55 250,-40 250,-70
# 7. a line on a 3-4-5 slope, to be broken at a point half a unit off it
line 320,-100 350,-60
!enter
zoom extents

# 1. One line from 0,0 to 100,0: it runs the way the first of the two did.
list 20,0 70,0
!enter
join w -5,-5 105,5
!enter
list 50,0
!enter

# 2. One open polyline through 0,30, 60,30 and 60,70.
!esc
list 30,30 60,50
!enter
join w -5,25 65,75
!enter
list 30,30
!enter

# 3. One closed polyline. It starts with the first of the five, from 250,10
# up to 250,60, and goes on round through the others; the arc is a side of
# it between 240,0 and 250,10, the points the arc ended on.
!esc
list 250,35 195,0 247.07,2.93 200,60 150,30
!enter
join w 145,-5 255,65
!enter
list 250,35
!enter

# 4. One arc about 350,0 from 400,0 round to 350,50.
!esc
list 399,10 370,45.8
!enter
join w 345,-5 405,55
!enter
list 399,10
!enter

# 5. One closed polyline of four sides; each half circle has a bulge of 1.
!esc
list 40,-100 95,-85 40,-70 -15,-85
!enter
join w -20,-105 100,-65
!enter
list 40,-100
!enter

# 6. One open polyline. It runs the way the polyline did, so the half
# circle is travelled from its end to its start, clockwise: its bulge is -1
# and it still ends on 250,-70 and 250,-40.
!esc
list 225,-100 235,-55
!enter
join w 195,-105 255,-35
!enter
list 225,-100
!enter

# 7. Break the sloping line at the point of it nearest 335,-79.5, and join
# the two pieces again: one line from 320,-100 to 350,-60, as it was.
!esc
list 326,-92
!enter
break 326,-92 335,-79.5
!enter
!enter
list 326,-92 344,-68
!enter
join w 315,-105 355,-55
!enter
list 326,-92
!enter
