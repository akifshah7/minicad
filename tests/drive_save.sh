#!/bin/sh
# Saves and opens a drawing in the real window the way a person would,
# with xdotool on the mouse and the keys: a line drawn with two clicks,
# saved; a save into a folder that is not there typed on one line with
# quit, which must leave the window open; a circle added and the drawing
# saved again under the same name; a file that is not there asked for,
# which is refused; and the first file opened, which takes the circle away
# again and shows the line whole.
# Run by tests/window.rs inside xvfb-run:
#   drive_save.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR the file
# plate.mcad, first.mcad, a copy of it as the first save left it, and
# what the X server showed: saved.png (after the second save) and
# opened.png (after the first file was opened).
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

# 4 pixels a unit with 0,0 at the bottom left of the drawing area
enter 'zoom w 0,0 250,128'
enter 'line'
click 82 430
click 558 74
xdotool click 3

enter "save $out/plate"
sleep 0.5
cp "$out/plate.mcad" "$out/first.mcad"

# refused, and the quit after it with it
enter "save $out/none/plate quit"

enter 'circle 100,60 20'
enter "save $out/plate.mcad"
at 300 600
shot saved.png

# refused, and still asking: the command is typed again in full
enter "open $out/missing"
enter "open $out/first"
shot opened.png
enter 'list last'
xdotool key Return
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
