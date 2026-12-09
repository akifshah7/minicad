# Making objects like another one, on the plate that examples/layers.cmd
# draws and examples/properties.cmd has changed: the two centre lines are
# made like the red line of the hatching, a dimension line takes its colour
# and line type only, and the locked outline is refused. Run it after both:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/properties.cmd --script examples/match.cmd --shot match.png
# The line marked "refused" is, so this script ends with exit status 1 on
# purpose.

# properties.cmd leaves the six lines of the hatching selected
select none
!enter

# The second line of the hatching is the one to copy from, by a point on
# it. It is on HIDDEN, red of its own, and dashed and 0.25 mm as HIDDEN is.
# The two centre lines through the bore are made like it, each by a point
# on it: they leave CENTRE for HIDDEN, keep the red but now as their own,
# and are in the dashes of HIDDEN where they were in the long and short
# ones of CENTRE.
match 16,56 150,60 100,110
!enter

# Only its colour and its line type, for the dimension line along the
# bottom. The line is red from now on. Its line type was bylayer and is
# bylayer, which on DIMS is continuous: what is copied is what the hatch
# line has, not what it looks like. It stays on DIMS, at 0.18 mm.
match 16,56 only color type 100,-20
# refused: the outline of the plate is on OUTLINE, which is locked
50,0
!enter

# An object on a locked layer can be copied from. The bore is on OUTLINE:
# the counterbore, made like it, is on OUTLINE too, white, 0.5 mm and
# continuous, and locked with the rest. It is a hidden edge and was right
# as it was, so undo puts it back.
match 115,80 121,88
undo
!enter

# what the two centre lines have now, and how the layers stand
select 150,60 100,110
!enter
properties
!enter
select none
!enter
layer list
