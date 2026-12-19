# Note entry by keys at scale

Superseded by architecture/decisions 0239, 0240, 0241 (accepted 2026-12-19). The owner accepted each recommendation of the questions for the owner.


Status: design, for the owner. No product code. Internal text
(ASD-STE100). Date: 2026-12-19. Base: main at f5d42e99.

Ticket: TASK-952. Proposed ADRs: 0239, 0240 and 0241.

Input: the symphonic review and the score that the reviewer wrote in
Lua. From the review: its sessions 4, 5 and 12, its table of the
grammar, and bugs [B10] and [B15]. The score is `arr.lua` (176 lines)
and `song.lua` (455 lines). The reviewer typed one bar of bass by
keys in 30 minutes. Then the reviewer wrote all 10 710 notes of the
song with Lua in about eight hours.

## Summary

paw has most parts of fast entry, but each part stops short:

- The pencil draws one note for each key, and its note value does not
  stay.
- Step input takes pitches only from a MIDI controller.
- Entry by note name is only in the notation extension, with another
  language for note values.
- The harmony reads chords from notes, but the user cannot write a
  chord chart.
- A snippet writes at one cursor in one clip. Nothing writes a texture
  over bars and parts.
- `.` does not repeat a change that a popover makes.

The design has three main decisions:

1. **Step input by name (ADR 0239).** In the STEP variant of the
   pencil, `c` to `b` enter notes by name, in the key, near the note
   before. Capitals stack a chord. Digits are counts. `=8` sets the
   note value until the user changes it. A bar of eighths is about ten
   keys. No MIDI controller is necessary.
2. **Written chords and `:fill` (ADR 0240).** The song keeps a chord
   chart that the user writes (`:1,8chords Dm Bb Gm A`). `:fill`
   writes a rhythm pattern of those chords over a range of bars and
   parts. Each part gets a voice in its own range, and each voice
   moves as little as it can. One line is one undo step, and `:adjust`
   changes it.
3. **`.` repeats every change (ADR 0241).** A key that opens a prompt
   makes the result of the prompt the change of `.`. `.` never repeats
   an older change in silence.

## 1. Findings and causes

A probe test on main typed the real keys with `T.input`. It used an
empty clip of four beats at the grid 1/16. The worktree did not keep
the probe. The results are in the table.

| Fault | Cause | Confirmed or guess | Fix |
| --- | --- | --- | --- |
| S4: one bar of bass by keys took 30 minutes | The pencil draws one note at the cursor for each key and moves by grid lines. Step input takes pitches only from MIDI (`runtime/lua/paw/roll_draw.tl:2306`, `runtime/lua/paw/step.tl:1`). The roll has no entry by name in a row: `r` and a letter changes the pitch of one note (`roll_draw.tl:978`). | Confirmed (code, `docs/reference/piano-roll.md:464`) | Letters in STEP (2.1) |
| S4: `rb` in D minor gives B, not B flat | `M.name` takes the nearest pitch by semitones, six up or down, and does not read the key (`roll_draw.tl:978`). The notation extension uses the key and a rule of a fourth (`extensions/notation/lua/notation/operators.lua:869`). | Confirmed (code) | One rule, `paw.music.nearest` (2.1) |
| S4: two languages for note values | The pencil takes `=8` (LilyPond, `roll_draw.tl:1911`). Notation takes the digits `2` to `7` (MuseScore, `extensions/notation/doc/reference.md:283`). | Confirmed (code, docs) | One language: `=` values, digits are counts (2.1, owner question Q1) |
| S4: `i =8 <CR>` draws the next notes at the grid, 1/32 | `set_length` sets the length of the pen only, outside step input (`roll_draw.tl:1930`). `M.next` makes the next note with `fresh` (`roll_draw.tl:386`), as long as `roll():step_length()`, which is the grid when no length is set (`runtime/lua/paw/views/pianoroll.tl:2747`). | Confirmed: `i=8<CR><CR><Esc>` gave `60@0+0.5 60@0.5+0.25 60@0.75+0.25` | `=` sets the note value of the roll (2.2) |
| S4: `7.` in insert mode gave one note | After `=`, each digit and `.` go into the value until another key comes (`M.length_key`, `roll_draw.tl:1954`, and `M.digit`, `roll_draw.tl:1978`). `=87.` is not a value, so `length_of` gives nil and nothing says so. | Confirmed: `i=87.<Esc>` gave one note, `i7.<Esc>` gave eight | The value ends where it is complete, and a value that is not complete gives a message (2.2) |
| [B10]: `.` after `\a` removed a note | `\a` opens a popover and has `repeatable = false` (`extensions/articulations/lua/articulations/commands.lua:783`). The choice runs in `on_choose` (`commands.lua:492`), outside a command of the keymap, so `finish_command` keeps no change (`runtime/lua/paw/keymap.tl:1958`). `.` repeated the `<CR>` before it, which adds or removes a note. | Confirmed (code path, and the journal: `u` said `undid Add or remove a note`) | A prompt finishes the change of its key (2.5) |
| `.` after another popover or picker | The same cause for `<C-s>` and its snippet (`runtime/lua/paw/defaults/keys.tl:2582`) and the other keys with `repeatable = false` that change the project through a prompt (`keys.tl:2571`, `keys.tl:2591`). | Confirmed (code) | The same fix (2.5) |
| `.` gives no message | `M.repeat_last` replays keys and gives no message of its own (`keymap.tl:2543`). | Confirmed (code) | The message of the repeated change (2.5) |
| S4: no chord chart in an empty song | The song keeps marks, regions and key changes, and no chords (`crates/paw-model/src/model/marks.rs:160`). `paw.harmony` reads chords only from notes and providers (`runtime/lua/paw/harmony.tl:765`). | Confirmed (code, `docs/reference/harmony.md`) | Written chords (2.3) |
| S4, S12: no way to write a texture over bars and parts | A snippet writes at one cursor in one clip (`docs/reference/snippets.md`). `:3snippet` repeats in that clip. No command takes a range of parts. | Confirmed (code, docs) | `:fill` (2.4) |
| [B15]: `voice.voice` gives nil for a triad in A3 to A4 | `M.voice` gives nil when no candidate fits the range, with no reason (`runtime/lua/paw/harmony/voice.tl:177`). The reviewer wrote a fallback that folds the tones into one octave. | Confirmed (code, its doc comment) | A voicing and a list of its compromises in each case (2.4) |
| A bass clip opens at C4 | An empty clip puts the cursor at pitch 60 (`pianoroll.tl:572`, `pianoroll.tl:628`). | Confirmed (code) | The middle of the range of the part (2.1) |

