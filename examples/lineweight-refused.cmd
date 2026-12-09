# What is refused as a lineweight, on the plate that examples/layers.cmd
# draws. Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/lineweight-refused.cmd
# Every line marked "refused" is, so this script ends with exit status 1 on
# purpose, and at the end the layers and the groove have the lineweights
# they had at the start.

# refused: a layer made as scripts made one when widths were in pixels. On
# the list or not, a whole number with no decimal point and no mm is a
# width in pixels, and a line that is refused changes nothing: there is no
# layer OLD after it.
layer new OLD white 2

# refused: the same number for a layer there is, then a lineweight that is
# not on the list, then a word
layer lineweight OUTLINE 2
3
0.45
heavy
!esc
# the old word for it is still read, and the number still refused
layer width HIDDEN 1
!esc

# the groove, one of the hidden edges
select 26,52
!enter
# refused: the same for the lineweight of an object
properties lineweight 2
0.3141
properties width 4
!esc

# what is still allowed: two millimetres said as millimetres, a lineweight
# of its own for the groove, and both given back
layer lineweight DIMS 2.00
layer lineweight DIMS 2mm
layer lineweight DIMS 0.18
properties lineweight 0.5
properties lineweight bylayer
select none
!enter
layer list
