---
id: doc-1
title: >-
  The time grammar: cursor, grid, the slices of a sound, and how views open and
  return
type: specification
created_date: '2026-12-16T08:13:00Z'
---
# The time grammar: cursor, grid, the slices of a sound, and how views open and return

Superseded by architecture/decisions/0188 (2026-12-16). The ADR holds the decisions. This page keeps the reasons and the details for the build.

- Status: design, for the owner. No product code.
- Date: 2026-12-16. Base: main at be997876.
- Ticket: TASK-858 (m-27). Proposed ADR: 0188.
- Prototype: the design doc "Prototype spec: the audio clip view under
  the time grammar" (doc-2 on this branch).

The first design of the audio clip view (doc-1 of the branch
`task-237.1-audio-clip-view`, proposed ADR 0185) is an input. The time
grammar does not take its choices as given. The part "What changes in
the views of today" lists the decisions of ADR 0185 that the time
grammar replaces.

## 1. The problem

paw is modal, as Vim is. In every view, `h j k l w b e 0 ^ $ gg G` only
move (`docs/reference/key-rule.md`). Text is discrete: a cursor rests on
a character. Sound is continuous. The owner asks three questions:

1. How do discrete keys move a cursor in continuous time? The grid, the
   zoom, moves finer than the grid, counts, and moves to musical things
   and to things in the sound.
2. What are the "words" of a sound that `w` `b` `e` move over? A drum
   loop has hits. A guitar has soft attacks and legato notes. A voice has
   consonants, vowels, breaths and long held notes. A pad has no clear
   attack. What do the keys do when a sound has no words, or too many?
3. How does a view open, return and switch? The first design used
   `Ctrl-^` to return from the audio clip view, and the owner finds it
   weird.

The answer applies to each time view. The time views are the arrange
view (A), the piano roll (R), the curve lanes, the curve editor, and the
audio clip view.

## 2. The facts of today

### 2.1 The cursor, the grid and the motions in each view

| View | Fact | Where |
| --- | --- | --- |
| A | The cursor of the seat: a part, a lane row, a tick (61 440 to a beat) and the tick that a move asked for (`want`). | `crates/paw-core/src/view_state.rs:71-85` |
| A | `h` `l` run the Lua commands `cursor.right` and `cursor.left`: the next grid line, or the line before. The kernel does not have them. | `runtime/lua/paw/defaults/cursor.lua:23-31`, `runtime/lua/paw/motion.tl:45-65`, `crates/paw-core/src/keymap/actions.rs:124-144` |
| A | The grid is `paw.opt.grid`, 1 beat by default. | `runtime/lua/paw/options.tl:147` |
| A | The zoom is the columns of a beat of the seat: 2 by default, from 0.125 to 64. `zi` `zo` are kernel actions. | `crates/paw-core/src/view_state/zoom.rs:73-99`, `crates/paw-core/src/keymap/actions.rs:38-39` |
| A | So `l` moves 2 columns at the default zoom, 1/8 of a column at 0.125 (8 presses for one column), and 64 columns at 64. | from the two lines above |
| A | The grid `auto` exists: the finest power of two from a 1/64 note to a whole note whose cell is 2 columns or more. It is not the default, and it stops at a whole note. | `runtime/lua/paw/timegrid.tl:28`, `timegrid.tl:509-520` |
| A | `z[` `z]` run `grid by=0.5` and `grid by=2`. On `auto`, the command sets a fixed step, so `auto` is lost. | `runtime/lua/paw/defaults/keys.lua:341-342`, `runtime/lua/paw/defaults/views.lua:95-104` |
| A | On the grid, the cursor covers its grid cell. Off the grid, it is one column in `CursorOff`. | `runtime/lua/paw/views/arrange.tl:612-625` |
| A | `w` `b`: the clip starts of the part, and the end of the last clip. `e`: the last grid line before the end of the clip, with a reach to the exact end for an operator. | `defaults/cursor.lua:77-117`, kernel copy `keymap/actions.rs:172-185` |
| A | `W` `B` `E` the bars. `0` `^` `$` the start of the song, the first clip, the end of the last clip. | `defaults/cursor.lua:32-76`, `cursor.lua:118-129` |
| A, lane rows | `w` `b` go from point to point. | `runtime/lua/paw/defaults/lanes.lua:347-348` |
| R | Each window has its own cursor: a pitch, a tick and `want`. It is not the cursor of the seat. | `crates/paw-core/src/view_state/roll.rs:87-101` |
| R | `h` `l` `j` `k` are kernel motions on the note grid: `paw.opt.note_grid` (1/4 beat) at `note_zoom` (8 columns a beat), so 2 columns a step. Each window keeps its zoom (ADR 0106). | `crates/paw-core/src/keymap/roll.rs:41-62`, `options.tl:207-210` |
| R | `w` `b` `e` go to notes, in Lua. `0` `^` `$` the start of the clip, the first note, the end of the clip. | `defaults/keys.lua:943-950` |
| R | The roll opens with its cursor at the start of the clip. It plays from its own cursor. | `runtime/lua/paw/views/pianoroll.tl:604-627` |
| Curve editor | The cursor and the grid are float beats in the window state. `h` `l` do their own arithmetic with an epsilon, not `paw.timegrid`. | `runtime/lua/paw/views/curve.lua:75`, `curve.lua:506-516` |
| Curve editor | `w` `b` `e` go from point to point, and `e` is the same as `w`. `0` `$` the first and the last point. | `curve.lua:1357-1361` |

