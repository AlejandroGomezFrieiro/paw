---
id: doc-1
title: 'Audio clip view: the design'
type: specification
created_date: '2026-12-16T01:59:00Z'
updated_date: '2026-12-16T02:00:00Z'
---
# Audio clip view: the design

Status: design, for the owner. No product code. Internal text
(ASD-STE100). Date: 2026-12-16. Base: main at 3f5df25d. Proposed ADR:
0185 (the audio clip view in the kernel, by the model of the roll).

The ticket is TASK-237.1 (m-27). Its parent is TASK-237. The warp
markers (TASK-237.2) and the spectrogram (TASK-237.3) come later and
add bands and layers to this view.

## 1. What the user gets

A musician puts the cursor on an audio clip in the arrange view and
presses `Enter`. The window shows the clip lane, zoomed so that the
clip fills the width. The waveform is tall. The fades show in a band
over it, and a row of marks shows each hit. The cursor is a column
through the waveform.

`w` goes to the next hit, `S` splits there, `\fi` fades in to the
cursor, and `+` raises the gain. `u` undoes each one. `Ctrl-^` returns
to the arrange view.

## 2. Today (main at 3f5df25d)

| Fact | Where |
| --- | --- |
| `Enter` on an audio clip says "loop is an audio clip: no editor for kind audio" | `runtime/lua/paw/defaults/clips.lua:1036`, `paw.editor.open` |
| A double click returns early for a clip that is not MIDI | `runtime/lua/paw/frontend/act/clips.tl:605` |
| The peaks of the sound that a clip plays, after offset, warp and stretch, kept by clip, count and beats | `Session::playing_peaks`, `crates/paw-core/src/session/stretching.rs:863` |
| A summary of each file: low, high and mean square of each block of 256 frames, in the bake cache | `crates/paw-core/src/peaks.rs` |
| A long file decodes apart. The kernel thread counts its own decodes | `crates/paw-core/src/sync/audio.rs:363` (`peaks_in`), `KernelWork` |
| The waveform in cells | `crates/paw-core/src/painter/wave.rs` |
| No command sets the gain of a clip. A drag of the mouse does it | `A.set_clip_gain`, `runtime/lua/paw/frontend/act/clips.tl:551` |
| The split, the fades and the gain act at `paw.cursor` | `runtime/lua/paw/defaults/clips.lua:649` (`clip.split`), `\fi` `\fo` in `docs/reference/arrange-view.md` |
| The seat's time cursor is a tick of 1/61 440 beat | `crates/paw-core/src/view_state.rs:71`, `clipfile::TPQ` |

The screens of today are in the report of the design, made with
`ui_frame_snapshot` at 120 by 40 and 80 by 24. The arrange view shows
the clip `loop` in three rows of full blocks. The roll shows its title
bar, a ruler, the rows and a velocity lane. The audio clip view copies
the frame of the roll. It has a title bar, a ruler, bands, the body, an
info band, the status row and the message row.

## 3. The surface and the painter

The view is a kernel view (ADR 0127 level 1, as the roll in ADR 0153).

- **Description (Lua).** `runtime/lua/paw/views/audioclip_description.tl`
  calls `paw.view.define("audioclip", description)`: `rows = "wave"`,
  the columns `scale` (5 cells) and `timeline` (lane `wave`, flex 1),
  the layers `grid`, `context`, `wave`, `selection`, `cursor`,
  `playhead` and `marks`, and the bands `ruler`, `fades`, `hits` and
  `info`. It gives the glyphs (the eighths, the fade ramp, the hit mark
  `▾`, the edge `▕`) and the ASCII set.
- **Painter (Rust).** `crates/paw-core/src/painter/wave_view/` draws
  each band and the body from the model, the window state and the strip
  of peaks. It reuses `painter/wave.rs` for the glyphs of the body, with
  the body height in rows. The cursor, the selection and the playhead
  are overlays of the kernel, the type of the arrange view and the roll.
- **No Lua render.** The view has no Lua paint at all, so the rule "no
  mix of Lua and kernel rows" (ADR 0151) has nothing to decline.
- **Both frontends.** The kernel sends the same grid as a scene. A
  scene client gets the cells that the terminal gets.
- **Pictures.** Step 4 of the steps below draws the body as pixels in a
  terminal that shows pictures, with `paw-raster` in the kernel. Until
  then the body is cells in each terminal, as the arrange view does
  today.