Other designs of the same wave have the next findings (see part 7):

- `/d2` finds notes and not a row of pitch.
- `12<C-x>` on a part changes its volume.
- `<CR>` removes a note with no message.

No ticket of the wave has bug [B14]: `:clip.resize 16` makes five
beats. Its `by` counts grid lines, not beats
(`runtime/lua/paw/defaults/clips.tl:724`).

## 2. The design

### 2.1 Step input by name (ADR 0239)

#### What the user sees

`I` in normal mode starts the pencil in the STEP variant, as today. The
pill says `STEP`. With no MIDI input, step input starts all the same,
and the message line says:

```text
step input: type c d e f g a b, or play a MIDI key. Esc writes the notes
```

The keys in STEP:

| Keys | Effect |
| --- | --- |
| `c` `d` `e` `f` `g` `a` `b` | Enter a note of that name at the caret, one note value long. The caret goes to its end. |
| `C` `D` `E` `F` `G` `A` `B` | Add a note of that name to the last note or chord, above its top note. |
| `<A-2>` to `<A-8>` | Add the second to the octave above the top note, in the key. |
| `+` `#`, `-` | The last note a semitone up, down. |
| `K` `'`, `J` `,` | The last note an octave up, down. |
| `=` and a value | The note value from now on: `=8`, `=8.`, `=8t`, `=16`. |
| a count, then a key | The key that many times: `4d`, `3<Space>`, `7.`. |
| `<Space>` | A rest of one note value. |
| `.` | The last note or chord again. |
| `<CR>` | Keep the pen, and take up the note of the clip that starts at its end, as today. |
| `x`, `<BS>`, `<C-u>` | Erase the pen, take back the last entry, take back all, as today. |
| `}` `{` | The last notes louder, softer. |
| `<A-c>`, `<A-C>` | A chord from the list, a strummed chord (in the other variants `c`, `C`). |
| `<A-e>` | A controller point (in the other variants `e`). |
| `<A-a>` | An articulation, from the articulations extension (in the other variants `a`). |
| `I` | Step input off. The pencil stays. |
| `<Esc>` | Write all notes as one undo step. |

The rule for a name:

1. The letter gives the pitch of that name in the key at the caret. In
   D minor, `b` is B flat. `+` and `-` then change it.
2. The octave is the one where the letter is three letter steps or
   fewer from the letter of the note before. So after D2, `f` is F2
   and `a` is A1. The two ways never tie, because one way is three
   letter steps or fewer and the other is four or more.
