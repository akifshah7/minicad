# A slotted bracket dimensioned twice, side by side, in two dimension
# styles: on the left in millimetres to one decimal, on the right in inches
# as fractions to the nearest sixteenth, with larger text and arrowheads.
# Then the hole of each is scaled and the slotted leg of each is rotated, as
# in examples/dims-bracket.cmd, and the dimensions follow in both styles:
# the hole reads Ø8 and Ø5/16", the angle between the legs 45°.
#   xvfb-run -a target/debug/minicad --script examples/dimstyle.cmd --shot dimstyle.png

# the bracket of examples/dims-bracket.cmd as it is first drawn: a strap
# with a hole of 5 and rounded corners, and a slotted leg turned 30 degrees
# about the pivot at 0,0
rectangle -6,-6 60,6
fillet 4
58,-6 60,-4
58,6 60,4
!enter
circle 46,0 2.5
circle 0,0 2
rectangle -6,-6 66,6
polyline 30,-2 @24,0 a @0,4 l @-24,0 a close
select 63,-6 40,-2
rotate 0,0 30
select none

# a style for millimetres: it starts as a copy of Standard, and each line
# changes one setting
dimstyle new MM
dimstyle arrow MM 2.5
dimstyle text MM 2.5
dimstyle gap MM 0.6
dimstyle decimals MM 1
# new dimensions are drawn in the current style
dimstyle set MM

# the dimensions, on a layer of their own: the lower fillet, the hole, the
# angle between the legs, the length of the strap, and how high the tip of
# the slotted leg stands above the foot of the strap
layer new DIMS green 0.18
layer set DIMS
dimradius 59,-5 @16,-14
dimdiameter 46,2.5 @-10,-20
dimangular 40,6 46.3,19.8 @30<15
dim h -6,-6 60,-2 25,-44
dim v -6,-6 end 54.2,38.2 -16,16
layer set 0

# a copy of all of it, 110 to the right
select all
copy 0,0 @110,0
select none

# a style for inches, made as a copy of MM, the current one: fractions to
# the nearest sixteenth
dimstyle new INCH
dimstyle units INCH inch fractional
dimstyle decimals INCH 4

# the dimensions of the copy are put in it: a box round the copy selects
# everything in it, and only the dimensions among that have a style
select w 85,-50 190,45
dimstyle put INCH
select none

# changing a style redraws every dimension drawn in it there and then:
# larger text and arrowheads for the five in INCH
dimstyle text INCH 4
dimstyle arrow INCH 3.5
dimstyle gap INCH 1

# so far the hole and the angle of the copy read as the bracket was drawn:
# each is pointed at with a point on its line or inside its number
list 146,-20 164.3,14.5
!enter

# the two edits of examples/dims-bracket.cmd, made now that every dimension
# is in its style, and made to both brackets
# 1. the hole made 1.6 times the size, about its own center
select 46,2.5
scale 46,0 1.6
select none
select 156,2.5
scale 156,0 1.6
select none
# 2. the slotted leg turned 15 degrees further about the pivot
select 46.3,19.8 36.4,21
rotate 0,0 15
select none
select 156.3,19.8 146.4,21
rotate 110,0 15
select none

# what the ten dimensions read now: the five in MM, then the five in INCH,
# each pointed at as before
list 72,-16 33.7,-20.5 43.9,18.2 25,-44 -16,16
182,-16 142.6,-20 155,18.6 135,-44 94,16
!enter

# rounding is in the writing only. The height of the tip reads 56.9 in MM
# and measures 56.911688245; with no decimals it reads 57 and measures the
# same; and with one decimal again it reads what it did.
dimstyle decimals MM 0
list -16,16
!enter
dimstyle decimals MM 1

# the styles as they stand
dimstyle list

zoom extents