### 2.2 Sound

| Fact | Where |
| --- | --- |
| `Enter` on an audio clip says "no editor for kind audio". | `runtime/lua/paw/editor.tl:535-545` |
| `paw.api.measure_onsets` finds onsets by spectral flux in a job. Each onset has a time in seconds of the file and a strength from 0 to 1. | ADR 0186, `crates/paw-measure/src/onsets.rs:50-53` |
| `:clip.warp onsets` keeps one measurement at sensitivity 1 for each clip and keeps an onset when its strength is at least 10^(-3 * sensitivity). The default sensitivity is 0.5. | `runtime/lua/paw/onset_markers.tl:1-7`, `onset_markers.tl:45` |
| `gw` puts a warp marker at the cursor. | `defaults/keys.lua:748` |
| The first design adds a second detector, `peaks::Hits`, by level from the peak summary. | ADR 0185 (proposed), decision 6 |

### 2.3 How a view opens and returns

| Fact | Where |
| --- | --- |
| `Enter` calls `paw.editor.open`, then `paw.ui.edit`. With `roll_open = "replace"`, the editor shows in this window, and the window remembers the view before. | `runtime/lua/paw/editor.tl:535-566`, `runtime/lua/paw/ui.tl:700-713` |
| `Ctrl-^` shows what this window showed before, as `:b #` in Vim. | `runtime/lua/paw/defaults/sizes.lua:95`, `runtime/lua/paw/layout.tl:2350-2365` |
| `Ctrl-w c` in the only window gives the window back to the view before. | `layout.tl:2344-2348`, `docs/reference/keys.md:421` |
| `Ctrl-w p` in the only window shows the arrange view again. | `docs/reference/piano-roll.md:27` |
| `<Space>vp` shows or hides the piano roll on the clip under the cursor. | `defaults/keys.lua:274` |
| `E` in R shows the event list in the same window, and `Ctrl-^` returns. `\v` chooses another editor of the clip. | `docs/reference/piano-roll.md:22-23` |
| `zw` goes up one level of scope and `zW` to the song. The devices view uses `zw` for "the whole chain again". The arrange view writes `zw: the song` at the end of a scope. | `defaults/keys.lua:458-459`, `runtime/lua/paw/views/devices_keys.tl:715-716`, `views/arrange.tl:2727-2728` |
| `Enter` on a clip of a subproject enters it, as `znn` does. | `docs/reference/narrowing.md:18` |
| `Esc` never leaves a view. A second `Esc` says how to leave. | `docs/reference/key-rule.md:28` |
| ADR 0049: `Ctrl-^` returns to the view before "with its cursor and scroll as they were". | ADR 0049 |

### 2.4 Defects that the facts show

- **D1.** The step of `h` `l` does not depend on the zoom. At a far zoom,
  a key can move the cursor and the screen does not show a change. At a
  near zoom, one key jumps many columns.
- **D2.** `auto` exists but stops at a whole note, is not the default,
  and `z[` `z]` remove it.
- **D3.** The curve editor has a second grid arithmetic. ADR 0036 says
  that one module owns the grid.
- **D4.** Two onset detectors are planned: the flux of ADR 0186 and the
  level rule of ADR 0185. They can disagree on the same file.
- **D5.** An editor has five ways out (`Ctrl-^`, `Ctrl-w c`,
  `Ctrl-w p`, `:q`, `<Space>vp`) and no rule says which one is the way
  out. `Ctrl-^` is hard to type on many layouts. On a Spanish layout, `^`
  is a dead key.
- **D6.** The roll opens at the start of the clip, not at the place of
  the arrange cursor. On a long clip, the user must find the place again.

## 3. What other programs do

The table gives what I know of each program. I did not open the
programs for this design, so the column "not sure" names what to check
before a decision depends on it.