3. The first letter of a session counts from the row of the caret.
4. A capital counts up from the top note of the last chord.

A bar of bass in eighths, four D notes, two F notes and two A notes,
from an empty clip of a part named Bass:

```text
keys:  I  =8  4d  2f  2a  <Esc>

▌  bass  Bass  A2  2.1.00                     grid 1/16  len 1/8  vel 100
Dm
        ▼       ▏       ▏       ▏       2       ▏       ▏       ▏
A2      ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ███▏███▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
F2      ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ███▏███▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
D2     •███▏███▏███▏███▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏ ▏
 STEP·pianoroll  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/16
STEP A2 · 0.5 beats (=8) · D minor · vel 100 · from the keys
```

The roll opened the empty clip at F2, the middle of the range of a
part named Bass (E1 to G3, `paw.harmony.range`). The first `d` took
the nearest D, D2. The title of the pencil names the key, because the
key changes what a letter gives. With a MIDI
input, the end of the title is `from Keystation 49 and the keys`.

A chord: `d F A` enters D2 with F2 and A2 above it. `d <A-3> <A-5>`
enters the same chord by intervals. `2.` then enters the chord two more
times.

#### What changes in the code

- `runtime/lua/paw/music.tl`: a new `nearest(letter, from, key)` that
  gives a pitch. It is the one rule of names. It moves the rule out of
  `extensions/notation/lua/notation/operators.lua:869`.
- `runtime/lua/paw/roll_draw.tl`: a new `M.enter_name(letter, chord)`
  and `M.add_interval(n)`. `M.name` (the key `r`) uses
  `music.nearest`. `M.toggle_step` does not ask for an input. The title
  of step input (`roll_draw.tl:2455`) adds the key and the source.
- `runtime/lua/paw/defaults/keys.tl`: a keymap of STEP over the
  pencil's keymap, with the letters, the capitals, `<A-2>` to `<A-8>`,
  `'` `,`, and the Alt keys of the pencil keys that the letters take.
  The keymap of the articulations extension adds `<A-a>` in STEP
  (`extensions/articulations/lua/articulations/roll.lua:253`).
- `runtime/lua/paw/views/pianoroll.tl:572` and `:628`: an empty clip
  opens at the middle of `paw.harmony.range` of its part.
- The notation extension calls `paw.music.nearest` (owner question Q1
  for its keys of note values).

#### Why this design

- **Letters only in STEP.** The approved prototype of the roll modes
  uses `b`, `c` and `e` in INSERT. STEP is the variant for entry
  already, with a caret, a step and one undo step at `Esc`. A user who
  draws with the pencil keeps the keys of ADR 0170.
- **Key and a fourth (LilyPond relative mode, Dorico).** Dorico puts a
  letter at the nearest pitch of that name and uses the key for its
  alteration. LilyPond's relative mode uses the rule of a fourth. Both
  make a line of steps and leaps that needs no octave keys most of the
  time. The nearest semitone of `r` today does not know the key.
- **Digits are counts.** In Vim, in the pencil and in step input from
  MIDI, a digit is a count. MuseScore's digits for values in the
  notation extension are the exception, and it is owner question Q1.
- **Not REAPER's step input.** REAPER takes pitches only from a MIDI
  input and moves by the grid. It is the model of the current STEP with
  a controller, which stays.
- **Not a computer keyboard as a piano.** The design of step input
  removed it (`backlog/docs/designs/step-input.md`, decision 8). A row
  of keys as piano keys needs an octave key for each leap and does not
  know the key. A letter names the note, as a musician says it.

### 2.2 The note value and counts (ADR 0239)

#### What the user sees

- `=` and a value set the note value of the roll in every variant. The
  title shows it (`len 1/8`), and the next notes, rests and inserts use
  it. `i =8 <CR> <CR>` draws three eighths.
- The value after `=` is the longest value at the start of the keys
  that follow. `=8 7.` is an eighth and seven more. `=16` is a
  sixteenth. `=1 2.` is a whole note and two more.
- `=` then a key that starts no value gives this message and changes
  nothing:

  ```text
  = takes a note value: 1 2 4 8 16 32 64 128, then . for a dot or t for a triplet
  ```

- A count before a pencil key repeats it: `4<CR>` draws four notes,
  `3<Space>` rests three values, `7.` draws seven more.

#### What changes in the code

- `roll_draw.tl:1930` `set_length`: set `roll():set_step(beats)` in
  every variant.
