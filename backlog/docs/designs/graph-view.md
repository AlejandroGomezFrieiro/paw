# The graph view: the design of bundle GV

The graph view design is the design of bundle GV, step 10 of plan V2.7, milestone
m-16. It covers the first acceptance criterion of the bundle: the design
and the golden screens. The decisions of part 13 are final (2026-11-30),
and ADR 0089 is accepted. It adds no code.

GV adds one view of the part graph and of the project graph, in one Lua
view for both frontends (ADR 0003). The mixer view becomes the project
graph with a filter, drawn as columns (ADR 0051, part "Bundle GV"). The
module `paw.graph` gets `project`, `connect`, `disconnect`, `export` and
`import`.

The sources of this design:

- ADR 0003, 0011, 0024, 0028, 0051 to 0055, 0075 to 0077, 0079, 0084 and
  0086 in the architecture documentation.
- `backlog/docs/designs/mix-as-nodes.md`, parts 3, 5, 6 and 9.
- `backlog/docs/designs/devices-graph.md`, parts 5, 6 and 8: the grammar
  and the flow layout of the devices view.
- `docs/reference/key-rule.md`, `docs/reference/mixer-view.md`,
  `docs/reference/device-panel.md`, `docs/reference/pictures.md`,
  `docs/reference/chain-language.md` and
  `docs/how-to/route-a-part-by-its-text.md`.
- Real screens of main at 5b01ef7, made with `tests/tools/run.sh` and a
  script that calls `paw.api.ui_frame_snapshot` (part 1.1).

## 1. The checkpoint: what exists

### 1.1 How the screens were made

The song is the song of `tests/mix_graph.lua`, with fewer clips. The group
Drums holds Kick and Snare. Bass has a MIDI lane, an audio lane, a
Synth and a Compressor. It sends to Reverb at -9 dB, and its Compressor
listens to Kick (a side-chain).

Vocal sends to Reverb at -12 dB. Pad plays a
synth. Reverb is a part with a bus head and a Delay. Rhythm is a VCA over
Kick, Snare and Bass.

The script ran with `tests/tools/run.sh --clean --audio null -l` on the
dev build of the worktree. It typed the keys of each screen with
`paw.keymap.feed` and wrote `paw.api.ui_frame_snapshot(w, h).text`. The
screens below are its output, with no edit.

### 1.2 The mixer, the device panel and the text of a part graph

Screen 1.1, real: the mixer at 80 by 24, with the cursor on Bass.

```text
 Song 1.1           │1 ▏ ▏ ▏ 2 ▏ ▏ ▏ 3 ▏ ▏ ▏ 4 ▏ ▏ ▏▕5 ▏ ▏ ▏ 6 ▏ ▏ ▏ 7 ▏ ▏ ▏ 8 ▏
 1 ▾▌ Drums  0.0 MS │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
 2 │▌ Kick     MSRI │▏kick
 3 ╰▌ Snare    MSRI │▏snare
 4 ▸█ Bass     MSRI │▏bass line                      ▏       ▏       ▏       ▏
 5  ▌ Vocal    MSRI │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
▌ Mixer  5 strips, 2 buses, 1 VCA                               Bass volume 0.0
     ╭─Drums─────────────────────╮                                ┃
     Drums     Kick      Snare     Bass      Vocal     Pad     ›  ┃ Master
               vca Rhy…  vca Rhy…  vca Rhy…                       ┃
     bus       1         1         2 ↗1      ↗1        1          ┃
                                                                  ┃
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
     ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━     ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf   ┃     -inf
          0.0       0.0       0.0 ▌     0.0       0.0       0.0   ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───    ┃ ───┃───
     M S       M S R I   M S R I   M S R I   M S R I   M S R I    ┃ master
 NORMAL·mixer  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 j row · + up · - down · ] pan · l strip · gc mute · ? keys         :help mixer
```

Screen 1.2, real: the mixer at 120 by 40.

```text
 Song 1.1                   │1 ▏ ▏ ▏ 2 ▏ ▏ ▏ 3 ▏ ▏ ▏ 4 ▏ ▏ ▏▕5 ▏ ▏ ▏ 6 ▏ ▏ ▏ 7 ▏ ▏ ▏ 8 ▏ ▏ ▏ 9 ▏ ▏ ▏ 10  ▏ ▏ 11  ▏ ▏ 12
 1 ▾▌ Drums             M S │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏       ▏       ▏       ▏
   │▌bus ────────────── 0.0 │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
 2 │▌ Kick          M S R I │▏kick                                                           ▏       ▏       ▏       ▏
   │▌in ─────────────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▏       ▏       ▏       ▏
 3 ╰▌ Snare         M S R I │▏snare                                                          ▏       ▏       ▏       ▏
    ▌in ─────────────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▏       ▏       ▏       ▏
 4 ▸█ Bass          M S R I │▏bass line                      ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
    █in ─────────────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ █       ▏       ▏       ▏       ▏       ▏       ▏       ▏
 5  ▌ Vocal         M S R I │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
    ▌in ─────────────── 0.0 │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
 6  ▌ Pad           M S R I │▏pad                                                            ▏       ▏       ▏       ▏
    ▌in ─────────────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▏       ▏       ▏       ▏
 7  ▌ Reverb            M S │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
    ▌bus ←2 ─────────── 0.0 │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
 8  ▌ Rhythm            M S │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
    ▌vca 3 ──────────── 0.0 │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
        o new part          │
                            │
                            │
                            │
                            │
    ▌ Master                │
    ▌   ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀ 0.0 │
▌ Mixer  5 strips, 2 buses, 1 VCA                                                                       Bass volume 0.0
     ╭─Drums─────────────────────╮                                         │ VCA      ┃
     Drums     Kick      Snare     Bass      Vocal     Pad       Reverb    │ Rhythm   ┃ Master
               vca Rhy…  vca Rhy…  vca Rhy…                                │ Kick     ┃
     bus       1         1         2 ↗1      ↗1        1         bus 1 ←2  │ Snare    ┃
                                                                           │ Bass     ┃
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
     ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    │ ││ ━━━   ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf      -inf  │     -inf ┃     -inf
          0.0       0.0       0.0 ▌     0.0       0.0       0.0       0.0  │      0.0 ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   │ vca      ┃ ───┃───
     M S       M S R I   M S R I   M S R I   M S R I   M S R I   M S       │ M S      ┃ master
 NORMAL·mixer  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/4                          ● untitled │ null 48k 512 │ cpu ▁ 0%
 j row · + up · - down · ] pan · l strip · gc mute · s solo · x clear · ? keys                              :help mixer
```

