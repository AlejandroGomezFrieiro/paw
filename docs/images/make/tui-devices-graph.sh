#!/bin/sh
# The devices view: a compressor wrapped in a layer split, the branch
# lowered by 12 dB for parallel compression, and the solo of a branch.
. "$MAKE/rig.sh"
SETUP=$TUI_DEMO
rig_start
term_start
# Part 1 is Drums in the demo song: gg goes to it.
key g g
rec_start tui-devices-graph
cap "<Space>dd shows the devices, <C-w>k goes to the devices view"
pause 1.0; key space d d; pause 0.8; key ctrl+w; key k; pause 1.0
cap "a adds a compressor, l goes to it"
key a; pause 0.4; TYPE_DELAY=110 typ "compressor"; pause 0.6; key Return; pause 0.8
key l; pause 0.8
cap "gsin then l wraps the node in a layer split"
key g s i n; pause 0.5; key l; pause 1.6
cap "zo opens the split, l goes to a branch, 12- lowers it"
key z o; key l; pause 0.6; TYPE_DELAY=150 typ "12"; key minus; pause 1.6
cap "<Space><Space> plays; \\s solos the branch, again plays both"
key space space; pause 0.8; key backslash s; pause 1.2; key backslash s; pause 1.2; key space space; pause 0.4
# The loop: take back the five changes (the compressor, the layer, the gain,
# the solo and its end), and hide the devices again.
TYPE_DELAY=150 typ "5"; key u; pause 0.8
key space d d; pause 0.5; keys 0.2 g s; pause 0.8
rec_stop
