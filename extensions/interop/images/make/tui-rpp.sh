#!/bin/sh
# A REAPER project opened in the terminal (the extension's own test
# project), and what paw could not bring over listed.
. "$MAKE/rig.sh"
SETUP="$TUI_DEMO paw.ext.load('extensions/interop')"
rig_start
cp "$ROOT"/extensions/interop/fixtures/rpp/song.rpp "$D/home/song.rpp"
term_start
# The project is open before the recording, so that the scene ends where it
# starts. The project is in the scratch home, so that the paths on screen
# are ~/song.rpp, not the folder of the checkout.
key colon; TYPE_DELAY=20 typ "e! ~/song.rpp"; key Return; pause 2.0; key q; pause 0.8
rec_start tui-rpp
cap ":w copy.rpp writes the project as a REAPER project"
pause 0.8; key colon; TYPE_DELAY=70 typ "w ~/copy.rpp"; key Return; pause 2.0
cap ":e! song.rpp reads a REAPER project, and lists what it could not bring"
pause 0.6; key colon; TYPE_DELAY=70 typ "e! ~/song.rpp"; pause 0.3; key Return; pause 2.6; key q; pause 1.2
rec_stop
