# Played after examples/leader.cmd: the hole in the strap moved 12 to the
# left. Only the hole is selected and moved. The leader is tied to it by
# its arrow and goes along whole, its bend and its note with it, and the
# hatch round the hole is ruled anew.
#   xvfb-run -a target/debug/minicad --script examples/leader.cmd --script examples/leader-moved.cmd --shot leader-moved.png
select 46,4
move 0,0 @-12,0
select none

# the leader again: every point of it 12 further left
list last
!enter

zoom w -20,-36 120,56
