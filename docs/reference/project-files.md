# Project files

<!-- tags: saving safety-copies recover autosave project-file project-folder midi2 collect pack on_external_change -->

A project is a folder of files, and the sections below describe those files, how paw saves them, how it keeps safety
copies, and how it recovers work. For why paw saves this way, see
[About project files](../explanation/about-project-files.md). For the
steps, see [How to recover lost work](../how-to/recover-lost-work.md).

## The project folder

```text
song/
├── project.toml            name, tempo, meter, tempo map, key, key changes, marks, regions, order of the parts, subprojects, transport
├── meta.json               the data of extensions (`paw.project.meta`), if there is some
├── screen.json             the tabs and windows that the project opens with
├── media.json              the hash, size and format of each file that the clips play
├── racks.json              the linked racks, if there are some
├── .gitattributes          *.midi2 diff=paw-midi2
├── master/                 the master part, as a part folder
├── parts/
│   └── Keys/               one folder for each part, with the name of the part
│       ├── part.json       the part and the order of its lanes
│       ├── devices.chain   the part graph: the fader, the devices, the sends and the wires into the part
│       ├── 1-synth.state   the state of a plugin, as the plugin gives it
│       ├── 2-clap-….ara    a file of an attachment, beside the state (the ARA archive)
│       ├── lanes/
│       │   ├── Volume/lane.json  an automation lane: its id, name, kind, points and shapes
│       │   ├── Notes/      one folder for each lane, with the name of the lane
│       │   │   ├── lane.json         its id, name, clip kind, takes and the take that plays
│       │   │   └── takes/1/          one folder for each take, with the name of the take
│       │   │       ├── take.json     the take and its clips, without the notes
│       │   │       └── riff.midi2
│       │   ├── Audio/takes/1/take.edits.json  the edit list of an audio clip, if it has one
│       │   └── video/takes/1/
│       │       ├── intro.video.json    the data of a custom clip of the kind `video`
│       │       ├── intro.signals.json  the signals of a custom clip, if it has some
│       │       └── intro.sound.midi2   the sound of a custom clip, if it is MIDI
│       └── clips/riff.midi2  the files of the clips that wait to be cued
├── linked/notes/riff.midi2  the notes of the link `riff`, which its linked clips play
├── templates/export/mine.json  a template of the project, here an export preset
├── ext/<name>/             the files of the extension <name>, kept as bytes
├── media/take1.wav         sound files
│   └── derived/            files that a kind of clip makes from other files
├── nests/
│   └── Bridge/             one folder for each subproject that the song plays
│       ├── nest.toml       its id, name, length, tempo, meter, marks, regions, key changes and the order of its parts
│       ├── meta.json       the data of extensions, if there is some
│       ├── ext/, templates/  its own files of extensions and templates, as the song has them
│       ├── master/         its master part, as a part folder
│       └── parts/Piano/   its parts, as part folders
├── renders/                the files that a render with no name writes (not saved, never moved)
└── unused/                 files that the project does not use now
    └── nests/Bridge/       a subproject that no clip of the song places
```

- The project's file is `song/project.toml`. `:e song`, `:open song`
  and `paw song` open the folder.
- A part folder, a lane folder, a take folder and a clip file have the
  name of the part, the lane, the take and the clip. Letters, digits, `-`,
  `_` and `.` stay as they are, and paw changes other characters to `-`.
  Two of the same name get `-2`, `-3`.
- A part keeps its clips on its lanes. A lane holds clips of one kind:
  `midi`, `audio`, `nest`, or a kind that an extension defines. Its clips
  are in takes, and one take of each lane plays. A new part has no lane.
  The first clip of a kind gets a lane of that kind with one take, `1`,
  and the next clips of that kind go on its take. paw names a new lane
  after its kind: `Notes`, `Audio`, `Subprojects`, or the name of the
  kind, with a number after it (`Notes 2`) when another lane of the part
  has that name. It goes after the other lanes of clips, above the
  automation lanes. When the last clip of such a lane goes, the lane goes too, unless
  it has another name, more takes, modifiers or data of an extension.
- `part.json` lists the folders of all its lanes in order as `"lanes"`:
  the lanes of clips and the automation lanes in one list. A lane of
  clips has `"takes"` and an automation lane has none, so the
  `"takes"` in each `lane.json` tells them apart. The `lane.json` of a lane of
  clips lists the folders of its takes as `"takes"`, with the id of the
  take that plays as `"active"`. paw refuses a project whose
  take holds a clip of another kind than its lane, a lane with no take,
  and a lane whose `"active"` is not one of its takes.
- When the clips of a part are in another order than the lanes and takes
  give, for example a MIDI clip, then a sound, then a MIDI clip again,
  `part.json` keeps their order as `"clip_order"`, a list of the ids of
  the clips.
- The clips that wait to be cued are not on a lane: `part.json` keeps
  them as `"cues"`, and their files are in `clips/`.
- An automation lane is a lane of the kind `curve`, or `state` for a
  lane of states. Its `lane.json` holds its id, its name, its kind, its
  points as `{ "beat": 8.0, "value": -18.0 }` and the shapes of its
  stretches. It has no `"takes"`.
  paw names a new automation lane after what it moves: `Volume`, `Pan`,
  the device and the parameter as in `synth wave`, or `Send 1 level`.
  What the lane moves is a wire in `devices.chain`, from the name of the
  lane to a parameter of a node of the part:
  `"Volume" -> #11.gain`. The head node has the id of its part, so
  `Volume` and `Pan` move `gain` and `pan` of the head. A send lane moves
  `level` or `mute` of a send node (`"Send 1 level" -> #s1.level`), and a
  state lane moves the state of a device (`"synth state" -> #74.state`).
  paw reads only the files that it writes today. It doesn't open a
  folder that an older paw saved, and its message names the file and the
  old key. Open that folder with the paw that saved it, save it, and open
  it again.
