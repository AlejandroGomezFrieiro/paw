# Piano roll: the design of the default MIDI editor (bundle PR)

Status: design for the owner, nothing built. Date: 2026-11-29. Base:
main at 9ab24d29. It replaces the first draft, `piano-roll-ux.md` of
2026-11-23, which the owner did not answer. The first draft is still right
about most problems, so this design keeps its findings and its prior art,
checks each one again on today's main, and adds what the decisions since
then changed: the one time axis (ADR 0035), positions in ticks and one
rule for each class of motion (ADR 0036), the ruler of rows and marks
(ADR 0041 and ADR 0044), heads by kind (ADR 0034), the clips of a lane in
one list (ADR 0046), `Note.lyric` (A2) and the modifier stack core (M1).

The owner said, on 2026-11-23:

```text
Piano-roll UX is something we will have to refine, as it's the default
(but not necessarily only!) editor view for midi
```

The words are those of the architecture plan: part, lane, take, comp,
clip, stack, render, producer. The keys obey the key rule
(`docs/reference/key-rule.md`). The design obeys the decisions of ADR
0003, ADR 0018, ADR 0022, ADR 0026 and ADR 0036.

Contents:

1. The jobs of a musician in the roll
2. The roll today, from real screens
3. How other piano rolls do the same jobs
4. Goals and limits
5. What the roll shows
6. The time grid in song ticks
7. Layout and golden screens
8. Keys
9. Modes and states
10. Modifier stacks: ink and ghosts
11. Takes and comps
12. Other clips of the part, and other parts
13. Notes with lyrics and producer controls
14. A second editor of the same clip kind
15. Errors and empty states
16. Speed
17. What the graphical window gets later
18. Build bundles and their acceptance criteria
19. Questions for the owner

Legend of the designed screens. Each screen is text, as a golden file of
the terminal keeps it, but the colors are gone, so some glyphs stand for
a color:

| Glyph | Meaning |
| --- | --- |
| `█` after a name | A note of the clip (ink), filled with the color of the part |
| `▒` | A chosen note (visual mode) |
| `░` | What plays, where the stack changed it (a ghost) |
| `┄` | A note of another take of the lane (a ghost) |
| `▓` | A note of another clip of the same lane, outside the range |
| `╌` | A note of another part (context, as today) |
| `▐` at the start of a note | The note starts in the second half of its cell |
| `▸` in the key column, `▼` in the ruler | The row and the column of the cursor |
| `▮` | The cursor on an empty cell, on the grid |
| `╎` | The cursor off the grid (one column, color `CursorOff`) |
| `┄3` in the key column | A folded gap of three empty rows |

---

## 1. The jobs of a musician in the roll

The list is in order of how often a musician does each job, from the
most frequent. The order comes from the key counts of the first draft,
from the bench scenarios (`bench/edit.lua`, `bench/redraw.lua`), and from
the work of the owner in the recording sessions of 2026-11-23. Each job
names the part of the design that serves it.

| # | Job | What the musician needs | Served by |
| --- | --- | --- | --- |
| 1 | Look at a phrase and hear it | All notes of the clip at once, play from the cursor, hear one pitch | Layout (fit, folds), `gh`, the leader play keys |
| 2 | Fix a wrong note | Find it, change its pitch, delete it | Motions, `+ -`, `x`, `K` |
| 3 | Fix the timing | Move a note or a chord in time, change a length, snap to the grid | `< >`, `H L`, `Alt-h Alt-l`, `=`, the time grid |
| 4 | Enter new notes | Draw with the pencil, enter chords by name, enter from a MIDI keyboard | Insert mode, `c`, `C`, step input (unchanged) |
| 5 | Shape the dynamics | Change the velocity of one note, a chord, a phrase, draw a ramp | `[ ]`, the velocity lane |
| 6 | Copy and repeat | Copy a bar, a phrase, a voice, and paste it later | Objects (`ib` `ip` `iv`), `y`, `p` |
| 7 | Change a group of notes | Choose by chord, voice, pitch, then transpose or move | Objects, visual mode, operators |
| 8 | Draw a controller | Modulation, sustain, expression over a range | Lanes under the notes |
| 9 | Compare with the other parts | See the bass under the melody, see the chord | Context notes, the chord row |
| 10 | Comp after a recording | Choose the best bar of each take | The comp row, `\t`, `\c` |
| 11 | Hear the result of a stack | See the notes that play after quantize or an arpeggio | `\m`, ghosts |
| 12 | Shape one note | A bend, pressure, a vibrato, a lyric | Note lanes, the note line, `\w` |
| 13 | Use another editor for one job | The score for spelling, the list for exact values | `\v`, a second window |

The first seven jobs are nine of ten uses of the roll. They work today,
but the frame of the roll hides most of the notes at 80 by 24 (job 1),
and `K` gives time in beats from the clip start, not in bars (jobs 2 and
3). The design fixes job 1 first, because every other job starts there.

---

## 2. The roll today, from real screens

### 2.1 How the screens were taken

The screens come from the dev build of the base commit, through
`tests/tools/run.sh --clean --no-plugins --audio null --headless` with a
script in the scratchpad (`roll/roll.lua`). The script makes the test
song of this design, presses real keys, and writes
`paw.api.ui_frame_snapshot` at 80 by 24 and at 120 by 40.

The test song is the song of every golden screen in this design, so a
build ticket can make it in a test with no file of the machine:

- Part Keys, clip "verse", 4 bars from 1.1. Chords C, Am, F and G in half
  notes of a bar each (F2 to G3), velocity 75 to 85. A melody of 13 notes
  from B4 to G5, velocity 80 to 112. One note G4 off the grid at beat
  5.4 (2.2.40), half a beat long, velocity 64. A modulation ramp (CC 1) in
  four steps. A per-note bend on the E5 at 2.1.
- Clip "verse 2" on the same part, at beat 16.3125 (5.1.31), off the
  grid, with two notes.
- Part Bass, clip "low", 4 bars of whole notes.
- Part Empty, clip "blank", 1 bar with no notes.

The script takes 17 captures. The table names the ones that this
design cites:

| Capture | Keys | What it shows |
| --- | --- | --- |
| 2 | `Enter` on "verse" | The split under the arrange view |
| 3 | `<C-w>o` | The roll alone, with the toolbar |
| 4 | `kkk...ww` | The cursor on a melody note, the bend glyph `↗` |
| 5 | `K` | The description of the note |
| 6 | `vic` | The chord at the cursor |
| 8 | `gC` | The curve window of the strip |
| 9 | `i` | The pencil, and the message that stays |
| 12 | `paw.takes.new` on "verse" | The roll after a new take |
| 13 | `]t` | The next part becomes the edited part |
| 14 | `$lll` | The cursor stops at the clip end |
| 16 | the strip on CC 1, from Lua | The strip shows one controller |
| 17 | the clip "blank" | An empty clip |

### 2.2 Enter on a clip, at 80 by 24

Capture 2, at 80 by 24:

```text
 Song 1.1           │1 ▏ ▏ ▏ 2 ▏ ▏ ▏ 3 ▏ ▏ ▏ 4 ▏ ▏ ▏▕5 ▏ ▏ ▏ 6 ▏ ▏ ▏ 7 ▏ ▏ ▏ 8 ▏
 1 █ Keys  0.0 MSRI │▏verse ▁▃▃▃▃▃▃▃▃▆▆▆▆▆▆▆▆████████▏verse 2        ▏       ▏
 2 ▌ Bass  0.0 MSRI │▏low                            ▏       ▏       ▏       ▏
 3 ▌ Empty 0.0 MSRI │▏blank  ▏       ▏       ▏       ▏       ▏       ▏       ▏
       o new part   │
                    │
   ▌ Master         │
   ▌   ▀▀▀▀▀▀▀▀ 0.0 │
▌  verse  Keys  C3  1.1.00
C
     ▼       ▏       ▏       ▏       2       ▏       ▏       ▏       3       ▏
▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
    •▏E3                             ▏E3                             ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
C3  •▏C3                             ▏C3                             ▏C3
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏A2                             ▏A2
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
 NORMAL·pianoroll  ■ 1.1.00 │ 120 bpm 4/4                            ● untitled
 Enter note · i draw notes · x delete · + up · ? keys          :help piano-roll
```

`Enter` opens the roll in a split under the arrange view. The roll gets
10 rows of pitch and no velocity lane. The rows are E3 to A2, so the
melody and the lowest chord notes do not show. The title, the chord row
(`C`) and the ruler take three rows.

### 2.3 The roll alone, at 80 by 24 and 120 by 40

Capture 3, at 80 by 24:

```text
▌  verse  Keys  C3  1.1.00
  Parts   Grid 1/16 ▾   Snap   Note 1/16 ▾   Quantize   Step   List   Suggest
C
     ▼       ▏       ▏       ▏       2       ▏       ▏       ▏       3       ▏
▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
    •▏E3                             ▏E3                             ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
C3  •▏C3                             ▏C3                             ▏C3
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏A2                             ▏A2
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏F2
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▄75 ▂   ▂               ▁       ▁                               ▂       ▁
     █   █   █               █       █         ▄     ▇       ▇       █       █
 vel…█   █   █               █       █         █     █       █       █       █
 NORMAL·pianoroll  ■ 1.1.00 │ 120 bpm 4/4                            ● untitled
 Enter note · i draw notes · x delete · + up · ? keys          :help piano-roll
```

Capture 3, at 120 by 40:

```text
▌  verse  Keys  C3  1.1.00                                                                 grid 1/16  len 1/16  vel 100
  Parts   Grid 1/16 ▾   Snap   Note 1/16 ▾   Quantize   Step   List   Suggest   -   +
C
        ▼       ▏       ▏       ▏       2       ▏       ▏       ▏       3       ▏       ▏       ▏       4       ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
       •▏G3                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
       •▏E3                             ▏E3                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏D3
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
C3     •▏C3                             ▏C3                             ▏C3                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏B2
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏A2                             ▏A2                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏G2
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏F2                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁C2▁▁▁▁•╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▂75                             ▏                               ▏                               ▏
        █   ▆   ▇               ▄       ▄               ▂       ▁       ▇       ▄       ▃               ▆       ▄
        █   █   █               █       █         ▄     █       █       █       █       █               █       █
        █   █   █               █       █         █     █       █       █       █       █               █       █
 vel ▾  █   █   █               █       █         █     █       █       █       █       █               █       █
 NORMAL·pianoroll  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/16                     ● untitled │ null 48k 512 │ cpu ▁ 0%
 Enter note · i draw notes · x delete · + up · <A-l> longer · w next note · ? keys                     :help piano-roll
```

After `<C-w>o` the roll has 15 rows of pitch at 80 by 24 and 33 at 120
by 40. The clip spans 39 semitones (F2 to G5), so the melody is still
off the screen in both sizes. The toolbar takes a row and shows what the
keys already do. At 120 columns the ruler ends in bar 4: the clip does
not fit.

