# MIDI

<!-- tags: midi midi-2 controller-moves event-list midi-output midi-files mpe -->

paw keeps MIDI at the resolution of MIDI 2.0. A MIDI clip holds notes and controller moves, and parts take MIDI from ports and send MIDI to ports. For the reason that paw uses MIDI 2.0, see [About MIDI 2.0 in paw](../explanation/about-midi-2.md), and for MIDI controllers that move faders and parameters, see [MIDI controllers](learn.md).

## Controller moves

A MIDI clip holds notes and controller moves, which are control changes, the pitch wheel, pressure, registered and assignable controllers, and program changes. The values are fractions, not seven-bit steps. A move with a `key` belongs only to the note on that key, as its own pitch bend, pressure or controller, as in MIDI 2.0.

```lua
clip:set_controls({
  { start = 0, type = "cc", number = 64, value = 1 },         -- pedal down
  { start = 2, type = "bend", value = -0.5 },                 -- the wheel
  { start = 2, type = "bend", key = "E4", value = 1 / 48 },   -- one note, a semitone up
  { start = 4, type = "program", program = 12, bank = 258 },
})
part:midi({ type = "cc", number = 1, value = 0.3 })           -- now, to the part's devices
paw.on("midi.in", function(e) end)       -- everything that arrives at a port, for scripts; `e.port` names the port
paw.midi.ump({ type = "cc", number = 74, value = 1 })   -- as a MIDI 2.0 packet: two words
paw.midi.inject_ump({ 0x40903c00, 0xc0000000 })         -- and a packet, as if from a port
```

| Name | Effect |
| --- | --- |
| `clip:controls()` | The controller moves of the clip. |
| `clip:set_controls(list)` | Replace the controller moves. |
| `part:midi(event)` | Send an event to the devices of the part now. |
| `paw.midi.ump(event)` | The event as a MIDI 2.0 packet: two words. |
| `paw.midi.inject_ump(words)` | Inject a packet, as if from a port. |

The event `midi.in` comes for each message at a port, and `e.port` names the port.

A script can take controls of a controller for itself with the input
filter. A key or a controller in the filter does not sound and does not
record. Scripts still get its `midi.in` event, with `e.filtered = true`.

```lua
paw.api.engine_midi_filter("step", { { port = "nanoPAD", note = 36 }, { cc = 64 } })
paw.api.engine_midi_filter("step", nil)   -- removes the list of "step"
```

- Each rule has a `note` or a `cc` (0 to 127). `port` and `channel` (1 to
  16) are optional. Without them, the rule applies to all ports and
  channels.
- Each name keeps its own list. The filter is all the lists together, not
  more than 256 rules.
- The release of a key that a part holds always gets to the part. So no
  note continues to sound when the filter changes.

- paw records the controller moves with the notes.
- When playback starts in the middle of a clip, paw sends the last value of each controller before that point (chase).
- Cut, join, copy and undo keep the moves, and the project file saves them exactly.

### Where controller moves go

| Device | What it gets |
| --- | --- |
| built-in `synth` | the wheel, the sustain pedal, and the bend of each note |
| CLAP plugin | the controllers of each note as note expressions, and the other moves as MIDI 2.0 if the plugin takes it, and as MIDI 1.0 if not |
| VST3 plugin | note expressions and poly pressure, and controllers through the parameters that the plugin assigns to them |
| LV2 plugin, CLAP plugin with MIDI 1.0 only | MIDI 1.0, which has no bend for each note, so the controllers of a note do not reach these plugins and MPE is not available for them |

### Note attributes

A note can have a MIDI 2.0 attribute, e.g., an articulation (`note.attr`, see [The Lua interface](scripting.md)).

- paw records the attribute from a MIDI 2.0 note-on, and the `midi.in` event gives it as `e.attr`.
- paw sends the attribute in the note-ons of MIDI 2.0 ports, and it reaches CLAP plugins that prefer MIDI 2.0 notes, and Lua devices.
- For other devices, the `attr_map` of a part changes the attribute into keyswitches and controllers.
- A MIDI file that `:export` writes has the keyswitches, controllers and programs of the `attr_map` of each part, before each note, so that the file plays the articulations on an instrument that doesn't read the attribute. At each change of articulation, the file has the controllers that the map chases again, at their last value in the file. They have the same tick as the keyswitch and come before it, as when the song plays. `:export song.mid notes=source` writes the notes as they are kept, without them.

