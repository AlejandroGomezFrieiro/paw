# Scopes

<!-- tags: narrowing scope narrow region subproject nest zn znn zw zW folds fold zf za zc zd zE zM zR zm zr time-folds -->

In a large project, you can narrow a window to a part of the song. The
part is a group of parts, the time of a region, some parts, or both
parts and time. The window then shows only that part, and it is the
same project, not a copy. The part is a scope, and the Lua module is
`paw.scope`. [About scopes](../explanation/about-scopes.md) explains the
model.

## Keys and commands

| Keys, command | Effect |
| --- | --- |
| `zn{motion}`, `{Visual}zn` | Enter the scope that the motion or the selection covers, in this window. `znar`: the region at the cursor. `znag`: the group. `znit`: the part. `Vjjzn`: the three parts. A visual block: those parts in that time. |
| `znn` | Enter the innermost scope at the cursor that the window does not show yet. On a clip of a subproject, the subproject. In a region, the region inside it at the cursor. Else the group of the part, else the part. |
| `<CR>` on a clip of a subproject | Enter the subproject, as `znn` does. |
| `<CR>` on another clip | Open the clip in its editor, in this window, at the time of the cursor. The clip is then the innermost scope: the header of the editor shows the path (`Song › Keys › verse`), `zw` goes up to the arrange view at the time of the editor, and `]z` `[z` go to the next clip of the part and the one before. |
| `:narrow Strings`, `:narrow Bridge` | Enter a group or a region by name. A named scope comes first, then a group, then a region of the same name. A name can be the start of the name. Of two regions with the same name, the region in the current scope comes first. A path of regions also finds one: `:narrow Chorus 2/Verse A`. Alone, `:narrow` is `znn`. |
| `zw`, `:widen` | Go up one level. |
| `zW`, `:widen!` | Go up to the whole song. |
| `]z` `[z`, `:scope.next`, `:scope.prev` | Go to the next scope beside this one, or to the one before, in the same parent. A subproject: the next clip of a subproject in time, which is the next block of the same subproject or another subproject. A region: the next region of the same parent region. A group: the next group in the same group. A part: the next part of the parent scope. A block with time: the same parts, the next stretch of the same length. `3]z` goes three on. |
| `<C-o>` `<C-i>` | Move backward and forward through the jump list. To enter, to leave and `]z` are jumps. A jump keeps the scope, so `<C-o>` returns into the scope and to the place. |
| `<Space>zz`, `<Space>fz`, `:scope.list` | Choose from a list: the levels of this window's scope (to go up to), the named scopes, the folds of this window (marked `fold`), the groups, the subprojects (marked `subproject` and `⧉` before the name) and the regions as a tree. The preview shows the path of the entry and what it holds. |
| `K` | On a closed fold, describe the fold. In a scope, with no clip under the cursor, describe the scope. The description comes first in the float of `K`, before the part under the cursor (see below). |
| `<Space>zs` `<Space>zv` `<Space>zt`, `:scope.split`, `:scope.vsplit`, `:scope.tab` | Show the scope at the cursor (or of the selection, or one by name) in a new split, vertical split or tab. The window that you were in stays as it was. |
| `<Space>zn`, `:scope.name Strings in bridge` | Name the scope of this window, so that the list and `:narrow` find it again. |
| `:set scope_rest=mute` | Set what the parts outside the scope do (see below). |

## What `K` says of a scope

`K` gives the path of the scope, then its bars, its meter and its
parts, for example:

```
Song › Bridge · bars 1-8 (song @17-24) · 6/8 · 12 parts · named
```

- The bars count from 1 at the start of the scope. The bars of the song
  follow in parentheses when they differ, each with `@`, as you type a
  bar of the song. A scope with all the time of
  the song has no bars and no meter.
- The meter is the meter at the start of the scope.
- `named` shows when you named the scope with `:scope.name`.
- On a fold, the path ends with the name of the fold, and the last word is
  `folded` or `open`, for example `Song › Strings · 3 parts · folded`.
- A last line gives the keys for it. On a fold, these are `za` to open it,
  `znn` to enter it and `zd` to delete it. In a scope, these are `zw` to go
  up one level, `zW` to go to the song and `]z` to go to the next scope.

The same words show in the message when you enter a scope.

## A scope belongs to a window

- Each arrange window keeps its own scope, as each window of Vim keeps its
  folds. A split can show the whole song beside the bridge.
- A new split starts with the scope of the window that it comes from.
- The other windows of a tab (the mixer, the devices view, the piano roll)
  show the scope of the arrange window of the tab that had the keyboard last.
