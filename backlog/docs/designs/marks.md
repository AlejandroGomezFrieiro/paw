# Marks: one kind of named place in the song (TASK-436)

Status: design, 2026-11-29. Proposed ADR: 0058, "A mark is a place in the
song, and the project saves it". The owner accepts it.

Source: the owner's words of 2026-11-29.

```text
there's probably no need to have both marks and markers since they sort
of do the same thing. Let's unify them into neovim style marks.
```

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
stay as the drawing layer, with a new name (decision 6).

## 2. The decisions

### 2.1 One object: a mark

A mark is a named place in the song, and the project saves it. A letter
mark (`ma`) and a named mark (`:mark Solo`) are the same object. A mark
has these fields:

| Field | Meaning |
| --- | --- |
| `id` | Its own number for good. |
| `beat` | The time, in beats. A mark moves with the beats when the tempo changes. |
| `name` | A name, or none. |
| `letter` | One letter `a` to `z` or `A` to `Z`, or none. |
| `part` | The part at the cursor when the mark was set, or none. |

A mark has a name, a letter or both. `ma` on the beat of the named mark
`Solo` gives `Solo` the letter `a`, so `'a` then goes to `Solo`.
`:mark Solo` on the beat of the letter mark `a` gives it the name. One
beat of a timeline holds at most one mark, so a mark at the cursor is
always one mark.

Reasons:

- One object removes the second set of keys and the second list.
- A letter is a short name. A musician names the big places of the song
  and gives a letter to the places of the work of today.
- The project keeps both, so a mark is on the ruler, in the graphical
  window, in the MCP server and in a copy of the project.

### 2.2 Lowercase and uppercase

Neovim has local marks (lowercase, one set for each file) and file marks
(uppercase, one set for all files, and a jump opens the file). paw takes
the same rule, with the timeline in the place of the file. A timeline is
the song or one nest (a subproject).

- A lowercase mark belongs to one timeline. The song has its own `a` to
  `z`, and each nest has its own `a` to `z`.
- An uppercase mark is unique in the project. `'A` from another timeline
  goes inside the timeline of the mark first, as `'A` in Neovim opens the file
  of the mark.
- In a project with no nests, the two kinds act the same, except that
  `:delmarks!` removes only the lowercase marks. Neovim does the same.

Lowercase does not mean "this view" or "this window". The arrange view
and the piano roll show the same timeline, so `ma` in one view and `'a`
in the other go to the same beat. Today they do not.

A scope (`zn`) is a window on a part of the song, not a timeline. A jump
to a mark outside the time of the scope leaves the scope. The jump list
keeps the scope, so `Ctrl-o` returns into it.

### 2.3 `'a` and `` `a ``

In Neovim, `'a` goes to the line of the mark and `` `a `` goes to the
exact place. In paw, time is the axis of the song, so:

- `'a` goes to the beat of the mark. The cursor stays on its part, or on
  its pitch in the piano roll.
- `` `a `` goes to the beat and to the part of the mark. In the piano
  roll, `` `a `` acts as `'a`, because a mark keeps no pitch.

Reasons: the beat is what a song mark names. A jump that keeps the part
is the jump that a musician wants most, for example "the bass at the
chorus". The part of `` `a `` gives back the exact place of today's
arrange marks. A bar start in place of the exact beat gives no new
information, because most marks are on a bar start already.

After an operator, both are time motions on the part of the cursor (or
on the parts of the selection), so `d'a` deletes the clips from the
cursor up to the mark. A mark whose part is gone makes `` `a `` act as
`'a`, with the message `mark a: its part is gone`.

A mark keeps no pitch. Today's piano roll marks keep a pitch and a step,
and a song mark replaces them. The jump list and the change list keep
the exact grid place of each view, as today.

### 2.4 Automatic marks

| Mark | Place | Applies | Kept where |
| --- | --- | --- | --- |
| `'` `` ` `` | before the last jump | yes, as today | the jump list, for each view and seat, in `shada.json` |
| `.` | the last edit | yes, as today | the change list, in `shada.json` |
| `[` `]` | the start and the end of the last change or copy (`y`) | yes, new | for each timeline and seat, in `shada.json` |
| `<` `>` | the start and the end of the last visual selection | yes, new | for each timeline and seat, in `shada.json` |
| `^` | where insert mode ended last | yes, new | for each timeline and seat, in `shada.json` |
| `"` | the cursor when the project closed | yes, new | `shada.json` (it keeps the cursor today) |
| `0` to `9` | the files of earlier sessions | no | |

