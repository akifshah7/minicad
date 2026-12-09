#!/bin/sh
# Dimensions a plate in the real window the way a person would, and then
# stretches, moves and deletes the plate, with xdotool on the mouse and the
# keys. Run by tests/window.rs inside xvfb-run:
#   drive_dims.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: placing.png (both corners given and the mouse below the
# plate, with the dimension a click would make there) and followed.png (the
# plate stretched and moved, with its two dimensions).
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

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a plate
# from pixel 100,400 to 500,100
enter 'zoom w 0,0 250,128'
enter 'rectangle 25.125,27.875 @100,75'

# its width: a click near each lower corner takes the corner, and with the
# mouse below the plate the screen shows the dimension a click would make
enter 'dim'
at 103 398
xdotool click 1
at 497 402
xdotool click 1
at 300 450
shot placing.png
xdotool click 1

# its height: Enter, a click on the right-hand side, a click beside it
enter 'dim'
xdotool key Return
at 500 250
xdotool click 1
at 560 250
xdotool click 1

# stretch the right-hand side 25 to the right: two clicks for the box, a
# click near the lower right corner for the base point, the distance typed
enter 'stretch'
at 480 430
xdotool click 1
at 520 70
xdotool click 1
at 498 398
xdotool click 1
enter '@25,0'

# move the plate alone 5 up: a click on its top side selects it
at 300 100
xdotool click 1
enter 'move'
enter '0,0'
enter '@0,5'
xdotool key Escape

# both dimensions have gone with it: each is where list is pointed
enter 'list'
at 300 430
xdotool click 1
at 660 230
xdotool click 1
xdotool key Return
at 800 60
shot followed.png

# the plate deleted with the Delete key: the dimensions stay, attached to
# nothing
at 300 80
xdotool click 1
xdotool key Delete

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
