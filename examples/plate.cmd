# A mounting plate, 260 x 140, with the bolt circle centred on the origin.
#   xvfb-run -a target/debug/minicad --script examples/plate.cmd --shot plate.png

# outline: a rectangle from its lower left corner, 260 wide and 140 high
rectangle -80,-70 @260,140

# centre bore, 50 across, and six bolt holes on a circle of radius 40.
# 40<60 is "40 from the origin at 60 degrees", so each hole is exact.
circle 0,0 d 50
circle 40<0 5
circle 40<60 5
circle 40<120 5
circle 40<180 5
circle 40<240 5
circle 40<300 5

# slot, 16 wide, 60 between the centres of its ends, as one closed outline:
# along the bottom, an arc round the right end (it leaves the way the bottom
# arrived, so 16 straight up is half a circle), back along the top, and an
# arc round the left end to close
polyline 90,17 @60,0 a @0,16 l @-60,0 a close

# arched opening below it: a chord and an arc through three points
line 90,-50 150,-50
arc 150,-50 120,-30 90,-50

# four-sided cutout as one closed polyline
polyline -70,-30 @15,0 @0,60 @-15,-10 close

# corner holes: three by centre and radius, the fourth through three points
circle 165,55 4
circle -65,55 4
circle -65,-55 4
circle 3p 161,-55 165,-51 169,-55

zoom extents
