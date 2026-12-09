#!/bin/sh
# Selects and edits in the real window the way a person would, with xdotool
# on the mouse and the keys. Run by tests/window.rs inside xvfb-run:
#   drive_select.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: selected.png (a circle selected by a click), window.png (a
# window half dragged round a rectangle) and crossing.png (a crossing box
# half dragged over a line and that rectangle).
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

at 700 450
sleep 0.3

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a circle
# 40 pixels round pixel 200,200, a rectangle over columns 400 to 600 and
# rows 100 to 300, and a line along row 400 from column 600 to 900
enter 'zoom w 0,0 250,128'
enter 'circle 50.125,77.875 10'
enter 'rect 100.125,52.875 @50,50'
enter 'line 150.125,27.875 225.125,27.875'
xdotool key Return

# a click three pixels off the circle selects it; with the mouse moved away
# the screen shows it in the colour for what is selected
at 243 202
xdotool click 1
at 700 450
shot selected.png

# Shift and a click drops it
at 243 202
xdotool keydown Shift_L click 1 keyup Shift_L

# the left button held and the mouse dragged to the right and down round the
# rectangle: a window, on the screen while the button is down
at 380 80
xdotool mousedown 1
at 500 200
at 620 320
shot window.png
xdotool mouseup 1

# dragged to the left and up over the line and the corner of the rectangle:
# a crossing box
at 950 420
xdotool mousedown 1
at 800 350
at 580 280
shot crossing.png
xdotool mouseup 1

# move both: the base point a click near the corner of the rectangle, which
# snaps to it, the second point typed from it
enter 'move'
at 404 297
xdotool click 1
enter '@-20,10'
enter 'list last'
xdotool key Return

# the Delete key deletes what is still selected
at 700 450
xdotool key Delete

# the circle again, and Escape lets go of it
at 243 202
xdotool click 1
xdotool key Escape

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
