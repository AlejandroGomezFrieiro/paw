# Marks: one kind of named place in the song (TASK-436)

Status: design, revision 2, 2026-11-29. Proposed ADR: 0058, "A mark is a
place in the song, and the project saves it". The owner accepts it.

Source: the owner's words of 2026-11-29.

```text
there's probably no need to have both marks and markers since they sort
of do the same thing. Let's unify them into neovim style marks.
```

Revision 2 takes the owner's answers to the four questions of
revision 1. Answers 1, 2 and 3 took the recommendation. Answer 4:

```text
All markers should be possible to name, and let's consider that what
were 'markers' are just 'marks' with special metadata attached to them.
Let's make sure the design makes sense within the context of
music/media editing.
```

Revision 2 adds the fields of a mark (2.2), the keys that name a mark
and edit its fields (2.10, 3), the pass on music and media work (2.11),
the import and export of marks (2.12), and a new look at key changes
(2.6).

## 1. The problem

paw has two kinds of named place in the song, and they do the same job.

| | Vim marks | Markers |
| --- | --- | --- |
| Keys | `ma`, `'a`, `` `a ``, `''`, `:delmarks`, `:marks` | `g'`, `<Space>rm`, `:marker`, `g"`, `]'` `['`, `gx`, `<Space>rx`, `:marker.goto`, `:marker.rename`, `:marker.move`, `<Space>fm` |
| Where the data is | `paw/keymap/marks.tl`, for each view and each seat | `project.meta.markers`, in `meta.json` |
| Saved | in `shada.json` of the state folder, not in the project | in the project |
| Place | the grid place of the view: part and beat in the arrange view, pitch and step in the piano roll | a beat |
| Seen | nowhere | on the ruler, in the row `regions` |
| Undo | no | yes |

The split has these faults:

- A user must learn two sets of keys for one idea.
- `ma` in the arrange view and `'a` in the piano roll go to different
  places, because each view keeps its own marks.
- A Vim mark is not on the ruler, and the project does not keep it. A
  collaborator, the graphical window and the MCP server do not see it.
- A marker has no short name, so a jump to a marker needs a list or a
  command.
- The harmony reading finds a key change by the name of a marker
  (`key D minor`). A rename can delete a key change by accident.
- Core data lives in `meta`, the bag of the data of extensions. The
  architecture documentation calls a read of `meta` by core code a debt
  (`08-concepts.md`).

Regions stay a concept of their own: a region is a named time range, and
a mark is a point. The ruler's namespaces of signs (today `paw.marks`)
stay as the drawing layer, with a new name (5.4).

## 2. The decisions

### 2.1 One object: a mark

A mark is a place in the song, and the project saves it. A letter mark
(`ma`) and a named mark (`:mark Solo`) are the same object. What were
markers are marks with more fields filled in. Each mark can get a name
and the other fields, with or without a letter.

`ma` on the beat of the named mark `Solo` gives `Solo` the letter `a`,
so `'a` then goes to `Solo`. `m Enter` on the beat of the letter mark
`a` gives it a name. One beat of a timeline holds at most one mark, so a
mark at the cursor is always one mark.

Reasons:

- One object removes the second set of keys and the second list.
- A letter is a short name. A musician names the big places of the song
  and gives a letter to the places of the work of today.
- The project keeps both, so a mark is on the ruler, in the graphical
  window, in the MCP server and in a copy of the project.

### 2.2 The fields of a mark

Each field after `beat` is optional. A field that no workflow of 2.11
needs is not in the list.

| Field | Meaning | Why: the workflow |
| --- | --- | --- |
| `id` | Its own number for good. | Addresses (`paw://mark/3`), the text buffer, undo. |
| `beat` | The time, in beats. | Every mark. |
| `name` | A name. | Song places, cues, hit points, chapters. All formats of 2.12 carry a name. |
| `letter` | `a` to `z` or `A` to `Z`. | The jumps of Vim (2.3). |
| `part` | The part at the cursor when the mark was set. | `` `a `` (2.4). |
| `color` | A color of the theme or `#rrggbb`. | Markers have it today. RPP and DAWproject carry it. |
| `note` | Free text, more than one line allowed. | A comment for a mix note ("the snare is late here"), a lyric line for a vocal cue, a direction for a video cue. Broadcast WAV (`note` chunk) and DAWproject (`comment`) carry it. |
| `kind` | One word: none, `cue`, `sync` or `chapter`. Another word is kept and shown as text. | What a mark is for, and how an export writes it (2.11, 2.12). |
| `seconds` | When set, the mark holds this time in seconds, and its beat follows the tempo. | Sync and hit points on a picture that is locked: a tempo change must not move them (2.11). |
| `meta` | Data of extensions, as a part, a clip and a note have. | An extension (video, sections) keeps its own data on a mark without a new format. |

The kinds:

- No kind: a place in the song, for example the start of a solo.
- `cue`: a cue point. A take starts here, a hit goes here, or a MIDI
  file has a cue point meta event (`FF 07`) here.
- `sync`: a sync point or hit point for a picture. A new `sync` mark
  holds its time (`seconds`), so it stays on its frame when the tempo
  changes.
- `chapter`: a chapter of an exported sound or video file.

Fields not in the list, and why:

- A lock against moves. A move is one undo step, and `seconds` already
  keeps a sync point on its frame when the tempo changes. Question 2
  asks about the default of `seconds`.
- A time in samples or in SMPTE frames. Both depend on a rate (the
  sample rate, the frame rate) that can change. paw keeps `seconds` and
  shows samples or SMPTE from it (2.11).
- A length. A mark with a length is a region, and regions stay apart.
- Tags. `kind` and `meta` cover the workflows. A tag list has no use
  that a search of names and notes does not cover.

### 2.3 Lowercase and uppercase

Neovim has local marks (lowercase, one set for each file) and file marks
(uppercase, one set for all files, and a jump opens the file). paw takes
the same rule, with the timeline in the place of the file. A timeline is
the song or one nest (a subproject).

- A lowercase mark belongs to one timeline. The song has its own `a` to
  `z`, and each nest has its own `a` to `z`.
- An uppercase mark is unique in the project. `'A` from another timeline
  goes inside the timeline of the mark first, as `'A` in Neovim opens
  the file of the mark.
- In a project with no nests, the two kinds act the same, except that
  `:delmarks!` removes only the lowercase marks. Neovim does the same.

Lowercase does not mean "this view" or "this window". The arrange view
and the piano roll show the same timeline, so `ma` in one view and `'a`
in the other go to the same beat. Today they do not.

A scope (`zn`) is a window on a part of the song, not a timeline. A jump
to a mark outside the time of the scope leaves the scope. The jump list
keeps the scope, so `Ctrl-o` returns into it.

### 2.4 `'a` and `` `a ``

The owner took this rule on 2026-11-29 (answer 2).

- `'a` goes to the beat of the mark. The cursor stays on its part, or on
  its pitch in the piano roll.
- `` `a `` goes to the beat and to the part of the mark. In the piano
  roll, `` `a `` acts as `'a`, because a mark keeps no pitch.
- `g'a` and `` g`a `` do the same and do not change the jump list, as
  in Neovim.

After an operator, both are time motions on the part of the cursor (or
on the parts of the selection), so `d'a` deletes the clips from the
cursor up to the mark. A mark whose part is gone makes `` `a `` act as
`'a`, with the message `mark a: its part is gone`.

A mark keeps no pitch. Today's piano roll marks keep a pitch and a step,
and a song mark replaces them. The jump list and the change list keep
the exact grid place of each view, as today.

### 2.5 Automatic marks

| Mark | Place | Applies | Kept where |
| --- | --- | --- | --- |
| `'` `` ` `` | before the last jump | yes, as today | the jump list, for each view and seat, in `shada.json` |
| `.` | the last edit | yes, as today | the change list, in `shada.json` |
| `[` `]` | the start and the end of the last change or copy (`y`) | yes, new | for each timeline and seat, in `shada.json` |
| `<` `>` | the start and the end of the last visual selection | yes, new | for each timeline and seat, in `shada.json` |
| `^` | where insert mode ended last | yes, new | for each timeline and seat, in `shada.json` |
| `"` | the cursor when the project closed | yes, new | `shada.json` (it keeps the cursor today) |
| `0` to `9` | the files of earlier sessions | no | |

The automatic marks are places of the work, not places of the song, so
the project does not save them and undo does not apply to them. `m'` and
`` m` `` set the jump mark, as in Neovim. `m[`, `m]`, `m<` and `m>` set
those marks, as in Neovim. The ruler does not show the automatic marks,
and they have no fields.

### 2.6 Key changes, tempo changes and time signatures stay apart

The owner asked if a key change, a tempo change or a time signature is
more naturally a mark with fields. paw keeps all three apart from marks,
in the fields of the song that hold the tempo map (`tempo_changes`,
`sig_changes`) and a new field `key_changes`, next to `key`.

Reasons, in the terms of music work:

- The tempo map and the meter map make the time axis. A mark is a place
  on that axis. A `sync` mark holds its seconds and takes its beat from
  the tempo map, so a tempo change cannot be a mark of the same kind
  without a circle.
- Each of the three has rules that a mark does not have. A time
  signature starts on a bar line. A tempo change has a ramp to the next
  one. A key change has a value that `paw.harmony` reads, and it holds
  until the next key change. A mark has none of these rules.
- Musicians and other programs keep them apart. A score has a tempo, a
  meter and a key signature in the music, and rehearsal marks above it.
  REAPER, Cubase and Logic have a tempo track, a signature track and a
  marker track. MIDI files have `FF 51`, `FF 58` and `FF 59`, apart
  from markers (`FF 06`). DAWproject has tempo and signature lanes apart
  from markers.
- The harmony reading reads one typed list, and a rename of a mark can
  no longer delete a key change.

What they share with marks is the way to them: `K` describes each one
in the column of the cursor, and the ruler shows each one at its time.

A key change is a list of `{ beat, key }`. The harmony reading does not
change: the key at a beat is the last key change at or before the beat,
then the key of a region around it, then the key of the project, then
the key that paw reads from the notes. The region field `key` stays.

The pencil's `mk` and `:key D minor at 17` write a key change. The ruler
shows a key change over the row `bars`, as it shows a tempo and a time
signature: the sign `♮` and the short name (`Dm`), namespace `paw.key`,
priority 45. `K` gives the full name. A key change whose text is not a
key shows in the style `RulerKeyError`, and the harmony reading skips
it, as today.

### 2.7 The file format

The marks, the regions and the key changes become typed fields of the
project in the kernel, and leave `meta`.

```toml
# project.toml
key = "A minor"

[[key_changes]]
beat = 16.0
key = "D minor"

[[marks]]
id = 3
beat = 24.0
name = "Solo"
letter = "s"
part = 12
note = "double the fill on the second pass"

[[marks]]
id = 4
beat = 8.0
letter = "a"

[[marks]]
id = 5
beat = 44.0
name = "Hit"
kind = "sync"
seconds = 22.0

[[regions]]
id = 1
beat = 0.0
length = 32.0
name = "Intro"
```

- `project.toml` holds them, next to the tempo changes. A nest keeps its
  own three lists in `nest.toml`, in its own beats.
- `kind` is a string, not a closed list of words, so a new kind of an extension
  or of a later version needs no new format. paw shows an unknown kind
  as text and keeps it on save.
- `meta` is a table of the data of extensions, as on parts and clips.
- The kernel checks the letters: a lowercase letter once in each
  timeline, an uppercase letter once in the project. A file with a
  letter two times keeps the first mark with the letter, and the open
  message tells which letter it took off.
- The kernel keeps `beat` and `seconds` in agreement. When the tempo map
  changes, each mark with `seconds` gets its beat again from the map.
- A mark and a region keep their own ids. The converter keeps the old
  ids, so `paw://mark/3` is the same object as `paw://marker/3` was.

Reasons: core data in `meta` is a debt. The kernel can check a typed
field. The nest code (`crates/paw-core/src/model/nest/standalone.rs`)
then works on types and not on JSON. `project.toml` is a text file that
a person can read and that `git diff` shows well.

### 2.8 The converter

paw keeps no backward compatibility before its first release, so a
converter that runs once on open is enough. It goes into
`crates/paw-core/src/session/folder/old_meta.rs`, which runs on each
open: the project folder, a project in one JSON file and a safety copy.

| Old entry in `meta.markers` | New |
| --- | --- |
| An entry with `length` | a region, with its `id`, `name`, `color` and `key` |
| An entry with no `length` and a name `key <text>` or `key: <text>` | a key change at its beat, with the text after `key` |
| Any other entry with no `length` | a mark with its `id`, `name` and `color`, and no other field |

The converter does the same for the `meta.markers` of each nest. It
removes `meta.markers`, and the next save writes only the new fields.
The converter keeps the text of a key change and does not parse it,
because the parser of keys is in Lua (`paw.harmony.parse_key`). A text
that is not a key shows in the style `RulerKeyError` (2.6).

The old Vim marks in the `shada.json` of a project are places of each
view, not places of the song. paw drops them: the version of
`shada.json` goes up by one, and paw reads the jump list and the change
list of the old file as before.

### 2.9 Nests and subprojects

- `:scope.write` (`<Space>zw`) takes the marks, the regions and the key
  changes strictly inside the time into the new subproject, as today it
  takes the markers. An uppercase mark keeps its letter.
- `:nest.promote` (`<Space>zp`) brings them back to the song, at song
  beats. A lowercase letter that the song already has goes, and the
  message tells which letter went. The mark keeps its other fields.
- `:nest.new` with a meter that changes the length of the section moves
  the marks, the regions and the key changes after the section, as it
  moves the markers today. A mark with `seconds` keeps its seconds.
- A subproject written as a project (`:export project`) takes the marks,
  the regions and the key changes that fit in its range, as
  `markers_over` does today.
- `'A` to a mark in a subproject goes inside the subproject (the event
  `nest.enter`), as `:nest.list` does.
- `:region.move` moves the marks and the key changes inside the region
  with it, as it moves the markers inside today. A mark with `seconds`
  gets its new time.

### 2.10 Name a mark and edit its fields

The owner wants each mark named fast from normal mode. The ways, from
the fastest to the fullest, are these:

1. **`m Enter`** names the mark at the cursor. With no mark there, it
   puts a new mark and asks for its name. The prompt shows the name of
   today, so `m Enter` also renames. `ma` then `m Enter` gives a letter
   and a name in four keys and the name. The message of `ma` says `set
   mark a, m Enter names it`.
2. **`:mark` with fields**: `:mark Hit kind=sync note="door slam"`. With
   no name, `:mark kind=cue` changes only that field of the mark at the
   cursor. `:mark a` (one letter) sets the letter mark `a`, as in
   Neovim, and `:k a` does the same.
3. **`K`** in the column of a mark, between clips, shows all its fields.
   On a clip, `K` shows the clip, and its last line names the mark in
   the column, as `K` names the marks of the ruler today.
4. **`:e paw://marks`** shows every mark and region of the timeline as
   text, one on each line (2.13). `<Space>re` opens it with the cursor
   on the line of the mark at the cursor. `:w` applies every change as
   one undo step.

Why these keys:

- `m Enter` takes no meaning from Vim. In Vim, `m` takes a mark name,
  and `Enter` is no mark name, so `m Enter` does nothing there. It also
  starts with the key of marks, so a user finds it next to `ma`.
- `g'` is not used for naming. It gets back its meaning of Neovim
  (`g'a`: to mark `a` with no change of the jump list).
- `m'` keeps its meaning of Neovim (the jump mark).
- `c` changes what is under the cursor, but the cursor is on a part or a
  note, not on the ruler. A key on the ruler would need a cursor on the
  ruler, which paw does not have.
- `K` describes, by the key rule. It does not edit.
- `<Space>re` is in the domain `<Space>r` (marks and regions), next to
  `<Space>rm` (a named mark) and `<Space>rn` (a region).

### 2.11 Marks in music and media work

| Workflow | What a user does | How the design covers it | Now or later |
| --- | --- | --- | --- |
| Song places | Marks the solo, the drop, the last chorus, and jumps there. | A mark with a name and a letter, `'a`, `]'`, the picker. | Now |
| Song sections | Names a verse or a chorus over its bars, loops it, exports it. | Regions, not marks. | Now, as today |
| Mix and review notes | Leaves "the snare is late here" for later. | A mark with a `note`. `:marks` and the picker search the notes. | Now |
| Cue points for a take | Marks where a take starts or where a hit goes. | A mark with `kind=cue`. | Now. A mark at each new take is later. |
| Sync and hit points for video | Puts a hit on a frame of a locked picture and fits the music to it. | A mark with `kind=sync` and `seconds`. It stays on its frame when the tempo changes. | Now: the field and the hold. Later: SMPTE on the ruler and snap to frames, with a frame rate. |
| Lyric marks | Shows a lyric line at its time. | The lyric of a note (`Note::lyric`) holds sung words. A mark `note` holds a line for a cue sheet. | Now |
| Punch in and out | Records over one stretch. | The punch range of the transport, as the loop. A region sets it (`gI` over `var`). Not marks. | Now, as today |
| Chapters | Exports a podcast or a video with chapters. | A mark with `kind=chapter`. | Later: the export (2.12). |
| Tempo, meter, key | Changes the music at a place. | Fields of the song (2.6), not marks. | Now |

SMPTE and samples: a mark keeps `seconds`, an `f64`. A later frame rate
of the project (a new optional field) gives the SMPTE text and the
nearest frame, and the sample rate gives samples. Neither needs a change
of the mark.

### 2.12 Import and export of marks

The code of today keeps markers in four places. The design keeps each,
and maps the new fields where the format has them.

| Format | Code of today | Now (tickets A and B) | Later |
| --- | --- | --- | --- |
| RPP (REAPER) | `interop/rpp/import.tl` and `export.tl`: markers and regions, name and color | the same, from marks and regions. `note`, `kind` and the letter are not in RPP, and the report of the export names them. | |
| DAWproject | `interop/dawproject/import.tl` and `export.tl`: markers, a region as a marker at its start | the same. `note` goes to the attribute `comment` and comes back. | |
| MIDI file | `paw/midifile.tl`: marker meta events (`FF 06`) | `FF 06` for a mark, `FF 07` (cue point) for `kind=cue`, both ways. | ticket C: key changes as `FF 59` |
| MusicXML | `notation/files.lua` and `write.lua` read and write markers | rehearsal marks to marks, as today | |
| WAV and Broadcast WAV | none | | ticket D: a `cue ` chunk with `labl` (the name) and `note` (the note) for each mark, and `ltxt` for each region, on export. The import of a sound file puts its cue points as marks at the place of the clip. |
| Chapters of MP3, Ogg, Opus, FLAC | none | | ticket D: the marks with `kind=chapter` as ID3 `CHAP` frames, `CHAPTERxx` comments or a FLAC cue sheet |
| Chapters of a video | none | | the video extension, from `kind=chapter` |

Each later row needs only the fields of 2.2, so no later work changes
the format.

### 2.13 The text buffer `paw://marks`

`paw://markers` becomes `paw://marks`. It keeps the rules of the other
lists edited as text: two spaces between fields, each field after the
first starts with its word, `:w` shows the plan and applies it as one
undo step. A line holds a mark or a region:

```text
3.1  'a
7.1  Solo  's  part Lead  note "double the fill on the second pass"
9.1  Chorus  to 13.1  color #9ece6a
12.1  Hit  kind sync  hold 0:22.000
```

- `'s` is the letter. `hold` with a time is `seconds`. `to` makes a
  region, as today.
- `o` and a new line make a mark. `dd` deletes it. `Ctrl-a` on the
  place moves it a bar.

### 2.14 Undo

The owner took this rule on 2026-11-29 (answer 1). Each change of a mark
is one undo step, also for a letter mark: `ma`, `m Enter`, `:mark Hit
kind=sync`, `:delmarks a`, `:mark.move`, and `:w` in `paw://marks`. The
undo label names the mark: `undo: set mark a`.

Reasons: rule 6 of paw says that each action is undoable. A mark is
project data that the save writes, so undo must include it. A kernel
rule "undo restores all but the letters" would be a second rule of
undo. The automatic marks are not project data, and undo does not touch
them.

### 2.15 What the user sees

The ruler shows the marks on the first line of the row `regions`, as it
shows the markers today, with the top level of the regions:

- A mark with a letter shows the letter as its sign, in the style
  `MarkLetter`. Its name follows after a free cell: `s Solo`.
- A mark with no letter shows the sign of its kind and its name: `▼Drop`
  with no kind, `◆` for `cue`, `◇` for `sync`, `§` for `chapter`.
  `paw.ruler.set("paw.marks", { glyphs = ... })` changes them.
- A mark with a `color` draws its label in that color.
- A sign of a mark (priority 30) wins over the sign of a region (20).
  At 80 columns, a name gets shorter with `…`, and the letter always
  shows.
- In a cell with two or more marks, the sign of the first mark in time
  shows, and `K` lists each mark of the column.

The key change moves from the row `regions` to the row `bars`.

## 3. The keys, old to new

Each removed key has a replacement. No key is for one view only, so no
key goes on `<localleader>`. `]'` keeps its place in the list of the key
rule (`]x` `[x`, the next and the previous item).

| Old | New | Note |
| --- | --- | --- |
| `ma` | `ma` | Sets the song mark `a` in the timeline (2.3). `ma` again moves it. In a view with no time (the mixer, the device panel), paw says `marks are places in the song`. |
| `'a` | `'a` | To the beat, on the same part (2.4). |
| `` `a `` | `` `a `` | To the beat and the part. |
| none | `g'a` `` g`a `` | The same, with no change of the jump list, as in Neovim. |
| `''`, ` `` `, `'.`, `` `. `` | the same | The jump list and the change list. |
| none | `'[` `']` `'<` `'>` `'^` `'"` | The automatic marks (2.5). |
| none | `m'` `` m` `` | Sets the jump mark, as in Neovim. |
| none | `m Enter` | Names the mark at the cursor, or puts a new named mark (2.10). |
| `g'` | `m Enter`, `<Space>rm`, `:mark Solo` | `g'` takes back its meaning of Neovim. |
| `<Space>rm` | `<Space>rm` | Puts a named mark at the cursor, as `m Enter`. Kept for the list of the leader keys. |
| none | `<Space>re` | Edits the marks as text, at the line of the mark at the cursor. |
| none | `K` in the column of a mark | Shows all the fields of the mark. |
| `:marks` | `:marks` | Every mark of the timeline: letters, names, uppercase marks of the project, automatic marks, with kind and note. |
| `:delmarks a b c-e`, `:delmarks!` | the same | Also names: `:delmarks Solo`. `:delmarks a` on a mark with a name takes off the letter only. |
| `:marker Solo` | `:mark Solo` | Takes fields: `:mark Hit kind=sync note="door slam"`. `:mark a` sets the letter mark, and `:k a` is an alias, as in Vim. |
| `:marker.rename Bridge` | `m Enter`, `:mark Bridge` | On the mark at the cursor. |
| `:marker.move` | `ma` again, `:mark.move Solo` | `:mark.move` with no name moves the nearest mark to the cursor. |
| `:marker.goto 3`, `:marker.goto Solo` | `'a`, `:mark.goto Solo` | `:mark.goto` takes a name, a letter or an id. |
| `g"`, `:marker.list` | `:marks`, `<Space>f'` | The page, or the picker. |
| `gx` | `<Space>rx`, `:delmarks a` | `gx` is free again (in Neovim it opens the address under the cursor). |
| `<Space>rx`, `:marker.remove` | `<Space>rx`, `:delmarks` | Removes the mark at the cursor, or the one named. |
| `]'` `['` | `]'` `['` | The next mark or the one before, on the same part. Region starts are no longer stops: `]r` `[r` go to regions (answer 3). |
| none | `` ]` `` `` [` `` | The next mark or the one before, with its part, as in Neovim. |
| `<Space>fm` | `<Space>f'` | One picker of the marks. `<Space>fm` is free. |
| `<Space>f'` | `<Space>f'` | Now the song marks too, with their kinds and notes. |
| `:e paw://markers` | `:e paw://marks` | The fields of 2.2 as words. |
| pencil `m'` | pencil `m'` | A named mark at the note, as today. Insert mode keys insert, so the key does not clash with `m'` of normal mode. |
| pencil `mk` | pencil `mk` | Writes a key change (2.6), not a marker. |
| `:key D minor at 17` | the same | Writes a key change. |
| `gX` `<Space>rX`, `:region.*`, `]r` `[r`, `ir` `ar` | the same | Regions do not change. |
| window: right click, "put a marker" | "put a mark" | The graphical window is paused. The words change when it starts again. |