- `roll_draw.tl:1954` `M.length_key` and `roll_draw.tl:1978`
  `M.digit`: the value reader keeps the keys only while they can make a
  longer value. At the first key that cannot, it sets the longest value
  and gives the other keys their usual effect.
- `M.next` (`roll_draw.tl:1114`) takes the count for `<CR>`.

#### Why this design

The pencil said `=8` to the user and then drew notes of 1/32. Vim
keeps a count for one key, but a note value is state, as the octave of
LilyPond and the duration of Dorico's popover are. The title shows the
value, so the state is not hidden.

### 2.3 Written chords (ADR 0240)

#### What the user sees

| Command or key | Effect |
| --- | --- |
| `:5,8chords Dm Bb Gm A` | One chord for each bar from bar 5 to bar 8. |
| `:1,8chords Dm Bb` | The symbols repeat: Dm Bb Dm Bb and so on. |
| `:5chords [F C]` | Two chords in bar 5, a half bar each. |
| `:1,8chords i VI iv V` | Numerals of the key at each bar. A key change moves them. |
| `:5,8chords N.C. Bb Gm A` | No chord in bar 5. |
| `:5,8chords` | Writes the chords that paw reads there now. |
| `:5,8chords!` | Removes the written chords of bars 5 to 8. |
| `mc` in the pencil | A chord at the caret, from the list of `c`. |

Messages:

```text
chords: Dm Bb Gm A in bars 5 to 8
chords: 5 chords for 4 bars. Put two chords in one bar with [F C]
chords: "Hm" is not a chord symbol
chords: removed 4 chords in bars 5 to 8
```

The arrange view shows the written chords in a row under the marks,
only when the song has written chords. The chord row of the roll shows
written chords in the normal style and the chords that paw reads from
notes as dim text.

```text
 cur 29.1.00            │▼29      30      31      32      33
                        │▏Chorus 2
                        │ Dm      Bb      Gm      A7
 5 ▌ Violin I      MSRI │▏strings ≡                       ▏
```

#### What changes in the code

- `crates/paw-model/src/model/marks.rs:160`: `Markings` gets `chords`,
  a list of `WrittenChord { beat, length, chord }`, beside
  `key_changes`. The project file, ripple (`move_held`), `d!`, nests
  and the subproject of a range move them as they move key changes.
- `paw.api`: `project_get` and `project_set` read and write
  `chords`, as `key_changes`.
- `runtime/lua/paw/harmony.tl`: a written chord replaces each chord of
  the providers that it overlaps (`M.chords`, `harmony.tl:1028`).
  `M.at`, `M.next` and `M.prev` follow. A chord gets
  `written = true`. A numeral reads the key at its beat with
  `paw.chords.parse` (`runtime/lua/paw/chords.tl:474`).
- `:chords` in `runtime/lua/paw/defaults/`, beside `:key`. `mc` in the
  pencil, beside `mk`.
- `runtime/lua/paw/ruler.tl`: the ruler has a row `chords` today, and
  only the piano roll names it (`docs/reference/ruler.md`). The row
  shows written chords, and the arrange view adds it to its rows when
  the song has written chords.

#### Why this design

- **Song data, beside the key changes.** A chord chart belongs to the
  song, as a key change does. The markings already move with ripple,
  subprojects and sections, so the chart moves with the music.
- **Not a chord part.** A part plays, mutes and solos. It would need an
  exception in each of these.
- **Not the meta of a clip.** The chord symbols of the notation
  extension are in the meta of one clip, and other parts cannot see
  them.
- **A written chord comes first.** The user wrote it, so it is the
  truth. The chords that paw reads from notes stay for the bars with
  no chart.

### 2.4 `:fill` (ADR 0240)

#### What the user sees

`:fill` writes notes on each part of a range over bars, from the chords
there:

```text
:[parts][bars]fill [pattern] [option=value ...]
```

The pattern:

| Step | Effect |
| --- | --- |
| `=` and a value | The length of each step, first in the pattern. The default is `=4`. |
| `x` | The voices of the part, the chord. |
| `X` | The same, with an accent (20 louder). |
| `1` `3` `5` `7` | The root, third, fifth or seventh of the chord. |
| `8` | The root, an octave up. |
| `2` `4` `6` | The tone of the key a second, fourth or sixth above the root. |
| `9` | The ninth of the chord, else the tone of the key a ninth above the root. |
| `.` | A rest. |
| `-` | The step before goes on. |
| `\|` | The end of a bar in a pattern of several bars. |

