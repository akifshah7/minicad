# What block says when it cannot make one, and what a block keeps from
# being done. Seven lines here are refused on purpose, so this script
# ends with exit status 1 and each refusal is also reported with its line
# number. It follows examples/block.cmd, which makes two blocks:
#   xvfb-run -a target/debug/minicad --script examples/block.cmd --script examples/block-refused.cmd

select all
# a name that a block has already, whatever the case of its letters
block m6-nut 0,0
# a name with a character in it that no name has
block M6/NUT 0,0
# a name that is too long
block THE-NUT-THAT-GOES-ON-THE-BOLT-OF-THE-PLATE 0,0
# a point where the name should be
block 0,0
# a word where the base point should be
block NUT here
# with nothing selected block asks for objects, and a name selects none
select none
block NUT 0,0
!enter

# a layer that a block has an object on cannot be deleted, also when the
# drawing has nothing left on it: a hole on the layer HOLES, kept as the
# block HOLE-8 and then deleted
layer new HOLES red
layer set HOLES
circle 80,0 4
layer set 0
select last
block HOLE-8 cen 80,0
delete
layer delete HOLES
