# Layer housekeeping on the plate that examples/layers.cmd draws: a layer
# renamed, a layer deleted once its objects have another layer to go on,
# the layer of an object made the current one, and what is refused. Run it
# after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/layers-housekeeping.cmd --shot layers-housekeeping.png
# Every line marked "refused" is, so this script ends with exit status 1 on
# purpose. A refused line changes nothing.

# the construction layer gets its name in full; its three objects stay on it
layer rename CONSTR CONSTRUCTION

# refused: the hatching has six lines on it, and a layer is not deleted
# from under its objects
layer delete HATCH
# with the layer they go on named after it, they go there and the layer is
# deleted. The hatching was grey and frozen; on HIDDEN it is yellow, dashed
# and back in the picture.
layer delete HATCH HIDDEN

# refused: layer 0, which every drawing has, is neither deleted nor renamed
layer delete 0
layer rename 0 BASE
# refused: DIMS is the current layer, the one new shapes land on, and stays
# whether or not its objects are given somewhere to go
layer delete DIMS
layer delete DIMS 0
# refused: HATCH is gone, and can be neither deleted again nor given objects
layer delete HATCH
!esc
layer delete CENTRE HATCH
!esc
# refused: the objects of a layer cannot go on that layer itself
layer delete CENTRE CENTRE
!esc
# refused: OUTLINE is locked, so it takes no objects and gives none up
layer delete CENTRE OUTLINE
!esc
layer delete OUTLINE 0
# refused: a name another layer has, and a name that is none
layer rename CENTRE hidden
!esc
layer rename CENTRE centre+axes
!esc
# refused, and nothing of the line is carried out: a layer made as old
# scripts made one, with a width in pixels, leaves no layer OLD; a word too
# many after a rename leaves DIMS called DIMS
layer new OLD red 2
layer rename DIMS DIMENSIONS now

# the layer of an object made the current one: by a point on the object,
# here the level centre line
layer set 150,60
# and by a click on it, here on the counterbore, up and to the right of
# the middle of the plate (window pixels, for the default 1280 x 800 window)
layer set
!click 527 191
# the mouse off the drawing again, so that the circle under it is not marked
!move 640 700

# how the layers stand
layer list
