---
id: doc-4
title: 'The time grammar: the second proposal'
type: specification
created_date: '2026-12-16T08:12:00Z'
---

# The time grammar: the second proposal

Superseded by architecture/decisions/0188 (2026-12-16). The owner picked proposal B and its round 3. This page stays as the record of proposal A.

Status: design, for the owner. No product code. Internal text
(ASD-STE100). Date: 2026-12-16. Base: main at 34d8da54.

Proposed ADR: 0189 (one step, slices and a path for each window). The
spec of the prototype is the document "Audio clip view prototype under
the time grammar: the spec", beside this one.

The proposal is independent. Its writer did not read the first proposal
of the time grammar, its branch or its report. The first design of the
audio clip view (branch `task-237.1-audio-clip-view`) is the only
earlier text that it examines, as a target of critique.

## 1. The result on one page

Text has an atom that the user sees: the character. Sound has no such
atom. The grammar below gives the timeline three things that take the
place of the atom, and one rule for the views.

1. **The step.** `h` and `l` move one step in each view with time. A
   step is the grid of the window. In a view of continuous material the
   grid follows the zoom, so one step is always one or two columns. The
   zoom is the control of precision, down to 0.12 ms. In the piano roll
   the grid stays a note value, as the owner approved.
2. **The slice.** The word of a sound is a slice. A slice starts where
   a phrase starts, and at each onset that is strong enough for the
   detail of the window. `w` `b` `e` move over slices. `zr` and `zm`
   give more and fewer slices. A phrase is the loud sound between two
   rests, as a `WORD` of Vim is the text between two blanks.
3. **The ear.** A terminal draws a waveform in few cells. So a move in
   an audio clip plays a short piece of sound at the new place, as a
   move in the piano roll plays the new pitch.
4. **The path.** A window has a path, for example
   `Song › Drums › loop`. `Enter` goes into the thing under the cursor.
   `Backspace` comes out one level. No view needs `Ctrl-^` to return.

The cursor stays a point: one exact tick. A span comes from a motion
after an operator, from a text object or from `v`. The three parts on
the questions compare the options. The part "The grammar of time, as a
reference" is the whole grammar.

## 2. The facts of today

Main at 34d8da54. Each row was read in the code.

### 2.1 Positions, steps and zoom

| Fact | Where |
| --- | --- |
| A position is a whole number of ticks, 61 440 to a beat | `runtime/lua/paw/timegrid.tl:14`, ADR 0036 |
| `h` `l` in the arrange view call `cursor.left` and `cursor.right`, which go to the next line of the grid | `runtime/lua/paw/defaults/keys.lua:391`, `runtime/lua/paw/defaults/cursor.lua:24`, `runtime/lua/paw/motion.tl:63` |
| `w` `b` `e` go to the exact edges of clips, `W` `B` `E` to bars, `0` `^` `$` to the ends | `runtime/lua/paw/defaults/keys.lua:395`, `runtime/lua/paw/defaults/cursor.lua:80` |
| The grid of the arrange view is one option for all windows, `paw.opt.grid`, and its default is 1 beat | `runtime/lua/paw/options.tl:147` |
| The grid of the piano roll is `paw.opt.note_grid`, 1/4 of a beat, and each window of the roll has its own zoom | `runtime/lua/paw/options.tl:207`, `runtime/lua/paw/roll_window.tl:367` |
| The setting `auto` exists: the finest note value from a 1/64 note to a whole note whose cell is two columns or more | `runtime/lua/paw/timegrid.tl:509` |
| `z[` `z]` halve and double the grid. On `auto` they write a fixed number, so `auto` stops. From a number, the finest result is 1/32 of a beat. The option takes values down to 1/128 of a beat | `runtime/lua/paw/defaults/keys.lua:341`, `runtime/lua/paw/defaults/views.lua:95`, `runtime/lua/paw/options.tl:241` |
| The zoom is 0.125 to 64 columns for a beat, and 2 at the start. `zi` `zo` double and halve it | `crates/paw-core/src/view_state/zoom.rs:80`, `runtime/lua/paw/defaults/keys.lua:339` |
| On a line, the cursor is as wide as its grid cell. Off a line, it is one amber column | `runtime/lua/paw/views/arrange.tl:612` |
| The roll moves by `roll.left` and `roll.right` on its note grid, and `w` `b` `e` go to notes | `runtime/lua/paw/defaults/keys.lua:917`, `runtime/lua/paw/defaults/keys.lua:948` |
| The curve editor keeps its own grid as a float of beats and compares with an epsilon. It is not on the ticks of ADR 0036 | `runtime/lua/paw/views/curve.lua:507` |
| On a lane row of the arrange view, `w` `b` go to points | `runtime/lua/paw/defaults/lanes.lua:347` |
| No key moves the cursor by less than a grid step | search of `runtime/lua/paw/defaults/` |

