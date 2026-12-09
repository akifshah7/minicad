# The dimension style panel worked with the mouse: a click on a style makes
# it the current one, the arrowheads beside a setting step it, a click on a
# value asks for it, and the buttons make, rename and delete styles. Each
# click is the line of dimstyle it stands for, and the history shows it.
#   xvfb-run -a target/debug/minicad --script examples/dimstyle-clicks.cmd --shot dimstyle-clicks.png
# The clicks are in pixels of the default window, 1280 by 800.

# a plate with a hole, its width, its height and the diameter of the hole,
# all in the style Standard
rectangle 0,0 @120,70
circle 35,35 10
dim 0,0 120,0 60,-14
dim v 0,0 0,70 -14,35
dimdiameter 45,35 @24,24

# a second style brings the panel, under the layer panel: a row for each
# style, the settings of the current one, and three buttons
dimstyle new SHOP
zoom extents

# a click on the row of SHOP: new dimensions are drawn in it, and the
# settings shown are its own
!click 1040 307

# the three dimensions are put in it: selected, then dimstyle put, and a
# click on the row for the name
select all
dimstyle put
!click 1040 307
select none

# the arrowhead after Text, twice: 3.5 to 4 to 4.5, and all three follow
!click 1262 373
!click 1262 373
# the arrowhead before Arrow: 3 to 2.5
!click 1058 351
# the arrowhead after Units, three times: mm fractional, inch decimal,
# inch fractional
!click 1262 439
!click 1262 439
!click 1262 439
# a click on the value of Decimals asks for it: 3, which in a fractional
# style is to the nearest eighth
!click 1160 417
3

# the button New asks for a name: a copy of SHOP, the current style
!click 960 462
SPARE
# Rename, then the row of the style, then its new name: with three styles
# the rows begin one higher
!click 1026 462
!click 1040 307
ROUGH
# Delete, then the row: no dimension is drawn in ROUGH, so it goes
!click 1110 462
!click 1040 307

# a click on the value of Gap: its row is lit while the prompt asks
!click 1160 395
