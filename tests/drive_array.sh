#!/bin/sh
# Arrays in the real window the way a person would, with xdotool on the
# mouse and the keys. Run by tests/window.rs inside xvfb-run:
#   drive_array.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: copies.png (a key selected, array asking for the point to
# carry it round by and the mouse on its corner, with the three copies a
# click would make).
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

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a flange
# of 160 pixels about pixel 500,256, a hole of 16 pixels about pixel
# 620,256, and a key from pixel 560,244 to 592,268
enter 'zoom w 0,0 250,128'
enter 'circle 125.125,64.125 40'
enter 'circle 155.125,64.125 4'
enter 'rectangle 140.125,61.125 @8,6'

# six holes: a click on the hole selects it, a click near the middle of the
# flange gives its center by the cen snap, 6 is typed, and the right button
# twice takes all the way round and turned copies
at 636 256
xdotool click 1
enter 'array p'
at 502 254
xdotool click 1
enter '6'
at 950 60
xdotool click 3
xdotool click 3

# Escape lets go of the hole. The key, four times round and not turned: a
# click on its lower side selects it, the center again by a click, and with
# the mouse near its lower left corner the screen shows the three copies a
# click there would make
xdotool key Escape
at 576 269
xdotool click 1
enter 'array p'
at 502 254
xdotool click 1
enter '4'
at 950 60
xdotool click 3
enter 'n'
at 562 266
shot copies.png
# the click makes them, carried by the corner the end snap gave
xdotool click 1
at 950 60
enter 'list last'
xdotool key Return

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
