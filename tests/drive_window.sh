#!/bin/sh
# Drafts in the real window the way a person would, with xdotool pressing the
# keys and moving the mouse. Run by tests/window.rs inside xvfb-run:
#   drive_window.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR: typed.png (the
# program's own snapshot), screen.png (what the X server shows at that
# moment), picking.png (the X server's view while an arc is half picked),
# snapping.png (its view with the mouse near a corner while line asks),
# polar.png (its view with the mouse near a polar guide) and
# listed.png, scrolled.png, forward.png (its view while list is asking, with
# the history at its end, scrolled back, and at its end again).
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

at 400 300
sleep 0.3

# typed points, one per line, then a slip fixed with Backspace
enter 'line'
enter '10,20'
enter '@50<30'
xdotool type --delay 10 '@5,0x'
xdotool key BackSpace Return

# two points picked with the left button, then the right button to finish
at 600 200
xdotool click 1
at 700 100
xdotool click 1
xdotool click 3

# two notches of the wheel towards the screen: the point under the mouse must
# stay put. The end of the line just drawn is there; "none" has the click
# taken as it is, so that what is printed is where the mouse was
xdotool click 4 click 4
enter 'line'
enter 'none'
xdotool click 1

# drag with the middle button: the point under the mouse must come along
xdotool mousedown 2
at 730 120
at 760 140
xdotool mouseup 2
enter 'none'
xdotool click 1
xdotool key Escape

# wheel back out, keypad Enter starts line again, Escape leaves it
xdotool click 5 click 5
xdotool key KP_Enter Escape

# a circle by two clicks: centre, then a point on it 40 pixels (10 units) away
enter 'circle'
at 300 300
xdotool click 1
at 340 300
xdotool click 1

# a rectangle: one corner clicked, the other typed from it
enter 'rect'
at 200 400
xdotool click 1
enter '@30,20'

# a polyline with an arc side, picked: two clicks, a, a third click, Enter
enter 'pl'
at 400 500
xdotool click 1
at 440 500
xdotool click 1
enter 'a'
at 440 460
xdotool click 1
xdotool key Return

# an object snap: with line asking and the mouse 4 pixels right of and 3
# above the corner of the rectangle clicked at 200,400, the screen must show
# the end marker on the corner, and the click must start the line there
enter 'line'
at 204 397
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/snapping.png"
xdotool click 1
enter '@10,0'
xdotool key Return

# polar tracking: a line from 100,0 (pixel 610,449) with the mouse near the
# guide at 45 degrees; the screen must show the guide and its angle, and a
# length typed there must go exactly along it
enter 'polar 45'
enter 'line 100,0'
at 672 388
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/polar.png"
enter '20'
xdotool key Return
enter 'polar off'

# list: a click on the circle drawn above, 5 pixels off it, then a click on
# empty space
enter 'list'
at 343 304
xdotool click 1
at 900 450
xdotool click 1
# with the mouse over the command panel: the screen as it is, then after
# PageUp and a notch of the wheel have scrolled the history back, then after
# PageDown twice has brought the end back
at 400 600
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/listed.png"
xdotool key Prior click 4
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/scrolled.png"
xdotool key Next Next
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/forward.png"
xdotool key Return

# an arc left half picked: with the mouse straight above the centre the
# screen must show the rubber band (a quarter arc and the line to the mouse)
enter 'arc c'
at 600 400
xdotool click 1
at 640 400
xdotool click 1
at 600 340
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/picking.png"

at 500 250
enter "snapshot $out/typed.png"
sleep 0.5
xwd -silent -id "$id" | convert xwd:- "$out/screen.png"
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
