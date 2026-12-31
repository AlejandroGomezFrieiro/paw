# Marks and regions

<!-- tags: marks regions -->

A mark is a place in the song. A region is a named time range. They are
in the lane of regions, under the bar numbers of the ruler, and the
graphical window shows the same rows. They move with the beats when the
tempo changes, and the project saves them. The modules are `paw.marks`
and `paw.regions`.

## Marks

A mark has a beat and these fields, each one optional:

| Field | What it holds |
| --- | --- |
| letter | One of `a` to `z` or `A` to `Z`. `ma` sets it, and `'a` goes there. One mark has a letter at a time. |
| name | A name, such as `Solo`. `m Enter` sets it. |
| part | The part where the mark was set. `` `a `` goes to it. |
| note | A line of text, such as `double the fill on the second pass`. |
| kind | `cue` (a take starts or a hit goes here), `sync` (a sync point on a picture) or `chapter`. |
| hold | A time in seconds. A held mark stays on its second when the tempo changes. A new `sync` mark holds its time. With a frame rate, paw shows it as timecode. |
| color | A color, `#rrggbb`. |

A mark with a lowercase letter, or with no letter, belongs to the
timeline that the window shows: the song, or the subproject that you're
in. A mark with an uppercase letter is found from any timeline, so `'A`
in the song enters the subproject of mark `A`.

A held mark of a subproject counts its seconds from the start of the
subproject, in the tempo of the subproject where its first block plays it.
When you change the tempo of the subproject (`:nest.time own 90`), or the
tempo of the song where a subproject follows it, a held mark stays on its
second and a mark that isn't held stays on its beat.

A project can have a frame rate, the frames per second of the picture that
the song goes with. `:framerate 25` sets it, `:framerate` shows it and
`:framerate none` takes it off. With a frame rate, `K`, `:marks` and
`paw://marks` show the time of a held mark as SMPTE timecode,
`hh:mm:ss:ff`, such as `00:00:22:12` for 22.5 seconds at 25 frames per
second: a time between two frames shows the frame that it's in. A rate
that isn't whole, such as 29.97, counts its frames without drop frames.
In Lua, `paw.project.frame_rate` is the rate, and `paw.time.smpte(22.5)`
gives the timecode of a time in seconds.

The automatic marks are places that paw keeps for you. They aren't in
the project: paw keeps them with the history of the session, in the
file `shada.json`.

| Mark | Where |
| --- | --- |
| `''` | Where the cursor was before the last jump. `m'` and `` m` `` set it. |
| `'[` `']` | The start and the end of the last change. `m[` and `m]` set them. |
| `'<` `'>` | The start and the end of the last selection. `m<` and `m>` set them. |
| `'^` | Where insert mode ended. |
| `'"` | Where the cursor was when the project closed. |
| `'.` | The last edit. |

## Keys of marks

The keys of marks work in each view with time: the arrange view, the
editors of a clip and the curve editor. A mark set in one view is at the
same beat of the song in the others.

