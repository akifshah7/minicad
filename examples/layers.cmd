# A plate, 200 x 120, drawn on six layers: its outline, hidden edges,
# centre lines, dimensions, hatching and construction lines. At the end the
# construction lines are off, the hatching is frozen and the outline is
# locked; the other three are shown as they are.
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --shot layers.png

# the layers: a name, a colour and a lineweight in millimetres, and for two
# of them a line type: centre lines are long and short dashes in turn,
# hidden edges are dashed. The rest are continuous, as a layer is unless
# told otherwise. The outline is the heavy line of the drawing, 0.5 mm;
# hidden edges, centre lines and hatching are 0.25, construction lines and
# dimensions 0.18. On the screen 0.5 mm is two pixels and the rest one.
# The layer panel appears beside the drawing with the first of them.
layer new CONSTR blue 0.18
layer new OUTLINE white 0.5
layer new CENTRE red 0.25 centre
layer new HIDDEN yellow 0.25 hidden
layer new HATCH gray 0.25
layer new DIMS green 0.18

# construction first: the diagonals of the plate, and the rectangle the
# four corner holes sit on
layer set CONSTR
line 0,0 200,120
line 200,0 0,120
rectangle 20,20 180,100

# the outline: the plate, the bore in its middle and the corner holes,
# each centre snapped to a corner of the construction rectangle. It is not
# to be changed after this, so its layer is locked.
layer set OUTLINE
rectangle 0,0 @200,120
circle int 100,60 25
circle end 20,20 6
circle end 180,20 6
circle end 180,100 6
circle end 20,100 6
layer lock OUTLINE

# centre lines: through the bore, and a cross on the lower left hole, which
# an array takes to the other three. The window round the cross has the
# hole in it too, but the hole is locked and is left alone. Each copy is on
# the layer of its original, whatever the current layer is by then.
layer set CENTRE
line -10,60 210,60
line 100,-10 100,130
line 10,20 30,20
line 20,10 20,30
select w 9,9 31,31
layer set HIDDEN
array r 2 2 80 160
select none

# hidden edges, on the current layer: a counterbore on the far side, and a
# groove 16 wide that runs in from the left edge and ends in a half circle.
# The groove is one polyline, so its dashes run on round the end.
circle 100,60 35
polyline 0,52 @52,0 a @0,16 l @-52,0
!enter

# hatching across the groove, at 45 degrees; the last line stops at the
# round end
layer set HATCH
line 4,52 20,68
line 12,52 28,68
line 20,52 36,68
line 28,52 44,68
line 36,52 52,68
line 44,52 57.657,65.657

# dimensions: 200 along the bottom and 120 up the right side, each with two
# extension lines, the dimension line and two arrowheads. An arrowhead is an
# open polyline, ended with Enter.
layer set DIMS
line 0,-5 0,-25
line 200,-5 200,-25
line 0,-20 200,-20
polyline 7,-17.5 0,-20 7,-22.5
!enter
polyline 193,-17.5 200,-20 193,-22.5
!enter
line 205,0 225,0
line 205,120 225,120
line 220,0 220,120
polyline 217.5,7 220,0 222.5,7
!enter
polyline 217.5,113 220,120 222.5,113
!enter

# the construction lines are no longer wanted in the picture, and the
# hatching is taken out of the drawing for now
layer off CONSTR
layer freeze HATCH

# how the layers stand
layer list
zoom extents