- The JSON files have their keys in alphabetical order.
- The entry of a clip names each clip file by its path in the folder. It names a
  file outside the folder by its full path, or from the home folder as
  `~/…`.
- Clips of one part with the same notes, controller moves and length
  share one file. A clip file in the folder of a part is a file of that
  part alone: two parts never share a clip file in a part folder. The
  file of a link in `linked/notes/` and a file outside the folder can
  have clips of many parts.
- Each clip of a link has `"link": "riff"` in its entry, and all the
  clips of the link name one file, `linked/notes/riff.midi2`, wherever
  their parts are. The file holds the notes and the controller moves of
  the link, and each clip keeps its own start, length and modifiers in its
  entry. Without its `link`, a clip is a plain MIDI clip with the notes of
  that file. When the clips of one link name files with different notes,
  each clip plays the notes of the first clip of the link, and the open
  says which clips changed. The folder keeps no number for a link, only
  its name, and each open gives the links of the project new numbers. A
  part folder that you import from another project brings its links by
  name. A link of the same name and the same notes in your project takes
  the clips in, and a link of the same name with other notes gives the
  new clips a link of a new name, such as `riff-2`. A clip whose link file
  is missing comes in as a plain clip, and the import says so. See
  [Linked clips](arrange-view.md#linked-clips).
- `devices.chain` holds the part graph of the part as a text of the
  chain language. The first line names the part. The line of the head
  node gives its role (`strip`, `bus`, `master` or `vca`), its id, and
  its fader, pan, mute, solo, automation mode and channels
  (`channels=1`; none for two). The devices follow,
  indented, in the order that they play, each with its kind, its id, the
  name of a plugin and its parameters. A send is a line such as
  `send #s1 level=-9dB pre=on`, and the MIDI output is a line
  `io midi-out #midi`. A producer is a line such as
  `producer drop2 #p1 spread=2 seed=7`, with the wires
  `"Notes" -> #p1` from each lane that it reads and the store wire
  `#p1 => "Voicing"` into the lane that keeps its result (see
  [Derived lanes](takes.md#derived-lanes)). A clip lane with a strip of
  its own is a line such as `strip #l1 gain=-3dB`, with the wire
  `"Room" -> #l1` from its lane. The strip plays into the head of its
  part, and the file does not write that wire. The wires come last.

  ```chain
  chain 2 "Bass"
  strip #11 gain=-2dB
    synth #74 cutoff=1800
    compressor #84 ratio=8 key=@"Kit" state="2-compressor.state"
  send #s1 level=-9dB
  #11 -> #s1
  @"Rhythm" -> #11.gain
  "Volume" -> #11.gain
  ```

- The file of a part keeps each wire that ends in the part: the output
  of another part into it (`@"Drums" -> #16`), a send of another part
  into it (`@"Lead#s1" -> #16`) and the VCA over it
  (`@"Rhythm" -> #11.gain`). `@"Name"` names the head of the part with
  that name. When two parts have one name, the name has the id after it,
  as in `@"Kick#3"`. A part with no wire into another part plays into
  its group, or into the master. The
  [chain language](chain-language.md#how-paw-reads-a-path) gives each
  kind of path. The model keeps the parts by their ids, so when you
  rename a part, the next save writes the new name in each file that
  names it.
- A device line keeps the fields of the device: `bypass=on`,
  `offline=on`, the part of its side-chain as `key=@"Kit"` and
  `key_pre=on`, a node of its own chain as `key=@7`, a further output
  pair as `out2=@"Hats"`, the file of its state as `state="…"`, and a file
  of an attachment as `file.<name>="…"`. A parameter with the name of
  one of these fields is written `param.<name>`. Each number is the
  value that the device keeps, without the unit of the parameter. A
  value that has no plain form in the language, for example the meta
  data of a device, is a JSON text in a field whose name ends in
  `.json`.
- A part whose devices have a shape, with splits and branches, has
  that shape in `devices.chain`, with `|` before each branch. For now
  paw plays the devices of a chain one after the other, in the order of
  the chain.
- paw refuses to open a project whose `devices.chain` has an error, and
  the message gives the file and the line. A field that paw does not
  know is left out with a message. A wire whose path names no part of
  the project, for example after a rename outside paw, stays in the
  file and plays nothing. paw says so when it opens the project, and
  `:checkhealth parts` names each such wire until you fix or delete its
  line.
- A split of a kind that an extension defined keeps its kind, its values
  and its branches when that extension is not loaded, and paw saves the
  split as it read it.
- `racks.json` has each linked rack: its name, its splits and its devices.
  Each place of a linked rack in a chain names the rack by its id, and
  keeps the values that it changes on its own, by keys such as `"7.mix"`
  and `"12.params.gain"`. A linked rack that only the parts of a
  subproject that refers to a folder use is not in `racks.json`. The
  folder has it, and paw reads it again from there.
- A MIDI clip with modifiers has its stack in its entry in `take.json`, as
  a list in the order that paw runs it, for example
  `"modifiers": [{ "kind": "transpose", "params": { "semitones": 3 } }]`.
  An entry that is off has `"off": true`. Each entry writes its keys in
  order of their names, one key on each line, so a change of one value is
  one changed line. The modifiers change how the clip plays, and its file
  keeps the notes as they are. See
  [Modifiers of a clip](arrange-view.md#modifiers-of-a-clip).
- A MIDI lane with modifiers has its stack in its `lane.json`, as
  `"modifiers"` in the same form. It runs after the stack of each clip of
  the lane.
- A custom clip is a clip of a kind that an extension defines. Its entry
  keeps its kind, its version, its timeline, its offset, its media and the
  names of its files. Its data is a file of its own:
  `<clip>.<kind>.json` for a value and `<clip>.<kind>.<ext>` for text.
  - The kind gives its data as a value: tables, strings, numbers and
    booleans. paw writes the value as JSON on lines, with the keys in
    alphabetical order, so a change of one field is one line in
    `git diff`, and a value that does not change keeps the same bytes.
  - The kind gives text data in its own format, for example `.lrc`. paw
    writes the text with no change. The text is UTF-8.
  - paw does not accept binary data or data over 1 MB in a clip. Put such
    data in a media file of the clip.

  Its signals are `<clip>.signals.json`, and the body of a signal is JSON
  in that file. Its sound is `<clip>.sound.midi2` when it is MIDI, and a
  media file when it is audio. Clips with the same data share one data
  file, as the two halves of a split clip do.
- paw opens a custom clip of a kind that no extension defines now, and
  saves it again with the same bytes. A data file that is missing, or that
  is not JSON, makes `:e` fail with the name of the file and the line and
  column of the error.
- A part of a kind has `"kind": "vocal"` in `part.json`, and a part in a
  group has `"parent"`, the id of the group. A group can be in another
  group, to any depth. A part of a kind that no loaded extension defines
  keeps its kind, its clips, its lanes and its devices, and paw saves them
  as it read them.
- The `meta` of the project, of a part, of a clip and of a note keeps the
  data of extensions by key. paw saves a key that no loaded extension
  declares as it read it, and `:checkhealth meta` lists such keys with the
  files that hold them.
- `meta_times` in `project.toml` says which lists of a key hold beats of a
  clip, for the keys that the clips use, so an edit moves them also without
  the extension (see
  [Times in the `meta` of a clip](lua-objects.md#times-in-the-meta-of-a-clip)).
- A project saved by an older paw kept the kind of a part, its group and
  the lyric of a note in `meta` (`kind`, `group` and `lyric`). paw
  doesn't open such a project, and its message names the file and the
  key.
- `media.json` has one entry for each media file that the project uses,
  sorted by the path that the clips give: the BLAKE3 hash of its bytes
  (`b3:` and 64 hexadecimal digits), its size in bytes, and its streams
  (rate, channels and frames of the sound). The hash tells what the file
  is, at any path. See [Media files](media.md#what-a-file-is).
- `templates/<kind>/` holds the templates of the project, one file for each
  template, for example the export presets in `templates/export/` (see
  [Export](export.md#presets)). They are the nearest layer of the template
  store, before your own in `~/.local/share/paw/templates/` (or the folder
  that `paw.opt.templates_dir` names).
- `ext/<name>/` holds the files that the extension `<name>` keeps with the
  project. paw opens and saves them with the same bytes, also when the
  extension is not loaded. A file there that the project no longer has
  goes to `unused/` at the next save. A symbolic link in `ext/` or
  `templates/` stays where it is: paw does not read it as a file of the
  project, and a save does not move it.
- `.gitattributes` is written when the folder has none.

## Subprojects

A subproject is a set of parts with a timeline of its own, which a clip
places in the song. In commands and in the files, a subproject is a
"nest". Each subproject that the song plays has a folder in `nests/`.

- `project.toml` lists the folders in `nests` in the order that the
  subprojects were made.
- `nest.toml` has the subproject's id, name and length in beats. It also
  has its tempo and meter (`follow` the song's, or `own`) and the list
  of its part folders in order.
- A part folder of a subproject is the same as a part folder of the
  song. A clip that places a subproject is a line in the `take.json` of a
  lane of the kind `nest`, with
  the kind `nest`, the subproject's id and what it plays: `"master"` for
  the mix, or `{ "part": id }` for one part.
- The folders are all in `nests/`, also for a subproject inside another
  subproject.
- A subproject has its own `ext/` and `templates/` folders, with the
  same rules as the song's. A subproject made from a project folder keeps
  the files of that folder's `ext/` and `templates/`, and
  `:export project` of a subproject writes them into the new folder. A
  subproject made from a selection starts with none.
- At a save, a subproject that no clip of the song places goes to
  `unused/nests/`. paw opens it again only for
  [a part that was left out](#a-part-that-cannot-be-read), and never deletes
  it. A folder there that has another subproject stays, and the new one gets
  `-2`.
- A subproject can be inside another one, at most 8 deep. paw does not
  open a project where a subproject is inside itself, and the message
  gives the path, for example `Bridge › Verse › Bridge`.
- The parts of a subproject send, output and take side-chains only to
  and from parts of the same subproject. Its master has no output and
  no sends, because it plays into the song through the clips that place
  the subproject.
- `:export project <folder>/` writes what the window shows as a project
  folder of its own: the song, a subproject or a view. The new folder
  has a `project.toml`, a folder for each part and its own `media/`
  with copies of the sound files, and its `nests/` has the subprojects
  inside what it writes. See
  [Write a subproject or a view as a project](subprojects.md#write-a-subproject-or-a-view-as-a-project).
- A subproject that `:import <folder>` made from a project folder refers
  to the folder. Its folder in `nests/` has only a `nest.toml` with its
  `id`, its `name` and the folder as `source`, and paw reads the project
  folder again when it opens the song. The subprojects inside that
  project are not in the song's `nests/`. After its first edit, or
  `:nest.own`, the next save writes the subproject's folder as for any
  other subproject. See
  [Bring a project into the song as a subproject](subprojects.md#bring-a-project-into-the-song-as-a-subproject).
- `:e song/nests/Bridge` opens the song and goes inside its subproject
  Bridge.

## Save

| Command | Effect |
| --- | --- |
| `:w song` | Save the project as the folder `song`. |
| `:w song.json` | Also save the project as the folder `song`, and say so. |
| `:w! song` | Save the project as the folder `song`, also when `song` holds another project, which it replaces. |
| `:w` | In the piano roll: write the file of the clip. In the devices view: write the files of the chain. Also the `part.json`, `lane.json`, `take.json` and `project.toml` of its part if they changed, each new file that one of them names, and the file that names each new file. It writes no file of another part, and its message names the parts that still have changes that aren't saved. Elsewhere: write all the files. |
| `:wa`, `:wall` | Write all the files of the project. |
| `:w!`, `:wa!` | Write as `:w` and `:wa` do, also over files that [changed outside paw](#changes-from-outside-paw). |
| `:wq`, `:x`, `:wqa`, `:xa` | Write the project, then close the window or quit. When paw writes nothing, it doesn't close or quit. |
| `:wq!`, `:x!`, `:wqa!`, `:xa!` | Write the project as `:wa!` does, then close the window or quit. |
| `:ls` | Also list the files of the project. `+` marks a file that is different from the file on the disk. |

- paw writes only the files that are different from the files on the
  disk.
- paw writes each file next to its place, writes it to the disk, and
  renames it over the old file. It renames a file before each file that
  names it, for example a clip file before its `take.json`, and
  `project.toml` last. A file leaves its place only after that.
- `:w` of a folder that has other files and no `project.toml` does not
  save, so name a folder inside it.
- `:w song` does not save when `song` is the folder of another project,
  and says `song is another project: :w! song replaces it`.
- A name alone goes beside the folder of the project: `:w take2` makes the
  folder `take2` next to `song`.
- paw keeps the `project.toml` before a save that changes it as
  `project.toml.bak`.
- A file that the project does not use now goes to `unused/` at the same
  path, and the message of the save gives the count after the path:
  `saved song/project.toml; 5 files that the project no longer uses went
  to unused/`. A file that is there
  already stays, and the new one gets `-2`. paw never deletes a file from
  `unused/`.
- A save moves only the files that paw read when it opened the project
  and the files that it wrote since. Another file stays where it is. If a
  save must write over such a file, the file goes to `unused/` first.
- A file in the folders of the parts, the subprojects and the links that
  no file of the project names stays where it is, for example the files
  of a save that stopped. The open says so and puts each place in the
  Problems list (`:copen`). For a lane folder of a part, `:cfix` reads it
  into the part. `u` takes the lane back out, and the folder is in the
  list again: a save leaves it where it is until a save writes the lane.
- A file with the same bytes as a new file moves to the place of the new
  file (a renamed part). The old name goes after `project.toml` is in its
  place.
- The project is saved when no file is different from the disk. An undo
  back to the saved state makes the files the same again.
- After a save of the whole project, paw writes the undo history to the
  undo file in the state directory, not in the folder. See
  [Files that paw keeps](state-files.md#the-undo-file).
- `:q` refuses to quit with changes that are not saved, and it names the
  parts that have them. `:q!` quits without them.

### JSON copies of a project

paw writes a project in one JSON file only for its own copies: the safety
copies, the checkpoints, the states of the undo history and
`paw.api.project_file_text`. A project of yours is always a folder.

- `paw.api.project_load` and `paw.api.project_save` refuse a path that is
  not a project folder, and the message names the folder to use.
- `paw.api.project_recover` opens a JSON copy as a project with changes
  that aren't saved, and `:w` then saves it as a folder.

## MIDI clip files

A MIDI clip is a MIDI 2.0 Clip File (`SMF2CLIP`, M2-116-U).

- A beat has 61440 ticks. paw rounds the time of a note and of a
  controller move to a tick.
- A clip holds times up to a million beats from its start, before or
  after it, and a clip is at most a million beats long. paw refuses an edit
  that goes further, and it refuses to read or write a clip file that does.
- Notes are MIDI 2.0 note-on and note-off messages with velocities of 16
  bits and their attribute. Controller moves are MIDI 2.0 messages with
  values of 32 bits.
- The lyric of a note is a MIDI 2.0 Lyrics message (Flex Data, status
  bank 2, status 1) at the start of the note, in the group and channel of
  the note. A long lyric takes several packets. `paw clip cat` shows a
  lyric as `lyric "la"`.
- When paw reads a clip, a lyric goes to the next note in the file that
  starts at the same time in the same group and channel. paw writes each
  lyric just before its note, so in a chord the lyric stays on its note.
- A file of another program can put a lyric after its note. Then the
  lyric goes to the first note in the file that starts at that time in
  the same group and channel and has no lyric. With no such note, it goes
  to a note that starts at that time on another channel. With no note at
  that time, paw leaves the lyric out and the open says so.
- The `meta` of a note, its id (when the ids are not 1, 2, 3 in order),
  and the start of a note before the start of the clip are in Flex Data
  text that starts with `paw:`.
- End of Clip is at the length of the clip.
- paw also reads MIDI 1.0 messages in a clip file, and a file with a
  different number of ticks to a beat. It tells what it left out.
- paw keeps a velocity at 7 bits. A clip file from another program with
  velocities of 16 bits gets velocities of 7 bits in paw.

| Command or function | Effect |
| --- | --- |
| `paw clip cat riff.midi2` | Print the clip as text, one note or controller move on each line. |
| `:e riff.midi2`, `paw riff.midi2` | Open the clip alone, on a part with the synth, in the piano roll. `:w` writes it back to its file. |
| `:import riff.midi2` | Put the clip on the part of the cursor, at the cursor. The clip refers to the file. |
| `paw.api.midi2_read(path)` | `{ notes, controls, length, skipped }` of a clip file. |
| `paw.api.midi2_write(path, clip)` | Write `{ notes, controls, length }` as a clip file. |
| `paw.api.midi2_text(path)` | The text that `paw clip cat` prints. |

To show clip files as text in `git diff`, set the driver once:

```sh
git config --global diff.paw-midi2.textconv "paw clip cat"
```

## Files outside the folder

- A clip from a clip file outside the folder refers to the file:
  `paw.clip(id).source` is its path. A save keeps the path and writes no
  copy.
- The first edit of the notes makes them the project's own, in the same
  undo step. paw says so once:
  "riff is now this project's own copy (was ~/library/riff.midi2)".
  `paw.clip(id).origin` keeps the path, and `K` shows it.
- An undo of that edit makes the clip refer to the file again.
- A file that paw cannot find leaves the clip empty and offline. A save
  keeps its path.

A whole part and a chain of devices can also come from outside the
folder, with the same rules:

- A part folder (a folder with a `part.json`, for example
  `~/library/parts/Lead` in a different project) gives a part that
  refers to the folder. `project.toml` names the folder in its list of
  parts with the id and the name of the part, for example
  `{ folder = "~/library/parts/Lead", id = 12, name = "Lead" }`. A save
  writes nothing into the folder. The part has its output, its sends and its
  group in your project only (see
  [Routes of a part from outside](#routes-of-a-part-from-outside)). Its clips refer to
  their files in the same way. When the chain of the part links a rack,
  paw reads the definition from the `racks.json` of the song that holds
  the part folder. Without it, `:import` of the part says which rack is
  missing and adds nothing, and a song that names the part opens with the
  rack as a copy and a message.
- A chain file (a `devices.json`, with the `.state` files beside it)
  gives the devices of a part that refers to the file. `part.json`
  names the file as `devices_file`, and the devices of the part are not
  in its `devices.chain`.
- The first edit of the part, other than of its output, its sends and its
  group, or of the chain, makes it the project's own, and paw says so once: "the part Lead is now this
  project's own copy (was ~/library/parts/Lead)". A part takes its
  clips from that folder with it. An edit of a rack that only parts
  from outside link makes those parts the project's own in the same
  way, so that the next save keeps the rack.
- A part from outside has the same id each time the project opens, so
  the sends, groups and VCAs of other parts that name it stay. Its
  devices, clips and lanes can get new ids when the project opens.
- `K` and `:info` show the folder or the file, and where a copy came from.

| Command | Effect |
| --- | --- |
| `:import ~/library/parts/Lead` | Add the part of a part folder below the part of the cursor. The part refers to the folder. |
| `:import ~/lib/Ballad` | Add a project folder as a subproject on a row of its own below the part of the cursor. The subproject refers to the folder (see [Subprojects](subprojects.md#bring-a-project-into-the-song-as-a-subproject)). |
| `:import ~/chains/amp/devices.json` | Give the part of the cursor the devices of a chain file, in place of its devices. The part refers to the file. |
| `:e devices.json`, `paw devices.json` | Open a chain file alone, on a part of its own, in the devices view. `:w` writes it back. |
| `:collect` | Make every part, chain and clip from outside the project's own, and copy every sound file from outside into `media`. The next save writes their files into the folder. |
| `:pack ~/out/song` | Write a copy of the project into a new folder, with the edits that are not saved: the copy holds each part, chain, MIDI clip, subproject and sound file from outside (see [A portable copy](#a-portable-copy)). `:pack` alone opens a picker of the folder that the copy goes in. |
| `paw.api.part_import_folder(folder, index)` | Add the part of a part folder, as `:import` does. |
| `paw.api.part_chain_file(part, file, refer)` | Give a part the devices of a chain file. Without `refer`, they are the part's own at once. |
| `paw.api.chain_write(part, file)` | Write the devices of a part as a chain file. |

### Routes of a part from outside

More than one project can use the same part folder, so each project keeps the
routes of the part in its own files. When you change the output, a send or the
group of such a part, it still refers to its folder. Another project that uses the
folder doesn't get the change, and paw doesn't read the routes that the part has
in the project of the folder.

The route into a part of your project is a line in the `devices.chain` of that
part, as for each other part: `@"Lead" -> #30`. The entry of the part from
outside in `project.toml`, or in the `nest.toml` of its subproject, holds the rest:

```toml
parts = [
  "Bus",
  { folder = "~/library/parts/Lead", id = 12, name = "Lead", parent = 40, output = 50, sends = { s1 = { level = -7.0, pre = true } } },
]
```

| Key | What it holds |
| --- | --- |
| `folder` | The part folder outside the project. |
| `id` | The id of the part in this project. |
| `name` | The name of the part in the files of this project. When the part gets another name in its folder, paw still finds its routes, and the next save writes the new name. |
| `parent` | The id of its group or folder. |
| `output` | The id of the part that it plays into, only when that part is from outside too. |
| `sends` | Each send of the part, with its `level` in dB, and `pre = true` for a send before the fader. `to` is the id of the part that takes the send, only when that part is from outside too. |

- Each other edit of the part, for example an automation lane for a send or another
  volume, makes the part the project's own. The files of the part then hold its routes.
- When paw can't find the folder, for example because a disk is not there, the entry
  and the lines in the other files stay as they are. The part has its routes again
  when the folder is back (see
  [A part that cannot be read](#a-part-that-cannot-be-read)).

## A portable copy

`:pack <folder>` writes a copy of the open project into a new folder that
opens and plays on another computer. The table gives what happens at each
step.

| Step | What paw does |
| --- | --- |
| The question | A picker shows the sound files and their size, the free space where the copy goes, each part, chain, MIDI clip, subproject and sound file from outside the project's folder, each missing file, each part that is left out because paw could not read it, and each plugin or device of an extension that the copy needs. `Enter` on the first line writes the copy. `Esc` writes nothing. |
| The copy | paw copies each sound file once for each content: two files with the same bytes become one file. A file in the project's folder keeps its path. A file from outside goes into `media`, and a second file with the same name gets a number, such as `loop-2.wav`. Parts, chains, MIDI clips and subprojects from outside become the copy's own, as `:collect` and `:nest.own` make them. A file that a kind of clip makes again goes in when it is there. |
| The check | paw writes the copy into a hidden folder beside the destination, then opens it again and reads no file outside it. Each file that the copy names must be in it, each sound file must have the bytes of its source, and the project must write the same files again. Then the hidden folder takes the name of the destination. |
| The end | The message line says how many sound files and bytes the copy holds, how many files are missing, and which parts are left out. A missing file keeps its path in the copy, and the copy isn't complete. |

A pack runs in the background. The `pack` component of the status line
shows how far it is, and `Esc` stops it.

A pack never changes the open project, its undo
history, its folder and the files outside it. A pack refuses a destination
that is there, even an empty folder, a destination in the project's own
folder, and a disk with less free space than the copy needs. When the disk
fills up, a check fails, or `Esc` stops the pack, paw removes the hidden
folder, and nothing is at the destination. paw never copies a plugin.

When `:w` saves a project that reads files from outside its folder, the
message line says how many there are. It says so again only when that
number changes.

| Function | Effect |
| --- | --- |
| `paw.api.project_pack_plan(dir)` | What a pack copies and what it cannot, as the picker shows it. |
| `paw.api.project_pack(dir)` | Start a pack with no question. The event `project.packed` tells the end, and `project.pack_progress` tells how far it is. |
| `paw.api.project_pack_status()` | How far the pack that runs is, or nil. |
| `paw.api.project_pack_cancel()` | Stop the pack that runs, as `Esc` does. |
| `paw.api.project_pack_last()` | How the last pack ended, or nil. |

## Changes from outside paw

paw watches the folders of a project folder, and the folders of the files
outside it that the project uses. paw counts a change of the project's own
files, of a file in `media`, and of each file that a clip uses wherever it
is, for example a sound file in `stems` that `:media.relink` points a clip
at. When no clip uses a file any more, paw stops counting its changes.

paw never writes a sound file that a clip plays, a frozen part plays, or a
frozen block of a subproject plays. When one of them changes, paw reads it
again and does not ask. It says so, for example `stems/kick.wav changed
outside paw: read again`. The clips play the new sound, and paw makes their
waveforms and stretched versions again. While the song plays, paw waits
until the transport stops. `paw.opt.on_external_change` does not apply to
these files: paw has no version of its own to keep.

A file that paw writes itself is not a
change: a save, a take, a sound file that a save or `:collect` copies into
`media`, a file that paw renders (a freeze, a bounce, a glue), a file that a
remote frontend sends, a file that a kind of clip makes again, and what the
file manager (`:files`, `:media.unused`) moves, copies or puts in the trash.
A folder that you make, remove or rename in the project folder is watched at
its new place. Changes
that happen close together (a `git checkout`) count as one change.

For the files that paw writes (the project file, part files, clip files and
plugin states), you choose the version that stays. While the
song plays or a take is still being written, paw holds a change, and asks
about it once, after the transport stops. paw acts when you come back to it,
which is when its terminal or its window gets the focus of the desktop, or
after the next key in a terminal that does not report the focus (mode
1004).

The next key does its own work first. The question waits until no prompt is
open and the keys that you typed have run, so it never takes the keys of a
command. A `y` that you typed before the question showed does not answer it.

A save never writes over a file that changed outside paw since paw last read or
wrote it. It writes no file at all, and names the ways out: `nothing is saved:
parts/Bass/devices.chain changed outside paw. :wa! writes over it, :e! reads it
(your changes go)`. paw compares the files themselves when it saves, so the rule
also holds before the question shows and in a terminal that does not report the
focus. An autosave writes only a safety copy, and leaves the files of the project alone.
After you answer `n` to keep the version of paw, the next save writes the project
as paw has it. If one of them changes again, the save stops again.

Only `y` and `n` answer the question. Another key, also `Esc`, closes it and
decides nothing, so the next save still stops before it writes over one of the
files, and names it. A changed file that the project no longer uses does not stop
the save: it moves to `unused/` with its changes. paw says that nothing is
decided, and asks again when you come back to it or when another file changes.

After `n`, the message says what the next `:w` does with the files. It writes
over a file that the project uses. A file that the project no longer uses, such
as the file of a clip that you deleted, moves to `unused/`. A save does nothing
with the files of a part that is left out because paw could not read it.

- A file that another program wrote again with the same content did not change.
- A save writes a file again that another program removed.
- After `:w!` or `:wa!`, paw says which of these files the save wrote over.

paw acts as `paw.opt.on_external_change` says:

| Value | Effect |
| --- | --- |
| `"ask"` (default) | Ask: `y` reads the files again, `n` keeps the version of paw, and another key decides nothing. |
| `"reload"` | Read the files again when the project has no changes that are not saved. Else ask. |
| `"keep"` | Keep the version of paw, and say so. Each save writes over the files. |

- To read the files again is one undo step. The parts that did not change
  keep their plugins.

| Function | Effect |
| --- | --- |
| `paw.api.project_changed_files()` | The files that changed outside paw, not acted on yet. |
| `paw.api.project_reload()` | Read the project folder again, as one undo step. |
| `paw.api.project_keep_changes(all)` | Keep the version of paw: the next save writes over the files that `paw.api.project_changed_files` gives. With `all` true, over each file of the project as it is now, for a merge that took those files into the project. |
| `paw.api.project_files()` | Each file of a project folder: `{ path, modified, what, part, clip }`. |
| `paw.api.project_save_files(paths, over)` | Write these files, and the files that they name that are not on the disk. Fails and writes nothing when one changed outside paw, unless `over` is true. |
| `paw.api.project_save(path, over)` | Save the project, with the same rule. |

## A second paw on the same project

When a paw on this computer already has `song` open, `paw song` does not open a
second copy. The terminal joins the running paw as a new seat, as
`paw attach` does (see [About seats](../explanation/about-seats.md)). `:detach` leaves.

## Same bytes on each save

When paw writes a JSON copy of a project, it writes the fields in the order of the model
and sorts the maps by key. Each number has the fewest digits that read back exactly. A save of a project with no change therefore writes the same bytes, and
one change gives a small diff.

| Function | Result |
| --- | --- |
| `paw.api.project_file_text(file)` | The text of a project given as data, written the same way. It refuses a project that would not open. |
| `paw.api.undo_project(id)` | A state of the undo tree, as a project file holds it. |
| `paw.api.project_read(path, files)` | A project folder in the same form, without opening it. `files` gives the files that paw writes in the folder by their path in it, for a version that is not on the disk. |
| `paw.api.project_file_managed(path)` | Whether a path in a project folder is one of the files that paw writes there. |
| `paw.api.section_get(path)` | The bytes of a file of `ext/<name>/` or `templates/<kind>/`, or nil. |
| `paw.api.section_set(path, bytes)` | Keep the bytes as that file, or take it away with nil, as one undo step. The next save writes it. It refuses a path that is the folder of another file, or that has a file as its folder. |
| `paw.api.section_list(folder)` | The paths of the files under `ext/<name>` or `templates/<kind>`. |

`extensions/projdiff` uses them: a diff and a three-way merge of projects.
`paw.api.project_replace(project)` puts a whole project in the same form in
place of the open one, as one undo step, and the merge uses it.

## Safety copies

| Option | Default | Effect |
| --- | --- | --- |
| `paw.opt.autosave` | `60` (`0` with `--clean`) | Seconds from a change to its safety copy. 0: no copies. |

- `paw.opt.autosave` seconds after a change that no copy holds yet, paw
  copies the project to `~/.local/state/paw/recovery`. While you go on
  changing the project, a copy follows each `paw.opt.autosave` seconds. A
  project with no new change gets no copy, and paw waits for nothing. The
  notes that you play while a take records count as a change. Each session of paw writes
  its own files. Their names end in a mark of the session: the number of
  its process and random characters. So two sessions that have the same
  project open never share a copy, and a session never writes over the
  copy of an earlier one that had the same process number.
- paw writes each copy in the background, so a key that you press while
  it writes does not wait for the disk. Only the states of the plugins
  are read before the key, and only if the project changed since paw read
  them last. A copy that is made only for the notes of a take reads none.
- paw keeps the last three copies of each session. The newest has the
  name that ends in `.json`, and the two before it end in `.1.json` and
  `.2.json`. If a copy cannot be written, for example because the disk is
  full, the copies before it stay, and paw says so once, with the reason.
  paw tries again at each interval, also when you make no new change.
- paw removes the copies of its own session when you save the project, or
  close it with no changes. When you do this while a take is open that has
  recorded something, the take is not in the saved project. So after a save
  paw makes a new copy at once, and if you quit with `:q` the copy stays
  and is offered at the next start. It never removes a copy that another session
  wrote.
- A copy that a session left after a bad end shows at the next start: a
  message names the project and the time of the copy. When you start paw
  in a terminal, a list also offers each copy once. `Enter` opens it,
  `Ctrl-o` opens it with its plugins offline, and `Esc` closes the list and keeps the copies. A
  script (`-l`) and `--headless` get only the message. If paw cannot read
  some copies, the message says how many and in which folder, and paw
  keeps them.
- `:recover` opens a copy with the name of the project that it is a copy
  of. If the newest copy of a session is damaged, it opens the one before
  it and says so. paw keeps the copies of that session until you save the
  recovered project or quit with `:q!`. If paw stops again before it makes its next copy, the same
  copy is offered at the next start. A save that fails, a prompt that you
  cancel and `:q`, which refuses, keep it too.
- A safety copy is the project as a project file holds it, with a note
  first: `{"recovery":{"path":...,"name":...,"time":...,"pid":...,"session":...,"started":...},"version":1,"project":...,"transport":...,"takes":[...]}`.
  `time` is in seconds since 1970. `pid` is the process of the session
  that wrote it, `started` is when that process started, and `session`
  is the mark of the session. `takes` has what each take that was not a
  clip yet had recorded: its place, its audio files, and each message of
  the keyboard. A take that paw cannot read gives a message, and the rest
  of the copy opens. `paw.api.project_backup_note(file)` reads the note
  without the rest of the file, and `paw.api.project_backup_list(folder)`
  gives each session's copies once, from their notes only. Copies that an earlier version of paw
  wrote, with the note at another place, still open.
- A panic that stops paw writes a safety copy first, with the notes of a
  take that records, and paw says where the
  copy is (see [The audio engine](engine.md#a-device-that-fails)).
- What a safety copy holds of a take is in
  [Recording](recording.md#files).

## Damaged projects

If a project does not open (it is cut short, or damaged), the message
tells what can replace it. `:recover` lists its newest safety copy and its
`.bak` first. For a project folder, the `.bak` is `project.toml.bak`: paw
opens it with the other files of the folder. Each opens with the name of the damaged project and unsaved,
so `:w` puts it back. If you start paw with such a project on the command
line, paw starts and shows that message.

### A part that cannot be read

When only some parts of the song cannot be read, for example because a
`part.json` is cut short, the rest of the project can open without them. The
page shows the reason and the names of those parts. When a file such as
`part.json` or `devices.chain` is not there, the reason names it and tells you
to put it back.

- `<CR>` on that page opens the project without them. `:recover` lists the same
  choice first. Both work when you start paw with the project, too.
- While a part is left out, the last line of the arrange view names it, and
  `:checkhealth parts` tells why paw could not read it. The message of a
  save of the whole project names it too: `saved without Cellos: ~/song/project.toml`.
- `:w` leaves each file in the folders of those parts as it is, and keeps their
  places in `project.toml`. A new part with the same name gets another folder.
- `:w` also keeps what the other parts have to do with them: a send to the part
  and the automation of that send, a side-chain from it, an output of a device
  into it, and the group of each part that was in it. They do nothing until the
  part is back.
- When you have put the file right, type `:w` and then `:e!`. The part is back
  in its place, with all of these and with your edits. `:e!` alone drops the
  edits that you did not save. If you put nothing right, the page comes again at
  the next open.
- A part whose output is a part that was left out plays into the master until
  that part is back. The parts of a group that was left out stand at the top of
  the song until the group is back.
- You can rename, delete and reroute the other parts in the meantime.
  The entry of the missing part in `project.toml` keeps the names that its file
  knows, so the part finds each part that is still there:
  `{ folder = "Cellos", since = { names = { 12 = "Bass" } } }`. The entry is the
  name of the folder again after the first save with the part.
- The entry of a part folder from outside the project stays as it is, with its
  group and its sends. It names the other parts by their ids, so it does not need
  their names. If you add a route in the meantime, the entry also gets
  `since = { new_routes = true }` until the part is back.
- Your new choice wins over a link from before. A part that you gave another
  output, or moved to another group, does not go back to the missing part. If a
  send or an output of the missing part makes a loop with a route that you made,
  see [Routes that make a loop](#routes-that-make-a-loop).
- A save moves nothing out of `linked/notes/` while a part is left out, because
  the part can use those files. A new link with the name of a link that is there
  gets a file with a number, such as `riff-2.midi2`.
- A subproject that only the missing part can play stays in `nests/`. A
  subproject that you delete goes to `unused/nests/`, and comes back from there
  if the missing part plays it too.
- A save under another name, and `:pack`, make a project without those parts.
  The picker of `:pack` names each of them, and so does the message at its end.

The master, a part in a subproject and `project.toml` are different. If one of
them cannot be read, the project does not open.

### Routes that make a loop

The files of a project can hold routes that go in a circle, for example after a
merge in git, or when a part comes back that was left out. The project opens
without one of these routes, and a message names both ends of it, the parts of
the loop and what to do:

```text
the send from Bass to Strings is left out, because it makes a loop:
Bass > Strings > Bus > Bass. The files keep it. To have it back, remove
another route of the loop, type `:w`, then `:e!`
```

- A route of a part that comes back is left out before the routes that you made
  while it was missing. In other loops, a send is left out first, then an
  output, and then a group. Between two routes of one kind, the part with the
  lower id comes first.
- A route that makes no loop with the others is always in the project.
- Each open leaves out the same route. `:w` keeps the route in the files, a send
  with its level and its automation, and `project.toml` names it:
  `loops = [{ part = 12, link = "s1" }]`. `part` is the part that the sound comes
  from, and `link` is `group`, `output` or a send such as `s1`.
- `:checkhealth parts` names each route that is left out, with the same words as
  the message at the open.
- An output that is left out is gone for good when you give its part another
  output or move the part to another group. A send that is left out is gone for
  good when you add a send from the same part to the same part. Both are gone
  when you delete one of the two parts, or make a folder of the part that the
  route goes to.
- A part in a group plays into the group, so a group can be one of the routes of
  a loop. A part that is left out of its group stands at the top, and its file
  keeps the group. Groups that are in each other in a circle open in the same
  way.
- A loop that needs a side-chain or an output pair of a device opens whole, and
  paw leaves out nothing. An older paw let you make such a loop. One message
  names the parts of the loop, and one of its routes gives no sound. To end the
  loop, remove a side-chain, an output pair, a send or an output of it. The song
  takes all other edits as before.

## `:recover`

| Command | Effect |
| --- | --- |
| `:recover` | List the safety copies, the `.bak` files of a damaged project, and takes that no clip uses. Select one to open or add it. |
| `:recover 1` | Open entry 1. |
| `:recover 1 offline` | Open entry 1 with its plugins offline (see [Plugins](plugins.md#offline-devices)). |

## Scripts

| Function | Effect |
| --- | --- |
| `paw.api.project_shelve()` | Put the open project aside, complete (undo tree, playhead, changed flag), and open an empty project. |
| `paw.api.project_unshelve()` | Close that project and bring back the first project as it was. |
| `paw.api.project_shelved()` | True if a project is aside. |

The shelf is for tools that need their own parts without changing the
person's work. The [doctor](../../extensions/doctor) extension uses
it.

The suite runs `tests/*.lua` and `extensions/*/tests*.lua`, and gives each
the helpers of the suite.