### 2.4 What works, and stays

- The grammar. The objects are objects of the music (`in` `ic` `ip` `iv`
  `i=` `ib` `ir` `ie`), and every operator acts on them. No other piano
  roll has this.
- The pencil with an edge, chords by name (`c` `C`), the marks of the
  song (`mk` `mt`), step input (`I`), snippets (`Ctrl-s`), suggestions as
  ghosts.
- Several clips in one roll, and the notes of other parts behind as `╌`
  (screen 13 of the capture: `]t` makes Bass the edited part, and the
  Keys notes show as `╌`).
- The vertical zoom `z+` `z-` `z=` (merged on 2026-11-29). It keeps `j`
  and `k` on keys.
- The roll already draws its columns through `paw.axis` and reads
  `paw.timegrid` for the label and the step of its grid
  (`runtime/lua/paw/views/pianoroll.tl:12`, `:21`, `:1108`).

### 2.5 The problems

Each problem has its evidence on today's main. The ids P1 to P13 are
those of the first draft, and P14 to P18 are new.

| # | Problem | Evidence today | Still true |
| --- | --- | --- | --- |
| P1 | `Enter` opens a split with 10 rows of pitch at 80 by 24 and no velocity lane | Screen 2.2 | yes |
| P2 | No key fits the pitch range, and no key folds the empty rows | The roll has no `zM`, `zR` or `zx` (key dump, `paw.keymap.every()`) | yes |
| P3 | The frame takes title, toolbar, chord row and ruler: 4 rows of 22 at 80 by 24. The chord row holds one letter | Screen 2.3 | yes |
| P4 | The time zoom does not fit the clip: 3.5 bars at 120 columns | Screen 2.3 (120 by 40) | yes |
| P5 | The strip shows one controller. Only the pointer chooses it. No key, no command | `pianoroll_strip.tl` `M.show` has no key; the capture used Lua | yes |
| P6 | `gC` opens a curve window with its own time axis and zoom | Capture 8: the curve ruler has 8 columns a bar, the roll 32 | yes |
| P7 | `K` says time in beats from the clip start, and "1 beats" | Capture 5: "from beat 1, 1 beats long" for the E5 at 1.2 | yes |
| P8 | `]t` `[t` step the edited part, but the key rule names `]t` for takes | Key dump: `]t` "The next part shown becomes the one edited" | yes |
| P9 | Per-note data has no place: a bend shows as `↗` and nothing more | Capture 4 | yes |
| P10 | Eleven modules import the private `Roll` type | `m10-generalization-review.md`; B7 (TASK-177) fixes it | yes, B7 |
| P11 | The velocity lane shows one bar for a chord | Capture 3: one bar for three notes at 1.1 | yes |
| P12 | `]` waits for `]t` `]c` `]d` | The key rule now says the second value acts at once | fixed |
| P13 | The toolbar is for the pointer and takes a row in the terminal | Screen 2.3 | yes |
| P14 | The roll shows nothing of takes | Capture 12: after `paw.takes.new`, the roll shows no take | new |
| P15 | An empty clip shows an empty grid with no hint, and the lane name of the last view stays (`mod…`) | Capture 17 | new |
| P16 | An off-grid note looks like a note on the grid. Its cell does not tell the offset | Capture 4: the G4 at 2.2.40 | new |
| P17 | Messages stay on the key line after the next key (`piano roll: 1 row per key` after `i`) | Capture 9 | new |
| P18 | The roll's grid starts at the active clip, not at the bars of the song (ADR 0036 context) | Code: the roll keeps `cursor.step` and `axis:step_at` (roadmap, TM3) | new |

Speed today (`bench/RESULTS.md`, 2026-11-22): one `j` in the roll costs
38 to 53 ms of kernel time, against 5 to 12 ms in the arrange view, and
55 % of that frame is the arrange view above the roll, which is drawn
whole although only the roll changed. `Enter` on a clip costs 370 to
540 ms of drawing.

---

## 3. How other piano rolls do the same jobs

The table names patterns, not looks. Each row says what paw takes and
what it leaves.

| Pattern | Who has it | paw takes | paw leaves |
| --- | --- | --- | --- |
| Zoom to the content | REAPER "zoom to content", Logic "Z" (zoom to fit), Bitwig "zoom to fit" | `zx`, and the fit at open | A mouse gesture as the only way |
| Fold the empty pitch rows | Ableton "Fold", Logic "Collapse Mode", Bitwig "Fold" | `zM` `zR`, and the fit folds the largest gaps first | Folds that drop the rows of other clips without a mark |
| Rows of the scale | Ableton "Scale", Bitwig key highlight, REAPER key snap rows | `zK` | A second mode of note entry |
| Controller lanes under the notes, any number, on the note axis | REAPER CC lanes, Logic MIDI Draw, Ableton envelopes, Bitwig expression lanes | Lanes as windows of the roll, chosen with keys | The choice of a lane only by a mouse menu |
| Velocity as a lane and as the shade of a note | Ableton, Logic (note color by velocity), Bitwig | The velocity lane, a shade in the window (later) | Velocity only as a color: color is lost in text and for some readers |
| Per-note expression that moves with the note | Bitwig note expressions, Cubase Note Expression, Ableton MPE editors | Note lanes, and every operator carries the data | Expressions that need a plugin to declare them first |
| One editor over several clips, with edited and visible clips | REAPER editable and visible items, Ableton multi-clip editing, Bitwig layered editing | As today (`gE` `ga` `gn`), plus the lane range `\L` | A mode for it |
| Ghost notes of other parts | REAPER, Logic "Show Track Region", Bitwig | As today (`╌`, `paw.opt.roll_context`) | |
| MIDI takes and comps | Logic take folders, REAPER fixed lanes, Bitwig and Ableton comping lanes | The comp row, a ghost take, `\c` on a range | A separate comp view |
| A second look at the same notes | REAPER and Logic event lists, Cubase list editor | A second editor in a window of its own (`\v`) | Two copies of the motions |
| A result that differs from the source | Bitwig operators (repeats and chance drawn in the note), Cubase MIDI modifiers (heard, not seen) | Ink and ghosts, `\m` | A result that plays but never shows |
| A chord track over the notes | Cubase chord track, Logic chord track | A ruler row of chords (ADR 0041) | |
| Hear on choose | Logic MIDI out, REAPER preview | `gh` and the option of today | |
| Modal grid editing | Vim-like trackers (`Vitracker`, `MusiCLI`) | The grammar of paw | Small grammars without objects of music |

---

## 4. Goals and limits

| # | Goal | Check |
| --- | --- | --- |
| G1 | `Enter` on a clip shows every note of a 4-bar clip at 80 by 24 | Golden screen `open-80`: no note of the test song is off the screen |
| G2 | Every lane kind and every per-note value is reachable with keys | A test with real keys adds, focuses and changes each lane kind |
| G3 | One time axis for notes, lanes, note lanes, takes and the ruler | No key opens a window with another axis unless the user asks (`<C-w>f`). The axis test of ADR 0035 covers the roll |
| G4 | Time in bars, beats and hundredths everywhere; pitch bend in cents; velocity 1 to 127 | `K`, the header, the note line, the lanes and the event list agree, by one test that reads all of them |
| G5 | The roll shows lanes, takes, comps and stack results without a second editor | Golden screens `takes-*`, `stack-*` |
| G6 | The grid and the cursor are in song ticks, and the motions obey the 16 rules of ADR 0036 | The tests of the time grid below |
| G7 | A key stays well under 100 ms on a clip of 10 000 notes | `bench/roll.lua` (new), measured in `bench/RESULTS.md` |
| G8 | The key rule holds | `tests/keys_constitution.lua` passes; `]t` `[t` are takes |
| G9 | A score, a drum grid and a vocal editor reuse the lanes, the takes and the note line | The drum grid shows a velocity lane from the shared host |

Limits:

- The roll is one editor of `midi` lanes. It is not the score, the drum
  grid or the vocal editor. It lends them its parts (A second editor of
  the same clip kind).
- The roll edits source takes only. A derived take is read-only.
- No new mode. Lanes are windows of the roll. The look of the stack is a
  state of the view.
- The graphical window is paused. Each scene node keeps a kind, so the
  window can draw it later, but no bundle touches `paw-gui`.

---

## 5. What the roll shows

### 5.1 The subject

The roll edits a subject: one lane, one take of it, and a range of time.

```text
subject = { lane, take, range, clips }
  lane   a lane of clip kind midi
  take   the active take of the lane, or the take the user chose
  range  the clip that Enter opened (the default), or the whole lane (\L)
  clips  the clips of that take in the range
```

- `Enter` on a clip opens the subject of its lane and take, with the
  range of the clip.
- `\L` widens the range to the whole lane. The ruler marks the clip
  edges with `[` and `]` (hard signs of the namespace `roll.clips`, ADR
  0041). A new note goes into the clip under the cursor. Outside every
  clip, the pencil makes a new clip of one bar, as `i` does in the
  arrange view.
- Several subjects can be edited at the same time (`gE`, as today). One
  is active, the others show as fainter ink.

The subject is the record that B7 (`paw.editor.current`) gives to other
modules. Until LA has lanes in the API, `lane` is nil and the clip is the
subject, as B7 says.

### 5.2 The layers

From the front to the back. Each layer has its own glyph, so the text of
a golden file and a terminal with few colors show it too.

| Layer | What | Glyph | Edits |
| --- | --- | --- | --- |
| Cursor and selection | The cursor cell, the chosen notes | `▮` `╎`, `▒` | |
| Ink | The notes of the active subject, through the reversible prefix of the stack | name and `█` | yes |
| Ink of other edited subjects | `gE` | name and `█`, fainter | yes |
| Suggestion | Completion | `╍` and a badge | `Tab` takes it |
| Result | What the stack plays, where it differs from the ink | `░` | no; `K` names the entry |
| Dropped | A note that the stack drops | `✕` over the ink | |
| Take | One other take of the same lane (`\t`) | `┄` | no; `\c` comps it |
| Other clips of the lane | Clips of the lane outside the range | name and `▓` | after `\L` |
| Context | Notes of other parts (`paw.opt.roll_context`) | `╌` | no; `ga` makes it active |

At most two ghost layers draw at one time, beside the ink and the other
clips of the lane. The look (`\m`) decides the first, and `\t` or the
context the second. More layers make the screen hard to read in cells.

---

## 6. The time grid in song ticks

The roll moves to the model of ADR 0036. The roadmap names the work TM3
(TASK-329), which says to fold the roll part into this bundle when the
bundle has not started. It has not, so the roll part of TM3 is bundle
PR1 below, and TASK-329 keeps the score, the drum grid, the vocal editor
and the pattern view.

### 6.1 The rules in the roll

