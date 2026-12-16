---
id: doc-3
title: 'The time grammar, round 3: mouse and magnet with keys'
type: specification
created_date: '2026-12-16T16:00:00Z'
---
# The time grammar, round 3: mouse and magnet with keys

Superseded by architecture/decisions/0188 (2026-12-16). The ADR holds the decisions. This page keeps the reasons and the details for the build.

- Status: design, for the owner. No product code.
- Date: 2026-12-16. Ticket: TASK-858 (m-27). Proposed ADR: 0188, updated
  by this round.
- Base: proposal B (doc-1 and doc-2 on this branch). Proposal A (the
  second proposal, on the branch `task-858.1`) gives the ear and the
  fine keys that this round compares.
- Prototype: `target/prototype/index.html` in the worktree of this
  branch. Part 17 tells how to use it.

## 1. The question

The owner tried the prototype of round 1 and leans to proposal B. The
owner asks for a grammar that gives exact moves and exact selections:

```text
We should build something that helps me do things other DAWs do through
mouse + magnet-like stuff, but with the native vim-like grammar. Let's
see if proposal B works well enough.
```

Round 3 lists what a musician does each week with the mouse and the
snap in REAPER, Ableton Live, Bitwig, Logic and Pro Tools. It runs each
operation through proposal B, names each gap, and closes the gaps with
the fewest new ideas. The main idea is from Vim: a kind of target is a
motion. An operator, a selection and the hand take any motion. So the
magnet is the motion: the place where a motion lands is the snap.

## 2. The owner decisions of 2026-12-16

The owner gave three decisions during this round. The design applies
them. They are not questions.

```text
1. "Let's follow the grid." The step follows the grid (B's auto grid
   that follows the zoom, and a fixed grid when set). Nudges and moves
   are in grid units on tempo-locked material.
2. "We just need to be sure to have a consistent understanding of what
   operations on a cursor do. If I do S on the cursor, it should be
   clear that the slice happens at, eg, the beginning of the cursor."
3. "I also still want to have negative and positive together, not just
   positive, to make them more like real soundwaves as you see in other
   DAWs."
```

Part 4 gives the rule for the cursor, part 5 gives the unit of a move,
and part 10 gives the waveform.

## 3. Inventory: what the mouse and the magnet do, and proposal B

Each row is an operation that a musician does each week. "B" is
proposal B of round 1 with the keys of paw today. "Exact" says if the
operation lands where the user wants, each time: yes, partly or no.
The column "Round 3" gives the keys after this round, and part 11
counts them.

