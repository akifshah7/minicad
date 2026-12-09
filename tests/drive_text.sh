#!/bin/sh
# Writes text in the real window the way a person would, with xdotool on
# the mouse and the keys: a label laid along a line by two clicks and typed
# with its spaces and its signs, a note typed a line at a time, and the
# note changed after a click on it.
# Run by tests/window.rs inside xvfb-run:
#   drive_text.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: typing.png (the label typed and not yet entered, shown
# dashed along the line) and done.png (the label and the changed note).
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

# 4 pixels a unit with 0,0 at the bottom left of the drawing area: a line
# from 20,20 to 140,110, which rises 3 in 4
enter 'zoom w 0,0 250,128'
enter 'line 20,20 140,110'
xdotool key Return

# the label: a click near the lower end of the line takes that end for its
# point, the height is typed, a click near the upper end says which way it
# reads, and then the words, spaces and all, with a diameter sign and a
# plus-or-minus sign typed as they are (xdotool gives the small o with a
# stroke for the diameter sign, which is taken for it)
enter 'text'
click 82 430
enter '6'
click 558 74
at 700 400
xdotool type --delay 30 'RISE 3 IN 4, Ø8 ±0.1 hole'
shot typing.png
xdotool key Return

# a note, justified right, with the signs typed as their codes
enter 'mtext right 240,40 5 0'
enter 'NOTE'
enter 'Leg at 45%%d, hole %%c8 %%p0.1'
xdotool key Return

# the note changed: a click on its first line, new words for that line,
# and a height
enter 'textedit'
click 928 344
enter 'line 1 NOTES:'
enter 'height 6'
xdotool key Return
at 700 500
shot done.png

enter 'list last'
xdotool key Return
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