The automatic marks are places of the work, not places of the song, so the
project does not save them and undo does not apply to them. `m'` and
`` m` `` set the jump mark, as in Neovim. `m[`, `m]`, `m<` and `m>` set
those marks, as in Neovim. The ruler does not show the automatic marks.

### 2.5 Key changes

A key change becomes a field of the song, as the tempo changes and the
meter changes are: `key_changes`, a list of `{ beat, key }`, next to the
key of the project (`key`). It is not a mark.

Reasons:

- A key change is a property of the time of the song, the same as a
  tempo. A mark is a place to go to.
- The harmony reading reads the list, and no longer parses the names of
  marks. A rename can no longer delete a key change.
- One beat can hold a key change and a mark. Today the key marker takes
  the place of the marker.

The harmony reading does not change: the key at a beat is the last key
change at or before the beat, then the key of a region around it, then
the key of the project, then the key that paw reads from the notes. The
region field `key` stays.

The pencil's `mk` and `:key D minor at 17` write a key change. The ruler
shows a key change over the row `bars`, as it shows a tempo and a time
signature: the sign `♮` and the short name (`Dm`), namespace `paw.key`,
priority 45. `K` on the column gives the full name. A key change whose
text is not a key shows in the style `RulerKeyError`, and the harmony
reading skips it, as today.

### 2.6 The file format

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
beat = 32.0
name = "Solo"
letter = "s"
part = 12

[[marks]]
id = 4
beat = 8.0
letter = "a"

[[regions]]
id = 1
beat = 0.0
length = 32.0
name = "Intro"
```

- `project.toml` holds them, next to the tempo changes. A nest keeps its
  own three lists in `nest.toml`, in its own beats.
- The kernel checks the letters: a lowercase letter once in each
  timeline, an uppercase letter once in the project. A file with a
  letter two times keeps the first mark with the letter, and the open
  message tells which letter it took off.
- A mark and a region keep their own ids. The converter keeps the old
  ids, so `paw://mark/3` is the same object as `paw://marker/3` was.

Reasons: core data in `meta` is a debt. The kernel can check a typed
field. The nest code (`crates/paw-core/src/model/nest/standalone.rs`)
then works on types and not on JSON. `project.toml` is a text file that
a person can read and that `git diff` shows well.

### 2.7 The converter

paw keeps no backward compatibility before its first release, so a
converter that runs once on open is enough. It goes into
`crates/paw-core/src/session/folder/old_meta.rs`, which runs on each
open: the project folder, a project in one JSON file and a safety copy.

| Old entry in `meta.markers` | New |
| --- | --- |
| An entry with `length` | a region, with its `id`, `name`, `color` and `key` |
| An entry with no `length` and a name `key <text>` or `key: <text>` | a key change at its beat, with the text after `key` |
| Any other entry with no `length` | a mark with its `id` and `name`, no letter, no part |

The converter does the same for the `meta.markers` of each nest. It
removes `meta.markers`, and the next save writes only the new fields.
The converter keeps the text of a key change and does not parse it,
because the parser of keys is in Lua (`paw.harmony.parse_key`). A text
that is not a key shows in the style `RulerKeyError` (2.5).

The old Vim marks in the `shada.json` of a project are places of each
view, not places of the song. paw drops them: the version of `shada.json` goes up
by one, and paw reads the jump list and the change list of the old file
as before.

### 2.8 Nests and subprojects

- `:scope.write` (`<Space>zw`) takes the marks, the regions and the key
  changes strictly inside the time into the new subproject, as today it
  takes the markers. An uppercase mark keeps its letter.
- `:nest.promote` (`<Space>zp`) brings them back to the song, at song
  beats. A lowercase letter that the song already has goes, and the
  message tells which letter went. The mark keeps its name.
- `:nest.new` with a meter that changes the length of the section moves
  the marks, the regions and the key changes after the section, as it
  moves the markers today.
- A subproject written as a project (`:export project`) takes the marks,
  the regions and the key changes that fit in its range, as
  `markers_over` does today.
- `'A` to a mark in a subproject goes inside the subproject (the event
  `nest.enter`), as `:nest.list` does.
- `:region.move` moves the marks and the key changes inside the region
  with it, as it moves the markers inside today.

### 2.9 Undo

Each change of a mark is one undo step, also for a letter mark: `ma`,
`:mark Solo`, `:delmarks a`, `:mark.move`. The undo label names the
mark: `undo: set mark a`.

Reasons:

- Rule 6 of paw: each action is undoable. A mark is project data that
  the save writes, so it must take part in undo, or undo would give a
  project that the user never saw.
- A kernel rule "undo restores all but the letters" is a second rule of
  undo, and a mark with a name and a letter would then undo in two
  halves.