- The cursor of the roll is a tick on the song's axis, with a wanted
  tick for `j` `k` (as Vim's `curswant`). The roll converts to clip beats
  only to write a note.
- The grid of the roll is `paw.timegrid` with the window's grid setting
  (`note_grid`, a grid setting string), the meter map, the swing and the
  folds. Lines start again at each bar of the song, not at the clip.
- The 16 rules of ADR 0036 hold in the roll with the motion layer
  `paw.motion`, as in the arrange view. The rules that matter most here:
  - `h` `l` go to the next line or the line before. From off the grid,
    the first step goes to the adjacent line.
  - `w` `b` `e` go to the exact start or end of a note, also off the
    grid. `]c` `[c` go to the exact start of a chord.
  - `H` `L` and `>` `<` move a whole note by grid steps and keep its
    offset. `Alt-h` `Alt-l` move one edge to grid lines.
  - Only `=` and `:quantize` put notes on the grid.
  - New notes, pastes and step input start at the exact tick of the
    cursor. paw never snaps recorded notes.
  - Operators and selections are exclusive and exact. An empty
    selection is the cell of the cursor.
  - A note is under the cursor when its body holds the cursor tick.
- The lanes of the roll (velocity, controllers, note lanes) use the same
  lines through the same axis. A lane has no grid of its own.

### 6.2 What the user sees

- On the grid, the cursor is a block over its cell (`▮`).
- Off the grid, the cursor is one column, the cell that holds the tick,
  in the group `CursorOff`. The status line gives the offset in beats
  after the line before: `grid 1/16 · +.15`. The header gives the exact
  position: `G4 2.2.40`.
- A note that starts in the second half of its cell starts with `▐`.
  The axis already splits a cell in halves (ADR 0035), so the mark costs
  nothing. A note that starts in the first half shows no mark, and `K`
  gives its exact start and its offset.
- `K` on a note gives the start in bars (`2.2.40`), the offset from the
  grid (`+.15 beat after 2.2.25`), the length as a note value and in
  beats, and the velocity.

### 6.3 Golden screens of the time grid

`offgrid-80`: the cursor on the G4 at 2.2.40 after `w`.

```text
 Keys › verse · fit, 2 gaps                                G4 2.2.40 v64 · 1/16
     │1 C ·   ·   ·   2 Am·▼  ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
G5   │▏   ·   ·   G5  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5   │▏   E5██·   ·   E5██████·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5   │▏ D5·   ·   ·   ▏   ·   ·   D5██▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·
C5   │C5  ·   ·   ·   ▏   ·   C5██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4  ▸│▏   ·   ·   ·   ▏   ·▐G4█   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·
vel  │▄ ▂ ▂       ▁   ▁               ▂   ▁           ▂   ▁   ▅             v64
     │█ █ █       █   █    ▄  ▇   ▇   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16 · +.15                  ● song
 l to 2.2.50 · h to 2.2.25 · = snaps the note · K describes · ? keys
```

`offgrid-after-l-80`: then `l`. The cursor is on the next line, 2.2.50.
The note did not move.

```text
 Keys › verse · fit, 2 gaps                                    G4 2.2.50 · 1/16
     │1 C ·   ·   ·   2 Am· ▼ ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
G5   │▏   ·   ·   G5  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5   │▏   E5██·   ·   E5██████·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5   │▏ D5·   ·   ·   ▏   ·   ·   D5██▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·
C5   │C5  ·   ·   ·   ▏   ·   C5██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4  ▸│▏   ·   ·   ·   ▏   ·▐G4█   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·
vel  │▄ ▂ ▂       ▁   ▁               ▂   ▁           ▂   ▁   ▅
     │█ █ █       █   █    ▄  ▇   ▇   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 Enter note · i draw · x delete · + up · ? keys
```

### 6.4 Acceptance criteria from TM3 for the roll

The criteria below come from the tests and the plan of
`time-motions.md`, and they are criteria of PR1:

1. A clip at 5.1.31 (off the grid): `Enter`, then `l` puts the cursor on
   5.1.50, the song's line, not on 5.1.56 (a line from the clip start).
2. `w` on a note off the grid goes to its exact start. `l` then goes to
   the next line of the song. `h` from off the grid goes to the line
   before.
3. `L` on a note at 2.2.40 moves it to 2.2.65 at a 1/16 grid, and the
   offset stays. `=` then puts it on 2.2.75, the nearest line.
4. `999l` then `999h` on a triplet grid with swing returns to the same
   tick, and every tick is an integer.
5. `j` and `k` keep the tick. A clamp at the clip edge keeps the wanted
   tick, and the next row motion uses it again.
6. The golden screen of the off-grid cursor: one column in `CursorOff`,
   `grid 1/16 · +.15` in the status line, `2.2.40` in the header.
7. `tools/gridlint.lua` finds no grid arithmetic in the roll's modules
   (`pianoroll*.tl` and the roll modules that it loads), and the roll no longer calls
   `cursor.step` or `axis:step_at`.
8. A test of the roll's lanes: a velocity bar and a controller point are
   in the column of their note's start, at three zooms.

---

## 7. Layout and golden screens

### 7.1 Where the roll opens

`Enter` on a clip opens the roll in the window of the arrange view, as
`:e` opens a buffer in Vim. `<C-^>` (the alternate view, as `:b #`)
returns to the arrange view, with its cursor and scroll as they were.
`<C-w>s` then `Enter` keeps a split for a musician who wants to see both.
The option `paw.opt.roll_open` is `"replace"` (the default) or
`"split"` (today's behavior). See question Q1.

Reasons: the split gives 10 rows of pitch at 80 by 24 (P1), and the
arrange view above the roll costs half of each frame of the roll (the
speed note in The problems).

### 7.2 The rows

| Rows | Part | Today | New |
| --- | --- | --- | --- |
| 1 | Header: subject, take, stack, look, fold, the note at the cursor, the grid | title, toolbar, chord row (3) | 1 row |
| 1 or more | Ruler: bars and beats, chords as labels, clip edges as signs, the cursor `▼` | ruler (1) | 1 row at 80 by 24. More rows by `rulerrows` of the window |
| 0 or 1 | Comp row | none | only when the lane has a comp |
| rest | Pitch rows | 15 alone, 10 in a split | the rest, at least 8 |
| 0 to 4 lanes | Lanes: velocity, controllers, note lanes, the phoneme row, the note line | one strip of 3 rows | each lane has its height (`z+` `z-` in the lane) |
| 2 | Status line and key line (of the whole screen) | 2 | 2 |

The toolbar shows only in the graphical window, and in the terminal on
`\T` (P13).

The ruler of the roll is the ruler of ADR 0041, drawn by the same
compositor as the arrange view. The roll's default rows are `bars` and,
at 30 rows or more, a row `chords`. Below 30 rows the chord names are
labels over the row `bars` (`paw.ruler.route("chords", "over:bars")`).
The roll adds one namespace, `roll.clips`, for the clip edges. Each
window of the roll has its own value of `rulerrows` (question Q12).

### 7.3 The fit of time and pitch

Time: at open and on `zx`, the roll takes the largest number of cells
for each beat, out of 1, 2, 4, 8 and 16, that shows the whole range.
The value must be a whole number of cells for each line of the grid. At
80 columns a clip of 4 bars gets 4 cells a beat, so each line of 1/16 is
one cell, and 10 columns show what comes after the clip.

Pitch: at open and on `zx`, the roll fits the rows in these steps:

1. If the range of the notes, with one row more above and below, fits
   the rows, it shows the range open.
2. Else it folds the largest run of empty rows into one gap row, and the
   next largest, until the range fits. A gap row shows `┄` and the
   number of rows that it holds.
3. If the range still does not fit, it hides every empty row and keeps
   only the gap rows of three rows or more (they tell where an octave
   jumps).
4. If the rows with notes still do not fit, the rows scroll, and the
   cursor row stays in view.

`zM` hides every empty row (step 3 without gap rows). `zR` opens all
rows. `za` on a gap row opens it, and on an open run folds it. `zK`
shows the rows of the scale of the key at the cursor and the rows with
notes. The header names the fold: `fit, 2 gaps`, `zM`, `zK`. A fold
belongs to the window and is not an undo step, as the vertical zoom.

The key column is 5 cells: the name of each row, `▸` on the cursor row,
`┄n` on a gap row.

### 7.4 Golden screens at 80 by 24

Before, today: `Enter` on the clip "verse" at 80 by 24 (capture 2,
the same as in The roll today).

```text
 Song 1.1           │1 ▏ ▏ ▏ 2 ▏ ▏ ▏ 3 ▏ ▏ ▏ 4 ▏ ▏ ▏▕5 ▏ ▏ ▏ 6 ▏ ▏ ▏ 7 ▏ ▏ ▏ 8 ▏
 1 █ Keys  0.0 MSRI │▏verse ▁▃▃▃▃▃▃▃▃▆▆▆▆▆▆▆▆████████▏verse 2        ▏       ▏
 2 ▌ Bass  0.0 MSRI │▏low                            ▏       ▏       ▏       ▏
 3 ▌ Empty 0.0 MSRI │▏blank  ▏       ▏       ▏       ▏       ▏       ▏       ▏
       o new part   │
                    │
   ▌ Master         │
   ▌   ▀▀▀▀▀▀▀▀ 0.0 │
▌  verse  Keys  C3  1.1.00
C
     ▼       ▏       ▏       ▏       2       ▏       ▏       ▏       3       ▏
▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
    •▏E3                             ▏E3                             ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
C3  •▏C3                             ▏C3                             ▏C3
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏A2                             ▏A2
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
 NORMAL·pianoroll  ■ 1.1.00 │ 120 bpm 4/4                            ● untitled
 Enter note · i draw notes · x delete · + up · ? keys          :help piano-roll
```

After, `open-80`: `Enter` on the clip "verse" in the arrange view. Every note
shows. The two gaps hold 3 and 11 empty rows. The next clip of the lane,
"verse 2", shows after the clip edge `]` in the faint color (`▓`).

```text
 Keys › verse · fit, 2 gaps                                C3 1.1.00 v80 · 1/16
     │▼ C ·   ·   ·   2 Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·  ]5[  ·   ·
G5   │▏   ·   ·   G5  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5   │▏   E5██·   ·   E5██████·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·E5▓▓
D5   │▏ D5·   ·   ·   ▏   ·   ·   D5██▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·
C5   │C5  ·   ·   ·   ▏   ·   C5██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏C5▓▓   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4   │▏   ·   ·   ·   ▏   ·▐G4█   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·
C3  ▸│C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·
vel  │▄ ▂ ▂       ▁   ▁               ▂   ▁           ▂   ▁   ▅             v80
     │█ █ █       █   █    ▄  ▇   ▇   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 + - pitch · [ ] vel · <C-w>j lanes · \l lanes · zR all rows · ? keys
```

`visual-80`: `vic` on the Am chord. The three notes are chosen. The
velocity lane names the range of the chosen notes.

```text
 Keys › verse · 3 chosen                                       Am 2.1.00 · 1/16
     │1 C ·   ·   ·   ▼ Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
G5   │▏   ·   ·   G5  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5   │▏   E5██·   ·   E5██████·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5   │▏ D5·   ·   ·   ▏   ·   ·   D5██▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·
C5   │C5  ·   ·   ·   ▏   ·   C5██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4   │▏   ·   ·   ·   ▏   ·▐G4█   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E3   │E3██████████████E3▒▒▒▒▒▒▒▒▒▒▒▒▒▒▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·
C3  ▸│C3██████████████C3▒▒▒▒▒▒▒▒▒▒▒▒▒▒C3██████████████▏   ·   ·   ·   ▏   ·   ·
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·
A2   │▏   ·   ·   ·   A2▒▒▒▒▒▒▒▒▒▒▒▒▒▒A2██████████████▏   ·   ·   ·   ▏   ·   ·
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·
vel  │▄ ▂ ▂       ▁   ▁               ▂   ▁           ▂   ▁   ▅          v75-85
     │█ █ █       █   █    ▄  ▇   ▇   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 VISUAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16 · vic: 3 notes          ● song
 + - pitch · [ ] vel · > < time · d delete · y copy · <C-w>j vel · Esc
```

### 7.5 Golden screens at 120 by 40

Before, today: the roll alone at 120 by 40 (capture 3).

```text
▌  verse  Keys  C3  1.1.00                                                                 grid 1/16  len 1/16  vel 100
  Parts   Grid 1/16 ▾   Snap   Note 1/16 ▾   Quantize   Step   List   Suggest   -   +
C
        ▼       ▏       ▏       ▏       2       ▏       ▏       ▏       3       ▏       ▏       ▏       4       ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
       •▏G3                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
       •▏E3                             ▏E3                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏D3
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
C3     •▏C3                             ▏C3                             ▏C3                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏B2
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏A2                             ▏A2                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏G2
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏F2                             ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁C2▁▁▁▁•╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
        ▂75                             ▏                               ▏                               ▏
        █   ▆   ▇               ▄       ▄               ▂       ▁       ▇       ▄       ▃               ▆       ▄
        █   █   █               █       █         ▄     █       █       █       █       █               █       █
        █   █   █               █       █         █     █       █       █       █       █               █       █
 vel ▾  █   █   █               █       █         █     █       █       █       █       █               █       █
 NORMAL·pianoroll  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/16                     ● untitled │ null 48k 512 │ cpu ▁ 0%
 Enter note · i draw notes · x delete · + up · <A-l> longer · w next note · ? keys                     :help piano-roll
```

After, `open-120`: the same `Enter`. The fit opens the range of the melody and
of the chords, and folds three gaps. The lanes are velocity and
modulation (the lanes that the clip uses, question Q5).

```text
 Keys › verse · take 1 · notes · fit, 3 gaps                                            C3 1.1.00 v80 len 4 · grid 1/16
     │▼ C ·   ·   ·   2 Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·  ]5[  ·   ·   ·   6   ·   ·   ·   7   ·   ·   ·   8
G5   │▏   ·   ·   G5  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
E5   │▏   E5██·   ·   E5██████·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·E5▓▓   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D5   │▏ D5·   ·   ·   ▏   ·   ·   D5██▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C5   │C5  ·   ·   ·   ▏   ·   C5██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏C5▓▓   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4   │▏   ·   ·   ·   ▏   ·▐G4█   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄2   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#3  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#3  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C3  ▸│C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
A#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
G#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
vel  │▂                                                       ▃                                                     v80
     │█ ▆ ▇       ▄   ▄       ▂   ▁   ▇   ▄   ▃       ▆   ▄   █
     │█ █ █       █   █    ▄  █   █   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
mod  │                                                ███████████████████████████████████████████████████████████cc1 13
     │                                ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄██████████████████████████████████████████████████████████████████
     │                                ██████████████████████████████████████████████████████████████████████████████████
     │                ██████████████████████████████████████████████████████████████████████████████████████████████████
     │▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄██████████████████████████████████████████████████████████████████████████████████████████████████
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                                                      ● song │ cpu ▁ 0%
 + - pitch · [ ] vel · Alt-h Alt-l length · H L move · <C-w>j lanes · \l lanes · \m look · zR all rows · ? keys
```

At 160 columns or more, and at 50 rows or more, the same rules give 8
cells a beat and the whole range open. No layout changes: the rules
scale, and the golden screens at 80 by 24 and 120 by 40 guard them.

### 7.6 A window that is too small

Under 24 columns or 6 rows for the pitch rows, the roll draws one
message in place of the grid, and the keys still work (a test guards
that `x` still deletes).

```text
 Keys › verse


  The piano roll needs 24 by 8.
  This window is 40 by 7.
  <C-w>o makes it the only window.


 NORMAL·roll  ■ 1.1.00
```

---

## 8. Keys

### 8.1 Principles

1. The key rule first. Motions only move. `+ -` is the main value and
   `[ ]` the second value of what has the focus. `< >` is time. `K`
   describes. `Esc` cancels.
2. A lane is a window of the roll. `<C-w>j` and `<C-w>k` move the focus
   between the pitch rows and the lanes. The time of the cursor stays.
3. In a lane, the keys are those of the curve editor, which already
   obey the rule. No new grammar.
4. The keys of the roll alone are on `<localleader>` (`\`). Global keys
   (`<Space>...`) stay global.

### 8.2 The pitch rows, normal mode

The keys below stay as they are today. Only their time rules change
(the time grid in song ticks). The other motions of today (`W` `B` `(` `)`
`0` `^` `$` `gg` `G`) stay too, as `docs/reference/piano-roll.md` gives them.

| Key | Action | Mode |
| --- | --- | --- |
| `h` `l` | One grid line earlier, later | normal, visual |
| `j` `k` | One pitch row down, up | normal, visual |
| `w` `b` `e` | The next note start, the start before, the note end | normal, visual |
| `]c` `[c` | The next and previous chord, at its exact start | normal, visual |
| `]n` `[n` | The next and previous note of the same pitch | normal, visual |
| `in` `ic` `ip` `iv` `i=` `ib` `ir` `ie` | Objects: note, chord, phrase, voice, same pitch, bar, region of the song, every note of the clip | operator pending, visual |
| `d` `y` `c` `>` `<` `=` | Operators: delete, copy, change, later, earlier, onto the grid | normal, visual |
| `+` `-` `Ctrl-a` `Ctrl-x` | The pitch up, down by one semitone | normal, visual |
| `]` `[` | The velocity up, down by 10 | normal, visual |
| `Alt-l` `Alt-h` | The note longer, shorter by one grid step | normal, visual |
| `L` `H` | Move the note later, earlier by one grid step | normal, visual |
| `i` | The pencil at the cursor (insert mode) | normal |
| `I` | Step input from a MIDI keyboard | normal |
| `x` | Delete the note at the cursor | normal |
| `p` `P` | Paste after, at the cursor | normal |
| `E` | The event list of the clip | normal |
| `K` | Describe the note at the cursor | normal |
| `gh` | Hear the note at the cursor | normal |
| `ga` `gE` `gn` `gN` | Make the clip of the note under the cursor (another part) the active clip; edit it too; the next and previous edited clip | normal |
| `z+` `z-` `z=` | The rows taller, shorter, back to one row a key | normal |

New or changed:

| Key | Action | Mode | Why |
| --- | --- | --- | --- |
| `]t` `[t` | The next and the previous take of the lane | normal | The key rule names `]t` for takes (P8) |
| `Tab` `S-Tab` | The next and the previous part shown becomes the edited part (today's `]t`) | normal | It already does this |
| `<C-w>j` `<C-w>k` | Focus the lane below, the pitch rows above | normal, any focus | Neovim windows |
| `gC` | Focus the lane of the controller under the cursor, or add it | normal | P6: no new window |
| `gX` | Focus the note lane `pitch` of the note under the cursor | normal | P6 |
| `zx` | Fit time and pitch to the range again | normal | P2, P4 |
| `zM` `zR` `za` `zK` | Fold every empty row; open all; open or fold at the cursor; the rows of the scale | normal | P2 |
| `<C-^>` | Return to the view before (the arrange view) | normal | Opens in place (Q1) |
| `\m` | The look of the stack: notes, notes and played, played | normal | ADR 0022 |
| `\l` | The lane picker: add, remove, order the lanes | normal | P5 |
| `\t` | Show a take as ghosts (a picker of takes); `\t` again hides it | normal | ADR 0026 |
| `\c` | In visual mode, comp the range to the take under the cursor. In normal mode, the bar at the cursor | visual, normal | ADR 0026 |
| `\L` | The range: the clip, or the whole lane | normal | Other clips of the part |
| `\w` | Type lyrics from the note at the cursor on | normal | Q4 |
| `\v` | Show the subject with another editor of its clip kind | normal | A second editor |
| `\s` | On a derived take, go to its source | normal | Derived takes |
| `\T` | Show or hide the toolbar | normal | P13 |

### 8.3 A lane in focus

| Keys | Controller lane (CC, bend, pressure) | Velocity lane | Note lane (per note) |
| --- | --- | --- | --- |
| `h` `l` | a grid step | the note before or after | a grid step, inside the note |
| `w` `b` `e` | the next point, the one before, the end | the next note | the next point; after the last point of a note, the first point of the next note |
| `j` `k` | the next lane down, up | same | same |
| `+ -` `Ctrl-a` `Ctrl-x` | the value of the point | the velocity, by 1 | the value (cents for pitch) |
| `[ ]` | the bend of the curve after the point | | the bend of the curve |
| `< >` | the point later, earlier | | the point later, earlier, inside the note |
| `c` | type the value | type the velocity | type the value |
| `o` `i` `x` | add a point; draw; remove | | add; draw; remove |
| `g~` | an operator: a wave or a ramp over a motion (`g~ib`) | | the vibrato shape over the note |
| `~` | the shape of the part after the point | | the shape |
| `z+` `z-` | the lane is taller, shorter | same | same |
| `gc` | the lane off or on | | |
| `K` | the point, the controller, the note | the note | the note and its curve |
| `<C-w>f` | the same curve in a window of its own | | same |

A visual selection in the pitch rows stays when the focus goes to a
lane. In the lane, `+` then changes the value of each chosen note (the
velocity lane) or each point in the range (a controller lane).

### 8.4 Insert mode and step input

No change of keys. Two changes of display: the pencil shows its note in
the header (`DRAW E5 end 2 steps`) and in the note line when it shows.
With a lane in focus, `i` draws in the lane (the draw of the curve
editor), not a note.

### 8.5 Conflicts

Each new key, against the key rule, the keys of today and the keys of
the ADRs:

| Key | Conflict | Resolution |
| --- | --- | --- |
| `]t` `[t` | Today they step the edited part in the roll | `Tab` `S-Tab` keep that job, and they do it today. `paw.opt.keys = "classic"` keeps the old `]t` (Q2) |
| `[` `]` for the active take | ADR 0026 starts with `[` `]` stepping the take. In the roll `[` `]` are the velocity (the second value) | `]t` `[t` step the take in every view. `[ ]` stays the second value (Q3) |
| `<localleader>c` | ADR 0026 names it for comp; the roll has no `\c` today | No conflict |
| `\t` | In the arrange view `\t` is the pattern extension; in the stack panel `\t` saves a template (ADR 0022) | Different views; the key rule allows a different meaning for each view on `<localleader>`. Listed so that the owner sees it |
| `\n` | The notation extension maps `\n` in the roll | `\v` is the general picker; `\n` stays the short key for the score |
| `za` | ADR 0026 names `za` for folding the takes under a lane, in the arrange view | In the roll, `za` folds pitch rows. The takes of the roll are in the comp row and `\t`, so there is nothing to fold there |
| `zx` | Vim uses `zx` to update folds | The meaning is close (fit the folds again). No paw key uses `zx` |
| `zM` `zR` | The arrange view uses them for groups and regions | The same meaning: fold all, open all |
| `<C-w>j` `<C-w>k` | In a split, they move to the window below or above | A lane is a window of the roll. From the last lane, `<C-w>j` goes to the window below, as Vim does |
| `<C-^>` | Not mapped today | No conflict |
| `c` for lyrics | The vocal editor types a lyric with `c`; in the roll `c` is the change operator | `\w` types lyrics, and `c` stays an operator in every view (Q4) |
| `gR` | Free in the roll | Sing again (a producer bake) |

---

## 9. Modes and states

### 9.1 The state of the roll

The state of one window of the roll has these parts. Each part changes
alone, so the table lists the parts, not the product of them.

```text
mode       normal | visual (char, line, block) | operator pending
           | insert (pencil) | step input
focus      pitch rows | lane k | note line
look       notes | notes+played | played            (\m)
ghosts     none | context | take X                  (\t, roll_context)
fold       fit | zM | zR | zK                       (zx, zM, zR, zK, za)
range      clip | lane                              (\L)
subjects   one | several                            (gE, :roll.only)
read-only  no | derived take | look played | producer absent
transport  stopped | playing | recording
```

### 9.2 The transitions

```text
                 Enter on a clip (arrange view)
                          │
                          ▼
   ┌──────────── NORMAL, focus pitch rows ◀──────────── Esc ──┐
   │   v V C-v │    │ i a     │ I          │ <C-w>j          │
   │           ▼    ▼         ▼            ▼                 │
   │      VISUAL   INSERT ─ I ─▶ STEP   NORMAL, focus lane k │
   │        │       (pencil) ◀─ I ─  (pencil+MIDI)  │ i: draw │
   │  op key│        │ Esc writes     │ Esc writes  │ <C-w>k  │
   │        ▼        ▼ one undo step  ▼             ▼        │
   │    applied ─────────────────────────────────▶ NORMAL ───┘
   │
   └─ <C-^> ─▶ arrange view (the roll keeps its window state)
```

The look, the ghosts, the fold and the range are toggles on top of each
mode. They do not leave the mode. A toggle is not an undo step.

### 9.3 Guards: what the roll refuses, and the message

| State | Event | Result |
| --- | --- | --- |
| look `played` | an edit key | Refused: "the roll shows what plays: \m to edit the notes" |
| take derived | an edit key | Refused: "take s1 is made from Lyrics: \s edits the source, :lane.render makes it a source" |
| take stale (the source changed) | open | The header shows `stale`. `K` says what changed |
| producer absent | open a lane of a producer | The lane shows `absent: <producer>`, the kept data, read-only. `K` names what to install |
| focus on a note lane | the cursor is on no note | The lane says "no note at the cursor". `w` goes to the next note |
| several subjects | `\t` | Refused: "\t shows the takes of one lane: :roll.only first" |
| visual over a comp edge | `\c` | Comps the range. A note that crosses the edge stays whole, from the take where it starts |
| a note before the clip start | `<` `H` | The note stops at the clip start, and the message says so |
| a note past 0 to 127 after `+` | `+` | The note stops at 127, and the message says how many notes stopped |
| a linked clip | an edit | The edit goes to every clip of the link. The header shows `linked ×3` |
| playing | an edit | Allowed. The engine plays the new notes from the next block |
| recording into this lane | an edit | Allowed on other takes. The take that records is read-only until the recording stops |

### 9.4 Feedback

Each action says what it did on the message line, and the message goes
at the next key (P17). Examples: `moved 3 notes 1/16 later`, `comp: 2.1
to 3.1 from take 2`, `fit: 2 gaps folded`, `lane mod added`. An error
says what to do, not what failed inside.

---

## 10. Modifier stacks: ink and ghosts

The model is ADR 0014 and ADR 0022, and the panel is bundle M4. Bundle
M5 (TASK-75.5) builds what this part describes, and PR5 below is its
user interface.

- The ink is the source notes, seen through the reversible prefix of the
  stack (`midi-modifier-stacks.md`, "Editing through a reversible
  prefix"). An edit writes back through the reverse.
- The ghosts (`░`) are the result where it differs from the ink: a note
  that moved, a note that a kind made, a velocity that changed. In the
  velocity lane, the played velocity is a tick (`▔`) on the ink bar.
- `✕` over the ink marks a note that the stack drops.
- `K` on a ghost names the entry and the note that made it: `made by
  echo from E5 at 1.2.00`. `K` on ink adds what it plays: `plays E5 v60
  at 1.2.50 (echo)`.
- `\m` steps through the looks `notes+played`, `played`, `notes`. The
  default is `notes+played` when the stack has an entry that is not
  reversible, else `notes` (Q11). The header names the look.
- The header shows the stack of the clip after `≡` (`verse ≡ q8 echo`),
  as the clip label of the arrange view, and the lane stack after it
  when there is one. `<Space>cs` opens the panel of the stack.
- The fold of the rows includes the rows of the result in the looks
  `notes+played` and `played`.
- A legend line shows under the lanes the first three times that the
  roll shows ghosts in a project, and on `\m`. Then it hides
  (`paw.opt.roll_legend`).

`stack-80`: the clip with the stack `q8 echo` (a quantize to 1/8 and an
echo kind of an extension). The G4 off the grid plays on the line
(quantize), and each melody note plays again half a beat later (echo).

```text
 Keys › verse ≡ q8 echo · notes+played                         E5 1.2.50 · 1/16
     │1 C · ▼ ·   ·   2 Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
G5   │▏   ·   ·   G5░░▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5░░████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5░░·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5  ▸│▏   E5░░·   ·   E5░░████·   ·   ▏   E5░░·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5   │▏ D5░░  ·   ·   ▏   ·   ·   D5░░▏   ·   D5░░████▏   D5░░·   ·   ▏   ·   ·
C5   │C5░░·   ·   ·   ▏   ·   C5░░·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4░░·   ·   ·   ▏   ·   ·
G4   │▏   ·   ·   ·   ▏   ·▐░░░░  ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·
vel  │▄ ▂ ▂       ▁   ▁               ▂   ▁           ▂   ▁   ▅         v100▔60
     │█ █ █       █   █    ▄  ▇   ▇   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 █ notes (you edit)  ░ what plays  ✕ dropped   \m look  <Space>cs stack
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 K on ░: made by echo from E5 at 1.2.00 · \m look · <Space>cs the stack
```

`stack-120`: the same at 120 by 40, with the played velocity in the
lane.

```text
 Keys › verse ≡ q8 echo · notes+played (\m)                       E5 1.2.50 · plays E5 v60 at 1.2.50 (echo) · grid 1/16
     │1 C · ▼ ·   ·   2 Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·   ·   6   ·   ·   ·   7   ·   ·   ·   8
G5   │▏   ·   ·   G5░░▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5░░████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5░░·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
E5  ▸│▏   E5░░·   ·   E5░░████·   ·   ▏   E5░░·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D5   │▏ D5░░  ·   ·   ▏   ·   ·   D5░░▏   ·   D5░░████▏   D5░░·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C5   │C5░░·   ·   ·   ▏   ·   C5░░·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4░░·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4   │▏   ·   ·   ·   ▏   ·▐░░░░  ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄2   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#3  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#3  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
A#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
G#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
     │
     │
     │
     │
     │
vel  │▃   ▁                           ▁                       ▄                                        v100 ▔ played 60
     │█ █ █       ▆   ▆       ▅   ▄   █   ▇   ▆       █   ▆   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 █ notes (you edit them)   ░ what plays   ✕ dropped   ▔ played velocity   \m notes · played · both   <Space>cs the stack
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                                                      ● song │ cpu ▁ 0%
 K on ░: made by echo from E5 at 1.2.00 · \m the look · <Space>cs the stack · <Space>cA render all
```

---

## 11. Takes and comps

The model is ADR 0026: every lane has takes; a comp is source data, a
list of ranges that each name a take; a MIDI note that crosses a comp
edge stays whole, from the take where it starts. Bundle TK (TASK-314)
builds the model and the arrange view. PR6 builds the roll part.

- The header names the take, or the comp: `take 2 of 3`, `comp 1│2│1`.
- The comp row shows under the ruler only when the lane has a comp. Each
  range shows its take number, and the range under the cursor is `━`.
  The edges of comp ranges and takes are objects for `w` `b` `e` (ADR
  0036, rule 2).
- The ink is what plays: in a comp, each note shows the ink of the take
  of its range. `K` names the take.
- `\t` picks one take to show as ghosts (`┄`). `]t` `[t` change the
  active take, or, in a comp, the take of the range under the cursor.
- A takes lane (in `\l`) shows each take as a row with its role:
  `source`, or `derived · seed 7`. `Enter` on a row makes it active.

The flow of a comp:

1. `\t` and choose take 1: its notes show as `┄`.
2. Go to a ghost note of take 1, and choose a range: `vib` (the bar), or
   `v` and motions. The range is exact (ADR 0036, rule 5).
3. `\c`: the range of the comp now names take 1. One undo step. The
   message: `comp: 2.1 to 3.1 from take 1`.

`\c` in normal mode comps the bar at the cursor (the same as `vib\c`).

`takes-80`: the lane has takes 1 and 2. The comp plays take 2 in bar 2,
and take 1 shows behind as `┄`.

```text
 Keys › verse · comp 1│2│1 · ┄ take 1                        D5 2.1.50 · take 2
     │1 C ·   ·   ·   2 ▼m·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
comp │1───────────────2━━━━━━━━━━━━━━━1───────────────────────────────
G5   │▏   ·   ·   G5  ▏   ·   G5██·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   F5██F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5   │▏   E5██·   ·   ┄┄┄┄E5██·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5  ▸│▏ D5·   ·   ·   ▏ D5·   ·   ┄┄┄┄▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·
C5   │C5  ·   ·   ·   C5  ·   ┄┄┄┄·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·
     │
vel  │▃   ▁           ▁   ▂           ▁                       ▄             v96
     │█ █ █       ▆   █ █ █   ▆   ▅   █   ▇   ▆       █   ▆   █
     │█ █ █       █   █ █ █   █   █   █   █   █       █   █   █
     │█ █ █       █   █ █ █   █   █   █   █   █       █   █   █
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 ]t [t take · \t ghost take · v then \c comp · K names the take
```

`takes-120`: the same, with the takes lane open (`\l takes`).

```text
 Keys › verse · comp 1│2│1 · ┄ take 1 · notes                                        D5 2.1.50 v96 · take 2 · grid 1/16
     │1 C ·   ·   ·   2 ▼m·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·   ·   6   ·   ·   ·   7   ·   ·   ·   8
comp │1───────────────2━━━━━━━━━━━━━━━1───────────────────────────────
G5   │▏   ·   ·   G5  ▏   ·   G5██·   ▏   ·   ·   ·   ▏   ·   G5██████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F5   │▏   ·   ·   ·   ▏   ·   ·   F5██F5██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
E5   │▏   E5██·   ·   ┄┄┄┄E5██·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D5  ▸│▏ D5·   ·   ·   ▏ D5·   ·   ┄┄┄┄▏   ·   D5██████▏   D5██·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C5   │C5  ·   ·   ·   C5  ·   ┄┄┄┄·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄3   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G4   │▏   ·   ·   ·   ▏   ·┄┄┄┄   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄11  │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
┄2   │┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄ ┄
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#3  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#3  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
A#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
G#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#2  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
     │
vel  │▂                                                       ▃                                                     v96
     │█ ▆ ▇       ▄   ▇ ▆ █   ▄   ▃   ▇   ▄   ▃       ▆   ▄   █
     │█ █ █       █   █ █ █   █   █   █   █   █       █   █   █
     │█ █ █       █   █ █ █   █   █   █   █   █       █   █   █
     │█ █ █       █   █ █ █   █   █   █   █   █       █   █   █
take │1 ━━━━━━━━━━━━━━────────────────━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━  source
     │2 ──────────────━━━━━━━━━━━━━━━━────────────────────────────────  source
     │3 ┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈  derived · seed 7
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                                                      ● song │ cpu ▁ 0%
 ]t [t active take · \t ghost take · v then \c comp the range · K names the take and its seed · u undo
```

A derived take (the bake of a producer) shows as ghosts only, and the
roll is read-only. `\s` goes to the source (the lane that the recipe
reads). `K` gives the recipe, the seed and whether the take is stale.
`:lane.render` makes a source take from it.

`derived-80`:

```text
 Words › Pitch · take s1 (derived) · read-only                 E5 2.1.00 · 1/16
     │1 C ·   ·   ·   ▼ Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
G5   │▏   ·   ·   ░░  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ░░░░░░░░▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   ░░░░·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5  ▸│▏   ░░░░·   ·   ░░░░░░░░·   ·   ▏   ░░░░·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5   │▏ ░░·   ·   ·   ▏   ·   ·   ░░░░▏   ·   ░░░░░░░░▏   ░░░░·   ·   ▏   ·   ·
C5   │░░  ·   ·   ·   ▏   ·   ░░░░·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ░░░░·   ·   ·   ▏   ·   ·
G4   │▏   ·   ·   ·   ▏   ·░░░░   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
     │
     │
 This take was made from Lyrics by diffsinger, seed 7. It is kept, not edited.
 \s goes to its source. :lane.render makes a source take of it.
     │
     │
     │
     │
     │
     │
vel  │▄ ▂ ▂       ▁   ▁               ▂   ▁           ▂   ▁   ▅
     │█ █ █       █   █    ▄  ▇   ▇   █   █   █       █   █   █
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 \s source · ]t [t takes · :lane.render · K recipe and seed
```

---

## 12. Other clips of the part, and other parts

The roll shows three kinds of notes that are not the subject:

1. Other clips of the same lane. With the range `clip`, they show as
   faint ink (`▓`) before and after the clip, with the clip edges as
   signs in the ruler. `\L` makes the range the whole lane: they become
   ink, and an edit goes into the clip at the cursor. `]c` `[c` stay the
   chord motions. A clip edge is an object of `w` `b` `e` only with the
   range `lane` (ADR 0036, rule 2).
2. Other parts. As today: `╌` in a faint color of their part, chosen by
   `paw.opt.roll_context` and `:roll.parts`. `ga` makes the clip of the
   note under the cursor the active clip. `Tab` `S-Tab` go round the
   parts shown.
3. Other edited clips (`gE`). As today: ink in a fainter color.

`lane-range-80`: `\L` on the lane of "verse". The lane has two clips.
"verse 2" starts off the grid at 5.1.31, so the cursor that goes there
with `w` is off the grid too (`+.31` at a grid of 1/8).

```text
 Keys › Notes (lane) · 2 clips · zM                   C5 5.1.31 · verse 2 · 1/8
     │1 C · · 2 Am· · 3 F · · 4 G · ·]▼ · · · 6 · · · 7 · · · 8 · · · 9 · · · 10
