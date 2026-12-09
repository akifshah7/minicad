#!/bin/sh
# Works the layer panel in the real window the way a person would, with
# xdotool on the mouse and the keys. Run by tests/window.rs inside xvfb-run:
#   drive_layers.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: both.png (a circle on a red layer two wide and a line on a
# green one), off.png (the red layer turned off by a click on its lamp) and
# frozen.png (the same layer locked and frozen by clicks on its padlock and
# its snowflake).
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

# Two layers: the panel comes with the first and takes the right-hand 349
# pixels, which leaves a drawing area of 651 by 512. Its rows are 22 pixels
# high from row 26 down: layer 0, then A, then B. In each, the name starts
# at column 718, and the lamp, the snowflake and the padlock are 24 pixels
# each from column 922.
enter 'layer new A red 0.5'
enter 'layer new B green 0.25'
# 4 pixels a unit with 0,0 at the bottom left of the drawing area
enter 'zoom w 0,0 162.75,128'

# a click on the name of A makes it the current layer: a circle of 40 pixels
# round pixel 200,200 lands on it
at 760 59
xdotool click 1
enter 'circle 50.125,77.875 10'
# and a click on the name of B: a line along row 400 from column 400 to 560
at 760 81
xdotool click 1
enter 'line 100.125,27.875 140.125,27.875'
xdotool key Return
at 300 450
shot both.png

# a click on the lamp of B, the current layer, is refused; layer 0 is made
# the current one, and a click on the lamp of A turns A off
at 934 81
xdotool click 1
at 760 37
xdotool click 1
at 934 59
xdotool click 1
at 300 450
shot off.png

# the lamp again turns it on, and the padlock locks it
at 934 59
xdotool click 1
at 982 59
xdotool click 1
# a click three pixels off the circle: it is locked. One on the line
# selects it, and the Delete key deletes it.
at 243 202
xdotool click 1
at 480 402
xdotool click 1
xdotool key Delete

# the snowflake freezes A
at 958 59
xdotool click 1
at 300 450
shot frozen.png

enter 'layer list'
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