Screen 1.3, real: the device panel of Bass at 80 by 24.

```text
 Song 1.1      │1 ▏ ▏ ▏ 2 ▏ ▏ ▏ 3 ▏ ▏ ▏ │▌ Devices   2 dev · 0.0 ms · keys Kick
 1 ▾▌ Drums    │▏━━━━━━━━━━━━━━━━━━━━━━━│ Bass
   │▌ ──── 0.0 │▏       ▏       ▏       │ Synth                      wave saw ▁
 2 │▌ Kick     │▏kick                   │ Compressor ↯     threshold -18.0 dB ▁
   │▌ ──── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ │
 3 ╰▌ Snare    │▏snare                  │
    ▌ ──── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ │
 4 ▸█ Bass     │▏bass line              │
    █ ──── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ │
 5  ▌ Vocal    │▏       ▏       ▏       │
    ▌ ──── 0.0 │▏       ▏       ▏       │
 6  ▌ Pad      │▏pad                    │▌ Inspector  Synth
    ▌ ──── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ │▌▾ Synth ▾                  ↑ ↓ ×  on
 7  ▌ Reverb   │▏       ▏       ▏       │  wave         ━━━●──────      saw A L
    ▌ ──── 0.0 │▏       ▏       ▏       │  attack       ━━●───────     5 ms A L
 8  ▌ Rhythm   │▏       ▏       ▏       │  decay        ━━━━━━●───   150 ms A L
    ▌ ──── 0.0 │▏       ▏       ▏       │  sustain      ━━━━━●────    0.600 A L
      o new par│                        │  release      ━━━━━━●───   200 ms A L
               │                        │
               │                        │ + add a device
    ▌ Master   │                        │ → Master ▾                    + send
    ▌ ▀▀▀▀ 0.0 │                        │ ↗ Reverb   ━━━━━━━━●──  -9.0 dB  pre×
 NORMAL·inspector  ■ 1.1.00 │ 120 bpm 4/4                            ● untitled
normal mode: <C-w>p goes back to the window before, :q closes this one
```

Screen 1.4, real: `:e paw://part/Bass/devices` at 80 by 24.

```text
▌ paw://part/Bass/devices  Part graph of Bass                          11 lines
chain 2 "Bass"
strip #11
  synth #12
  compressor #13
send #s1 level=-9dB
"Notes" -> #11
"Audio" -> #11
#11 -> #s1
@"Rhythm" -> #11.gain
#s1 -> @"Reverb"
#11 -> @"Master"
~
~
~
~
~
~
~
~
~
 edit the part graph and `:w` · each wire goes to the part of its `to` end · `…
 NORMAL·textbuf  ■ 1.1.00 │ 120 bpm 4/4                              ● untitled
normal mode: <C-w>p goes back to the window before, :q closes this one
```

Screen 1.5, real: `K` in the mixer on Bass at 80 by 24.

```text
 Song 1.1           │1 ▏ ▏ ▏ 2 ▏ ▏ ▏ 3 ▏ ▏ ▏ 4 ▏ ▏ ▏▕5 ▏ ▏ ▏ 6 ▏ ▏ ▏ 7 ▏ ▏ ▏ 8 ▏
 1 ▾▌ Drums  0.0 MS │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
 2 │▌ Kick     MSRI │▏kick
 3 ╰▌ Snare    MSRI │▏snare
 4 ▸█ Bass     MSRI │▏bass line                      ▏       ▏       ▏       ▏
 5  ▌ Vocal    MSRI │▏       ▏       ▏       ▏       ▏       ▏       ▏       ▏
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
▌ Mixer  5 strips, 2 buses, 1 VCA                               Bass volume 0.0
 ╭─ Row  volume  0.0 ───────────╮╮                                ┃
 │                              │  Bass      Vocal     Pad     ›  ┃ Master
 │ Clip  bass line              │  vca Rhy…                       ┃
 │   1.1.00 to 5.1.00, 16 beats │  2 ↗1      ↗1        1          ┃
 │   16 notes, lane Notes       │                                 ┃
 │ K again: all of it           │  ││  │     ││  │     ││  │      ┃ ││  │
 ╰──────────────────────────────╯  ││ ━━━    ││ ━━━    ││ ━━━     ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf   ┃     -inf
          0.0       0.0       0.0 ▌     0.0       0.0       0.0   ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───    ┃ ───┃───
     M S       M S R I   M S R I   M S R I   M S R I   M S R I    ┃ master
 NORMAL·mixer  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 j row · + up · - down · ] pan · l strip · gc mute · ? keys         :help mixer
```

### 1.3 The problems

| Id | Problem | Evidence |
| --- | --- | --- |
| G1 | No view shows the routes of the song as one picture. The mixer shows a count of sends (`↗1`) and the bus shows `←2`, but not which part sends to which bus. The arrange view shows `→ Dr…` only at 120 columns. | Screens 1.1 and 1.2, and the arrange view at 120 by 40 |
| G2 | The side-chain shows in the device panel (`keys Kick`, `↯`) and nowhere else. The text of the part graph has no `key=@"Kick"` on the Compressor, so an export from that text loses the side-chain. | Screens 1.3 and 1.4. `paw.api.part_graph_text` prints `compressor #13` |
| G3 | The refusal of a loop names ids: `routing part 28 into part 11 would make a loop`. | `paw.api.wire_add({node = 28}, {node = 11})` on the song |
| G4 | A send node has no name (`name = ""`), and `paw.inspect` prints its id as `4.5035996274156e+15`. | `paw.graph.of(Bass)` on the song |
| G5 | The mixer gets its columns from `paw.groups.rows()`, one column for each head. A second strip of a part (`:lane.strip`) has no column. | ADR 0086, `runtime/lua/paw/views/mixer.tl` |
| G6 | The text is the only way to edit a wire by hand. It shows ids (`#11`, `#s1`), not where the wire goes on the screen. | Screen 1.4 |

