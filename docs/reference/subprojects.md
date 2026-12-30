# Subprojects

<!-- tags: subproject subprojects nest :nest.new <Space>za nest_part :nest.list :nest.outputs :nest.promote <Space>zp :scope.write <Space>zw <Space>zW :nest.own :nest.time :nest.meter :nest.unique kind= -->

A subproject is a section of the song with parts of its own and a
timeline of its own. The song plays it from a row of its own, its return
row, where a clip of the subproject (its block) covers the time of the
section. The commands and the Lua functions call a subproject a nest. For
entering a subproject and moving around in it, see
[Narrowing](narrowing.md#a-subproject).

## Add a subproject

| Keys or command | Effect |
| --- | --- |
| `<Space>za` | Open the command line with `:nest.new ` for you to type the name, the bars and the meter, for example `Ballad 8 6/8`. Over a selection, the command line starts with `'<,'>nest.new `. |
| `:nest.new [name] [bars] [meter]` | Add a subproject and go inside it, in one undo step. |

`:nest.new` takes its time from the first of these that applies:

1. The selection, or a range that you type (`:33,40nest.new Ballad`).
2. The number of bars that you type, from the start of the bar of the
   cursor. With a meter, the bars are bars of that meter: `8 6/8` is 8 bars
   of 3 beats.
3. The region at the cursor. The subproject then takes the name of the
   region if you type none.
4. Eight bars from the start of the bar of the cursor.

`:nest.new` then does these things:

1. It adds the subproject, named as you typed or `Subproject 1`.
2. It adds the return row below the part of the cursor, with the same
   name, and one block on it over the time of the subproject. The row goes
   where `o` puts a part. On a part of a group, the row goes into the
   group and plays into it, and the message says
   `on its own row in the group Keys`. On the last part of a group, the
   row goes after the group, outside it.
3. With a meter, it writes the meter into the tempo map of the song at the
   start of the block, and the meter that was there back at its end. The
   bar numbers of the song then count the bars of the section, so that bar
   41 comes 8 bars after bar 33. A meter change inside that time goes away.
   The subproject keeps the meter as its own.
4. When you typed the bars and the meter makes the section shorter or
   longer in beats, everything in the song after the section moves by the
   difference, so that the song keeps its bar numbers after it: the
   clips, the automation, the marks and regions, and the tempo and
   meter changes. For example, 8 bars of 6/8 at bar 33 of a song in 4/4
   are 8 beats shorter than 8 bars of 4/4, so the rest of the song moves 8
   beats earlier, and what started at bar 41 still starts at bar 41. The
   message says how far it moved: `the rest of the song moved 8 beats
   earlier`.
5. The window goes inside the subproject, with one empty part, and the
   cursor on that part at its first bar. A kind of subproject adds its
   own parts in place of the empty part.

The message says what it did, for example `added the subproject Ballad
over bars 33-40 in 6/8, on its own row; inside it now`. `u` takes the
subproject, its row and the meter changes away, and puts the rest of the
song back where it was, in one step.

`:nest.new` writes `name=`, `bars=` and `meter=` too, for example
`:nest.new name=Slow part bars=4 meter=3/4`.

Two more words change what `:nest.new` does with the time of the song:

- `meter=own`, for example `:nest.new Ballad 8 6/8 meter=own`, gives the
  subproject its meter and leaves the tempo map of the song as it is. The
  song keeps its bars over the block, so the two meters run side by side,
  and nothing after the section moves. The message ends with `(the song's
  meter stays)`. Inside the subproject, the ruler, the grid and the
  status line count its meter.
- `tempo=own` gives the subproject a tempo of its own from the start, at
  the tempo that plays where the block starts. The message ends with
  `its own tempo, 120 bpm`, with the tempo it took.
- `kind=` makes a kind of subproject that an extension defines, for
  example `:nest.new Groove 2 kind=drums.pattern`. The kind adds the
  parts and clips, and it can open a view of its own when the window goes
  inside, such as a step grid. The message names the kind, for example
  `added the subproject Groove (Drum pattern) over bars 3-4`. Without the
  extension, the subproject is a plain one: it plays, and the arrange view
  edits its parts. See
  [Kinds of subproject](extensions.md#kinds-of-subproject).

| Option | Default | Effect |
| --- | --- | --- |
| `nest_part` | `"part"` | The part that a new subproject starts with: `"part"` for a plain part, as `o` adds, or the name of a kind of part, for example `"vocal"`. |

## Time inside a subproject

A subproject follows the tempo and the meter of the song unless you give
it its own. Its bars are then the bars of the song at the place of its
block, counted from 1, so a subproject over a 6/8 section shows bars of
6/8.

- `:tempo` inside a subproject changes the tempo map of the song at the
  place in the song, and the message names the bar of the song. For
  example, `:tempo 60` at the start of the subproject at bar 33 says
  `60 bpm: the song's tempo at bar 33`, and `:tempo 180 at 9` says
  `180 bpm: the song's tempo at bar 41`. Without `at`, `:tempo` sets the
  tempo where the subproject starts.
- `:timesig`, `:tempo.ramp`, `:tempo.remove` and the bar numbers that you
  type in commands work in the bars of the subproject, and change the
  tempo map of the song at that place.
- The status line, the ruler and the playhead show the song's time at the
  place of the block, as for the cursor. The ruler counts the bars of the
  subproject from 1, with the bars of the song under them with `@`, for
  example `@9`. The status line gives the bar of the song after the bar
  of the subproject, for example `1.2 @9.2`.
- The row of regions under the bar numbers shows the regions of the song
  that the block covers, at their place in the subproject and cut at its
  edges. A region over all the bars of the subproject does not show,
  because the window bar names the subproject. A subproject over a time
  with no other region shows no row of regions. The regions belong to the song, so they show where the block
  you entered through plays.
- A region that you make, rename, move or go to inside the subproject is
  the region at that moment of the song. For example, `:region Verse` on
  a selection makes a region of the song over the music that you
  selected. `ar`, `]r`, `zfar` and `:narrow` use the same place.
- A render or an `:export` of a selection, of the loop or of a range of
  bars inside the subproject writes what the song plays during that
  stretch.
- When the playhead is outside the time of the block, the status line
  gives its place in the song with `@` before it, for example `@1.1.00`,
  because the subproject has no bar there.

See [Tempo and time signatures](tempo.md) for the commands.

### Its own tempo and meter

| Command | Effect |
| --- | --- |
| `:nest.time own` | Give the subproject at the cursor a tempo of its own, the tempo of the song over its first block. The sound doesn't change at first. One undo step. |
| `:nest.time own 90` | The same, at 90 bpm throughout. |
| `:nest.time follow` | Make the subproject follow the tempo of the song again. |
| `:nest.meter 6/8` | Give the subproject a meter of its own, and leave the tempo map of the song as it is. |
| `:nest.meter follow` | Make the subproject count the bars of the song again. |

The subproject at the cursor is the one the window is in, or else the one
of the block at the cursor.

A subproject with its own tempo keeps its seconds when the song's tempo
changes. A ritardando of the song over the block leaves its notes where
they were in time, and each block keeps its start in the song and lasts
as long as the subproject plays at its own tempo, so its length in beats
of the song follows. The devices inside the subproject get its tempo and
its bars, so a delay synced to the tempo follows the subproject. An audio
clip inside the subproject keeps its seconds too, and changes its length
only when the tempo of the subproject changes.

A block can also be inside another subproject. Its length is then in
beats of the subproject that holds it, and it follows the tempo of both.
A block inside a subproject changes its length with the tempo when that
subproject plays in one place, or has its own tempo. When the subproject
follows the song and plays in more than one place, the block keeps its
length in beats. The tempo can be different in each place, and then one
length cannot be right in all of them.

What a change of the tempo then does:

- Where the song is faster than before, the block stops earlier in its
  subproject, and the end of its sound is lost there. Where the song is
  slower, the block plays further into its subproject.
- An audio clip keeps its seconds in the first place. In a place that is
  faster than the first one, the end of its sound is lost. In a slower
  one, it plays more of its file.
- When the tempo goes back to what it was, each length and each sound is
  as it was. A length can differ if you added or removed a place of the
  subproject in between, or used `:nest.time`. To get the lengths of
  before, undo the edits with `u`.
- A place whose block is muted counts too.

A new block and a new audio clip are as long as the place that needs the
most beats, so they play to their end in each place.

Inside a subproject with its own tempo, the ruler counts its own bars at
its own tempo, and the status line still gives the bar of the song in
brackets. `:tempo` then changes the tempo of the
subproject and not the song's, and the message says so, for example
`90 bpm: the subproject's own tempo`. The status line shows `own tempo`,
and `K` on a block says `own tempo` where it otherwise says `follows the
tempo`.

When you go into such a subproject or leave it, the cursor stays at its
moment of the music, so its beat changes. For example, take a song at
120 bpm with a subproject at 60 bpm in a block at beat 16. The cursor at
beat 8 of the subproject is 8 seconds after the start of the block, and
`zw` puts it at beat 32 of the song. The playhead, the playback loop and
the punch range keep their moment in the same way.

The cursor goes to the nearest tick, and a beat has 61440 ticks. A cursor that goes in and
out again comes back to its tick, or to one beside it when a beat of the
subproject lasts longer than a beat of the song. More trips in and out
don't move it further.

The tempo lane (`zT`) shows the tempo of the subproject. A tempo change
that you make inside it goes into the tempo of the subproject at its own
beat, and the song's tempo stays as it was. You can make the change with
`:tempo.ramp`, `:tempo.remove`, `:tempo.tap` or `:tempo.move`, on the
lane with the mouse or `grt`, with a tempo flag on the ruler, or in the
curve editor of `paw://tempo`. A signature change (`:timesig`,
`:timesig.remove`, or a signature flag on the ruler) goes into the meter
of the subproject. If the subproject counted the song's meter, it gets a
meter of its own, the meter that it showed, with the change in it.

Inside a subproject that follows the song's tempo, the tempo lane shows
the song's tempo from the start of the block. A change that you make on
the lane goes into the song's tempo at the same place in the song. For
example, in 4/4 with the block at bar 5, a change at bar 3 of the
subproject is a change at bar 7 of the song. The tempo flags and the
signature flags on the ruler, and the curve editor of `paw://tempo`, work
the same way.

A subproject that follows the tempo can be inside one that has its own.
It then follows the tempo of the outer one, and so do its devices. A
change that you make inside it goes into the tempo of the outer
subproject, and the message names it, for example
`90 bpm: Ballad's tempo at bar 2`.

A subproject with its own meter and no tempo of its own counts its own
bars from the start of its block, in its meter, while the song keeps its
bars. Inside it, `:timesig`, `:timesig.remove` and the signature flags on
the ruler change its own meter, and a tempo change goes into the song's
tempo at the same place in the song.

A subproject has marks of its own. Inside it, `ma` sets a mark in its
time, the ruler shows its marks, and `'a` goes to them. A mark with an
uppercase letter is found from anywhere: `mA` inside the subproject, and
then `'A` from the song, enters the subproject at that mark (see
[Marks and regions](marks.md)).

## The return row and its blocks

The arrange view draws each block of a subproject on its return row in a
frame, `╭⧉ Bridge ──╮` on the first line and its edges down the block,
and under the name a small piano roll of the notes that the subproject
plays there. When the song plays the subproject in more places than one,
the name ends with the number of places, for example `⧉ Bridge ×2`. A
kind of subproject puts its letter after `⧉`, for example `⧉D Groove`.
The header of the return row has `⧉` before the name too, and the part
column has `▸` beside it, or `▾` while its parts show under it. The
graphical window draws the same blocks.

| Keys or command | Effect |
| --- | --- |
| `za` on a return row | Show the parts of the subproject under the row, in the time of the song, or hide them again. On one of those parts, `za` hides them and puts the cursor on the row. |
| `K` on a block | Describe the subproject in a float with `⧉` and its name on the border, for example `subproject Ballad · 6/8 · 8 bars · follows the tempo · live`, then its parts (`2 parts: Piano, Strings`), then the places where the song plays it, as song bars (`plays in 2 places: @9 (here), @97`). A kind of subproject adds its name and its own words after the name, for example `subproject Groove (Drum pattern: 16 steps)`. The last line gives the keys `znn` and `<Space>zp`. |
| `:nest.list` | Choose a subproject from a list of its blocks, with the subprojects that no block plays (`unused`), and go inside it. |
| `:nest.outputs stems` | On the return row of a subproject, give the subproject a row for each of its parts, named after the part, in a group under the return row. One undo step. |
| `:nest.outputs master` | On the return row or a stem row, go back to one return row. One undo step. |

The parts that `za` shows under a return row belong to the subproject,
and the screen marks them so that you can tell them from the parts of
the song:

- A dotted line `┆` goes down the part column beside them, and a line
  `╰┄ end of ⧉Bridge` closes them.
- They have no part number. The parts of the song keep their numbers.
- They show their clips only in the blocks of the return row, with a
  dotted edge at each side of a block, and nothing outside the blocks.
- The message names the places where the song plays the subproject, for
  example `an edit here changes both places (@9, @25)`.

The cursor finds the clips of those parts in each block, so a key
that works on the clip at the cursor, for example `~` to mute it,
changes the subproject. The window still shows the song:
`znn` on the block goes inside the subproject. The rows that `za` opens
are not part of the project, and `u` does not
close them.

The following keys work on those parts, in the block under the cursor:
`x`, `p`, `P`, and `d`, `y` or `c` with `w`, `b` or `ic`. `dd`, `yy` and
`cc` work on the whole part.

- Between two blocks, or after the last block, they change nothing, and
  the message says `no block of Bridge here`.
- When `x`, `d`, `y` or `c` works on a stretch that goes past an edge
  of the block, it stops at that edge, and the message ends with `as
  far as the block goes`. A paste is not cut at the edge.
- A part of the rows that has no block under the cursor gets nothing,
  and the message names it.

Other keys that change a stretch of time do not work on those parts
yet: for example `dl`, `de`, `yl`, `cl`, `>`, `<`, `=` and `gc`. They
change nothing, and the message says `that key does not work on a part
open in place yet`.

With stems, the return row is a group, and each stem row holds a block
that plays one part of the subproject. Each part plays through its own
devices into its stem row, and the stem rows play into the return row, so
the fader, the sends and the devices of each stem row act on one part,
and those of the return row on their sum. The master part of the
subproject does not play with stems: its devices and fader are skipped.

## One subproject in several places

A copy of a block plays the same subproject, so the song can play one
section in several places. For example, `yic` on the block at bar 9 and
`p` at bar 97 give a second block of the same subproject. An edit inside
the subproject, through either block, changes what both blocks play, and
`K` on either block says `plays in 2 places`.

| Command | Effect |
| --- | --- |
| `:nest.unique` | Make the block at the cursor a subproject of its own, a copy named `Ballad 2` that only this block plays. The other blocks keep the subproject. One undo step. |

The message names the copy and the places of the others, for example
`Ballad 2: the block at bar 97 is a subproject of its own; Ballad still
plays at bar 9`. When the window is inside the subproject through that
block, it goes inside the copy.

## Freeze a block

A frozen block plays a rendered file of what it plays into its return
row, and the devices of the subproject rest while no block plays it live.
The rules are the rules of a frozen part, in
[Frozen parts](freezing.md#frozen-blocks-of-subprojects).

| Command | Effect |
| --- | --- |
| `:freeze` on a block | Render what the block plays into its row in the background, and play the file when it is ready. On a stale block, render it again. Inside a subproject, the block is rendered at the place in the song that the window went in through. The swap to the file is one undo step. |
| `:freeze tail=4` on a block | Render 4 seconds after the end of the block (default: 2). |
| `:unfreeze` on a block | Play the subproject live again. One undo step. |

`K` on a frozen block ends its first line with `frozen` in place of
`live`, and the line after the places says if the file is up to date, for example
`frozen, stale: Ballad changed since: clips` after an edit inside the
subproject. While a frozen block is stale, the status line says
`stale: Ballad`.

You can also freeze one part inside the subproject. Its file plays while
the blocks of the subproject stay where they are, as
[Frozen parts](freezing.md#frozen-parts-inside-a-subproject) tells.

## Save a view as a subproject

| Keys or command | Effect |
| --- | --- |
| `<Space>zw`, `:scope.write [name]` | Save the view of the window as a subproject, per part. One undo step. `.` then goes to the next view beside it, as `]z` does, and saves that one too. |
| `<Space>zW`, `:scope.write! [name]` | Save the view of the window as a subproject with its own row. One undo step. |
| `:scope.write! [name] stems` | The same, with a stem row for each part when the parts played into more than one bus, so that each bus still gets its parts. |

A view is a part of the song that the window shows, for example the
region that `znar` enters (see [Narrowing](narrowing.md)). Both commands
take the clips of the view's parts in the view's time, cut at its
edges, and move them into a new subproject. The subproject takes the name
that you type, else the name of the view or of its region. A name has no
`/`, so both commands refuse a path such as `~/lib/bridge`. To write the
view as a project folder, type `:export project ~/lib/bridge/` (see
[Write a subproject or a view as a project](#write-a-subproject-or-a-view-as-a-project)).

The subproject keeps the meter of the song over that time as its own,
so the song's bars stay where they are. Inside a subproject with a meter
of its own, a view saves that meter instead: a view of a 6/8 subproject
gives a subproject in 6/8. The marks and regions inside
the time move into the subproject. A region over the whole time stays in
the song. A view with no time, such as a group over the whole song, takes
the song from its start to the end of the last clip of its parts. The
subproject then follows the meter of the song, and every mark and
region stays in the song.

The message says what moved, for example `nested 2 parts, bars 5-10, as
Bridge (6/8)` per part, or `made the subproject ⧉Bridge from Piano and
Pad, bars 9-16 (4/4)` with its own row. When marks or regions move in,
the message gives how many. `u` gives back the project as it was before.

Per part (`<Space>zw`), each part keeps its devices, fader, sends and
lanes. The subproject gets a part of the same name for each part that
had clips in the time, and each part gets a block over the time that
plays the clips of that part. The clips play through the devices of the
part, as before, so the song sounds the same to the sample. The window
stays in the view.

With its own row (`<Space>zW`), the parts go into the subproject, and a
new return row plays its mix. The routes of the song stay as they were,
and the message names each route that has to change:

- A part moves in as it is, with its devices, when nothing of it is
  outside the time and every part that plays into it moves in too. Any
  other part with clips in the time stays in the song with the rest of
  its clips, and a copy goes in, with copies of its devices and of its
  lanes over the time. So a group whose parts have clips outside the
  time stays in the song, and so does a bus that other parts of the
  song send to.
- The return row has the name of the subproject, and it plays where the
  parts played. When they played into a group, the row goes into that
  group, after its last part, so the group's devices process the
  subproject as they processed the clips. The message says so, for
  example `its row is in the group Keys, so it plays as before`.
  Otherwise the row goes at the place of the first part, above its
  group.
- When the parts played into more than one bus, the row plays into the
  master, and the message names the buses that no longer process the
  time, for example `the Drums bus and the Keys bus no longer process
  bars 9-16`. With the word `stems` (`:scope.write! Bridge stems`), the
  subproject gets a stem row for each part under its row, and each stem
  plays into the bus that its part played into, so the song sounds the
  same.
- When the view is a group whose parts all move in, the group part
  becomes the return row, with its devices, fader, sends and lanes. A
  group that moves in whole stays a group inside the subproject.
- A send to a part that stays out becomes a send of the return row at
  the same level, and the message names each one, for example `the send
  Bass → Verb (-6 dB) is now Bridge's`.
- A VCA over a part that moves in now moves the return row, and the
  message says so.
- A side-chain from a part outside the view is refused, with the route
  named: `compressor on Bass listens to Kick: take Kick in too, or use
  <Space>zw`.
- The window goes inside the subproject, at the same place.

`<Space>zp` on a subproject saved with `<Space>zW` and then `<Space>zW`
on the view that promote leaves give back the same project, with other
ids. The same holds for `<Space>zw` and then `<Space>zp`.

## Write a subproject or a view as a project

| Command | Effect |
| --- | --- |
| `:export project <folder>/` | Write what the window shows as a project folder of its own: inside a subproject, the subproject; in a view, the view; and in the song, the whole song. |

The command makes a copy, so nothing in the song changes and there is
no undo step. To write a subproject, go inside it first, for example with
`znn` on its block. The folder must be new or empty, because paw never writes
over files there. `~/` at the start of the folder is your home folder.
You can open the new project with `:e` and the folder, and it plays
without the song.

Inside a subproject, `:export project` writes the subproject as the song plays it:

- The parts of the subproject become the parts of the project, and its
  master part becomes the master, with its devices, fader and lanes.
- A subproject that follows the tempo or the meter of the song gets the
  tempo and the meter of the song over its first block. A subproject with
  its own tempo or meter keeps it.
- Its marks, regions and key become those of the project.
- The subprojects inside it stay subprojects of the new project.

In a view, `:export project` writes the view of the window:

- The project gets a copy of each part of the view, with its devices,
  and its clips and lanes in the time of the view, cut at the edges and
  moved to start at beat 0. An audio clip or a looped clip over an edge
  is refused, as for `<Space>zw`.
- The project gets the tempo and the meter of the song over that time,
  the marks and regions that fit in it, and a master part with no
  devices.
- A route to a part outside the view goes. A part that played into
  such a part plays into the master. The message names each route that
  goes, for example `the send of Bass to Verb is left out`.

The command copies the sound files that the clips play into `media/` of
the new folder, one copy for each set of equal bytes, and write their
`media.json`. A sound file that is missing stays missing, and the message
says how many. The message names the folder and what it has, for example
`wrote the subproject Ballad to ~/lib/Ballad/: 2 parts, 1 media file; the
song did not change`. In the song, the folder holds a copy of the whole
project.

## Bring a project into the song as a subproject

| Keys or command | Effect |
| --- | --- |
| `:import <folder>` | Make a project folder a subproject of the song, with a return row below the part at the cursor and one block from the bar of the cursor. The row goes where `o` puts a part, so on a part of a group it goes into the group. The subproject refers to the folder. |
| `:nest.own` | Make the subproject at the cursor, which refers to a folder, the song's own copy now. Inside a subproject, that subproject. |
| `:e <song>/nests/<name>` | Open the song and go inside its subproject `<name>`. When the song is open already, go inside the subproject. |

`:import` takes a project folder, or its `project.toml`, for example
`:import ~/lib/Ballad`, which `:export project` wrote. The subproject plays
at once, and the command with its row and block is one undo step. The
message names the folder and the number of parts, for example
`imported the subproject Ballad from ~/lib/Ballad at bar 1, on its own
row: 2 parts; it refers to the folder until you edit it`. The
subproject gets the project's parts in these ways:

- The parts of the project become the parts of the subproject, and the
  master part of the project becomes its master. The subprojects inside
  the project come with it.
- Its marks, regions and data come from the project, and so does its
  key when the key is not the song's.
- It keeps the meter of the project as its own. It plays at the tempo of
  the song, and keeps the tempo of the project for `:nest.time own`. When
  the two tempos are not the same, the message says so and gives the
  command, for example `:nest.time own 90`.
- Its length goes to the end of the bar where the last clip, mark or
  region of the project ends.

A subproject that refers to a folder has no copy in the song. paw reads
the folder again each time it opens the song, so a change in the folder
comes into the song. When the folder is not there, the song opens, the
subproject plays nothing, and a message says which folder is missing.
The linked racks that the parts of the folder use come with it, as
definitions of the song with new ids, and `u` after `:import` takes them
away with the subproject.

The first edit inside the subproject makes it the song's own copy, with
the subprojects that came with it, in the same undo step as the edit.
paw says so once, for example `the subproject Ballad is now the song's
own copy (was ~/lib/Ballad)`, and the subproject keeps the folder as its
`origin`. To move the block, to change the return row or to play the
subproject is no edit of it. `:nest.own` makes the copy at once, as one
undo step, so `u` makes the subproject refer to the folder again.
`:nest.own` on a subproject that is the song's own already gives an
error.

## Promote a subproject to a view

| Keys or command | Effect |
| --- | --- |
| `<Space>zp`, `:nest.promote` | Promote the subproject of the block at the cursor to a view. Inside a subproject, the subproject of the block that you entered it through. One undo step. |
| `:nest.promote!` | The same, and then each subproject inside it whose row holds only its block. |

Promote makes the subproject song data again, and puts a view of it where
the subproject was, so that you keep your place:

- The parts of the subproject become parts of the song, in a group
  named after the subproject, at the place of its return row. Their clips
  move to the beats where the block plays them, cut at the edges of the
  block, as the song played them.
- The devices of the parts stay on the parts, so no plugin loads again.
  The group part gets the devices of the subproject's master part first,
  then those of the return row, the sum of their faders in dB, and the
  pan, the sends, the output and the color of the return row.
- The lanes of the master part and of the return row go to the group
  part. Two volume lanes become one, with their values added in dB, and
  the message says so. For other lanes with the same target, the lane of
  the return row stays.
- The regions of the subproject come back at their beats in the song,
  inside a region named after the subproject over the block. Promote makes
  that region if there is none.
- A subproject with its own meter writes the meter into the tempo map of
  the song over the block, and the meter of the song back after it.
- A subproject with its own tempo writes its tempo into the tempo map of
  the song over the block, and the tempo of the song back after it, so the
  render stays the same. The block then lasts its beats of the
  subproject, and the song after it moves by the difference in beats. The
  message says so, for example `its own tempo, 90 bpm, in the song's map
  over bars 5-8, and 120 bpm back after it`.
- When other blocks play the subproject too, promote works on a copy that
  only this block plays, as `:nest.unique` makes. The other blocks keep
  the subproject, and the message says where it still plays, for example
  `Ballad still plays at bar 97`.
- A subproject with a key of its own, in its `meta.key` (for example
  `"D minor"`), gives that key to the region named after it, when the key
  differs from the key of the song. The region is then a key over its
  time for harmony, as a region with a `key` is, and the message says so.
- The return row, the master part and the subproject go.
- The window shows a view of the group's parts over the time of the
  region, named after the subproject, for example `Song › Ballad`. The
  view is in the picker of scopes. When the window was inside the
  subproject, it is now inside the view, at the same place.

`u` gives back the subproject as it was. The render of the song is the same
before and after.

A subproject saved per part (`<Space>zw`) promotes otherwise: the clips
of each of its parts go back to the part of the block that plays it,
cut at the edges of the blocks, and the blocks, the subproject and its
parts go. The window shows a view of those parts over the time of the
region.

Promote refuses a stem row (`:nest.outputs master` first), and a return
row that holds clips that aren't blocks.
Per part, it refuses a subproject with blocks at two places, and a part
of the subproject that has devices, lanes, or a fader or pan of its own.
