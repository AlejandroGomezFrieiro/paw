# How to use articulations with a plugin instrument

You can play the articulations of a plugin instrument, such as the play
styles of a bass or the shorts of a string library. paw keeps the
articulation on each note, and a map tells the plugin about it with its
keyswitches, controllers, program changes or MIDI channels. Each field of
a map is in the README of the
[articulations extension](../../extensions/articulations/README.md).

## Put a plugin with a map on a part

1. Type `:ext.load articulations`.
2. Add the plugin to a part. When paw has a map for the plugin, it binds
   the map to the part, and a message tells you so.
3. If no map names the plugin, type `:art.maps`, and then bind a map by
   its name: `:art.map sine-cc`.

paw has maps for MODO BASS 2 and SINE Player. The map of MODO BASS 2
uses the factory keys of its Control tab, and it was checked with the
plugin. The maps of SINE Player come from its documentation, and nobody
checked them with the plugin, so the message of the binding and `K` on a
note say so. Read the top of a map file before you use it.

MODO BASS 2 plays each note an octave below its key, as a bass part in
other programs is written: key 40 sounds the low E string. `K` on a note
of the part gives the pitch that you hear, for example `Note  E2 (sounds
E1)`. A note below the range of the plugin plays nothing.

## Give notes an articulation

1. Open a clip of the part in the piano roll.
2. Put the cursor on a note, or select notes in visual mode.
3. Press `\a`, choose an articulation and press Enter.

For a modifier that goes over any articulation, for example a palm mute on
the bass, press `\A`.

## Move the keyswitches

Some plugins let you move the keyswitches to other keys. If the
keyswitches of the plugin are an octave lower than the keyswitches of the
map, shift them:

1. Put the cursor on the part.
2. Type `:art.shift -1oct`. `:art.shift -2` moves them two keys down, and
   `:art.shift 0` puts them back.

The part keeps the shift, and the keys that the notes play do not move.

## Make a map of your own for a plugin

1. Type `:art.new My bass`, and paw writes an empty map in
   `~/.config/paw/articulations/`.
2. Add a line that names the plugin, for example
   `match = ["vst3:My Bass"]` or `match = ["plugin:My Bass"]`.
3. Write each articulation, and in its `out` what the plugin needs for it.

| `out` | What the plugin gets |
| --- | --- |
| `"ks=C0"` | a keyswitch |
| `"hold=C0"` | a key held while the notes play |
| `"cc58=0-15"` | a controller value from a range |
| `"pc=3"` | a program change |
| `"ch=2"` | the notes on channel 2 |

4. If the chart of the vendor calls key 60 `C3`, add `middle_c = "C3"`,
   and then write the keys as the chart writes them.
5. If the plugin sounds each note an octave below its key, add
   `sounds = -12`, so that `K` gives the pitch that you hear.

Your own maps come before the maps of paw.

## Name the drums of a drum plugin

Drum plugins have no articulations, so the `drums` extension names their
notes instead. For MT-PowerDrumKit 2, type `:drums.map mt-powerdrumkit`.