The group of `<Space>r` changes its name from "markers and regions" to
"marks and regions".

## 4. Screens

All screens are 80 columns by 24 lines.

### 4.1 The arrange view, before

The key change is a marker, and the Vim mark `a` does not show.

```text
 cur 9.1.00              │1       3       5       7       9       11      13
                         │▏Intro          ▼key D… ▼Solo   ▏Chorus
 1  ▌ Drums         MSRI │▏Beat 1                         ▏Beat 2
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄    ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 2  ▌ Bass          MSRI │▏Bass A
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
 3  ▌ Keys          MSRI │▏Chords
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
 4  ▌ Pad           MSRI │                                ▏Pad
    ▌in ──────────── 0.0 │                                ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 5  ▌ Lead          MSRI │                                ▏Solo take
    ▌in ──────────── 0.0 │                                ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 6  ▌ Vox           MSRI │▏Verse vox
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
        o new part       │
                         │
 NORMAL·arrange  ■ 9.1.00 │ 0:16.0 │ 120 bpm 4/4 │ grid 1/1  ● song │ cpu ▁ 0%

```

### 4.2 The arrange view, after

The letter mark `a` is at bar 3. `Solo` has the letter `s`. `Hit` is a
`sync` mark at bar 12, held at 22 seconds. The key change is over the
bar numbers. The last key was `:mark Hit kind=sync`.