Spaces do not count. The pattern starts again at each bar, or at each
group of bars when it has `|`. A bar that is shorter than the pattern
cuts it. With no pattern, each chord is held for its length.

The options:

| Option | Effect |
| --- | --- |
| `voices=3` | The count of voices on each part. The default is every tone for one part, and one voice for each part of several. |
| `style=close` | The voicing: `close`, `open`, `drop2`, `spread` or `smooth` (the default). |
| `bass` | The lowest voice plays the root, or the bass of a slash chord. |
| `low=D2`, `high=A4` | The range, in place of the range of the part. |
| `arp=up` | The voices of each `x` one after the other, one step each: `up`, `down`, `updown`. |
| `vel=90` | The velocity. |
| `len=50` | Each note this percent of its step. |
| `add` | Keep the notes that are there. By default the fill replaces the notes that start in the range. |
| `art=pizz` | An articulation, from the articulations extension. |

A string section, the bars of a visual selection over five parts:

```text
:'<,'>fill =8 x.xx.xx. len=60

fill: 5 parts, bars 29 to 32, 100 notes
```

The part with the highest range plays the top voice. Each voice stays
in the range of its part and moves as little as it can from the chord
before. With more parts than tones, the lowest parts double the root
an octave apart, and the highest part doubles the top tone.

A bass line of roots, fifths and octaves in eighths:

```text
:t/Bass/ 1,16fill =8 1111 5181 bass
```

Messages:

```text
fill: 5 parts, bars 29 to 32, 100 notes
fill: 5 parts, bars 29 to 32, 100 notes, 2 compromises: :copen
fill: no chords in bars 9 to 12. Write them with :9,12chords, or fill bars where other parts play
fill: "x.y" is not a pattern: a step is x X 1 to 9 . - or |
fill: no option "styl". The options are voices style bass low high arp vel len add art
```

A compromise is a place where the voicing could not keep a rule. Each
one goes into the quickfix list:

```text
bar 31  Gm7  no part has room for D, so the fifth is left out
bar 32  A7   Viola leaps a ninth, from E4 to D3
```

The line is one undo step. `<Space>.` and `:adjust` change its options
in place, and `@:` writes it again at another range. An extension adds
a named fill with `paw.fill.add(name, spec)`, and `:fill pulse8` uses
it. The snippets extension ships some.

#### What changes in the code

- `runtime/lua/paw/fill.tl`, new: the parser of patterns, the plan of
  steps over the bars and meters, the writer of notes into clips, one
  undo step, `:adjust`. `paw.fill.add(name, spec)` and
  `paw.fill.option(name, fn)`.
- `:fill` in `runtime/lua/paw/defaults/`, with a range of parts and
  bars.
- `runtime/lua/paw/harmony/voice.tl:177`: `M.voice` gives a voicing and
  a list of compromises. A new `M.section(tones, ranges, opts)` voices
  one chord over several ranges. A beam search scores each candidate:
  the motion from the chord before, a tone left out, a doubled third,
  and voices that cross.
- `runtime/lua/paw/harmony.tl:740` `M.notes`: an option
  `except_parts`, so a fill reads the chords of the parts that it does
  not write.
- `extensions/snippets`: some named fills. `extensions/articulations`:
  the option `art`.

#### Why this design

- **A command line, not a view.** The reviewer wrote one call of Lua
  for each texture. A line of `:fill` holds the same facts, and the
  command line gives a range, history, `@:` and `:adjust` for free.
- **Steps of one character, as `:selection.split`.** The mini-notation
  of the pattern extension divides a cycle, so a bar of 3/4 gets the
  steps of a bar of 4/4. The symphony has bars of 3/4.
- **Source notes, not a recipe.** A derived clip that keeps its recipe
  loses a hand edit when it runs again, and the reviewer wrote that
  risk at the top of the score. A fill writes notes that the user owns.
  `:adjust` changes them while the fill is the last command.
- **The engine in the core, the content in an extension.** The core
  already has the engine of snippets, and the snippets extension holds
  the content. A fill uses the harmony, the ranges of parts and the
  command line of the core (owner question Q4).

### 2.5 `.` for every change (ADR 0241)

#### What the user sees

- `\a`, then `2 <CR>` in the popover, then `n` and `.`: the next note
  gets the same articulation. The message line shows the message of
  `:art stc`, for example `<name> over 1 note`.
- `<C-s>` and a snippet, then `.` on the next chord: the same snippet.
- After a change that `.` cannot repeat, `.` changes nothing and says:

  ```text
  . cannot repeat the last change (Move the part Bass)
  ```

