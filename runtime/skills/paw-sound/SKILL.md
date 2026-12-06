---
name: paw-sound
description: How to shape the sound of a song in paw through its MCP server. Use it to choose and set instruments, effects and plugins, to edit a part's chain of devices as text in the chain language, to route parts to buses and sends, to automate levels and parameters, and to mix to a loudness target with paw's measurements.
---

# Shape the sound in paw

Read the skill `skill://paw/paw-session/SKILL.md` first. It tells how the
tools name parts and devices, and how to check what you made.

## Choose a device

A device is an instrument or an effect on a part, and a plugin is a device
that another program made. `find_devices` searches the built-in devices
and the installed CLAP, LV2 and VST3 plugins by words, such as `"reverb"`
or `"eq"`, and it lists the built-in devices first. The built-in devices are
always there, with no plugin:

- Instruments: `synth`, a subtractive synth, `drums`, a General MIDI drum
  kit, and `sampler`, a kit of samples.
- Effects for tone and dynamics: `eq`, `compressor`, `limiter`, `gate`,
  `saturation`, `gain` and `utility`.
- Effects for time and space: `delay`, `reverb`, `chorus`, `flanger`,
  `phaser` and `tremolo`.
- Tools: `meter`, `tuner`, `mono` and `stereo`.

`add_device` puts a device at the end of a part's chain, or at `index`. Its
`kind` is an exact kind or words to search for, and its `params` set
values by the key or the name of a parameter. A parameter with choices
also takes the name of a choice, as in `{"wave": "square"}`. The result
gives the id of the device and each parameter with its range.

`get_device` lists the parameters of a device with their values, ranges
and units. A plugin can have hundreds of parameters, so give `filter`.
`set_device` changes parameters, bypasses a device, or moves it in its
chain or to another part. Each device also has `fx_wet` and `fx_gain`, the
mix of the dry and the processed sound and the gain after the device.

## Edit a chain as text

The chain language writes the devices of a part as text, one device on a
line with its id and the values that are not at their defaults:

1. `chain_read` gives the text of a part's chain, with a `rev` in its
   first line.
2. Change the text: add a line, remove one, or change a value.
3. `chain_check` reports each error, warning and hint, with its line, its
   column and a fix when it has one.
4. `chain_apply` makes the chain what the text says, and it lists each
   change. Give `dry_run` to see the changes first. It refuses a text with
   an error, and a text whose `rev` is older than the chain, unless you
   give `force`.

The manual page `paw://help/chain-language.md` describes the language.

## Route and send

A part plays into the master, unless its `output` names another part. To
make a bus, add a part with no clips and set the `output` of the parts
that should play through it. A send copies a part's sound to another
part at a level in dB, which suits a shared reverb. Give `sends` to
`add_part` or `set_part`, and note that `sends` in `set_part` replaces the
whole list.

## Automate

`automate` writes points of a part's volume or pan, or of a device's
parameter when you give `device` and `param`. The points are
`[position, value]` pairs joined by straight lines, as in
`[[0, -40], ["5.1", 0]]` for a fade in over four bars. Points at the same
beat make a step. While the song plays or renders, an automation lane
that is on overrides the fader or the parameter.

## Mix with measurements

You can't hear the mix, so measure it, and change one thing at a time:

1. `diagnose` with `measure` renders the song and reports silence,
   clipping, an over-hot true peak and the parts that clip.
2. `render` with `parts` renders only some parts, with the buses that they
   play through. With `stems`, it writes each part to its own file. Read
   the RMS and the spectrum of each to balance the parts.
3. `render` of the whole song gives the integrated loudness in LUFS, the
   loudness range, the true peak, the stereo width and correlation, and
   the octave bands of the spectrum.

A common goal for music that streams is an integrated loudness near
-14 LUFS and a true peak at or under -1 dB. `render` with `loudness` and
`normalize` brings the file to a level, but it changes only the file, not
the mix.

The meter of `get_part` is the live meter of the engine, which reads
-120 dB when nothing plays, so use `render` or `diagnose` to measure a
part. The manual page `paw://help/check-the-mix.md` tells how a person
checks a mix in paw.
