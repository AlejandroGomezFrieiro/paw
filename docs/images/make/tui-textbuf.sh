#!/bin/sh
# The parts as a text buffer under the arrange view, edited with Vim's
# keys and written as a plan.
. "$MAKE/rig.sh"
SETUP=$TUI_DEMO
rig_start
term_start
rec_start tui-textbuf
cap ":sp paw://parts shows the parts as text, one a line"
pause 0.5; key colon; TYPE_DELAY=90 typ "sp paw://parts"; pause 0.3; key Return; pause 1.2
expect 'paw:..parts +Parts'
cap "Vim's own keys edit it: cw renames a part, 3<C-x> takes 3 dB off"
keys 0.25 j j j; TYPE_DELAY=160 typ "cw"; TYPE_DELAY=100 typ "Melody"; key Escape; pause 0.5
keys 0.25 w w 3 ctrl+x; pause 0.9
expect '4~ Melody'
cap ":w shows the plan; y applies it as one undo step"
key colon w Return; pause 2.0
expect 'Write paw:..parts: 2 changes'
key y; pause 2.0
expect 'written: 2 changes, one undo step'
# The loop: close the text window and undo the plan (one step).
key ctrl+w c; pause 0.4; key u; pause 0.8
expect 'NORMAL·arrange +cur 1\.1\.00'
rec_stop