G5   │▏ · · G ▏ · · · ▏ · · · ▏ · G5██▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
F5   │▏ · · · ▏ · · · F5· · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
E5   │▏ E5· · E5██· · ▏ E5· · ▏ · · · ▏ ▐E· · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
D5   │▏D· · · ▏ · · D5▏ · D5██▏ D5· · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
C5  ▸│C · · · ▏ · C5· ▏ · · · ▏ · · · ▐C· · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
B4   │▏ · · · ▏ · · · ▏ · · · B4· · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
G4   │▏ · · · ▏ ▐G· · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
G3   │G3██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
E3   │E3██████E3██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
D3   │▏ · · · ▏ · · · ▏ · · · D3██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
C3   │C3██████C3██████C3██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
B2   │▏ · · · ▏ · · · ▏ · · · B2██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
A2   │▏ · · · A2██████A2██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
G2   │▏ · · · ▏ · · · ▏ · · · G2██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
F2   │▏ · · · ▏ · · · F2██████▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏ · · · ▏
     │
     │
vel  │▄▂▂   ▁ ▁       ▂ ▁     ▂ ▁ ▅   ▁ ▁
     │███   █ █ ▄ ▇ ▇ █ █ █   █ █ █   █ █
     │███   █ █ █ █ █ █ █ █   █ █ █   █ █
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/8 · +.31                   ● song
 \L one clip · ]c [c clip · new notes go into the clip at the cursor
```

---

## 13. Notes with lyrics and producer controls

The A2 interview (2026-11-24) decided that `Note.lyric` is the only new
core field of a note, and that phonemes and the other data of a voice
stay in the declared meta of the extension. The plan gives producers
per-note controls (`paw.producers.define(kind, { controls = ... })`,
bundle RD). The roll reads the schema of the controls and knows no
producer.

### 13.1 Three places on the screen

1. On the note: the lyric in place of the pitch name, a glyph at the end
   for a bend (`↗` `↘`) or a vibrato (`~`), the tag of an articulation
   (`pz`).
2. The note line: one row that shows the note at the cursor:
   `ku · E5 · 2.1.00 · 2 beats · v90 · ph k u (k 40 ms early) · vib on`.
   `<C-w>j` to it puts the cursor on its fields. `h` `l` go from field
   to field, `+ -` and `c` change the field, `~` switches a toggle.
3. A note lane: a curve that belongs to the note at the cursor, at full
   height, with the edges of the note marked (`┌──┐`). The curves of
   the other chosen notes show dim.

The control schema (from the first draft, unchanged):

```lua
paw.producers.define("diffsinger", {
  controls = {
    { key = "pitch", kind = "curve", unit = "cents", range = { -1200, 1200 }, over = "note" },
    { key = "breath", kind = "curve", unit = "dB", range = { -96, 0 }, over = "note" },
    { key = "vibrato", kind = "record", fields = { depth = "cents", rate = "Hz" }, toggle = "on" },
    { key = "phonemes", kind = "phonemes" },
  },
})
```

A curve becomes a note lane, a value or record becomes fields of the
note line, and `phonemes` becomes the phoneme row.

### 13.2 Lyrics

- `\w` types lyrics from the note at the cursor on. The first key
  replaces the lyric, `Tab` keeps it and goes to the next note, `Enter`
  keeps it and stops, `Esc` drops the last one. Pasted words fill the
  notes in order. All of it is one undo step.
- `:note.set lyric=ku` sets the lyric of the chosen notes.
- The phoneme row shows under the pitch rows when the producer declares
  `phonemes`. In focus, `]p` `[p` go from phoneme to phoneme, `+ -` move
  its start by 5 ticks, `c` types a phoneme, `x` puts back the
  producer's phoneme.
- `gR` asks the producer to sing again (a bake job, `:bakes`).

### 13.3 Moves carry the data

A move, a copy, a quantize and a delete of a note carry its per-note
controllers, its attributes, its lyric and its producer controls, as in
Cubase and Bitwig. The pencil does it today for its bend. The rule goes
to every operator. One test for each family of operators (move, copy,
paste, quantize, delete) checks it.

`singer-80`: a lane with lyrics and a producer `diffsinger` (a stub in
the tests).

```text
 Words › Lyrics · singer: diffsinger                        ku E5 2.1.00 · 1/16
     │1 C ·   ·   ·   ▼ Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·
G5   │▏   ·   ·   ku  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   yo██████▏   ·   ·
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   ga██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
E5  ▸│▏   i███·   ·   mo██████·   ·   ▏   re██·   ·   ▏   ·   ·   ·   ▏   ·   ·
D5   │▏ ro·   ·   ·   ▏   ·   ·   na██▏   ·   te██████▏   ku██·   ·   ▏   ·   ·
C5   │sh  ·   ·   ·   ▏   ·   ga██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   yu██·   ·   ·   ▏   ·   ·
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
phon │s r i       k   mo      ga  na  ga  re  te      yu  ku  yo
vel  │▅ ▄ ▄       ▃   ▃       ▂   ▂   ▄   ▃   ▃       ▄   ▃   ▆
     │█ █ █       █   █       █   █   █   █   █       █   █   █
note │ku E5 2.1.00 2b v90 · ph k u (k -40ms) · vib on
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 \w lyrics · ]p [p phoneme · ~ vibrato · gR sing again · \l lanes
```

`singer-120`: the same, with the pitch lane of the note `ku` and the
breath lane.

```text
 Words › Lyrics · take 1 · singer: diffsinger, kept                                        ku E5 2.1.00 v90 · grid 1/16
     │1 C ·   ·   ·   ▼ Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   ·   ·   ·   6   ·   ·   ·   7   ·   ·   ·   8
G5   │▏   ·   ·   ku  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   yo██████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   ga██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
E5  ▸│▏   i███·   ·   mo██████·   ·   ▏   re██·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
D5   │▏ ro·   ·   ·   ▏   ·   ·   na██▏   ·   te██████▏   ku██·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C#5  │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
C5   │sh  ·   ·   ·   ▏   ·   ga██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   yu██·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
     │
phon │s r i       k u m o     g a n a g a r e t e     y u k u y o
pitc │ of ku (E5), cen┌──────┐  vibrato 25c 5.5Hz from 30% (~)
     │ +100              ╱╲╱╲
     │    0           ●▁╱    ●
     │ -100
brth │   ▂▂▁            ▃▄▂                ▂▁              ▁▂▃          ▂▂
vel  │▃   ▁                           ▁                       ▄
     │█ █ █       ▆   ▆       ▅   ▄   █   ▇   ▆       █   ▆   █
     │█ █ █       █   █       █   █   █   █   █       █   █   █
     │█ █ █       █   █       █   █   █   █   █       █   █   █
note │ ku · E5 · 2.1.00 · 2 beats · v90 · ph k u (k 40 ms early) · vib on · gender 0
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                                                      ● song │ cpu ▁ 0%
 \w lyrics from here · ]p [p phoneme · <C-w>j lanes · ~ vibrato · :note.set · gR sing again · \l lanes
```

---

## 14. A second editor of the same clip kind

B7 adds `paw.editor.define(clip_kind, view, impl)`, with the piano roll
as the default editor of `midi` (ADR 0018, owner round 5.4). The roll
gives other editors these parts, as modules with Teal records:

| Part | Module | Used by |
| --- | --- | --- |
| The lane host: lanes under a time axis, `<C-w>j` `<C-w>k`, `\l`, the curve keys | `paw.editor.lanes` | roll, drum grid (velocity), score (dynamics), vocal editor (its curves) |
| The note line | `paw.editor.noteline` | roll, score, vocal editor, drum grid |
| The look and the ghost layers | `paw.editor.look` | roll, score (`played` read-only), drum grid |
| Takes and the comp row | `paw.editor.takes` | every editor of every lane kind |
| The reader of the control schema | `paw.editor.controls` | roll, vocal editor |

Two windows can show one subject, as two Neovim windows show one buffer.
They share the subject, the selection and the cursor tick. Each keeps
its own view: zoom, fold, lanes.

- `\v` in any editor opens a picker of the editors of the subject's clip
  kind. The choice replaces the editor in this window.
- `<C-w>v` then `\v`: the two side by side. `<C-w>s` then `\v`: one above
  the other.
- The cursor tick follows between the windows of one subject
  (`paw.opt.editor_follow`, on by default).

`second-editor-120`: the roll and the list editor (the event list of
today, `E`, registered as an editor of `midi`) side by side on "verse".
The cursor of both is on the E5 at 2.1.00.

```text
 Keys › verse · roll                                            E5 2.1.00 │ list › verse          2.1.00
     │1 C ·   ·   ·   ▼ Am·   ·   ·   3 F ·   ·   ·   4 G ·   ·   ·   5   │ at       note  len  vel
G5   │▏   ·   ·   G5  ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   G5██████▏   │ 1.4.00   G5    .50   90
F5   │▏   ·   ·   ·   ▏   ·   ·   ·   F5██·   ·   ·   ▏   ·   ·   ·   ▏   │ 2.1.00   A2   4.00   75
E5  ▸│▏   E5██·   ·   E5██████·   ·   ▏   E5██·   ·   ▏   ·   ·   ·   ▏   │ 2.1.00   C3   4.00   80
D5   │▏ D5·   ·   ·   ▏   ·   ·   D5██▏   ·   D5██████▏   D5██·   ·   ▏   │ 2.1.00   E3   4.00   85
C5   │C5  ·   ·   ·   ▏   ·   C5██·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   │▸2.1.00   E5   2.00   90
B4   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B4██·   ·   ·   ▏   │ 2.2.40   G4    .50   64
G4   │▏   ·   ·   ·   ▏   ·▐G4█   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   │ 2.3.00   C5   1.00   84
G3   │G3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   ▏   │ 2.4.00   D5   1.00   80
E3   │E3██████████████E3██████████████▏   ·   ·   ·   ▏   ·   ·   ·   ▏   │ 3.1.00   F2   4.00   75
D3   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   D3██████████████▏   │ 3.1.00   A2   4.00   80
C3   │C3██████████████C3██████████████C3██████████████▏   ·   ·   ·   ▏   │ 3.1.00   C3   4.00   85
B2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   B2██████████████▏   │ 3.1.00   F5   1.00  100
A2   │▏   ·   ·   ·   A2██████████████A2██████████████▏   ·   ·   ·   ▏   │ 3.2.00   E5   1.00   92
G2   │▏   ·   ·   ·   ▏   ·   ·   ·   ▏   ·   ·   ·   G2██████████████▏   │
F2   │▏   ·   ·   ·   ▏   ·   ·   ·   F2██████████████▏   ·   ·   ·   ▏   │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
     │                                                                    │
vel  │▃   ▁                           ▁                       ▄           │
     │█ █ █       ▆   ▆       ▅   ▄   █   ▇   ▆       █   ▆   █           │
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █           │
     │█ █ █       █   █    █  █   █   █   █   █       █   █   █           │
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16 │ 2 editors of verse                                            ● song
 <C-w>l the list · the cursor and the chosen notes follow · \v another editor
```

---

## 15. Errors and empty states

| Case | What the roll shows | Message or action |
| --- | --- | --- |
| A clip with no notes | The rows of an octave around C4, the cursor on C4, a hint in the middle of the grid | "No notes yet. i draws a note at the cursor, I enters notes from a MIDI keyboard, p pastes." |
| No clip at the cursor (`<Space>vp` on an empty row) | The roll of the lane with no clip | "No clip here. i makes a clip of one bar at the cursor." |
| `Enter` on a clip of another kind | The arrange view stays | "verse is an audio clip: Enter opens its editor" (the default editor of that kind, by B7), or "no editor for kind video" |
| The clip is deleted while the roll shows it (undo, another seat) | The roll shows the lane | "the clip verse was removed: u brings it back" |
| The part is deleted | The roll closes its window and returns to the view before | "the part Keys was removed: u brings it back" |
| A derived take | Ghosts only | See Takes and comps |
| A producer that is absent | The kept data, read-only, `absent:` on its lanes | `K` names the extension to install |
| A stack entry that waits (`?`) | The header shows `≡ q8 ?` | `K` on the header: "humanize waits for the extension humanize" |
| A window that is too small | One message in place of the grid | "The piano roll needs 24 by 8." and "This window is W by H." (8 rows: the header, the ruler, 6 rows of pitch, the strip) |
| A key that does nothing here | Nothing changes | "not here: \c needs a take to show (\t)" |
| A lane of a controller that the clip does not use | An empty lane with its name | "no CC 74 in this clip: i draws, o adds a point" |
| 10 000 notes or more | As usual | Nothing; the speed limits below hold |

Before, today: the clip "blank" (capture 17).

```text
▌  blank  Empty  C4  1.1.00
  Parts   Grid 1/16 ▾   Snap   Note 1/16 ▾   Quantize   Step   List   Suggest
C
     ▼       ▏       ▏       ▏       2       ▏       ▏       ▏       3       ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
C4   ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
    •╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
     ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
▁▁▁▁▁▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏


 mod…
 NORMAL·pianoroll  ■ 1.1.00 │ 120 bpm 4/4                            ● untitled
editing verse
```

After, `empty-80`: `Enter` on the clip "blank". The fit gives 2 bars (a clip of
one bar and one bar after it), and the rows of E3 to G4.

```text
 Empty › blank · 1 bar · no notes                              C4 1.1.00 · 1/16
     │▼       ·       ·       ·      ]2       ·       ·       ·       3       ·