- `u`, `<C-r>`, `.`, `@a` and `<Space>.` do not change what `.`
  repeats, as in Vim.

#### What changes in the code

- `runtime/lua/paw/keymap.tl`: when a command ends with a prompt open,
  the keymap holds the change of the seat until the prompt closes.
  Then, if the project changed, it keeps the line that the prompt gave
  to `M.repeat_line(line)`, or else the keys from the key that
  opened the prompt to the key that closed it. A line is kept as the
  keys `:`, the line and `<CR>`, so the change in the kernel keeps its
  type (ADR 0139).
- `finish_command` (`keymap.tl:1958`): a key that changes the project
  and that `.` cannot repeat clears the change, with the label of its
  undo step for the message.
- `M.repeat_last` (`keymap.tl:2543`): the message.
- `extensions/articulations/lua/articulations/commands.lua:492`,
  `runtime/lua/paw/defaults/keys.tl:2571` and `:2582`: call
  `paw.keymap.repeat_line(line)`, and drop `repeatable = false`.

#### Why this design

- Vim keeps the characters that a change reads, so `.` after `cw` and a
  word types the word again. The plugin `repeat.vim` lets a mapping
  that asks for input tell `.` its keys. ADR 0241 gives paw the same
  two ways: a line, else the keys.
- A fix for the articulation popover alone leaves the same fault in
  each other prompt.
- `.` does not repeat a typed `:` line. Vim users expect `@:` for that,
  and the owner keeps Vim habits (ADR 0191).

### 2.6 What the reviewer's score becomes

| Score in Lua | By keys after this design |
| --- | --- |
| `S.chart`, 101 bars of chords | `:1,101chords` with the symbols, or eight lines by section |
| `M.chords(part, bar, "Dm:4 Bb:4", {low, high, pat = "0.5*8"})` | `:t/Piano/ 5,8fill =8 xxxxxxxx` |
| `S.line(part, a, b, "R:0.5*4 F:0.5 R:0.5 O:0.5 R:0.5")` | `:t/Bass/ 5,8fill =8 1111 5181 bass` |
| Section voicing with `pick` for each part | `:t5,t9 29,32fill =2 x x` |
| Doublings with `tr` | `y` on the line, `p` on the other part, then `12+` (keys of today) |
| A melody of 32 notes with `M.notes` | `I =8` and about 40 letters |
| `A.clear` before a run | The default of `:fill`, one undo step |

### 2.7 The page of keys, as the user reads it

The text below is the draft of the section "Step input" of
`docs/reference/piano-roll.md`. It follows the plain style of the
user pages.

> **Step input.** Press `I` to start step input. The pill says `STEP`.
> Type a note name and paw enters that note where the caret is, one
> note value long, and moves the caret to its end. paw uses the key of
> the song, so in D minor `b` gives B flat. Each note goes to the
> octave nearest the note before it, so a step or a small leap needs
> no other key. A MIDI keyboard works at the same time, if you have
> one. Press `Esc` to write all the notes as one undo step.
>
> | Keys | What they do |
> | --- | --- |
> | `c` `d` `e` `f` `g` `a` `b` | Enter a note. |
> | `C` to `B` | Add a note above the last one, for a chord. |
> | `Alt-2` to `Alt-8` | Add a second up to an octave above the last note, in the key. |
> | `+` or `#`, `-` | Sharpen, flatten the last note. |
> | `'` or `K`, `,` or `J` | The last note an octave up, down. |
> | `=8` | Eighth notes from now on. `=4` quarters, `=8.` dotted eighths, `=8t` triplet eighths. |
> | `4d` | Four D notes. A number repeats the next key. |
> | `Space` | A rest. `3 Space` is three rests. |
> | `.` | The last note or chord again. `7.` is seven more. |
> | `Backspace` | Take back the last note. |
> | `Alt-c` | A chord by its symbol. |
> | `Esc` | Write the notes. |
>
> For example, `I =8 4d 2f 2a Esc` writes a bar of eighths: four D, two
> F and two A.

## 3. Contracts