| Program | Time and the keys | Things in the sound | Open and return | Not sure |
| --- | --- | --- | --- | --- |
| Vim | `l` moves one character, which is one column. `w` `b` `e` go to word edges. `iw` on white space takes the white space, and `ip` on blank lines takes the blank lines. | | `:e`, `Ctrl-^` (alternate file), `Ctrl-o` (jump back, also across files), `gf`. | |
| Kakoune, Helix | Each motion selects. `w` selects up to the next word. | | `ga` goes to the last buffer. | |
| Emacs | | | `C-x n n` narrows, `C-x n w` widens. paw's `zn` and `zw` come from them. | |
| oil.nvim | | | `Enter` opens a folder, `-` shows the folder above it. paw text buffers use `-` in the same way. | |
| REAPER | Separate actions: move the edit cursor by a grid division, or by one pixel. Snap is a switch. | An action moves the cursor to the next transient. Transient detection has a sensitivity and a threshold. | The MIDI editor is a separate window or docked. A double click on an audio item opens the item properties or an outside editor. | The default key of "next transient". |
| Pro Tools | Grid mode and Slip mode. Nudge by a fixed value. | "Tab to Transient" moves the cursor to the next transient. | No clip editor. The zoom toggle zooms to the selection, and a second press returns. | |
| Ableton Live | The grid follows the zoom (adaptive, from narrowest to widest) or is fixed. Keys make it narrower or wider. | The sample editor shows transients. Slice to a MIDI track uses them. | The clip view is a panel at the bottom. It follows the selected clip. | The names of the adaptive levels. |
| Bitwig | Adaptive grid, as Live. | The audio editor shows onsets. | A detail panel at the bottom, and an edit view. | |
| Logic Pro | Snap "Smart" follows the zoom. | Flex Time detects transients. The audio file editor can go to the next transient. | A double click opens the editor pane at the bottom. Single keys show and hide panes. | The key commands of the transients. |
| Audacity | The arrow keys move the cursor by a small step that depends on the zoom. `,` `.` move by a fixed time. | `Z` moves the selection edges to zero crossings. "Label Sounds" finds sounds and silences. | One view. | The exact step of the arrow keys. |
| ocenaudio | | | One view. | Its keys for the cursor. |
| Melodyne | | Notes are found by pitch and level, so a legato line becomes notes. The user can move the note separations. | A separate window. | Its keys. |
| Trackers (Renoise) | The cursor goes one row. A row is one line of the grid. The lines per beat are the zoom and the grid at once. | The sample editor slices at transients with a sensitivity. | Tabs and function keys switch the editors. | |
| Sonic Visualiser | | Onsets show as a layer of time instants. | | Its keys. |

Lessons:

- **L1.** Most programs make the grid follow the zoom, and trackers join
  the zoom and the grid. A step that the screen does not show is rare.
- **L2.** Every program with audio has "the next transient". None of
  them makes words of a sound beyond transients and silence, except
  Melodyne with pitch.
- **L3.** "Enter, then leave" is the model of `zn` `zw`, oil.nvim and the
  zoom toggle of Pro Tools. A panel that follows the selected clip is the
  model of Live, Bitwig and Logic. paw has both: `roll_open` and
  `<Space>vp`.

## 4. Continuous time and discrete keys

### 4.1 The cursor: a point or a span

| Option | For | Against |
| --- | --- | --- |
| A point (a tick), shown as its cell. paw today. | Splits, fades, marks and new things act at a point. Operators are exclusive and exact (ADR 0036). | A cell is invisible when it is under one column. |
| A span, as Kakoune and Helix | The user sees what an operator takes. | Every other view of paw is verb then object. Two models in one program. |

Recommendation: **a point**, in every view. The cell of the cursor is
the span from the point to the next grid line, as today. Each view
draws the cursor in one of two shapes:

- **A block** over the cell, where the content is a thing with edges:
  clips (A), notes (R). The block rests on the last cell of a thing to
  show its end.
- **A line** of one column at the point, where the view draws content
  under the cursor: the waveform of the audio clip view. The cell shows
  as a band under the ruler.

