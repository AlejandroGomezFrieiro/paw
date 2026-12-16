---
id: doc-2
title: 'Prototype spec: the audio clip view under the time grammar'
type: specification
created_date: '2026-12-16T08:13:00Z'
---
# Prototype spec: the audio clip view under the time grammar

Superseded by architecture/decisions/0188 (2026-12-16). The ADR holds the decisions. This page keeps the reasons and the details for the build.

- Status: spec for the orchestrator, who builds the prototype.
- Source: the design doc "The time grammar: cursor, grid, the slices of
  a sound, and how views open and return" (doc-1 on this branch).
- Model: the approved prototype "Piano roll modes"
  (`.orchestrator/prototypes/roll-modes.html`). Use its page layout,
  its fonts and its dark and light colors. Use its key table beside
  the screen, its lists "Things to try" and "Undo steps", and its
  button "Start again".

The prototype lets the owner feel the grammar on three sounds before a
line of paw changes. It must give the same numbers as the tables here,
because the things to try give the expected results.

## 1. The page

1. A header: the title "Audio clip view: the time grammar" and one line
   "Keys move a cursor in continuous time. Try the list on the right."
2. The screen: a block of character cells, 120 columns by 32 rows, in
   JetBrains Mono 13 px. Each cell has one character, a foreground and
   a background. The screen takes the keys when it has the focus, as in
   the model.
3. Beside the screen: the key table of the mode and the view that have
   the keys. It changes with the mode (normal, visual, operator) and the
   view (arrange, audio).
4. Under the screen, a row of switches:
   - `grid`: `auto`, `1/4`, `1/16`, `bar`. `auto` is on at the start.
   - `show the onset table`: off at the start.
   - `play only this clip`: off at the start.
   - `Start again`.
5. Under the switches: "Things to try" (the list at the end of this
   spec) and "Undo steps" (one line for each undo step, the newest
   first).

## 2. The song

| Item | Value |
| --- | --- |
| Tempo | 120 BPM, so a beat is 0.5 s |
| Meter | 4/4 |
| Sample rate of the sounds | 22 050 Hz, so a beat is 11 025 samples |
| Length | 16 beats (4 bars) |
| Position text | `bar.beat.hundredths`, from 1, as `time.format` of paw (`runtime/lua/paw/objects.tl:2159-2169`). Beat 6.06 of the song is `2.3.06`. |

| Part | Clip | Start (beat) | Length (beats) | Sound |
| --- | --- | --- | --- | --- |
| Drums | `beat-a` | 0 | 8 | drum loop |
| Drums | `beat-b` | 8 | 8 | a copy of `beat-a` |
| Guitar | `gtr-verse` | 4 | 8 | guitar |
| Voice | `vox-line` | 4 | 12 | voice |

A clip is a list of pieces. A piece has a start in the song, an offset
in its sound, a length and a gain in dB. At the start, each clip is one
piece with gain 0 dB. `S` and `d` split pieces. All pieces of a clip keep
its name.

## 3. The sounds

Make each sound one time at load, into a `Float32Array`. Then scale each
sound so that its largest absolute sample is 0.8.

Noise comes from the generator below. Start it again for each sound
with the seed of that sound:

```text
x = (1664525 * x + 1013904223) mod 2^32
noise = x / 2^31 - 1
hp(i) = 0.5 * (noise(i) - noise(i-1))
```

The prototype does not measure onsets. Each sound has an **onset
table**: the onsets that the measurement of ADR 0186 is expected to
give, with the foot of each. The slices come from the table and from
the levels of the sound (the part "The slices").

### 3.1 The drum loop (`beat-a`, seed 1)

Each hit starts at the sample `round(beat * 11025)` and adds to the sum.
Time `t` is in seconds from the hit.

```text
K  kick   0.5 s   0.9 * exp(-t/0.12) * sin(2*pi*(50*t + 70*0.03*(1 - exp(-t/0.03))))
S  snare  0.35 s  0.5 * noise * exp(-t/0.07) + 0.3 * sin(2*pi*190*t) * exp(-t/0.05)
G  ghost  0.35 s  0.12 * S
H  hat    0.15 s  0.22 * hp * exp(-t/0.018)
O  open   to the clip end  0.22 * hp * exp(-t/0.22), and a 10 ms linear fade to 0 at the clip end
```

