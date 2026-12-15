#!/bin/sh
# The course inside the program: :tutor opens the first lesson in a
# practice project, and its panel follows what you do. The scene starts from
# a new project, which is what the tutor gives back when it closes.
. "$MAKE/rig.sh"
SETUP="paw.ext.load('extensions/tutor')"
rig_start
term_start
rec_start tui-tutor
cap ":tutor! opens the course where you left off: lesson 1, in a practice project"
pause 0.5; key colon; TYPE_DELAY=110 typ "tutor!"; key Return; pause 2.6
pause 0.8; key Return; pause 1.0
cap "The panel says what to do with the exact keys, and notices when it is done"
keys 0.3 space space; pause 1.6; keys 0.3 space space; pause 1.6; keys 0.3 g s; pause 1.2
cap "<Space>hq closes the tutor, and your project opens again"
keys 0.3 space h q; pause 1.5
rec_stop
