# What trim and extend say when what is asked cannot be done, and that the
# drawing is left as it was. Six lines here are refused on purpose, so this
# script ends with exit status 1 and each refusal is also reported with its
# line number:
#   xvfb-run -a target/debug/minicad --script examples/trim-refused.cmd

# a circle; a level line that passes above it; a short line aimed at it; a
# quarter circle and a short upright across it; a line that touches the
# bottom of the circle
circle 0,0 50
line -90,60 -70,60
line -70,-60 -55,-45
arc c 150,0 150,50 100,0
line 110,20 110,40
line -40,-50 40,-50

# the six objects before
list
50,0
-80,60
-60,-50
100,0
110,30
20,-50
!enter

# boundaries: the circle, the short upright and the line under the circle
select 50,0 110,25 20,-50
extend

# refused: carried on, the level line passes 10 above the circle
-71,60

# refused: the other end of the line that is aimed at the circle points away
-69,-59

# refused: the start of the quarter circle, carried on clockwise, comes back
# round to its other end without meeting anything (the upright crosses the
# arc itself, which is behind that end, not ahead of it)
151,50

# refused: a circle has no end
0,50
!enter
trim

# refused: the line under the circle touches it in one point, 0,-50, and a
# piece of a circle lies between two
50,0

# refused: nothing crosses the level line
-80,60
!enter

# the six objects after: the same, digit for digit
list
50,0
-80,60
-60,-50
100,0
110,30
20,-50
!enter