The onset table (the foot is the onset):

| Beat | Hits | Strength |
| --- | --- | --- |
| 0 | K H | 1.0 |
| 0.5 | H | 0.12 |
| 1 | S H | 0.8 |
| 1.5 | H | 0.12 |
| 2 | K H | 1.0 |
| 2.5 | H | 0.12 |
| 2.75 | G | 0.025 |
| 3 | S H | 0.8 |
| 3.5 | H | 0.12 |
| 4 | K H | 1.0 |
| 4.5 | H | 0.12 |
| 5 | S H | 0.8 |
| 5.5 | H | 0.12 |
| 6 | K H | 1.0 |
| 6.5 | K H | 0.9 |
| 7 | S H | 0.8 |
| 7.5 | O | 0.2 |

### 3.2 The guitar (`gtr-verse`, seed 2)

A note is a sum of the harmonics 1 to 6. The phase of each harmonic
moves by `2*pi*h*f0(t)/22050` at each sample, so a change of `f0` has no
jump. Time `t` is in seconds from the foot of the note.

```text
note(t)    = env(t) * sum over h = 1..6 of (1/h) * exp(-t / (T/h)) * sin(phase_h)
env(t)     = t / A for t < A, else 1, and a 10 ms linear fade to 0 that ends at the note end
pick(t)    = P * noise * (1 - t / 0.006) for 0 <= t < 0.006, from the onset
guitar     = 0.5 * (sum of the notes + sum of the picks)
```

| # | Notes | f0 (Hz) | Foot | Onset | Strength | End | A | T | P |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | E3 soft pick | 164.81 | 0.000 | 0.020 | 0.45 | 1.000 | 25 ms | 1.2 s | 0.05 |
| 2 | G3 hammer-on | 196.00 | 1.000 | 1.010 | 0.02 | 1.530 | 3 ms | 1.2 s | 0 |
| 3 | A3 pick, slide to C4 | 220.00 to 261.63 | 1.530 | 1.545 | 0.35 | 3.250 and the release | 8 ms | 1.2 s | 0.15 |
| 5 | D3 swell | 146.83 | 4.000 | 4.300 | 0.06 | 5.470 | 0.8 beat | 1.2 s | 0 |
| 6 | B3 pick | 246.94 | 5.470 | 5.480 | 0.40 | 6.020 | 8 ms | 1.2 s | 0.15 |
| 7 | E3 and B3, let ring | 164.81 and 246.94 | 6.020 | 6.030 | 0.50 | 8.000 | 8 ms | 2.4 s | 0.15 |

The times are beats from the clip start. Number 4 is the slide, which
has no row in the onset table:

- Note 3 holds 220.00 Hz up to beat 2.000. From 2.000 to 2.300, `f0`
  goes from 220.00 Hz to 261.63 Hz, by the same ratio for each sample.
  Then it holds 261.63 Hz.
- After beat 3.250, note 3 has `env(t) = exp(-(t - t3) / 0.03)`, where
  `t3` is the time of beat 3.250. The note ends 0.5 beat later.
- Note 2 starts where note 1 ends. The fade of note 1 and the attack of
  note 2 overlap, so the level has only a small dip.
- Note 7 has two strings at 0.6 each, and a 10 ms fade to 0 at the
  clip end.

### 3.3 The voice (`vox-line`, seed 3)

A voiced segment is a sum of the harmonics 1 to 20 of `f0`, with a
formant weight on each harmonic. The phase moves as for the guitar.

```text
voiced(t)  = sum over h = 1..20 of (1/h) * V(h * f0) * sin(phase_h)
V(f)       = exp(-((f - F1)/160)^2) + 0.7 * exp(-((f - F2)/220)^2) + 0.05
breath     = lp(hp), where lp(i) = lp(i-1) + 0.3 * (hp(i) - lp(i-1))
segment    = 10^(level/20) * env(t) * source
env        = a linear rise over the attack, and a linear fall over the release that ends at the segment end
```

