# Takes

<!-- tags: takes take-lanes comping -->

A clip can hold several versions of what it plays, and the version that
plays is the active take. Recording round the loop makes takes, and so
does recording audio again over an audio clip (see
[Recording](recording.md#rules)). `:take.new` makes a take by hand. For the
steps, see
[How to record takes over a loop and comp them](../how-to/record-takes-and-comp.md).

## The take mark

A clip with takes shows a mark after its name, for example
`take 1 ‹2/3›`. The first number is the take that plays, and the second
number is how many takes the clip has. When the clip is too short for the
name and the mark, the mark gives only the take that plays, after the first
letters of the name, for example `tak…‹2›`, so `]t` and `[t` show a change
on the clip. When the clip has room for fewer than four letters of the name
and that mark, it shows only the name. The graphical window shows the same
text.

## Keys and commands

| Keys, command | Effect |
| --- | --- |
| `]t` `[t`, `:take next`, `:take prev` | Make the next take of the clip active, or the take before. |
| `:take 2` | Play the second take. |
| `:take.list` | Select a take from a list. |
| `:take.new` | Keep what the clip plays as a take, and continue in a copy of it. |
| `:take.remove`, `:take.remove 1` | Delete the active take, or take 1. |
| `:take.keep` | Delete all the takes but the active take. |
| `:take.explode` | Put each other take as a clip on a new part of its own. |
| `za` on a clip with takes, `zt`, `:take.lanes` | Show the takes of the part as lanes below its clips, or hide them. `za` on a take lane hides them. In a fold or a region, `za` folds that, as before. |
| `}` `{` on a take lane | Make the next take of the clip under the cursor active, or the take before. |
| `\c` on a take lane, `:take.comp` | Play the take of the lane over the selection, or in the piece under the cursor. |
| `K` | On a clip with takes, tell the take that plays, its seed, and the pieces of the comp. |

## Takes in a selection

In visual mode, `]t` `[t`, `:take next`, `:take prev`, `:take 2`, `:take.list`, `:take.remove` and `:take.keep` act on each clip with takes that the selection reaches, and skip the clips without takes. The selection can be made with `v`, `V` or `Ctrl-v`, can span several parts, and can start on a take lane. Visual mode ends after the command, and one `u` undoes the whole action. The message counts the clips, for example `kept the playing take of 5 clips`.

- `:take 2` and `:take.list` give the take number to each clip. A clip that has no such take keeps its take, and the message counts these clips.
- With a selection from `v` or `Ctrl-v`, `:take 2` comps take 2 over the selected stretch on each part of the selection, as it does on one part.

In the piano roll, `]t` `[t`, `\t` and `\c` change and comp the takes of the clip that it edits (see [Takes and comps](piano-roll.md#takes-and-comps)).

In the graphical window, the menu of a clip has a Takes entry with the actions in the table above.

## Comp

To comp is to select the best part of each take.

- Cut the clip where the choice changes (`S`), and select a take for each
  piece.
- Each piece keeps all the takes, aligned, so you can move a cut and change
  a choice later.
- A trim or a slip of the start moves all the takes by the same amount.
- With a time selection, `:take 2` cuts at its ends and plays the second
  take there. On a take lane, `\c` does the same with the take of the lane.
- A MIDI note that goes across the edge between two pieces of the comp
  stays whole, from the take where it starts. The piece plays the note to
  its end, past the edge, and the next piece does not play a note of its
  take that starts before the edge.
- The note plays on only while the pieces of the comp touch, end to
  start. It stops at the end of the last piece that touches, at a gap, and
  at the outer ends of the comp, as in any clip. So after you trim, move or
  delete a piece, the note stops where the pieces stop touching.
- A copy of a piece, with paste or a duplicate, is not part of the comp,
  so a note does not play on into the copy.
- MIDI export, the score of a part, and the REAPER and DAWproject exports
  play the notes in the same way. REAPER and DAWproject keep the full note,
  but they stop it at the end of its clip, so the export lists each such
  note.
- A piece has the name of the take that it plays. A recording round the
  loop is `take 1`, and its takes are `take 1.1`, `take 1.2` and so on, so a
  piece that plays the second take is `take 1.2`. A name that you gave the
  clip stays, also when pieces join and one of them has the name of its take.

## Derived takes

A derived take is a take that a producer made from other clips, for
example a sung line that a singing program made from the notes and lyrics
of a part. Its entry in the takes of the clip keeps its provenance: the
producer and its version, the values that it got, the clips that it read,
a hash of what those clips held then, and a seed. The project plays the
take that it kept, also when the producer isn't there.

- paw refuses each edit of what a derived take holds, from a key, a
  command, a script or a linked clip, and the message says what you can
  do instead. To change the take, edit the clips that the producer read
  and derive it again, or use `:lane.render`, which makes a source take
  from it that you can edit, or `:lane.detach`, which cuts its provenance
  (see [Derived lanes](#derived-lanes)). `u` takes a derive away. A move
  of the clip, its length, a choice of another take and a new take are
  allowed.
- A source take that `:lane.render` made keeps the provenance of the
  derived take as `rendered`, so you can see where its notes came from.
  It is not stale and not fresh, because nothing derives it again.
- A derived take is fresh, stale or absent. It's stale when a clip that
  the producer read changed or is gone, and absent when no producer of its
  kind is defined. paw works this out each time and doesn't save it, so
  `u` on an edit of the source makes the take fresh again.
- Opening a project never runs a producer. A stale take plays what it
  kept.
- paw doesn't open a project from an older paw whose takes have a
  `recipe`, and its message names the file and the clip.

A producer is defined with `paw.producers.define(kind, spec)`. The spec
gives `tier` (`live`, `kernel` or `bake`), `version` (1 when not given),
`ports`, `span`, `run` for tier kernel, `job` for tier bake, `controls`,
`meta` and `head`. A spec with a wrong field is refused with a message
that names the field.

`controls` is a list of the values that the producer reads on each note,
and the piano roll shows them (see
[Lyrics and a singer](piano-roll.md#lyrics-and-a-singer)). A note keeps
them in its `meta`, under the key `meta` of the spec, which is the name
of the producer when not given. Each control has a `key`, a `kind`, and
the fields of its kind:

| Kind | Fields |
| --- | --- |
| `curve` | `move`, the type of the moves of the note that keep it (`bend`, `pressure`, or `cc` with `number`), `unit` and `range`. |
| `value` | `range`, `step` (1 when not given), `default` and `unit`. |
| `record` | `fields`, the values by name with their units, and `toggle`, the name of its switch. |
| `choice` | `choices(part)`, which gives the names that a note can choose, for example the languages. A typed text that isn't a whole name means the names that `find(part, text)` gives, when the control has it, and else the names that hold the text in any case. It must mean one name. |
| `param` | `param`, the name of a parameter of a device of the part. The note line shows its value where the note starts, and the piano roll shows its lane under the notes. |
| `phonemes` | `split(lyric)`, which gives the phonemes of a lyric, each `{ phoneme = "k", tick = -5120 }`, with its start in ticks of `paw.timegrid` (61440 to a beat) from the start of the note. `of(note, clip)`, when it's given, gives the phonemes of the note in the context of its phrase, and `true` while they aren't ready. `short(name, note, clip)`, when it's given, is the name that the editors show for a phoneme, and `full(typed, note, clip)` is the name of a typed phoneme. |

`label` names a control in the roll, and is its `key` when not given.

```lua
controls = {
  { key = "pitch", kind = "curve", move = "bend", unit = "cents", range = { -1200, 1200 } },
  { key = "phonemes", kind = "phonemes", split = split },
  { key = "vib", kind = "record", fields = { depth = "c", rate = "Hz" }, toggle = "on" },
  { key = "gender", kind = "value", range = { -100, 100 }, step = 5 },
}
```

`paw.takes.derive(clip, producer, params, opts)` runs a producer of tier
kernel on the clips of `opts.from`, with `opts.seed`, and gives the clip
the result as a new take named `opts.name`, which plays. The job runs in
small steps between keys: each `run:step(ms)` counts `ms` milliseconds
of work, and at least 1. The jobs share 50 of them in each turn of paw,
and a longer job goes on in the next turn. The new take is one undo
step.

## Derived lanes

A derived lane is a clip lane of a part that a producer feeds. The part
graph of the part holds the producer as a node, the wires from the lanes
that it reads, and a store wire into the lane that keeps its result
(`:e paw://part/<name>/devices`, see
[Project files](project-files.md)):

```chain
producer drop2 #p1 spread=2 seed=7
"Notes" -> #p1
#p1 => "Voicing"
```

- A producer is `#p1`, `#p2` and so on. The fields of its line are the
  values that it reads, and `seed` is its seed.
- A producer reads lanes of its own part, through live wires `->`, and
  keeps its result in one lane, through a store wire `=>`.
- `:w` applies the producers with the rest of the text as one undo step.
  A store wire into a lane that the part doesn't have makes the lane, of
  the kind of the first output port of the producer.
- A run of the store wire makes a derived take for each clip of the
  first lane that the producer reads, from that clip and the clips of
  its other lanes that overlap it. The derived take goes on the clip of
  the derived lane that the producer made from the same clip, or on a
  new clip there.
- A project opens and plays without the producer: the derived lane plays
  what it kept, and its head shows `?`.

| Command | Effect |
| --- | --- |
| `:lane.derive` | Run the store wire of the lane at the cursor again. Each clip gets a new derived take that plays, and the old takes stay. One undo step, when the job ends. |
| `:lane.render` | Make a source take of the derived take at the cursor: a copy that plays and can be edited, and that keeps where it came from. On the row of a derived lane and not on a clip, it does the same for each clip of the lane. One undo step. |
| `:lane.detach` | Remove the store wire of the lane at the cursor, so that no producer feeds it again, and make each derived or rendered take of its clips a plain source take. One undo step. A lane with no provenance is refused with a message. |

The lane is the clip lane row of the cursor (`:lane.show` shows the
rows), else the lane of the clip at the cursor, and in the piano roll
the lane of the clip that it shows.

The row of a derived lane shows the head that the lane names in
`meta.head`, else the `head` of its producer, else the head `script`.
The head `script` shows the name of the lane, the lanes that the producer
reads (`← Notes`), and the piece `bake`:

| Mark | Meaning |
| --- | --- |
| `✓` | Fresh: each clip plays what the producer makes now. |
| `!` | Stale: a clip that the producer read changed or is gone, or nothing is derived yet. |
| `◔40%` | A job of the producer runs, with the share that is done (`run:progress`). |
| `?` | Absent: no producer of its kind is defined. |

`K` on the row tells the same in words. Nothing derives by itself: a
stale lane plays what it kept until you run `:lane.derive`.

`paw.render` takes a thing of the project in place of a path, and makes
source takes that keep where they came from:

| Call | What it makes |
| --- | --- |
| `paw.render({ clip = id })` | A source take of the derived take that the clip plays. |
| `paw.render({ clip = id, take = n })` | A source take of the derived take `n` of the clip. |
| `paw.render({ clip = id, stack = n })` | A source take with the first `n` modifiers of the stack of the clip applied. |
| `paw.render({ lane = id })` | A run of the store wire of the lane, then a source take of each result. |
| `paw.render({ part = id, node = "p1" })` | A store wire from the node into a new lane named `p1 render`, then the same as a lane. |

The form with a node is two undo steps: one `u` takes the source takes
away, and a second `u` takes the store wire and the new lane away.

A producer of tier `live` is refused. `paw.render(path, opts)` with a
path renders the song to a file, as before. A producer spec can name the
head of its lanes with `head`, and gives its ports with `ports`. paw
keeps the ports for the chain language, so a check of the text knows the
streams of the producer.

## Take lanes

`zt` shows the takes of a part as lanes below its clips. `:take.lanes`,
the Takes entry of the menu of a clip, and the menu of the part in the
graphical window do the same.

- Lane k holds take k of each clip of the part that has takes, each over
  the time range of its clip, so the pieces of a comp align in lanes.
- The active take is bright and the other takes are dim, and each piece shows
  the waveform or the notes of its take, and its name.
- After recording round the loop, the lanes do not open automatically, and
  `zt` shows each time round.
- In the terminal, each lane has two rows below the part, or as many as the
  automation lanes when you zoom the rows. The first row shows the name of
  each take, and the active take is bright with `▶` before its name. The rows
  under it show the waveform or the notes of the take, at the same time as
  the clip. The head of a lane shows its take, and how many of the pieces
  that have the take play it. With the mouse you drag across a lane.
- `j` and `k` go onto the lanes as onto other rows, and the head of the lane
  that the cursor is on is lit. On a lane, `}` and `{` change the take that
  plays in the piece under the cursor. `v`, a motion and `\c` play the take
  of the lane over the selection, and `\c` with no selection plays it in the
  piece under the cursor. Each is one undo step, and the message line says
  which take plays and where.
- paw remembers which parts show take lanes for the session, as it does for the
  automation lanes that show as rows, and it does not save them in the project.

### Swipe comping (graphical window)

- Press on lane k and drag across a time range. On release, take k plays
  over that range exactly, and paw cuts the clips at the ends of the range
  where necessary, all as one undo step.
- A click on lane k selects take k for the piece under the pointer.
- The ends go to the grid, unless you hold Shift, and a drag shorter than a
  grid step is a click.
- Adjacent pieces that then play the same take join into one piece where
  the join is exact, so swipes back and forth leave no small pieces. The join is exact under the following conditions.
  - For audio, each take aligns across the join (the same file and gain, and
    the second piece starts in each take where the first ends), the clips have
    the same name and mute state or each has the name of its take, and the
    join has no fade.
  - For notes, the names of the takes match and no note starts past the
    edge of either piece. A note that goes across the edge plays whole
    after the join, as it played before.

## Stretch and loop

The active take and the other takes all play through the stretch and the
loop of the clip, and a comp keeps both on each piece. paw joins pieces again
only where they have the same stretch, shift and loop, and the second
piece continues the repeats of the first. In the take lanes, the active
take shows as it plays, and a different take shows its file, compressed or
expanded in time by the stretch of the clip and repeated as the clip
loops.

## Lua

| Function | Effect |
| --- | --- |
| `paw.takes.count(clip)` | The number of takes. |
| `paw.takes.select(clip, n)` | Make take n the active take. |
| `paw.takes.step(clip, 1)` | Play the next take. |
| `paw.takes.new(clip)` | Make a take. |
| `paw.takes.remove(clip, n)` | Delete take n. |
| `paw.takes.keep(clip)` | Delete all the takes but the active take. |
| `paw.takes.explode(clip)` | Put the other takes on new parts. |
| `paw.takes.comp(part, n, from, to)` | Play take n over beats `from` to `to`, then join the pieces as above. |
| `paw.takes.choose_at(part, n, beat)` | Play take n in the piece at a beat. |
| `paw.takes.join_pieces(part, from, to)` | Join the pieces in a range where the join is exact. |
| `paw.takes.start_comp(clip)` | Make a MIDI clip a comp of its own, so that the pieces that a cut makes of it are one comp. |
| `paw.notes.as_played(notes, clip)` | The notes of a MIDI clip as it plays them: cut at its end, or for a piece of a comp at the end of the pieces that touch. |
| `paw.notes.reach(clip)` | How many beats after its start a MIDI clip plays its notes. |
| `paw.takes.content(clip, n)` | What take n plays: the file, offset and gain, or the notes. |
| `paw.takes.show_lanes(part, on)` | Show or hide the take lanes. |
| `paw.takes.lane_count(part)` | The number of lanes. |
| `paw.takes.describe(clip, n)` | The lines that `K` shows for the takes of a clip, on lane n. |
| `paw.takes.provenance(clip, n)` | The provenance of take n (by default the take that plays): `{ producer, version, params, inputs, source, seed }`, or nil for a source take. |
| `paw.takes.freshness(clip, n)` | `"fresh"`, `"stale"` or `"absent"` for a derived take n (by default the take that plays), or nil for a source take. |
| `paw.takes.stale(clip, n)` | True if take n is a derived take whose source changed since, or is gone. |
| `paw.takes.derive(clip, producer, params, opts)` | Make a derived take of the clip with a producer of tier kernel, from the clips of `opts.from`. Gives the job: `{ kind, steps, turns, done, error }`. |
| `paw.producers.define(kind, spec)` | Define a producer. `paw.producers.remove(kind)` takes it away, and `paw.producers.get(kind)` gives it. |
| `paw.producers.jobs()` | The jobs of tier kernel that wait or run, in order. |
| `paw.takes.render(clip)` | Make a source take of the derived take that plays, as `:lane.render` does. |
| `paw.frontend.act.take_lanes(part)` | The gesture that shows the lanes. |
| `paw.frontend.act.comp(part, n, from, to, free)` | The swipe gesture. |
| `paw.frontend.act.take_click(part, n, beat)` | The click gesture. |
| `paw.frontend.take_preview(clip, n, points)` | The drawing of a take that does not play. |
| `paw.api.media_peaks(file, offset, seconds, points)` | The waveform of a part of a file. |
| `paw.api.take_peaks(id, index, n, from, to, time)` | The waveform of take `index` of the audio clip `id`, in `n` points, from beat `from` to beat `to` of the clip. `paw.takes.peaks(clip, index, n, from, to)` gives the same in the time of the window. |

- paw keeps the takes with the clip, and the project folder saves each
  MIDI take that doesn't play as a clip file of its own beside the clip's
  file. `clip.takes` gives the names, and `paw.api.clip_take(clip, n)`
  gives what take `n` holds. paw doesn't open a project from an older paw
  that keeps the takes in `clip.meta.takes`.
- The files of takes that do not play count as files of the project, so paw
  moves them into `media` at the first save, and looks for them as it does for
  other files that it cannot find.
