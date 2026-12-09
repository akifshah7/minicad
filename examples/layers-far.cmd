# The plate of examples/layers.cmd from far off: a third of the size it has
# when it fills the window, 1.07 pixels a unit. Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/layers-far.cmd --shot layers-far.png
# Line types are measured in drawing units, so every object has the dashes
# it has in the whole plate, as many of them and in the same places, each a
# third of the length on the screen: the gaps of the hidden edges and of
# the long centre lines are 3 units, a little over 3 pixels here. An object
# is drawn unbroken once its gaps would be under 2 pixels. The crosses on
# the corner holes are there already: 20 units a stroke, they have a
# smaller pattern with gaps of 1.5 units, which stops being drawn below 1.3
# pixels a unit. The rest follows below about 0.65 to 0.68 pixels a unit.
zoom 0.3
