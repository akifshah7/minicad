# The line type scale, on the plate that examples/layers.cmd draws. Run it
# after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/ltscale.cmd --shot ltscale-2.png
# Dashes and gaps are measured in drawing units, as the plate is: a hidden
# line's dashes are 6 units and its gaps 3, times the line type scale. The
# script doubles the scale and leaves the zoom alone, so its picture and
# that of examples/layers.cmd alone show the same plate at 1 and at 2.

# how it stands: 1, as in a new drawing
ltscale
!enter

# the two hidden edges at 1, the counterbore and the groove: list says how
# many dashes each has, how long they are, and how far out the zoom can go
# before they are drawn unbroken
list 100,95
26,52
!enter

# twice the scale: dashes and gaps twice as long, so about half as many
ltscale 2
list 100,95
26,52

# the centre line through the bore, 220 long, has fewer and longer dashes
# too. The cross on a corner hole, 20 a stroke, is too short for a round of
# the pattern at this size and takes a smaller one: still long, short, long.
150,60
20,25
!enter