The shape decides one rule: `e` and `E` go to the end of a thing. A
block rests on the last cell of the thing (today's rule in A and R). A
line rests on the exact end. For both shapes, an operator and `v` take
the thing up to its exact end (the reach of today,
`defaults/cursor.lua:101`).

### 4.2 What `h` and `l` move over

| Option | `l` at a far zoom | `l` at a near zoom | Positions | Counts |
| --- | --- | --- | --- | --- |
| (a) One grid step, fixed (today) | Can move under one column | Can jump many columns | On grid lines | Always the same time |
| (b) One column | Always visible | Always one column | Depend on the zoom: breaks ADR 0035 and 0036 | Depend on the zoom |
| (c) One grid step, and the grid follows the zoom (`auto`) | Always visible | Always 2 to 4 columns | On grid lines | Depend on the zoom |
| (d) As (a), and a step under one column goes to the first line in the next column | Visible | As (a) | On grid lines | Not a count of lines |

Recommendation: **(c) as the default, with (a) on demand, and a guard
for (a).**

1. `h` `l` go to the next grid line, or the line before, as ADR 0036
   says. The grid decides the step. The zoom does not.
2. The default grid of each time view is `auto`. It takes the finest rung
   of one ladder whose cell is at least D columns wide:
   - 16, 8, 4 and 2 bars, and the bar.
   - The note values of the meter down to its beat (1/2 and 1/4 in 4/4).
   - Halves of the beat, down to 1/4096 of a beat (15 ticks, about 0.12
     ms at 120 BPM). 1/4096 is the last power of two that gives a
     whole number of ticks. A view of notes or clips stops at 1/64 of a beat.
   - The triplet grid (`auto t`) uses 2/3 of each rung.
3. D is the density: 1, 2, 4, 8 or 16 columns, and 2 by default. With
   D = 2, `auto` gives 1 beat in A at its default zoom (2 columns a beat)
   and 1/4 beat in R at its default zoom (8 columns a beat). These are
   the defaults of today, so the default screens do not change.
4. `z[` and `z]` make the grid finer and coarser. On `auto` they change
   D and `auto` stays. On a fixed grid they halve and double the value,
   as today.
5. A fixed grid (`:grid 1/16`) stays available. When its cell is under
   one column, the keys and the ruler double the step until the cell is
   one column or more. Each line of the doubled step is a line of the
   fixed grid, so a position on it is on the grid. The status line
   says `grid 1/16 → 1/4 here`.
6. The status line always gives the grid that the keys use:
   `grid auto 1/16`. Below a 1/64 note it gives the step in time at the
   tempo of the cursor: `grid auto 0.98 ms`.

The principle: **a key never stops where the screen cannot show it
apart from where it was.** The grid follows the zoom, so what the user
sees is where the user can go.

### 4.3 Moves finer than the grid

| Option | For | Against |
| --- | --- | --- |
| A key for one column, as the pixel move of REAPER | Fine and visible | No free key obeys the key rule (`Alt-h` `Alt-l` are shorter and longer, `gh` hears, `gl` loops). A position that depends on the zoom. |
| A finer grid with `z[` | No new key | Two keys before the move |
| Zoom in with `zi` | No new key. The grid follows. | Changes the view |
| The things of the sound (`w` `b` `e`) | Exact places that matter: attacks, ends of sound | Only where the sound has them |

Recommendation: no key for a fine step. To move finer, zoom in (`zi`)
or make the grid finer (`z[`). To reach an exact place in the sound,
use the things of the sound (the slices). For any exact place, use the
pointer with `snap` off, or a command (`:cursor.bar`, a mark). The rule
of the content atom stays: an edit of the sound rounds to a sample (ADR
0036, rule 12).

### 4.4 Counts

A count repeats the motion, in every view: `3l` three grid lines, `3w`
three slices, `3)f` three phrases, `2zi` two zoom steps, `2z[` two steps
of the grid. With `auto`, `3l` is three lines of the grid that the
status line shows, so its time depends on the zoom. The risks at the
end of the doc give what that means for macros.

### 4.5 Musical things

| Thing | Keys | Views |
| --- | --- | --- |
| Grid lines (beats at `1/4`) | `h` `l` | all |
| Bars | `W` `B` `E` | all time views |
| Marks | `'a`, `` `a ``, `)'` `('` | all time views (ADR 0067) |
| Regions | `)r` `(r`, `ir` `ar` | A, R, the audio clip view |
| Clip edges, other clips | `w` `b` `e` in A. `0` `$`, and `)z` `(z` to the next clip of the lane, in an editor. | all |
| Warp markers | `)w` `(w` (new) | A on an audio clip, the audio clip view |
| The playhead | `gP` | all |

## 5. The words of a sound

### 5.1 What a sound holds

| Sound | Onsets (flux) | Silence | What a user wants to reach |
| --- | --- | --- | --- |
| Drum loop | Strong and sharp. Ghost notes are weak. | Short or none between hits: decays overlap. | Each hit. Kicks and snares only. |
| Guitar, picked | Medium. A soft pick is weaker. | At rests. | Each note, the start of its attack. |
| Guitar, legato (hammer-on, slide) | Weak or none: the pitch changes, the level does not. | None inside the line. | Each note. A slide has no point to reach. |
| Voice | Consonants give onsets (plosives strong, `l` `r` `n` weak). A vowel from silence gives one. Vibrato can give weak false onsets. | Between phrases. A breath is quiet sound, not silence. | Syllables, phrases, breaths. |
| Held note, pad | One at the start, or none for a slow swell. | Maybe at the end. | The start of the swell, the end of the sound. Inside: the grid. |
| Bass, legato | Weak. | Few. | Notes. Pitch would find them, flux finds few. |

### 5.2 Options

| Option | For | Against |
| --- | --- | --- |
| (a) Onsets only | One method (ADR 0186) | A swell, a slide, a legato line and a pad give no word or a late word |
| (b) Level only (ADR 0185, `peaks::Hits`) | Cheap, from the peak summary | Misses legato and consonants inside a phrase. A second detector (D4). |
| (c) Onsets and silence, in two levels: slices and phrases | Each kind of sound has a fallback. Silence is the white space of sound. | Two thresholds to tune |
| (d) (c) and pitch (notes of a pitch tracker) | Legato lines and bass | paw has no pitch tracker. A derived lane of notes is a later decision. |

Recommendation: **(c) now, and (d) later as one more source.**

### 5.3 Slices and phrases

- **Onset.** A place where a sound starts, from the measurement of ADR
  0186, kept for each file. The view measures each file one time, at
  sensitivity 1, and keeps the result with the file. The sensitivity of
  the window keeps an onset when its strength is at least
  10^(-3 * sensitivity), the rule of `onset_markers.tl`.
- **The foot of an onset.** The measurement places an onset at the
  largest rise of the level. For a slow attack, that is in the middle of
  the rise. The foot is the 1 ms window of the lowest energy in the
  250 ms before the onset, and not before the onset before. The same
  job finds it, from the same windows. For a drum hit, the foot
  and the onset are less than 1 ms apart. For a swell, the foot is where
  the swell starts. A split before a note then keeps all of its attack.
- **Sound and silence.** From the peak summary (the mean square of each
  block of 256 frames). The loud level of a clip is the 95th percentile
  of its block levels. A block is silent when it is more than 45 dB under
  the loud level. A start of sound after 30 ms of silence is always a
  slice start, at any sensitivity. The start of the clip counts as
  silence before it. A start of sound and an onset foot less than 30 ms
  apart give one slice start, at the foot.
- **Slice.** From the foot of an onset (or a start of sound) up to where
  its sound ends: the start of the next slice, or the start of silence,
  whichever comes first. A slice whose loudest block is more than 24 dB
  under the loud level is **quiet**. A breath and room noise are quiet
  slices. The view draws a quiet slice dim. A slice shorter than 30 ms
  joins the slice beside it that has the stronger onset.
- **Phrase.** Slices with no stretch of quiet or silence longer than
  `paw.opt.phrase_rest` (0.5 beat) between them. The word and the option
  are those of the phrases of R (`docs/reference/grammar.md:114`).
- **Gap.** The quiet stretch between two phrases. A breath is in a gap.

Keys in a view of sound:

| Keys | Where they go |
| --- | --- |
| `w` | The start of the next slice. After the last slice, the end of the clip. At the end of the clip, the cursor stays and the message names `)z`, as the end of a scope in A names `zw`. |
| `b` | The start of this slice, or of the slice before. Before the first slice, the start of the clip. At the start of the clip, the cursor stays and the message names `(z`. |
| `e` | The end of the sound of this slice, or of the next. A line cursor, so the exact end (the rule of the two cursor shapes). |
| `^` | The first slice of the clip, as the first note in R. |
| `0` `$` | The start and the end of the clip. |
| `)f` `(f` | The start of the next phrase, the start of this phrase or the one before (as in R and the score). |
| `)w` `(w` | The next and the previous warp marker (ADR 0144 family). |
| `z{` `z}` | More slices and fewer slices: the sensitivity of the window up and down by 0.1. The message gives the count: `onsets 0.6: 10 slices`. |
| `K` | The place, the slice (foot, onset, strength, end), the phrase and the level at the cursor. |

### 5.4 The fallbacks

| Sound | What `w` gives | When it gives nothing |
| --- | --- | --- |
| Drum loop | Each hit. `z}` leaves kicks and snares. | |
| Picked guitar | Each pick, at the foot of the attack. | |
| Legato guitar | The picks. A hammer-on shows at a higher sensitivity (`z{`). | A slide has no onset: the slice goes over it. Inside it, `h` `l` on the grid. |
| Voice | Syllables with consonants, breaths (dim), each phrase. | `l` `r` `n` need a higher sensitivity. |
| Held note | Its start. `w` then goes to the next slice or the end of the clip. | Inside it, the grid: `h` `l`, `W` `B`. |
| Pad, swell | The start of sound after silence, at the foot. | Inside, the grid. |
| Silence only | The end of the clip. | |

The rule: **`w` always moves when the clip has more after the cursor.**
The grid is always there under the slices.

### 5.5 Too many and too few

- Too many (a drum roll, tremolo, vibrato at a high sensitivity): `z}`
  lowers the sensitivity. A count goes over many (`5w`). `)f` goes by
  phrases.
- Too few (legato, a pad): `z{` raises the sensitivity. The grid and
  `)f` remain. A later pitch source (option d) adds notes of a pitch.
- The sensitivity is state of the window, kept for each clip that the
  window showed. It is not an undo step. The window bar and the info
  band show it: `onsets 0.5`.

### 5.6 Text objects and `v`

| Object | `i` | `a` |
| --- | --- | --- |
| `is` `as` | The slice that holds the cursor, from its foot to the end of its sound. In the quiet after its sound, the same slice. Before the first slice, the next slice. | The slice and the quiet after it, up to the next slice, as `an` in R. |
| `ip` `ap` | The phrase. From a gap, the next phrase, as `ip` in R. | The phrase and the gap after it. |
| `ib` `ab`, `ir` `ar` | The bar, the region, as in A and R. | |
| `ic` | The clip under the cursor, as in A. | |
| `ie` | The whole clip. | |

`s` is a new object letter, for "slice". "Slice" is the word of many
programs for the sound between two transients. `is` is free in paw
today.

`v` works as in A and R. The range goes from the anchor to the cursor,
exclusive and exact, and it includes the cell of the cursor. After an
`e` motion to an exact end, it ends at that end.

A count before an object takes more:
`v3is`, `d2ap`. Examples: `vis` on a breath takes the breath, and `-`
lowers it. `das` cuts a hit and its tail. `glap` loops a phrase.

## 6. How a view opens, returns and switches

### 6.1 Options for the way out

| Option | For | Against |
| --- | --- | --- |
| `Ctrl-^` (ADR 0049) | Vim's alternate file | Hard to type on many layouts. It means "what this window showed before", not "out". After `E` (event list) it goes to the roll, not out. |
| `Esc` | One key | The key rule: `Esc` cancels and never leaves a view. |
| `q` | One key | `q` records a macro. |
| `-` (oil.nvim) | One key, already "up" in text buffers | `-` is the main value down in every view. |
| `Backspace` | One key, "back" in browsers | `Backspace` moves left in Vim. It takes out a member in visual mode. |
| `Enter` again (a switch, as the zoom toggle of Pro Tools) | One key in and out | `Enter` acts in R (a note). |
| `zw` (widen) | Already "up one level" in A (scopes), the devices view and the graph view. The arrange view writes it on screen. The same place on each layout. | Two keys |
| `Ctrl-o` | Vim's jump back | It returns through every jump, not one level |

### 6.2 Recommended: an editor of a clip is the innermost level

The arrange view has levels: the song, a region, a group, a part
(`docs/reference/narrowing.md`). A clip is one more level: the
narrowest. Its view is the editor of its kind. `Enter` enters a clip
as it enters a subproject today, and `zw` leaves it. `znn` does not
change: it narrows to the levels of the arrange view.

| Keys | What they do | Today |
| --- | --- | --- |
| `Enter` on a clip | Enter the clip: its default editor in this window, at the place of the cursor (the hand-over below). | the editor, at the start of the clip |
| `zw` | Up one level: from the editor to the view that it opened from. | `Ctrl-^`, `Ctrl-w c`, `Ctrl-w p` |
| `zW` | Up to the song. | |
| `)z` `(z` | The next and the previous clip of the lane, in the same editor. | |
| `Ctrl-o` `Ctrl-i` | Back and forward through the jumps. To enter and to leave are jumps. | |
| `<Space>ve` | Choose another editor for this clip, in this window, at the same place. | `\v` in R |
| `<Space>v` and a view letter | Show or hide a view in a window at its own place, on the clip under the arrange cursor. The editor there changes clip when the arrange cursor moves to another clip, as the clip view of Live does. `<Space>vp` the roll, `<Space>va` the audio clip view (new). | `<Space>vp`, which keeps the clip that it opened (`runtime/lua/paw/defaults/views.lua:16-25`) |
| `Ctrl-^` | What this window showed before (`:b #`), as in Vim. It is not the documented way out. | the way out |
| `Ctrl-w c`, `:q` | Close the window. In the only window, an editor that opened in place gives the window back, as `zw` does. | the same |

The window bar shows the path: `Song › Bridge › Drums › loop`. When the
editor opens, the message gives the words that `K` gives for a scope:
`Song › Voice › vox-line · bars 2-4 · 8 slices · 2 phrases`.

`zw` in an editor that did not open in place (a split, or `<Space>va`)
does not change the window. It says: `this window shows the clip under
the cursor: <Space>va hides it, <C-w>p goes to the arrange view`.

A second `Esc` in an editor says: `zw goes up to the arrange view`.

`paw.opt.roll_open` becomes `paw.opt.editor_open`, because it applies
to each editor. paw keeps no compatibility before a release.

### 6.3 The cursor across views

| Option | On return | Two windows side by side |
| --- | --- | --- |
| (a) One time cursor for the seat (ADR 0185) | The arrange cursor is where the editor left it | A move in one window moves the cursor in the other |
| (b) A cursor for each window (ADR 0049) | The arrange cursor is where it was | Each window keeps its own |
| (c) A cursor for each window, and the time goes across at open and at `zw` | The arrange cursor is where the editor left it | Each window keeps its own |

Recommendation: **(c), "hand over"**.

- At an in-place open, the editor starts at the tick of the arrange
  cursor. If that tick is not in the clip, it starts at the clip start.
- At `zw`, the arrange cursor takes the tick of the editor, on the part
  and the clip lane of the clip. The arrange view keeps its scroll when
  that tick is in view, else it scrolls as a jump does.
- The arrange window and an editor beside it keep their own cursors, as
  windows in Vim do. Two editors of one clip still take the cursor of
  the window with the keys (`paw.opt.editor_follow`,
  `runtime/lua/paw/editor.tl:621-645`).
- An editor at its own place (`<Space>vp`, `<Space>va`) shows the clip
  under the arrange cursor. When the arrange cursor moves to another
  clip of the kind of the editor, the editor shows that clip. Its cursor
  then takes the arrange tick, as at an open. This part is new: today
  the roll stays on the clip that it opened.

The model is a zoom of the same place. To enter and to leave keep the
place in the song. The commands of an editor act at its own cursor, as
R does today (`pianoroll.tl:604-609`).

## 7. The grammar in one table

| Keys | A | R | Curve editor, lane rows | Audio clip view |
| --- | --- | --- | --- | --- |
| Cursor shape | block | block | block | line, the cell on the ruler |
| `h` `l` | grid lines | grid lines | grid lines | grid lines |
| grid | `auto` D=2 | `auto` D=2 | `auto` D=2 (on `paw.timegrid`) | `auto` D=2, down to 1/4096 beat |
| `w` `b` `e` | clips | notes | points | slices |
| `W` `B` `E` | bars | bars (`E` lists events) | bars | bars |
| `0` `^` `$` | song start, first clip, last clip end | clip start, first note, clip end | first point, last point | clip start, first slice, clip end |
| `)f` `(f` | | phrases | | phrases |
| `)c` `(c` | clips of a kind | chords | | |
| `zi` `zo` | zoom of the seat | zoom of the window | zoom of the window | zoom of the window |
| `z[` `z]` | grid finer, coarser | the same | the same | the same |
| `z{` `z}` | | | | more, fewer slices |
| objects | `ic` `ib` `ir` `it` `ie` | `in` `ic` `ip` `iv` `i=` `ib` `ir` `ie` | | `is` `ip` `ib` `ir` `ic` `ie` |
| `Enter` | enter the clip | a note | (lane row: the curve) | |
| `zw` `zW` | up a scope, the song | up to A, the song | up to A, the song | up to A, the song |
| `)z` `(z` | scopes beside | clips of the lane | | clips of the lane |

## 8. What changes in the views of today, and the cost

The cost: XS is a few lines. S is one module and its tests. M is a
large module, or several modules.

| # | Change | Where | Cost |
| --- | --- | --- | --- |
| C1 | The ladder of `auto` (bars to 1/4096 beat), the density D, the labels | `runtime/lua/paw/timegrid.tl:509-520`, the status line | S. Rows in the property test of `paw.timegrid`. |
| C2 | `z[` `z]` change D on `auto` | `runtime/lua/paw/defaults/views.lua:90-114` | S |
| C3 | A fixed grid under one column doubles for the keys and the ruler | `paw.timegrid.window` (it knows the zoom), the ruler | S |
| C4 | The default grid is `auto` in A and R | `options.tl:147`, `options.tl:207` | XS in code. At the default zooms the steps do not change. Tests that zoom and then move can change. |
| C5 | The kernel walks the grid that Lua resolved for each window of R | `RollNative.grid`, `crates/paw-core/src/keymap/roll.rs:24-37` | XS |
| C6 | The curve editor moves on `paw.timegrid` and ticks | `views/curve.lua:75`, `curve.lua:506-516` | M: a module of 1 500 lines, and its tests |
| C7 | `zw` `zW` leave an editor that opened in place. `)z` `(z` go to the next clip of the lane in an editor. | `layout.leave_editor` (`layout.tl:2346`), the keys of each editor | S |
| C8 | The hand-over of the time at open and at `zw` | `pianoroll.tl:617-627` (open), `ui.tl:705`, `leave_editor` | S. Changes ADR 0049. |
| C9 | The path in the window bar, the message at open, the second `Esc` | the title of each editor, `views/arrange.tl:2718-2728` | S |
| C10 | `<Space>ve` in place of `\v`. `<Space>va` with the audio clip view. `roll_open` becomes `editor_open`. | `defaults/keys.lua`, `options.tl:211` | XS |
| C10b | An editor at its own place changes clip with the arrange cursor, and takes its tick | `roll.toggle` (`defaults/views.lua:16-25`), a hook after each key as `paw.editor.follow` | S |
| C11 | The audio clip view: slices from the onsets of ADR 0186, kept for each file, and silence from the peak summary. No `peaks::Hits`. | TASK-237.1 | No more than ADR 0185 planned. One detector, not two. |
| C12 | `Onset` gets a `foot` (seconds of the file) | `crates/paw-measure/src/onsets.rs:50-53`, `types.tl` `Onset`, ADR 0186 | S. A field of the API. |
| C13 | The pages: `grammar.md`, `key-rule.md`, `keys.md`, `piano-roll.md`, `windows.md`, `narrowing.md`, `arrange-view.md`, `options.md` | `docs/reference/` | M |

The order of the work:

- C1 to C5 and C7 to C10b are one bundle of the core: the grid and the
  way out. It goes before TASK-237.1 or with it.
- C11 and C12 go into TASK-237.1.
- C6 is a ticket of its own.

ADR 0185 keeps its decisions on the kernel view, the painter, the peaks,
the frames and the edits as Lua commands. The time grammar replaces its
decisions 2 (`Ctrl-^` returns), 3 (one time cursor), 6 (`peaks::Hits`)
and 7 (the motions).

## 9. Owner questions

1. **`auto` as the default grid of every time view.** At the default
   zooms nothing changes. At other zooms, `l` moves 2 to 4 columns.
   Recommendation: yes.
2. **`zw` as the way out of an editor**, and `Ctrl-^` only as Vim's
   alternate. Recommendation: yes. Do not map `Backspace` as a second key.
3. **The hand-over of the time**: the editor opens at the place of the
   arrange cursor, and `zw` puts the arrange cursor where you were in
   the clip. The hand-over changes ADR 0049. Recommendation: yes.
4. **The word "slice" and the objects `is` `as`.** Recommendation: yes.
5. **`z{` `z}` for the sensitivity of the slices.** The other way is a
   new command `:onsets 0.6` and `<Space>.` (the adjust panel). Recommendation: the
   keys, in the audio clip view only.
6. **`<Space>ve` in place of `\v`, and `<Space>va` for the audio clip
   view at its own place.** An editor at its own place changes clip with
   the arrange cursor, as the clip view of Live does. Recommendation: yes.
7. **`e` on a line cursor goes to the exact end** (the audio clip view),
   and on a block cursor to the last cell (A, R). Recommendation: yes.
   The prototype lets the owner feel both.

## 10. Risks

- **Counts and macros with `auto`.** `d3l` takes three lines of the grid
  of the zoom. A macro that runs at another zoom moves another time. Vim
  has the same with `gj`. The status line always gives the grid. A user
  who needs a fixed step sets a fixed grid.
- **The thresholds** (45 dB for silence, 24 dB for quiet, 250 ms for the
  foot) are not tried on real recordings. The build must tune them on
  recorded drums, guitar and voice. The prototype shows their effect on
  synthetic sounds only.
- **The onsets need a job.** A file of 10 minutes costs about 10 G
  instructions (TASK-234.1). Until the job ends, the view has the
  starts of sound only, and the info band says `finding onsets`.
- **A pitch source** for legato lines is a later decision. It adds a
  derived lane of notes, and its notes become one more source of
  slices.
- The doc id `doc-1` is also the id of the first design on the branch
  `task-237.1-audio-clip-view`. The orchestrator must look for the
  clash at the merge.

## 11. The prototype

The spec is the design doc "Prototype spec: the audio clip view under
the time grammar" (doc-2). It has an arrange view of three parts and the
audio clip view. It has three sounds: a drum loop, a guitar with soft
attacks and legato notes, and a voice with breaths and a held note. A
list of things to try covers each owner question.