| # | What the mouse does | DAWs | B, keys | Exact | Gap in B | Round 3 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Click the cursor onto a grid line | all | `h` `l`, `W` `B`, `5\|` | yes | A far place needs a count or `\|` | the same |
| 2 | Put the cursor on a transient (Tab to Transient) | Pro Tools, REAPER | `Enter` `w` `zw`, only in the audio clip view | partly | No transient target in the arrange view, and two jumps | `fs`, then `;` |
| 3 | Put the cursor on the exact end of a clip | REAPER, Live | `e` goes to the last step, not to the end | no | No motion to the end | `fc` |
| 4 | Put the cursor on an edge of a clip of another part | REAPER | `j` `w` `k` for a start, nothing for an end | partly | Ends are not targets | `fc` (any part) |
| 5 | Put the cursor on a marker or a region | all | `)'` `('` `'a` `)r` | yes | | the same |
| 6 | Put the cursor at the play position | REAPER | `gP` | yes | | the same |
| 7 | Nudge the cursor by a set amount | Pro Tools | `l` with a count. The grid follows the zoom, and `:grid 1/32` fixes it | yes | | the same |
| 8 | Type an exact place (the counter of Pro Tools) | Pro Tools, REAPER | `:5` gives a bar only | partly | No beat, no hundredths, no offset | `:3.2.50`, `:+1/16` |
| 9 | Drag a clip so that its start lands on a grid line | all | `L` keeps the offset, then `=ic` snaps to the nearest line | partly | Two undo steps, and no choice of the line | `b` `i` `l` `Esc` |
| 10 | Drag a clip and keep its offset from the grid (relative snap) | REAPER, Pro Tools | `H` `L` with a count | yes | | the same, or the hand on a grid line |
| 11 | Drag a clip to a marker, the cursor or the play position | REAPER, Live | `dic`, a motion, `P` | partly | Two undo steps, and only the start of the clip snaps | `b` `i` `'a` `Esc` |
| 12 | Drag a clip so that a hit inside it lands on the beat (snap offset, sync point) | REAPER, Pro Tools | none | no | The start is the only point that snaps | `fs` `i` `h` `Esc` |
| 13 | Drag a clip against the end of another clip | all | none | no | Ends are not targets | `b` `i` `Fc` `Esc` |
| 14 | Drag a clip to another part at the same time | all | `b` `dic` `j` `P` | partly | Two undo steps | `i` `j` `Esc` |
| 15 | Ctrl-drag a copy of a clip to a target | all | `yic`, a motion, `P` | yes | | the same |
| 16 | Trim the start to the cursor (Pro Tools `a`) | Pro Tools, REAPER | `db` from inside the clip | yes | | the same |
| 17 | Trim the end to the cursor (Pro Tools `s`) | Pro Tools, REAPER | `de` from inside the clip | yes | | the same |
| 18 | Drag the end a grid step shorter or longer | all | `Alt-h` `Alt-l` | yes | | the same |
| 19 | Drag the start out into hidden sound | all | none | no | Only the end moves, and only by steps | `i` `0` `h` `Esc` |
| 20 | Drag an edge to a transient | REAPER, Live | none in the arrange view | no | No transient target | `i` `0` `fs` `Esc`, or `fs` `db` |
| 21 | Drag the end to the end of the sound (keep the ring of the last note) | all | none | no | No target for the end of a sound | `i` `$` `fe` `Esc` |
| 22 | Drag the cut between two clips that touch (trim both) | REAPER, Pro Tools | none | no | No edge move with a target | `i` `$` `O`, a motion, `Esc` |
| 23 | Nudge an edge a step and hear it (`subed`) | REAPER, `subed` | `Alt-l`, with no sound | partly | No sound of the move | `i` `$` `l` `l`, each plays |
| 24 | Alt-drag the sound inside the clip (slip) | REAPER, Live, Logic | none | no | No slip | `i` `s`, a motion, `Esc` |
| 25 | Slip so that a hit lands on the beat | REAPER, Logic | none | no | No slip | `fs` `i` `s` `h` `Esc` |
| 26 | Stretch a clip by its edge | REAPER, Logic, Bitwig | `:clip.stretch` | partly | A typed value, no target | `i` `$` `~`, a motion, `Esc` |
| 27 | Split at the cursor | all | `S` | partly | The split is exact, but the block of the cursor hides where it goes | `S` at the marked point |
| 28 | Split at a transient | REAPER, Live | `w` `S` in the audio clip view only | partly | No transient target in the arrange view | `fs` `S` |
| 29 | Split out a range | Pro Tools | `S` at each end | yes | | the same |
| 30 | Drag the fade-in handle to a point | all | `\fi` fades in up to the cursor | yes | | `fs` `\fi` for the first hit |
| 31 | Drag the fade-out handle | all | `\fo` fades out from the cursor | yes | | the same |
| 32 | Crossfade at a join | all | `\fx` | yes | | the same |
| 33 | Change the curve of a fade | all | none | no | `:clip.fade` has no curve | `<Space>.`, then `+` `-` |
| 34 | Drag a time range between two targets | all | `v` and motions | partly | The selection ends one step after the target | `v` `ts`, `vis`, `vas` |
| 35 | Drag a time range over several parts | REAPER, Pro Tools | `v` with `j` `k` | yes | | the same |
| 36 | Drag one end of a selection | all | `o` and motions | yes | | the same |
| 37 | Drag the loop range in the ruler | all | `gl` and a motion or an object | yes | | the same |
| 38 | Put a stretch marker on a hit and drag it to the grid | REAPER, Live, Logic, Pro Tools | `gw` puts one. No key moves it | partly | A marker does not move | `fs` `gw` `i` `h` `Esc` |
| 39 | Quantize audio to the grid (Beat Detective, Flex) | Pro Tools, Logic, Live | `:clip.warp onsets` puts markers at the onsets and does not snap them | partly | No snap of the markers | `Enter` `=ie`, `=ip` |
| 40 | Snap edits to zero crossings | REAPER, Audacity | none | no | | rejected, part 12 |

The gaps fall in five groups:

- **G1.** The arrange view has no target for a transient, for the end of
  a sound or for the exact edge of a clip (rows 2, 3, 4, 13, 20, 21, 28).
- **G2.** Nothing holds a clip, an edge, the sound in a clip or a warp
  marker, so a target can only move the cursor (rows 9, 11 to 14, 19 to
  26, 38).
- **G3.** The screen draws a block, and the user cannot see which place
  in the block an action takes (row 27). The owner gave the rule.
- **G4.** A selection cannot end at a target, because it takes the block
  at the cursor (row 34).
- **G5.** Small gaps: a typed place (8), the curve of a fade (33), the
  snap of warp markers (39).

## 4. One rule for the cursor

The cursor is a point in time. The screen draws a block of one step from
the point, and it marks the point. The left edge of the block is bright,
and the ruler shows `▾` over the point. Each action at the cursor acts at
the point, which is the left edge of the block. No action acts in the
middle or at the right edge of the block.

