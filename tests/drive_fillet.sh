#!/bin/sh
# Fillets and chamfers in the real window the way a person would, with
# xdotool on the mouse and the keys. Run by tests/window.rs inside xvfb-run:
#   drive_fillet.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: arc.png (one line picked and the mouse on the other, with
# the arc a click would put in their corner).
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

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a level
# line along row 400 from column 100 to 500, an upright up column 500 from
# row 400 to row 100, and a rectangle from pixel 600,100 to 900,400
enter 'zoom w 0,0 250,128'
enter 'line 25.125,27.875 125.125,27.875'
xdotool key Return
enter 'line 125.125,27.875 125.125,102.875'
xdotool key Return
enter 'rectangle 150.125,27.875 @75,75'

# fillet 10: a click on the level line, and with the mouse on the upright
# the screen shows the arc a click would make, dashed
enter 'fillet 10'
at 300 402
xdotool click 1
at 502 250
shot arc.png
# the click makes it; then the bottom right corner of the rectangle, by its
# bottom side and its right side
xdotool click 1
at 750 402
xdotool click 1
at 898 250
xdotool click 1
# undo takes back the corner made last; the right button ends the command
enter 'undo'
at 600 60
xdotool click 3

# chamfer 5 and 10: the top side of the rectangle and then its left side
enter 'chamfer 5 10'
at 750 102
xdotool click 1
at 602 250
xdotool click 1
at 600 60
xdotool click 3

# a radius of 80 is more than is left of the upright
enter 'fillet 80'
at 300 402
xdotool click 1
at 502 250
xdotool click 1
at 600 60
xdotool click 3
enter 'list last'
xdotool key Return

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