## 2. The goal and the limits

- One view, written once in Teal, draws the part graph of one part and
  the project graph of the song. The terminal and the window get the
  same scene.
- The terminal is the main frontend. Each picture works in cells first.
  Kitty graphics draw curves where the terminal shows pictures.
- The view reads only `paw.graph` and the public objects of paw. It
  reads no private type of the kernel.
- The mixer stays as it is on the screen. Only the source of its columns
  changes: the project graph with the filter `mix`.
- A key stays well under 100 ms on 200 parts. A motion and a value change
  do no layout.
- The window is paused. This note gives its scene roles, and GV builds
  no window code.

## 3. The view

The view `graph` has two scopes.

- **The project graph** shows one node for each head, each send and the
  master. A folded group is one node. The lanes, the `io` nodes, the
  producers and the converters show with the filter `all`.
- **The part graph** shows one part: its lanes, its nodes, the inserts
  of each strip as rows of a card, the ports, and the ends in other parts
  as outside ends (`@Kick`, `@Master`). At 120 columns and wider, a pane
  at the right shows the text of the part graph, and a mark shows the
  line of the node or the wire under the cursor.

`<Space>mg` opens the project graph with the cursor on the head of the
part under the cursor. `:graph` opens the project graph, and
`:graph Bass` opens the part graph of Bass. `zn` on a node goes into the
part graph of its part, and `zw` returns to the project graph, as in
the devices view. The view takes the area of the windows, as a
buffer of `:e` does. `<Space>mg` again, or `:q`, closes it.

The cursor is on a node or on a wire. `]w` and `[w` put the cursor on the
next and the previous wire of the node. `h` and `l` on a wire go to its
two ends.

## 4. The golden screens after GV

The cursor is on Bass in each screen, except where the caption says
another place. The cells cannot show the colors. The cursor is in
reverse video. A default wire is dim, and a wire that a file keeps is
bright.

### 4.1 The part graph of Bass

Screen 4.1, designed: `:graph Bass` at 80 by 24. The two lanes join the
main input of the strip. The side-chain from Kick goes into the key port
of the Compressor. The VCA Rhythm goes into the gain of the fader. The
output and the send leave from the `out` port after the fader.

```text
▌ Graph  Bass  strip #11, 2 lanes, 2 inserts, 1 send           Bass gain 0.0 dB
  Bass › strip #11  ↯ key from Kick  ◆ Rhythm  → Master
  in                  strip                          sends            out

  ♩ Notes ──────┐     ╭─ Bass ────── strip #11 ╮
                ├────▶┤ Synth              #12 │
  ∿ Audio ──────┘  ┌┄▶┤ Compressor ↯       #13 │
                   ┆┌▶┤ fader 0.0 dB   pan C   ├──┬─────────────────▶ @Master
                   ┆┆ ╰────────────────────────╯  │                   default
  @Kick ┄┄┄ key ┄┄┄┘┆                             └─▶ ◇ s1  -9.0 dB ─▶ @Reverb
                    ┆
  @Rhythm ┄┄ gain ┄┄┄┘

  ─ audio and notes   ┄ key and control   ◇ send   ▶ port








 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 l follow · ]w wire · + gain · \w wire · zw project · ? keys   :help graph-view
```

Screen 4.2, designed: the same at 120 by 40, with the text pane. The pane
shows the text of `paw.graph.export`. The mark `▸` is on the line of the
strip, because the cursor is on the strip.

```text
▌ Graph  Bass  strip #11, 2 lanes, 2 inserts, 1 send                                                   Bass gain 0.0 dB
  Bass › strip #11  ↯ key from Kick  ◆ Rhythm  → Master
  in                  strip                          sends            out        │ text  :w in paw://part/Bass/devices
                                                                                 │
  ♩ Notes ──────┐     ╭─ Bass ────── strip #11 ╮                                 │ chain 2 "Bass"
                ├────▶┤ Synth              #12 │                                 │▸strip #11
  ∿ Audio ──────┘  ┌┄▶┤ Compressor ↯       #13 │                                 │   synth #12
                   ┆┌▶┤ fader 0.0 dB   pan C   ├──┬─────────────────▶ @Master    │   compressor #13 key=@"Kick"
                   ┆┆ ╰────────────────────────╯  │                   default    │ send #s1 level=-9dB
  @Kick ┄┄┄ key ┄┄┄┘┆                             └─▶ ◇ s1  -9.0 dB ─▶ @Reverb   │ "Notes" -> #11
                    ┆                                                            │ "Audio" -> #11
  @Rhythm ┄┄ gain ┄┄┄┘                                                           │ #11 -> #s1
                                                                                 │ @"Rhythm" -> #11.gain
  ─ audio and notes   ┄ key and control   ◇ send   ▶ port                        │ #s1 -> @"Reverb"
                                                                                 │ #11 -> @"Master"         default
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
                                                                                 │
                                                                                 │
                                                                                 │
                                                                                 │
                                                                                 │


 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                                                        ● untitled
 l follow · ]w wire · + gain · \w wire · \t text · zw project · ? keys                                 :help graph-view
```

A send before the fader leaves from the last insert row, at the `pre`
port, and its label says `pre`. A strip with a folded split shows the
split as one row with `▸`, as the devices view does.

### 4.2 The project graph