### 2.2 Things in a sound

| Fact | Where |
| --- | --- |
| `paw.api.measure_onsets` gives each onset with a time in seconds of the file and a strength from 0 to 1 | ADR 0186, `crates/paw-measure/src/onsets.rs:48` |
| The onsets of a sensitivity `s` are the onsets of sensitivity 1 with a strength of `10^(-3 s)` or more. A change of the sensitivity needs no new job | `crates/paw-measure/src/onsets.rs:241`, `runtime/lua/paw/onset_markers.tl:123` |
| `:clip.warp onsets` puts a warp marker at each hit. The default sensitivity is 0.5 | `runtime/lua/paw/defaults/clips.lua:991`, `runtime/lua/paw/onset_markers.tl:45` |
| `gw` `gW` put and remove a warp marker at the cursor | `runtime/lua/paw/defaults/keys.lua:748` |
| The piano roll has phrases: notes with no rest longer than `paw.opt.phrase_rest`, half a beat | `runtime/lua/paw/note_objects.tl:47`, `runtime/lua/paw/options.tl:212` |
| The engine fades the cut edge of a clip, so a cut makes no click | `crates/paw-engine/src/clip.rs:245`, `crates/paw-core/src/sync/clips.rs:275` |
| paw-measure has no pitch tracker | `crates/paw-measure/src/` (six files, none for pitch) |

### 2.3 How views open and return

| Fact | Where |
| --- | --- |
| `Enter` on a clip runs `clip.edit`. A clip of a subproject enters a scope, and the message says that `zw` returns | `runtime/lua/paw/defaults/keys.lua:741`, `runtime/lua/paw/defaults/clips.lua:1055` |
| An audio clip has no editor: `Enter` gives a message | `runtime/lua/paw/editor.tl:535` |
| `paw.opt.roll_open` is `replace` or `split`. With `replace` the editor takes the window, and the window keeps what it showed in `win.alt` | `runtime/lua/paw/ui.tl:705`, `runtime/lua/paw/layout.tl:2300` |
| `Ctrl-^` shows the alternate of the window | `runtime/lua/paw/defaults/sizes.lua:95` |
| `Ctrl-w p` gives the keys to the window before. In the only window of a tab it leaves the editor | `runtime/lua/paw/layout.tl:2148` |
| `Ctrl-w c` and `:q` in the only window leave the editor too | `runtime/lua/paw/layout.tl:2087` |
| `<Space>vp` shows or hides the roll. `<Space>mm` and `<Space>dd` do the same for the mixer and the devices view | `runtime/lua/paw/defaults/keys.lua:258`, `runtime/lua/paw/defaults/keys.lua:274` |
| `Esc` never leaves a view. A second `Esc` in 2 seconds of the clock says `<C-w>p goes back to the window before, :q closes this one` | `runtime/lua/paw/keymap.tl:1910` |
| In the roll, `Enter` adds or removes a note | `runtime/lua/paw/defaults/keys.lua:1298` |
| `zn` and a motion enters a scope, `zw` goes up one level, `zW` to the song. They are jumps: `Ctrl-o` returns | `runtime/lua/paw/defaults/keys.lua:440`, `runtime/lua/paw/scope.tl:1308` |
| The open of an editor puts no place on the jump list | no call of `push_jump` in `editor.tl`, `ui.tl`, `layout.tl` or `pianoroll.tl` |
| The page of the roll names `Ctrl-^` as the return. 11 pages of the docs name the key | `docs/reference/piano-roll.md`, a search of `docs/` and the READMEs |

## 3. The problems that the facts show

**P1. The step does not follow what the user sees.** The grid and the
zoom are two controls. At 0.125 columns for a beat, a step of one beat
is 1/8 of a column, so eight presses of `l` move the cursor one column.
At 64 columns for a beat, one press moves 64 columns, and the user
cannot put the cursor on the cells between.

**P2. The reach of the keys stops far above a sample.** From the grid
of the start, the finest grid that `z[` gives is 1/32 of a beat, which
is 15.6 ms at 120 bpm. The option takes no value under 1/128 of a beat.

The largest zoom gives a column of 7.8 ms at 120 bpm. An attack of a
drum is 1 to 5 ms. The first design of the audio clip view kept both
limits.

**P3. A sound has no notes.** The first design gave `w` `b` `e` a level
gate: a hit starts where the level goes over a gate, 24 dB under the
loudest block. The gate finds drum hits. It finds one long hit in a legato guitar
line, in a sung phrase and in a pad.

The first design had no control for a sound with too many hits, and it
did not use the onsets of ADR 0186.

**P4. The eye is weak in a terminal.** A window of 115 columns shows a
clip of 10 seconds at 87 ms for each column. The user cannot see an
attack at that scale. The first design gave no key that plays the sound
at the cursor.

