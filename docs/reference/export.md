# Export

<!-- tags: export exporting render rendering stems bounce export-tags midi-export project-export -->

An export writes the song, a stretch of it, or its parts to files: sound
files, MIDI files, or a project folder. For the steps, see
[How to export a song as WAV, FLAC or MP3](../how-to/export-a-song.md),
[How to export stems](../how-to/export-stems.md) and
[How to export MIDI for another program](../how-to/export-midi.md).

## Commands

| Command | Effect |
| --- | --- |
| `:export` | Export the song, a stretch of it, or its parts to sound files or MIDI files (see `:export`). |
| `:export!` | The same, with no plan first, and it replaces files. |
| `:export project out/` | Write what the window shows as a project folder (see Project folders). |
| `:export.preset mine` | Save the words of the last export as the preset `mine` of the project (see Presets). |
| `:export.preset! mine` | The same, and replace the preset `mine` of the project. |
| `:export.preset` | List the presets, and where each one comes from. |
| `:export.cancel` | Stop the export and the files that wait after it. |
| `:export.tags` | Show or set the tags of the project (see Tags). |
| `:bounce` | Render parts to a new audio part (see Bounce). |

## `:export`

`:export` writes the mix of the song to `renders/<project>.wav` in the
folder of the project. A range before the command chooses the parts and
the time, as it does for each command that takes a range (see
[Ex commands](ex.md#ranges-of-time)), and the words after it choose the files.
Inside a subproject, the bars of the range are the bars of the subproject, and
paw writes the stretch of the song where the window plays them:

```
:[parts] [time] export[!] [preset] [target] [word=value ...]
```

| Line | What paw writes |
| --- | --- |
| `:export` | the song, through the master, to `renders/song.wav` |
| `:export song.flac` | the song as a FLAC file |
| `:17,32export bridge.wav` | bars 17 to 32 |
| `:export in=loop loop.wav` | the loop |
| `:export in=Chorus` | the region Chorus |
| `:t/Drums/export drums.wav` | the group Drums alone, through the master |
| `:t2,t4export` | parts 2 to 4 as one file, `renders/<names>.wav` |
| `:'<,'>export` | the parts and the time of the selection |
| `:export stems` | one file for each group (a preset, see below) |
| `:export parts` | one file for each part |
| `:export regions` | one file for each region |
| `:export each=region,group` | one file for each group in each region |
| `:export song.mid` | the song as a MIDI file (see MIDI files) |
| `:export clip riff.mid` | the clip at the cursor as a MIDI file |
| `:export project ~/lib/Ballad/` | what the window shows, as a project folder |
| `:export delivery` | the files of each export of the preset `delivery`, a list (see Presets) |

The ending of the target sets the format. `.mid` and `.midi2` write MIDI
files (see MIDI files). An ending of another program's file, such as
`.rpp`, writes the whole project in that format, with no range (see
`:help formats` for the list). Before it replaces a file of another
program that is there, outside `renders/`, paw shows the plan, as for a
sound file or a MIDI file: press `y`, or type `:export!`. `:w song.rpp`
over a file that is there shows the same plan, and `:w! song.rpp`
replaces it with no plan.

### The words

| Word | Values | Default |
| --- | --- | --- |
| `each=` | `group`, `part`, `region`, `clip`, or two joined: `region,group` | one file |
| `tap=` | `pre`, `post`, `groups`, `master` (see the table of `tap` under Lua) | `master` |
| `returns=` | `in`, or `own` for a file of each return and files of the other parts without the returns | `in` |
| `channels=` | `stereo`, `mono`, or `auto` (one channel when both sides are equal) | `stereo` |
| `in=` | `loop`, or the name of a region | the song |
| `format=` | `wav`, `flac`, `mp3`, `ogg`, `opus`, when the target has no ending, or `project` for a project folder | `wav` |
| `level=` | with `each=region`: a level from 1, or `leaves` | every region |
| `wait=true` | export in the foreground | |
| `tail=`, `settle=`, `missing=`, `rate=`, `bits=`, `dither=`, `quality=`, `bitrate=`, `normalize=`, `loudness=`, and the tags | see Sound files | `tail=2` |

- `each=group` makes one file for each group at the top level, and one for
  each part outside a group. A part outside a group that plays into a
  group is in the file of that group. In a window narrowed to a group,
  the top level is the inside of the group.
- Without `each=` and without a range of parts, a window narrowed to a
  group exports the mix of the group. When parts of the group are soloed,
  the file holds only them, as the window plays them. A soloed part
  outside the group is not in the file, and the message at the start of
  the export and its plan name it, for example `Bass, soloed outside
  Drums`.
- `each=part` makes one file for each part that has clips. With a range,
  a group of the range gives the parts inside it.
- `tap=pre` and `tap=post` need parts: a range of parts, or
  `each=group`, `each=part` or `each=clip`.
- The file of a part inside a subproject has each place where the
  subproject plays in the song, with `tap=pre` and `tap=post`.
- A return is a part that a send reaches and that has no clips, such as
  a reverb. With `returns=in`, a return plays in the file of each part
  that sends to it, and it has no file of its own. With `returns=own`,
  `each=group` and `each=part` also make one file for each return, which
  holds the return alone as the parts that send to it feed it. The files
  of the other parts are then dry, without the returns, so the files
  still add up to the mix. `returns=own` goes with `tap=groups` and
  `tap=master`.
- A word typed after a preset changes the word of the preset:
  `:export stems format=flac`.

### Presets

A preset is a name for a set of words of `:export`. `:export stems` takes
the words of the preset `stems`. A word that you type after the name wins,
as in `:export stems format=flac`, and a target that you type after it
takes the place of the target of the preset, as in `:export stems out/`.

A preset is a template of the kind `export`, so it is a file
`<name>.json` in a folder `templates/export/`. paw looks for a preset in
four places, and the first one that it finds wins:

1. The project, in `templates/export/` of the project folder, so its
   presets go with the song to another computer. `:export.preset` saves
   one there, and `u` takes the save back.
2. Your presets, in `~/.local/share/paw/templates/export/`
   (`$XDG_DATA_HOME/paw/templates/export/` when `XDG_DATA_HOME` is set).
3. The presets of the extensions, in the folder `templates/export/` of
   each extension that is loaded.
4. The presets of paw, in the table below.

| Preset | Words | Files |
| --- | --- | --- |
| `mix` | none | `{project}.wav` |
| `review` | `format=mp3 quality=high loudness=-14` | `{project}.mp3` |
| `stems` | `each=group tap=groups channels=auto` | `stems/{group}.wav` |
| `parts` | `each=part tap=post channels=auto` | `parts/{part}.wav` |
| `regions` | `each=region` | `regions/{n} {region}.wav` |
| `project` | `format=project` | `{project}-export/`, a project folder (see Project folders) |

The file of a preset holds the preset under `"data"`. It is the words of
`:export` as text, a list of such texts for several exports, or a table
with a target and words:

```json
{ "data": "stems format=flac" }
{ "data": ["mix format=flac", "stems"] }
{ "data": { "target": "club/{group}.wav", "words": { "each": "group", "bits": "16" } } }
```

- The words of a preset can name a preset of the same name, and that name
  is then the preset of the next place. For example, `stems.json` with
  `"stems format=flac"` in the project changes the format of the stems of
  paw.
- A file of a preset that is not JSON, or that has no `"data"`, makes the
  export fail, and the message names the file and the reason. The list of
  `:export.preset` and the picker show that preset as `BROKEN` with the same
  message, and the other presets work.
- A preset that is a list of exports gives one plan, one confirm and one
  queue for all of their files. The words that you type after its name go
  to each export, and it takes no target. Each export of a list writes
  sound files.
- `:export.preset mine` saves the words of the last `:export` as they
  were typed, with the presets that are text in them put in place. It does not save the range. To export a part with a
  preset, type the range before it: `:t/Drums/export mine`.
- The name of a preset is one word of letters, digits, `-` and `_`.
- `:export.preset` alone shows the presets in a float, with where each
  one comes from (`project`, `user`, the name of an extension, or `paw`)
  and its words. A preset that hides another of the same
  name says so. `q` closes the float.

### Names and folders

The target is a file, a folder that ends in `/`, or a name with fields:

| Field | What it holds |
| --- | --- |
| `{project}` | the name of the project |
| `{part}`, `{group}` | the name of the part or group of the file |
| `{parts}` | the names of the range, joined with `+` |
| `{region}` | the name of the region, with the regions around it: `Chorus 2 - Verse A` |
| `{n}` | the number of the file in the set, with two digits |
| `{date}` | the date, as `2026-11-23` |

- A name with no folder goes into `renders/` of the project. A path with a
  folder goes there, and `~/` is the home folder.
- With `each=` and a target without its field, paw adds the field:
  `:export stems out/` writes `out/Drums.wav`.
- When two files get the same name, the second one gets a number:
  `Bass 2.wav`.
- paw replaces a file in `renders/` without a question. To replace a file
  in another folder, press `y` in the plan or type `:export!`.

### The plan

Before an export of more than one file, or one that replaces a file
outside `renders/` in any format, paw shows the plan in a float. The plan lists each
file with what it holds, when, its tap and its channels. Below the files,
it names the muted parts that it leaves out and each device that did
not load, which the files play without. It also says when a
compressor, limiter or gate on a group or on the master hears each file
alone, so that each file is louder than its share of the mix. It also
names the plugins that play in the files, with their parts. The built-in
devices play the same in each render, but a plugin can play at random,
and then the files add up to the mix only nearly.

When a part sounded different in two renders of the same time with no
edit between them, the plan names the plugins that the part had then
apart, until you open another project or quit paw.

| Key | Effect |
| --- | --- |
| `y`, `Enter` | write the files; one that you typed before the plan showed does nothing |
| `j`, `k` | scroll |
| `:` | close the plan, write nothing, say so and open the command line, so the `Enter` of a typed command never writes the plan |
| another key, such as `n`, `q` or `Esc` | close the plan, write nothing and say so: the key does nothing more |

A range of only muted parts writes nothing, and the message says so.

### Progress and the result

The files render one at a time, in one queue. The status line shows
`exporting 3/12 Bass.wav 43% · <Esc> asks to stop`. When an export of many files
starts each file, a message names it, with the time that the export still
needs at the speed of the files before it, for example `exporting 3 of 12:
renders/stems/Bass.wav, about 4:10 left · <Esc> asks to stop`.

`Esc` in normal mode asks before it stops an export, so a hand that types
`Esc` before each command loses no render. For an export of one file, the
question is `Stop the export of renders/mix.wav? y stops it with no file
written, n lets it go on`. For an export of many files, it is `3 of 12
files are written, and they stay. Stop the export? y stops it, n lets it
go on`.

One key answers it, as each question of paw: `y` stops the whole
queue, and the files that were written stay. `n` or `Esc` lets the export
go on. Another key closes the question and then does its own work, so
`:` opens the command line. A `y` that you type before the question shows, as in
a fast `Esc` `y` `y`, stops nothing. When you type other keys so fast after `Esc`
that the question does not show, a message says that the export goes on.

`:export.cancel` stops the export at once, with no question. A render that
a script starts with `paw.render(path, { background = true })` asks in the
same way, and `:export.cancel` stops it too. With more than one of these
renders, the question is about all of them, and `y` stops each one that still
runs or waits.

`Esc` does not ask about a render that paw makes for itself, and does not stop
it. Examples are a freeze, which `:unfreeze` stops, and the files of
`paw.opt.scope_rest = "frozen"`.

When you export some parts into one file, the message gives the count and the
names of the parts whose sound is in the file, for example `wrote renders/x.wav
with 3 parts: Vln I, Vln II and Vln III (0:04, peak -5.4 dB)`. Of more than
four parts, it names the first four and counts the rest.

- A muted part is not counted, nor is a part that gives no sound in the time of
  the file.
- A return is counted when the file holds its sound.
- A group is not counted, and its parts are. A group that has clips of its own,
  or that is frozen, is counted.
- A file of one return with `returns=own` names the return alone.

The message at the end also counts what the files leave out, and the
quickfix list `what <file> leaves out` holds each of them, the errors
first, for example `wrote mix.wav (0:04, peak -6.0 dB); :copen lists what
it leaves out: 1 error (Bass: plays 2 clips and has no sound in the
file)`. When the export writes several files, each line of the list begins
with the files that it is about, for example `a.wav and b.wav: Kick: plays 1
clip and has no sound in the file`. Two files with the same name are named with
their folders. The list holds these:

- A part that plays clips and has no sound in the files, for example
  because its instrument is bypassed.
- A part whose notes play for some bars and give no sound there, for
  example `Bass: has no sound in bars 1-4 and 9, where its clips play
  notes`. paw listens to the part after its devices and before its fader,
  so a fade or a low fader is not named. The bars end where the file ends.
  When the instrument knows the cause, the line ends with the key and the
  cause, for example `A3 has no region`.
- A plugin or a sound file that the files play without, and a plugin that
  plays without some of its own files, with `missing=skip`.
- A plugin that was still busy when the render went on without it, with
  its part and the file. The message advises `settle=30`, and it stops
  advising it when a wait of 30 seconds did not help.
- A plugin that stopped during the render, with its name and its part, for
  example `Surge XT on Synth Arp stopped during the render`. The file
  lacks its sound from there on. When you export again, paw starts the
  plugin again for the new file.
- A part that sounds different from the render before of the same time,
  with no edit between them, with its plugins: one of them plays at
  random, wasn't ready, or read a file that changed. A plugin that gives
  another state each time that paw reads it is named too. paw doesn't compare
  the two renders when you changed the sound in the window of a plugin,
  started a plugin again, or changed the sample rate of the engine
  between them, or when paw read a sound file again.
- A frozen part whose freeze is stale: its clips changed after the
  freeze, so its file plays the old sound. The line says `Str Pad is
  frozen and its file is stale: :freeze renders it again, :unfreeze plays
  the clips`. The plan names such a part too, before the export starts.

A rest is not a part with no sound, and neither is a release that rang
out, a very soft note, or a clip that plays only outside the time of the
file. The mix check of the extension `mixdiag` names the same parts with
the same rule.

The instrument has the first word on a note. The sampler knows the keys
with no region and the gaps in a round robin, so paw names such a note
also when it is short or when the note before still rings. An instrument
of another maker can tell it with
[`silent-notes`](attachments.md#the-silent-notes). For each other note,
paw listens:

- A note is named when the part stays under -60 dBFS from the note to the
  next one, for 0.4 seconds or more. The other notes of the part show how
  late its instrument answers and how loud it is, and paw waits two times
  as long as its slowest answer.
- A note is not named when its velocity or a controller keeps it that
  low, for example in the first bars of a swell. A controller that is at 0
  for the whole note is a fault after 4 seconds.
- The channel volume (CC 7) and the expression (CC 11) count as such a
  controller, unless a note sounded while the controller was at 0. So does
  each controller that the instrument
  [tells as a level](attachments.md#the-description).
- The modulation wheel (CC 1) and the breath (CC 2) turn some instruments
  down and give others vibrato. Unless the instrument tells that they are
  a level, paw counts them only in two cases. The first is a value lower
  than at each note that sounded, when at least one of those notes had a
  value. The second is a held note that starts to sound as the controller
  rises.
- A key outside the keys that sounded can be a keyswitch, so paw names it
  only after a silence of 4 seconds. The last notes of a part are named
  sooner when they are long and at most an octave away.
- When no note of the part shows how the instrument answers, only a
  silence of 4 seconds counts, and a sound can start up to a second after
  its note.

paw judges a frozen part by its MIDI notes, so a frozen part that has only
audio clips is not named. A frozen group and a frozen subproject are not
named either: listen to them before you export. The keys that the articulation map of a part uses
as keyswitches don't count as notes. paw also doesn't judge the audio
clips that sound only through [a lane strip](routing.md#lane-strips).

When the peak is over 0 dB, the message says that the file clips and what
helps, for example `(clips: bits=32 keeps the peaks, or lower the
master)`. The advice names only a level that is in the file: the fader with
`tap=post` and `tap=groups`, and none with `tap=pre`. When the export writes
several files, the message gives each different advice with the files that it
is for. A 32-bit float file keeps such peaks, so its message only gives the
peak.

A freeze that was started renders between two files, and the export goes on
after it. At the end, one message names the
files, their length and the peak, for example `wrote 2 files to
renders/stems (3:21 each, peak -0.8 dB)`. `:messages` keeps it.

### Keys

| Keys | Effect |
| --- | --- |
| `<Space>em` | `:export`, the mix |
| `<Space>es` | `:export stems` |
| `<Space>et` | `:export parts` |
| `<Space>er` | `:export regions` |
| `<Space>ep` | pick a preset from a list: the preview shows its plan, and `Enter` exports it |
| `<Space>ee` | the last export again |

In visual mode, `<Space>em`, `<Space>es`, `<Space>et`, `<Space>er` and
`<Space>ep` export the parts and the time of the selection.

### Lua

| Function | Result |
| --- | --- |
| `paw.export.plan(words, range)` | The plan of `:export` with these words: `{ renders, left_out, notes, confirm }`. Each render has its `file`, `parts`, `from`, `to`, `when`, `tap` and `channels`. `range` is `paw.ex.range("t2,t4 5,8")`, or nil. |
| `paw.export.run(plan)` | Write the files of a plan. |
| `paw.export.last()` | What the last export wrote: `{ results, failed, cancelled, message }`. |
| `paw.export.cancel()` | Stop the export. |
| `paw.export.find(name)` | The preset that `:export name` takes: `{ name, source, origin, text }` or `{ name, source, origin, preset }`. `source` is the layer of the template store: `"project"`, `"user"`, `"extension"` or `"bundled"`. |
| `paw.export.pick(range)` | Pick a preset from a list, as `<Space>ep` does. `range` is an Ex range such as `"'<,'>"`, or nil. |

## Sound files

paw renders each sound file of an export. The extension of the file sets
the format.

- The render runs on a thread of its own, and the status line shows its
  progress while it runs. A message tells when the export is complete.
- `Esc` in normal mode asks before it stops the render, and
  `:export.cancel` stops it at once.
- The render plays a copy of the project made when it starts, so an edit
  during the render changes the project and not the file.
- paw writes the file as `.mix.flac.part` next to the target and gives it
  its name when it is complete, so a render that fails or that you cancel
  leaves no file with that name.

### The renders folder

An export goes into `renders` in the folder of the project:
`song/renders/song.wav`, and the stems in `song/renders/stems`. paw makes
the folder at the first render and keeps the rendered files apart
from the files of the project, so a save never moves them to `unused`. To
keep them out of git, add `renders/` to a `.gitignore` file.

- Before the first save, paw renders into the folder where it started.
- A name with a folder (`:export mixes/mix.flac`) goes into that folder,
  from the folder of the project, or from the folder that `:cd` set.

### Words of sound

The words of `:export` in this table set how the files sound, and `<Tab>` completes
them.

| Word | Values |
| --- | --- |
| `tail=2` | seconds after the end, for reverbs (default: 2) |
| `settle=30` | seconds to wait for a plugin that is still busy at the start and after each saved state (default: 5). A plugin is ready when it rests at three looks in a row, about 50 ms. A plugin that is still busy then is named in a warning, and the file may miss some of its sound. |
| `missing=` | `stop` (default) or `skip`: what the export does when a plugin does not load or a sound file is not ready. See [Before a file plays](#before-a-file-plays). |
| `rate=44100` | the sample rate |
| `bits=` | `16`, `24` (default) or `32` (float, WAV only) |
| `channels=` | `stereo` (default), `mono` or `auto` (see [Mono and stereo](#mono-and-stereo)) |
| `quality=` | `low`, `medium`, `high` (default) or `best` (MP3, Ogg and Opus) |
| `bitrate=192` | kbit/s, instead of `quality` (MP3, Ogg and Opus) |
| `dither=true` | dither |
| `normalize=-1` | the peak level in dB |
| `loudness=-14` | the integrated loudness in LUFS, measured as BS.1770. With `normalize` too, the peak level is a ceiling. |
| `artist=` and the other tags | tags for this file only (see Tags) |
| `marks=true` | the marks and regions as cue points in a WAV; `marks=false` leaves the chapters out of the other formats (see [Marks in sound files](#marks-in-sound-files)) |

For normalization, paw renders the song once into a temporary file,
measures it, and encodes from there.

With `normalize=` or `loudness=`, the files of an export that play at the
same time, such as the stems of `:export stems`, get one gain. paw first
renders their mix, measures it, and gives each file the gain that brings
the mix to the level, so the files still add up to the mix at that level.
The plan says so in a note, and the status line shows the render of the
mix. A file that plays alone gets its own gain, so each region of
`:export regions` has its own level, and the stems of each region of
`each=region,group` share one gain.

### Formats

| Format | Extension | Encoder |
| --- | --- | --- |
| WAV | `.wav` | paw |
| FLAC | `.flac` | paw |
| MP3 | `.mp3` | `ffmpeg` |
| Ogg Vorbis | `.ogg` | `ffmpeg` |
| Opus | `.opus` | `ffmpeg` |

- paw refuses formats that need an encoder that it does not have (AAC,
  AIFF, WMA) by name, before it renders anything.
- `paw.api.render_formats()` lists the formats that paw can write:
  `{ name, extensions, bits, lossy, available, why }`.

### MP3, Ogg Vorbis and Opus

paw has no encoder for these formats, so it uses `ffmpeg` if it is
installed.

- paw renders the song to a hidden 32-bit float WAV next to the target (no
  dither, at the requested sample rate). `ffmpeg` encodes it into a `.part`
  file, and paw gives the file its name when it is complete. paw removes
  the WAV after the encode, even when the encode fails or you cancel it.
- The encode runs on the thread of the render. The status line shows
  that it encodes (the graphical window shows "Encoding"). `y` to the
  question of `Esc`, or `:export.cancel`, also stops `ffmpeg`.
- Opus holds only 48 kHz and the lower usual rates, so `ffmpeg` converts to
  48 kHz, and it also converts MP3 above 48 kHz to 48 kHz.
- `ffmpeg` is the program on the PATH. `paw.opt.ffmpeg = "/path/to/ffmpeg"`
  names a different program.
- Without `ffmpeg`, or with an `ffmpeg` without the encoder,
  `:export mix.mp3` fails before it renders anything, and the message says why
  and names the formats that need nothing (WAV and FLAC).
  `render_formats()` then gives `available = false` and `why`, and the
  render dialog of the graphical window does not offer the format.

| `quality` | MP3 (`LAME`) | Ogg Vorbis | Opus |
|---|---|---|---|
| `low` | VBR `-q:a 6` (about 115 kbit/s) | `-q:a 3` | 64 kbit/s |
| `medium` | VBR `-q:a 4` (about 165) | `-q:a 5` | 96 kbit/s |
| `high` | VBR `-q:a 2` (about 190) | `-q:a 7` | 128 kbit/s |
| `best` | constant 320 kbit/s | `-q:a 9` | 192 kbit/s |

A `bitrate` is constant for MP3, and the target for Opus and Vorbis.
`bits=` and `dither=` do not apply to these formats.

## MIDI files

A target that ends in `.mid` (or `.midi`, `.smf`, `.kar`) writes a
Standard MIDI file of type 1. The file has the tempo map, the time
signatures, the key of the song from its start and each place where the
key changes, as `paw.harmony.key` gives it (a key change, or a region
with a key), the marks of the song and the start of each region as
marker events (a mark of kind `cue` as a cue point, `FF 07`), and one
part for each part with notes. Each part plays on a channel of its own,
in the order of the parts, and a drum part plays on channel 10. The quickfix list names what
the file leaves out: audio clips, devices, and what MIDI 1.0 rounds, such as note times and controller values. A
target that ends in `.midi2` writes one clip as the project keeps it (see
[MIDI clip files](project-files.md#midi-clip-files)).

| Line | What paw writes |
| --- | --- |
| `:export song.mid` | the song: each part that the window shows |
| `:t2,t4export part.mid`, `:'<,'>export part.mid` | those parts; a group gives the parts inside it |
| `:17,32export bridge.mid`, `:export in=Chorus chorus.mid` | the notes and the controller moves that start in that time, at their place in the song |
| `:export clip riff.mid` | the clip at the cursor |
| `:export parts.mid each=part` | one file for each part, `parts Bass.mid` and the next files |
| `:t/Keys/export riff.mid each=clip` | one file for each clip of the range, `riff Keys 01.mid` and the next files |
| `:export clip riff.midi2` | the clip at the cursor as a MIDI 2 clip file |
| `:'<,'>export riff.midi2 each=clip` | each clip of the selection as a MIDI 2 clip file |
| `:export song.mid notes=source` | the notes as the clips keep them, before their modifiers |

- A MIDI file writes what each clip plays: its notes through the
  modifiers of the clip and then of its lane (see
  [Modifiers of a clip](arrange-view.md#modifiers-of-a-clip)).
  `notes=source` writes the notes as the clip keeps them, and
  `notes=played` is the default. A `.midi2` file takes `notes=` too.
- When a modifier can't run, for example because no loaded extension
  defines it, its notes go into the file as they come to it, and the
  quickfix list names the modifier: `riff: modifier 2: ..., written without it`.
- A MIDI file takes `each=part`, `each=clip`, `in=` and `notes=`. paw
  refuses the words of sound by name: `tap= is for sound; song.mid is MIDI`.
- A `.midi2` file holds one clip, so it needs `clip` or `each=clip`.
- The names and folders work as for sound files: a name with no folder
  goes into `renders/`, and the fields such as `{part}` fill in.
- paw replaces a MIDI file in `renders/` without a question. To replace a
  file in another folder, press `y` in the plan or type `:export!`.
- A muted clip is left out, and so is an audio clip.
- A block of a subproject writes the notes of the parts inside it, at the
  time where the song plays them. Each of these parts is a part of the
  file, named after the block's part and itself: `Toll: Bell`.
- The program changes of a clip, and those that an attribute map sends, go
  into the file. When the export or the block of a subproject starts after a
  program change, the file has that program at the start. A part without one has no program in the file, so another
  program picks the sound.
- The message counts the notes, and says what MIDI 1.0 could not keep:
  note times rounded to a tick, controller values rounded to 7 bits, and
  the controller moves of one note (see [Limits](limits.md)).

## Project folders

`:export project <folder>/` writes what the window shows as a project
folder of its own, with its media copied into `media/`. The song does not
change, and its folder stays the same. The folder must be new or empty.

| The window shows | The project folder holds |
| --- | --- |
| the song | a copy of the whole project |
| a subproject | the subproject: its parts, its master, its marks and regions, and its tempo and meter as its first block plays them |
| a view, such as a region after `znar` | copies of its parts with their devices, the clips and lanes in its time from beat 0, the marks and regions inside, and the tempo and meter of its time |

- A view cuts each route to a part outside it: the part plays into the
  master, and the message names each cut.
- In a view, a clip that crosses an edge and cannot be cut there, such as
  an audio clip, is an error that names the clip.
- A range does not go with `:export project`. To write a part, show it in
  the window first.
- `:export project` with no folder writes `renders/<project>-export/`, as
  the preset `project` says.
- `:import <folder>` brings a project folder back as a subproject (see
  [Subprojects](subprojects.md)).

## Tags

A rendered file has a title, artist, album, track number, year, genre,
comment and cover picture, when they are set. The tags belong to the
project, which keeps them for each render (`project.meta.tags`, saved with
it).

```
:export.tags artist=Ana album="First one" track=3/12 year=2026 genre=Ambient comment="a note" cover=cover.png
:export.tags                  " what is set
:export.tags genre=           " an empty value takes one out
```

- In Lua, `paw.render.tags()` gives the table, and
  `paw.render.tags({ artist = "Ana" })` sets those fields and keeps the
  others.
- `:export` accepts the same words (`:export mix.mp3 artist=Bo`), and
  `paw.render` accepts a `tags` table, for that file only, and either one
  replaces the tags of the project for that file.
- The title of an MP3, Ogg or Opus file is the name of the project, unless
  you give one. The title of a stem in these formats is the name of its
  part.
- A relative `cover` path starts at the directory of the project. The
  cover is a PNG or JPEG file of 8 MiB at most, and if paw cannot read it, it
  refuses the render before it renders anything.
- The render dialog of the graphical window has the tags under Tags. What
  you type there becomes the tags of the project.

| Format | Where the tags go |
| --- | --- |
| WAV | a `LIST` chunk of `INFO` (`INAM`, `IART`, `IPRD`, `ITRK`, `ICRD`, `IGNR`, `ICMT`). No cover, because players do not read one in a WAV. |
| FLAC | Vorbis comments and a `PICTURE` block |
| MP3 | ID3v2.3, with the cover as an attached picture |
| Ogg Vorbis, Opus | Vorbis comments, with the cover in `METADATA_BLOCK_PICTURE` |

`ffmpeg` writes the tags of the last three formats, and paw gives it the tags
in a file and not on its command line.

## Marks in sound files

A sound file can carry the marks and the regions of the song that are in
its time, at their places from the start of the file.

| Format | What paw writes | When |
| --- | --- | --- |
| WAV | a `cue ` chunk with a cue point for each mark and each region, and a `LIST` chunk of `adtl` with a `labl` for the name (or the letter) of each, a `note` for the note of a mark and an `ltxt` for the length of a region | with `marks=true` |
| FLAC, Ogg Vorbis, Opus | the marks of the kind `chapter` as chapters in Vorbis comments: `CHAPTER001=00:01:02.500` and `CHAPTER001NAME=Intro` | unless `marks=false` |
| MP3 | the marks of the kind `chapter` as ID3 chapters (`CHAP` and `CTOC` frames) | unless `marks=false` |

- A chapter goes from its mark to the next chapter mark, or to the end of
  the file. A chapter mark with no name is called `Chapter 2` by its
  number.
- A WAV has no cue points by default, so that the stems of an export
  don't take the marks into another program. Add `marks=true` to
  the words, or `marks = true` to the options of `paw.render`.
- A region that goes past the end of the file ends there. A mark or a
  region that starts outside the time of the file is left out.
- `ffmpeg` writes the chapters of the MP3, Ogg Vorbis and Opus files, from
  the same file that holds the tags.

The import of a WAV makes a mark of the kind `cue` at each of its cue
points (see [How to import audio and MIDI files](../how-to/import-audio-and-midi-files.md)).

## Mono and stereo

paw mixes in stereo, and `channels=` says how many channels the file has.

| `channels=` | The file |
| --- | --- |
| `stereo` | Two channels, as you hear the song. It is the default. |
| `mono` | One channel, the sum of the two sides at half level each: (left + right) / 2. |
| `auto` | One channel when the two sides are the same in each sample of the file, and two channels when they differ. |

A sound that is the same on both sides, such as a mono recording panned to
the center, keeps its level in a mono file. Where the sides differ, the
mono file is quieter, and sound that is in opposite phase on the two sides
cancels out. A mono render of the song is how it sounds on a mono speaker.

The pan stays in the sound. paw pans with equal power, so a mono source
panned hard left is 3 dB louder on the left than in the center and silent
on the right, and its mono file is 3 dB quieter than in the center. To
render a part without its pan, render it with `tap=pre`.

`auto` looks at the rendered sound, not at the files on the part. A mono
recording in the center gives a mono file. The same recording panned off
center, or through a stereo device such as a reverb, gives a stereo file.
The result of the render says how many channels the file has.

## Stems

`:export stems` writes one file for each group, with the name of the
group, into `renders/stems`:

- each group at the top level, and each part outside a group that has
  clips, each with all that its sound goes through, so these files add up
  to the mix.
- First, paw shows the plan, which lists each file and its parts. `y` or
  `Enter` exports, and `n` or `Esc` cancels.

`:export parts` writes one file for each part, into `renders/parts`.
The files add up to the mix exactly through sends, returns and buses that
only filter, delay or mix. A compressor or a limiter on a shared bus hears
each stem alone and acts on a stem differently than on the sum, so with
those each file is louder than its share of the mix, and the plan says so.

| Command | Effect |
| --- | --- |
| `:export stems` | One file for each group, into `renders/stems`. |
| `:export stems out/` | The same, into `out`. |
| `:export parts` | One file for each part, into `renders/parts`. |
| `:export stems returns=own` | One file for each group and one for each return, with the groups dry. |
| `:t/Strings/export` | One group, to `renders/Strings.wav`. |

- In a window narrowed to a group, `:export stems` writes the parts of its
  group.
- The words of `:export` apply (`format=flac`, `tail=`, `bits=`, `tap=`,
  and the others).
- `:export stems normalize=-1` gives each stem the gain of the mix, so the
  stems still add up to the mix at that level (see Words of sound).
- In Lua, `paw.export.plan("stems")` gives the plan, and
  `paw.export.run(plan)` writes it.

## Bounce

`:bounce` renders the part at the cursor to audio, as one clip on a new
part below it, and mutes the old part. The new part plays into the same
part as the old one, and the message names it. One `u` undoes the bounce.

A bounce of a range of time mutes only that time, and the old parts go on
playing outside it. paw cuts each clip that crosses an edge of the range,
and mutes the parts inside the range. The new clip starts where the range
starts, right below the muted parts, and it holds the tail after the range
too. A muted clip shows `⊘` before its name and a faint body, and `K` on a
muted part names the part that now plays it. One `u` puts the clips back
whole.

Notes that cross an edge of the range play whole in the new clip, so the
song sounds the same. A note that starts in the range rings on to its end.
A note that starts before the range and is still held at its start moves
to the new clip, which then starts where that note starts.

| Command | Effect |
| --- | --- |
| `:bounce`, `<Space>tb` | Bounce the part at the cursor. In visual mode, `<Space>tb` bounces the selected parts. |
| `:t2,t4bounce`, `:t'<,'>bounce` | Bounce those parts to one new part, and mute each of them. |
| `:5,8bounce`, `:'<,'>bounce` | Bounce bars 5 to 8, or the time of the selection, and mute only those bars of the old part. |
| `:bounce tap=pre` | Bounce before the fader (see below). |
| `:bounce tail=4` | Render 4 seconds after the end (default: 2). |
| `:bounce missing=skip` | Bounce without a plugin that does not load, a sound that is not ready, or the files that a plugin lacks, and name them. Without it, the bounce stops and leaves the clips as they were (see [Before a file plays](#before-a-file-plays)). |

`tap=` is where the render listens (see [Lua](#lua)):

- `tap=post` is the default. The file has the devices, fader and pan of
  each part, but not its groups or the master. The new part starts at 0
  dB in the center, so the song sounds the same through the groups and the
  master.
- `tap=pre` renders before the fader. The new part gets the volume, pan
  and sends of the old part, and the automation of its volume and pan, so
  the fader stays live. It takes one part.

A part of a subproject that plays in more than one place is rendered in
the place that plays the most of it. When two places play as much of it,
the one that the window is in wins, and then the first.

In Lua, `paw.bounce(part, { tap = "pre", tail = 2, name = "Pad" })`
bounces one part, and `paw.bounce.parts({ id, ... }, opts)` bounces
several. With `start` and `end` in beats, they bounce that time only. Both
return the new part.

## Regions

`:export regions` writes each region to a file of its own, into
`renders/regions` (see [Marks and regions](marks.md)). Each name has
the number of the file and the path of the region: `01 Intro.wav`, and
`02 Chorus 2 - Verse A.wav` for a region inside another region. `level=1`
writes only the regions at the top level, and `level=leaves` only the
regions with no region inside.

## Lua

`paw.render(path, opts)` renders one file, with the options as a table. The fields are
`range`, `start`, `end`, `tail`, `sample_rate` or `rate`, `bits`,
`channels` (`"stereo"`, `"mono"`, `"auto"`), `quality`, `bitrate`, `ffmpeg`,
`dither`, `normalize`, `loudness`, `gain`, `parts = { id, ... }`, `tap`, `master`,
`threads`, `sleep`, `tags`, `marks` and `freeze`. `range` is `"song"`, `"loop"`,
`"selection"` or the name of a region. `gain` raises or lowers the whole
file by that many dB, and it does not go with `normalize` or `loudness`.

`tap` is the point in the sound of the parts where the render listens.
Each point holds all the points before it.

| `tap` | The file holds |
| --- | --- |
| `"pre"` | the clips and devices of the parts, and of the parts inside them, without the fader, pan or mute |
| `"post"` | the clips and devices with the fader, pan and mute, but not the groups, the sends or the master |
| `"groups"` | the parts as you hear them when they are soloed, through their groups and the returns of their sends, but not the master |
| `"master"` | the same as `"groups"`, and then the devices, fader and pan of the master. It is the default. |

`"pre"` and `"post"` need `parts`. Files rendered at `"groups"` or at
`"master"` add up to the mix at that point. `master = false` is the same as
`tap = "groups"`.

- `sleep = false` makes each device run on each block, even when it is at
  rest (see [The audio engine](engine.md#devices-at-rest)), and the file is
  the same to the bit.

- It waits for the file, and returns `{ path, frames, seconds,
  sample_rate, peak, gain, loudness, format, bits, channels, ... }`.
- With `background = true`, it returns immediately and events follow. Add
  `internal = true` for a render that the user did not ask for, so that `Esc`
  leaves it alone.

| Event | Contents |
| --- | --- |
| `render.progress` | `{ path, fraction, seconds, stage }`, some times each second. `stage` is `"rendering"` or `"encoding"`. |
| `render.done` | the table above, one time, for the final file |
| `render.failed` | `{ path, error }` |
| `render.cancelled` | |
| `render.finished` | a render in the foreground is complete |

| Function | Result |
| --- | --- |
| `paw.render(path, opts)` | Render a file with the options above. |
| `paw.render.status()` | The render that runs: `{ path, fraction, seconds, cancelling, stage, queued }`. |
| `paw.render.cancel()` | Stop it. |
| `paw.render.ranges.chorus = function() return 32, 48 end` | Add a named range. |

The graphical window finds the render in `paw.frontend.state().modal.render`.

## Behavior

- Exports and bounces go through `paw.render`, so the hook `render.before`
  runs for them. A handler of `render.before` must return at once.
- A render, an export, stems, a bounce and a freeze always play the
  built-in devices at full quality, whatever `paw.opt.quality` says (see
  [Edit quality](engine.md#edit-quality)). A file rendered while paw plays
  in edit quality is the same to the bit as one rendered at full quality.
- paw tells plugins when a render is offline, and gives them time to
  prepare before it starts, because many plugins load the data of a setting in the
  background and would still be silent at the end of a fast render.
- Language servers can get each render as a subject, so a delivery or
  settings check can look at each render and show diagnostics with
  fixes. A server of the mix gets the fader, pan, sends and devices of each
  part. See [Language servers and diagnostics](language-servers.md).

### Before a file plays

A render gets ready before it plays. In the background, as `:export`
runs it, the keys work while it gets ready. A render that paw waits for,
as `wait=true` and `paw.render` in a script do, holds the keys until it
is ready.
It makes its own copy of each plugin that loads in a helper process, it
decodes each sound file at the sample rate of the file, and it makes each
stretched clip. A plugin that did not load in your session is loaded
again for the render. The status line counts what is ready, for example
`exporting 3/12 Bass.wav getting ready 12/30`, and the file plays only
when all of it is ready.

You can stop the export while it gets ready, and
it doesn't wait for the plugins that still load.

A plugin that does not load, a plugin that isn't installed on this
machine, a sound file that isn't there or can't be read, or a sound that
isn't ready in time, stops the render before it writes anything. A plugin
that plays without some of its files stops it too, for example a
[sampler](../../extensions/sampler/README.md) whose instrument names a
sample that isn't there. paw learns it only from a plugin that answers
[`missing-files`](attachments.md#the-calls-of-paw), and it doesn't ask a
bypassed device. A plugin that gives no answer at all for 10 seconds stops the
render as a plugin that does not load.

The message names the first one and counts the others, for example `render
not started: Limiter on Bass did not load (it took more than 60 s), and 2
more: missing=skip renders without them`, and the quickfix list holds
each of them. A render waits only for the parts that it plays and the
time of its file: a plugin of a muted part, or a sound file of a clip
outside the time, doesn't stop it. But a muted part that is the
side-chain of a compressor from before its fader (`pre`) still plays
into the compressor, so a plugin of that part can stop the render. A
side-chain from after the fader hears nothing of a muted part.

A sound waits at most 120 seconds and a plugin at most 60 seconds when
paw waits for the render, as `wait=true` does. While paw waits for a
render in the foreground, no timer runs, so the render plays the song as
it was when you gave the command. In the background, a plugin has the
time that its helper process gives it.

With `missing=skip`, the render plays without them, and the message at the
end names each of them. A plugin that lacks some of its files plays the rest,
and the message says so. `:bounce` takes `missing=skip` too. A freeze always
stops, and its message names `:bounce missing=skip`, which renders the part
as it plays now. A glue and a measurement stop for a plugin that does not
load. For a plugin that lacks some of its files, they go on and name it.

An extension that makes sound, such as the singing of a vocal part, gives
it to the render as a provider (`paw.render.provide`). The render gets
ready until each provider has made its sound, and the status line counts
the parts that it still waits for. A provider waits only for the parts
and the time of the file. A provider that can't make the sound stops the
render, and the message names the part and `missing=skip`. With
`missing=skip`, the render plays without that sound, and the message at the end names the part.

When a provider makes no progress for a minute, it can start its work again
once by itself and say so, or a message names what you can do about it,
such as `:utau.restart`. The singing of `utau` starts its engine again at
most once in 5 minutes: an export of stems waits once for each file, and
after the first start the message says that paw doesn't start it again. A
provider that makes no progress for its whole limit stops the render, and
the message names the same remedy.

### Plugins in a render

A render, an export, stems and a freeze each make their own copy of every
plugin, and paw tells each copy that the render is offline before the copy
plays its first block. A plugin that has its own quality setting for renders
can then use that setting. The plugins that play live are not told, so they
stay in their live mode.

| Format | What paw tells a plugin in a render |
| --- | --- |
| CLAP | paw sets the `clap.render` extension to offline. A plugin without the extension gets no call. |
| VST3 | paw calls `setupProcessing` with the process mode `kOffline`, and stops the plugin for the call and starts it again after. |
| LV2 | LV2 has no call for the render mode. paw sets the plugin's free-wheeling port to 1 if the plugin has one, and after each block it waits for the jobs that the plugin runs in the background. |

A plugin in a helper process (see [Processes](plugins.md#processes)) gets
the same call in that process.