```text
 cur 9.1.00              │1       3       ♮Dm     7       9       11      13
                         │▏Intro  a               s Solo  ▏Chorus     ◇Hit
 1  ▌ Drums         MSRI │▏Beat 1                         ▏Beat 2
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄    ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 2  ▌ Bass          MSRI │▏Bass A
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
 3  ▌ Keys          MSRI │▏Chords
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
 4  ▌ Pad           MSRI │                                ▏Pad
    ▌in ──────────── 0.0 │                                ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 5  ▌ Lead          MSRI │                                ▏Solo take
    ▌in ──────────── 0.0 │                                ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 6  ▌ Vox           MSRI │▏Verse vox
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
        o new part       │
                         │
 NORMAL·arrange  ■ 9.1.00 │ 0:16.0 │ 120 bpm 4/4 │ grid 1/1  ● song │ cpu ▁ 0%
mark Hit: sync, held at 0:22.000
```

### 4.3 `m Enter` on the mark `s`

The prompt shows the name of today. `Enter` keeps the new name.

```text
 cur 7.1.00              │1       3       ♮Dm     7       9       11      13
                         │▏Intro  a               s Solo  ▏Chorus     ◇Hit
 1  ▌ Drums         MSRI │▏Beat 1                         ▏Beat 2
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄    ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 2  ▌ Bass          MSRI │▏Bass A
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
 3  ▌ Keys          MSRI │▏Chords
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
 4  ▌ Pad           MSRI │                                ▏Pad
    ▌in ──────────── 0.0 │                                ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 5  ▌ Lead          MSRI │                                ▏Solo take
    ▌in ──────────── 0.0 │                                ▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄
    ▌   C                │
 6  ▌ Vox           MSRI │▏Verse vox
    ▌in ──────────── 0.0 │▏▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄ ▄▄ ▄▄▄
    ▌   C                │
        o new part       │
                         │
 NORMAL·arrange  ■ 7.1.00 │ 0:12.0 │ 120 bpm 4/4 │ grid 1/1  ● song │ cpu ▁ 0%
name of mark s: Solo█
```