Screen 4.3, designed: `<Space>mg` at 80 by 24. Kick and Snare join in the
bus Drums. The sends of Bass and Vocal ride on their wires to Reverb.
Drums, Bass, Reverb, Vocal and Pad join in the master. The dotted line at
the left is the side-chain from Kick into Bass. The VCA is in a band
under the graph, and `◆` on a node says that a VCA moves its gain.

```text
▌ Graph  project  5 strips, 2 buses, 1 VCA                     Bass gain 0.0 dB
  Bass › strip #11  ↯ key from Kick  ◆ Rhythm  → Master
  strips                         buses                        master

╭┄▌Kick     ◆   0.0 ──┐
┆                     ├────────▶ ▌Drums   bus  0.0 ──┐
┆ ▌Snare    ◆   0.0 ──┘                              │
┆                                                    │
╰▶▌Bass     ◆   0.0 ──┬──────────────────────────────┤
                      └─◇-9.0─┬▶ ▌Reverb  bus  0.0 ──┼──────▶ ▌Master       0.0
  ▌Vocal        0.0 ──┬───────│──────────────────────┤
                      └─◇-12.0┘                      │
  ▌Pad          0.0 ─────────────────────────────────┘

  VCAs ─────────────────────────────────────────────────────────────────────
  ◆ Rhythm   vca  0.0   moves Kick, Snare, Bass

  ─ audio   ┄ key   ◇ send   ◆ VCA   ▶ port   a default wire is dim




 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 l follow · j next · + gain · \w wire · K describe · ? keys    :help graph-view
```

Screen 4.4, designed: the same at 120 by 40. The cards show the number of
devices and the gain in dB.

```text
▌ Graph  project  5 strips, 2 buses, 1 VCA                                                             Bass gain 0.0 dB
  Bass › strip #11  ↯ key from Kick  ◆ Rhythm  → Master   inserts Synth, Compressor
  strips                                          buses                                          master

╭┄▌Kick    1 dev  ◆  0.0 dB ───┐
┆                              ├────────────────▶ ▌Drums   bus        0.0 dB ──┐
┆ ▌Snare   1 dev  ◆  0.0 dB ───┘                                               │
┆                                                                              │
╰▶▌Bass    2 dev  ◆  0.0 dB ───┬───────────────────────────────────────────────┤
                               │                                               │
                               └─◇ -9.0 dB ─┬───▶ ▌Reverb  bus 1 dev  0.0 dB ──┼───────────────▶ ▌Master          0.0 dB
  ▌Vocal             0.0 dB ───┬───────────│───────────────────────────────────┤
                               └─◇-12.0 dB ─┘                                  │
                                                                               │
  ▌Pad     1 dev     0.0 dB ───────────────────────────────────────────────────┘


  VCAs ──────────────────────────────────────────────────────────────────────────────────────────────────────────────
  ◆ Rhythm   vca   0.0 dB   moves Kick, Snare, Bass

  ─ audio   ┄ key   ◇ send   ◆ VCA   ▶ port   a default wire is dim, a wire that a file keeps is bright

















 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                                                        ● untitled
 l follow · j next · + gain · ] pan · \w wire · \s send · \a filter · za fold · K describe · ? keys    :help graph-view
```

Screen 4.5, designed: `za` on Drums at 80 by 24. The group is one node
with `▸`, and the side-chain from Kick now leaves from Drums. `K` on the
dotted line says `key from Kick, inside Drums`. The fold state is the
fold state of the arrange view and of the mixer (ADR 0086).

```text
▌ Graph  project  5 strips, 2 buses, 1 VCA                     Bass gain 0.0 dB
  Bass › strip #11  ↯ key from Kick  ◆ Rhythm  → Master
  strips                         buses                        master

╭┄▌▸Drums  bus  0.0 ─────────────────────────────────┐
┆                                                    │
╰▶▌Bass     ◆   0.0 ──┬──────────────────────────────┤
                      └─◇-9.0─┬▶ ▌Reverb  bus  0.0 ──┼──────▶ ▌Master       0.0
  ▌Vocal        0.0 ──┬───────│──────────────────────┤
                      └─◇-12.0┘                      │
  ▌Pad          0.0 ─────────────────────────────────┘

  VCAs ─────────────────────────────────────────────────────────────────────
  ◆ Rhythm   vca  0.0   moves Kick, Snare, Bass

  ─ audio   ┄ key   ◇ send   ◆ VCA   ▶ port   a default wire is dim






 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 l follow · j next · + gain · \w wire · K describe · ? keys    :help graph-view
```

### 4.3 The mixer as a filter of the graph

The mixer keeps its screens. Screens 1.1 and 1.2 are also the screens
after GV, and the golden screens of `tests/mix_graph.lua` stay equal.
The change is the source of the columns:

1. The mixer asks `paw.graph.project({ filter = "mix" })`.
2. Each strip, bus and master node is a column, in the order of the parts
   on the screen. A send node is a row of the column of the node that
   feeds it. A VCA node is a column in the VCA part.
3. A part with a second strip (`:lane.strip`) gets a second column after
   the column of its head. Today that strip has no column (G5).

`\g` in the mixer opens the graph view with the cursor on the node of the
column. `\m` in the graph view opens the mixer on the column of the node
under the cursor.

### 4.4 A refused wire

Screen 4.6, designed: `\w` on Reverb, then `k` to Bass, at 80 by 24. The
view is in the wire mode. Each node that refuses the wire shows `×`, and
the second row says why for the node under the cursor. Bass and Vocal
feed Reverb through their sends, so a wire from Reverb into them makes a
loop. `Enter` on Bass gives the message on the last row. Nothing
changes, and the view stays in the wire mode.

