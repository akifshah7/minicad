#!/bin/sh
# Offsets in the real window the way a person would, with xdotool on the
# mouse and the keys. Run by tests/window.rs inside xvfb-run:
#   drive_offset.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: copy.png (a rectangle picked and the mouse inside it, with
# the copy a click would make there).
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

at 700 480
sleep 0.3

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a
# rectangle from pixel 100,100 to 500,400 and a circle 20 pixels round
# pixel 700,300
enter 'zoom w 0,0 250,128'
enter 'rectangle 25.125,27.875 @100,75'
enter 'circle 175.125,52.875 5'

# offset by 5: a click on the top side of the rectangle picks it, and with
# the mouse inside it the screen shows the copy a click would make, dashed
enter 'offset 5'
at 300 102
xdotool click 1
at 300 250
shot copy.png
# the click makes it; then the circle, with a click outside it
xdotool click 1
at 720 301
xdotool click 1
at 760 300
xdotool click 1
# the circle again, with a click inside it: 5 inward is all of its radius
at 720 301
xdotool click 1
at 705 300
xdotool click 1
# undo takes back the copy made last; the right button ends the command
enter 'undo'
at 600 100
xdotool click 3

# through a point: the rectangle, and a click near the end of nothing,
# 40 pixels left of its left side
enter 'offset t'
at 102 250
xdotool click 1
at 60 250
xdotool click 1
at 600 100
xdotool click 3
enter 'list last'
xdotool key Return

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
