#!/bin/sh
# Renames and deletes layers and takes the current layer from an object in
# the real window the way a person would, with xdotool on the mouse and the
# keys. Run by tests/window.rs inside xvfb-run:
#   drive_layer_buttons.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: before.png (a circle on a red layer and a line on a green
# one, and an empty blue layer), asking.png (the Delete button lit while it
# is asked where the line of the green layer goes) and after.png (two layers
# left, and the line red and two wide on the layer of the circle).
bin=$1
out=$2

# The time limit is on the program itself, so nothing is left behind if a
# step below goes wrong.
timeout 60 "$bin" --size 1000x700 > "$out/history.txt" &
pid=$!
id=$(timeout 20 xdotool search --sync --name '^minicad$' | head -1)
if [ -z "$id" ]; then
    echo "the minicad window did not appear" >&2
    kill $pid 2> /dev/null
    exit 1
fi

enter() { xdotool type --delay 10 "$1"; xdotool key Return; }
at() { xdotool mousemove --sync --window "$id" "$1" "$2"; }
shot() { sleep 0.5; xwd -silent -id "$id" | convert xwd:- "$out/$1"; }

at 300 450
sleep 0.3

# Three layers. The panel takes the right-hand 349 pixels and the top 374 of
# the drawing area's 512, above the properties panel. Its rows are 22 pixels
# high from row 26 down: layer 0, then A, B and C; the name starts at column
# 718 and the lamp is 24 pixels from column 922. Its buttons are in the 22
# rows from 351: Rename from column 658 to 738, Delete from 742 to 822 and
# Set by object from 826 to 990.
enter 'layer new A red 0.5'
enter 'layer new B green 0.25'
enter 'layer new C blue 0.25'
# 4 pixels a unit with 0,0 at the bottom left of the drawing area
enter 'zoom w 0,0 162.75,128'
# a circle of 40 pixels round pixel 200,200 on A, and a line along row 400
# from column 400 to 560 on B
enter 'layer set A'
enter 'circle 50.125,77.875 10'
enter 'layer set B'
enter 'line 100.125,27.875 140.125,27.875'
xdotool key Return
enter 'layer set 0'
at 300 450
shot before.png

# Rename, a click in the row of A (on its lamp, which stays lit), and the
# new name typed
at 698 362
xdotool click 1
at 934 59
xdotool click 1
enter 'AXES'

# Delete and the row of C, which is empty: it goes at the click
at 782 362
xdotool click 1
at 760 103
xdotool click 1

# Delete and the row of B, which has the line: where the line goes is asked
at 782 362
xdotool click 1
at 760 81
xdotool click 1
at 300 450
shot asking.png
# the row of AXES answers
at 760 59
xdotool click 1

# Delete and the row of layer 0: refused
at 782 362
xdotool click 1
at 760 37
xdotool click 1

# Set by object and a click a pixel off the line: its layer is the current one
at 908 362
xdotool click 1
at 480 401
xdotool click 1
at 300 450
shot after.png

enter 'layer list'
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
