#!/bin/sh
# Makes a block and puts it into the drawing in the real window the way a
# person would, with xdotool on the mouse and the keys: a ring with a
# tick above it is selected with a box and kept as a block, its base
# point given by a click near its centre; the block is inserted with a
# click near the centre of a hole, which the snap puts on the centre
# itself, and Enter where the angle is asked for; and again with a click
# on nothing and a second click straight above it, which turns the block
# a quarter of the way round; and a click on the first inserted ring
# selects all of it.
# Run by tests/window.rs inside xvfb-run:
#   drive_insert.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR the file
# rings.mcad and what the X server showed: carried.png (the block at the
# mouse before the click that puts it down), turning.png (the block on
# its point, turned towards the mouse, before the click that gives the
# angle) and selected.png (the first inserted ring selected).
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

# 4 pixels a unit: the point x,y of the drawing is at pixel 4x-0.5, 511.5-4y
enter 'zoom w 0,0 250,128'
# two rings round 40,40 with a tick above them, and a hole at 150,60
enter 'circle 40,40 10'
enter 'circle 40,40 6'
enter 'line 40,50 40,55'
xdotool key Return
enter 'circle 150,60 3'

# block: the objects by a box dragged round the rings, then Enter; the
# name typed; the base point by a click near the centre of the rings
enter 'block'
at 100 420
xdotool mousedown 1
at 230 290
xdotool mouseup 1
xdotool key Return
enter 'RING'
click 162 349

# insert: the name typed, the block carried at the mouse, a click near
# the centre of the hole, and Enter for the angle: the block as it was made
enter 'select none'
enter 'insert'
enter 'RING'
at 400 200
shot carried.png
click 602 270
xdotool key Return

# again, typed on one line, with a click where there is nothing to snap
# to; then the mouse straight above that point, where the block is shown
# a quarter of the way round, its tick to the left; and a click there
enter 'insert ring'
click 800 150
at 800 60
shot turning.png
xdotool click 1

# a click on the outer ring of the first insert selects the whole of it
enter 'select'
click 640 272
at 300 600
shot selected.png
xdotool click 3

enter "save $out/rings"
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
