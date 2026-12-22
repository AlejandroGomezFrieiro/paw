#!/bin/sh
# The tour: the README's first picture. One pass over the core of paw, in
# chapters: move, select and act, regions, find, add a part and a device,
# the piano roll with its grab mode, groups and subprojects, play. Each chapter starts with a
# caption that names its keys. The last chapter undoes every change and
# puts the cursor back, so the GIF loops without a jump.
#
# CHANGES is the count of undo steps that the scene makes. If you add or
# remove an edit, change CHANGES, or the end does not match the start.
# The part numbers (4G) are for the rows at that point of the scene.
. "$MAKE/rig.sh"
SETUP="$TUI_DEMO local bar = paw.time.bar_start
paw.regions.add(bar(1), bar(5) - bar(1), 'Verse')
paw.regions.add(bar(5), bar(9) - bar(5), 'Chorus')
paw.cursor.set_part(paw.parts()[1]) paw.flush()"
CHANGES=8
rig_start
term_start
rec_start tui-tour

cap "Move: j k over parts, w b e over clips, G gg to the last and first part"
pause 2.0; keys 0.35 j j w w e b; key G; pause 0.5; key g g; pause 0.8
expect 'cur 5\.1'
cap "]r jumps to the next region, [r back, 0 to the start of the song"
# The cursor is at bar 5 here, in the last region: 0 first, so that )r has one to go to.
key 0; pause 0.6; key bracketright r; pause 0.6; key bracketleft r; pause 0.6; key 0; pause 0.6

expect 'cur 1\.1'
# Edits 1 and 2: a paste, two faders.
cap "Select and copy: vic selects the melody, y copies it, P pastes it"
keys 0.3 j j j w; keys 0.3 v i c; pause 0.5; key y; pause 0.5; key 0; pause 0.3; key P; pause 1.1
expect 'melody +▏melody'
cap "V selects whole parts: Vk and 3- turn two parts down 3 dB"
keys 0.4 V k; pause 0.3; TYPE_DELAY=120 typ "3"; key minus; pause 1.4

expect '-12\.0'
cap "Regions: znar narrows to the region, its bars count from 1; zw widens"
keys 0.3 z n a r; pause 2.0; keys 0.3 z w; pause 1.0

expect 'the whole song'
cap "Find: / jumps to a clip by name"
key slash; TYPE_DELAY=110 typ "phrase"; pause 0.4; key Return; pause 1.1
expect 'cur 5\.1'
cap "<Space>fc lists every clip and draws the one selected"
key space f c; pause 0.6; TYPE_DELAY=130 typ "fill"; pause 1.6; key Return; pause 0.6

expect 'cur 4\.1'
# Edits 3 and 4: a part and its synth.
cap "Add: o adds a part, a adds a device from a picker"
key G; key o; pause 0.8; key a; pause 0.6; TYPE_DELAY=130 typ "synth"; pause 1.1; key Return; pause 1.2

expect 'added Synth to Part 6'
# Edits 5 and 6: the note drawn, and the same note grabbed and moved.
cap "Piano roll: <CR> opens the clip; 8i draws a note of eight steps"
TYPE_DELAY=150 typ "4G5|"; pause 0.3; key Return; pause 1.1
keys 0.25 W W W; keys 0.25 8 i; pause 0.4; key Escape; pause 0.8
expect 'added 1 note'
cap "Grab: b i holds the note, > moves it later, k up, <Esc> drops it"
keys 0.4 b i; pause 0.9; keys 0.4 greater greater greater greater; pause 0.5; keys 0.5 k k; pause 0.7; key Escape; pause 1.3
expect 'moved \+4 steps, pitch \+2'
cap "<C-w>c closes the piano roll"
key ctrl+w c; pause 0.9

expect 'NORMAL·arrange +cur 1\.1\.00'
# Edits 7 and 8: the group, and the subproject.
cap "Groups: Vj <Space>tg makes a group, znn enters it, zw comes back"
keys 0.3 g g V j; key space t g; pause 0.6; TYPE_DELAY=110 typ "Rhythm"; key Return; pause 0.9
keys 0.3 z n n; pause 1.5; keys 0.3 z w; pause 0.8
expect 'Rhythm +MS'
cap "Subprojects: <C-v> a block, zn, and :scope.write! makes it a subproject"
TYPE_DELAY=150 typ "4G5|"; key ctrl+v; keys 0.3 j dollar; pause 0.5; keys 0.3 z n; pause 0.9
key colon; TYPE_DELAY=70 typ "scope.write! Hook"; pause 0.5; key Return; pause 1.8
expect 'made the subproject'
cap "zw goes back to the song; za on the Hook row shows its parts"
keys 0.3 z w; pause 0.8; TYPE_DELAY=150 typ "4G"; key z a; pause 2.0; key z a; pause 0.6

expect 'closed .Hook under its row'
cap "<Space><Space> plays the song"
key space space; pause 2.8; key space space; pause 0.4
expect 'cur [0-9]+\.[0-9]\.[0-9][0-9]'
cap "${CHANGES}u undoes the tour's ${CHANGES} changes, and the tour starts again"
TYPE_DELAY=150 typ "$CHANGES"; key u; pause 1.2; keys 0.2 g s g g 0; pause 1.6
expect 'undid :scope\.write! Hook'
rec_stop
