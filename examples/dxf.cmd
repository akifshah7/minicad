# A test chart for the DXF that `save NAME.dxf` writes: one of everything
# a DXF from minicad holds, each where it is easy to tell whether another
# program has read it right. docs/dxf.dxf is this drawing saved, and
# docs/dxf.png is how minicad shows it; README.md ("DXF") lists what to
# look for with the file open in LibreCAD or AutoCAD.
#   xvfb-run -a target/debug/minicad --script examples/dxf.cmd --shot dxf.png
# To write the file, give a second script that has the one line
# `save dxf.dxf` in it.

# the layers. PLATE is white and heavy; Holes.2 has small letters and a dot
# in its name and a colour that has no name; CENTRE and HIDDEN have line
# types; OFF, FROZEN and LOCKED are made to be just that. TEXT is made
# further down, for the text.
layer new PLATE white 0.5
layer new Holes.2 #40a0ff 0.35
layer new CENTRE red 0.25 centre
layer new HIDDEN yellow 0.25 hidden
layer new OFF magenta 0.25
layer new FROZEN cyan 0.25
layer new LOCKED green 0.25

# on layer 0: one line, from 0,-20 to 200,-20
line 0,-20 200,-20

# the plate: a closed polyline of four straight sides, 200 x 100
layer set PLATE
rectangle 0,0 200,100

# a slot, one closed polyline of two straight sides and two half circles
# that swell outwards: 60 long over all, 20 wide, from x 20 to x 80
polyline 30,70 70,70 a 70,90 l 30,90 a close

# an open polyline with an arc side that turns the other way, to the
# right: it goes 110,90 to 130,90, round a quarter circle of radius 20
# about 130,70 down to 150,70, and on down to 150,60
polyline 110,90 130,90 a 150,70 l 150,60
!enter

# two holes on Holes.2: circles of radius 12 at 50,30 and of radius 8 at
# 100,30
layer set Holes.2
circle 50,30 12
circle 100,30 8

# centre lines through the first hole, on CENTRE, and an arc of the bolt
# circle on HIDDEN: centre 150,30, radius 25, counterclockwise from 270
# degrees through 0 to 90, so it is the right-hand half of a circle
layer set CENTRE
line 30,30 70,30
line 50,10 50,50
layer set HIDDEN
arc c 150,30 150,5 150,55

# a quarter arc on PLATE, centre 150,30, radius 10, from 90 to 180
# degrees: the upper left quarter
layer set PLATE
arc c 150,30 150,40 140,30

# three objects with something of their own, all on PLATE: a line that is
# green, a circle that is dashed, and a line that is dashed in red with
# dashes half the size
line 180,10 190,10
circle 150,30 4
line 180,20 190,20
select 185,10
!enter
properties color green
select none
select 154,30
!enter
properties type hidden
select none
select 185,20
!enter
properties color red
properties type hidden
properties scale 0.5
select none

# the dashes of the whole drawing at half size
ltscale 0.5

# text, on TEXT. Each has a short tick that ends on its point, so that it
# can be seen whether the text is where it should be. One line 5 high
# that begins at 0,-40, its tick below it:
layer new TEXT yellow 0.25
layer set TEXT
text 0,-40 5 0 LEFT END AT 0,-40
line 0,-40 0,-46
# one that ends at 200,-40, with the three signs and a percent sign in it
text right 200,-40 5 0 %%c12 %%p0.1 45%%d 100%
line 200,-40 200,-46
# one 4 high centred on 100,-52
text centre 100,-52 4 0 CENTRED ON 100,-52
line 100,-52 100,-58
# one that reads upwards from 212,0, and its tick to the left of it
text 212,0 4 90 READS UPWARDS FROM 212,0
line 212,0 206,0
# one at 30 degrees from 120,-80
text 120,-80 4 30 AT 30 DEGREES
line 120,-80 120,-86
# a note of three lines, 3 high, from 0,-64: each line 4.8 below the last
mtext 0,-64 3 0
NOTE OF THREE LINES
second line, 4.8 lower
third line, at 0,-73.6
!enter
line 0,-64 -6,-64
# and a note justified right, turned 90 degrees: its lines read upwards
# and end level with y 100, the second 4.8 to the right of the first
mtext right 222,100 3 90
ENDS AT 222,100
and at 226.8,100
!enter
line 222,100 222,106

# what a DXF from minicad does not hold yet: a dimension
layer set 0
dim 0,0 200,0 @0,-10

# one line each on OFF, FROZEN and LOCKED, and then the layers are made
# what they are called. The first two lines are not seen from here on;
# they are in the DXF, on layers that are off and frozen there too.
layer set OFF
line 10,110 60,110
layer set FROZEN
line 75,110 125,110
layer set LOCKED
line 140,110 190,110
layer set 0
layer off OFF
layer freeze FROZEN
layer lock LOCKED

# the whole chart in the window
zoom extents