**P5. The docs teach the weakest of five ways out.** A scope returns
with `zw`. An editor returns with `Ctrl-^`, `Ctrl-w p`, `Ctrl-w c`,
`:q` or `<Space>vp`.

`Ctrl-^` is the alternate file of Vim. It names a swap of two buffers,
not a return. It needs Ctrl and Shift on a US keyboard, and on many
other layouts `^` is a dead key. It also gives no hint of where it
goes.

**P6. The same class of key has three implementations.** The arrange
view, the roll and the curve editor each walk their own grid. The
curve editor is not on ticks. A fourth view must not add a fourth walk.

## 4. How other programs do it

The table gives what I know. A cell with "not sure" is from memory and
needs a check before a public page cites it.

| Program | The step of the cursor | Things in the sound | How an editor opens and returns |
| --- | --- | --- | --- |
| Vim | One character. `w` words, `W` text between blanks, `{` `}` paragraphs, `gj` `gk` screen lines | None | `Ctrl-]` follows a tag and `Ctrl-t` returns. `gf` opens a file and `Ctrl-o` returns. `Ctrl-^` swaps two buffers. `-` goes up in the file lists of `netrw` and oil.nvim |
| Kakoune, Helix | The cursor is a selection of one character or more. Each motion selects. The verb comes after | None | Buffers, as Vim |
| REAPER | The arrow keys move the edit cursor one pixel, so the zoom gives the precision. Other actions move by a grid step or a beat (not sure of each default) | `Tab` goes to the next transient. A sensitivity setting gives more or fewer. Dynamic split cuts at transients or at silence | Audio has no editor: the user zooms the arrange view. The MIDI editor is a window that the user closes |
| Pro Tools | The grid and the nudge value are two settings. Keys nudge by the nudge value | `Tab` goes to clip edges. With Tab to Transient on, to transients. Beat Detective has a sensitivity slider, and the marks show while it moves. Strip Silence cuts by level | Audio is edited in the Edit window. A zoom toggle goes in and returns |
| Ableton Live | The grid adapts to the zoom at the start. The user can fix it. The arrow keys move by the grid | Transients show as marks over the waveform. Warp markers snap to them. Slices come from transients | The clip view is a panel under the arrangement. It does not replace it |
| Bitwig | An adaptive grid, as Live (not sure of the default) | Onsets show in the audio editor, and the user can add, move and remove them | A detail editor panel |
| Logic | The snap value Smart follows the zoom | Transient marks in the file editor. Strip Silence. Flex Pitch finds notes | Editors are a panel that a key shows and hides (not sure of each key) |
| Audacity, `ocenaudio` | One view. The arrow keys move a small amount that follows the zoom (not sure of the unit) | Labels. Label Sounds makes labels by level | No second view |
| Melodyne | The arrow keys go from note to note | Notes from a pitch tracker, with an algorithm for each material. The user edits the separations | One view |
| Trackers | Time is rows. The cursor is on a cell. An edit step says how far the cursor goes after a note | None. The sample editor has a range and loop points | The sample editor is its own screen |
| Premiere, DaVinci Resolve | The atom is a frame. The arrow keys move one frame, with Shift more. Up and Down go to the edits | `J` `K` `L` play back, stop and forward, and a second press doubles the speed. Each frame step plays its sound | A clip opens in a viewer beside the timeline |

Four results come from the table.

- Two families exist for the step. One family has a grid that follows
  the zoom (Live, Bitwig, Logic). The other moves by a pixel (REAPER,
  Audacity). In both, the zoom gives the precision. No program in the
  table makes the user change two controls to move at the scale of
  the screen. Only Pro Tools has a nudge value apart from the grid.
- Each program that finds transients gives a sensitivity, and shows the
  marks while the sensitivity changes.
- The programs that edit pitched sound well find notes by pitch
  (Melodyne, Flex Pitch), not by level. Level and spectral flux are a
  first step only.
- Video editors, and each sampler with slices, play the sound at the
  place of the cursor. The ear finds the place, and the picture helps.

## 5. Question 1: steps, zoom, fine moves and counts

### 5.1 The options

| Option | What `l` does | For | Against |
| --- | --- | --- | --- |
| A. A fixed grid step (today) | One step of a grid that the zoom does not change | `4l` is always the same time. Macros repeat | P1 and P2. Two controls for one need. A sound that is not in tempo has no useful grid |
| B. One column | One cell of the screen, as one character in Vim | The cursor always moves. One control | A column is not always a round value: `zoom fit` gives any number. A place is not on a line that the ruler shows |
| C. A step that follows the zoom | The finest round value that is one or two columns wide | The cursor always moves. Each place is a round value on a line. One control. Live, Bitwig and Logic do it | `4l` gives a different time at a different zoom. A macro must set the grid |
| D. A span cursor (Kakoune) | The cursor is a slice or a cell, and each motion selects | The user sees what an operator takes | A split, a trim, a fade and a warp marker need a point. It replaces the grammar that the owner approved for the roll |
| E. Fine keys with a second value (Pro Tools) | `l` is a grid step, and two more keys move by a nudge value | Precision with no change of the picture | A second setting to learn. Each free pair of keys has a cost (5.3) |

