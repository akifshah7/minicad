# Dimensions and stretches that cannot be made: each is refused with the
# reason and changes nothing. The script ends with exit status 1 on
# purpose, and says which lines were refused.
#   xvfb-run -a target/debug/minicad --script examples/dims-refused.cmd

# objects 1 to 4: a plate, a hole beside it, a line above it, and the
# width of the plate
rectangle 0,0 @100,60
circle 150,30 10
line 0,100 50,100
dim 0,0 100,0 @-50,-12

# two corners straight above each other have nothing to measure across
dim 100,0 100,60 h 120,30

# a circle has no ends to measure between
dim
!enter
150,40

# a dimension measures other objects: it is not measured itself, and it
# is not offset, broken, filleted, chamfered or trimmed
50,-12
offset 5 50,-12
break 50,-12
fillet 5 50,-12
chamfer 5 5 50,-12
select 150,30
trim 50,-12

# a box with nothing in it stretches nothing
stretch 300,300 400,400

# a stretch that would put both ends of a line on one point
stretch 40,90 60,110 50,100 0,100

# all four are as they were, and the dimension is still on the plate
list 50,0 150,40 25,100 50,-12
