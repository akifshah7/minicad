# Settings a dimension style cannot have, and styles that cannot be made,
# renamed or deleted: each is refused with the reason and changes nothing.
# The script ends with exit status 1 on purpose, and says which lines were
# refused.
#   xvfb-run -a target/debug/minicad --script examples/dimstyle-refused.cmd

# a line 100 long with its length written under it, in a style of its own
line 0,0 100,0
!enter
dimstyle new ISO
dimstyle decimals ISO 2
dimstyle set ISO
dim 0,0 100,0 50,-15

# an arrowhead has a length: not less than nothing, and not nothing
dimstyle arrow ISO -3
!esc
dimstyle arrow ISO 0
!esc
# nor has text no height
dimstyle text ISO 0
!esc
dimstyle text ISO -2.5
!esc
# the gap can be nothing, but not less
dimstyle gap ISO -1
!esc
# and none of the three is larger than 1000
dimstyle arrow ISO 5000
!esc
# decimals are a whole number from 0 to 9: 12 are more than a measurement has
dimstyle decimals ISO 12
!esc
dimstyle decimals ISO -1
!esc
dimstyle decimals ISO 2.5
!esc
# what is not a number, or not a unit
dimstyle text ISO big
!esc
dimstyle units ISO feet
!esc
# a style that is not there, and an option dimstyle does not have
dimstyle set DIN
!esc
dimstyle colour ISO red
!esc
# a name that is taken, and one with a character a name cannot have
dimstyle new iso
dimstyle new 1/16
# Standard keeps its name and is never deleted
dimstyle rename Standard Plain
dimstyle delete Standard
# the current style is not deleted, nor one with dimensions without being
# told which style they take
dimstyle delete ISO
dimstyle set Standard
dimstyle delete ISO
# put needs dimensions selected
dimstyle put ISO
select 50,0
dimstyle put ISO
select none
# a word too many takes the whole line back: no style SPARE is made
dimstyle new SPARE extra
# and a wrong value takes back what the line did before it
dimstyle text ISO 5 dimstyle arrow ISO -3

# nothing has changed: the two styles, and the dimension as it was
dimstyle list
list 50,-15
!enter
zoom extents