### 4.4 `K` in the column of the mark `s`

```text
 Mark s  Solo
   at        7.1.00 (0:12.000)
   part      Lead
   kind      none
   note      double the fill on the second pass
   color     none
   m Enter renames   <Space>re edits all   :delmarks s removes
 Ruler  column 24
   regions   s mark s Solo
```

### 4.5 `:marks`

The page lists the marks of the timeline first, then the uppercase
marks of other timelines, then the automatic marks. The columns follow
`:marks` in Neovim, with the bar in the place of the line.

```text
 Marks
 mark  at        part      kind    name     note
 a     3.1.00    Bass
 s     7.1.00    Lead              Solo     double the fill on the secon…
       12.1.00             sync    Hit      door slam
 F     1.1.00    Drums             Fill     in the nest Fill
 '     5.1.00    Drums                      before the jump
 "     1.1.00    Drums                      when the project closed
 .     7.3.00    Bass                       the last edit
 [     7.1.00    Bass                       the start of the last change
 ]     8.1.00    Bass                       the end of the last change
 <     5.1.00                               the start of the last selection
 >     9.1.00                               the end of the last selection
 ^     7.3.00    Keys                       where insert mode ended









 q close   Enter go to the mark   'a  `a  ]'  :delmarks                 Marks
```

### 4.6 `:e paw://marks`