## Edit controller moves

### Graphical window

The lanes below the piano roll show the velocities and the controllers
(see [Lanes](piano-roll.md#lanes)). The name of a lane opens a menu of what
it shows.

| Gesture | Effect |
| --- | --- |
| Drag with the pointer | Draw the controller. |
| Drag with the right button | Draw a straight line, with one move at each grid step (with Shift, at each 32nd of a beat). |
| Click the head of a move | Select it. With Ctrl, add it to the selection or remove it. |
| Ctrl and a drag | Select the moves in a box. |
| Drag a selected head | Move the selected moves in time and value, on the grid. |
| `Delete`, `x` | Delete the selected moves. |
| Right click | A menu: select all, clear the selection, delete, clear the controller. |

The selected moves are the selection of the piano roll, a set of moves in visual mode. `x` and `d` on it delete the moves in one undo step, and the keys that act on notes refuse with a message. `Esc` ends the selection, and `gv` gives it back while the moves of the clip are as they were.

### Terminal

`:controls.line cc 74 0 127` draws a line over the selection of the piano roll, or over its full clip. Other forms are `:controls.line bend -8192 8191` and `:controls.line pressure 0 127`.

## The event list

The event list shows each note and move of a clip, with one row for each, in time order. It's an editor of MIDI clips, like the piano roll, so each window of it has its own clip and cursor.

| Column | Value |
| --- | --- |
| time | bar.beat.hundredths |
| kind | `note`, `cc`, `bend`, `pressure`, `registered`, `assignable`, `program` |
| which | the pitch of a note, the number of a controller, the note that a move belongs to |
| value | a velocity, seven-bit steps with the fine part as decimals, the wheel from -8192 to 8191, the bend of a note in cents, for example `+100 cents` |
| length | the length of a note |

Each column is as wide as its widest value, so no value is cut. When the window is too narrow for all five columns, the list leaves out the length, and `K` gives it.

`E` in the piano roll (`:notes.list`) shows the clip of the piano roll in the list, in the same window, and `Ctrl-^` shows the piano roll again. `<Space>ve` in the piano roll or in the list chooses the editor of the window. To see the piano roll and the list side by side, press `Ctrl-w v` and then `<Space>ve` in one of the two windows. In the graphical window, List in the toolbar of the piano roll opens the list in a window of its own.

While `paw.opt.editor_follow` is on, the cursor of the list follows the cursor of the piano roll on the same clip, and the other way round.

| Keys | Effect |
| --- | --- |
| `j` `k` | the next row, the previous row |
| `h` `l`, `<S-Tab>` `<Tab>` | the previous column, the next column |
| `0` `$` | the first column, the last column |
| `<C-d>` `<C-u>` | ten rows down, ten rows up |
| `gg` `G` | the first row, the last row, or the row of the count |
| `<CR>`, `i`, `c`, double click | change the cell under the cursor |
| `x`, `dd`, `<Del>` | delete the row |
| `a`, `o` | add a move at the time of the row |
| `m` | add the note of the row to the selection of the clip, or take it out; `gv` in the piano roll opens that selection |
| `K` | describe the row, with each of its cells |
| `<Space>ve` | show the clip in another editor, in this window |
| `q` | show what the window showed before the list, or close the window |

Scripts use `paw.controls`: `rows`, `cells`, `edit`, `select_box`, `move`,
`line`.

## MIDI input

- paw reads MIDI from each ALSA sequencer port, which with PipeWire includes its MIDI devices, and from ports that appear later.
- A part names its port in `midi_input` by name, so paw finds the port again when you connect the keyboard later, or on a different computer.
- When a port goes away, paw releases the notes that were held on it, and it tells you when the port goes away and when it returns, with the parts that use it. The parts use the port again by its name.
- Step input enters notes from the keys of a port, one note or chord at a time, in the piano roll (see [Step input](piano-roll.md#step-input)).
- paw opens the ports only with a real audio device, or with `paw.api.engine_restart({ midi = true })` (see [Audio devices](audio-devices.md#test-backends)).

| Command, function | Effect |
| --- | --- |
| `:midi.inputs`, `paw.midi.inputs()` | List the input ports. |
| `:midi.select`, `paw.midi.select({ "Keystation" })` | Keep only some ports open, by id or a part of the name, and `nil` keeps all ports. |
| `paw.midi.note_on("C4", 100)`, `paw.midi.note_off("C4")` | Play a note as if from a port (also on the null backend). |
| `paw.midi.inject({ type = "note_on", pitch = 60, velocity = 100, port = "Keys A" })` | Inject an event as if from a port. |
| `paw.midi.open_port("Guitar")` | Make a port of paw that other programs send to. PipeWire and the sequencer show it as `paw: Guitar`, and paw lists it with the inputs, so a part takes it by that name. |
| `paw.midi.close_port("Guitar")` | Remove that port. |

Any program can send to a port of paw, and the [vinput](../../extensions/vinput) extension sends to such a port from a guitar.

### MIDI 2.0 at the ports

paw opens the sequencer as a MIDI 2.0 client and reads Universal MIDI Packets, so a MIDI 2.0 device arrives with all its data and a MIDI 1.0 device arrives as the same events with less resolution. A kernel built with `CONFIG_SND_SEQ_UMP` is necessary for this. Without it, the ports are MIDI 1.0, and paw widens what arrives by the rules of the specification, so both kinds read the same. paw does not support MIDI-CI (see [Limits](limits.md)).

## MIDI output

A part sends what it plays to a port, which means the notes and controllers of its clips and the MIDI input that passes through it, before its devices.

| Way | Example |
| --- | --- |
| Lua | `part.midi_output = { port = "UM-ONE: UM-ONE MIDI 1", channel = 2 }` (`channel` nil keeps the channel of each message) |
| command | `:part.midi_out UM-ONE 2` (some of the name is enough, `none` for no output) |
| lists | the MIDI out entries of the input list (`I`), and of the input menu on the part header in the graphical window |

`paw.midi.outputs()` lists the ports.

### Forms

paw sends MIDI 2.0 where the port takes it, which means that the sequencer has MIDI 2.0 (`CONFIG_SND_SEQ_UMP`) and the program of the port speaks it. The notes, the bends and controllers of each note, and all values then go as Universal MIDI Packets with full resolution, and otherwise paw sends MIDI 1.0, in the form of the route. You set the form with `form` in `part.midi_output`, with `:part.midi_out UM-ONE 2 mpe`, or with the MIDI out form entries of the input list and the input menu.

| Form | Output |
| --- | --- |
| `auto` | The default. MIDI 2.0 where the port takes it, and `plain` if not. |
| `plain` | MIDI 1.0 as each message has it, in seven bits. paw does not send the bend and controllers of each note. The pressure of a note goes as poly pressure. |
| `mpe` | MIDI Polyphonic Expression (see below). |
| `cc14` | Control changes 0 to 31 as pairs of fourteen bits, with the fine part on 32 to 63. |

With `mpe`:

- Each note gets a channel of its own in the lower zone. Channel 1 is for the full instrument, the member channels start at 2, and the zone has 15 member channels unless you set `members`.
- The bend, pressure and brightness (controller 74) of a note are the pitch bend, pressure and controller 74 of its channel.
- paw first sends the zone (the MPE configuration message) with a bend range of 48 semitones, which is the bend range of a note in paw.
- A note takes the channel that was released first, so a release that still sounds does not bend with the next note. If all channels are in use, the note shares the channel with the fewest notes.
- paw sends the moves that come for a note before its start on its channel, immediately before the note.

### Timing

- The audio thread puts a time stamp on each message, which is the time when the message is heard, with the latency of the output and the delay of the plugins. It gives the message through a lock-free queue to a thread that schedules it on an ALSA sequencer queue in real time, so a synth on the port sounds with the parts.
- A stop, a jump, and a turn of the loop end the notes that sound, with an All Notes Off on their channels, and a removed port or a removed part does the same.
- Renders send nothing.
- paw opens the ports when it opens MIDI input (with an audio device, or `engine_restart({ midi = true })`).

### Clock

paw sends the clock of the song to the ports in `paw.opt.clock_out`, so that a drum machine, an arpeggiator or a sequencer plays in time with the song. The option is a list of port names, as `paw.midi.outputs()` gives them, and holds up to 8 ports. It is empty by default, and the status line shows `clock out` while it holds a port.

| When | What each port gets |
| --- | --- |
| The song plays | 24 clock ticks (0xF8) for each quarter note, each on the beat that the tempo map gives it, so the ticks follow tempo changes and ramps |
| Play from the start of the song | Start (0xFA) |
| Play from another place | The song position (0xF2) of the next sixteenth note, then Continue (0xFB), and the ticks start on that sixteenth |
| Stop | Stop (0xFC) |
| A jump or a turn of the loop while the song plays | Stop, the song position and Continue, or Stop and Start when the song goes back to its start |
| A jump while the song is stopped | The song position |

The ticks have the same time stamps as the notes on their beats, with the latency of the output and the delay of the plugins. A count-in sends no ticks, and paw sends no ticks while the song is stopped. The song position counts sixteenth notes up to 16383, which is bar 4096 in 4/4.

### Ports of paw

`paw.midi.open_output("To Surge")` makes an output port of paw that other programs read from (`paw out: To Surge`), and a part that sends to `To Surge` plays them. `paw.midi.close_output` removes the port.

Copies of a part send to the same port, and templates and project files keep the port by its name.

On a kernel without `CONFIG_SND_SEQ_UMP`, only the MIDI 1.0 forms go through a sequencer. The MIDI 2.0 output uses the same packets as the plugins and the codec of the tests, but nobody has tried it through a sequencer.

## MIDI files

paw opens `.mid`, `.midi`, `.smf` and `.kar` files in format 0, 1 and 2, with any number of ticks for each beat, or SMPTE frames.

| Command | Effect |
| --- | --- |
| `:open song.mid`, `:e song.mid` | Open the file as a new project. |
| `:import song.mid` | Add the parts of the file to the open project, below the part at the cursor, with the start of the file at the edit cursor, as one undo step. The tempo map of the project does not change. |
| `:import song.mid tempo=yes` | Do the same, and use the tempo map of the file from the cursor. |
| `:clip.import riff.mid` | Put all the notes of the file in one clip on the part at the cursor. |
| `:export song.mid` | Write the project as a format 1 file, with its tempo map, time signatures, the key of the song and its key changes, marks and regions. A mark and the start of a region are marker events (`FF 06`), and a mark of kind `cue` is a cue point (`FF 07`). Each part gets a channel of its own, and a drum part gets channel 10. |
| `:export clip riff.mid` | Write the clip at the cursor. |
| `:'<,'>export part.mid` | Write the selected parts. |
| `:export clip riff.midi2` | Write the clip at the cursor as a MIDI 2 clip file. |

[Export](export.md#midi-files) gives the ranges and the words that MIDI files take.

A file that opens as a project gives these results:

- one part for each part of the file that has notes (paw splits a format 0 file by channel), with the name of the part, or "Channel N"
- one clip on each part, over the bars that it plays, where the controllers, pitch bend, pressure and program changes become controller moves of the clip (the curve editor shows them at `paw://clip/C/control/cc/N`)
- the tempo map, time signatures and markers of the file, as marks (a cue point, `FF 07`, becomes a mark of kind `cue`), and each key signature as a key change (`paw.harmony.key_changes`)
- the lyrics, on the notes where they start (`note.lyric`). A lyric at a place where no note starts goes on the next note, and a lyric after the last note is dropped. The message names each lyric that moved or was dropped
- the built-in drum kit on a part that plays only on channel 10, while the other parts have no instrument, as a new part has none

The new project has no file, so `:w` asks for a path and never writes over the `.mid` file. paw does not import what has no place in paw (sysex, text), and the message says how much it left out. In Lua, use `paw.midifile` (see [The Lua interface](scripting.md)).
