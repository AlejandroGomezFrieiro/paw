---
name: paw-session
description: How to drive a session of paw, the personal audio workstation, through its MCP server. Read it before the first tool call. It tells how the tools name parts, clips and notes, how they read positions, lengths and pitches, how undo works, and how to check the sound of what you made when you can't listen.
---

# Drive a session of paw

paw is a music program that runs on the user's computer. The MCP server
gives you typed tools that read and change the project that is open in
paw. Each change goes through paw's own interface, so the user sees it at
once, and they can undo it with the same keys as their own edits.

## Start with the project

Call `get_project` first. It gives the tempo, the time signature, the key,
the length of the song, the marks and regions, and each part with its
devices, clips and automation lanes. The ids that it shows are the ids
that the other tools take.

A part is a row of the song that holds clips and a chain of devices. Other
programs call it a track. The master part is id 0, and you can also call
it `"master"`.

For the details of one thing, use `get_part`, `get_clip` or `get_device`. To
find things by a rule, use `find`, which takes a query such as
`clip[name~=riff] > note[pitch>=c5]`.

## Names and ids

Parts, devices, clips, notes, marks, regions and automation lanes have
numbers as ids. Parts, marks and regions can also have names, and a tool
that takes a part accepts its id, its name or any unique part of the name,
in any case. Note ids come from `get_clip`, and a note keeps its id
through every edit.

## Time

A position that is a JSON number counts beats from the start of the song,
where a beat is a quarter note and 0 is the start. A position that is a
string counts bars and beats from 1, so `"5.1"`, `"5:1"` and
`"bar 5 beat 1"` all mean the first beat of bar 5, and `"2.3.50"` is half a
beat after beat 3 of bar 2.

The start of a note is relative to the start of its clip. A length is a
number of beats, a text such as `"2 bars"`, or a note value such as
`"1/8"`, `"1/16"` or the dotted `"1/4."`. A whole note is 4 beats.

## Pitches

A pitch is a note name with its octave, or a MIDI number. Middle C is C4,
which is MIDI 60. Sharps take `#` and flats take a lowercase b, as in `F#3` and
`Bb2`. A chord joins its notes with `+`, as in `"C4+E4+G4"`.

## Volumes and values

Volumes and send levels are in dB, and pan goes from -1 (left) to 1
(right). The parameters of a device use their own ranges, which
`get_device` gives.

## Results

Each tool answers with text for you to read, and with the same data as
JSON in `structuredContent`. Read the JSON when you need a value back. A
result shows the state after the change, so you don't need to read the
project again.

A failure is a tool result with `isError` and a message that says what was
wrong. Read the message and call the tool again with the fix.

## Undo

Each call of a tool that writes is one undo step, and its name starts with
`mcp:`, such as `mcp: add_part Bass`. A call that fails changes nothing.
To make several changes one step, which the user can undo with one key,
put them in a `batch`. If one step of a batch fails, none of them is kept.

`undo` takes back the last step, or more with `steps`, and its result says
what each step was. `undo` with `list` shows the history and changes
nothing. Steps that the user made in paw are in the same history, so read
the list before you undo more than your own steps.

## Check what you made without ears

You can't hear paw, so measure it:

1. Call `diagnose` to find what will not be heard, such as a MIDI part
   with no instrument, a muted send or a note after the end of its clip.
   With `measure`, it also renders the song and reports silence, clipping
   and the loudness.
2. Call `render` to write the song, a region or some parts to a file. Its
   result gives the loudness in LUFS, the true peak, the level of each bar
   and the spectrum.
3. Call `analyze_audio` to measure a file that is already there, such as
   an earlier render or a sample.

The `transport` tool plays the song on the user's speakers, which is for
the user, not for you.

## Save

`project_file` saves the project, opens a file or starts a new project.
Opening and starting a new project refuse to drop changes that aren't
saved, unless you give `discard`. Ask the user before you do that.

## More to read

- The skill `skill://paw/paw-music/SKILL.md` tells how to write and change
  music: parts, clips, notes, chords and the key.
- The skill `skill://paw/paw-sound/SKILL.md` tells how to choose
  instruments and effects and how to mix.
- The manual is in the resources `paw://help/<page>`, and the Lua interface
  is in `paw://reference/api` and `paw://reference/lua`.
