# Leaders that cannot be drawn, and what cannot be done to a leader: each
# is refused with the reason and changes nothing. The script ends with
# exit status 1 on purpose, and says which lines were refused.
#   xvfb-run -a target/debug/minicad --script examples/leader-refused.cmd
zoom w -30,-40 170,80

# objects 1 to 4: a plate, a hole in it, a line across the top of the
# plate, and a leader to the hole
rectangle 0,0 60,40
circle 40,20 5
line 45,32 45,55
!enter
leader 40,30 50,35 56,35 HOLE 10

# a leader with no second point: Enter, and the word note, straight after
# the arrow point
leader 40,10
!enter
note HOLE
# the arrow point again is no second point
40,15
# with a second point but no note: Enter at the note
50,5
!enter
!enter
# a note with a letter the font of the drawing has not got
café
!esc

# a word that is no shape, and one that is no point
leader here
!esc
leader 40,10 there
!esc
# undo with no point to take back
leader undo
!esc

# a leader is not a shape: it is not offset, broken, filleted, chamfered,
# trimmed, extended, exploded or measured. 53,35 is on its line.
offset 2 53,35
!esc
break 53,35
!esc
fillet 2 53,35
!esc
chamfer 2 2 53,35
!esc
select 45,50
trim 43,28
!esc
select 45,50
extend 56,35
!esc
select none
select 53,35
explode
select none
dim
!enter
53,35
!esc
dimradius 53,35
!esc
dimangular 53,35
!esc

# textedit with the note it has already
textedit 53,35
HOLE 10
!esc
