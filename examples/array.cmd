# Array: copies of what is selected, in rows and columns (r) or round a
# center (p). Each original is listed before and every copy after. All
# typed, no mouse, so it does the same at any zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/array.cmd --shot array.png

# 1, 2. a flange of radius 70 about 0,0 and the first of six holes on a
# radius of 50
circle 0,0 70
circle 50,0 5
# 3, 4. a flange about a center that is no round number, and the first of
# eight holes on a radius of 50, at the top
circle 200.1,50.2 70
circle 200.1,100.2 4
# 5. the first of twelve holes: 3 rows 12.7 apart, 4 columns 25.4 apart
circle 0.3,-160.2 3
# 6. a key 20 x 4 lying along the X direction, 40 to 60 out from 200,-160
rectangle 240,-162 @20,4
# 7. another, 40 to 60 out from 360,-160
rectangle 400,-162 @20,4
zoom extents

# 1. Six holes on a radius of 50 about 0,0, all the way round: 60 degrees
# apart, and the sixth one step short of the first, not on top of it. The
# centers are at 25 and 50 exactly, and at 43.30127018922193, which is the
# stored number nearest 25 times the root of 3 (43.3012701892219323...).
list 55,0
!enter
array 55,0
!enter
p 0,0 6 360 y
list 55,0 30,43.3 -20,43.3 -45,0 -20,-43.3 30,-43.3
!enter

# 2. Eight holes from the top of the second flange, clockwise; Enter for the
# angle is 360 and Enter for the last question is yes. Every center is the
# stored number nearest the true one: 200.1 and 50.2 plus or less 50, or
# plus or less 35.35533905932737622..., 25 times the root of 2.
!esc
list 200.1,104.2
!enter
array 200.1,104.2
!enter
p cen 131,50 8 -360
!enter
list 200.1,104.2 239.46,85.56 254.1,50.2 239.46,14.84 204.1,0.2 160.74,14.84 150.1,50.2 160.74,85.56
!enter

# 3. Three rows 12.7 apart and four columns 25.4 apart. Each hole is an
# exact number of spacings from the first: 0.3 and 25.7, 51.1, 76.5 across,
# -160.2 and -147.5, -134.8 up.
!esc
list 3.3,-160.2
!enter
array 3.3,-160.2
!enter
r 3 4 12.7 25.4
list 3.3,-160.2 28.7,-160.2 54.1,-160.2 79.5,-160.2
3.3,-147.5 28.7,-147.5 54.1,-147.5 79.5,-147.5
3.3,-134.8 28.7,-134.8 54.1,-134.8 79.5,-134.8
!enter

# 4. Four keys through 90 degrees about 200,-160, each turned as it goes:
# 30 degrees apart, the last standing upright above the center.
!esc
list 250,-162
!enter
array 250,-162
!enter
p 200,-160 4 90 y
list 250,-162 244.3,-137 226.73,-117.73 202,-110
!enter

# 5. Four keys all the way round 360,-160, not turned: each stays level,
# and its middle, 410,-160, is carried round the center.
!esc
list 410,-162
!enter
array 410,-162
!enter
p 360,-160 4 360 n
!enter
list 410,-162 360,-112 310,-162 360,-212
!enter

# everything in view for the picture
zoom extents