## 4. Where the peaks come from, and the cost of a key

### 4.1 The source

The painter asks `Session::playing_peaks(clip, n, beats)`. That function
reads the summary of the file in the bake cache. For a column narrower
than a block, it reads the samples of a file that is in memory. It never
decodes a long file on the kernel thread: it asks `decode_apart`.

Two changes:

1. **Columns are fixed stretches.** Column `k` of the window holds the
   beats `[k / c, (k + 1) / c)` from the start of the clip, where `c` is
   the `BeatColumns` of the window. The painter keeps a `WaveStrip`: the
   peaks of a range of columns, by a stamp (the `Arc` of the clip with
   no gain, the tempo stamp, the ready render, `c`). A scroll asks only
   for the columns that are new. A change of the gain does not change
   the stamp: the painter scales the peaks as it draws, as
   `clip_peaks` does.
2. **Coarse while a decode runs.** Today `AudioCache::peaks_in` gives
   `None` for all of the columns when one column is narrower than a
   block and the file decodes apart. The view then shows silence. The
   new rule gives the value of the block for such a column, and the info
   band says `decoding loop.wav`. The arrange view gets the same rule.

### 4.2 The bound

A clip of 10 minutes at 48 kHz has 28.8 M frames, so 112 500 blocks.
The window is 115 columns wide, so `n` is 230 points (two for each
column).

| Key | Lua | Peaks read | Painted | Target (kernel instructions) |
| --- | --- | --- | --- | --- |
| `h` `l` `w` `b` `e` `^` `0` `$` with no scroll | none | none | the `info` band and the cursor column | under 0.5 M (an arrange move is 0.39 to 0.98 M, ADR 0127) |
| the same with a scroll | none | the new columns only | the ruler, the bands, the body | under 3 M |
| `zi` `zo`, all of the clip in the window | none | all 230 points: at most the blocks in sight plus 2 for each point (112 960) | the ruler, the bands, the body | under 3 M |
| `+` `-` | one command | none (the gain scales the strip) | the bands and the body | under 10 M (a roll edit) |
| `S`, `\fi`, `\fo`, `d$` | one command | the columns of the new clip | the bands and the body | under 10 M |
| `Enter` (open) | the open | all 230 points, and the hit index one time for each file (112 500 blocks) | the whole window | under 20 M (the guard of ADR 0153) |

The walk of a summary costs about 10 instructions for each block. So
the zoom out of a 10 minute clip costs about 1.1 M in the walk. Step 3
profiles it first.

If the walk is more than 1 M, the summary gets a second level in
memory. That level has one entry for each 16 blocks
(7 032 entries), and the kernel makes it when the summary loads. Then a point reads at most 32 blocks
and its entries of the second level. The file format `PAWPKS01` does not
change.

A key never decodes on the kernel thread. A test holds
`KernelWork.decodes` at 0 over each key on a long file.

## 5. The cursor

The view moves the seat's time cursor. The part of the cursor is the
part of the clip, and its lane is the clip lane. The window keeps only
its clip, its scroll (a beat) and its `BeatColumns`.

- **Why.** The commands of the arrange view act at `paw.cursor`
  (`clip.split`, `\fi`, `\fo`, `\fx`, `gw` of TASK-237.2). They act
  in the view with no change, so "as in the
  arrange view" is true by construction.
- **Exact enough.** A tick is 1/61 440 beat. At 48 kHz it is shorter
  than one sample from 47 bpm. At 96 kHz, from 94 bpm. A slower tempo
  puts the cursor within two samples.
- **The cost.** ADR 0049 says that `Ctrl-^` gives back the view before
  "with its cursor and scroll as they were". With one cursor, the
  arrange view gets its scroll back, and its cursor is where the audio
  clip view left it. Owner question 1.
- **The lane around the clip.** The view shows the clip lane. The clip
  under the cursor is bright, the other clips of the lane are dim, and
  `╌` marks a gap. `h` and `l` cross an edge into the next clip. The
  title names the clip under the cursor. In a gap, an edit says "no clip
  under the cursor", as in the arrange view.

## 6. The keys (scope `audioclip`)

The keys obey the key rule (`docs/reference/key-rule.md`).

### 6.1 Motions (kernel actions, no Lua)