- The cost: `u` after `ma` removes the mark, and Neovim does not do that.
  `ma` also marks the project as changed. The automatic marks are not
  project data, and undo does not touch them. Question 1 asks the owner.

### 2.10 What the user sees

The ruler shows the marks on the first line of the row `regions`, as it
shows the markers today, with the top level of the regions:

- A mark with a letter shows the letter as its sign, in the style
  `MarkLetter`. Its name follows after a free cell: `s Solo`.
- A mark with a name and no letter shows `▼` and its name: `▼Drop`.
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
| `ma` | `ma` | Sets the song mark `a` in the timeline (2.2). `ma` again moves it. In a view with no time (the mixer, the device panel), paw says `marks are places in the song`. |
| `'a` | `'a` | To the beat, on the same part (2.3). |
| `` `a `` | `` `a `` | To the beat and the part. |
| `''`, ` `` `, `'.`, `` `. `` | the same | The jump list and the change list. |
| none | `'[` `']` `'<` `'>` `'^` `'"` | The automatic marks (2.4). |
| none | `m'` `` m` `` | Sets the jump mark, as in Neovim. |
| `:marks` | `:marks` | Lists every mark of the timeline: letters, names, uppercase marks of the project, automatic marks. |
| `:delmarks a b c-e`, `:delmarks!` | the same | Also names: `:delmarks Solo`. `:delmarks a` on a mark with a name takes off the letter only. |
| `g'` | `<Space>rm`, `:mark Solo` | `<Space>rm` asks for the name. |
| `<Space>rm` | `<Space>rm` | Puts a named mark at the cursor. |
| `:marker Solo` | `:mark Solo` | `:mark a` (one letter) sets the letter mark, as in Neovim. `:k a` is an alias, as in Vim. |
| `:marker.rename Bridge` | `:mark Bridge` | On the mark at the cursor, `:mark` gives the new name. |
| `:marker.move` | `ma` again, `:mark.move Solo` | `:mark.move` with no name moves the nearest mark to the cursor. |
| `:marker.goto 3`, `:marker.goto Solo` | `'a`, `:mark.goto Solo` | `:mark.goto` takes a name, a letter or an id. |
| `g"`, `:marker.list` | `:marks`, `<Space>f'` | The page, or the picker. |
| `gx` | `<Space>rx`, `:delmarks a` | `gx` is free again (in Neovim it opens the address under the cursor). |
| `<Space>rx`, `:marker.remove` | `<Space>rx`, `:delmarks` | Removes the mark at the cursor, or the one named. |
| `]'` `['` | `]'` `['` | The next mark or the one before, on the same part. Region starts are no longer stops: `]r` `[r` go to regions. |
| none | `` ]` `` `` [` `` | The next mark or the one before, with its part, as in Neovim. |
| `<Space>fm` | `<Space>f'` | One picker of the marks. `<Space>fm` is free. |
| `<Space>f'` | `<Space>f'` | Now the song marks too. |
| pencil `m'` | pencil `m'` | A named mark at the note, as today. Insert mode keys insert, so the key does not clash with `m'` of normal mode. |
| pencil `mk` | pencil `mk` | Writes a key change (2.5), not a marker. |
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
                         │▏Intro          ▼key D minor    ▼Solo   ▏Chorus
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

### 4.2 The arrange view, after `ms` on the mark `Solo`

The letter mark `a` is at bar 3. `Solo` has the letter `s`. `Drop` has
a name and no letter. The key change is over the bar numbers.

```text
 cur 9.1.00              │1       3       ♮Dm     7       9       11      13
                         │▏Intro  a                       s Solo  ▏Chorus ▼Drop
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
set mark s (Solo) at 9.1.00
```

### 4.3 `:marks`

The page lists the marks of the timeline first, then the uppercase
marks of other timelines, then the automatic marks. The columns are the
same as the columns of `:marks` in Neovim, with the bar in the place of
the line.

```text
 Marks
 mark  at        part      name
 a     3.1.00    Bass
 s     9.1.00    Lead      Solo
       13.1.00             Drop
 F     1.1.00    Drums     Fill            in the nest Fill
 '     5.1.00    Drums                     before the jump
 "     1.1.00    Drums                     when the project closed
 .     7.3.00    Bass                      the last edit
 [     7.1.00    Bass                      the start of the last change
 ]     8.1.00    Bass                      the end of the last change
 <     5.1.00                              the start of the last selection
 >     9.1.00                              the end of the last selection
 ^     7.3.00    Keys                      where insert mode ended









 q close   Enter go to the mark   'a  `a  ]'  :delmarks                 Marks