### 5.2 The recommendation: one step, and the zoom makes it fine

`h` `l` move one step in each view with time. The step is the grid of
the window. The grid has two kinds of setting.

- **`auto`.** The step is the finest value of the ladder whose cell is
  at least the width of the window's step: one column in the audio clip
  view, two columns in the arrange view. The ladder goes from 8 bars
  down to 1/4096 of a beat, each value half of the one before. 1/4096
  of a beat is 15 ticks: 0.12 ms at 120 bpm, about 6 samples at 48 kHz.
  Lines start again at each bar, as today (ADR 0036).
- **A fixed value.** A note value, a triplet, `bar`, `frame` or a time,
  as today. The zoom does not change it.

The table gives what one `l` does at each zoom.

| Zoom | `auto`, the audio clip view (one column) | `auto`, the arrange view (two columns) | Fixed at 1/16 |
| --- | --- | --- | --- |
| 0.125 columns for a beat | 2 bars | 4 bars | 1/16: 32 presses for one column. The status line warns |
| 2 columns for a beat (the start) | a 1/8 note | 1 beat, as today | 1/16: half a column |
| 16 columns for a beat | a 1/64 note | a 1/32 note | 1/16: 4 columns |
| 512 columns for a beat | 0.98 ms at 120 bpm | 1.95 ms | 1/16: 128 columns |
| 4096 columns for a beat | 0.12 ms: the end of the ladder | 0.24 ms | 1/16: 1024 columns |

The answers to the owner's question follow.

- `h` moves one step, not one column. With `auto`, a step is one or two
  columns at each zoom, so the cursor moves each time and stops on a
  round value.
- A fixed step can be less than a column. Then the tick moves and the
  column does not. The status line gives the grid in the warn style
  with the count, `grid 1/64 · 4 a column`, and the position in the
  window bar changes at each press.
- A fixed step can be many columns. Then `l` goes that far, and the
  view scrolls. That is what a grid of `bar` is for.
- `z[` and `z]` make the step finer and coarser in both kinds. On a
  fixed value they halve and double it, as today. On `auto` they change
  the width of the step by one place of the ladder, from 1/8 of a
  column to 8 columns, and the setting stays `auto`. Today they end
  `auto`.
- The status line gives the step: `step 1/16` for a fixed value,
  `step ~1/16` for `auto`, and a time under a 1/64 note: `step ~2 ms`.
- The defaults: `auto` in the arrange view, the audio clip view and
  the curve editor. A note value in the piano roll, the drum grid and
  the score, where a step is a note that the user writes.

The zoom of the audio clip view goes to 4096 columns for a beat. The
arrange view and the roll keep 64.

### 5.3 Fine moves under the step

The recommendation has no key of its own for a fine move. The list
gives the ways to a place under the step, in the order of use.

1. `w` `b` `e` and the marks go to exact places (ADR 0036, rule 2).
   Most cuts are at the start of a slice, and need no fine move.
2. `Enter` on a slice zooms to it (see "`Enter` in an editor"). The
   step is then about 1/90 of the slice. `Backspace` gives the picture
   before.
3. `zi` halves the step. `3zi` makes it 1/8.
4. `z[` halves the step and keeps the picture. The cursor then moves
   under a column, the readout gives the place, and the ear checks it.

A pair of fine keys is option E. I examined each free pair.

| Pair | State today | Why not |
| --- | --- | --- |
| `Alt-h` `Alt-l` | Shorter and longer, in the key rule | Taken |
| `gh` `gl` | `gh` plays the pitch, `gl` is the loop operator | Taken |
| `,` `;` | Free in normal mode | `,` keeps the primary member in visual mode, where a fine move is needed too |
| `t` `T`, `f` `F` | Free in the views with time | A find in Vim, in text buffers and in the score. One direction needs Shift |
| `Ctrl-h` `Ctrl-l` | `Ctrl-l` draws the screen again | Many terminals send Backspace for `Ctrl-h` |
| Shift and the arrows | Free | No key on the home row |
| `{` `}` | Free in the views with time. The score uses them for octaves | A paragraph in Vim: the scale is the opposite. They are the least bad pair |

The prototype has `{` `}` as a fine move of 1/8 of a step, so that the
owner can compare the three ways with the hands. Owner question 4.

### 5.4 Counts and far moves

- A count multiplies each motion: `5l` five steps, `3w` three slices,
  `2W` two bars, `2)f` two phrases. `d3w` and `v3w` take that time.
- `9|` and `:9` go to bar 9, as today. In the audio clip view the bars
  are the bars of the song.