```text
  1  3.1  'a
  2  7.1  Solo  's  part Lead  note "double the fill on the second pass"
  3~ 9.1  Chorus  to 13.1  color #9ece6a
  4  12.1  Hit  kind sync  hold 0:22.000  note "door slam"
  5+ 17.1  Outro  kind chapter
~
~
~
~
~
~
~
~
~
~
~
~
~
~
~
~
~
 paw://marks [+]                                              3,26  All
-- INSERT --
```

### 4.7 The picker `<Space>f'`

```text
 Marks  4 of 4
 > _
   a     3.1.00    Bass
 > s     7.1.00    Lead              Solo
         12.1.00             sync    Hit
   F     1.1.00    Drums             Fill      in the nest Fill
 ──────────────────────────────────────────────────────────────────────────────
 s Solo
 at 7.1.00 on Lead, in Song › Intro
 note: double the fill on the second pass
 'a goes to the beat, `a to the beat and the part













 Enter go   Ctrl-x remove   Ctrl-r rename                                 2/4
```

## 5. The API

### 5.1 `paw.marks`: the song marks

`paw.marks` becomes the module of the song marks. It takes the mark half
of `paw.markers` and the letter marks of `paw/keymap/marks.tl`.

| Function | Effect |
| --- | --- |
| `paw.marks.set(beat, fields)` | Puts a mark, or changes the mark at the beat. `fields`: `name`, `letter`, `part`, `color`, `note`, `kind`, `seconds`, `meta`. Returns the mark. |
| `paw.marks.get(which)` | A mark by letter, name or id. An automatic mark (`"'"`, `"["`) gives its place. |
| `paw.marks.list(opts)` | The marks of the timeline, in order of time. `{ all = true }`: of every timeline. `{ kind = "sync" }`: of one kind. |
| `paw.marks.update(id, fields)` | Changes fields. `false` takes a field off. |
| `paw.marks.hold(id, on)` | Holds the mark at its time in seconds, or lets it follow the beats again. |
| `paw.marks.move(id, beat)` | Moves a mark. |
| `paw.marks.remove(id)` | Removes a mark. |
| `paw.marks.delete(spec, all)` | `:delmarks`: letters, ranges and names. |
| `paw.marks.at(beat)` | The mark at the beat, or nil. |
| `paw.marks.next(beat)`, `paw.marks.prev(beat)` | The next mark, or the one before. |
| `paw.marks.jump(which, exact)` | Goes to a mark and pushes the jump. With `exact`, also to its part. |
| `paw.marks.kinds` | A registry of the kinds that paw shows with a sign: `cue`, `sync`, `chapter`. An extension adds a kind with its sign and its description. |

A mark is the record `{ id, beat, name, letter, part, color, note, kind,
seconds, meta, timeline }`. `timeline` is `"song"` or the id of a nest.

### 5.2 `paw.regions`

`paw.regions` takes the region half of `paw.markers`: `add`, `list`,
`find`, `region`, `set`, `move`, `remove`, `tree`, `walk`, `node`,
`children`, `parent`, `depth`, `path`, `pathname`, `around` and
`render`. The names and the arguments stay, except that `add` takes a
length: `paw.regions.add(0, 16, "Intro", opts)`.

### 5.3 `paw.markers` goes

`paw.markers` goes in the same commit as its callers. paw has no
release, so no shim stays. The callers are in
`runtime/lua/paw/` (`address`, `query`, `export`, `insert`, `roll_draw`,
`harmony`, `pick/project`, `lsp/subjects`, `grep`, `scope`, `folds`,
`theme`, `midifile`, `textbuf`, `frontend/host`, `frontend/state`,
`frontend/dialogs`, `views/arrange_mouse`, `views/partlist`,
`defaults/keys`, `defaults/modal`), in `crates/paw-mcp/src/tools/mcp.lua`,
and in the extensions `interop`, `musicops`, `notation`, `projdiff` and
`sections`.

### 5.4 The ruler layer becomes `paw.extmarks`

The namespaces of the ruler move from `paw.marks` to `paw.extmarks`,
the name of the same idea in Neovim (`nvim_buf_set_extmark`).

| Old | New |
| --- | --- |
| `paw.marks.namespace`, `set`, `del`, `clear`, `get` | `paw.extmarks.namespace`, `set`, `del`, `clear`, `get` |
| `paw.marks.namespaces` (registry) | `paw.extmarks.namespaces` |
| namespace `paw.cues` | namespace `paw.marks`, glyphs `mark`, `cue`, `sync`, `chapter` |
| none | namespace `paw.key`, over `bars`, priority 45 |
| highlight `Marker` | `Mark`, and the new `MarkLetter`, `RulerKey` and `RulerKeyError` |

Reasons: two modules named `paw.marks` with two meanings would confuse
the user and an extension. `extmarks` is the word that a Neovim user
knows for marks of a namespace that only show. The name of the
namespace `paw.marks` then matches the module `paw.marks`, as
`paw.regions` matches `paw.regions`. The extension `rulerplus` and the
two how-to guides of the ruler change with it.

### 5.5 Key changes

`paw.harmony.set_key(key, at)` sets the key of the project with no
`at`, and a key change at the beat `at` otherwise.
`paw.harmony.remove_key(at)` removes the key change at a beat, and
`paw.harmony.key_changes()` lists them. The kernel keeps the list as the
project field `key_changes`, through `project_get` and `project_set`, as
it keeps `key` today.

### 5.6 Addresses, queries, pickers, MCP

- Addresses: `paw://marker/5` becomes `paw://mark/5` and
  `paw://region/5`. The list `paw://markers` becomes `paw://marks`.
