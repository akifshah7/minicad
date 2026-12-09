# A line type scale for one object alone, on the plate that
# examples/layers.cmd draws with the line type scale that
# examples/ltscale.cmd gives it. Run it after those two:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/ltscale.cmd --script examples/ltscale-own.cmd --shot ltscale-own.png
# At a scale of 2 the two hidden edges have dashes of about 12 units. The
# groove gets a scale of its own, a half, which is on top of the drawing's:
# its dashes are the 6 units they were at a scale of 1, and the counterbore
# beside it keeps the 2.

# the groove, by a point on it
select 26,52
!enter
properties scale 0.5

# list says what it has of its own, and how its dashes lie now: as many as
# it had at a scale of 1
list 26,52
!enter

# what it has, at the command line and in the properties panel: the scale
# is its own, and it comes to 1 with the drawing's
properties
!enter