```text
▌ Graph  project  WIRE from Reverb out                Enter joins · Esc cancels
  to Bass: × makes a loop, Bass feeds Reverb through its send s1
  strips                         buses                        master

╭┄▌Kick     ◆   0.0 ──┐
┆                     ├────────▶ ▌Drums   bus  0.0 ──┐
┆ ▌Snare    ◆   0.0 ──┘                              │
┆                                                    │
╰▶▌Bass     ×   0.0 ──┬──────────────────────────────┤
                      └─◇-9.0─┬▶ ▌Reverb  bus  0.0 ──┼──────▶ ▌Master       0.0
  ▌Vocal    ×   0.0 ──┬───────│──────────────────────┤
                      └─◇-12.0┘                      │
  ▌Pad          0.0 ─────────────────────────────────┘

  VCAs ─────────────────────────────────────────────────────────────────────
  ◆ Rhythm   vca  0.0   moves Kick, Snare, Bass

  ─ audio   ┄ key   ◇ send   ◆ VCA   ▶ port   a default wire is dim




 WIRE·graph  ■ 1.1.00 │ 120 bpm 4/4                                  ● untitled
Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed
```

The other refusals:

| The wire | The message |
| --- | --- |
| `\w` on Rhythm, a VCA | `Rhythm is a VCA, and a VCA plays no sound: it has no output` (the message of today) |
| `\w` from Kick into Drums, its group | `Kick plays into Drums already: Drums is its group` |
| `\w` from Bass into Rhythm, a VCA | `Rhythm is a VCA: a VCA takes no sound. \c shows its control wires` |
| `\k` from Pad into Kick, a part with no device that listens | `Kick has no device with a key input: a compressor or a gate listens` |
| A wire whose types differ, with no converter (after bundle TY) | the message of ADR 0028, which names the property that is not there |

### 4.5 `K` on a node and on a wire

Screen 4.7, designed: `K` on Bass at 80 by 24.

```text
▌ Graph  project  5 strips, 2 buses, 1 VCA                     Bass gain 0.0 dB
  Bass › strip #11  ↯ key from Kick  ◆ Rhythm  → Master
  strips                         buses                        master

╭┄▌Kick     ◆   0.0 ──┐
┆                     ├────────▶ ▌Drums   bus  0.0 ──┐
┆ ▌Snare    ◆   0.0 ──┘                              │
┆                                                    │
╰▶▌Bass     ◆   0.0 ──┬──────────────────────────────┤
    ╭─ Bass · strip #11 ──────────────────────────────╮─────▶ ▌Master       0.0
  ▌V│ Role     strip, the head of Bass                │
    │ Fed by   lanes Notes and Audio                  │
  ▌P│ Inserts  Synth, Compressor (key Kick)           │
    │ Out      Master, the default: no wire kept      │
  VC│ Sends    s1  -9.0 dB after the fader, to Reverb │─────────────────────
  ◆ │ VCA      Rhythm, 0.0 dB on the gain             │
    │ Keys     + - gain · [ ] pan · Enter inserts     │
  ─ │          \w wire · \s send · zn its part graph  │ wire is dim

    ╰─────────────────────────────────────────────────╯


 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 l follow · j next · + gain · \w wire · K describe · ? keys    :help graph-view
```

Screen 4.8, designed: `]w` on Bass two times, then `K`, at 80 by 24. The
cursor is on the wire from the send s1 into Reverb. The line `Kept in`
tells the user which file keeps the wire (ADR 0054).

```text
▌ Graph  project  5 strips, 2 buses, 1 VCA                     s1 level -9.0 dB
  wire  Bass s1 → Reverb
  strips                         buses                        master

╭┄▌Kick     ◆   0.0 ──┐
┆                     ├────────▶ ▌Drums   bus  0.0 ──┐
┆ ▌Snare    ◆   0.0 ──┘                              │
┆                                                    │
╰▶▌Bass     ◆   0.0 ──┬──────────────────────────────┤
                      └─◇-9.0─┬▶ ▌Reverb  bus  0.0 ──┼──────▶ ▌Master       0.0
  ▌Vocal        0.0 ──┬───────│──────────────────────┤
    ╭─ wire · Bass s1 → Reverb ───────────────────────────╮
  ▌P│ From     Bass, send s1, -9.0 dB after the fader     │
    │ To       Reverb, bus #28, port in                   │
  VC│ Carries  audio, 2 channels, live                    │─────────────────
  ◆ │ Kept in  the file of Reverb, the part of its end    │
    │ Text     @"Bass#s1" -> #28                          │
  ─ │ Keys     dd remove · + - level · ~ before the fader │e is dim

    ╰─────────────────────────────────────────────────────╯


 NORMAL·graph  ■ 1.1.00 │ 120 bpm 4/4                                ● untitled
 l follow · j next · + gain · \w wire · K describe · ? keys    :help graph-view
```

## 5. Kitty graphics and the cells

The cells draw each part of the graph. Kitty graphics add pixels where
the terminal shows pictures (`buf:strip`, `docs/reference/pictures.md`).

| Part | In pixels (a strip) | In cells (the fallback, and the text over the strip) |
| --- | --- | --- |
| A wire | A cubic curve from the center of its port to the center of the next port, 2 pixels wide. A default wire has half the opacity. | The lines `─ │ ┐ ┘ ├ ┤ ┬ ┼` and `▶` |
| A key wire and a control wire | A dashed curve | `┄ ┆` |
| A port | A circle of 5 pixels on the edge of the card | `▶` and `┤` |
| The wire under the cursor | The curve at 3 pixels in the color of the cursor | Its label in reverse video |
| A card, its name and its value | Cells | Cells |
| A send label (`◇ -9.0`) | Cells | Cells |
| The meter of a node | Cells (`▁` to `█`), as in the device panel | Cells |

- One strip covers the area of the graph, with `under = true`. The cells
  of the cards and the labels stay over the picture. Where the picture
  draws, the cells of the wires are blank.
- The strip cuts its picture at each channel between two columns
  (`g:cut`). A vertical scroll then sends only the new pieces.
- With no pictures (`paw.opt.graphics` off, tmux, `paw attach` from such
  a terminal), `buf:strip` gives false, and the view draws the wires in
  cells.

