# What a locked layer refuses, and what it still allows, on the plate that
# examples/layers.cmd draws. Run it after that script:
#   xvfb-run -a target/debug/minicad --script examples/layers.cmd --script examples/layers-locked.cmd
# The outline (the plate, its bore and four holes) is on the locked layer
# OUTLINE. Every line marked "refused" is, so this script ends with exit
# status 1 on purpose; nothing it does changes the outline.

# the outline as it is: the bore and one hole
list 117.5,77.5 24.25,24.25
!enter

# move, with nothing selected, asks what to move. A point on the bore:
# refused, and move goes on asking
move 117.5,77.5
!esc

# a window round the whole plate takes everything in it but the outline
select w -1,-1 201,121
# and so does all, which also leaves out the frozen hatching, and says that
# the construction lines it takes are on a layer that is off
select all
select none
!enter

# delete asks too: the top side of the plate is refused
delete 50,120
!esc

# trim: the upright centre line is the boundary; the bore it crosses is
# refused
trim 100,130
!enter
117.5,77.5
!enter
select none
!enter

# offset, fillet and break, each pointed at the outline: refused
offset 5 24.25,24.25
!enter
fillet 5 50,0
!enter
break 184.25,104.25
!enter

# what a locked layer still allows: a snap onto it (the corner of the plate
# and the middle of its bottom side), for a line on the current layer
line end 0,0 mid 90,0
!enter
select last
delete

# and list, which only reads
list 117.5,77.5 24.25,24.25
!enter