| Keys | Action | What it does |
| --- | --- | --- |
| `h` `l` | `wave.left`, `wave.right` | One step of the grid of the window (`paw.opt.grid`). A count gives the steps. |
| `w` `b` | `wave.next_hit`, `wave.prev_hit` | The start of the next or the previous hit. |
| `e` | `wave.hit_end` | The end of the hit, as `e` is the end of a word. |
| `^` | `wave.first_hit` | The first hit of the clip, as `^` is the first character that is not blank. |
| `0` `$` | `wave.start`, `wave.end` | The start and the end of the clip under the cursor. |
| `zi` `zo` | `wave.zoom` | Twice and half the columns of a beat, about the cursor. |
| `)c` `(c` | Lua | The next and the previous clip of the lane: the cursor goes to its start. |

`j` `k` `gg` `G` `Ctrl-d` `Ctrl-u` have no map in this view: the view
has one row of time. A motion with no stop does not move and gives no
message (ADR 0154).

A hit (decision 6 of ADR 0185):

- The gate is 24 dB under the loudest block of the file, and not under
  -48 dBFS.
- A hit starts at a block whose peak goes over the gate after 4 blocks
  (21 ms at 48 kHz) under it, or whose mean square is 6 dB over the mean
  of the 8 blocks before it.
- A hit ends at the last block before 4 blocks under the gate.
- When the samples of the file are in memory, a stop moves to the last
  zero of the sound before it, in the 256 frames of its block. Else the stop
  is exact to the block (5.3 ms at 48 kHz).
- `peaks::Hits` keeps the index with the summary (an `Arc`). A key does
  a binary search in it.

### 6.2 Values and edits (Lua commands, one undo step, one message)

| Keys | Command | Message (example) |
| --- | --- | --- |
| `+` `-` `Ctrl-a` `Ctrl-x` | the new `clip.gain by=1` and `by=-1` (also `to=`), a count gives dB. Today only a drag of the mouse changes the gain (`A.set_clip_gain`) | `loop gain +1.0 dB` |
| `S` | `clip.split` | the message of the arrange view |
| `\fi` `\fo` | the fade commands of the arrange view, a count gives beats | `loop fades in over 1.5 beats` |
| `\fx` | the crossfade of the arrange view | the message of the arrange view |
| `d` + motion | `clip.cut from= to=`: `d0` trims the start to the cursor, `d$` trims the end at the cursor, `dw` cuts to the next hit and leaves a gap | `loop starts at 1.2.240` |
| `:clip.normalize [dB]` | the gain that puts the loudest sample at `dB` (0 by default), also on a selection of clips in the arrange view | `loop normalized: gain +3.4 dB` |
| `K` | `view:describe` with `paw.api.wave_at(window)` | a float: the position (bar, beat, tick, time, the second and the frame of the file), the peak and RMS at the cursor in dBFS, the gain, the fades, the hit |
| `Esc` | the keymap | cancels a count or an operator |
| `:q`, `Ctrl-w c`, `Ctrl-^` | the layout | closes the window, or returns to the view before |

`]` `[` (the second value) have no map in step 2. Owner question 2.

`q` does not close the view. In paw, as in Vim, `q` records a macro,
and the key rule lets `q` close only a page. The ticket asks for `q`.
Owner question 3.

`v` (a range of time on the lane) is step 2b. `d` cuts the range, and
`S` splits at its two edges. `+` `-` split at the edges and change the
gain of the piece. That gives the gain of a part of a clip with no new
field in the model.

### 6.3 How the view opens

- From the arrange view, `Enter` on an audio clip opens the view in
  place (`paw.opt.roll_open`, ADR 0049). The command `clip.edit` already
  calls `paw.editor.open`. Step 1 defines the editor of kind `audio`.
- A double click calls `A.open_clip`. Step 1 removes the early return
  for a clip that is not MIDI, so that `paw.editor.open` decides.
- From the piano roll and from each view, `<Space>va` shows the audio
  clip view (as `<Space>vp` shows the roll): its last clip, else the
  audio clip at the time cursor. `:editor` lists the editor too.
- `Ctrl-^` returns to the view before.

## 7. What the kernel owns, and what Lua describes

