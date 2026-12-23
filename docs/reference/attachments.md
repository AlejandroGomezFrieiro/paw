# Attachments

<!-- tags: attachment paw_attach.h plugins.attach ara native device-files paw.clips -->

An attachment is a native library that an extension ships, and paw offers it each CLAP plugin that paw makes. An attachment that takes a plugin can use the extensions of the plugin and answer calls to the device, and it can read sound files through paw, get the audio clips of the part, and keep a file beside the state of the device. The [ara](../../extensions/ara/README.md) extension is an attachment, and [About ARA plugins](../explanation/about-ara.md) explains why paw has attachments.

The interface is C, in `crates/paw-plugins/include/paw_attach.h`.

## Load

| Function | Effect |
| --- | --- |
| `paw.plugins.attach(path)` | Load the library at `path` for each plugin that paw makes from now on. Returns the name of the attachment, or nil and the reason. |
| `paw.plugins.attached` | The attachments loaded, by name: the path of each. |

- The library exports `paw_attachment_entry`, which returns a `paw_attachment` with its version (`PAW_ATTACH_ABI`, now 1), its name and three functions.
- paw loads the attachment into each process that hosts plugins, which means the program and each helper that starts after the call.
- paw never unloads an attachment. When its file changes on disk, each helper that starts after the change loads the new file, and paw's own process keeps the old one until you restart paw.
- Load the attachment before the project opens, so that the plugins of the project get it. An extension does this in its `init.lua`.

## The functions of an attachment

| Function | When |
| --- | --- |
| `attach(host, format, plugin)` | paw made a plugin: after its `init`, before its `activate`. `format` is `"clap"`, `plugin` is the `clap_plugin_t`. Return a handle to take the plugin, or NULL. |
| `call(handle, method, data, size, out, write)` | A call to the device. `write` adds to the answer. |
| `detach(handle)` | The device goes. The plugin is not active and is not processed again. |

All three run on the main thread of the process that hosts the plugin.

### What `call` returns

| Value | Meaning |
| --- | --- |
| `PAW_CALL_UNKNOWN` | The attachment does not know the method. paw gives it to the next attachment, then to the plugin. |
| `PAW_CALL_DONE` | Done. The answer is what the attachment wrote. |
| `PAW_CALL_FAILED` | Failed. What the attachment wrote tells why. |
| `PAW_CALL_STOPPED` | Call again with the plugin stopped. paw holds the audio thread off the plugin, deactivates it, calls again and activates it. The part is silent, or passes its sound through, for those blocks. |

### The calls of paw

| Method | Data | Answer |
| --- | --- | --- |
| `paw.file.load` | The file that paw kept for the attachment. Empty the first time. | Nothing. |
| `paw.clips` | The audio clips of the part, as JSON (below). | Nothing. |
| `paw.file.save` | Nothing. | The file to keep, or nothing. |
| `paw.busy` | Nothing. | `1` while the plugin works on something that it shows later, such as an analysis, else `0`. |
| `missing-files` | Nothing. | `{ "count": 2, "file": "/lib/a.wav", "why": "/lib/a.wav: no such file" }` while the plugin plays without some of its files, with how many, the first and why it could not be read, else `null`. |
| `describe` | Nothing. | What the instrument is, as JSON (below). |
| `silent-notes` | The notes to ask about, as JSON (below). | The notes that give no sound, or that do not sound each time, with the reason. |

