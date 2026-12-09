# What ltscale and properties scale refuse, on the plate that
# examples/layers.cmd draws. Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/ltscale-refused.cmd
# Every line marked "refused" is, so this script ends with exit status 1 on
# purpose, and the line type scale of the drawing and of the groove are at
# the end what they were at the start: 1.

# refused: a scale of nothing, a scale of less than nothing, a word that is
# no number, and a number past what a scale can be
ltscale 0
-2
double
1e9
!esc

# the groove, one of the hidden edges
select 26,52
!enter
# refused: the same four for the scale of an object, and bylayer, since a
# scale is not a layer's to give
properties scale 0
-0.5
half
0.0000001
bylayer
!esc

# what is still allowed: a scale of its own, and 1 to give it up again
properties scale 0.5
properties scale 1
select none
!enter
ltscale
!enter
list 26,52
!enter
