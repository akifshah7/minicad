# Played after examples/hatch.cmd: the hole in the strap made 1.25 times
# the size, from a diameter of 8 to 10. Only the hole is selected and
# scaled. The hatch round it is tied to it and is ruled anew up to its new
# edge, and the diameter dimension reads 10.
#   xvfb-run -a target/debug/minicad --script examples/hatch.cmd --script examples/hatch-scaled.cmd --shot hatch-scaled.png
select 46,4
scale 46,0 1.25
select none

# the hatch again: the same lines, less area
list last
!enter