| Vowel | F1 (Hz) | F2 (Hz) |
| --- | --- | --- |
| `u` | 350 | 800 |
| `ei` | 500 | 1900 |
| `e` | 500 | 1500 |
| `a` | 750 | 1200 |
| `i` | 300 | 2300 |

When one vowel follows another with no gap, cross-fade the weights `V`
over 20 ms. Keep the phase of each harmonic across segments.

| # | Sound | From | To | Source | f0 | Level (dB) | Attack | Release |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `t` | 0.52 | 0.55 | hp | | -10 | 1 ms | 10 ms |
| 2 | "to" vowel | 0.53 | 1.04 | voiced `u` | G4 392.00 | 0 | 10 ms | 10 ms |
| 3 | `d` | 1.04 | 1.05 | hp | | -16 | 1 ms | 5 ms |
| 4 | "day" vowel | 1.05 | 1.71 | voiced `ei` | A4 440.00 | 0 | 15 ms | 10 ms |
| 5 | `th` | 1.71 | 1.74 | hp | | -26 | 5 ms | 5 ms |
| 6 | "the" vowel | 1.74 | 2.06 | voiced `e` | G4 392.00 | -3 | 15 ms | 10 ms |
| 7 | `s` | 2.06 | 2.10 | hp | | -14 | 5 ms | 10 ms |
| 8 | "sun" vowel | 2.08 | 2.75 | voiced `a` | E4 329.63 | 0 | 15 ms | 10 ms |
| 9 | `n` | 2.75 | 3.00 | voiced `i` | E4 329.63 | -10 | 10 ms | 20 ms |
| 10 | breath | 3.25 | 3.75 | breath | | -30 | 0.1 beat | 0.4 beat |
| 11 | "is" vowel | 4.12 | 4.40 | voiced `i` | D4 293.66 | 0 | 20 ms | 10 ms |
| 12 | `z` | 4.40 | 4.55 | hp at -20 and voiced `i` at -12 | D4 293.66 | | 10 ms | 10 ms |
| 13 | `r` | 4.55 | 4.57 | voiced `i` | E4 329.63 | -10 | 5 ms | 5 ms |
| 14 | `ri` vowel | 4.57 | 5.02 | voiced `i` | E4 329.63 | 0 | 10 ms | 10 ms |
| 15 | `s` | 5.02 | 5.06 | hp | | -14 | 5 ms | 10 ms |
| 16 | "sing" vowel, held | 5.06 | 10.00 | voiced `i` | G4 392.00 | 0 | 30 ms | none |
| 17 | `ng` | 10.00 | 10.50 | voiced `u` | G4 392.00 | -8 | none | 0.5 beat |

From beat 6.50 to 10.50, the held note has a vibrato of 5.5 Hz. `f0` is
`392 * 2^(35/1200 * sin(2*pi*5.5*s))`, and the level moves by
`1.5 * sin(2*pi*5.5*s)` dB, where `s` is seconds from beat 6.50.

The onset table:

| Beat | Sound | Foot | Strength |
| --- | --- | --- | --- |
| 0.53 | to | 0.52 | 0.60 |
| 1.05 | day | 1.04 | 0.35 |
| 1.74 | the | 1.71 | 0.08 |
| 2.08 | sun | 2.06 | 0.25 |
| 2.76 | `n` | 2.75 | 0.03 |
| 3.30 | breath | 3.25 | 0.05 |
| 4.14 | is | 4.12 | 0.30 |
| 4.41 | `z` | 4.40 | 0.04 |
| 4.57 | `ri` | 4.55 | 0.02 |
| 5.06 | sing | 5.02 | 0.30 |
| 6.50 + 0.364 k, k = 0 to 9 | vibrato, false | the onset | 0.005 |

After the sound is made, check one fact. The breath (segment 10) must
be a quiet slice, and no other slice of the voice may be quiet. If the
check fails, lower the breath by 6 dB and make the sound again.

## 4. The slices

The prototype computes the slices of each clip by the rules of the
design, from the onset table and the levels of the sound:

1. **Blocks.** Cut the sound into blocks of 256 samples (11.6 ms). The
   level of a block is the root of the mean square of its samples, in
   dB.
