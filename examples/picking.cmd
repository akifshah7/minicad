# Picking with the mouse instead of typing. The !click and !move lines are
# window pixels, for the default 1280 x 800 window.
#   xvfb-run -a target/debug/minicad --script examples/picking.cmd --shot picking.png

# a circle: click the centre, then a point on it
circle
!click 300 300
!click 380 300

# a rectangle: click two opposite corners
rectangle
!click 500 150
!click 760 330

# a slot outline as one polyline: two clicks for the bottom side, then a
# for an arc, left unfinished. The dashed half circle shows where a click at
# the mouse would take it: the arc leaves the way the bottom side arrived.
polyline
!click 860 480
!click 1060 480
a
!move 1060 400