G4   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
F#4  │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
F4   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
E4   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
D#4  │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
D4   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
C#4  │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
C4  ▸│▮       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
B3   │        No notes yet. i draws a note at the cursor, I enters notes      ·
A#3  │        from a MIDI keyboard, p pastes.  :help piano-roll       ▏       ·
A3   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
G#3  │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
G3   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
F#3  │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
F3   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
E3   │▏       ·       ·       ·       ▏       ·       ·       ·       ▏       ·
     │
vel  │
     │
     │
 NORMAL·roll  ■ 1.1.00 │ 120 bpm 4/4 │ grid 1/16                         ● song
 i draw · I step input · p paste · Enter one note · ? keys
```

---

## 16. Speed

The rule: a key stays well under 100 ms on a large project (the instructions for agents,
rule 7). Today one `j` in the roll costs 38 to 53 ms of kernel time on a
small clip, half of it for the arrange view above (The problems).

Budgets, on a clip of 10 000 notes, 8 lanes, 3 takes and a stack of 3
entries, at 120 by 40:

| Action | Budget (kernel time, median of the bench) |
| --- | --- |
| A motion (`j` `l` `w`) | 15 ms |
| An edit of one note (`+`, `x`) | 30 ms, the undo step included |
| An operator over 1 000 notes (`>ip`) | 60 ms |
| `\m`, `\t`, `zx`, `zM` | 50 ms |
| `Enter` on the clip | 150 ms |
| A focus change to a lane | 15 ms |

How the design keeps them:

- The roll draws only the notes in sight. The roll keeps the notes in order of start, and
  a search finds the first note in sight (`O(log n)` plus the notes in
  sight). The longest note of the clip bounds how far back the search
  goes.
- The rows of the fit and of the folds come from a set of pitches that
  the roll keeps for each revision of the clip. A motion does not
  compute it again.
- The velocity lane keeps the largest velocity for each column of the
  current zoom, for each revision of the clip.
- The chord row reads `paw.derived` in its job, and a key never waits
  for it. While it reads, the row keeps the old names.
- The ghosts of the stack come from the cache of M1. The roll asks only
  for the range in sight.
- In place of a split, the roll is alone in its window (Q1), so a frame
  of the roll does not draw the arrange view.
- A frame comes only when something that it shows changed (the owner's
  rule for `paw.opt.fps`).

The bench `bench/roll.lua` (new, in PR1) measures each row of the table
with the scenarios of `bench/edit.lua`, and its results go into
`bench/RESULTS.md`. No test asserts a time.

---

## 17. What the graphical window gets later

The window is paused. Each scene node of the roll keeps its kind (`note`,
`ghost`, `lane`, `gap`, `comp`), so the window can draw it later with no
change in Lua. What the window adds then:

- Note bodies in pixels, with the start and end at the exact tick. The
  `▐` mark then is not needed.
- The shade of a note by its velocity.
- Curves of note lanes and the pitch line over the rows as smooth lines.
- The toolbar, always shown.
- A drag of a lane's edge to change its height, a drag of a note's body
  and edges (the mouse code exists in `pianoroll_mouse.tl`).
- A click on a key of the keyboard to hear it, and hover for `K`.
- `Ctrl-=` `Ctrl--` `Ctrl-0` as the vertical zoom (as today).

Nothing of this changes a key or a rule of the terminal.

---

## 18. Build bundles and their acceptance criteria

Each bundle is one agent with its tests, golden screens and pages. Each
uses the test song of the screens study, made in the test. Each changes
`docs/reference/piano-roll.md`, `key-rule.md` and `grammar.md` where it
changes a key, and adds a row to `bench/RESULTS.md` where it changes a
path that a key takes. The golden screens of this design are the targets:
each bundle blesses them with `T.expect_screen(name, w, h)` in
`tests/roll_ux.lua` (new) and gives a key test beside each one, so a
golden file is never the only guard.

```text
PR1 ──▶ PR2 ──▶ PR3 ──▶ PR4 ──▶ PR7 ◀── RD
 │        │       └───▶ PR6 ◀── TK
 │        └───────────▶ PR8 ◀── B7
 └───────────────────▶ PR5 ◀── M4      (PR5 is the user interface of M5)
