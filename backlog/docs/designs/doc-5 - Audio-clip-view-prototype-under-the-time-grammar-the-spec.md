---
id: doc-5
title: 'Audio clip view prototype under the time grammar: the spec'
type: specification
created_date: '2026-12-16T08:12:00Z'
---

# Audio clip view prototype under the time grammar: the spec

Superseded by architecture/decisions/0188 (2026-12-16). The owner picked proposal B and its round 3. This page stays as the record of proposal A.

Status: a spec for the orchestrator to build. Internal text
(ASD-STE100). Date: 2026-12-16. The grammar is in the document "The
time grammar: the second proposal", beside this one. Read its part
"The grammar of time, as a reference" first.

## 1. What the prototype is for

The owner tries the grammar with the hands and the ears before paw
gets code. The prototype must let the owner answer these questions.

1. Does `h` `l` feel right when the step follows the zoom?
2. Do slices, phrases and the detail work on a guitar and a voice, and
   where do they fail?
3. Does the sound of each move help?
4. Is `Enter` in and `Backspace` out one rule that the hands keep?
5. Is a fine key necessary?

So the prototype finds the slices from the samples. It does not read
them from the tables of this spec. A fault of the analysis must show.

## 2. The build

- One HTML file with its script and its style. No network, no
  library, no build step.
- The screen is a grid of 120 by 36 cells of a monospace font, drawn
  with characters only, as a terminal draws. No pixel waveform. The
  grid scales to the width of the browser window.
- The Web Audio API makes and plays the sounds. Sample rate 44 100,
  one channel. The page starts the audio at the first key.
- The keyboard does all. A click only gives the page the focus.
- The page calls `preventDefault` for each key that it maps, also
  `Backspace`, `Ctrl-o`, `Ctrl-i`, `Ctrl-f`, `Ctrl-b`, `Ctrl-r`,
  `Ctrl-6` and the space bar. A browser does not give `Ctrl-w` to a
  page, so the prototype has no window keys.
- The colors: a dark background. The cursor is a reverse column. The
  cursor off a line is amber. The playhead is a thin amber line. A
  selection has a blue background. A bright mark is white, a dim mark
  is gray. The mode pill is green for `NORMAL` and blue for `VISUAL`.
- Random numbers come from `mulberry32` with the seed that each sound
  names, as values from -1 up to 1. Each load gives the same samples.

## 3. The song

The song is 100 bpm in 4/4, so a beat is 0.6 s. It has three parts,
each with one audio clip that starts at bar 1.

| Part | Clip | Length | In tempo |
| --- | --- | --- | --- |
| Drums | `loop` | 4.8 s: 2 bars | Yes |
| Guitar | `line` | 9.0 s | No |
| Voice | `take 3` | 8.0 s | No |

## 4. The three sounds

Scale each sound at the end so that its largest sample has the peak
that its part names.

### 4.1 Drums: `loop` (seed 1, peak 0.9)

A step is 0.15 s. Step `n` starts at `n × 0.15` seconds.

| Voice | Steps | Level |
| --- | --- | --- |
| Kick | 0, 7, 10, 16, 22, 26 | 0.9 |
| Snare | 4, 12, 20 | 0.7 |
| Flam | two snares at 4.200 s and 4.225 s | 0.5 and 0.7 |
| Ghost snare | 15, 31 | 0.09 |
| Closed hat | each even step but 6 and 22 | 0.18 |
| Open hat | 6, 22 | 0.25 |

- Kick, 0.4 s: a sine whose frequency is `50 + 100·exp(-t/0.02)` Hz,
  times `exp(-t/0.09)`.
- Snare, 0.3 s: `0.7·h·exp(-t/0.07) + 0.5·sin(2π·190·t)·exp(-t/0.05)`.
  `h` is white noise less its one-pole low pass at 1500 Hz.
- Hat: white noise through two first differences, times
  `exp(-t/0.015)` (closed) or `exp(-t/0.09)` (open).

The ghost snares test `zr`. The flam tests `zm`.

### 4.2 Guitar: `line` (seed 2, peak 0.8)

One note sounds at a time. The tone of a note is the sum of harmonics
`k` from 1 to 8, each `(1/k)·exp(-(t - p)/(1.8/k))·sin(phase_k)`. `p`
is the time of the last pluck. Each phase adds `2π·k·f/44100` for each
sample, so a change of the frequency `f` makes no jump.