| Action | Where it acts |
| --- | --- |
| `S` | Splits at the point. |
| `ma`, `gw` | Puts the mark or the warp marker at the point. |
| `P` | Puts the start of what it pastes at the point. |
| `p` | Puts it after the thing under the block (after the clip in the arrange view). |
| `v` | Starts the selection at the point. |
| `i` | Holds the thing under the block, at the point (part 7). Off a thing, insert mode starts at the point. |
| `\fi` `\fo` | The fade-in ends at the point. The fade-out starts at the point. |
| `gp`, `<Space><Space>`, `R` | The playhead, the play and the record start at the point. |
| `A` | Puts the automation point at the point. |
| `x` | Takes the block: the thing under it, or one step of sound in the audio clip view. |
| `K` | Gives the point and the thing under the block. |

Each message gives the exact time of the point, so the user can read
where the action went: `split loop at 1.2.37 · 0:00.897`.

The rule has four cases that look like exceptions. Each one follows
from the same rule.

1. **`e` and `t` put the block before a boundary.** `e` puts the block on
   the last step of the thing, as Vim puts the cursor on the last
   character of a word. `t` and a letter put the block on the last step
   before the next target (part 6). So the right edge of the block is on
   the boundary, and the point is on the last grid line before it. The
   block is shorter than a step when the boundary is off the grid. An
   action at the cursor after `e` acts on that line, before the end. To
   act at the exact end, `fe` and `fc` put the point on it.
2. **An operator takes the time from point to point.** `dw` takes the time
   from the point of the cursor up to the point where `w` lands, and that
   point is not in the range. After `e` or `t`, the range goes up to the
   right edge of the block, which is the boundary. So `de` takes the rest
   of the clip, and `dts` takes the time up to the next transient.
3. **A selection includes the block at the cursor**, as Vim includes the
   character under the cursor. It goes from the point of the anchor to
   the right edge of the block at the cursor. After `e` or `t`, that edge
   is the boundary, so `vts` ends at the transient. An object (`is`,
   `ip`, `ic`) ends at the end of the thing.
4. **Off the grid, the block goes to the next grid line.** After `w`,
   `fs` or a mark, the point can be between two lines. Then the block
   goes from the point to the next line, in amber. The point is still its
   left edge, and `x` and a selection take the same block.

## 5. The unit of a move

Each move, nudge and edge move is a count of grid steps. The grid follows
the zoom (`auto`, density D), or the user fixes it (`:grid 1/16`). No key
moves by milliseconds, and no option gives a second unit for a nudge.

- On material in tempo, a step is a note value, and a count is a count
  of note values.
- On free audio, the grid follows the zoom down to 1/4096 of a beat. At
  a near zoom, a step is a few milliseconds, and the status line gives
  it in time: `step ~1/256 · 2.3 ms`.
- A fixed grid in time stays possible, because the user types it
  (`:grid 10ms`). It is a grid, not a second unit.
- A typed offset (part 6.4) can be in time, because the user types it.

The relative snap (keep the offset from the grid) and the absolute snap
(put a point on a line) need no option. Where the hand holds a clip
decides which snap the user gets (part 7.3).

## 6. Targets are motions

### 6.1 The kinds of target

| Target | Keys | Views | Round |
| --- | --- | --- | --- |
| A grid line | `h` `l` | all | today |
| A bar line | `W` `B`, `E` the last step of the bar | all | today |
| The start of a thing | `w` `b` | clips of the part (arrange view), notes (piano roll), slices (audio clip view) | today, B |
| The last step of a thing | `e` | the same | today |
| The start of a slice (a transient) | `fs` `Fs` | arrange view (the audio clips of the part), audio clip view | 3 |
| The end of a sound | `fe` `Fe` | arrange view, audio clip view | 3 |
| An edge of a clip, on any part | `fc` `Fc` | arrange view | 3 |
| The last step before a target | `ts` `te` `tc` | arrange view, audio clip view | 3 |
| A phrase | `)f` `(f` | piano roll, audio clip view | today, B |
| A mark | `)'` `('` `'a` | all | today |
| A region | `)r` `(r` | arrange view, piano roll, audio clip view | today |
| A warp marker | `)w` `(w` | arrange view on an audio clip, audio clip view | B |
| The playhead | `gP` | all | today |
| A typed place or offset | `:3.2.50` `:+1/16` `:-2` | all | 3 |
| The start and the end of the clip | `0` `$` | audio clip view | B |

The place where a motion lands is the snap. An operator, a selection and
the hand take that place. paw has no switch for the snap, because the
user chooses the target with the motion.

### 6.2 Finds of a kind: `f` `F` `t` `;` `,`

`f` and a letter go to the next target of that kind after the point, on
the part of the cursor. `F` and a letter go to the one before. `t` and a
letter put the block on the last step before the next target, so its
right edge is on the target. `;` repeats the last find in its direction,
and `,` repeats it in the other direction. A count gives the target:
`3fs` goes to the third transient.