- `Ctrl-f` and `Ctrl-b` are free in each view with time. They move the
  cursor and the view one window later and earlier, as a page in Vim.
- `0` is the start of the clip, `^` the first sound, `$` the end of the
  clip. `^` is the first non-blank of Vim: the start of the first slice.

## 6. Question 2: the words of a sound

### 6.1 The options

| Option | What `w` stops at | For | Against |
| --- | --- | --- | --- |
| A. A level gate (the first design) | Where the level goes over a gate | Small. From the summary of peaks. Good for drums | One hit for a legato line, a phrase or a pad. No control |
| B. Onsets with a sensitivity (ADR 0186) | Each onset that is strong enough | It exists. It finds soft attacks at a high sensitivity. The strength gives an order | A sustained sound has none. A dense sound has too many. A slow attack has no exact place |
| C. Silence only | Where loud sound starts after a rest | Each material has loud parts and rests. Pro Tools and Logic have it as Strip Silence | Too coarse inside a phrase |
| D. Notes by pitch (Melodyne) | Each change of the pitch | The right unit for a voice, a bass or a lead line | No pitch tracker in paw. It fails on chords and drums |
| E. Only the marks of the user and the warp markers | What the user put | No analysis that can be wrong | The user must do all the work first |
| F. Layers: C always, B by a detail that the user changes, E beside them, D later | See 6.2 | Each material has a level that works. The control is live | Three ideas to learn: phrase, slice, detail |

### 6.2 The recommendation: phrases, slices and a detail

**A phrase** is a stretch of loud sound with no rest longer than
`paw.opt.phrase_rest`. Loud is over the gate: 24 dB under the loudest
part of the clip. The option is the one that ends a phrase of notes in
the piano roll, so one word has one meaning.

A phrase takes its attack and its decay with it. Its start goes back,
and its end goes on, while the level still falls, down to the floor: 48
dB under the loudest part. So a cut at an edge of a phrase cuts no
attack and no tail.

**A gap** is what is between two phrases. A breath is in a gap. With
the cursor in a gap, `in` and `ip` take the gap, as `iw` on blanks
takes the blanks in Vim. So `dip` on a breath deletes the breath.

**A slice** starts at each start of a phrase, and at each onset whose
strength is enough for the detail of the window. A slice ends where its
sound goes under the floor, or at the next slice. A start of a phrase is
always a start of a slice, as a start of a `WORD` in Vim is always a
start of a word.

**The detail** is a number from 0 to 1 in steps of 0.1. It is the
sensitivity of ADR 0186. It is state of the window, as the zoom is.

| Keys | Effect |
| --- | --- |
| `w` `b` | The start of the next slice, and of this slice or the one before |
| `e` | The last step before the end of the sound of the slice. After an operator, the exact end |
| `)f` `(f` | The start of the next phrase, and of this phrase or the one before, as in the piano roll |
| `zr` `zm` | More slices and fewer: the detail up and down by 0.1. A count gives the steps |
| `zR` `zM` | Each onset (detail 1). Phrases only (detail 0) |
| `in` `an` | The slice: its sound. The slice up to the next slice. `3in` takes three. In a gap: the gap |
| `ip` `ap` | The phrase. The phrase with the gap after it. In a gap: the gap |
| `ib` `ir` `ar` `ie` | The bar, the region, the whole clip, as in the piano roll |
| `gh` | Plays the slice from the cursor. In visual mode, the selection |

The band over the waveform shows each onset. An onset that the detail
takes is bright, and the others are dim. So the user sees what `zr`
will add before the key. After `zr` or `zm` the message gives the
count: `24 slices in loop (detail 0.6)`.

The names follow the piano roll. There `w` goes to notes and the object
is `in`. A slice is the note of a sound, so the audio clip view uses
the same letters. The roll already has `zR` and `zM` for all rows and
the fewest rows. In the arrange view `zr` and `zm` fold regions by
level. In each view they mean more detail and less detail.

### 6.3 Where a slice starts: the foot of the attack

The measurement puts an onset where the energy rises most. For a drum
that is the start. For a swell of 400 ms it is in the middle of the
rise, and a split there leaves the start of the note on the slice
before.

So a slice starts at the **foot**: from the onset, go back while the
level still falls, not more than 500 ms and not past the slice before.
It is the rule of the edge of a phrase. For a drum hit the foot is 1 to
3 ms before the onset. For a legato note the level does not fall, so
the foot is the onset.

When the samples are in memory, the foot goes to the zero of the sound
at or before it. `:clip.warp onsets` keeps the measured onset, because
a warp marker is where the ear hears the beat. I am not sure that 500
ms is the right bound. The prototype shows both places.

### 6.4 When the sound has none, or too many