| Note | Start | Pitch | How it starts |
| --- | --- | --- | --- |
| 1 | 0.20 s | E3, 164.81 Hz | A firm pluck: an attack of 3 ms |
| 2 | 1.02 s | G3, 196.00 Hz | A soft pluck: an attack of 45 ms |
| 3 | 1.80 s | A3, 220.00 Hz | Legato, a hammer-on: `f` moves in 15 ms, the level goes to 1.12 times, no pluck |
| 4 | 2.55 s | B3, 246.94 Hz | Legato, a slide: `f` moves in 120 ms, the level stays, no pluck |
| 5 | 3.60 s | D4, 293.66 Hz | A firm pluck |
| 6 | 4.40 s | E4, 329.63 Hz | A swell: a pluck with an attack of 400 ms |
| 7 | 5.90 s | D4, 293.66 Hz | Legato, a pull-off: `f` moves in 10 ms, the level goes to 0.71 times, no pluck |
| 8 | 6.60 s | B3, 246.94 Hz | A soft pluck: an attack of 60 ms. It rings to the end |

- A pluck sets `p`, sets each phase to 0, and fades the note before to
  nothing in 10 ms. The attack is a raised cosine from 0 to 1.
- A firm pluck adds white noise times `0.3·exp(-t/0.004)` for 12 ms.
- A legato start moves `f` in a straight line. It does not set `p`.

### 4.3 Voice: `take 3` (seed 3, peak 0.6)

White noise at 0.0003 sounds for all of the clip. A voiced sound at the
pitch `f0` is the sum of each harmonic `k` with `k·f0` under 5000 Hz:
`(1/k)·G(k·f0)·sin(phase_k)`. `G(f)` is the sum over the three
formants of `g / (1 + ((f - F)/B)²)`, with `g` 1, 0.5 and 0.25 and `B`
80, 90 and 120 Hz. Divide by the sum of `(1/k)·G(k·f0)`, so that each
vowel has the same level.

| Vowel | F1 | F2 | F3 |
| --- | --- | --- | --- |
| a | 800 | 1150 | 2900 |
| i | 270 | 2290 | 3010 |
| o | 450 | 800 | 2830 |

| From | To | What sounds |
| --- | --- | --- |
| 0.25 s | 0.60 s | A breath at 0.008: white noise through one first difference and a one-pole low pass at 3 kHz, with a raised cosine for its level |
| 0.62 s | 1.05 s | A3 (220 Hz), vowel a, level 0.5, attack 25 ms |
| 1.05 s | 1.09 s | The consonant l: the level falls to 0.25 times and returns, 20 ms each way. `f0` moves to 261.63 Hz |
| 1.09 s | 1.50 s | C4 (261.63 Hz), vowel i |
| 1.50 s | 1.59 s | The consonant s: no voice. White noise through two first differences at 0.12 |
| 1.59 s | 2.20 s | B3 (246.94 Hz), vowel o, attack 20 ms |
| 2.20 s | 2.90 s | Legato: `f0` moves to 220 Hz in 30 ms and the formants move to a in 40 ms. The level stays. A release of 80 ms ends at 2.90 s |
| 3.05 s | 3.45 s | A breath at 0.01 |
| 3.47 s | 3.48 s | The consonant t: white noise at 0.25 times `exp(-t/0.003)` |
| 3.48 s | 3.95 s | D4 (293.66 Hz), vowel a, attack 10 ms |
| 3.95 s | 4.00 s | The consonant n: the level falls to 0.3 times and returns, 25 ms each way. `f0` moves to 329.63 Hz |
| 4.00 s | 4.45 s | E4 (329.63 Hz), vowel a |
| 4.45 s | 7.60 s | Legato into the long note: `f0` moves to 293.66 Hz in 30 ms, the formants to o in 40 ms. A vibrato of 5.5 Hz and 35 cents comes in from 5.3 s to 5.8 s. The level stays to 6.6 s, then falls to nothing at 7.60 s as a raised cosine |

## 5. The analysis

The page computes these values one time for each sound.

1. **Level.** The RMS in dB of each block of 10 ms, and the mean of
   each three blocks.
2. **Gate and floor.** The gate is 24 dB under the loudest block, and
   not under -48 dBFS. The floor is 48 dB under the loudest block, and
   not under -72 dBFS.
3. **Phrases.** A run of blocks over the gate is loud. Join two loud
   runs when the rest between them is shorter than half a beat (0.3 s).
   A phrase is a joined run with its attack and its decay. Its start
   goes back while the block is over the floor and the level falls. Its
   end goes on while the block is over the floor and the level falls.
   What is between two phrases is a gap.