| Letter | Target | Text object of the same letter |
| --- | --- | --- |
| `s` | the start of a slice: the foot of an onset, or a start of sound | `is` `as` |
| `e` | the end of a sound: where the sound of a slice ends | |
| `c` | the start or the end of a clip, on any part of the scope | `ic` `ac` |

The letters are the letters of the text objects where one exists. So
`fs` goes to the start of the next slice, and `is` is that slice.

- Vim gives the model. `f` `t` `;` `,` find a character in the line.
  paw's text buffers have them, and the score (notation extension)
  finds a note by its letter with `f` (`fe` goes to the next E). In each
  view, `f` and a letter go to the next thing that the letter names on
  this row.
- `T` has no use in time. Going back, the block that stops before a
  target starts on the target, which is `F`. So `T` is not a key of the
  time views.
- `,` in visual mode keeps only the primary member, as today. In visual
  mode, `;` repeats the find, and `F` and a letter go to the target before.
- A find works after an operator (`dfs`, `y3fe`), in visual mode
  (`v2fs`), and in the hand (part 7).
- In the arrange view, `fs` and `fe` read the slices of each audio clip
  of the part, at the sensitivity of the clip (`z{` `z}` in the audio
  clip view). A MIDI clip gives no slices.
- In the audio clip view, `fs` is the same as `w`. `fe` goes to the
  exact end of a sound, and `e` to its last step.

### 6.3 Numbers on the targets

The row of targets shows how many presses go to each of the next nine
targets of the last find. `:set relativenumber` does the same for lines
in Vim, and `paw.opt.relativebar` for bars. In a view of sound, before any
find, the numbers are on the starts of the slices (the targets of `w`).
So the user reads `4` over a transient and types `d4fs` or `v4w`, with
no count in the head.

- In the audio clip view, the row of targets is the band of slices under
  the ruler.
- In the arrange view, each part has a row of targets under the names of
  its clips. The numbers show on the part of the cursor.
- The option is `paw.opt.relativetarget`, `true` by default.

### 6.4 Typed places and offsets

After `:`, a place or an offset is a motion, as `:5` is today.

| Typed | Goes to |
| --- | --- |
| `:5` | bar 5 (today) |
| `:3.2.50` | bar 3, beat 2, 50 hundredths of a beat: the position text of paw |
| `:+2` `:-1` | two bars later, one bar earlier |
| `:+1/16` `:-3/8` | a sixteenth note later, three eighth notes earlier |
| `:+12ms` | 12 milliseconds later |

In the hand, a typed place moves the held point. A typed offset in
milliseconds obeys decision 1 of the owner, because the user types the
amount. No key moves by time.

## 7. The hand: grab mode for clips

The piano roll has grab mode (ADR 0170, approved). `i` on a note holds
it, and `l` `h` move the held edge. `o` takes the other edge, and `Esc`
writes one undo step. The hand is that mode for clips, edges, the sound
in a clip and warp markers. In the hand, each motion moves the held
point, and the held thing goes with it. So the magnet is the motion.

### 7.1 Enter and leave

- `i` on a clip in the arrange view holds the clip at the point. The
  cursor does not move. The pill says `GRAB`, and the window bar names
  the clip, the handle and the point: `GRAB loop · the clip at 1.2.00`.
- Off a clip, `i` starts insert mode, as today.
- `I` and `A` in visual mode hold the start and the end of each clip that
  starts in the selection, as in the piano roll.
- `Esc` writes the change as one undo step and names it:
  `moved loop 1.1.37 → 2.1.00`. With no change, it says
  `grab: nothing changed`, and there is no undo step.
- `Ctrl-u` puts each held thing back, and the hand still holds it.
- `.` in normal mode does the same grab again on the clip under the
  cursor, with the same keys. So `i` `$` `fe` `Esc`, then `fc` `.`, trims
  the next clip to the end of its sound too.

### 7.2 What the hand holds

| Key in the hand | The hand holds | A motion |
| --- | --- | --- |
| `i` (to enter) | the clip, at the point | moves the clip. The point lands on the target |
| `0` or `^` | the start edge. The cursor goes to it | moves the start: a trim or an extension |
| `$` | the end edge | moves the end |
| `o` | the other edge | |
| `s` | the sound of the clip, at the point (a slip) | moves the sound inside the clip. The edges stay |
| `i` on a warp marker (to enter) | the marker | stretches the sound on each side of it |

In the hand, the keys below also work:

| Key | Effect |
| --- | --- |
| `>` `<` | The held thing one grid step later or earlier, and it keeps its offset from the grid. A count gives the steps. |
| `j` `k` | The clip to the next or the previous part, at the same time. Only when the hand holds the clip. |
| `O` | Also holds the edge of the next clip that touches the held edge. Then the cut between the two clips moves. A second `O` lets it go. |
| `~` | On a held edge: the edge trims the sound, or it stretches the sound. A second `~` gives the trim again. |
| `z[` `z]`, `zi` `zo` | A finer or a coarser grid, as in normal mode. |
| `Ctrl-u` | Puts all back. |
| `Esc` | Writes one undo step. |

### 7.3 Where the hand holds decides the snap

The hand moves the held point onto the target. So the point where the
user takes the clip decides which point of the clip snaps.

| Take the clip at | Keys | Then `l` does | DAW name |
| --- | --- | --- | --- |
| its start | `b` `i` | the start goes to the next grid line | grid snap |
| a grid line inside it | `i` (the cursor is on a line after `h` `l`) | the clip moves one step, and the start keeps its offset from the grid | relative grid snap |
| a hit inside it | `fs` `i` | the hit goes to the next grid line | snap offset (REAPER), sync point (Pro Tools) |

One rule gives the three snaps, with no option. `>` `<` in the hand and
`H` `L` in normal mode move the clip by whole steps from any point.

### 7.4 Limits

- An edge stops when the clip would be shorter than one step, at the
  start or the end of its sound (`loop has no sound after 0:04.800`),
  and at the next clip of the part (`stops at loop 2`). A moved clip
  stops at the clip next to it. The message names what stopped it.
- A clip does not move before the start of the song.
- With `O`, both edges stop when one of the two clips stops.

### 7.5 Hear each move

In the hand, each move plays a short piece of sound at the held point,
as the audition of proposal A. A held end plays the 250 ms before the
edge. The other handles play the 250 ms after the point. `\a` turns it
off. Emacs `subed` gives the model: nudge an edge, hear it, nudge again.

### 7.6 Warp markers and the quantize of audio

- `gw` puts a warp marker at the point (today). `)w` `(w` go to the
  markers.
- `i` with the point on a warp marker holds the marker. A motion moves
  it, and the sound between the markers on each side of it stretches.
  So `fs` `gw` `i` `h` `Esc` puts a late hit on the grid line before it.
- In the audio clip view, `=` with a motion or an object puts a warp
  marker at each slice start in the range, and moves each marker to the
  nearest grid line. `=ip` quantizes a phrase, and `=ie` the whole clip.
  `=` reads the slices at the sensitivity of the clip. `=` keeps its
  meaning: it puts the things of the view on the grid. In the arrange
  view the things are clips, so `=ic` puts the start of the clip on the
  nearest line, as today.
- `~` on a held edge stretches the whole sound with the edge.

### 7.7 In the other views

- **Piano roll.** Grab mode stays as approved: `i` holds the note at its
  start. The one change: each motion moves the held edge, not only `l`
  `h`. So `w` moves it to the start of the next note.
- **Audio clip view.** `i` holds the clip at the point, with the same
  handles. The view then shows the whole sound of the file, and the
  sound outside the clip is dim, so an edge can grow into it. At a near
  zoom, the user moves an edge by a few milliseconds of grid.

## 8. Go to the target, then act at the point

Many operations need no hand. The user moves the point onto a target
with a motion, and then a key acts at the point (part 4).

| Operation | Keys |
| --- | --- |
| Trim the start up to the cursor | `db` from inside the clip |
| Trim the end from the cursor | `de` from inside the clip |
| Split at a transient | `fs` `S` |
| Split at the end of a sound | `fe` `S` |
| Fade in up to the first hit | `b` `fs` `\fi` |
| Fade out over the last step | `e` `\fo` |
| Loop up to the next transient | `glts`, or `gl` and any motion |
| Put a copy at a mark | `yic` `'a` `P` |

The curve of a fade is a parameter of `:clip.fade`. After `\fi`, `\fo`
or `\fx`, `<Space>.` opens the adjust panel, and `+` `-` change the
curve from -1 (fast) to 1 (slow), in steps of 0.25. `0` is a straight
line.

## 9. One selection, read in two ways

REAPER has a time selection and an item selection. paw keeps one
selection: the time on the parts that `v` and `j` `k` take, and its
members. An operator reads the selection in one of two ways.

| The operator takes | Operators |
| --- | --- |
| The time in the selection | `d` `y` `c` `x`, `gl`, the gain of a range in the audio clip view |
| The things that start in the selection | `>` `<` `=` `~` `gc`, `I` `A` of the hand |

The status line names what the operator takes while it waits:
`d: the time of 2 parts, 1.50 bars` or `>: 3 clips`.

## 10. The waveform: positive and negative

The audio clip view and the clips of the arrange view draw a two-sided
waveform, as other DAWs do. A line at zero runs through the middle of
the body. The highest sample of each column goes up from the line, and
the lowest sample goes down from it. paw keeps both values for each
block of frames today (`crates/paw-core/src/peaks.rs:27`), so the
drawing needs no new data.