## 6. The keys

The keys obey the key rule (`docs/reference/key-rule.md`).

### 6.1 Motions

| Keys | Effect |
| --- | --- |
| `h` `l` | Go along the signal: `l` to the node that the cursor node feeds, and `h` to a node that feeds it. When there are more than one, go to the nearest row. On a wire, go to its start and to its end. |
| `j` `k` | Go to the next and the previous node in the column. |
| `w` `b` | Go to the next and the previous node in the order that a person reads: column by column, from the top. |
| `e` | Go to the last node of the path from the cursor, before the master. |
| `0` `^` `$` | Go to the first column, to the start of the path to the cursor, and to the master. |
| `gg` `G` | Go to the first node and to the master. |
| `Ctrl-d` `Ctrl-u` | Go four nodes down and up in the column. |
| `]w` `[w` | Put the cursor on the next and the previous wire of the node. |
| `/` `n` `N` | Find a node by its name. |
| `za` `zo` `zc` `zR` `zM` | Fold and open groups, as in the arrange view. |
| `zn` `zw` | Go into the part graph of the node, and back to the project graph. |

### 6.2 Values and actions

| Keys | Effect |
| --- | --- |
| `+` `-` `Ctrl-a` `Ctrl-x` | The main value: the gain of a strip, a bus, the master or a VCA, and the level of a send. On a wire from a send, the level of the send. A count gives the steps in dB. |
| `]` `[` | The second value: the pan of a strip, a bus or the master. A send and a VCA have no pan, and the view says so. |
| `~` | On a send or its wire: take the sound before the fader, or after it. |
| `s` `M` `r` | Solo, mute and arm, as on a part row of the arrange view. |
| `gc{motion}` `gcc` | Mute nodes, as an operator. |
| `d{motion}` `dd` `x` | On a wire: remove it. On a send: remove the send and its wires. On a head: refused, with a message. |
| `v` `V` | Select nodes. `\w` then wires each selected node. |
| `Enter` | On a strip, a bus or the master: open its inserts in the device panel. On an outside end (`@Reverb`): go to the part graph of that part. |
| `K` | Describe the node or the wire. |
| `gK` | Give the diagnostics of the part graph: the lines that name no part (ADR 0084). |
| `Esc` | Cancel the wire mode, a count or a selection. |
| `u` `Ctrl-r` | Undo and redo, as in each view. |

### 6.3 The keys of the view, on `<localleader>`

| Keys | Effect |
| --- | --- |
| `\w` | Start a wire from the main output of the node. Move with any motion or `/`, then `Enter` joins the wire. A node that refuses shows `×`. |
| `\s` | Start a send from the node, the same way. `Enter` adds the send node and its wire. |
| `\k` | Start a side-chain from the node. `Enter` on a part asks which device of that part listens. |
| `\a` | Show all nodes (lanes, `io`, producers, converters), or only the mix. |
| `\c` | Show the control wires of the VCAs as lines, or as `◆` only. |
| `\t` | Show or hide the text pane of the part graph. |
| `\m` | Open the mixer on the column of the node. |

`<Space>mg` is a new key of the domain `m`, the mix. No mapping uses it
today. The mixer gets `\g`.

### 6.4 The commands

| Command | Effect |
| --- | --- |
| `:graph [part]` | Open the project graph, or the part graph of the part. |
| `:graph.connect {from} {to}` | Join two ends. An end is a path of the chain language (`@"Bass"`, `@"Bass#s1"`) or the name of a part. |
| `:graph.disconnect {from} {to}` | Remove a wire. |
| `:graph.export [part] [file]` | Write the text of the part graph into a file. With no file, open it in a buffer. |
| `:graph.import [part] {file}` | Apply the text of a file to the part graph, as `:w` does in `paw://part/<name>/devices`. |

### 6.5 The key rule, checked

- `h j k l w b e 0 ^ $ gg G` only move. In the wire mode they move the
  end of the wire, and they change nothing until `Enter`.
- `+ -` and `Ctrl-a` `Ctrl-x` change the main value: a gain or a level.
  `] [` change the second value: the pan.
- `K` describes and changes nothing. `Esc` cancels and never closes the
  view.
- `s M r gc` keep their meaning of each view.
- The keys of this view only are on `<localleader>`. `<Space>mg` opens
  the view from each view, as `<Space>mm` opens the mixer.

## 7. The layout in a terminal

The layout is a function of the graph, the filter, the folds and the
width. It does not read values, so a change of a gain or a level does no
layout. One module, `paw.graph_layout`, makes it. It knows no project
and no screen, so a test can lay out any graph, as `devices_layout.tl`
does.

### 7.1 The steps

1. **Contract.** A folded group becomes one node, and the wires of its
   members end at that node. A send rides on its wire: it takes no
   column, and its label sits in the channel after the node that feeds
   it. A VCA goes to the band under the graph, and its control wires
   become `◆` on their targets. A key wire goes to the left margin.
2. **Columns by depth.** A node with no audio input in the view has
   column 0. Each other node has column 1 plus the largest column of
   the nodes that feed it. The master, and each node with no output in
   the view, takes the last column. In the part graph, the lanes and the
   outside ends that come in are column 0, and the outside ends that go
   out are the last column.
3. **Rows of column 0.** The nodes of column 0 come in the order of the
   parts on the screen (`paw.groups.rows()`). Each node takes one row,
   and one free row follows it for the branches of its sends.
4. **Rows of the other columns.** A node takes the median row of the
   nodes that feed it. If that row is not free, it takes the nearest free
   row, down first. A row is not free in a column when a long wire
   passes there.
5. **Wires.** A wire goes right on the row of its start. In the channel
   before the column of its end, it goes up or down on a vertical track,
   then right into its end. The wires into one end share one track, and
   they join at `┐ ├ ┤ ┼ ┘`. The tracks of a channel come from the
   left-edge method on the intervals of their rows, so two verticals
   never overlap. The width of a channel is 3 cells plus its tracks.