4. **Onsets**, as ADR 0186. A `Hann` window of 1024 samples, a hop of
   256. The magnitude is `log(1 + 100·|X|)`. The flux of a hop is the
   sum over the bins of the rise over the largest of the three bins
   around it in the hop before. An onset is a hop whose flux is the
   largest of 3 hops each way, and 1.5 times over the mean of the 17
   hops before and the 12 hops after. Its strength is its flux divided
   by the largest flux. Its place is the sample of the largest rise of
   the energy of 1 ms in the two hops before it and the hop after it.
5. **Foot.** From the place of the onset, go back in steps of 1 ms
   while the level of 5 ms falls by 0.1 dB or more. Stop after 500 ms
   or at the slice before. Then go to the last zero of the sound in the
   3 ms before.
6. **Slices.** For a detail `d`, a slice starts at each start of a
   phrase, and at the foot of each onset with a strength of `10^(-3 d)`
   or more. With `d` 0, only the phrases give slices. Drop an onset
   that is less than 30 ms after a start of a phrase. A slice ends at
   the last block over the floor before the next slice, or at the next
   slice.

After the build, the analysis must give one phrase for `loop`, one for
`line` and two for `take 3`. If it does not, change the level of the
breaths or of the hats in the sound. Do not change a rule of the
analysis.

## 6. The screens

The window has three levels: the song, a clip, a slice. The first row
is the window bar with the path. The last five rows are the same at
each level.

### 6.1 The song (the arrange view)

```text
▌ Song                                                                              1.1.00 · 0:00.000
        1       2       3       4       5
 Drums  ▏loop
        ▏█▂▃▁█▂▃▁█▂▃▁█▂▃▁
 Guitar ▏line
        ▏▅▅▄▄▅▄▄▃▅▅▄▃▁▃▅▅▄▄▅▅▄▄▃▃▂▂▁▁▁▁
 Voice  ▏take 3
        ▏ ▁▅▅▅▅▅▅▅▅▁▁▅▅▅▅▅▅▅▅▅▅▅▅▅▄▂
```

- Columns 1 to 8 are the part headers. The time starts at column 9.
- The zoom starts at 2 columns for a beat, as in paw. Each part is 4
  rows: a name row and three rows of the level of each column.
- The cursor is the cell of its step on the row of its part.

### 6.2 A clip (the audio clip view)

```text
▌ Song › Drums › loop                                1.2.50 · 0:00.900 · file 0:00.900 · gain +0.0 dB
     1                   ·                   ·                   ·                   2
     0s                  0.6                 1.2                 1.8                 2.4
     ▏         ▾    ·    ▾         ▾    ·    ▾         ▾         ▾    ·    ▾         ▾
  0                 ┃
                    ┃
     █              ┃    █                                  █                        █
     █▄             ┃    █▄                  █              █▄             █         █▄
 -24 ██▄▁  ▂   ▂    ┃    ██▄▁  ▂   ▂    ▂    █▄▁  ▂    ▂    ██▄▁  ▂   ▂    █▄▁  ▂    ██▄▁
 -48 ████▄▄█▄▄▄█▄▄▄▄┃▄▄▄▄████▄▄█▄▄▄█▄▄▄▄█▄▄▄▄███▄▄█▄▄▄▄█▄▄▄▄████▄▄█▄▄▄█▄▄▄▄███▄▄█▄▄▄▄████
 slice 3 of 14 · phrase 1 of 1 · peak -9.2 dB · next slice in 0.150 s
 NORMAL·audio  step ~1/32 · detail 0.5 · 14 slices · zoom 8 · audition on
 14 slices in loop (detail 0.5)
 h l step · w b e slices · )f (f phrases · zr zm detail · gh hear · Enter in · Backspace out
 v select · d S + - u edit · zi zo zoom · z[ z] step · { } fine · \a \o \t \g switches
```

The picture is a sketch of the layout, not of the true waveform.

| Rows | What they show |
| --- | --- |
| 1 | The window bar: the path at the left. At the right, the bar, the beat and the hundredths of the cursor, the time of the song, the time of the file and the gain. Under 1 ms for a column, the sample too |
| 2 | The ruler of the song: bar numbers and a dot at each beat |
| 3 | The time of the file, a label at each round value that is 10 columns or more from the label before |
| 4 | The band of slices: `▏` a start of a phrase, `▾` bright an onset that the detail takes, `·` dim an onset that it does not take, `╌` a gap. With the truth switch, `┬` at each true start of the tables |
| 5 to 30 | The body, with a scale of 5 columns at the left: 0, -24 and -48 dB |
| 31 | The info row: the slice and the phrase of the cursor with their counts, the peak at the cursor, the time to the next slice |
| 32 | The status line: the mode, the step, the detail, the count of slices, the zoom, the audition |
| 33 | The message of the last key |
| 34, 35 | The key hints |