- **Scale.** The scale is linear, as in REAPER and Live: full scale
  fills one half of the body. A dB scale is an option.
  `paw.opt.waveform` is `"bipolar"` (the default) or `"level"`, which
  draws the level of each column in dB from the bottom, as in round 1.
- **Quiet sound.** In the audio clip view, `z+` and `z-` make the wave
  taller and shorter, from ×1 to ×64, and `z=` gives ×1 again. In the
  arrange view and the piano roll, the same keys make the rows taller,
  so the keys keep their meaning: a vertical zoom. The status line gives
  the zoom: `amplitude ×4`. A peak that the zoom cuts shows in amber in
  the top or the bottom row, so the user sees where the wave is cut.
- **Glyphs.** The half above the line grows up with the lower blocks
  `▁▂▃▄▅▆▇█`. The half below grows down with full blocks, and its last
  cell uses the same lower blocks in reverse video. The block draws the
  empty part in the color of the background, and the cell background
  draws the wave. So both halves have eighths of a row. The blocks that
  start at the top of a cell (U+1FB82 to U+1FB86) are in the block
  `Symbols for Legacy Computing`, and many terminal fonts do not have
  them. `▔` and `▀` give only an eighth and a half. Reverse video works
  in each terminal, and it uses the glyphs that the upper half needs.
- **The arrange view.** A part of two rows or more draws the two-sided
  wave. A part of one row draws the level, because a two-sided wave needs
  a row on each side of the line.
- **Over the wave.** The band of slices, the cursor block with its bright
  left edge, the selection and the playhead draw over the wave as
  before. A cell in reverse video swaps its colors again under the
  cursor block and the selection, so the wave keeps its shape.

## 11. The inventory after round 3

| Rows | Before (B) | After (round 3) |
| --- | --- | --- |
| Rows that are exact | 16 of 40 (13 more are exact only in part) | 39 of 40 (row 40 is rejected) |
| Rows with no keys | 10 | 1 (row 40, rejected) |
| A long common sequence | `b` `dic` `j` `P` (6 presses, two undo steps) | `fs` `i` `s` `h` `Esc` (6 presses, one undo step) |

The keys of a move with the hand are four to six presses: the place to
hold, `i`, the target, `Esc`. A mouse drag is one gesture, but it needs
the eye on the snap. The keys land on the target with no look at the
screen, and `.` repeats them on the next clip.

## 12. Prior art: what earns its keys

| Idea | From | Verdict | Reason |
| --- | --- | --- | --- |
| Find a kind with `f` `t` `;` `,` | Vim | adopted (`f` `F` `t` `;` `,`) | Exact. It repeats with `;`, and it works after an operator, in visual mode and in the hand. |
| Numbers on targets | Vim `relativenumber` | adopted (`relativetarget`) | Counts become one look, and a count works with every key. |
| Grab with typed offsets | Blender | adopted: the hand is the grab mode of the piano roll, and a typed place after `:` | One mode, which the owner approved in the piano roll. |
| Nudge an edge, hear it | Emacs `subed` | adopted: the hand plays each move | The ear checks what the screen cannot show. |
| Tab to Transient | Pro Tools | adopted as `fs` | |
| Trim to the insertion point | Pro Tools `a` `s` | exists: `db` `de` | |
| Snap offset, sync point | REAPER, Pro Tools | adopted as the point where the hand holds (part 7.3) | No stored point and no option. A stored point in the clip is a later decision. |
| Search by a property: the next silence under -40 dB, the next onset over 0.5 | Vim `/` | rejected for now | The sensitivity (`z{` `z}`) chooses the onsets for all motions. `fe` finds the end of a sound, and `)f` the next phrase after a rest. `/` stays a search by name. |
| Labels on the visible targets | `leap`, `flash`, `avy` | rejected | A label mode hides the keys under letters, and a label does not work after an operator. The numbers on the targets reach the same places with a count. |
| Halve the window with each key | `warpd`, `keynav` | rejected | The halves are places on the screen, not targets or grid lines. `zi` halves the step and keeps the cursor on a line. |
| `{count}%`, `gM` | Vim | rejected | A percent of a clip is not a musical place, and `gM` counts a bar in. |
| `H` `M` `L` (the top, the middle, the bottom of the screen) | Vim | rejected | `H` `L` move a clip, and `M` mutes. `zs` `zz` `ze` put the cursor on the screen. |
| Hold a key to turn the snap off | Blender, all DAWs | rejected | A terminal sends no key release. The motion chooses the target, and `z[` or `zi` give a finer step. |
| A fine move with a modifier | Blender, proposal A `{` `}` | rejected | Owner decision 1: the step follows the grid. |
| Select first (Kakoune, Helix) | Kakoune, Helix | rejected as the model | paw is verb then object, and the owner approved it. Its edge move is `o` and motions in visual mode, which paw has. |
| Snap to zero crossings | REAPER, Audacity | rejected | A slice starts where the wave crosses zero (the foot), and each cut has a short fade, so no cut clicks. A move to the next place where the wave crosses zero moves a cut by up to half a period, which is 10 ms at 50 Hz. |
| Two selections, of time and of items | REAPER | rejected | One selection, read in two ways (part 9). |