- paw sends `paw.file.load` when it makes the device, after the state of the plugin. A device that does not know the method keeps no files and gets no clips.
- paw sends `paw.clips` after `paw.file.load`, and again each time the clips of the part or the tempo change, for example after an edit, an undo, or a project that opens. A device that does not know the method is not asked again.
- paw sends `paw.file.save` when it keeps the states of the plugins, which happens when it saves the project, renders, or starts the engine again.
- paw sends `paw.busy` each time a script asks what work is left (`paw.api.pending`, which the tests call before each wait), and while a render waits for its plugins to be ready. The tests' stepped clock and the render wait while the answer is `1`. A device that does not know the method is not asked again.
- paw sends `missing-files` to each plugin of a render that is ready and not bypassed, before the render plays. A count above 0 is a need of the render that is not met (see [Before a file plays](export.md#before-a-file-plays)). A CLAP plugin can answer it through its extension `dev.paw.call/1` too.
- paw sends `silent-notes` to the instrument of each heard part when a render or a measurement of the mix ends, and names those notes in its report. The articulations extension asks it for `:art.check`, for `K` and for the key where step input starts. A CLAP plugin can answer it through `dev.paw.call/1`, and a Lua device through `dev.call`. For an instrument that does not know the method, or whose answer has another form, paw judges only the sound.
- paw asks the first device of a part, when it is the only instrument there. A part with branches of devices and a part that plays a file, such as a frozen one, are not asked. Scripts find the device with `paw.api.part_instrument(part)` and ask it with `paw.api.device_silent_notes(device, notes)`.
- paw waits 2 seconds for the answer of a plugin. After that it goes on without the answer and writes a line to the log, and the plugin plays on.
- A Lua device cannot answer and play at the same time, so paw does not ask it while the song plays.
- paw sends `describe` to such an instrument when its part plays controllers that are not CC 7 or 11, and reads which of them [change the level](#the-description).
- A render makes its own devices, which get the same calls.

### The silent notes

The data of `silent-notes` is the list of notes in the order in which they play:

```json
[ { "key": 57, "velocity": 0.8, "channel": 0, "attribute": [17, 40960] } ]
```

`velocity` goes from 0 to 1, and `channel` counts from 0. `attribute` is the type and the data of the MIDI 2.0 attribute of the note, and a note without one has no such field. The answer lists only the notes that are not sure to sound:

```json
[ { "note": 0, "silent": "always", "why": "has no region" } ]
```

`note` is the place of the note in the data, from 0. `why` holds the words that come after the name of the key, such as `A3 has no region`. `silent` is one of these words:

| Word | Meaning |
| --- | --- |
| `always` | No note like this one sounds. |
| `turn` | The note does not sound, and other notes like it do, for example because the round robin has a gap. |
| `sometimes` | The note sounds or can sound, and other notes like it do not. |
| `switch` | The note is a keyswitch, so its silence is not a fault. |

Answer as if the notes play from a fresh start, because a render makes a new device. Leave out each note that you are not sure of.

### The description

The answer to `describe` is a JSON object. A render reads one field of it, which tells the MIDI controllers that the instrument follows:

```json
{ "controllers": [ { "number": 1, "moves": ["amplitude", "cutoff"] } ] }
```

A controller with `amplitude` or `volume` in `moves` scales the level, and a note that it keeps soft is not a fault. Other words, such as `crossfade` or `choice` (of the samples that play), do not excuse a silent note. The sampler answers with more fields, which its [README](../../extensions/sampler/README.md) lists.

### The clips

```json
{
  "part": { "id": 2, "name": "Vox" },
  "clips": [
    { "id": 5, "name": "take1", "file": "/song/media/take1.wav", "offset": 0.0,
      "start": 2.0, "length": 8.0, "stretch": 1.0, "gain": 0.0, "muted": false }
  ],
  "tempo": [ { "seconds": 0.0, "beat": 0.0 }, { "seconds": 5.0, "beat": 10.0 } ],
  "signatures": [ { "beat": 0.0, "num": 4, "den": 4 } ]
}
```

- `start` and `length` are seconds of the song, `offset` is seconds into the file, and `gain` is in dB.
- Only the audio clips of the part are in the list.
- `tempo` has a point at each tempo change, a point on each beat of a ramp, and a point after the last clip, and the tempo is constant between two points.

## What paw gives an attachment

`paw_attach_host` has the functions below. They read sound files the way paw decodes them (WAV, AIFF, FLAC, MP3, Ogg Vorbis), always as two channels.

| Function | Effect |
| --- | --- |
| `audio_open(path, info)` | Open a file. `info` gets its frames, rate and channels. NULL when paw cannot read it. |
| `audio_read(audio, start, frames, channels, count)` | Read frames into one buffer for each channel. Frames outside the file are silence. Any thread. |
| `audio_close(audio)` | Close the file. |

## The file of an attachment

- The project keeps the file of an attachment as `<n>-<kind>.<name>` in the part folder, beside the `.state` of the device, where `<name>` is the name of the attachment. `devices.chain` names the file in the field `file.<name>` of the device, and [Project files](project-files.md) has the details.
- A JSON copy of a project, such as a safety copy, keeps it in `files`, base64 encoded.