| Material | What happens | What the user does |
| --- | --- | --- |
| A drum loop | Each hit is a slice at the default detail of 0.5 | Nothing. A ghost note comes with `zr`. A flam gives two slices: `zm` joins them |
| Plucked notes with firm attacks | Each note is a slice | Nothing |
| Soft attacks | Weak onsets: bright only at a high detail | `zr` |
| Legato notes | A change of pitch gives a weak onset or none. I am not sure how many the spectral flux finds: it needs a measurement on real takes | `zr`. Then the steps and the ear. Then a mark (`ma`), which `)'` finds again. Later, a pitch tracker (owner question 11) |
| A voice | Phrases are sure. Consonants give onsets. A vowel that follows a vowel is as a legato note | `)f` for phrases, `w` in a phrase, `zr` for more |
| A breath | It is under the gate, so it is in the gap between two phrases. A breath that goes into its note with no fall of the level is the start of the phrase | `dip` in the gap deletes it. Else `v`, the steps and `d` |
| A sustained note, a pad | One slice. `w` goes to the next slice, which can be the end of the clip | `e` goes to the end of its sound. `h` `l`, `W` `B` and the ear find a place inside it |
| A dense sound: fast strums, a full mix | Too many onsets at 0.5 | `zm`, down to `zM`: phrases only |
| Silence, or a clip with one level | No slice but the clip | `w` goes to the end of the clip, as `w` goes to the end of the last clip in the arrange view |

`w` never fails without a place to go. The end of the clip is the last
stop. A motion that cannot move gives no message (ADR 0154).

### 6.5 The other sources

- **The marks of the song** are the stops that the user makes. `ma`
  puts one at the cursor, and `)'` `('` go to them. Nothing new.
- **The cue points of a file** become marks at the import (ADR 0122,
  proposed). `)'` finds them.
- **The warp markers** of a clip are not slices. They have their own
  row and their own list keys in the later ticket of warp markers.
- **A pitch tracker** can give onsets of a second kind later. The
  slices then take them with no change of a key.

### 6.6 The ear

`gh` plays the slice from the cursor. `paw.opt.audition_moves` plays a
short piece at each move while the song does not play:

- after `h` `l`: the length of the step, from 30 ms to 250 ms;
- after `w` `b` `e` `)f` `(f` and a mark: the first 250 ms.

It is on in the audio clip view and off in the other views. `\a` turns
it over. The piece plays through the part, so the user hears the
devices of the part.

## 7. Question 3: how views open and return

### 7.1 The options for the return

| Option | For | Against |
| --- | --- | --- |
| `Ctrl-^` (today, ADR 0049) | It is Vim | P5. A swap, not a return. Hard to type |
| `Esc` | Each musician tries it first | The key rule: `Esc` cancels and never leaves. A user of a modal program presses `Esc` many times |
| `q` | Pages close on `q` | `q` records a macro in each view |
| `-` (oil.nvim) | The text buffers of paw have it | `-` is the main value down in each view |
| `Ctrl-o` (the jump list) | Vim users return from `gf` and `gd` with it. `Ctrl-i` goes in again | It walks each jump that the user made in the editor first. It is history, not "out" |
| `Ctrl-t` (the tag stack) | The exact pair of `Ctrl-]` in Vim | Few users know it. One more chord |
| `zw` (widen) | It is the return from a scope today | Two keys. A new user does not find it |
| The key that opened it (`<Space>vp`) | `<Space>mm` and `<Space>dd` work so | `Enter` opened the editor, and `Enter` is an edit in the roll |
| `Backspace` | The pair of `Enter` on each keyboard and layout. File managers and browsers use it for "back". Free in normal mode | New for a Vim user, where it is `h`. A press by mistake leaves the editor: `Enter` returns with the cursor as it was |

### 7.2 The recommendation: each window has a path

A window shows a path, for example `Song › Drums › loop`. The window
bar draws it. A level of the path is a scope, an editor or a zoom.

| Move | Keys | Rule |
| --- | --- | --- |
| In | `Enter` | Goes into the thing under the cursor, in this window. A clip opens in its default editor. A clip of a subproject enters its scope. A lane row opens its curve. A slice of an audio clip fills the window |
| In, from each view | `<Space>ce` | Opens the editor of the clip at the cursor of the arrange view. The leader rule: the clip, then edit. In the editor, the same key comes out, as `<Space>mm` hides the mixer |
| Out | `Backspace`, `zw` | One level up the path. The window shows what it showed, with the scroll and the zoom of that level. When the editor is in a window of its own, the keys go to the window that they came from |
| Out to the top | `zW` | The song |
| Back | `Ctrl-o` `Ctrl-i` | In and out are jumps, so the jump list returns and goes in again, as after `gf` in Vim |
| Across | `\v` | Another editor of the same clip in this window (ADR 0096). No change |
| Beside | `Ctrl-w s` then `Enter`, or `editor_open = "split"` | Both views show. `paw.opt.roll_open` gets the name `editor_open`, because it is for each editor |
| Never | `Esc` | Cancels and stays. The second `Esc` names the key and the place: `Backspace goes out to Song` |

