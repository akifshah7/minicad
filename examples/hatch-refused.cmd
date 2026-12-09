# Areas that cannot be hatched, and what cannot be done to a hatch: each is
# refused with the reason and changes nothing. The last is an outline with
# a gap in it, which is ringed in the drawing. The script ends with exit
# status 1 on purpose, and says which lines were refused.
#   xvfb-run -a target/debug/minicad --script examples/hatch-refused.cmd --shot hatch-gap.png
zoom w -30,-40 170,80

# objects 1 to 3: a plate, a hole in it, and the hatch of the plate
rectangle 0,0 60,40
circle 40,20 5
hatch spacing 5 10,10
!enter

hatch
# a point with no outline round it
70,60
# a point on the outline, and one on the hole: on a line is in no area
60,10
45,20
# the plate again, the same way: it is hatched already
10,10
# lines no distance apart, and less than none
spacing 0
-2
# no number at all
wide
# lines so close that there would be tens of thousands of them
0.001 10,10
spacing 5
# an angle that is no number
angle steep
!esc
!esc

# a hatch is not an outline: it is not trimmed, extended, offset, broken,
# filleted or measured. 20,20 is on one of its lines.
line -10,10 70,10
!enter
select -10,10
trim 20,20
!esc
select -10,10
extend 20,20
!esc
select none
offset 2 20,20
!esc
break 20,20
!esc
fillet 2 20,20
!esc
dim
!enter
20,20
!esc
dimradius 20,20
!esc
dimangular 20,20
!esc

# a second plate, drawn as lines, whose last line stops 1.5 short of where
# the first began: nothing shuts the area in, and the gap is said and ringed
line 90,0 150,0 150,40 90,40 90,1.5
!enter
circle 110,20 6
hatch 130,20