- Queries: the kind `marker` becomes `mark`, with the fields `kind`,
  `note`, `letter` and `held`. `region` stays.
- Pickers: `marks` (`<Space>f'`) shows every song mark and searches the
  names and the notes. The source `markers` goes. `regions`
  (`<Space>fr`) stays.
- MCP: the project summary gives `marks`, `regions` and `key_changes`
  in place of `markers`. The tool that adds a marker adds a mark with
  its fields (no length) or a region (a length). `loop_marker` becomes
  `loop_region`, and "a marker up to the next marker" becomes "a mark up
  to the next mark". `tools/mcpscore.sh` runs on the change.
- Language servers: the project summary of `paw/lsp/subjects.tl` gives
  the three lists.

## 6. Build tickets

Tickets A, B and C go in order, and each keeps the suite green. Ticket D
is later work.

### 6.1 Ticket A: typed marks, regions and key changes in the kernel

Label `agent:builder`. Milestone m-10.

The kernel adds `Project::marks`, `Project::regions` and
`Project::key_changes`, and the same in `Nest`. The converter moves
`meta.markers` into them. `paw/markers.tl` and `paw/harmony.tl` read the
new fields, with no change of keys or of `paw.markers`.

Acceptance criteria:

1. `project.toml` and `nest.toml` save and read `marks` with each field
   of 2.2, `regions` and `key_changes`. A Rust test saves and opens a
   project with each field, also an unknown `kind` and a `meta` table.