`Backspace` is a key of normal mode only. In insert mode and grab mode
it takes back the last key, as today. In visual mode it takes out the
primary member, as today. `Ctrl-^`, `Ctrl-w p`, `Ctrl-w c` and `:q`
keep what they do in Vim. No page teaches them as the return.

One command, `view.out`, drops the last level of the path of the
window:

- a zoom level goes, and the window has the zoom and the scroll of
  before;
- an editor that opened in place goes, and the window shows what it
  showed (`paw.layout.leave_editor`);
- a scope goes, as with `widen`.

When the path has no level to drop, and the keys came from another
window, the keys return to that window (`paw.layout.back`). In a window
that shows the song, the command says `this window shows the song`.

### 7.3 `Enter` in an editor

The roll is a leaf: a note has nothing inside. `Enter` keeps its
meaning there and adds or removes a note.

In the audio clip view, `Enter` on a slice makes the slice fill the
window, with a margin of 1/8 of the width on each side. The path gets a
level: `Song › Drums › loop › slice 3`. In visual mode, `Enter` does
the same for the selection. `Backspace` gives the picture before. In a
window that the slice fills already, `Enter` says `nothing smaller
here: zr gives more slices`.

The pair is the zoom toggle of Pro Tools and Audacity, on the keys that
the user knows from the level above. Owner question 2.

### 7.4 The time of the cursor goes in and out

A seat has one time cursor. A move in or out keeps its time. After
`Backspace` from bar 12 of a clip, the arrange view has its cursor at
bar 12, with the scroll that it had if the cursor is in sight. The
place before the `Enter` is on the jump list, so `Ctrl-o` and `''` go
there.

ADR 0049 says that the arrange view gets its own cursor back. The rule
was right for a swap of two buffers. For a path it is wrong: the user
went in to find a place, and comes out at that place.
`<Space><Space>` then plays from the same time at each level. Owner
question 6.

## 8. The grammar of time, as a reference

### 8.1 The cursor

- The cursor is one exact tick (ADR 0035, ADR 0036). No change.
- The screen draws it as the cell of its step. Off a line it is one
  amber column, and the status line gives the offset. No change.
- In the audio clip view the window bar also gives the time in the
  file. Under 1 ms for a column, it gives the sample too.
- A span is never the cursor. A span comes from a motion after an
  operator, from a text object or from `v`.

### 8.2 The classes of motion

| Class | Keys | Goes to | Exact or on a line |
| --- | --- | --- | --- |
| Step | `h` `l`, the arrows | The next line of the grid of the window. From off the grid, the first press goes to the line beside the cursor | On a line |
| Thing | `w` `b` `e` | The things of the row: clips (arrange view), notes (roll), points (a curve), slices (audio clip view) | Exact. `e` on the last step |
| Bar | `W` `B` `E` | Bars of the song | Exact |
| List | `)x` `(x` | `)f` phrases, `)'` marks, `)r` regions, `)c` chords or clips | Exact |
| End | `0` `^` `$` | The start, the first thing, the end | Exact |
| Far | `9\|`, `gP`, `Ctrl-f` `Ctrl-b`, `Ctrl-o` `Ctrl-i` | A bar, the playhead, a window of time, a jump | Exact |
| Row | `j` `k` | The same time on the next row. The audio clip view has rows only when it shows a second lane | Keeps the tick |

A count multiplies each of them.

### 8.3 What the `z` keys do to time

| Keys | Effect |
| --- | --- |
| `zi` `zo` | The zoom: twice and half the columns of a beat, about the cursor. With `auto`, the step follows |
| `z[` `z]` | The step: finer and coarser. With `auto`, the width of the step |
| `zr` `zm` `zR` `zM` | The detail of the things: more and fewer slices (audio clip view), levels of folds (arrange view), rows (roll) |
| `zx` | Fits the view to its thing again |
| `zn` and a motion, `zw` `zW` | Into a scope, out, out to the song |
| `zs` `zz` `ze`, `zh` `zl` | Scroll, as today |

### 8.4 Operators, objects and ranges

- An operator with a motion takes the time from the cursor up to the
  place, exact, and the end is not part of it (ADR 0036). `dw` removes
  up to the foot of the next slice. `d$` trims the end.
- The objects of time: `in` `an` (a note, a slice), `ic` `ac` (a chord,
  a clip), `ip` `ap` (a phrase), `ib` (a bar), `ir` `ar` (a region),
  `ie` (all of it). An object gives its exact edges.
- `v` selects time from the cell of the cursor, and it includes the
  cell under the cursor, as today. So `vw` takes one step of the next
  slice, as `vw` in Vim takes one character of the next word. `ve`,
  `vin` and `vip` end at the thing. `o` goes to the other end.
