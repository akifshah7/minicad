# Changing what is selected, on the plate that examples/layers.cmd draws.
# Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/properties.cmd --shot properties.png
# Three of the six lines of the hatching go onto the layer HIDDEN, one of
# those three gets a colour of its own, and at the end all six are selected,
# so the properties panel under the layer panel shows what they have in
# common and where they differ.

# the hatching was frozen: bring it back
layer thaw HATCH

# the first three lines of the hatching, each by a point on it. They are
# gray and continuous, as their layer HATCH is: properties, typed alone,
# says so and asks what to change.
select 8,56 16,56 24,56
!enter
properties

# the layer: onto HIDDEN, where they are yellow and dashed
layer HIDDEN
select none

# the second of them gets a colour of its own. It is still on HIDDEN and
# still dashed, but red whatever colour HIDDEN has, and list says so.
select 16,56
!enter
properties color red
list 16,56
!enter
select none

# all six lines of the hatching, with a crossing box: three on HATCH and
# three on HIDDEN, one of them red. Their layers differ and their colours
# differ; each takes its line type and its lineweight from its layer, and
# the two layers have the same lineweight but not the same line type.
select c 5,57 55,59
!enter
properties
!enter