2. `project_get` and `project_set` take the three fields, and a change
   is one undo step.
3. The kernel takes off the second use of a lowercase letter in a
   timeline, and of an uppercase letter in the project, and the open
   message names the letter. A Rust test covers both.
4. A change of the tempo map gives each mark with `seconds` its beat
   again, and a mark with no `seconds` keeps its beat. A Rust test
   covers both.
5. The converter turns a project folder, a project in one JSON file and
   a safety copy with `meta.markers` into the three fields, by the table
   of 2.8, also for each nest. A Rust test has one entry of each row and
   keeps the ids and the colors.
6. `:scope.write`, `:nest.promote`, `:nest.new` and `:export project`
   move the three lists as in 2.9. The test of `markers_over` changes to
   typed lists.
7. The harmony reading reads `key_changes`. `mk` and `:key D minor at
   17` write a key change. The tests of the harmony with key changes
   pass with no change of their keys.
8. The design of the model (`architecture/08-concepts.md`) has the
   three fields.

### 6.2 Ticket B: one kind of mark in the runtime, the keys and the ruler

Label `agent:builder`. Milestone m-10. Depends on ticket A.

`paw.marks`, `paw.regions` and `paw.extmarks` replace `paw.markers`, the
letter marks of the keymap and the old `paw.marks`. The keys change by
the table of keys, old to new.