| Keys | Effect |
| --- | --- |
| `ma` | Put mark `a` at the cursor, or give the mark there the letter `a`. One undo step. |
| `m Enter`, `<Space>rm` | Name the mark at the cursor. With no mark there, put a new mark with the name. The prompt shows the name of today. |
| `'a` | Go to the beat of mark `a`, on the same part. |
| `` `a `` | Go to the beat and the part of mark `a`. |
| `g'a` `` g`a `` | The same, and the jump list stays as it is. |
| `]'` `['` | Go to the next mark, or the one before. Regions don't stop them. They are motions, for example `d]'`. |
| `` ]` `` `` [` `` | The same, and go to the part of the mark. |
| `K` | In the column of a mark, show each of its fields. |
| `<Space>re` | Open `paw://marks` on the line of the mark at the cursor. |
| `<Space>rx` | Remove the mark at the cursor. |
| `<Space>f'` | Find a mark in a picker, in the song or in a subproject. |

## Commands of marks

| Command | Effect |
| --- | --- |
| `:mark Solo`, `:k a` | Put a mark at the cursor, or change the mark there: a name or a letter. |
| `:mark Hit kind=sync note="door slam"` | Set fields with the name. `kind=`, `note=`, `color=`, `hold=yes` and `letter=` alone change one field of the mark at the cursor. `none` takes a field off. |
| `:mark.goto Solo` | Go to a mark by its name, letter or id. |
| `:mark.move Solo` | Move a mark to the cursor: the one named, or the nearest. |
| `:mark.name` | Name the mark at the cursor, as `m Enter` does. |
| `:mark.remove`, `:mark.remove Solo` | Remove the mark at the cursor, or the one named. |
| `:marks` | List the marks of the timeline, the uppercase marks of the other timelines, and the automatic marks. When a mark holds a time, the column `held` shows it. |
| `:framerate 25`, `:framerate none` | Set the frame rate of the project, or take it off. With no number, show it. One undo step. |
| `:delmarks a b c-e Solo`, `:delm` | Remove the marks of these letters, ranges and names. |
| `:delmarks!` | Remove each mark with a lowercase letter. The uppercase marks stay. |

## Regions inside regions

A region inside the time of another region is its child. For example,
`Chorus 2` from bar 5 to bar 12 holds `Verse A` (bars 5 to 8) and
`Verse B` (bars 9 to 12). paw saves no link: the times make the tree, and
the project files don't change.

- The parent of a region is the smallest region that holds its time.
- Of two regions with the same time, the region made first holds the other.
- Two regions that overlap and don't nest are siblings. Where both are,
  `ar` takes the one that starts later.
- Regions with no region inside them are a tree of one level.
- `paw.regions` and the commands of regions work on the regions of the
  song. Inside a subproject, the ruler shows the regions of the song that
  its block covers, and the commands and keys use the region at the same
  moment of the song. `paw.regions.at_cursor()` gives the region at the
  cursor, and `paw.regions.window_span(region)` gives where a region
  starts and ends in the beats that the window counts.

## The lane of regions

The lane of regions has a row for each level of regions. A region is on
the row under the region around it, as a part is under its group. The
marks are on the first row.

- `paw.opt.regionlevels` (default 3) sets the number of rows. A deeper
  region is on the last row, with `+` before its name.
- `▾` comes before the name of a region with regions inside it. `▏` comes
  before the name of a region with no region inside it.
- A mark with a letter shows its letter, then its name: `s Solo`. A mark
  with no letter shows a sign of its kind before its name: `▼` a mark,
  `◆` a cue, `◇` a sync point, `§` a chapter.
- `▸` comes before the name of a region that is folded into one column
  (see [Time folds](narrowing.md#time-folds)). The regions and marks
  inside it don't show.
- The styles are `RulerRegion1` (the top level), `RulerRegion2` (the
  second level), `RulerRegionDeep` (the third level and deeper), `Mark`
  and `MarkLetter`.
- A click on a row takes the region of that row.

The lane is the row `regions` of the ruler, and the regions and the
marks are the namespaces of ruler marks `paw.regions` and `paw.marks`
(see [The ruler](ruler.md)). An extension changes their glyphs and styles:

```lua
paw.ruler.set("paw.regions", { styles = { level1 = "Title" }, glyphs = { open = "-", closed = "+" } })
```

## Key changes

A key change is not a mark. The project keeps the key changes in a list
of their own, and the harmony reading uses each one from its beat (see
[Harmony](harmony.md)). The ruler shows each one over the bars, with
`♮` before the key, such as `♮Dm`. The pencil's `mk` writes one, and so
does `:key D minor at 17`, at bar 17. A region can have a `key` field, as
in `paw.regions.add(32, 16, "Verse", { key = "E minor" })`, and
`paw.regions.set(id, { key = "A minor" })` changes it. The region's key
holds over its time.

## Keys and commands of regions

| Keys, command | Effect |
| --- | --- |
| `<Space>rn`, `:region Verse` | Make a region over the selection, or over the loop. `<Space>rn` asks for its name. |
| `:5,8region Verse` | Make a region over bars 5 to 8. |
| `]r` `[r`, `:region.next` `:region.prev` | Go to the next region at the level of the innermost region at the cursor, or to the one before. At the top level when the cursor is in no region. The keys are motions. |
| `:region.goto Chorus 2/Verse A` | Go to a region by number, name or path. |
| `:region.rename Bridge` | Rename the region at the cursor. |
| `:region.move Chorus 2 +8` | Move a region 8 bars later (`-2`: 2 bars earlier) with the regions, marks and key changes inside it, in one undo step. With no bars, move it to the cursor. With no name, move the region that the cursor is in. |
| `:region.move! Chorus 2 +8` | Move the region alone. |
| `gX` `<Space>rX`, `:region.remove` | Remove the region that the cursor is in, or the one named: `:region.remove Verse`. Its clips and the marks stay. The regions inside it move up one level. |
| `:region.remove! Chorus 2` | Remove the region and the regions inside it. The clips and the marks stay. |
| `dir` | Delete the clips in the innermost region that the cursor is in, on this part. The region stays. |
| `dar` | Delete the clips in the innermost region that the cursor is in, on every part. The region stays. |
| `d2ar` | Delete the clips in the region around that region (its parent). `3ar` is the next level out. |
| `<Space>rl`, `:region.loop Verse` | Set the playback loop to the region that the cursor is in, or to the one named, and turn looping on. |
| `<Space>er`, `:export regions` | Export each region to a file of its own in `renders/regions`: `01 Intro.wav`, and the next files. A region inside another region has the path in its name: `02 Chorus 2 - Verse A.wav`. `level=1` exports only the top level, `level=2` only the second level, and `level=leaves` the regions with no region inside (see [Export](export.md#regions)). |
| `<Space>fr` | Find a region in a picker. The picker shows the regions as a tree, and its preview shows the path. |

A region is also a time for `:export`: `:export in=Verse out.wav`
(see [Export](export.md)). When two regions have the same name, give the
path: `in=Chorus 2/Verse A`.

## The marks as text

`:e paw://marks` (or `<Space>re`) lists the marks of the timeline and
the regions of the song, one on each line, in the order of time. It
follows the rules of the [lists edited as text](lists-edited-as-text.md):
`:w` shows the plan and applies each change as one undo step.

```text
3.1  'a
7.1  Solo  's  part Lead  note "double the fill on the second pass"
9.1  Chorus  to 13.1  color #9ece6a
12.1  Hit  kind sync  hold 0:22.000
```

The first cell is the place, then the name. A line with `to` is a region.
The other cells start with their word: `'a` the letter, `part`, `note`,
`kind`, `hold` (a time, or `hold` alone for the time of today) and
`color`. With a frame rate, `hold` shows a timecode, such as
`hold 00:00:22:12`, and you can type one there. A `hold` that you don't
change keeps its exact time when `:w` changes another cell of the line.

## Graphical window and the mouse

| Gesture | Effect |
| --- | --- |
| Right click on the timeline | Put a mark there, or make a region over the selection or the loop. |
| Click a mark | Go to it. |
| Double click a mark | Name it. |
| Drag a mark | Move it. A region takes the regions, marks and key changes inside it. |
| The menu of a mark or region | Rename or remove it. Loop a region. |

## Lua

| Function | Effect |
| --- | --- |
| `paw.marks.add(16, { name = "Chorus" })` | Add a mark at beat 16, also where a mark is already. |
| `paw.marks.add_all({ { beat = 16, fields = { kind = "cue" } } })` | Add many marks as `add` does, in one change of the project. |
| `paw.marks.add_span(16, 32, { name = "Solo" })` | Add two marks that are the ends of a span. The field `pair` of each one is the id of the other. |
| `paw.marks.set(16, { letter = "a" })` | Put a mark at beat 16, or change the mark there. |
| `paw.marks.get("a")`, `paw.marks.get("Chorus")`, `paw.marks.get(id)` | A mark by its letter, its name or its id. |
| `paw.marks.list()` | The marks of the timeline of the window, in the order of time. `{ all = true }` gives the marks of each timeline. `{ kind = "cue" }` gives the marks of one kind, and `{ owned = true }` also those that extensions keep. |
| `paw.marks.at(beat)`, `paw.marks.next(beat)`, `paw.marks.prev(beat)` | The mark at a beat, the next one, the one before. |
| `paw.marks.update(id, { kind = "cue", note = false })` | Change fields of a mark. `false` takes a field off. |
| `paw.marks.move(id, beat)`, `paw.marks.remove(id)` | Move or remove a mark. |
| `paw.marks.shift(16, 32, 8)` | Move the marks from beat 16 to beat 32 by 8 beats. |
| `paw.marks.delete("a-c Solo")` | Remove marks as `:delmarks` does. |
| `paw.marks.label(m)` | What a message calls a mark: `s Solo`. |
| `paw.marks.held_text(seconds)` | The text of a held time: `00:00:22:12` with a frame rate, else `0:22.500`. |
| `paw.marks.kinds:put("take", { sign = "●", desc = "a take" })` | Add a kind of mark with a sign of its own. With `owner = "notation"`, the marks of the kind belong to that extension (see [Marks of an extension](#marks-of-an-extension)). |
| `paw.regions.add(0, 16, "Intro")` | Add a region of 16 beats from beat 0. |
| `paw.regions.list()`, `paw.regions.find("Chorus 2/Verse A")` | All regions, or one by name, number or path. |
| `paw.regions.set(id, { beat = 24, length = 8 })` | Change a region. |
| `paw.regions.remove(id)` | Remove a region. `paw.regions.remove(id, true)` also removes the regions inside it. |
| `paw.regions.move(id, beat)` | Move a region with the regions, marks and key changes inside it. `paw.regions.move(id, beat, true)` moves it alone. |
| `paw.regions.around(beat)` | The innermost region at a beat. |
| `paw.regions.tree()` | The regions at the top level, each a node with `region`, `depth`, `place`, `parent` and `children`. |
| `paw.regions.walk()` | Each node, in the order of the tree. |
| `paw.regions.parent(id)`, `paw.regions.children(id)`, `paw.regions.depth(id)` | The region around a region, the regions one level inside it, its level (1 at the top). |
| `paw.regions.path(beat)` | The regions around a beat, the outermost first. |
| `paw.regions.pathname(region)` | The names from the top: `Chorus 2/Verse A`. |

### Spans

An edit of time keeps the two marks of a span together. When bars go, as
with `:3d!`, an end in those bars goes to the place of the cut. A span that has
all its time in those bars goes. A subproject takes a span only
when both ends are inside its time, and `:region.move` moves it only when both
ends are inside the region. You can move one end, but not past the other
one. When you remove one of the marks, the other one goes too.

### Marks of an extension

An extension can keep its data in marks, because the marks move with the bars
of the song. The kind of such a mark has an `owner`. Your keys and commands for
marks don't change it or stop at it. The ruler, the lists of marks and the MIDI
files don't show it, but a WAV with `marks=true` has a cue point for it.
`paw.marks.list({ kind = "score" })` gives the marks of the kind `score`, and
`paw.marks.get(id)` gives one of them.