## 13. Keys and what they collide with

| Keys | Round 3 meaning | In paw today | Collision |
| --- | --- | --- | --- |
| `f` `F` and a letter | find a target of a kind | Free in normal mode of the arrange view, the piano roll and the audio clip view. Text buffers: find a character. The score: find a note by its letter. Insert mode of the arrange view: `f` inserts a file | None. The meaning is the same in each view: the next thing that the letter names on this row. Insert mode is another mode. |
| `t` and a letter | the block before the next target | Free in the time views. Text buffers: till a character. The score: the note before a letter. Draw mode of the piano roll: `t` a triplet. The virtual inputs view: `t` a part | None in the time views. The others are other modes or other views. |
| `;` `,` | repeat the find | Free in normal mode of the time views. Text buffers and the score: repeat the find | `,` in visual mode keeps the primary member, and it keeps that meaning. |
| `i` on a clip (arrange view) | the hand | Insert mode at the cursor | Insert mode on a clip goes. Its uses there have other keys: `ma`, `A`, `<Space>rn`, and `Enter` for notes. |
| `I` `A` in visual mode (arrange view) | the hand on the starts, the ends | Free in visual mode | None. The piano roll has the same keys. |
| `0` `^` `$` `o` `>` `<` `j` `k` `Ctrl-u` `Esc` in the hand | handles and moves | The same keys in the grab mode of the piano roll | None. The meaning is the same. |
| `s` `O` `~` in the hand | slip, the edge that touches, trim or stretch | Not keys of grab mode | None. They are new keys in the mode. |
| `)w` `(w` | warp markers | Free | None. |
| `=` on the slices of an audio clip | quantize by warp markers | `=` snaps clips and notes to the grid | None. The meaning is the same. |
| `:3.2.50`, `:+1/16`, `:+12ms` | typed places | `:5` goes to bar 5 | None. The form grows. |
| `<Space>.` after a fade | the curve | The adjust panel exists, with no curve | None. A new parameter. |
| `paw.opt.relativetarget` | numbers on targets | `paw.opt.relativebar` | None. |
| `z+` `z-` `z=` in the audio clip view | the wave taller, shorter, ×1 | Taller rows in the arrange view, more rows for each key in the piano roll | None. The meaning is the same: a vertical zoom. |

## 14. What changes in the code, and the cost

The cost: S is one module and its tests. M is a large module, or several
modules. Each change follows the changes C1 to C13 of doc-1.

| # | Change | Where | Cost |
| --- | --- | --- | --- |
| R1 | The mark of the point: a bright left edge, `▾` on the ruler, exact times in the messages | the arrange view, the piano roll, the audio clip view, the status line | S |
| R2 | `f` `F` `t` `;` `,` with `s` `e` `c`. The slices of each audio clip of the part in the arrange view | `runtime/lua/paw/motion.tl`, the motions of the kernel, the onsets kept for each file (C11) | M |
| R3 | `paw.opt.relativetarget` | the name row of the arrange view, the band of the audio clip view | S |
| R4 | Typed places and offsets after `:` | `runtime/lua/paw/defaults/cursor.lua` (`cursor.bar`), the command line | S |
| R5 | The hand in the arrange view: `i` on a clip, the handles, the limits, `O`, the sound of each move, `Esc` as one step, `.` | a module beside the grab mode of the piano roll, `runtime/lua/paw/defaults/clips.lua` | M |
| R6 | Each motion moves the held edge in the grab mode of the piano roll | the grab mode of the piano roll | S |
| R7 | `I` `A` in visual mode of the arrange view | the same module as R5 | S |
| R8 | The curve of a fade: a parameter of `:clip.fade`, the adjust panel, the fade in the engine | `runtime/lua/paw/defaults/clips.lua:811`, the audio clip render in Rust | M |
| R9 | The hand on warp markers, `)w` `(w`, `=` on the slices of audio | the warp markers of `:clip.warp`, R5 | M |
| R10 | `~` in the hand: trim or stretch | R5, R9 | S |
| R11 | The hand in the audio clip view: the whole sound, the hidden sound dim | the audio clip view of TASK-237.1 | S |
| R12 | The pages: `grammar.md`, `key-rule.md`, `keys.md`, `arrange-view.md`, `piano-roll.md`, `options.md`, `insert-mode.md` | `docs/reference/` | M |
| R13 | The two-sided waveform, `z+` `z-` `z=` in the audio clip view, `paw.opt.waveform` | the cells of the waveform in the arrange view and the audio clip view, from the summary of `crates/paw-core/src/peaks.rs` | S |