Acceptance criteria:

1. `ma` in the arrange view and `'a` in the piano roll go to the same
   beat. A test with the real keys proves it. A second test proves that
   `` `a `` also goes to the part, and a third that `g'a` leaves the
   jump list as it was.
2. `m Enter` names the mark at the cursor, puts a new named mark where
   there is none, and shows the name of today in the prompt. `ma` on
   the beat of a named mark gives it the letter. Tests with the real
   keys prove the three cases.
3. `:mark Hit kind=sync note="door slam"` sets the fields, and a `sync`
   mark holds its seconds. `:mark kind=cue` changes one field of the
   mark at the cursor. `:k a` sets `a`.
4. `K` in the column of a mark shows each field of the mark, as in
   screen 4.4.
5. `:e paw://marks` shows the lines of 2.13. `:w` after a change of a
   name, a kind, a note and a new line applies all as one undo step.
   `<Space>re` opens the buffer at the line of the mark at the cursor.
6. `mA` in a subproject and `'A` from the song go inside the subproject,
   at the mark. A test with the real keys proves it.
7. `:delmarks Solo`, `:delmarks a-c` and `:delmarks!` act as in 3, and
   `:delmarks!` keeps the uppercase marks.
8. `'[`, `']`, `'<`, `'>`, `'^`, `'"`, `m'` and `` m` `` act as in 2.5,
   and the project file does not change when they are set.
9. `]'` `['` stop at marks only, and `` ]` `` `` [` `` also go to the
   part. The tests of `]'` as a motion (`d]'`) pass.
10. `u` after `ma` removes the mark, and the message names it.
11. `g"`, `gx` and `<Space>fm` are not mapped, and `g'` has its meaning
    of Neovim. `tests/keys_constitution.lua` passes.
12. The ruler shows `s Solo`, `a`, `◇Hit` and the key change `♮Dm` over
    the bars, as in screen 4.2. A test of the ruler at 80 columns proves
    it.
13. `paw.markers` is gone. Each caller of 5.3 uses `paw.marks` or
    `paw.regions`. The MCP server, `interop`, `musicops`, `notation`,
    `projdiff` and `sections` pass their tests.
    `tools/mcpscore.sh --changed-since main` passes.
14. The DAWproject export writes `note` as `comment`, and the import
    reads it back. The MIDI file export writes `kind=cue` as `FF 07`,
    and the import reads it back. The RPP export names the fields that
    RPP does not keep in its report. Tests of `interop` and
    `paw.midifile` prove each.
15. `paw.extmarks` replaces the old `paw.marks`, and `rulerplus` and
    its tests use it. `paw --clean --no-plugins -l tools/apidoc.lua check`
    passes.
16. The docs change: `docs/reference/markers.md` becomes
    `docs/reference/marks.md` (marks, their fields, regions, key
    changes), and `grammar.md`, `ruler.md`, `piano-roll.md`,
    `harmony.md`, `keys.md`, `key-rule.md`, `export.md`, `narrowing.md`,
    `subprojects.md`, `lists-edited-as-text.md`, `midi.md`, the two
    how-to guides of the ruler, `extensions.md`, the READMEs of
    `interop` and `rulerplus`, and the lessons of the tutor change. The
    report gives the search for `marker`, `g'`, `g"`, `gx`, `paw.cues`,
    `paw://markers` and `paw.marks.`.
17. The report lists the GIFs that show a changed key: the scene
    scripts in `docs/images/make` that use `g'` or a marker.

### 6.3 Ticket C: key changes in the files of other programs

Label `agent:worker`. Milestone m-10. Depends on ticket A.

Acceptance criteria:

1. The import of a MIDI file reads each key signature (meta event
   `FF 59`) as a key change, and the export writes each key change as
   one. A test of `paw.midifile` proves both.
2. The import and the export of RPP and DAWproject keep the key changes
   where the format has them, and the README of `interop` says which
   format keeps what.

### 6.4 Ticket D, later: marks in sound files

Label `agent:builder`. No milestone yet. Depends on ticket B.

Acceptance criteria:

1. The export of a WAV file writes a `cue ` chunk with a `labl` and a
   `note` for each mark, and an `ltxt` for each region, when the words
   of the export ask for it.
2. The import of a sound file with cue points puts a mark of
   `kind=cue` at each point, at the place of the clip.
3. The export of MP3, Ogg, Opus and FLAC writes the marks of
   `kind=chapter` as chapters of the format.
4. A frame rate of the project (an optional new field) shows the time
   of a held mark in SMPTE in `K`, `:marks` and `paw://marks`.

## 7. Questions for the owner

1. `m Enter` is the fast key to name the mark at the cursor, and it
   takes no meaning from Vim. The other choice is a capital after `m`
   with a prompt, which takes the uppercase marks of Vim away.
   Recommendation: `m Enter`.
2. A new `sync` mark holds its time in seconds by default, and every
   other mark follows the beats. The other choice is that every mark
   follows the beats until `:mark hold`. Recommendation: hold by default
   for `sync` only, because a hit point on a locked picture must not
   move when the tempo changes.