| Kernel (Rust) | Lua (Teal) |
| --- | --- |
| `view_state::AudioWindow` (clip, scroll, `BeatColumns`) for each seat and window, with `view_revision` and the events `cursor.moved` and `view.scrolled` | The description `audioclip_description.tl`: rows, columns, layers, bands, glyphs |
| The motions `wave.*` and their counts | The editor entry (`paw.editor.define`) and `<Space>va` |
| `peaks::Hits`, the `WaveStrip`, `playing_peaks` | The commands: gain, split, fades, `clip.cut`, `clip.normalize` |
| The painter `painter/wave_view/`, the overlays, the frames | The text of `K` from `paw.api.wave_at` |
| `paw.api.wave_at(window)` and the facade of `paw.view_state` | The hints and the help page |

## 8. Frames: what repaints

The painter keeps each band and the body by a stamp of what it shows
(ADR 0146, decision 1), keyed by the window:

| Part | Stamp |
| --- | --- |
| ruler | the axis (left beat, `BeatColumns`), the width, the tempo stamp |
| fades | the `Arc` of each clip in sight, the axis |
| hits | the `Arc` of `Hits`, the axis |
| body | the `WaveStrip` stamp, the gain of each clip, the look, the height |
| info | none: drawn on each frame that moves the cursor (one row) |

- A move that does not scroll paints the `info` band only. The cursor
  column is an overlay over the kept body (ADR 0183).
  `paw.api.ui_frames().painted` counts it.
- A scroll or a zoom paints the ruler, the bands and the body from the
  strip.
- An edit changes the `Arc` of the clip, so the bands and the body paint
  again. A gain alone does not ask for peaks.
- While the song plays, the playhead is a live part of two columns (ADR
  0179). Nothing else paints.

## 9. Tests

No test reads the clock. Each test makes its own files in `T.scratch`
(a wave of clicks at known frames, made in Lua as the screen scripts
do).

| Test | Kind | Guards |
| --- | --- | --- |
| `Enter` on an audio clip opens the view, `l` moves one grid step, `$` goes to the end of the clip | Lua, real keys (`T.input` for the kernel path) | AC 1 |
| The golden screens at 120 by 40 and 80 by 24, and the cells of the scene equal the terminal | Lua, `T.expect_screen`, the scene as `tests/roll_scene.lua` reads it | AC 2 |
| `w` `b` `e` `^` stop at the clicks, a count goes over several | Lua, real keys | the hit rule at the user |
| `S`, `\fi`, `+`, `d$`, `:clip.normalize`: each changes the clip, says what it did, and `u` undoes it in one step | Lua, real keys, one table of rows | AC 5 |
| A move runs no Lua and paints the `info` band only | Lua: `kernel_calls`, `ui_frames().painted` | the cost of a move as a count |
| The keys of the scope obey the key rule | `tests/keys_constitution.lua` (it runs on each view) | AC 3 |
| `Hits` of a summary of clicks: each start and end, the gate, an empty file, a file of one hit | Rust, a table | the hit rule |
| A zoom out of a summary of 112 500 blocks reads at most the bound of 4.2, and `KernelWork.decodes` stays 0 on a long file | Rust, a count | the cost bound |
| The body of the painter from synthetic peaks: a golden of cells, the gain, ASCII | Rust golden (`painter/golden`) | the painter |
| `bench/audioclip.lua`: the time of `l`, `w`, `$`, `zo`, `+` then `u` on a clip of 10 minutes, median, smallest and largest | bench, no assertion | AC 4 |

Each new test fails once under a mutation, and the report names it.
Examples are `>` to `>=` in the gate, or a strip that asks each column
again.

## 10. The steps

The builder plans the steps as commits on one branch (WAVE-COMMON). The
build starts after TASK-95.3 merges: the session and the API import
`crate::model`, and the move of the model changes those paths. The view
adds no field to the model, so it does not conflict with the move after
that.

