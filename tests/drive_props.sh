#!/bin/sh
# Works the properties panel in the real window the way a person would,
# with xdotool on the mouse and the keys. Run by tests/window.rs inside
# xvfb-run:
#   drive_props.sh MINICAD_BINARY OUTPUT_DIR
# Prints the program's command history. Leaves in OUTPUT_DIR what the X
# server showed: one.png (a line selected, as its layer draws it),
# changed.png (the same line put on another layer and given a colour, a
# lineweight, a line type scale and a line type of its own, by clicks in the
# panel, and let go of)
# and mixed.png (that line and a circle selected together).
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

at 300 450
sleep 0.3

# Two layers: the layer panel comes with the first and takes the right-hand
# 349 pixels, which leaves a drawing area of 651 by 512. The properties
# panel is the foot of that column, 138 pixels from row 374: its heading,
# then a row of 22 pixels each for the layer (from row 400), the colour
# (422), the line type (444), the lineweight (466) and the line type scale
# (488). In each row the arrowhead
# that steps back is at column 742, the value starts at column 754, and the
# arrowhead that steps on is at column 982.
enter 'layer new A red 0.5'
enter 'layer new B green 0.25 hidden'
# 4 pixels a unit with 0,0 at the bottom left of the drawing area
enter 'zoom w 0,0 162.75,128'
enter 'layer set A'
# a circle of 40 pixels round pixel 200,200 and a line along row 400 from
# column 400 to column 560, both on A
enter 'circle 50.125,77.875 10'
enter 'line 100.125,27.875 140.125,27.875'
xdotool key Return

# a click on the line selects it
at 480 402
xdotool click 1
at 300 450
shot one.png

# the arrowhead after its layer: on to B. After its colour, twice: white,
# then red. Before its lineweight: round to the heaviest, 2.11 mm. After its line type
# scale: twice as much, 2.
at 982 411
xdotool click 1
at 982 433
xdotool click 1
xdotool click 1
at 742 477
xdotool click 1
at 982 499
xdotool click 1
# a click on the value of its line type asks at the command line
at 800 455
xdotool click 1
enter 'continuous'
# let go of, it shows as it is now
enter 'select none'
xdotool key Return
at 300 450
shot changed.png

# the line and the circle together
at 480 402
xdotool click 1
at 243 200
xdotool click 1
at 300 450
shot mixed.png

# from colours that vary, the arrowhead before the colour gives both the
# last of the choices
at 742 433
xdotool click 1
enter 'properties list'
enter 'quit'
wait $pid
status=$?
cat "$out/history.txt"
exit $status