2. **Loud level.** The 95th percentile of the block levels of the clip.
3. **Silence.** A block more than 45 dB under the loud level is silent.
   A silence is 3 silent blocks or more in a row.
4. **Starts of sound.** Find the first block that is not silent after
   a silence, or at the clip start. The start of sound is the first
   sample in that block whose absolute value is over the silence
   amplitude. The silence amplitude is the loud level minus 45 dB, as an
   amplitude.
5. **Onsets that the sensitivity keeps.** A row of the onset table stays
   when `strength >= 10^(-3 * s)`. `s` is the sensitivity of the clip
   in this window, from 0.0 to 1.0, 0.5 at the start. Keep `s` as an
   integer count of tenths, so that the test is exact.
6. **Slice starts.** The foot of each onset that stays, and each start
   of sound. A start of sound and a foot less than 30 ms apart give one
   start, at the foot.
7. **Slice ends.** A slice ends at the start of the next slice, or at
   the end of its sound, whichever comes first. The end of the sound is
   the sample after the last sample over the silence amplitude before
   the next silence, or the clip end.
8. **Short slices.** A slice shorter than 30 ms joins the slice beside
   it with the stronger onset.
9. **Quiet slices.** A slice whose loudest block is more than 24 dB
   under the loud level is quiet.
10. **Gaps.** A gap is a run of blocks, each more than 24 dB under the
    loud level, longer than 0.5 beat (`paw.opt.phrase_rest`).
11. **Phrases.** A phrase starts at a slice that is not quiet, after a
    gap or at the first such slice of the clip. It ends where the next
    gap starts, or at the last end of sound of the clip. A quiet slice
    in a gap is part of the gap.

The counts that the things to try expect:

| Clip | s = 0.0 | s = 0.1 | s = 0.2 | s = 0.5 | s = 0.6 | s = 0.8 |
| --- | --- | --- | --- | --- | --- | --- |
| `beat-a` | 4 | 9 | 9 | 16 | 17 | 17 |
| `gtr-verse` | 2 | 2 | 5 | 5 | 6 | 6 |
| `vox-line` | 3 | 3 | 5 | 8 | 10 | 20 |

The guitar at 0.1 keeps its two starts of sound only, because its
strongest onset is 0.50 and the threshold is 0.501. The voice at 0.1
keeps "to", the breath and "is", the starts of sound after silence.
"sun" (0.25) is under the threshold at 0.2 (0.251) by a small value.

Phrases at 0.5:

| Clip | Phrases (beats from the clip start) | Gap |
| --- | --- | --- |
| `beat-a` | 0 to 8 | none |
| `gtr-verse` | 0 to about 3.4, and 4.0 to 8.0 | about 3.4 to 4.0 |
| `vox-line` | 0.52 to 3.00, and 4.12 to 10.50 | about 3.00 to 4.12, with the breath in it |

## 5. The grid and the zoom

### 5.1 The arrange view

- The zoom is 6 columns a beat at the start. `zi` and `zo` double and
  halve it, from 3 to 24. The view scrolls to keep the cursor in view.
- The cursor is a block over its cell: from its point to the next grid
  line. Off the grid, it is one column in the color of the held cursor.

### 5.2 The audio clip view

- The body is 112 columns wide. Each open, and each `)z` `(z`, fits
  the clip: the clip length over 112 columns. For `vox-line` that is 9.33 columns a beat.
- `zi` doubles the zoom about the cursor. It stops at the last double
  that has 8 samples or more for each column. `zo` halves the zoom, and
  stops at a quarter of the fit. `zx` fits the clip again.
- A column shows the largest absolute sample in its time span.

### 5.3 The grid

- The ladder of `auto`, in beats: 64, 32, 16, 8, 4, 2, 1, 1/2, 1/4, and
  so on down to 1/4096.
- `auto` takes the finest rung whose cell is at least D columns wide. D
  is 2 at the start. `z[` halves D (down to 1), and `z]` doubles D (up
  to 16).
- With a fixed grid (`1/4`, `1/16`, `bar`), `z[` and `z]` halve and
  double the value. When the cell of a fixed grid is under one column,
  the keys and the ruler double it until it is one column or more.
