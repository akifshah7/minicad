#!/bin/sh
# Writes the diameter and the radius of a hole and the angle between two
# lines in the real window the way a person would, and then turns one of
# the lines, scales the hole and deletes it, with xdotool on the mouse and
# the keys. Run by tests/window.rs inside xvfb-run:
#   drive_dim_angles.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: placing.png (the hole clicked and the mouse beside it, with
# the diameter a click would make there) and followed.png (the line turned
# and the hole scaled, with the three dimensions).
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

at 800 100
sleep 0.3

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a hole
# 120 pixels across about pixel 200,200, and two lines from pixel 500,400,
# one level and one at 45 degrees
enter 'zoom w 0,0 250,128'
enter 'circle 50.125,77.875 15'
enter 'line 125.125,27.875 @100,0'
xdotool key Return
enter 'line 125.125,27.875 @50,50'
xdotool key Return

# the diameter: a click on the hole, and with the mouse beside it the
# screen shows the dimension a click would make
enter 'dimdiameter'
at 260 200
xdotool click 1
at 330 130
shot placing.png
xdotool click 1

# the radius of the same hole, with its text below it
enter 'dimradius'
at 200 260
xdotool click 1
at 110 330
xdotool click 1

# the angle: a click on each line and one between them
enter 'dimangular'
at 700 400
xdotool click 1
at 600 300
xdotool click 1
at 640 360
xdotool click 1

# the sloping line turned 45 degrees further: a click selects it, a click
# near the corner takes the corner for the base point, the angle is typed
at 600 300
xdotool click 1
enter 'rotate'
at 502 398
xdotool click 1
enter '45'
xdotool key Escape

# the hole 1.6 times the size: a click selects it, a click on it again
# takes its center for the base point, the factor is typed
at 200 140
xdotool click 1
enter 'scale'
xdotool click 1
enter '1.6'
xdotool key Escape

# all three have followed: each is where list is pointed
enter 'list'
at 362 113
xdotool click 1
at 90 360
xdotool click 1
at 624 323
xdotool click 1
xdotool key Return
at 800 100
shot followed.png

# the hole deleted with the Delete key: its two dimensions stay, attached
# to nothing
at 200 104
xdotool click 1
xdotool key Delete

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