- The tab has the name of the scope of its current window.
- Each arrange window shows where it is in the two left cells of its
  ruler, over the part headers. The first line is the path of its scope
  without `Song`, for example `Bridge › Strings`, or `Song` in the whole
  song. The second line is the place of the cursor, for example
  `cur 3.2 @19.2`. When the ruler has one row, both are on it. A long path
  loses its first levels: `…› Bridge › Strings`. So two splits each say
  where they are.
- The status line shows the path of the scope of the current window.
- The project keeps the scope of each window and the named scopes with its
  windows (`screen.json`). They are not in the song and not in undo.

## A scope in a scope

In a narrowed window, a new scope goes one level down. It shows only
what both scopes show. For example, `:narrow Bridge`, then `:narrow
Strings`, shows the strings in the time of the bridge. The status line
shows the path: `Bridge › Strings`. `zw` goes up one level, and
`zW` goes up to the song.

If the two scopes have no part or no time in common, paw does not go
down. The message gives the reason, for example `no part of Brass is in
Strings`.

## In a narrowed window

- It is the same project, with one undo tree. Undo in any window undoes an
  edit made in the narrowed window. Every window shows an edit at once.
- To narrow and to widen change nothing in the project. They are not undo
  steps.
- Only the parts of the scope show in these: the arrange view, the
  mixer, the devices view, the session view of the clip launcher,
  `paw://parts`, the pickers.
- The part column numbers the parts of the scope from 1.
- The part motions (`gg`, `G`, `j`) and the Ex ranges use only these
  parts. `t1` is the first part of the scope, `t*` and `%` are its
  parts, and `:g` and `:s` look only in them.
- The text objects take only what the scope shows. `ie` is the entire
  scope, and `ar` is the region on the parts of the scope, cut at the
  edges of its time. So in `Song › Bridge › Strings`, `dar` deletes only
  the clips of the strings in the region.
- The piano roll edits the clips of the parts of the scope, and it shows
  the notes of those parts behind them.
- The fold of the group or of the parts of the scope is open.
- A part that you add in the scope of a group goes into the group.
- The graphical window shows the window as the terminal does.

## A scope with time

A scope of a region, or a block with time, shows that time.

- The cursor stays in that time. `0` goes to its start, and `$`, `W` and
  `l` stop at its end.
- The arrange view starts at the bar that the scope starts in. It dims
  the rest of that bar before the start.
- The scope ends at a `┃` on the ruler and down every part, and the
  view draws nothing after it. The ruler says what is after it and the key
  that shows it, for example `end of Bridge · zw: the song`.
- The bars count from 1 at the start of the scope, from the meter map of
  the song. A region in 6/8 shows its bars in 6/8.
- The ruler has the bars of the scope, and under them the bars of the song
  with `@`, for example `@17`, when they are not the same. The status line
  and the window bar give the place of the cursor in both, the bar of the
  scope first and then the bar of the song: `Bridge 3.2 @19.2`.
- The row of regions under the bar numbers shows the regions in the time
  of the scope, cut at its edges. A region that starts before the scope
  has its name at the start of the scope. A region that covers all the
  time of the scope does not show there, because the window bar names it
  already, and the regions inside it move up a row.
- The place of the playhead in the status line is in the bars of the
  scope while the playhead is in the time of the scope. When the playhead
  is outside that time, the scope has no bar there, so the status line
  gives the place in the song with `@` before it, as you type a bar of the
  song: `@1.1.00`.
- The bars that you type are those of the scope: `3|` and `:3` go to
  bar 3 of the scope, and `:timesig 3/4 at 3` sets the signature there.
  A bar with `@` before it is a bar of the song: `@19|`, `:@19` and
  `:tempo 96 at @19` all mean bar 19 of the song.
- `%` in an Ex range is the time of the scope, so `:%quantize` snaps
  only the notes inside it.
- A clip that crosses an edge of the scope is drawn cut, with `‹` or `›`
  at the cut, and its name after the `‹`. An edit of the clip, for
  example `x`, is an edit of all of it.
- The piano roll shows the same time: `0` and `$` stop at the edges of
  the scope.
- While the window is in front, the loop is the time of the scope. The
  loop that you had returns when you widen or go to a window of the song.

`paw.opt.scopebars` sets the bar numbers, and `paw.opt.scopeloop` the
loop:

