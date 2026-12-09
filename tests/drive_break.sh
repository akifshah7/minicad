#!/bin/sh
# Breaks, explodes and joins in the real window the way a person would,
# with xdotool on the mouse and the keys. Run by tests/window.rs inside
# xvfb-run:
#   drive_break.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: piece.png (a line picked, its first point given and the
# mouse further along it, with the piece a click would take out).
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

at 950 60
sleep 0.3

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a level
# line along row 400 from column 100 to 600, an upright across it up column
# 300 from row 450 to row 300, a rectangle from pixel 700,100 to 900,300,
# and a circle of 60 pixels about pixel 800,420
enter 'zoom w 0,0 250,128'
enter 'line 25.125,27.875 150.125,27.875'
xdotool key Return
enter 'line 75.125,15.375 75.125,52.875'
xdotool key Return
enter 'rectangle 175.125,52.875 @50,50'
enter 'circle 200.125,22.875 15'

# break: a click on the level line, a click near where the upright crosses
# it, which the int snap puts on the crossing, and the right button in
# place of a second point
enter 'break'
at 200 402
xdotool click 1
at 302 398
xdotool click 1
at 950 60
xdotool click 3

# the piece beyond: a click on it, a click on its middle, and with the mouse
# 100 pixels further along the screen shows the piece a click would take out
at 500 402
xdotool click 1
at 450 400
xdotool click 1
at 550 400
shot piece.png
# the click takes it out; undo puts it back; the right button ends the command
xdotool click 1
enter 'undo'
at 950 60
xdotool click 3

# the circle: a click on it, a click at its top and a click at its left. The
# quarter counterclockwise from the one to the other goes.
enter 'break'
at 740 420
xdotool click 1
at 800 360
xdotool click 1
at 740 420
xdotool click 1
at 950 60
xdotool click 3

# a click on the rectangle selects it, and explode takes it apart
at 800 302
xdotool click 1
enter 'explode'

# Shift and a click drops its left side, and join makes one polyline of the
# other three
at 702 200
xdotool keydown Shift_L click 1 keyup Shift_L
enter 'join'

# Escape lets go of it; the left piece of the level line and the upright,
# which meet but not end to end, are refused
at 950 60
xdotool key Escape
at 200 402
xdotool click 1
at 302 330
xdotool click 1
enter 'join'
enter 'list last'
xdotool key Return

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