| Step | What | Measured goal |
| --- | --- | --- |
| 1. Open and see | The editor and the description, `AudioWindow`, the painter (ruler, fades, body, info), `Enter`, the double click, `<Space>va`, `Ctrl-^`, `:q`, `h` `l` `0` `$` `zi` `zo` in the kernel, the coarse rule of 4.1 | AC 1 and AC 2 pass. A move: 0 calls into Lua, 1 painted row (the `info` band) |
| 2. Edit | The keys of 6.2, `clip.cut`, `clip.normalize`, `K`, the docs (a reference page, `keys.md`, `arrange-view.md`) | AC 5 passes. Each edit is one undo step with a message. AC 3: `paw.keyrule.broken()` lists nothing new |
| 2b. A range | `v` on the lane: `d`, `S`, `+` `-` on the range | one undo step for each, a test with real keys |
| 3. Hits and cost | A profile of `zo` and `w` on a clip of 10 minutes first. Then `peaks::Hits`, `w` `b` `e` `^`, the stop at the zero of the sound, the `WaveStrip`, and the second level only if the profile asks for it. `bench/audioclip.lua` | AC 4. The Rust count of blocks under the bound of 4.2. `KernelWork.decodes` 0 |
| 4. Pictures | The body as pixels with `paw-raster` in a terminal that shows pictures, a strip for each 8 columns, kept by the stamp of the body | A golden of the operations of a strip. The cells stay the same for a scene client. The owner can move this step out of m-27 |

Steps 1 and 2 are a checkpoint for a review: the view opens and edits.
Steps 2b, 3 and 4 can each be a branch of their own if the orchestrator
wants smaller merges.

## 11. Screens

The mocks come from a script of the designer, not from paw. The clip `loop` has a hit on each beat, a fade in of half a
beat and a fade out of one beat. The cursor is on beat 1.2.240. The
column `┃` is the cursor, in reverse video on the screen.

### 11.1 120 by 40

```text
▌ Drums › loop                                                        1.2.240 · 0:00.750 · frame 36 000 · +0.0 dB · 1/16
     1             ·      ▼      ·             ·             2             ·             ·             ·             3
 fade▁▂▃▄▅▆▇▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔█▇▇▆▅▅▄▄▃▃▂▁▁▁▕
 hits▾             ▾             ▾             ▾             ▾             ▾             ▾
  0                       ┃                                                                     ▕
                          ┃                                                                     ▕
                          ┃                                                                     ▕
                   ▂      ┃      ▂             ▂             ▂             ▂                    ▕
                   █      ┃      █             █             █             █                    ▕
                   █      ┃      █             █             █             █                    ▕
                   █      ┃      █             █             █             █                    ▕
                   █▇     ┃      █▇            █▇            █▇            █▇                   ▕
 -6                ██     ┃      ██            ██            ██            ██                   ▕
                   ██▄    ┃      ██▄           ██▄           ██▄           ██▄                  ▕
                   ███    ┃      ███           ███           ███           ███           ▆      ▕
                   ███▅   ┃      ███▅          ███▅          ███▅          ███▅          █      ▕
                   ████▃  ┃      ████▃         ████▃         ████▃         ████▃         █▄     ▕
       ▂▃▁         █████▄ ┃      █████▄        █████▄        █████▄        █████▄        ██▁    ▕
      ▇███▇▅▂      ██████▆▂      ██████▆▂      ██████▆▂      ██████▆▂      ██████▆▂      ███▁   ▕
     ▇███████▇▅▄▃▂▂████████▇▅▄▃▂▂████████▇▅▄▃▂▂████████▇▅▄▃▂▂████████▇▅▄▃▂▂████████▇▄▃▂▁▁████▅▂▁▕
 -∞  ██████████████████████████████████████████████████████████████████████████████████████████─▕╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
     ▀███████▀▀▀▀▔▔████████▀▀▀▀▔▔████████▀▀▀▀▔▔████████▀▀▀▀▔▔████████▀▀▀▀▔▔████████▀▀▀▔▔▔████▀▔▔▕
      ▀███▀▀▔      ██████▀▔      ██████▀▔      ██████▀▔      ██████▀▔      ██████▀▔      ███▔   ▕
       ▔▀▔         █████▀ ┃      █████▀        █████▀        █████▀        █████▀        ██▔    ▕
                   ████▀  ┃      ████▀         ████▀         ████▀         ████▀         █▀     ▕
                   ███▀   ┃      ███▀          ███▀          ███▀          ███▀          █      ▕
                   ███    ┃      ███           ███           ███           ███           ▀      ▕
                   ██▀    ┃      ██▀           ██▀           ██▀           ██▀                  ▕
 -6                ██     ┃      ██            ██            ██            ██                   ▕
                   █▀     ┃      █▀            █▀            █▀            █▀                   ▕
                   █      ┃      █             █             █             █                    ▕
                   █      ┃      █             █             █             █                    ▕
                   █      ┃      █             █             █             █                    ▕
                   ▔      ┃      ▔             ▔             ▔             ▔                    ▕
                          ┃                                                                     ▕
                          ┃                                                                     ▕
  0                       ┃                                                                     ▕
 at the cursor  peak -4.6 dB · rms -13.0 dB · fade in 1/2 beat, out 1 beat · next hit 1.3.000
 NORMAL·audioclip  ■ 1.2.240 │ 0:00.7 │ 120 bpm 4/4 │ grid 1/16                    ● untitled │ null 48k 512 │ cpu ▁ 0%
 S split · \fi \fo fades · + - gain · d0 d$ trim · w b hits · K describe · <C-^> back          :help audio-clip-view
```

