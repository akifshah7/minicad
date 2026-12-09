# Grid snap, ortho and polar tracking, with the mouse doing the pointing.
#   xvfb-run -a target/debug/minicad --script examples/tracking.cmd --shot tracking.png
# The mouse positions are window pixels, so the view is set first: 8 pixels
# per unit in the default 1280 x 800 window, with 0,0 at pixel 160,532.
zoom w -20,-10 140,66.5

# grid snap every 5: two clicks some pixels off land on 0,0 and 80,0
snap 5
line
!click 163 529
!click 797 535
!enter

# ortho: from the end of that line (an object snap comes before the grid), a
# click up and a little to the right goes straight up, to the grid line at 30.
# Then a length typed with the mouse out to the left goes exactly level.
ortho on
line
!click 803 529
!click 812 300
!move 600 290
25
!enter

# polar tracking every 15 degrees (ortho goes off): from 0,0 with the mouse
# near the guide at 30 degrees, a typed 40 lands exactly on it. Half of 40 is
# 20, so the brace ends at a height of exactly 20.
polar 15
line
!click 163 529
!move 372 415
40
!enter

# the same from 80,0 on the guide at 150 degrees: it ends at exactly 20 too
line
!click 797 529
!move 588 415
40
!enter

# a tie between the two ends, by object snaps, comes out exactly level
line end 34,21 end 46,21
!enter

# the numbers
list
40,0
80,15
70,30
17,10
63,10
40,20
!enter

# a line left half drawn from 55,30 with the mouse near the guide at 60
# degrees: the dotted guide, its angle, and the rubber band along it
line 55,30
!move 704 121
