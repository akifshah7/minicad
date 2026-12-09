# What properties refuses, on the plate that examples/layers.cmd draws. Run
# it after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/properties-refused.cmd
# Every line marked "refused" is, so this script ends with exit status 1 on
# purpose, and the line of the hatching it has selected is at the end what
# it was at the start.

layer thaw HATCH
select 32,56
!enter
list 32,56
!enter

# refused: the outline's layer is locked, and takes nothing
properties layer OUTLINE
# refused: there is no such layer
properties layer SECTION
!esc
# refused: a colour that has no name, and one too dark to show on the
# background of the drawing
properties color puce
!esc
properties color #101010
!esc
# refused: a line type there is none of
properties type dotted
!esc
# refused: a lineweight not on the list, a width in pixels, and a word
properties lineweight 0.45
3
wide
!esc
# refused: something properties does not change
properties length 50
!esc
select none
!enter

# refused: an object of the locked outline cannot be selected to be
# changed, here the bore
properties 117.5,77.5
!esc

# what is still allowed: a lineweight of its own for the line, and back
select 32,56
!enter
properties lineweight 0.7
properties lineweight bylayer
select none
!enter
list 32,56
!enter
