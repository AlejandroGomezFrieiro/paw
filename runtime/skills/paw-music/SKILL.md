---
name: paw-music
description: How to write and change music in paw through its MCP server. Use it to add parts, clips, notes and chords, to edit or transpose notes in the key, to copy clips and repeat bars to arrange a song, and to set the tempo, the time signature and the key.
---

# Write music in paw

Read the skill `skill://paw/paw-session/SKILL.md` first. It tells how the
tools read positions, lengths and pitches.

## Set up the song

`set_project` sets the tempo in beats per minute, the time signature, the
key and the name. A key such as `"D minor"` or `"F# dorian"` is what
`edit_clip` uses to move notes along the scale. Give `tempo_changes` or
`signature_changes` for a song whose tempo or meter changes later on.

## Add a part with its music

`add_part` makes a part and, in the same call, its devices, its clips with
their notes, its routing and its sends. A MIDI part makes no sound without
an instrument, so give it one, such as the built-in `synth` or `drums`:

```json
{
  "name": "Bass",
  "devices": [{"kind": "synth", "params": {"wave": "saw"}}],
  "clips": [{"start": "1.1", "notes": ["E2 0 1/8", "E2 0.5 1/8", "G2 1 1/2"]}]
}
```

The result gives the ids of the part, its devices, its clips and its notes.

## Write notes

A note can be a short string, `"pitch start [length] [velocity]"`:

- `"C4 0 1 100"` is middle C at the start of the clip, one beat long, at
  velocity 100.
- `"E4 2.5 1/8"` starts two and a half beats into the clip and lasts an
  eighth note.
- `"G4 2:1 1/4 90"` starts on beat 1 of the second bar of the clip. In a
  note string, a colon means bar and beat.
- `"C4+E4+G4 2 2"` is a C major chord at beat 2, two beats long.

The length is 1 beat and the velocity is 100 when you leave them out. A
note can also be an object with `pitch`, `start`, `length` and `velocity`.

`add_clip` adds a clip with all its notes to a part that is there. A clip
is as long as the whole bars that cover its notes, unless you give
`length`. A clip can also play an audio file: give `file` in place of
`notes`.

The drum kit of `drums` follows General MIDI. 36 is the kick, 37 the
rim, 38 and 40 the snares, 39 the clap, 42 the closed hi-hat, 44 the
pedal hi-hat and 46 the open hi-hat. The toms are 41, 43, 45, 47, 48 and
50, from low to high. 49 and 57 are crashes, 51 and 59 rides, 53 the ride
bell, 52 a china, 55 a splash, 54 a tambourine and 56 a cowbell.

## Change notes

`get_clip` gives each note with its id. `edit_clip` then changes the clip
and its notes in one call, and it applies its changes in this order:

1. `remove_notes` removes notes by id, by pitch, by a range of starts, or
   all of them.
2. `edit_notes` changes single notes by id: the pitch, the start, the
   length or the velocity.
3. `transpose` moves the notes that are left. A number moves them by
   semitones. `{"degrees": 2}` moves them a third up along the scale, so
   that the notes stay in the key.
4. `velocity` multiplies the velocities, and `set_velocity` sets them to
   one value.
5. `notes` replaces all the notes, and `add_notes` adds more.

Give `key`, such as `"D minor"`, to choose the key of `degrees`. Without
it, each note moves in the key at its beat: the last key change before
the note, or the key of a region over it, else the project's key, else
the key that paw reads from the music there.

`edit_clip` also moves a clip with `start` or `part`, and it can change
the length, the name and the mute of a clip.

## Arrange the song

- `duplicate_clip` copies a clip right after itself, at `at`, or on
  another part, as many `times` as you ask.
- `repeat_bars` copies each clip that lies wholly in a stretch of the song
  to a later place, so `"from": "1.1", "to": "9.1"` repeats bars 1 to 8. A
  clip that crosses the edge of the stretch is skipped, and the result
  names it.
- `mark` adds marks and regions, which are named stretches such as a verse
  and a chorus. You can render a region, and loop it with `transport`.
- `remove` removes parts, clips, devices, lanes, marks and regions.

## Find notes and clips

`find` takes a query over the project, such as `note[pitch>=c5]`,
`clip[name~=riff] > note[vel>100]` or `part:has(device[kind=synth])`. Each
match comes with its kind, its id, its part and its clip, so you can pass
the ids to `edit_clip`.

## Check the result

Call `diagnose` when you have written a part, since a MIDI part with no
instrument plays nothing. Then `render` the song, or one region, to a WAV
file, and read the level of each bar in the result. If a bar that should
play has a very low level, a part is silent there.
