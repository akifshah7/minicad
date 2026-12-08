# An L-shaped bracket, 120 x 80, drawn with each way of giving a point.
# Run it with nobody at the keyboard:
#   xvfb-run -a target/debug/minicad --script examples/bracket.cmd --shot bracket.png

line
0,0
120,0
@0,20
@-90,0
@60<90
@-30,0
close

# a brace across the corner: 40 long at 45 degrees
line 30,20 @40<45

zoom extents
zoom 0.8

# leave a line half drawn with the mouse out in the drawing area
line 120,20
!move 900 200
