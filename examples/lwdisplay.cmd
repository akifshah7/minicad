# The plate of examples/layers.cmd with its lineweights not shown. Run it
# after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/lwdisplay.cmd --shot layers-thin.png
# A line is drawn 4 pixels wide for each millimetre of its lineweight, so
# the outline of the plate, at 0.5 mm, is two pixels wide and everything
# else one. With lwdisplay off every line is one pixel wide, whatever its
# lineweight is: the lineweights are still there, in the layer list and in
# the samples of the layer panel, and lwdisplay on shows them again.

# how it stands: on, as in a new drawing
lwdisplay
!enter

# the layers keep their lineweights either way
lwdisplay off
layer list