6. **Long wires.** A wire that passes a column stays on the row of its
   start. Step 4 keeps that row free in the columns that it passes.
7. **Crossings.** Where a vertical crosses the horizontal of another
   wire, the vertical stays and the horizontal stops for one cell. Only a
   join has a joint glyph.
8. **Width.** When the columns do not fit, the view shows the columns
   around the cursor, with `‹` and `›` at the edges, as the mixer does.
   At 80 columns the names stop at 8 cells with `…`.

### 7.2 Why the routes have no feedback

The kernel refuses a wire that makes a loop (ADR 0053 gives each slot a
place in a topological order). So the audio wires make a graph with no
cycle, step 2 always ends, and each audio wire goes from left to right. A
key wire and a control wire can go up, down or to the left. They do not
set a column, and they go in the left margin and in the band.

### 7.3 The same order as the arrange view

The rows of column 0 follow the screen order, and each other row comes
from the rows that feed it. So the graph changes only where the user
changed it. An edit of a gain moves nothing, and a new wire moves only
the nodes that it feeds.

## 8. Speed

The budget: a key stays well under 100 ms on 200 parts (rule 7). The
targets of the bench row are 15 ms for a motion and 60 ms for an edit,
the budgets of `bench/roll.lua`.

- `paw.api.graph_project()` gives a `revision` that changes only when a
  node or a wire comes or goes. The layout is kept by the revision, the
  filter, the folds and the width. A motion and a change of a value use
  the kept layout.
- The kernel builds the project graph from the pieces that `compose`
  keeps (ADR 0053). A call reads no part that did not change.
- Each card keeps its cells by a key of what it shows (`buf:keep`, as
  the columns of the mixer do). A `+` draws one card again.
- The view draws only the rows of its window. A song of 200 parts has
  about 400 rows, and a window of 20 rows draws 20.
- The motions read a table of neighbors that the layout makes: each
  motion costs the number of wires of one node.
- `\w` finds once the set of nodes that reach the start. A wire into that
  set makes a loop, so each `×` costs nothing more.
- The layout is linear in the nodes and the wires, plus a sort of the
  tracks of each channel. On 200 parts it is a few ms. The bench row
  gives the real number.

The bench row: `bench/graph.lua 200`, through `tests/tools/run.sh`. The
song has 200 parts with groups, sends, VCAs and side-chains. The row
gives the median and the spread over 25 runs for these keys: `<Space>mg`, `j`,
`l`, `+`, `\w` then `G` then `Enter`, `u`, `za`.

## 9. The API

### 9.1 The functions

```teal
paw.graph.of(owner: integer | Part | string): PartGraph
paw.graph.project(opts?: { filter: "mix" | "all" }): ProjectGraph
paw.graph.connect(from: End, to: End, opts?: ConnectOptions): boolean, string
paw.graph.disconnect(from: End, to: End): boolean, string
paw.graph.export(owner: integer | Part | string, path?: string): string
paw.graph.import(owner: integer | Part | string, source: string, opts?: { dry_run: boolean, file: boolean }): GraphApplied
```

- `paw.graph.of` stays as it is, and also takes a Part object or a name.
- `paw.graph.project` gives the composed project graph (part 9.2). The
  filter `mix` keeps the strips, buses, sends, VCAs and the master.
- `paw.graph.connect` joins two ends as one undo step and gives true and
  the message. A refusal gives false and the message, and changes
  nothing. It never raises for a refusal. `opts.send = true` adds a send
  node and its wire, with `opts.level` and `opts.pre`.
- `paw.graph.disconnect` removes a wire as one undo step. A send wire
  removes its send node (ADR 0075). The default output has no wire, and
  `disconnect` of it gives false and says how to choose another part.
- `paw.graph.export` gives the text of the part graph, with the device
  fields that the file keeps (part 9.3). With `path`, it also writes the
  text into the file.
- `paw.graph.import` applies a text, or the file at `source` when
  `opts.file` is true, as `paw.api.part_graph_apply` does. An error gives
  the file and the line: `bass.chain:7: no part or lane "Drumz"; nothing
  changed`.

An `End` is a `WireEnd` of ADR 0055, a path of the chain language
(`'@"Bass#s1"'`), or the name of a part. GV adds one kind of end:
`{ device = id, port = "key" }`, the key input of a device.

### 9.2 The project graph

```teal
record ProjectGraph
  revision: integer
  parts: {integer}
  nodes: {GraphNode}
  wires: {ProjectWire}
  order: {integer}
end

record ProjectWire
  from: WireEnd
  to: WireEnd
  kind: "audio" | "notes" | "control" | "key"
  default: boolean
  kept_in: integer
end
```

- `revision` changes only when a node or a wire comes or goes.
- `parts` is the order of the parts on the screen, with no folds.
- `nodes` holds each node of each part, with its part and its role.
- `wires` holds each wire, also the default outputs (`default = true`)
  and the side-chains of devices (`kind = "key"`). `kept_in` is the part
  whose file keeps the wire.
- `order` is the order of the processor slots of `compose`.

A new kernel function, `paw.api.graph_project()`, gives this record. The
default outputs and the side-chains come from the kernel, so the rule of
the default output stays in one place (ADR 0051).

### 9.3 Export and import

Export writes chain text 2, the form of `paw.api.part_graph_text`. GV adds
to that text the device fields that `devices.chain` keeps (ADR 0077):
`key`, `key_pre`, `bypass` and `offline`. With them, an export and an
import of the same text give back the same graph, with the side-chain
(G2). The state of a plugin and the files of a device stay out of the
export: they stay in the project folder.

### 9.4 Undo and messages

Each change is one undo step and gives one message.