The body: column `c` holds the samples of its time. Its height is
`(dB + 48) / 48` of the 26 rows, from the bottom, for the largest
sample of the column in dB. The gain of the clip adds to the dB. Draw
it with the eighth blocks `▁▂▃▄▅▆▇█`. A column in a deleted time is
empty, with `╌` on the bottom row. A split is a dim `┊` through the
body.

The cursor is a reverse column through rows 4 to 30. The window opens
with the clip across the width: the largest zoom, by halves from 4096,
that shows all of it.

### 6.3 A slice

The same screen. The path has one more level,
`Song › Drums › loop › slice 3`. The time of `an` fills the window,
with 1/8 of the width as a margin on each side.

## 7. The keys

A count before a key multiplies it. Each key gives a message on row 33
when the table names one. A motion that cannot move gives no message.

### 7.1 At each level

| Keys | Effect | What shows |
| --- | --- | --- |
| `h` `l` | One step earlier, later. From off a line, to the line beside the cursor | The cursor moves. The window bar gives the place. The view scrolls to keep the cursor in sight |
| `W` `B` | The next bar, and this bar or the one before | The cursor |
| `0` `$` | The start and the end of the song (level 1) or of the clip | The cursor |
| `zi` `zo` | Twice and half the columns of a beat, about the cursor. From 0.125 to 64 at the song, to 4096 in a clip | The step in the status line follows. `zoom 16 · step ~1/64` |
| `z[` `z]` | With `auto`: the width of the step, from 1/8 of a column to 8 columns. With a fixed grid: half and twice the value | `step ~1/128 (half a column)` |
| `:grid auto`, `:grid 1/16`, `:grid 1/8t`, `:grid 10ms` | Sets the grid of the window | `step 1/16`. When a fixed step is under a column, the status line gives `grid 1/16 · 4 a column` in amber |
| `Ctrl-f` `Ctrl-b` | One window of time later, earlier | The view and the cursor |
| `Space Space` | Plays from the cursor, or stops | The playhead moves. At the song, the three clips sound together |
| `Enter` | In (7.4) | The path gets a level |
| `Backspace`, `zw` | Out one level (7.4) | The path loses a level |
| `zW` | Out to the song | |
| `Ctrl-o` `Ctrl-i` | Back and forward on the jump list. In, out, `0`, `$`, `)f`, `(f` and a mark put the place before on the list | The level and the cursor of the place |
| `Ctrl-6` | The alternate: what this window showed before | It works, and no hint names it |
| `Space c e` | In a clip: out. At the song: into the clip under the cursor | As `Enter` and `Backspace` |
| `Esc` | Cancels a count, an operator, a selection. A second `Esc` with nothing to cancel gives the hint | `Backspace goes out to Song › Drums` |
| `u` `Ctrl-r` | Undo, redo | `undid split loop at 1.2.50` |

### 7.2 At the song

| Keys | Effect |
| --- | --- |
| `j` `k` | The next and the previous part, at the same time |
| `w` `b` `e` | The start of the next clip, of this clip, and the last step of the clip |

The grid is `auto` at two columns. At the zoom of the start it is one
beat.

### 7.3 In a clip and in a slice

| Keys | Effect | What shows, what sounds |
| --- | --- | --- |
| `w` `b` | The start of the next slice. The start of this slice, or of the one before. After the last slice, the end of the clip | With the audition on, the first 250 ms at the new place |
| `e` | The last step of the sound of this slice, or of the next | The audition |
| `^` | The start of the first slice | |
| `)f` `(f` | The start of the next phrase. The start of this phrase or the one before | The audition |
| `zr` `zm` | The detail up and down by 0.1 | Marks of row 4 turn bright or dim at once. `16 slices in loop (detail 0.6)` |
| `zR` `zM` | The detail 1 and 0 | `2 slices in take 3 (detail 0: phrases only)` |
| `gh` | Plays from the cursor to the end of the sound of the slice. In visual mode, the selection | The playhead moves. The cursor stays |
| `{` `}` | A fine move: 1/8 of a step earlier, later | The cursor column turns amber when it is off a line. The status line gives the offset in ms |
| `ma` to `mz` | Puts a mark at the cursor | A letter on row 2. `mark a at 1.3.25` |
| `)'` `('` | The next mark and the one before | The audition |
| `v` | Starts and stops visual mode. The selection takes the time from the cell where it started to the cell of the cursor, with both cells | A blue background. `o` goes to the other end |
| `d` and a motion or an object, `x`, `d` in visual mode | Deletes the time: a gap stays. `x` deletes the cell of the cursor | `deleted 0.150 s of loop` |
| `S` | Splits the clip at the cursor | A dim `┊`. `split loop at 1.2.50` |
| `+` `-` | The gain of the clip, 1 dB. In visual mode, of the selection: the clip splits at its two edges, and the piece gets the gain | `loop gain +1.0 dB`. The body grows |
| `in` `an` | After `d`, `v` or `gh`: the sound of the slice. The slice up to the next slice. In a gap: the gap | |
| `ip` `ap` | The phrase. The phrase with the gap after it. In a gap: the gap | |
| `ib` `ie` | The bar. The whole clip | |
| `Enter` in visual mode | The selection fills the window, as a slice does | |