| Contract | Change | ADR |
| --- | --- | --- |
| `paw.music.nearest(letter, from, key)` | New. One rule for a note name. | 0239 |
| `paw.roll_draw` | `enter_name`, `add_interval`. `=` sets `roll():set_step` in every variant. | 0239 |
| Keys of the pencil in STEP | Letters, capitals, `<A-2>` to `<A-8>`, `'` `,`. `c` `C` `e` `a` move to Alt in STEP only. | 0239 |
| Keys of the notation extension | `=` values and digit counts (owner question Q1). | 0239 |
| `Markings.chords` in paw-model, `project.toml` | New saved list `{ beat, length, chord }`. | 0240 |
| `paw.api.project_get` and `project_set` | The field `chords`. | 0240 |
| `paw.harmony.chords`, `at`, `next`, `prev` | Written chords first, `written = true`. | 0240 |
| `paw.harmony.notes` | The option `except_parts`. | 0240 |
| `paw.harmony.voice.voice` | Gives a voicing and its compromises. Nil only for options that are not valid. | 0240 |
| `paw.harmony.voice.section` | New. | 0240 |
| `paw.fill`, `:fill`, `:chords` | New. `paw.fill.add`, `paw.fill.option`. | 0240 |
| The rows of the ruler | The row `chords` shows written chords. The arrange view shows it when the song has written chords. | 0240 |
| `paw.keymap.repeat_line(line)` | New. A prompt names the line of `.`. | 0241 |
| The rule of `repeatable = false` | Only for the keys of history. | 0241 |

The row `chords` of the ruler exists, so `paw-scene` and the graphical
window need no change.

## 4. Tests

| Fix | The guard | The test that would have caught the bug |
| --- | --- | --- |
| Letters in STEP | `tests/step_input.lua`: a table of rows typed with `T.input`, each with the keys and the notes, for letters, capitals, `<A-3>`, `'` `,` `+` `-`, a key with flats, and one undo step | The row `I =8 4d 2f 2a <Esc>` on a part named Bass |
| `paw.music.nearest` | A property test in `tests/harmony.lua`: for each letter, key and note before, the result has that name, lies within a fourth and has the alteration of the key | The row `rb` in D minor |
| `=` stays | `tests/drawinsert.lua`: `i =8 <CR> <CR> <Esc>` gives three eighths, and a new `i` after `Esc` draws an eighth | That row. The test `pencil: the length in note values` checks only the pen |
| The value reader | `tests/drawinsert.lua`: `=8 7.`, `=16`, `=1 2.`, `=7` (the message) | `i =8 7. <Esc>`, eight notes |
| Counts on pencil keys | `tests/drawinsert.lua`: `4<CR>`, `3<Space>` | `4<CR>` |
| Empty clip in range | `tests/step_input.lua`: an empty clip of a part named Bass opens at F2, the middle of E1 to G3 | The same row |
| Written chords, model | `crates/paw-model`: a round trip of `chords` through `project.toml`, ripple and a subproject | None today: new data |
| `:chords`, `mc` | `tests/chords_written.lua`: the commands, numerals over a key change, the gaps that read notes, the messages, one undo step | None today: new feature |
| `:fill` | `tests/fill.lua`: a table of rows (the pattern, the parts, the options, the notes), and the real keys `V`, `:'<,'>fill` and `<Space>.` | None today: new feature |
| `voice.section` and `voice.voice` | A property test: each voice in its range, no voices that cross, each pitch a tone of the chord, a compromise for each tone that is left out | [B15]: a triad in A3 to A4 |
| `.` after a prompt | `tests/keymap_repeat.lua`: a table of rows typed with `T.input`: `\a 2 <CR> n .`, `<C-s>` then `.`, `u .`, a key that `.` cannot repeat | [B10]: its row in `extensions/articulations/tests.lua` with the keys of the journal |
| The speed of `:fill` | `bench/fill.lua`: 101 bars on 41 parts. A number in `bench/`, not a pass or a fail | None |

A test of keys uses `T.input`, so the keys take the path of the kernel,
as a user's keys do. The test `pencil: the length in note values`
types `=16>` and then `2.`, so a key comes between the value and the
count. No test types a count right after a value, and no test types
`<CR>` after `=`.

## 5. Build plan