| Action | Message |
| --- | --- |
| `\w` from Bass, `Enter` on Drums | `Bass: output Master to Drums` |
| `\s` from Vocal, `Enter` on Reverb | `Vocal: send s2 to Reverb at -12.0 dB` (the level of `<Space>ts`) |
| `\k` from Kick, `Enter` on Bass, then Compressor | `Bass: Compressor listens to Kick` |
| `dd` on the wire from s1 into Reverb | `Bass: removed send s1 to Reverb` |
| `dd` on a default output | `Bass plays into Master by default: \w chooses another part` (no undo step) |
| `dd` on a head | `Bass is the head of its part: delete the part in the arrange view` (no undo step) |
| `+` on a send | `Bass: send s1 -9.0 dB to -8.0 dB` |
| `~` on a send | `Bass: send s1 takes the sound before the fader` |
| `:graph.export Bass bass.chain` | `wrote bass.chain: the part graph of Bass, 11 lines` |
| `:graph.import Bass bass.chain` | the message of the apply: `Bass: send To Reverb -9 dB to -6 dB` |
| `u` after a wire | `undo: Bass: output Master to Drums` |

The kernel messages name parts, not ids (G3). The loop refusal of
`wire_add` becomes `Reverb into Bass makes a loop: Bass, Reverb, Bass`,
the form of the text apply (mix-as-nodes, part 6.6).

## 10. The scene for the window

The window is paused. The view marks these roles now, so the window can
paint them later with no new view (ADR 0003):

| Role | Props | Hit |
| --- | --- | --- |
| `graph-node` | `id`, `role`, `name`, `gain`, `bind = "meter:<id>"` | `{ kind = "graph-node", id }`: the cursor goes there |
| `graph-port` | `node`, `port`, `side` (`in` or `out`) | `{ kind = "graph-port", node, port }`: a drag from a port to a port runs the function of `\w` |
| `graph-wire` | `points` (the cells of the path), `kind`, `default` | `{ kind = "graph-wire", from, to }` |

The window paints a curve through the points of a wire. Each gesture
calls the same Lua function as its key, so a test of the key also tests
the gesture.

## 11. The contracts that change

ADR 0089 (proposed) gives the decision. The changes:

- New: `paw.api.graph_project()` in the kernel, and the records
  `ProjectGraph` and `ProjectWire` in `runtime/lua/paw/types.tl`.
- New: `paw.graph.project`, `connect`, `disconnect`, `export` and
  `import`. `paw.graph.of` takes a Part object or a name too.
- Changed: `WireEnd` gets `device`, for the key input of a device.
- Changed: the text of `paw.api.part_graph_text` gets the device fields
  `key`, `key_pre`, `bypass` and `offline`.
- Changed: the mixer reads its columns from the project graph. A second
  strip of a part gets a column.
- Changed: the loop refusal of the kernel names parts.
- New: the view `graph`, the key `<Space>mg`, the keys of the view on
  `<localleader>`, `\g` in the mixer, and the commands `:graph`,
  `:graph.connect`, `:graph.disconnect`, `:graph.export` and
  `:graph.import`.
- The window: the roles `graph-node`, `graph-port` and `graph-wire` of
  `paw-scene`. A new role changes no Rust type of `paw-scene`, so the
  build of `paw-gui` does not stop.

## 12. The build

The other criteria of the ticket go in four steps. One agent can do
them in order, or the steps can be four tickets:

1. **The model.** `paw.api.graph_project()`, the records, `paw.graph`
   (`project`, `connect`, `disconnect`, `export`, `import`), the device
   fields in the text, the loop message. Tests: Rust tests of
   `graph_project` (default outputs, side-chains, `revision`), Lua tests
   of each refusal message, a round trip test of export and import with
   a side-chain (criteria 4 and 6).
2. **The layout and the view.** `paw.graph_layout` with tests on small
   graphs (a fold, a long wire, a merge, two sends into one bus), the
   view, its keys, the wire mode, `K`. Tests: golden screens 4.1 to 4.8
   in `tests/graph_view.lua`, real keys with `u`, a test that the view
   requires no module of the kernel API other than `paw.graph`, and the
   key rule test (criteria 2 and 3).
3. **The mixer as a filter.** The mixer reads `paw.graph.project`.
   Tests: the golden screens of `tests/mix_graph.lua` pass unchanged,
   and a new test of a second strip with its own column (criterion 5).
4. **Speed and docs.** `bench/graph.lua` and its row in
   `bench/RESULTS.md` (criterion 7). A reference page
   `docs/reference/graph-view.md`, the how-to to route a part, the keys
   pages (criterion 8).

## 13. Decisions (2026-11-30, as recommended)

| No. | Question | Decision |
| --- | --- | --- |
| 1 | Does the graph view take the whole area of the windows, or the lower half as the mixer does? | The whole area. A graph needs the rows, and the arrange view above it shows nothing of the routes. |
| 2 | Is a send a label on its wire (screens 4.3 and 4.4), or a node in a column of its own? | A label on its wire. It saves a column at 80 cells, and the cursor still stops on it. |
| 3 | Do the control wires of a VCA show as `◆` and a band, with lines only after `\c`? | Yes. Lines from a VCA to each member cross the whole graph. |
| 4 | Does the project graph hide the lanes until `\a`? | Yes. A song of 200 parts has more than 200 lanes. The part graph shows them. |
| 5 | Does the part graph show its text in a pane at 120 columns and wider? | Yes. It shows the user the text that export writes, and the line of each wire. |
| 6 | Does a second strip of a part (`:lane.strip`) get its own column in the mixer? | Yes. The mixer is then a true filter of the graph. No golden screen of today has such a strip. |
| 7 | Does the export text get the device fields `key`, `key_pre`, `bypass` and `offline`? | Yes. Without them an export loses the side-chain (G2). |
| 8 | Is a new wire made in a mode (`\w`, a motion, `Enter`), or with an operator (`gw{motion}`)? | A mode. The end can be anywhere in the graph, `/` finds it, and the mode marks each end that refuses. |
| 9 | Does the kernel name parts in its refusal of a loop, for each caller? | Yes. The message then helps in each view and in scripts (G3). |