- The label of a rung: `16 bars`, `8 bars`, `4 bars`, `2 bars`, `bar`,
  `1/2`, `1/4`, `1/8`, `1/16`, `1/32`, `1/64`. A finer rung shows its
  length in ms at 120 BPM: 1/32 of a beat is `15.6 ms`.
- The status line gives the grid: `grid auto 1/32`, `grid 1/16`, or
  `grid 1/16 → 1/8 here`.

The grid of `vox-line` at each zoom of the audio clip view, with D = 2:

| Zoom (columns a beat) | Auto grid | `l` moves |
| --- | --- | --- |
| 2.33 (a quarter of the fit) | 1/4 (a beat) | 2.33 columns |
| 9.33 (fit) | 1/16 | 2.33 columns |
| 18.7 | 1/32 | 2.33 columns |
| 37.3 | 1/64 | 2.33 columns |
| 74.7 | 15.6 ms | 2.33 columns |
| 149 | 7.8 ms | 2.33 columns |
| 299 | 3.9 ms | 2.33 columns |
| 597 | 1.95 ms | 2.33 columns |
| 1195 | 0.98 ms | 2.33 columns |

## 6. The screens

The screen has three layouts. `Enter` and `zw` change between the first
two. `<Space>va` gives the third.

### 6.1 The arrange view alone

```text
row 1      window bar: "Song"                       right: position, grid
row 2      ruler: bar numbers at the bar lines, ' at each beat
rows 3-4   Drums: row 3 the clip blocks with their names, row 4 a line of peaks
rows 5-6   Guitar
rows 7-8   Voice
row 9      empty
rows 10-29 dim text: "Enter on a clip opens its editor here.
           <Space>va shows the audio clip view below."
row 30     status line: mode pill, position, grid
row 31     message line
row 32     hints: "Enter open · <Space>va beside · h l grid · w b e clips · j k parts"
```

The part names take 14 columns on the left. A clip block has the color
of the clips, and its name at its start. The line of peaks uses
`▁▂▃▄▅▆▇█` for the largest absolute sample of each column.

### 6.2 The audio clip view in place

```text
row 1      window bar: "Song › Voice › vox-line"
           right: "2.3.06  3.0300 s  grid auto 1/16  onsets 0.5"
row 2      ruler: bar numbers and beats, as in the arrange view
row 3      cell band: ▔ over the columns of the cursor cell, and mark letters
row 4      phrases: ━ under each phrase, ┄ under a quiet slice in a gap
row 5      slices: ▾ at each slice start (▿ when quiet), ─ to its end of sound
row 6      onset table, when its switch is on: │ at each onset of the table,
           bright when the sensitivity keeps it, dim when not, and the
           strength under the cursor in the info band
rows 7-28  body: 22 rows, 11 over the center line and 11 under it
           columns 1-8: the scale, "0 dB" at the top, "-6" at half, "-12" at a quarter
           columns 9-120: the wave
row 29     info band: "slice 4 of 8 · phrase 1 of 2 · -9 dB · 8 slices"
row 30     status line
row 31     message line
row 32     hints: "zw up · w b e slices · )f (f phrases · z{ z} more or fewer · K describe"
```

The wave: for each column, the height is the peak times 11 rows. Over
the center line, draw full blocks `█` and one lower block
`▁▂▃▄▅▆▇` for the eighths that are left. Under the center line, draw
the mirror with full blocks and `▀` when the half row left is 0.5 or
more. A quiet slice draws in the dim color. Other clips of the lane
in the time span draw in the dim color too.

The cursor is a line: the column of its point, over rows 2 to 28, in
the color of the held cursor. The cell band on row 3 shows the cell.

The view shows the time span of the clip that it opened. After `d`, the
cut range is empty, and after `S` the two pieces show side by side.

### 6.3 The two views, one over the other (`<Space>va`)

```text
rows 1-8   the arrange view: rows 1 to 8 of the layout "alone"
row 9      a line ─ the width of the screen
rows 10-28 the audio clip view: window bar, ruler, cell band, phrases,
           slices, onset table, body of 12 rows, info band
rows 30-32 status, message, hints: of the window with the keys
```

The window with the keys has a bright window bar. The other has a dim
one. Each window has its own cursor.

