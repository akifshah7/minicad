# Texts that cannot be written and changes that cannot be made to one: each
# is refused with the reason and changes nothing. The script ends with exit
# status 1 on purpose, and says which lines were refused.
#   xvfb-run -a target/debug/minicad --script examples/text-refused.cmd

# objects 1 to 4: a label, a note of three lines, and a line on either side
# of the label
text 10,20 3.5 0 SLOT 4 WIDE
mtext 100,50 3 0
NOTES
1. Break all edges
2. Zinc plated
!enter
line 0,0 0,40
!enter
line 60,0 60,40
!enter

# a text has a height: 0 is none, and less than 0 is none either
text 0,-20 0 0 NO HEIGHT
!esc
text 0,-20 -3.5 0 LESS THAN NONE
!esc
# the height pointed out with the point of the text itself: no distance
text 0,-20 0,-20
!esc
# and the direction pointed out with it: no direction
text 0,-20 3.5 0,-20
!esc
# a text has something to read: Enter with nothing typed
text 0,-20 3.5 0
!enter
!esc
# and a note has at least one line
mtext 0,-20 3.5 0
!enter
!esc
# the font of the drawing has no e with an accent
text 0,-20 3.5 0 café
!esc

# textedit: the words it has already
textedit 12,21 text SLOT 4 WIDE
!esc
# the height it has, and no height
textedit 12,21 height 3.5
!esc
textedit 12,21 height 0
!esc
# the angle it has: 360 is 0
textedit 12,21 angle 360
!esc
# the justification it has
textedit 12,21 left
!esc
# its only line cannot be taken out
textedit 12,21 remove 1
!esc
# and it has no second line
textedit 12,21 line 2 MORE
!esc
# a note has several lines, and text does not say which
textedit 101,51 text ONE LINE
!esc
# it has no fourth
textedit 101,51 remove 4
!esc

# a text is not an outline: it is not trimmed, extended, offset, broken or
# filleted
select 0,20 60,20
trim 12,21
!esc
select 0,20 60,20
extend 12,21
!esc
select none
offset 5 12,21
!esc
break 12,21
!esc
fillet 2 12,21
!esc
# and it has nothing to measure
dimradius 12,21
!esc

# all four are as they were
select none
list 12,21 101,51 0,20 60,20
!enter
