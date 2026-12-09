# What array says when what is asked cannot be done, and that the drawing
# is left as it was. Ten lines here are refused on purpose, so this script
# ends with exit status 1 and each refusal is also reported with its line
# number:
#   xvfb-run -a target/debug/minicad --script examples/array-refused.cmd

# a flange of radius 70 and a hub of radius 20 about 0,0, and a hole of
# radius 5 at 50,0
circle 0,0 70
circle 0,0 20
circle 50,0 5
zoom extents

# the three objects before
list 70,0 20,0 55,0
!enter

# the hole is what is arrayed
select 55,0
!enter

# refused: round a center there have to be 2 or more in all
array p 0,0 1

# refused: and none is under 2 as well
0

# refused: holes are counted, not measured
2.5

# refused: 6 of them, but through no angle
6 0

# refused: more than all the way round
400

# refused: not turned, and carried by the center itself, nothing would move
360 n 0,0
!esc

# refused: one row of one column is the hole alone
array r 1 1

# refused: 3 columns, no distance apart
3 0
!esc

# refused: 200 rows of 200 columns would add 39999 holes
array r 200 200
!esc

# refused: with the flange and the hub selected too, which are about the
# very center they would be turned round, so their copies would lie on them
select all
!enter
array p 0,0 6 360 y

# the three objects after: as they were
!esc
list 70,0 20,0 55,0
!enter
