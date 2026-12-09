# Select by typed corners, copy, and check the copy with list. Nothing here
# uses the mouse, so it does the same at any zoom and window size.
#   xvfb-run -a target/debug/minicad --script examples/copy.cmd --shot copy.png

# a small plate around the origin: outline 120 x 80, a bore, two holes 28
# from the centre at 30 and 150 degrees (their X is not a round number), and
# a slot
rectangle -60,-40 @120,80
circle 0,0 d 30
circle 28<30 4
circle 28<150 4
polyline -20,-30 @40,0 a @0,10 l @-40,0 a close

# a window between two typed corners takes what is wholly inside it, edges
# included: the corners here are the outline's own
select w -60,-40 60,40

# copy it: the base point is the lower left corner, found by an end snap
# from a point typed near it, and the second point is 150 to the right
copy end -61,-41 @150,0
zoom extents

# every object of the original, then its copy, by a point on each
list
-60,-40
90,-40
15,0
165,0
24.248711305964285,18
174.2487113059643,18
-24.248711305964285,18
125.75128869403571,18
-20,-30
130,-30
!enter