### 6.4 Colors

Use the variables of the model page:

| Variable | Use |
| --- | --- |
| `--note` | clips and the wave |
| `--held` | the cursor line, and the cursor off the grid |
| `--step` | the cursor cell |
| `--vis` | a visual range (a background over the body columns of the range), and the pill of visual mode |
| `--dim` | quiet slices and dim text |
| `--nor` | the pill of normal mode |
| `--grab` | the pill of an operator that waits |

## 7. The keys

A count before a key repeats it. The status line shows the count and
an operator that waits, for example `2d`.

### 7.1 The arrange view

| Keys | Effect | Message |
| --- | --- | --- |
| `h` `l` | The grid line before, the next grid line | |
| `j` `k` | The part below, the part above | |
| `w` `b` | The next clip start of the part, this clip start or the one before | |
| `e` | The last cell of the clip (block cursor) | |
| `W` `B` | The next bar line, this bar line or the one before | |
| `0` `^` `$` | The song start, the first clip of the part, the end of the last clip | |
| `zi` `zo` | Zoom in, zoom out | `zoom 12 columns a beat` |
| `z[` `z]` | Finer grid, coarser grid | `grid auto 1/16` |
| `Enter` | Opens the audio clip view of the clip under the cursor in place, at the cursor tick when it is in the clip, else at the clip start | `Song › Voice › vox-line · 8 slices · 2 phrases`, or `no clip under the cursor` |
| `<Space>va` | Shows or hides the audio clip view under the arrange view, on the clip under the cursor | the same as `Enter` |
| `<Space><Space>` | Play from the cursor, or stop | |
| `K` | A float: the clip, its start and end, its length in s | |
| `Ctrl-o` `Ctrl-i` | Back and forward through the jumps | |
| `Esc` | Cancels a count | |

### 7.2 The audio clip view: motions

| Keys | Where the cursor goes | Message when it cannot move |
| --- | --- | --- |
| `h` `l` | The grid line before, the next grid line. From off the grid, the line on that side. | `start of vox-line` or `end of vox-line` |
| `w` | The next slice start. After the last slice, the clip end. | `end of vox-line: )z goes to the next clip of Voice` |
| `b` | The start of this slice, if the cursor is after it. Else the start of the slice before. Before the first slice, the clip start. | `start of vox-line: (z goes to the clip before` |
| `e` | The end of the sound of this slice, if the cursor is before it. Else the end of the sound of the next slice. | `end of vox-line` |
| `W` `B` | The next bar line, this bar line or the one before | as `h` `l` |
| `E` | The end of the bar. For a line cursor, the end of a bar is the next bar line. | as `l` |
| `0` `$` | The clip start, the clip end | |
| `^` | The first slice start | |
| `)f` `(f` | The next phrase start, the start of this phrase or the one before | `no phrase after the cursor` |
| `)z` `(z` | The next clip of the lane, the clip before, at the same offset from the clip start (or the clip start when the offset is out of the clip) | `no clip after vox-line on Voice` |
| `ma` `'a` | Set the mark `a`, go to the mark `a` | `mark a at 2.3.06` |
| `gP` | The playhead | |

`0`, `^`, `$`, `)f`, `(f`, `)z`, `(z`, `'a`, `gP`, `Enter` and `zw` are
jumps.

### 7.3 The audio clip view: the other keys

