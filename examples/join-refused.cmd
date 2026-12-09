# What join and explode say when what is asked cannot be done, and that the
# drawing is left as it was. Eleven lines here are refused on purpose, so
# this script ends with exit status 1 and each refusal is also reported
# with its line number:
#   xvfb-run -a target/debug/minicad --script examples/join-refused.cmd

# 1, 2: two lines whose ends are a thousandth of a unit apart
line 0,0 100,0
!enter
line 100.001,0 100,60
!enter
# 3, 4: two lines whose ends differ in the last digit a number can hold
line 0,-40 100,-40
!enter
line 100.00000000000001,-40 100,-100
!enter
# 5, 6: two lines in one line that lie over each other from 240 to 260
line 200,0 260,0
!enter
line 240,0 300,0
!enter
# 7, 8: two lines that do meet at 300,-40, the second doubling back
line 200,-40 300,-40
!enter
line 300,-40 250,-40
!enter
# 9, 10: two arcs of one circle that share the stretch from 230,-60 to 200,-50
arc c 200,-100 250,-100 200,-50
arc c 200,-100 230,-60 150,-100
# 11, 12: a line that ends on the middle of another
line 400,0 500,0
!enter
line 450,0 450,40
!enter
# 13, 14, 15: three lines that all end at 450,-60
line 400,-60 450,-60
!enter
line 450,-60 500,-40
!enter
line 450,-60 500,-80
!enter
# 16, 17: a circle, and a line from a point of it
circle 620,0 20
line 640,0 700,0
!enter
# 18, 19: a rectangle, and a line from a corner of it
rectangle 600,-80 @60,30
line 660,-50 700,-50
!enter
# 20 to 23: a triangle of three lines, and a line apart from it
line 600,-160 700,-160
!enter
line 700,-160 640,-110
!enter
line 640,-110 600,-160
!enter
line 720,-160 760,-160
!enter
zoom extents

# the twenty-three objects before
list 50,0 100,30 50,-40 100,-70 220,0 280,0 220,-40 275,-40 235.36,-64.64 164.64,-64.64
400,0 450,20 420,-60 475,-50 475,-70 600,0 670,0 630,-80 680,-50 650,-160 670,-135 620,-135 740,-160
!enter

# refused: the ends at 100,0 and 100.001,0 do not touch
join w -5,-5 105,65
!enter

# refused: nor do ends that differ in the last digit
!esc
join w -5,-105 105,-35
!enter

# refused: the two lines lie over each other from 240,0 to 260,0
!esc
join w 195,-5 305,5
!enter

# refused: the second line lies over the first from 250,-40 to 300,-40
!esc
join w 195,-45 305,-35
!enter

# refused: the two arcs lie over each other from 230,-60 to 200,-50
!esc
join w 145,-105 255,-45
!enter

# refused: the upright ends on the level line but not at an end of it
!esc
join w 395,-5 505,45
!enter

# refused: three ends on one point
!esc
join w 395,-85 505,-35
!enter

# refused: a circle has no end
!esc
join w 595,-25 705,25
!enter

# refused: nor has a closed polyline
!esc
join w 595,-85 705,-45
!enter

# refused: the triangle closes up without the fourth line
!esc
join w 595,-165 765,-105
!enter

# refused: a line is one piece already, so there is nothing to explode
!esc
explode 50,0
!enter

# the twenty-three objects after: the same, number for number
list 50,0 100,30 50,-40 100,-70 220,0 280,0 220,-40 275,-40 235.36,-64.64 164.64,-64.64
400,0 450,20 420,-60 475,-50 475,-70 600,0 670,0 630,-80 680,-50 650,-160 670,-135 620,-135 740,-160
!enter