| Step | Work | Files | Agent | Size |
| --- | --- | --- | --- | --- |
| 1 | `=` sets the note value in every variant. The value reader ends at the longest value and gives a message. Counts on `<CR>`. | `roll_draw.tl`, `tests/drawinsert.lua`, `docs/reference/piano-roll.md`, `docs/reference/insert-mode.md` | paw-worker | S |
| 2 | `.` after a prompt, the message of `.`, `repeat_line`. The articulations popover and the snippet picker use it. | `keymap.tl`, `defaults/keys.tl`, `extensions/articulations`, `tests/keymap_repeat.lua`, `docs/reference/grammar.md` | paw-builder | M |
| 3 | `paw.music.nearest` with its property test. `r` in the pencil uses it. | `music.tl`, `roll_draw.tl`, `tests/harmony.lua` | paw-worker | S |
| 4 | Letters in STEP, the keymap of STEP, `I` with no MIDI input, the title, an empty clip in the range of its part. | `defaults/keys.tl`, `roll_draw.tl`, `views/pianoroll.tl`, `extensions/articulations/lua/articulations/roll.lua`, `tests/step_input.lua`, `docs/reference/piano-roll.md`, the lesson of the roll in the tutor, the GIF `tui-pianoroll` | paw-builder | M |
| 5 | The notation extension uses `paw.music.nearest`, and the keys of Q1. | `extensions/notation`, its tests and `doc/reference.md` | paw-worker | M |
| 6 | Written chords in the model and the API. | `crates/paw-model` (`marks.rs`, `project.rs`, `ripple.rs`, `nests.rs`), `crates/paw-core/src/api` | paw-builder | M |
| 7 | The harmony takes written chords. `:chords`, `mc`, the style of the chord row of the roll. | `harmony.tl`, `defaults/`, `roll_draw.tl`, `tests/chords_written.lua`, `docs/reference/harmony.md`, `docs/reference/ex.md` | paw-builder | M |
| 8 | The row `chords` of the ruler in the arrange view, and its style for written chords. | `runtime/lua/paw/ruler.tl`, `docs/reference/ruler.md` | paw-worker | S |
| 9 | `voice.voice` with compromises, `voice.section`, the property test. | `harmony/voice.tl`, `tests/harmony.lua` | paw-builder | M |
| 10 | `paw.fill` and `:fill`: patterns, options, clips, undo, `:adjust`, the quickfix list, the bench. | `fill.tl`, `defaults/`, `tests/fill.lua`, `bench/fill.lua`, `docs/reference/ex.md`, a new page `docs/reference/fill.md` | paw-builder | L |
| 11 | Named fills in the snippets extension, the option `art` in the articulations extension. | `extensions/snippets`, `extensions/articulations`, their READMEs | paw-worker | S |
| 12 | A how-to: "How to fill a section from a chord chart". | `docs/how-to/`, `docs/README.md`, a test in `tests/guides*.lua` | paw-worker | S |

Steps 1, 2 and 3 are independent and fix the bugs of the review. Steps
4 and 5 need step 3. Steps 7 and 8 need step 6. Step 10 needs steps 7
and 9. Two bundles fit the size rule of the board:

- Bundle A, entry: steps 1, 3, 4, 5, then step 2.
- Bundle B, chords and fills: steps 6 to 12.

## 6. Questions for the owner

1. **Q1. Do the keys of note values in the notation extension change
   to `=` values and digit counts?** Today notation takes `5` for a
   quarter, as MuseScore does, and the roll takes `=4`. Recommendation:
   yes. One language in both views, the rule "core wins" of the leader
   keys, and a count in each view. A user of MuseScore loses a habit.
2. **Q2. Letters only in STEP, and INSERT as the prototype has it?**
   Recommendation: yes. The approved prototype keeps `b`, `c` and `e`
   in INSERT. STEP is one key away (`I`).
3. **Q3. Does `:fill` replace the notes that start in its range?**
   Recommendation: yes, with `add` to keep them. The line is one undo
   step, so a run again gives the same result, as the reviewer's
   `A.clear`.
4. **Q4. Are `:fill` and `:chords` in the core?** They need the
   harmony, the ranges of parts and the command line, which are core.
   Recommendation: the engine and the two commands in the core, and the
   named fills in the snippets extension, as for snippets.
5. **Q5. Does the arrange view show a row of chords?** Recommendation:
   yes, only when the song has written chords, so a song with no chart
   keeps its rows.

## 7. Overlaps with the other designs of the wave

- **TASK-950 (windows, feedback and keys).** ADR 0233 gives a report
  for each undo step with no message. ADR 0241 uses that report for the
  message of `.`. The findings `/d2`, `12<C-x>` on a part and the
  silent `<CR>` that removes a note are in its area ("one meaning for
  each key").
- **TASK-949 (sections, tempo and utau).** A section that moves its
  tempo, meter and key must move its written chords too. ADR 0240 puts
  the chords in the markings beside the key changes, so the same move
  takes them.
- **TASK-948 (silent renders), ADR 0229.** A writer of MIDI or of
  another format lists written chords as a loss until it carries them.
- **The notation extension.** Its chord symbols in the meta of a clip
  could read and write the written chords of the song. That is a later
  ticket of the extension.