| Keys | Effect | Message |
| --- | --- | --- |
| `zi` `zo` `zx` | Zoom in, zoom out, fit the clip | `zoom 18.7 columns a beat, grid auto 1/32` |
| `z[` `z]` | Finer grid, coarser grid | `grid auto 1/32` |
| `z{` `z}` | Sensitivity up and down by 0.1 | `onsets 0.6: 10 slices` |
| `v` | Visual mode from the cursor. The range includes the cursor cell, except after a motion to an exact end. | |
| `o` | In visual mode, the other end of the range | |
| `is` `as` | The slice that holds the cursor, without and with the quiet after it. Before the first slice, the next slice. | |
| `ip` `ap` | The phrase, without and with the gap after it. From a gap, the next phrase. | |
| `ib` `ab` | The bar | |
| `ic` `ie` | The clip under the cursor, the whole clip | |
| `d` | With a motion, an object or a visual range: cut the range out of the clip. The pieces stay where they are. | `cut 0.42 s of vox-line` |
| `gl` | With a motion, an object or a visual range: loop the range, and play it | `loop 2.3.06 to 2.4.00` |
| `+` `-`, `Ctrl-a` `Ctrl-x` | 1 dB up or down, times the count: the visual range (visual mode stays), or the clip under the cursor | `gain -6.0 dB on 0.56 s of vox-line` |
| `S` | Split the clip at the cursor | `split vox-line at 2.3.06` |
| `u` `Ctrl-r` | Undo, redo | `undo: split vox-line at 2.3.06` |
| `gh` | Hear the slice under the cursor, from its start to its end of sound | `slice 4 of 8, 0.47 s` |
| `<Space><Space>` | Play from the cursor, or stop. With the switch `play only this clip`, only the clip of the view plays. | |
| `K` | A float, the list after this table. `Esc` closes it. | |
| `zw` | Up one level: the arrange view in this window. The arrange cursor takes the tick of the audio view, on the part of the clip. | `back in the arrange view at 2.3.06` |
| `zW` | The same as `zw` in the prototype, which has no scopes | |
| `Ctrl-o` `Ctrl-i` | Back and forward through the jumps, also across the two views | `vox-line at 2.3.06` |
| `Ctrl-w j` `Ctrl-w k` `Ctrl-w p` | With two windows: the window below, above, before | |
| `Esc` | Cancels a count, an operator or visual mode. With nothing to cancel, it gives the message. | `zw goes up to the arrange view, <Space>va shows this view under it` |

`zw` in the window of `<Space>va` does not change the window. It gives
the message `this window shows the clip under the arrange cursor:
<Space>va hides it, <C-w>p goes to the arrange view`.

The float of `K` gives:

1. The position and the time: `2.3.06, 3.0300 s, sample 22 712 of vox-line`.
2. The slice: `slice 4 of 8: foot 2.3.06, onset 2.3.08, strength 0.25,
   sound to 2.4.00`. A quiet slice adds `quiet`.
3. The phrase: `phrase 1 of 2: 2.1.52 to 2.4.00`, or `in a gap`.
4. The level at the cursor: `-9 dB under the loud level`.
5. One dim line: `Prototype: the slices come from a table, not from a
   measurement.`

### 7.4 The window of `<Space>va`

- It shows the clip under the arrange cursor. When the arrange cursor
  moves to another clip, the window shows that clip, and its cursor
  takes the arrange tick.
- When the arrange cursor is not on a clip, the window keeps its clip,
  and its window bar adds `(not under the arrange cursor)`.
- A move in one window does not move the cursor of the other.

### 7.5 Edits and undo

- Each `d`, `S`, `+`, `-`, `Ctrl-a` and `Ctrl-x` is one undo step. Its
  message is its line in the list "Undo steps".
- `+` and `-` on a range split the pieces at the range edges and change
  the gain of the pieces in the range.
- The slices are computed again from the new sound after each edit.
- The sounds play through Web Audio. Each piece plays with its gain and
  with 2 ms fades at its edges.

## 8. The start

- The arrange view alone, at 6 columns a beat, `grid auto 1/8`.
- The cursor on Voice at `2.3.00`.
- The sensitivity 0.5 for each clip.
- The message: `Enter opens the clip under the cursor. Try the list.`

## 9. Things to try

Each item gives the keys, what to look at, and the owner question that
it answers (the numbers of the questions of the design doc).

1. **Open in place (question 3).** Press `Enter`. The audio clip view
   of `vox-line` fills the window, at `2.3.00`, inside "the". The
   message is `Song › Voice › vox-line · 8 slices · 2 phrases`.
2. **Slices and the grid (questions 1 and 7).** Press `w`. The cursor
   goes to the foot of "sun", `2.3.06`, off the grid. Press `l`: the
   next grid line, `2.3.25`. Press `b`: back to `2.3.06`. Press `e`:
   the end of the sound of "sun", `2.4.00`, an exact point. Compare
   `e` in the arrange view, which rests on the last cell of a clip.
