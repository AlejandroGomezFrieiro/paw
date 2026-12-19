# Bakes

<!-- tags: bakes bake-queue -->

A bake is sound that paw makes ahead of time on a thread of its own, so
the engine plays a file and does no slow work while the song plays. paw
bakes the version of each stretched or shifted clip, and the sound of
each clip with an edit list. The bake page describes the queue of bakes,
the `:bakes` command and the `paw.bakes` module. For the stretched clips
themselves, see [Stretched and repeating clips](stretch.md).

## Order

- paw makes the bakes that the playhead plays in the next 10 seconds
  first, or, when the song is stopped, the bakes after the cursor. Then
  it makes the bakes that you see in a window of the arrange view, then
  the bakes that a render waits for, and then the rest.
- A bake waits a moment after the last change of its clip, and a drag
  starts it once, when you release the edge.
- When paw is busy, a bake that plays soon or that you see takes the
  place of one of the rest, which starts again later.
- A key never waits for a bake, and the audio thread never waits for
  one. Until its bake starts, a stretched clip plays a rough preview.

## Kept results

- paw keeps each bake that it makes in the bake cache, with what it was
  made from: the hash of the bytes of each file, and the values of the
  stretch. The same clip in a later run, or in another project, plays the
  kept bake at once.
- A small bake plays from memory, and a large one from its files in the
  cache.
- When you open a project, a clip whose bake is kept plays it at once,
  with no rough preview and no new bake. `:bakes` does not list it, as
  nothing runs or waits.
- When a file holds other bytes than the project recorded, the bakes made
  from the old bytes are stale. `:bakes` marks such a bake with
  `(stale, its file changed)`, and the clip plays its rough preview until
  paw makes it again. The new bake follows the rules of the next section.
- paw writes kept bakes only into the bake cache, and so not into the folder
  of the project.

## Opening a project

- Opening a project starts no bake of its own. paw holds the bakes that
  no action of yours waits for, and they wait in the state `held`.
- The first edit after the project opens lets the held bakes start. A
  change that an extension makes as the project loads, such as a fix of
  old clips, is not an edit of yours and starts nothing. Nor is the
  recovery of a safety copy.
- When such a change leaves a step that `u` undoes, an extension that
  answers each edit (an `edit.before` or `edit.after` handler) treats it
  as your edit. A change that the extension makes in answer counts as an
  edit of yours, and the held bakes start.
- An import, such as of a MIDI file or a DAWproject file, is an action
  of yours, so its bakes start at once.
- A project that paw puts aside for a moment, for example for a check of
  the sound card, comes back with its bakes held or not, as before.
- A bake that the song plays starts at once, also before the first
  edit, and so does a bake that a render waits for.
- `:bakes run` lets the held bakes start with no edit.
- A clip whose bake waits plays its rough preview, so a clip that waits
  is never silent and never plays an old version.

## Failures

- A bake that fails stays in the list with the reason, and paw does not
  try it again by itself. `:bakes retry` makes the bakes that failed
  again.

## Commands

| Command | Effect |
| --- | --- |
| `:bakes` | Shows each bake that runs, waits, is held or failed, with why paw wants it. When nothing runs or waits, a message says how many bakes are made. |
| `:bakes run` | Lets the bakes held since the project opened start now. |
| `:bakes retry` | Makes the bakes that failed again. |

A line of `:bakes` starts with how far the bake is (`40%`), or with
`wait`, `held` or `fail`. Then it names the clip, and why paw wants the
bake:

| Why | Meaning |
| --- | --- |
| the song plays it next | The playhead reaches it in the next 10 seconds. After the first edit, or `:bakes run`, also a bake after the cursor while the song is stopped. |
| a window shows it | You see it in a window of the arrange view. |
| a render waits for it | A render needs it before it can write its file. |
| the rest of the project | No action waits for it. |

## The `paw.bakes` module

| Function | Effect |
| --- | --- |
| `paw.bakes.list()` | Each bake, as a table with `what`, `state` (`running`, `waiting`, `held`, `failed`, `ready`), `why` (`playing`, `visible`, `export`, `background`), `progress` (0 to 1), `error`, `key`, `kept` (found in the bake cache, not made) and `stale` (made from old bytes of its file). The ones at work come first. |
| `paw.bakes.run()` | Lets the held bakes start. Returns how many were held. |
| `paw.bakes.retry()` | Makes the failed bakes again. Returns how many failed. |
| `paw.bakes.key(job)` | The key of a bake's job, as 64 hexadecimal digits. |

A job is a table with the name of the operation (`op`), its `version`,
its own values (`params`), its `inputs` and its `output`. The operations
are `stretch` and `edit`, whose `params` are `warp`, `pitch`, `mode`,
`formants` and `edits`, and `peaks`, whose `params` are `block`. A value
that the operation does not have is an error.

An input is a whole file by its hash (`{ source = "b3:..." }`), a range
of one stream of a file (`{ hash, stream, from, to, reverse }`), or what
another bake made (`{ key = "..." }`). The output is
`{ stream = "sound", rate = 48000 }`, `picture` or `data`, with a
`format` for data. The same job always has
the same key, and a change of any value of the job gives a new key. So
a result that paw keeps with the key of its job is up to date while its
key is the key of the job of today, and is stale when the key differs.

The event `bake.progress` gives the counts of running, waiting and held
bakes ([Events](events.md)).