### 11.2 80 by 24

Under 30 rows the hit marks go into the fade band, and the info band
is shorter.

```text
▌ Drums › loop                                          1.2.240 · +0.0 dB · 1/16
    1         ·    ▼    ·         ·         2         ·         ·         ·
    ▾▂▄▆▇▔▔▔▔▔▾▔▔▔▔▔▔▔▔▔▾▔▔▔▔▔▔▔▔▔▾▔▔▔▔▔▔▔▔▔▾▔▔▔▔▔▔▔▔▔▾▔▔▔▔█▇▆▅▄▾▃▂▁▁▕
  0                ┃                                                 ▕
                   ┃                                                 ▕
              ▄    ┃    ▄         ▄         ▄         ▄              ▕
              █    ┃    █         █         █         █              ▕
 -6           █▁   ┃    █▁        █▁        █▁        █▁             ▕
              ██   ┃    ██        ██        ██        ██             ▕
              ██▅  ┃    ██▅       ██▅       ██▅       ██▅       ▇    ▕
     ▂▃▁      ███▅▁┃    ███▅▁     ███▅▁     ███▅▁     ███▅▁     █▄   ▕
    ▅████▅▃▂▁▁█████▅▃▂▁▁█████▅▃▂▁▁█████▅▃▂▁▁█████▅▃▂▁▁█████▅▃▂▁ ██▅▂ ▕
 -∞ █████████████████████████████████████████████████████████████████▕╌╌╌╌╌╌╌╌╌╌
    ▀████▀▀▔▔▔█████▀▀▔▔▔█████▀▀▔▔▔█████▀▀▔▔▔█████▀▀▔▔▔█████▀▀▔▔ ██▀▔ ▕
     ▔▀▔      ███▀▔┃    ███▀▔     ███▀▔     ███▀▔     ███▀▔     █▀   ▕
              ██▀  ┃    ██▀       ██▀       ██▀       ██▀       ▀    ▕
 -6           ██   ┃    ██        ██        ██        ██             ▕
              █▔   ┃    █▔        █▔        █▔        █▔             ▕
              █    ┃    █         █         █         █              ▕
              ▀    ┃    ▀         ▀         ▀         ▀              ▕
  0                ┃                                                 ▕
 peak -4.6 dB · rms -13.0 dB · next hit 1.3.000
 NORMAL·audioclip  ■ 1.2.240 │ 120 bpm 4/4                           ● untitled
 S split · \fi \fo fades · + - gain · K describe         :help audio-clip-view
```

Under 16 rows the view drops the fade band and the scale column, as
the roll drops its lanes (ADR 0069).

## 12. Owner questions

1. One time cursor (see The cursor). After `Ctrl-^`, the arrange cursor is
   where the audio clip view left it. Recommendation: yes. The other way
   is a seam of "the clip and the beat of the focused view" in each clip
   command, which is a larger change for less.
2. `]` `[` have no map. A choice for later: the fade on the side of the
   cursor, by a grid step. Recommendation: no map until a user asks.
3. The ticket asks for `q` to close. Recommendation: no `q`, because `q`
   records a macro. `:q`, `Ctrl-w c` and `Ctrl-^` close or return.
4. "The gain parts" of the ticket. Recommendation: a gain of a range is
   a split and a gain of the piece (step 2b). A gain curve inside a clip
   is a field in the model and a later ticket.
5. Step 4 (pixels) in m-27 or later. Recommendation: later, because the
   cells already work in each terminal.
