#!/bin/sh
# Makes objects like another one in the real window the way a person would,
# with xdotool on the mouse and the keys. Run by tests/window.rs inside
# xvfb-run:
#   drive_match.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: before.png (an orange circle two wide, and a green, a white
# and a blue line), hover.png (the circle is the one to copy from, and the
# mouse is over the green line) and after.png (the green line orange and two
# wide, the white line orange, the blue line, which is locked, as it was).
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

enter 'layer new A red 0.5'
enter 'layer new B green 0.25'
enter 'layer new C blue 0.25'
# 4 pixels a unit with 0,0 at the bottom left of the drawing area, which is
# the left 651 by 512 pixels
enter 'zoom w 0,0 162.75,128'
# a circle of 40 pixels round pixel 200,200 on A, with a colour of its own,
# and three lines from column 400 to 560: along row 400 on B, along row 350
# on layer 0 and along row 300 on C, which is then locked
enter 'layer set A'
enter 'circle 50.125,77.875 10'
enter 'select last'
xdotool key Return
enter 'properties color orange'
enter 'select none'
xdotool key Return
enter 'layer set B'
enter 'line 100.125,27.875 140.125,27.875'
xdotool key Return
enter 'layer set C'
enter 'line 100.125,52.875 140.125,52.875'
xdotool key Return
enter 'layer set 0'
enter 'line 100.125,40.375 140.125,40.375'
xdotool key Return
enter 'layer lock C'
at 300 450
shot before.png

# match, and a click three pixels off the circle: it is the one to copy from
enter 'match'
at 243 202
xdotool click 1
# the mouse over the green line, a pixel off it
at 480 401
shot hover.png
# a click there: the line is on A, orange and two wide
xdotool click 1
# only the colour, and a click on the white line: orange, and still on layer 0
enter 'only color'
at 480 351
xdotool click 1
# a click on the blue line, which is locked: refused
at 480 301
xdotool click 1
# the right button ends the command
xdotool click 3
at 300 450
shot after.png

enter 'layer list'
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