| Option | Default | Effect |
| --- | --- | --- |
| `scopebars` | `"local"` | `"local"`: the bars count from 1 at the start of the scope. `"song"`: the bars of the song. |
| `scopeloop` | `true` | Loop the time of the scope while its window is in front. |

## A subproject

A subproject has its own parts and its own timeline, and a clip of the
subproject places it in the song. The commands and the Lua functions
call a subproject a nest. You enter a subproject as you enter any other
scope, with `znn` or `<CR>` on its clip, or from `<Space>zz`.

- The song does not show the parts of a subproject. The arrange view,
  the mixer, `paw://parts`, the pickers, `t*` and `%` list the parts of
  the song only. In the subproject, they list its parts only.
- The status line and the window bar mark a subproject with `⧉`, for
  example `⧉Ballad 1.2 @9.2`. The first place is in the bars of the
  subproject, and the place after `@` is in the bars of the song, at the
  clip that you entered through. In a subproject inside a subproject, the
  place after `@` is still in the bars of the song, for example
  `⧉Bridge › ⧉Roll 1.1 @11.1`, and the ruler and the loop are at that
  place of the song too.
- The bars count from 1 at the start of the subproject, and they are the
  bars of the song at that clip: over a 6/8 section of the song, bars of
  6/8. See [Subprojects](subprojects.md) for how to
  add one, how to save a view as one, and for its tempo.