`h` `l` play the length of the step when the audition is on, not less
than 30 ms and not more than 250 ms. Each piece of sound has a fade of
5 ms at each end. No move sounds while the song plays.

The grid is `auto` at one column. An operator with a motion takes the
time from the cursor up to the place, and the end is not part of it.

### 7.4 In and out

| At | `Enter` | `Backspace` |
| --- | --- | --- |
| The song, on a clip | The clip, across the width. The time of the cursor stays when it is in the clip. Else the cursor goes to the start of the clip | `this window shows the song` |
| The song, off a clip | `no clip under the cursor` | The same |
| A clip | The slice under the cursor fills the window. In a gap, the gap | The song, with its zoom and scroll as they were. The cursor is at the time that it has now, on the part of the clip |
| A slice | `nothing smaller here: zr gives more slices` | The clip, with its zoom and scroll as they were. The time of the cursor stays |

### 7.5 The switches of the prototype

The keys of the table are for the test only. paw gets only `\a`.

| Keys | Effect | Start |
| --- | --- | --- |
| `\a` | The audition of moves, on or off | On |
| `\o` | Where a slice starts: at the foot, or at the measured onset | The foot |
| `\t` | Shows or hides the true starts of the tables on row 4 | Hidden |
| `\g` | The grid: `auto`, or fixed at the step of now | `auto` |
| `\1` `\2` `\3` | At the song: the cursor to the drums, the guitar, the voice | |

## 8. Things to try

Each line is a task. The owner says after each one if the keys were
the keys that the hands wanted.

1. **In and out.** At the song, `j` to the guitar, `Enter`, `w` `w`,
   `Enter`, `Backspace`, `Backspace`. Then `Ctrl-o` two times and
   `Ctrl-i`. Then `Esc` `Esc` in a clip, and read the hint.
2. **The step and the zoom.** In `loop`, press `l` ten times. `zo`
   three times, and `l` again. `zi` eight times, and `l` again. Read
   the step in the status line each time.
3. **A fixed grid.** `\g`, then `zo` until the status line turns amber.
   Press `l`. Then `:grid auto`.
4. **Drums.** Split before the second snare: `w` to it, `S`. Delete
   the hit: `din`. Undo both.
5. **A ghost note and a flam.** With `3w` and `w`, find that `w` does
   not stop at the ghost snare of step 15. `zr` until its mark is
   bright. Go to the flam at 4.2 s: `zm` until it is one slice.
6. **Soft and legato starts.** In `line`, press `w` from the start to
   the end at the detail 0.5, and count the stops. `\t` shows the
   eight true starts. `zr` to 1, and count again. Note the starts that
   no detail finds.
7. **The swell.** Go to note 6 with `w`. `gh`. Then `\o`, `b`, `w` and
   `gh` again: the measured onset is in the rise. Decide which place
   is right for a split.
8. **A place with no slice.** Split before note 4, the slide. Use
   `Enter` on the slice and `h` `l` with the sound. Then do the same
   with `z[` and no zoom. Then with `{` `}`. Say which was best.
9. **Phrases and breaths.** In `take 3`, `0`, then `)f` `)f`: the
   cursor is at the start of the second phrase. `h` goes into the gap
   before it, and `dip` deletes the gap with its breath. Turn the first
   breath down 12 dB: `0`, `vip`, `12-`.
10. **The long note.** Go to the long note with `w`. `e` goes to the
    end of its sound. Find the start of the vibrato with `l` and the
    ear. Select from there to the end, `v` `$`, and turn it down.
11. **Counts.** `3w`, `2)f`, `d2w`, `u`, `5l`, `v3l`, `gh`.
12. **The audition.** Do task 4 with `\a` off. Say if the sound of each
    move helped, and if it tires.

## 9. What the prototype does not do

- No fades, no warp markers, no trim of an edge, no insert mode.
- No second window, so `Ctrl-w` and a split are not there.
- No devices: a piece of sound plays dry.
- No registers: `d` deletes, and nothing pastes.
- The cost of a key is not a subject. The painter of paw is another
  design.
