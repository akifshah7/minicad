#!/bin/sh
# Trims and extends in the real window the way a person would, with xdotool
# on the mouse and the keys. Run by tests/window.rs inside xvfb-run:
#   drive_trim.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: piece.png (the mouse over the piece of a line that a click
# would cut off) and added.png (the mouse near the end of a line that a
# click would carry on).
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
# line along row 300 from column 100 to 500, uprights down columns 200 and
# 400 across it, a circle 100 pixels round pixel 700,300 and an upright down
# column 760 through it
enter 'zoom w 0,0 250,128'
enter 'line 25.125,52.875 125.125,52.875'
xdotool key Return
enter 'line 50.125,27.875 50.125,77.875'
xdotool key Return
enter 'line 100.125,27.875 100.125,77.875'
xdotool key Return
enter 'circle 175.125,52.875 25'
enter 'line 190.125,15.375 190.125,90.375'
xdotool key Return

# trim: the two uprights are picked as boundaries with a click each, and the
# right button says that is all
enter 'trim'
at 202 250
xdotool click 1
at 398 350
xdotool click 1
at 600 100
xdotool click 3

# the mouse over the level line between them: the screen marks that piece
at 300 303
shot piece.png
# and the click cuts it off; the right button ends the command
xdotool click 1
at 600 100
xdotool click 3

# Escape lets go of those boundaries. Trim again: the upright through the
# circle is the boundary, and the side of the circle right of it goes
xdotool key Escape
enter 'trim'
at 762 180
xdotool click 1
at 600 100
xdotool click 3
at 798 302
xdotool click 1
at 600 100
xdotool click 3

# extend, with the same boundary: a short level line right of the upright.
# Near its left end the screen shows what a click would add, dashed.
enter 'line 205.125,52.875 215.125,52.875'
xdotool key Return
enter 'extend'
at 825 303
shot added.png
xdotool click 1
# near its right end there is nothing ahead: said, and nothing changes
at 855 303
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