- The row of regions shows the regions of the song that the clip covers,
  at their place in the subproject, as
  [Time inside a subproject](subprojects.md#time-inside-a-subproject)
  says.
- The cursor keeps its moment in the song when you enter or leave, also
  when the subproject has
  [a tempo of its own](subprojects.md#its-own-tempo-and-meter). A cursor
  outside the time of the subproject goes to its nearest edge when you
  enter. The loop is the time of the subproject in the song.
- `]z` and `[z` go to the next clip of a subproject and to the one before.
- A part that you add in a subproject belongs to the subproject.
- The subproject plays in the song through the part that holds its
  clip, its return row. Its parts play into its master part, and its
  master plays into the return row, so the fader, pan, sends and devices
  of the return row act on the whole subproject. Two clips of one
  subproject on the row play it twice, through the same devices. A muted
  clip places no notes, and a reverb inside the subproject rings on past
  the end of a clip.
- An edit in a subproject is an edit of the project, in the one undo
  tree. The name of the undo step starts with the name of the subproject,
  for example `Ballad: add note`, so that `u` in the song undoes it and
  the undo list says where it was.
- Inside a subproject, a scope of a group, a part or a time goes one
  level down as in the song, for example `Song › ⧉Ballad › Strings`.

## The rest of the song

`paw.opt.scope_rest` sets what the parts outside the scope do while a
narrowed window is in front. No value changes the project. A scope of time
only (a region) has no parts outside it: the loop keeps the playhead in
its time.

| Value | Effect |
| --- | --- |
| `play` | Default. The rest plays, as a reference. |
| `mute` | The rest is silent, as with a solo of the scope. The parts that the sound of the scope goes through still play. The mutes and solos of the project do not change. |
| `frozen` | paw renders each piece of the rest in the background (each full group, and each part outside a group), and plays the files, so that their devices rest. `Esc` does not stop these renders. A part that you edit plays live until paw renders it again. paw releases the files when a window of the song is in front. |

## Folds

A fold draws a stretch of the song in place. A fold of parts is one row: a
group is a fold by itself, and `zf` makes a fold of any parts. A time
fold is one narrow column: every region is a fold by itself, and `zf`
makes a fold of any bars. A block fold is one cell over some parts for
some bars, and `zf` on a visual block makes one. A fold is a scope that the window shows
closed, so `znn` on a fold enters it.

| Keys, command | Effect |
| --- | --- |
| `zf{motion}`, `{Visual}zf` | Make a fold of what the motion or the selection covers, closed. `zfar`: the region at the cursor, in one column. `zfag`: the group at the cursor. `Vjjzf`: the three parts, in one row named `Fold 1` (then `Fold 2`, and so on). A selection of bars on every part: those bars, in one column. A visual block on some of the parts: one frame over those parts and bars, named by its parts and bars, for example `Piano, Pad 9-24`. |
| `za`, `:fold.toggle` | Close the fold at the cursor, or open it. On a time fold, the fold is that one. Else on a block fold, the block. Else on a part of a group, the fold is the group, and else the region at the cursor. |
| `zc`, `:fold.close` | Close the fold at the cursor. On a closed fold, close the fold around it. |
| `zm`, `:fold.more` | Close one more level of regions, the deepest open level first. |
| `zr`, `:fold.less` | Open one more level of regions. |
| `:fold.open` | Open the fold at the cursor. (`zo` is zoom out in paw.) |
| `zd`, `:fold.delete` | Delete the fold at the cursor. The parts and the clips stay, and they show as before. On a group, the group opens. On a region, the region follows its level again. |
| `zE`, `:fold.clear` | Delete every fold of the window, and open every level of regions. |
| `zM`, `:fold.closeall` | Close every group, every region and every fold of the window. |
| `zR`, `:fold.openall` | Open every group, every region and every fold of the window. |

- Folds belong to the window, as in Vim. Two windows can fold the same
  group in different ways. A new split starts with the folds of the
  window that it comes from.
- A fold changes nothing in the project, and it is not an undo step. `u`
  undoes the last edit, not a fold.
- The project keeps the folds of each window with its windows
  (`screen.json`), so they come back when you open the project.
- A closed fold of parts shows as one row with its name and the number
  of its parts, for example `Fold 1 +3`. The part column shows `▸` on
  it. The row is the first part of the fold, so the clips and the
  buttons on the row are those of that part.
- The first line of a group's row shows `━` where any part of the group
  has a clip, and stays blank where none has. A folded group lists its
  parts on its other lines, one part on each line, with the part's
  name and the notes of its clips in one line. When the parts don't fit,
  the last line says how many more there are, for example `+3 more`.
- `znn` on a closed fold enters it, and the window then shows its parts.
  `zw` returns to the fold, closed as it was.
- The cursor never stays on a part that is folded away. It goes to the
  row of the fold.
- The graphical window shows the same folds as the terminal.

### Time folds

A closed region shows as one narrow column on the ruler and down the
parts, with its name and its number of bars, for example `Bridge ▸ 8`.

- The bars after the fold move left. The song does not change: it plays
  through the fold, and a render with the fold is the same as one
  without it.
- The motions take the fold as one step, as `j` and `k` take a folded
  group. From the bar before it, `l` goes onto the column, and `l` again
  goes past it. On the column, the status line shows its name.
- A clip that crosses the fold is drawn in two pieces, cut at its edges.
- The playhead waits on the column while the song plays through the
  fold, and then goes on after it.
- A click on the column goes to the start of the fold. A click after it
  goes to the beat that is drawn there.
- In the lane of regions, a closed region has `▸`, and the regions and
  marks inside it are folded away with it (see
  [Marks and regions](marks.md#the-lane-of-regions)).
- The regions fold by level, as lines do in Vim with `'foldlevel'`. Each
  window keeps its level. `zm` closes the deepest level of regions that
  is open, and `zr` opens the level again. For example, when `Chorus 2`
  holds `Verse A` and `Verse B`, `zm` closes the two verses, and a
  second `zm` closes `Chorus 2`. `za` and `zc` on a region change it
  alone, until the next `zm` or `zr`.

### Block folds

A visual block over some of the parts, then `zf`, makes a block fold.
The block shows as a frame over the rows of its parts and over its
bars. The top edge has `▸`, the name, the number of bars and the parts,
and each part has a line of `━` where it has clips. The bottom edge
shows the keys `za` and `znn` when the block holds more than one part
and is wide enough for them.

```
 5 │█ Piano        MSRI │▏Piano                          ╭▸ Piano, Pad 9-24 · 16 bars ──────────────
   │█in ─────────── 0.0 │▄▄  ▄▄  ▄▄  ▄▄  ▄▄  ▄▄  ▄▄  ▄▄  │━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
   │█   C        → Keys │                                │
 6 ╰▌ Pad          MSRI │▏Pad                            │━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
    ▌in ─────────── 0.0 │▄▄  ▄▄  ▄▄  ▄▄  ▄▄  ▄▄  ▄▄  ▄▄  │
    ▌   C        → Keys │                                ╰─ za opens · znn enters ───────────────────
```

- The name of a new block gives its parts and its bars, for example
  `Piano, Pad 9-24`. With more than three parts, the name has the first
  part and how many more, for example `Kick +4 1-8`. A second block with
  the same name gets a number after it. A block with a name of its own,
  from `paw.folds.make`, shows its parts on the top edge too.
- Where the frame is too narrow for all of it, the parts go first, then
  the number of bars. The name stays.
- The other parts show that time as usual, and the bars do not move.
- The song does not change. A render with the block is the same as one
  without it.
- The cursor takes a closed block as one row and one step, as a closed
  fold is one line in Vim. From the row above it, `j` goes onto the
  block, and `j` again goes to the row below it. From the bar before
  it, `l` goes onto the block, and `l` again goes to the bar after it.
  `k` and `h` do the same the other way. On an open block, the keys move
  through its rows and bars one at a time.
- `l` or `h` onto a closed block puts the cursor on the first bar of the
  block, and the following `j` and `k` keep that bar. `j` and `k` onto
  the block keep the time that the cursor had, so `j` again goes on at
  that time in the row below.
- `za` opens the block and closes it again, and `zd` deletes it. The
  clips under it then show as before.
- `znn` on a closed block enters it, and the window shows those parts
  in those bars. `zw` returns to the block, closed as it was.
- The scene of the arrange view carries the frame and its text, so the
  graphical window gets the same frame as the terminal.

## Lua

A scope is a table. `kind` is `"group"`, `"part"`, `"parts"`,
`"region"`, `"range"` or `"nest"`. `id` is the group, part, region or
subproject. `parts` is a list of part ids, and `from` and `to` are
beats. For a subproject, `clip` is the clip that the window entered
through. `name` is its name, and `parent` is the scope that it is in, or
nil.

paw keeps the scope of each window of each seat, as a list of levels
from the song inwards. `paw.scope.current(win)` gives the innermost
level as a table, and `paw.scope.levels(win)` gives the list.

| Function | Result |
| --- | --- |
| `paw.scope.narrow(which)` | Narrow the current window to a group or a region, by its id, its part or its name. |
| `paw.scope.enter(scope, win)` | Narrow a window (the current one by default) to a scope, for example `{ kind = "range", parts = { 3, 4 }, from = 64, to = 96 }`. |
| `paw.scope.widen(top, win)` | Go up one level, or with `top` up to the song. |
| `paw.scope.next(n)` | Go to the scope `n` places beside the current one. |
| `paw.scope.open(how, scope)` | Show a scope in a new `"split"`, `"vsplit"` or `"tab"`. |
| `paw.scope.name(name)` | Name the scope of the current window. |
| `paw.scope.current(win)` | The scope of a window, or nil. Without a window: of the window that paw draws, else of the current window. |
| `paw.scope.group()` | The innermost group of the current scope, or nil. |
| `paw.scope.children()` | The scopes one level inside the current scope: for a region, the regions inside it, and for a group, its members. |
| `paw.scope.parts()` | The parts that the current scope shows. In the song, the parts of the song without those of the subprojects. |
| `paw.scope.nest()` | The innermost subproject of the current scope, or nil in the song. |
| `paw.scope.of_clip(id)` | The scope of the subproject that a clip places, or nil. |
| `paw.scope.song_beat(beat)` | The beat of the song for a beat that the current scope shows. In a subproject, the beat at the clip that the window entered through, by the tempo of the song and of the subproject. |
| `paw.scope.local_beat(beat)` | The beat that the current scope shows at a beat of the song. |
| `paw.scope.span()` | The time that the current scope shows, `from, to` in beats, or nil for all of it. |
| `paw.scope.contains(part)` | True if the current scope shows the part. |
| `paw.scope.breadcrumb()` | The path, for example `Song › Bridge › Strings`. |
| `paw.scope.song_bar(n)` | The bar of the song for bar `n` of the scope. |

A fold is a table like a scope, with `closed`. The kernel keeps the
folds of each window and its level of regions, which is nil when every
level is open. `paw.folds` has the functions of the keys:
`paw.folds.make(scope)` (`zf`), `toggle()` (`za`), `close()` (`zc`),
`open()`, `delete()` (`zd`), `clear()` (`zE`), `all(true)` (`zM`) or
`all(false)` (`zR`), and `level(-1)` (`zm`) or `level(1)` (`zr`).
`paw.folds.list(win)` gives a copy of the folds of a window, and
`paw.folds.at(part)` the fold at a part. `paw.folds.time_spans()` gives
the closed time folds of a window, with the columns that each one takes.
`paw.axis.new(scroll, zoom, paw.folds.time_spans())` gives the time axis of
a view with them, and its `x_of(beat)` gives the column of a beat.

`paw.api.part_list()` gives the parts of the song. `paw.api.part_list({ nest = id })`
gives the parts of a subproject, and `paw.api.part_list({ all = true })`
gives every part.

`paw.api.engine_audible(ids)` and `paw.api.engine_hold(part, file)` give
`mute` and `frozen` (see
[The audio engine](engine.md#scripts-and-the-engine)).
