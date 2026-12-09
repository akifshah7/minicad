#!/bin/sh
# Works the dimension style panel in the real window the way a person
# would, with xdotool on the mouse and the keys: makes a style current,
# steps its settings, types one, and makes, renames and deletes styles.
# Run by tests/window.rs inside xvfb-run:
#   drive_dimstyle.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: before.png (two dimensions in Standard and the panel just
# come), styled.png (both in a style of larger text, in inches as
# fractions) and gone.png (back in Standard, the panel gone with the last
# style but Standard).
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
# 100 long with its length under it, and a hole with its diameter
enter 'zoom w 0,0 250,128'
enter 'line 20,40 120,40'
xdotool key Return
enter 'circle 70,85 15'
enter 'dim 20,40 120,40 70,22'
enter 'dimdiameter 85,85 @18,18'

# a second style brings the panel: in a window 1000 by 700 its rows for
# Standard and SHOP are at y 185 and 207, the five settings from y 251 down
# 22 apart, and the buttons at y 362
enter 'dimstyle new SHOP'
shot before.png

# a click on the row of SHOP makes it the current style
click 760 207
# both dimensions are put in it: the row is clicked for the name
enter 'select all'
enter 'dimstyle put'
click 760 207
xdotool key Escape

# the arrowhead after Text twice, the one before Arrow once, the one after
# Units three times, and a click on the value of Decimals to type it
click 982 273
xdotool click 1
click 778 251
click 982 339
xdotool click 1
xdotool click 1
click 880 317
enter '4'
at 300 60
shot styled.png

# New, and a name; Rename, the row of the new style (the third, now that
# the rows begin a row higher), and another name
click 680 362
enter 'SPARE'
click 746 362
click 760 207
enter 'ROUGH'

# Standard made current by its row, then Delete and the row of SHOP: it has
# two dimensions, so the next row clicked says where they go, ROUGH
click 760 163
click 830 362
click 760 185
click 760 207
# and ROUGH deleted into Standard: with one style left the panel goes
click 830 362
click 760 207
click 760 185
enter 'list 70,22'
xdotool key Return
at 300 60
shot gone.png

enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