The order of the work:

- R1, R4 and R6 can go in the core bundle of doc-1 (C1 to C10b).
- R2, R3, R5 and R7 are a bundle of their own: "targets and the hand".
- R8 is a ticket of its own.
- R9 and R10 wait for the warp engine. R11 and R13 go into TASK-237.1.

## 15. Owner questions

1. **`i` on a clip holds the whole clip at the point.** In the piano roll,
   `i` holds the start edge of a note. A clip moves more often than it
   changes length, and the point where the hand holds gives the three
   snaps of part 7.3 from one rule. The other way is the start edge, as
   for a note, and one more key for the move. Recommendation: the whole
   clip at the point.
2. **`i` on a clip no longer starts insert mode there.** Recommendation:
   yes. The things that insert mode puts on a clip have other keys.
3. **At a join, the hand holds one edge.** `O` adds the edge of the next
   clip that touches it, to move the cut between two takes. The other way holds
   both edges by default. Recommendation: one edge by default, because
   it changes no other clip by surprise.
4. **Numbers on the targets, on by default.** Recommendation: yes.

## 16. Risks

- The hand is a new mode in the arrange view. It is the mode that the
  owner approved in the piano roll, so the keys are known.
- `i` changes its meaning on a clip. Macros and habits that use insert
  mode on a clip stop. paw keeps no compatibility before a release.
- `fs` and `fe` in the arrange view need the slices of each audio clip.
  The onsets job of ADR 0186 runs for each file one time. Until it ends,
  `fs` finds only the starts of sound, and the message says so.
- The prototype stretches by a change of speed, so the pitch changes. The
  build uses the stretch engine of the warp markers.
- The curve of a fade needs a change in the engine, and the files keep
  the curve.
- The prototype finds the slices on made sounds. The thresholds of doc-1
  still need recorded drums, guitar and voice.
- A cell in reverse video needs its colors under each class that draws
  over it: the cursor block, the selection, the hand. A test of the
  rendered cells keeps them right.

## 17. The prototype

The prototype is one HTML file with no library:
`target/prototype/index.html` in the worktree of this branch. The
sources are in `target/prototype/src`, and `python3 build.py` makes the
file. Each switch starts on proposal B, and the button "All of proposal
A" gives the choices of proposal A. The switch "Waveform" gives the
level view of round 1, and the switch "Numbers on targets" turns the
numbers off.

The song has four parts and eight clips: two drum loops, two guitar
clips, three voice clips and a snare clip. Two voice clips touch, one
drum loop starts 42 ms late, and the snare clip starts with a soft drag
hit. The page lists the tasks below, each with the keys that it expects.
The tests of the prototype (`node test-logic.js`) drive these keys.

| # | Task, as a mouse user says it | Keys |
| --- | --- | --- |
| 1 | Split at the cursor, and see where the cut goes | `\1` `zo` `zo` `l` `S` `zi` `zi` `zi` |
| 2 | Split at a transient (Tab to Transient) | `\1` `3fs` `S` |
| 3 | Drag a clip against an edge on another part | `\1` `w` `i` `Fc` `Esc` |
| 4 | Snap a late clip to the bar line | `\1` `w` `i` `h` `Esc` |
| 5 | Move a clip a bar and keep its offset | `\1` `w` `W` `i` `W` `Esc` |
| 6 | Snap a hit inside a clip (snap offset) | `\4` `w` `fs` `i` `h` `Esc` |
| 7 | Slip the sound in a clip | `\2` `w` `fs` `i` `s` `h` `Esc` |
| 8 | Trim the start to the note | `\2` `w` `fs` `db` |
| 9 | Drag an end out to the end of the sound | `\3` `w` `w` `i` `$` `fe` `Esc` |
| 10 | Move the cut between two takes | `\3` `w` `w` `i` `0` `O` `fs` `Esc` |
| 11 | Nudge an edge and hear it | `\4` `w` `i` `$` `zi` `zi` `h` `h` `h` `Esc` |
| 12 | Fade in to the first note, slow curve | `\2` `fs` `\fi` `<Space>.` `+` `+` `Esc` |
| 13 | Loop from one hit to the next | `\1` `2fs` `gl` `ts` |
| 14 | Pull a late hit onto the beat with a warp marker | `\1` `w` `zi` `zi` `6fs` `gw` `i` `h` `Esc` |
| 15 | Type a place, and copy a clip there | `:4.2.50` `Enter` `ma` `\4` `b` `yic` `'a` `P` |
| 16 | Nudge by a typed amount | `\1` `w` `i` `:+12ms` `Enter` `Esc` |