3. **The things of the clip.** Press `^` (`2.1.52`, the first slice),
   `$` (`5.1.00`, the clip end), `0` (`2.1.00`). Press `)f` two times:
   `2.1.52`, then `3.1.12`. Press `(f`: `2.1.52`.
4. **The held note and the zoom (question 1).** Press `)f` and then `w`
   two times: `3.2.02`, the start of "sing". Press `w`: the clip end,
   because the held note has no more slices. Press `B` back into the
   note and `l` a few times: the grid is 1/16. Press `zi` three times
   and read the status line: `1/32`, `1/64`, then `15.6 ms`. Each `l`
   moves about 2 columns at each zoom. Press `zx`.
5. **Too many and too few (question 5).** Press `z{`: `onsets 0.6: 10
   slices`, with `n` and `ri`. Press `z{` two more times: `onsets 0.8:
   20 slices`. The vibrato of the held note gives 10 false slices.
   Press `z}` seven times: `onsets 0.1: 3 slices`, the starts of
   sound. Press `z{` four times to return to 0.5.
6. **The guitar (questions 1 and 5).** Press `zw`, `k` to Guitar, `b`
   to the start of `gtr-verse`, and `Enter`. The message says 5 slices. Press `z{`: 6 slices, with
   the hammer-on at `2.2.00`. The slide from `2.3.00` to `2.3.30` never
   gets a slice: move over it with `l`.
7. **The foot of a swell.** In the guitar, press `0` and `)f`:
   `3.1.00`, the start of the second phrase. Press `K`: the foot is `3.1.00`, and the
   onset is `3.1.30`. The slice starts where the swell starts, not in
   its middle.
8. **A breath (question 4).** Press `zw`, `j` and `Enter` to open
   `vox-line` again. Press `0`, then `w` five times: `2.4.25`, the
   breath. The slice is dim. Press `vis`: the breath, 0.5 beat.
   Press `6-`. The message is `gain -6.0 dB on 0.25 s of vox-line`,
   and the list "Undo steps" shows it. Press `Esc`, then `vip` in the
   gap: the next phrase, as `ip` in the piano roll.
9. **`is` and `as` (question 4).** Press `Esc` and `0`. Press `)f` two
   times and `w` two times: `3.2.02`, "sing". Press `dis`: `cut 2.74 s
   of vox-line`, up to the end of the sound at `4.3.50`. Press `u`.
   Press `das`: `cut 3.49 s of vox-line`, up to the clip end. Press
   `u`.
10. **Hear (question 4).** Press `gh` on a few slices. Press
    `<Space><Space>` to play from the cursor, and again to stop. Press
    `gP`.
11. **Leave and return (questions 2 and 3).** Press `0` and `w`
    four times: `2.3.06`, "sun". Press `S`:
    `split vox-line at 2.3.06`. Press `zw`: the arrange view, with the
    cursor at `2.3.06` on Voice, one column wide because it is off the
    grid. Press `Ctrl-o`: back in the audio clip view at `2.3.06`.
    Press `Esc` and read the message.
12. **Beside the arrange view (question 6).** Press `zw`, then
    `<Space>va`. Press `k`: the lower window shows `gtr-verse`.
    Press `j`: it shows `vox-line` again. Press `Ctrl-w j` and `w`:
    only the lower cursor moves. Press `zw` there and read the message.
13. **Drums.** Press `<Space>va` to hide the lower window. Press `k`
    two times and `Enter`: `beat-a`, 16 slices. Press `z}` three times:
    `onsets 0.2: 9 slices`, the kicks and the snares. Press `)z`:
    `beat-b`, at the same offset in the clip, with 16 slices at 0.5.
14. **A fixed grid (question 1).** Click `1/16`. Press `zo` two times.
    The status line says `grid 1/16 → 1/8 here`, and `l` moves half a
    beat. Click `auto`: `grid auto 1/4`.

## 10. What the prototype leaves out

- Warp markers, regions, fades of `\fi` `\fo`, the spectrogram, more
  than one scope level, and the command line.
- A real onset measurement: the tables stand in for it.
- The piano roll. Its keys stay as the model prototype gives them.
