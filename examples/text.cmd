# A slotted bracket with a label written along its slotted leg and a note
# of several lines beside it. The label is written while the leg lies
# level and is turned with the leg; the note is moved, made larger and
# changed afterwards.
#   xvfb-run -a target/debug/minicad --script examples/text.cmd --shot text.png

# the bracket of examples/dims-bracket.cmd: a strap with a hole and rounded
# corners, and a second leg with a slot in it, drawn level on top of it
rectangle -6,-6 60,6
fillet 4
58,-6 60,-4
58,6 60,4
!enter
circle 46,0 2.5
circle 0,0 2
rectangle -6,-6 66,6
polyline 30,-2 @24,0 a @0,4 l @-24,0 a close

# text and dimensions go on layers of their own
layer new DIMS green 0.18
layer new TEXT yellow 0.18
layer set TEXT

# a label over the slot: one line, centred on the point 42,3, 2.4 high,
# reading level. Everything after the angle is the text, spaces and all.
text centre 42,3 2.4 0 SLOT 4 WIDE
layer set 0

# the leg, its slot and the label turned 30 degrees about the pivot: the
# label is an object like the other two, and reads along the leg
select 63,-6 40,-2 42,4
rotate 0,0 30
select none

# the three dimensions of examples/dims-bracket.cmd
layer set DIMS
dimradius 59,-5 @14,-12
dimdiameter 46,2.5 @-8,-16
dimangular 40,6 46.3,19.8 @30<15
layer set 0

# then, as the bracket was passed, the hole made 1.6 times the size and the
# leg turned 15 degrees further, the label with it: it reads at 45 degrees
select 46,2.5
scale 46,0 1.6
select none
select 46.3,19.8 36.4,21 35,24
rotate 0,0 15
select none

# a note of four lines: the point, the height and the angle as for text,
# then a line of the note on each line typed, and Enter on an empty line
# to end. %%c, %%p and %%d are the diameter, plus-or-minus and degree
# signs, for a keyboard that has not got them.
layer set TEXT
mtext 62,40 3 0
NOTES
1. Hole %%c8 %%p0.1 through
2. Leg set at 45%%d to the strap
3. Break all edges
!enter
layer set 0

# a note is moved and scaled like any other object: 4 down, and then 0.8
# times the size about its own point, which makes it as high as the label
select 64,41
move 0,0 @0,-4
scale 62,36 0.8
select none

# and changed afterwards: textedit is pointed at it, and then gives its
# fourth line new words and adds a fifth
textedit 64,37 line 4 3. Break all edges 0.5 max
add 4. Finish: zinc plated
!enter

# what the label and the note are now: each is pointed at with a point
# inside its first line
list 26.7,32.7 64,37
!enter

zoom extents
