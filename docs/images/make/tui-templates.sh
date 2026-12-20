#!/bin/sh
# Templates: the keys part saved with its devices and levels, and made
# again below another part. The program's home is a folder made for the
# scene, so that the path of the template reads as a user's
# (~/.local/share/paw/templates).
. "$MAKE/rig.sh"
PAW_HOME=$(mktemp -d)
SETUP="$TUI_DEMO paw.opt.templates_dir = os.getenv('HOME') .. '/.local/share/paw/templates'"
rig_start
term_start
# Part 3 is Keys, and part 5 Reverb, in the demo song.
keys 0.2 3 G
rec_start tui-templates
cap "\\Ts saves the part as a template: its devices, settings and levels"
pause 2.0; key backslash T s; pause 0.5; TYPE_DELAY=110 typ "Soft keys"; pause 0.4; key Return; pause 1.5
expect 'Soft keys” saved'
cap "\\Ti makes a copy below the cursor part: some of the name will do"
keys 0.3 5 G; key backslash T i; pause 0.6; TYPE_DELAY=110 typ "soft"; pause 0.8; key Return; pause 1.5
expect 'made from a template'
cap "<Space>dd shows the devices that came with it"
key space d d; pause 2.0
expect 'NORMAL·inspector'
key space d d; pause 0.4
# The loop: take the copy back and put the cursor on the first part.
key u; pause 0.5; keys 0.2 3 G; pause 1.2
expect 'NORMAL·arrange +cur 1\.1\.00'
rec_stop
rm -rf "$PAW_HOME"