```

PR1 can start now. PR2 waits for PR1 (both change `pianoroll.tl`). PR3
and PR4 need no new model. PR5 to PR8 wait for the bundles of the model.

### The roll on the song's grid

Bundle PR1, the roll part of TM3. Milestone m-15. Label `agent:builder`.
Size M.

1. The roll's cursor is a tick on the song's axis, with a wanted tick.
   The roll converts to clip beats only to write notes.
2. The grid of the roll comes from `paw.timegrid` (the setting of
   `note_grid`, the meter, the swing, the folds). Lines start at the bars
   of the song.
3. The motions, operators and moves of the roll go through `paw.motion`
   and obey the 16 rules of ADR 0036.
4. The off-grid cursor is one column in `CursorOff`, and the status line
   gives the offset. A note that starts in the second half of its cell
   starts with `▐`.
5. `K` gives time in bars and the offset from the grid, and the length as
   a note value and in beats ("1 beat", not "1 beats").
6. Each criterion of "Acceptance criteria from TM3 for the roll" has a
   test with real keys.
7. Golden screens `offgrid-80` and `offgrid-after-l-80`.
8. `bench/roll.lua` with the scenarios of Speed, and a first row in
   `bench/RESULTS.md`.

### The frame of the roll

Bundle PR2. Milestone m-15. Label `agent:builder`. Size M.

1. `Enter` opens the roll in the window of the arrange view, and `<C-^>`
   returns. `paw.opt.roll_open = "split"` keeps the split.
2. The header is one row: subject, take, stack, look, fold, the note at
   the cursor, the grid.
3. The ruler uses the compositor of ADR 0041: rows `bars` and `chords`,
   the chord names over `bars` under 30 rows, the namespace `roll.clips`
   for the clip edges, `rulerrows` for each window.
4. The toolbar shows only in the graphical window and on `\T`.
5. The fit of time and pitch at open and on `zx`, by the four steps of
   "The fit of time and pitch". `zM` `zR` `za` `zK` fold the rows. A fold
   is window state, saved in `screen.json`, and not an undo step.
6. A message goes at the next key (P17).
7. The empty clip, the small window and the clip of another kind show
   the states of "Errors and empty states".
8. Golden screens `open-80`, `open-120`, `visual-80`, `empty-80`,
   `small-40`. A key test for each fold key, and one for `<C-^>`.

### The lane host

Bundle PR3. Milestone m-15. Label `agent:builder`. Size L.

1. `paw.editor.lanes`: a host of lanes under a time axis, with Teal
   records. `pianoroll_strip.tl` becomes the velocity lane and one kind
   of controller lane.
2. `\l` opens the lane picker: velocity, CC 0 to 127 by name and number,
   pitch bend, channel pressure, program, the takes lane.
3. `<C-w>j` `<C-w>k` move the focus. The keys of "A lane in focus" work,
   with the code of the curve editor (shared, not copied).
4. `gC` focuses or adds the lane, `<C-w>f` opens the lane in a window of
   its own.
5. The set of lanes and their heights are window state. A new window
   shows the lanes that the clip uses (Q5).
6. The velocity lane shows each note of a chord (P11): the bar of the
   note at the cursor is drawn in front, and `K` lists the chord.
7. The pointer keeps the menu on the lane name.
8. `tests/keys_constitution.lua` passes. Golden screen of two lanes with
   the focus in the second. A row in `bench/RESULTS.md` for a key with 8
   lanes on 10 000 notes.

### Per-note data

Bundle PR4. Milestone m-15. Label `agent:builder`. Size L.

1. Note lanes (`over = "note"`) for MIDI 2.0 per-note pitch bend in
   cents, pressure and per-note CC.
2. `w` `b` in a note lane cross to the next note. The pitch line draws
   over the rows.
3. The note line, with fields, and `:note.set key=value` with completion
   from the schema.
4. Every note operator carries the per-note data, the attributes and the
   lyric (move, copy, paste, quantize, delete), one test for each family.
5. `gX` focuses the pitch note lane of the note under the cursor.
6. Units agree in `K`, the note line, the lane and the event list (G4),
   by one test.

### Ink and ghosts

Bundle PR5, the user interface of M5. Milestone m-5, inside TASK-75.5.
Label `agent:builder`. Size M.

1. The layers and glyphs of "The layers".
2. `\m` with the default of Q11. The refusals of the look `played`.
3. `K` on a ghost names the entry and the source note. `K` on ink adds
   what it plays.
4. The fold includes the rows of the result. The played velocity is a
   tick in the velocity lane.
5. The legend line (`paw.opt.roll_legend`).
6. Golden screens `stack-80` and `stack-120`, and a test of the refusal.

### Takes and comps in the roll

Bundle PR6. Milestone m-17. Label `agent:builder`. Size M. Waits for TK (TASK-314).

1. `]t` `[t` are takes in the roll. `Tab` `S-Tab` keep the parts.
   `paw.opt.keys = "classic"` keeps the old `]t`.
2. `\t` and the `┄` layer. The comp row. The takes lane in `\l`.
3. `\c` in visual and normal mode, one undo step, and the rule of a note
   that crosses an edge (a test).
4. Take and comp edges are objects of `w` `b` `e`.
5. A derived take is read-only, with `\s` and `:lane.render`.
6. Golden screens `takes-80`, `takes-120`, `derived-80`.

### Lyrics and producer controls

Bundle PR7. Milestone m-17. Label `agent:builder`. Size L. Waits for RD (TASK-316)
and PR4.

1. `controls` in `paw.producers.define`. Producer lanes and fields of
   the note line.
2. The phoneme row with `]p` `[p` `+ -` `c` `x`. `\w` and
   `:note.set lyric=`. `gR`.
3. A producer that is absent: read-only, with `absent:` and `K`.
4. A stub producer in `tests/`, with no outside program.
5. Golden screens `singer-80` and `singer-120`.
6. The utau README says which keys of its vocal editor now come from the
   roll. The extension decides when to move (Q7).

### The parts of the editor, and a second editor

Bundle PR8. Milestone m-10. Label `agent:builder`. Size L. Waits for B7 (TASK-177)
and PR3.

1. The parts of "A second editor of the same clip kind" as modules with
   Teal records.
2. `\v`, two windows on one subject, `paw.opt.editor_follow`.
3. The event list is an editor of `midi` by `paw.editor.define`.
4. The drum grid shows a velocity lane from the lane host.
5. Golden screen `second-editor-120`.

### Smaller work that can go to a worker

| Title | Milestone | Label | Criteria |
| --- | --- | --- | --- |
| The roll: messages go at the next key | m-15 | `agent:worker` | P17 fixed; a test with real keys: `z+` then `l`, the message line is empty |
| The roll: `K` says "1 beat" and time in bars | m-15 | `agent:worker` | P7 fixed before PR1 if PR1 waits; a test of `K` |

---

## 19. Questions for the owner

Each question has a recommendation. Until the owner answers, the bundles
follow the recommendation. Q1 to Q10 come from the first draft and have
no answer yet.

| # | Question | Options | Recommendation |
| --- | --- | --- | --- |
| Q1 | Where does `Enter` open the roll? | In a split (today); in place of the arrange view, with `<C-^>` back | In place. The split gives 10 rows at 80 by 24, and the arrange view costs half of each frame of the roll. `<C-w>s` `Enter` keeps a split. |
| Q2 | `]t` `[t` in the roll: takes (the key rule) or the next part (today)? | takes; parts | Takes. `Tab` `S-Tab` already step the parts. The classic keys keep the old meaning for a time. |
| Q3 | ADR 0026 starts with `[` `]` for the active take. In the roll `[` `]` are the velocity. Which key steps takes? | `[ ]` everywhere; `]t` `[t` everywhere | `]t` `[t` everywhere. `[ ]` stays the second value. On the head of a take lane in the arrange view, the take can be the second value. |
| Q4 | Which key types lyrics? | `c` on lanes with lyrics; `\w`; only `:note.set` | `\w`, and `:note.set lyric=`. `c` stays an operator in every view. |
| Q5 | Where does the set of lanes live? | each window; each lane (project data); each kind of part | Each window, with a default from what the clip uses: velocity always, and each controller that the clip has. A lane with lyrics adds the phoneme row and the producer lanes. |
| Q6 | When the pitch range does not fit, fold by itself? | always open; fit with gaps; always fold | Fit with gaps (the four steps), and the header names the fold. `zR` opens. |
| Q7 | Does the vocal editor of utau stay an editor of its own? | it stays; it becomes the roll with the singer's lanes | The roll with the singer's lanes becomes the default editor of a lane with lyrics. The vocal editor stays an editor of the same subject (`\v`) for what only it shows, until utau moves to Rust. |
| Q8 | How many ghost layers at one time? | all; two; one | Two beside the ink and the other clips of the lane. |
| Q9 | Does the roll edit one clip or the whole lane? | one clip; the lane; both with a key | Both: `Enter` opens the clip, `\L` widens to the lane. |
| Q10 | Does a modifier see the per-note data and pass it through? | yes; no | Yes, as for attributes. A kind that makes a note copies the data of its source note. |
| Q11 | The default look of `\m` | always `notes+played` (the stack design); `notes+played` only when an entry is not reversible | Only when an entry is not reversible. A clip with only `transpose` shows plain notes, as today. |
| Q12 | The ruler rows of the roll | the global `rulerrows`; a value for each window | A value for each window, with `bars` and `chords` as the default of the roll. The arrange view keeps its own rows. |
| Q13 | How does the terminal show a note that starts off the grid? | no mark (`K` only); `▐` in the second half of a cell; a mark in every off-grid cell | `▐` in the second half of a cell. It costs no column, and the axis already has half cells. |
| Q14 | TM3 for the roll | in PR1 (this design); in TASK-329 with the other editors | In PR1. TASK-329 keeps the score, the drum grid, the vocal editor and the pattern view. |
| Q15 | The legend of ghosts | always; the first three times and on `\m`; never | The first three times and on `\m`. |