```

### 4.4 The picker `<Space>f'`

```text
 Marks  4 of 4
 > _
   a     3.1.00    Bass
 > s     9.1.00    Lead      Solo
         13.1.00             Drop
   F     1.1.00    Drums     Fill      in the nest Fill
 ──────────────────────────────────────────────────────────────────────────────
 s Solo
 at 9.1.00 on Lead, in Song › Chorus
 'a goes to the beat, `a to the beat and the part















 Enter go   Ctrl-x remove   Ctrl-r rename                                 1/4
```

### 4.5 `K` on the column of a mark and a key change

```text
Ruler  column 16
  bars     ♮ key change D minor
  regions  ▏ region Intro
Ruler  column 32
  regions  s mark s Solo (Lead)
```

## 5. The API

### 5.1 `paw.marks`: the song marks

`paw.marks` becomes the module of the song marks. It takes the mark half
of `paw.markers` and the letter marks of `paw/keymap/marks.tl`.

| Function | Effect |
| --- | --- |
| `paw.marks.set(beat, opts)` | Puts a mark, or gives the mark at the beat a name or a letter. `opts`: `name`, `letter`, `part`. Returns the mark. |
| `paw.marks.get(which)` | A mark by letter, name or id. A automatic mark (`"'"`, `"["`) gives its place. |
| `paw.marks.list(opts)` | The marks of the timeline, in order of time. `{ all = true }`: of every timeline. |
| `paw.marks.update(id, fields)` | Changes `name`, `letter` or `part`. `false` takes a field off. |
| `paw.marks.move(id, beat)` | Moves a mark. |
| `paw.marks.remove(id)` | Removes a mark. |
| `paw.marks.delete(spec, all)` | `:delmarks`: letters, ranges and names. |
| `paw.marks.at(beat)` | The mark at the beat, or nil. |
| `paw.marks.next(beat)`, `paw.marks.prev(beat)` | The next mark, or the one before. |
| `paw.marks.jump(which, exact)` | Goes to a mark and pushes the jump. With `exact`, also to its part. |

A mark is the record `{ id, beat, name, letter, part, timeline }`.
`timeline` is `"song"` or the id of a nest.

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
`theme`, `midifile`, `frontend/host`, `frontend/state`,
`frontend/dialogs`, `views/arrange_mouse`, `views/partlist`,
`defaults/keys`, `defaults/modal`), in `crates/paw-mcp/src/tools/mcp.lua`,
and in the extensions `interop`, `musicops`, `notation` and `projdiff`.

### 5.4 The ruler layer becomes `paw.extmarks`

The namespaces of the ruler move from `paw.marks` to `paw.extmarks`,
the name of the same idea in Neovim (`nvim_buf_set_extmark`).

| Old | New |
| --- | --- |
| `paw.marks.namespace`, `set`, `del`, `clear`, `get` | `paw.extmarks.namespace`, `set`, `del`, `clear`, `get` |
| `paw.marks.namespaces` (registry) | `paw.extmarks.namespaces` |
| namespace `paw.cues` | namespace `paw.marks` |
| none | namespace `paw.key`, over `bars`, priority 45 |
| highlight `Marker` | `Mark`, and the new `MarkLetter` and `RulerKey`, `RulerKeyError` |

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

### 5.6 Addresses, queries, pickers and MCP

- Addresses: `paw://marker/5` becomes `paw://mark/5` and
  `paw://region/5`.
- Queries: the kind `marker` becomes `mark`. `region` stays.
- Pickers: `marks` (`<Space>f'`) shows every song mark. The source
  `markers` goes. `regions` (`<Space>fr`) stays.
- MCP: the project summary gives `marks`, `regions` and `key_changes`
  in place of `markers`. The tool that adds a marker adds a mark (no
  length) or a region (a length), and its words change. `loop_marker`
  becomes `loop_region`, and "a marker up to the next marker" becomes
  "a mark up to the next mark". `tools/mcpscore.sh` runs on the change.
- Language servers: the project summary of `paw/lsp/subjects.tl` gives
  the three lists.

## 6. Build tickets

The three tickets go in order. Each keeps the suite green.

### 6.1 Ticket A: typed marks, regions and key changes in the kernel

Label `agent:builder`. Milestone m-10.

The kernel adds `Project::marks`, `Project::regions` and
`Project::key_changes`, and the same in `Nest`. The converter moves
`meta.markers` into them. `paw/markers.tl` and `paw/harmony.tl` read the
new fields, with no change of keys or of `paw.markers`.

Acceptance criteria:

1. `project.toml` and `nest.toml` save and read `marks`, `regions` and
   `key_changes`. A Rust test saves and opens a project with each field.
2. `project_get` and `project_set` take the three fields, and a change
   is one undo step.
3. The kernel takes off the second use of a lowercase letter in a
   timeline, and of an uppercase letter in the project, and the open
   message names the letter. A Rust test covers both.
4. The converter turns a project folder, a project in one JSON file and
   a safety copy with `meta.markers` into the three fields, by the table
   of 2.7, also for each nest. A Rust test has one entry of each row and
   keeps the ids.
5. `:scope.write`, `:nest.promote`, `:nest.new` and `:export project` move the three
   lists as in 2.8. The test of `markers_over` changes to typed lists.
6. The harmony reading reads `key_changes`. `mk` and `:key D minor at
   17` write a key change. The tests of the harmony with key changes
   pass with no change of their keys.
7. The design of the model (`architecture/08-concepts.md`) has the
   three fields.

### 6.2 Ticket B: one kind of mark in the runtime, the keys and the ruler

Label `agent:builder`. Milestone m-10. Depends on ticket A.

`paw.marks`, `paw.regions` and `paw.extmarks` replace `paw.markers`, the
letter marks of the keymap and the old `paw.marks`. The keys change by
the table of keys, old to new.

Acceptance criteria:

1. `ma` in the arrange view and `'a` in the piano roll go to the same
   beat. A test with the real keys proves it, and a second test proves
   that `` `a `` also goes to the part.
2. `ma` on the beat of a named mark gives it the letter, and
   `:mark Solo` on a letter mark gives it the name. `:k a` sets `a`.
3. `mA` in a subproject and `'A` from the song go inside the subproject, at the mark. A
   test with the real keys proves it.
4. `:delmarks Solo`, `:delmarks a-c` and `:delmarks!` act as in 3, and
   `:delmarks!` keeps the uppercase marks.
5. `'[`, `']`, `'<`, `'>`, `'^`, `'"`, `m'` and `` m` `` act as in 2.4,
   and the project file does not change when they are set.
6. `]'` `['` stop at marks only, and `` ]` `` `` [` `` also go to the
   part. The tests of `]'` as a motion (`d]'`) pass.
7. `u` after `ma` removes the mark, and the message names it.
8. `g'`, `g"`, `gx` and `<Space>fm` are not mapped.
   `tests/keys_constitution.lua` passes.
9. The ruler shows `s Solo`, `a` and `▼Drop` as in screen 4.2, and the
   key change as `♮Dm` over the bars. A test of the ruler at 80 columns
   proves it.
10. `paw.markers` is gone. Each caller of 5.3 uses `paw.marks` or
    `paw.regions`. The MCP server, `interop`, `musicops`, `notation` and
    `projdiff` pass their tests. `tools/mcpscore.sh --changed-since main`
    passes.
11. `paw.extmarks` replaces the old `paw.marks`, and `rulerplus` and
    its tests use it. `paw --clean --no-plugins -l tools/apidoc.lua check`
    passes.
12. The docs change: `docs/reference/markers.md` becomes
    `docs/reference/marks.md` (marks, regions, key changes), and
    `grammar.md`, `ruler.md`, `piano-roll.md`, `harmony.md`, `keys.md`,
    `key-rule.md`, `export.md`, `narrowing.md`, `subprojects.md`, the two how-to guides of
    the ruler, `extensions.md`, the READMEs of `interop` and `rulerplus`,
    and the lessons of the tutor change. The report gives the search for
    `marker`, `g'`, `g"`, `gx`, `paw.cues` and `paw.marks.`.
13. The report lists the GIFs that show a changed key: the scene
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

## 7. Questions for the owner

1. Undo of a letter mark. Neovim keeps marks out of undo. paw makes each
   change of a mark one undo step (2.9), so `u` after `ma` removes the
   mark, and `ma` marks the project as changed. Recommendation: keep
   undo for every mark, by rule 6.
2. `'a` goes to the beat and keeps the part, and `` `a `` also goes to
   the part of the mark (2.3). The other choice: `'a` to the bar start,
   `` `a `` to the exact beat. Recommendation: the part, because most
   marks are on a bar start already.
3. `]'` `['` stop at marks only, and `]r` `[r` go to regions. Today `]'`
   also stops at the start of a region. Recommendation: marks only, as
   in Neovim.
4. A named mark has no key in normal mode after `g'` goes: it uses
   `<Space>rm` or `:mark Solo`, and `ma` gives a letter at once.
   Recommendation: no normal mode key, so that `g'` and `m'` keep their
   meanings in Neovim.
