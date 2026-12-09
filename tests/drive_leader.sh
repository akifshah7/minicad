#!/bin/sh
# Draws a leader in the real window the way a person would, with xdotool
# on the mouse and the keys: the mouse held near a hole marks it, a click
# puts the arrow on it, the leader to the mouse is shown dashed, two more
# clicks give its line, and the note is typed. Then the hole is moved with
# the mouse, and the leader goes along.
# Run by tests/window.rs inside xvfb-run:
#   drive_leader.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: hover.png (the mouse near the hole, before the click),
# placing.png (the arrow given, the mouse where the next point would go),
# typing.png (the note half typed), done.png and moved.png.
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
# from 20,20 to 120,100 with a hole of radius 15 in its middle, at 70,60
enter 'zoom w 0,0 250,128'
enter 'rectangle 20,20 120,100'
enter 'circle 70,60 15'

# the mouse just outside the hole, up and to the right of it: the hole is
# marked as what the arrow would point at
enter 'leader'
at 326 226
shot hover.png
xdotool click 1

# the arrow is on the hole; with the mouse at 110,113 the leader to there
# is shown dashed, arrowhead and all
at 440 60
shot placing.png
xdotool click 1
# one more point, level with it
click 500 60

# the note, typed with the mouse out of the way: it shows at the end of
# the leader as it is typed (xdotool gives the small o with a stroke for
# the diameter sign, which is taken for it)
at 700 480
xdotool type --delay 30 'Ø30 THRU'
shot typing.png
xdotool key Return
shot done.png

# the hole moved 10 right and 10 down: a click on its lower edge selects
# it, and two clicks away from everything give the move
click 280 332
enter 'move'
click 700 400
click 740 440
xdotool key Escape
at 700 480
shot moved.png

enter 'list last'
xdotool key Return
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
