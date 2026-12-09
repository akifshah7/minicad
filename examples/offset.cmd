# Offset: type a distance, then for each copy a point on the object and a
# point on the side of it the copy is to be on. Round numbers that can be
# checked by hand, and no mouse, so it does the same at any zoom and window
# size.
#   xvfb-run -a target/debug/minicad --script examples/offset.cmd --shot offset.png

# 1. A line on a 3-4-5 slope, copied 5 to each side: each end moves by 3
# and by 4.
line 0,0 40,30
offset 5
20,15 0,30
20,15 40,0
!enter

# t in place of the distance: the copy goes through a point. -6,8 is 10 from
# the line.
offset t
20,15 -6,8
!enter

# 2. A circle of radius 25 about 100,20: 5 inside it, 5 outside it, and
# through 103,24, which is 5 from its centre.
circle 100,20 25
offset 5
125,20 100,20
125,20 200,20
!enter
offset t
125,20 103,24
!enter

# 3. An arc about 200,0 from 230,40 round to 160,30, radius 50: 10 outside
# it and 25 inside it. The copies turn through the same angle, and their
# ends are on the same two lines from the centre.
arc c 200,0 230,40 160,30
offset 10
200,50 200,70
!enter
offset 25
200,50 200,10
!enter

# 4. A slot, 16 wide and 60 between centres, as one closed polyline with two
# half circles: 2 outside it and 3 inside it. The arcs keep their centres
# and still leave the straight sides smoothly.
polyline 90,-80 @60,0 a @0,16 l @-60,0 a close
offset 2
120,-80 120,-100
!enter
offset 3
120,-80 120,-72
!enter

# 5. A plate 100 x 60 with one corner cut off by a side 10 long (8 along, 6
# up). 6 inside it the short side is 5 long. 15 inside it the short side has
# closed up (it does at 12) and the copy is a rectangle. 6 outside it the
# short side is 15 long.
polyline 0,-200 92,-200 100,-194 100,-140 0,-140 close
offset 6
50,-200 50,-170
!enter
offset 15
50,-200 50,-170
!enter
offset 6
50,-200 50,-220
!enter

# through 50,-212, which is 12 below its bottom side
offset t
50,-200 50,-212
!enter

# 6. A plate 100 x 60 with a half circle of radius 10 bitten out of its
# lower side. 6 outside it the bite has a radius of 4, and the line 6 below
# the plate no longer reaches it however far it is carried on: each corner
# of the bite becomes a quarter circle of radius 6 about where the corner
# was, so the copy stays joined up and stays 6 from the plate all the way.
polyline 0,-300 40,-300 a s 50,-290 60,-300 l 100,-300 100,-240 0,-240 close
offset 6
20,-300 20,-320
!enter
zoom extents

# every copy, by a point on it, in the order they were made
list
-3,4
3,-4
-6,8
120,20
130,20
105,20
200,60
200,25
120,-82
120,-77
50,-194
50,-185
50,-206
50,-212
20,-306
!enter
