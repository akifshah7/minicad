# Played after examples/hatch.cmd and examples/hatch-scaled.cmd: the right
# end of the strap pulled out by 12. The box holds the two rounded corners
# of the strap and nothing else of it; the hatch is not in the box and is
# not stretched itself, it follows the strap.
#   xvfb-run -a target/debug/minicad --script examples/hatch.cmd --script examples/hatch-scaled.cmd --script examples/hatch-stretched.cmd --shot hatch-stretched.png
stretch 54,-8 62,8 0,0 @12,0

list last
!enter
zoom extents
