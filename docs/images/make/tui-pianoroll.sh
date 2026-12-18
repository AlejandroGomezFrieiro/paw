#!/bin/sh
# The piano roll: the melody's open last bar drawn with the cursor, more
# notes drawn one after the other, the end of the last one grabbed and
# moved, then the bar selected and taken up a semitone.
# The scene makes 5 changes (two draws, a grab, Ctrl-a, Ctrl-x): the end undoes them.
. "$MAKE/rig.sh"
SETUP=$TUI_DEMO
rig_start
term_start
key j w; pause 0.4
rec_start tui-pianoroll
cap "<CR> opens the clip under the cursor in the piano roll"
pause 0.6; key Return; pause 1.0
keys 0.25 W W W
expect 'E5 8\.1\.00'
cap "i draws a note with the cursor: a count is its steps, so 8i is eight steps long"
keys 0.2 8 i; pause 0.5; key Escape; pause 0.9
expect 'wrote 1 note'
cap "<CR> keeps a note and draws the next; K takes a note up an octave"
key i; pause 0.3; keys 0.3 3 l Return 4 l K Return 2 l; pause 0.5; key Escape; pause 1.0
expect 'wrote 3 notes'
cap "a on a note grabs its end: l makes it longer, k takes it up a semitone"
key a; pause 0.6; keys 0.35 l l k; pause 0.6; key Escape; pause 1.2
expect 'changed 1 note: end \+2 steps, pitch \+1'
cap "vib selects a bar; <C-a> takes it up a semitone; gv <C-x> back down"
key 0; pause 0.4; keys 0.25 v i b; pause 0.4
expect 'VISUAL·pianoroll'
key ctrl+a; pause 1.0
expect 'Adim'
keys 0.25 g v; key ctrl+x; pause 1.4
expect 'key Am +▏Am +▏F'
# The loop: close the piano roll, undo the 5 changes, put the cursor and the playhead back.
key ctrl+w c; pause 0.4; TYPE_DELAY=150 typ "5"; key u; pause 0.5; keys 0.2 0 w g s; pause 0.8
expect 'undid'
rec_stop
