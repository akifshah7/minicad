#!/bin/sh
# Hatches in the real window the way a person would, with xdotool on the
# mouse and the keys: the mouse held over a plate shows the outline a
# click would hatch, a click hatches it round its hole, another fills the
# hole in solid, and a click in an outline with a gap is refused with the
# gap ringed.
# Run by tests/window.rs inside xvfb-run:
#   drive_hatch.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: hover.png (the mouse in the plate, before the click),
# done.png (the two hatches) and gap.png (the ring round the gap).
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
click() { at "$1" "$2"; xdotool click 1; }
shot() { sleep 0.5; xwd -silent -id "$id" | convert xwd:- "$out/$1"; }

at 300 60
sleep 0.3

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a plate
# from 20,20 to 120,100 with a hole of radius 15 in its middle, and beside
# it four lines round a square, the last stopping 4 short of the first
enter 'zoom w 0,0 250,128'
enter 'rectangle 20,20 120,100'
enter 'circle 70,60 15'
enter 'line 140,20 230,20 230,100 140,100 140,24'
xdotool key Return

# the mouse in the plate, at 40,40: the outline of the plate and of its
# hole are shown, dashed, before anything is clicked
enter 'hatch'
at 160 352
shot hover.png
xdotool click 1

# the hole filled in solid by a click in it
enter 'solid'
click 280 272
at 600 480
shot done.png

# a click in the square that does not close: refused, and the gap ringed
click 740 272
at 600 480
shot gap.png
xdotool key Escape

enter 'list last'
xdotool key Return
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