- Each edit that makes a new thing starts at the exact tick of the
  cursor. Only `=` puts a thing on the grid (ADR 0036).

### 8.5 The views

The rule is in "The recommendation: each window has a path": `Enter`
in, `Backspace` out, `<Space>ce` from each view, `\v` across, `Esc`
never.

## 9. What changes in the views of today, and the cost

S is under a day of an agent, M is one to three days, L is more.

| Change | Where | Cost |
| --- | --- | --- |
| `Backspace` in normal mode runs `view.out`. `zw` runs it too | `defaults/keys.lua`, `layout.tl`, `scope.tl` | S |
| The second `Esc` names `Backspace` and the place. It counts keys, not the clock | `keymap.tl:1910` | S |
| The window bar of an editor starts with the path | the roll title, the event list, the curve editor | S |
| `<Space>ce` opens and leaves the editor of the clip. `<Space>vp` stays for the roll | `defaults/keys.lua` | S |
| `roll_open` gets the name `editor_open` | 15 files | S |
| The open and the leave of an editor are jumps | `ui.tl:705`, `layout.tl:2346` | S |
| The docs teach `Backspace`: 11 pages. The tests of the return: 8 files, 15 lines keep `Ctrl-^` as the alternate and add `Backspace` | `docs/reference/`, `tests/` | S |
| One time cursor in and out of the roll: the roll takes the tick of the seat at the open and gives it at the leave | `pianoroll.tl`, the tests of the open | M |
| The ladder of `auto` goes from 8 bars to 15 ticks. `z[` `z]` on `auto` change the width and keep `auto` | `timegrid.tl:509`, `defaults/views.lua:95` | S |
| The status line gives `step`, the mark `~` and the warn style | the status line | S |
| The arrange view starts with `auto`. At the zoom of the start the step is 1 beat, as today. 32 test files name `opt.grid`: a test that changes the zoom and then presses `l` must set its grid | `options.tl:147`, tests | M |
| The curve editor walks the grid of `paw.timegrid` in ticks | `views/curve.lua:507` | M. Its own ticket. Not needed for the audio clip view |
| `Ctrl-f` `Ctrl-b` | `defaults/keys.lua` | S |
| The roll: no change of a motion, of insert mode or of grab mode | | None |
| The audio clip view: the slices, the foot, the detail, `gh`, the audition of moves, `Enter` on a slice, a zoom to 4096 | the view of the next ticket | L, in that ticket. The slices need the kept onsets of a file, which the report of the onsets asks for |

The first design of the audio clip view changes in these points: the
slices come from the onsets, and the level gate gives only the phrases,
the step is `auto` at one column, the zoom goes to 4096, `Backspace`
returns, `zr` `zm` and `gh` exist, and the objects `in` `ip` exist. Its
painter, its peaks, its cost bounds and its edits stay.

## 10. What I am not sure of

- How many legato note starts the spectral flux finds on real takes of
  a voice and a guitar. The prototype uses made sounds. A measurement
  on five real takes must come before the build of the slices.
- The bound of 500 ms for the foot, the gate of 24 dB and the floor of
  48 dB. A loud breath can be over the gate.
- Whether the audition of each step is a help or a noise after an hour
  of work. Only use can tell.
- The cells of the table of other programs that say "not sure".
- The count of test files that a default of `auto` in the arrange view
  changes. The number 32 is the files that name the option, not the
  files that fail.

## 11. Open questions for the owner

1. **The key out.** `Backspace` and `zw`, with `Ctrl-o` as history.
   Recommendation: yes. The other choice is `zw` and `Ctrl-o` only,
   with no new key.
2. **`Enter` on a slice fills the window.** Recommendation: yes, after
   the prototype. The other choice is a key of the `z` family only.
3. **`auto` as the default grid of the arrange view.** Recommendation:
   yes. The step at the zoom of the start does not change.
4. **Fine keys.** Recommendation: none at first. If the prototype shows
   that `z[` and the zoom are too slow for a nudge by ear, `{` `}`
   move 1/8 of a step in each view with time.
5. **The audition of moves is on in the audio clip view.**
   Recommendation: yes, with `\a` to turn it over.
6. **One time cursor in and out, also for the roll.** Recommendation:
   yes. It changes one sentence of ADR 0049.
7. **The letters of a slice.** `in` `an`, as the note of the roll.
   Recommendation: yes. The other choice is `iw` `aw`, as in Vim.
8. **`<Space>ce`.** Recommendation: yes, and `<Space>vp` stays. The
   other choice is `<Space>cc`, by the pattern of `<Space>mm`.
9. **`roll_open` becomes `editor_open`.** Recommendation: yes, with no
   old name, because paw has no release yet.
10. **A slice starts at the foot, and a warp marker at the measured
    onset.** Recommendation: yes, after the prototype.
11. **A pitch tracker for legato lines.** Recommendation: a later
    ticket in paw-measure, after the measurement on real takes.
