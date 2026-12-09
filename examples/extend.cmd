# Extend: pick the boundaries, then point near each end to carry on. The end
# stops at the first boundary it comes to. Round numbers that can be checked
# by hand, and no mouse, so it does the same at any zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/extend.cmd --shot extend.png

# 1. A boundary that crosses the path twice: a short line aimed at a circle
# about 0,0. Carried on, it meets the circle at -40,-30 and again at 30,40.
circle 0,0 50
line -70,-60 -55,-45

# the circle is the boundary (the object nearest 50,0); the end pointed at
# stops at the first crossing
extend 50,0
!enter
-56,-46

# pointed at again, the end is on the circle already and goes on to the second
-41,-31

# 2. A line that would only just touch the circle: level with its top. It is
# carried on to the one point where they touch, 0,50.
line -90,50 -70,50
extend -71,50
!enter

# 3. An arc carried on round its own circle: a quarter circle about 150,0
# from 150,50 to 100,0, and an upright at x = 180 that its circle crosses at
# 180,40 and at 180,-40. Each end stops at the crossing it reaches first: the
# start going back clockwise, the end going on counterclockwise.
arc c 150,0 150,50 100,0
line 180,-70 180,70
select none 180,0
extend 151,50 101,1
!enter
zoom extents

# the three objects that were extended, by a point on each
list
-20,-10
-30,50
100,0
!enter
