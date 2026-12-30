# Professional notation in the way of paw

Design of 2026-12-30. Decisions: ADR 0286 to 0291 (proposed). Screens and
numbers: the folder `professional-notation/`. Prototype: branch
`task-1050-professional-notation-design`, three commits, not for main.

The goal is a score that a professional can print. It has the functions of
MuseScore, and it is made from few ideas. The sources are two reviews, a
prototype, and measurements in instructions. The reviews are of the engraver (4.5
of 10) and of an opera scene (6 of 10).

## 1. The model in one page

1. **Notes are the truth.** paw makes the page from the notes. A sign adds
   what the notes cannot tell.
2. **A sign is a row of one table.** The row has its words, glyph, side,
   sound, MusicXML element, form in cells and completion.
3. **A sign has one of four places**: a chord, a stretch of a clip, the song,
   or a part.
4. **A sign that sounds writes ordinary data**: velocity, a controller, the
   tempo, an articulation. Only signs that make notes use a modifier.
5. **Two text buffers do the rest**: the list of staves and the style.

| Place | What it holds | Where it is kept |
| --- | --- | --- |
| chord | articulation, bow, ornament, fermata, breath, finger number, note head, flip, hand | `note.meta.notation` |
| stretch of a clip | dynamic, hairpin, slur, pedal, octave line, glissando, text of a staff | `clip.meta.notation.marks`, in beats |
| song | barline, repeat, segno, coda, jump, movement, break, system text, hidden meter, pickup | marks of the song `score.*` |
| part and project | instrument, clef, transposition, names, order, style, title | `part.meta.notation`, `project.meta` |

ADR 0286 has the table. ADR 0287 makes the second place safe.

### What the prototype proves

Fifteen signs are rows:

- on a chord: up bow, down bow, harmonic, snap, stopped
- lines: 8va, 8vb, 15ma, pedal
- texts and jumps: stage direction, character name, segno, coda, D.S., To Coda

Each one is typed in a popover, drawn on the page and in cells, and removed with
one `u`. A test writes chord and line rows to MusicXML and reads them back.

| What | Lines |
| --- | --- |
| a new sign on a chord (`up_bow`) | 9 |
| a new line (`ottava`, `pedal`) | 10 to 12 |
| a new text or jump (`segno`) | 7 to 10 |
| the code that reads the rows, written once | 389, in 9 files |
| the code for persistence, copy and undo | 0 |

The last three signs (snap, stopped, 15ma) cost 30 lines of rows. The first
test of them found one fault of the generic reader (24 lines, repaired once).

The prototype has limits. A cursor under an octave line does not shift.
Texts and jumps do not go to MusicXML. All texts are marks of a clip, and
bundle 3 moves the ones of the song.

## 2. What survives

Tested on the prototype, today and with the design:

| Edit | Signs on chords | Marks of a clip, today | Marks of a clip, ADR 0287 | Signs of the song |
| --- | --- | --- | --- | --- |
| move a note, piano roll | stay on the note | stay at the beat | stay at the beat | stay |
| copy a clip, `yy` `p` | copied | copied | copied | not copied |
| split, `S` | right | **all stay on the left clip** | each side gets its own | stay |
| join, `J` | right | **marks of the second clip are lost** | both kept | stay |
| move a section, `:45,62m! 81` | right | **most are lost** | kept | move (ADR 0236) |
| play a section again | right | **one pass keeps them** | each pass has them | written with the passes |
| one `u` | all back | all back | all back | all back |
| open without the extension | kept, notes play | kept | kept, and edits move them | kept |

A paste of notes into another clip takes the signs on the chords. It takes the
lines and texts when the selection holds bars (`yib`, `y4ib`).

## 3. Keys

Rule: **one popover for each place**, and an Ex command behind each popover.
A key letter does not name a sign. So a new sign needs no new key.

All keys were compared with the 2397 maps of paw. "New" means free today in the
notation view.

| Feature | Key | Popover text | Ex command | State |
| --- | --- | --- | --- | --- |
| any sign on a chord | `\a` | `up`, `harm`, `snap`, `breath`, `f3`, `x` (head) | `:notation.sign up` | new |
| any line | `\L` | `8va`, `ped`, `gliss`, `tr~`, `rit--` | `:notation.line 8va` | new |
| text of a staff | `\X` | `dolce`, `stage: She turns.`, `name: Isolde`, `tech: div.` | `:notation.text stage: …` | used, gets styles |
| text over all staves | `\X` | `system: Scene II` | `:score.text …` | used, gets a style |
| barlines, repeats, jumps, breaks | `\b` | `:║`, `segno`, `dsc`, `fine`, `movement`, `page`, `system` | `:score.bar segno` | used, gets rows |
| ornaments, techniques | `\o`, `\p` | as now, filters of the table | `:notation.orn` | used |
| dynamics, tempo, meter, key, lyric | `\d` `\t` `\m` `\k` `\l` | as now | as now | used |
| next, previous sign | `]a` `[a` | | | new |
| value of the sign, its distance | `+ -`, `} {` | | | key rule |
| more about the sign | `K` | | | key rule |
| turn a stem, slur or tie | `gX` | | `:notation.flip` | new here |
| insert, delete bars on all staves | `:20bar.insert 4` | | `:20,23bar.delete` | new commands |
| pickup, bar with no meter | `\m` | `pickup 1/4`, `free 11/4` | `:notation.meter free 11/4` | used, two words |
| new score, list of staves | | | `:score.new`, `:score.staves` | new commands |
| style, title | | | `:score.style`, `:score.title …` | new commands |
| write out repeats, fold them | | | `:score.unfold`, `:score.fold` | new commands |
| pairs on one staff | `\Pc` | | `:s1,s2 staff.condense` | used, gets a range |

The hardest choices:

- **`\a` takes all signs on a chord, and not one key for each family.** The
  table grows to about 60 rows. The completion filters by a word, so `\ast<Tab>`
  finds stopped and staccato. The piano roll has `\a` for the articulation of a
  note, so the meaning is the same.
- **`]a` puts the cursor on a sign.** Then `+ -` change the sign and not the
  pitch. The line below shows the sign and its keys, and each motion returns
  to the note. The other choice was a key for "change the sign of this note",
  which cannot tell one of three signs.
- **`\L` is lines here and the lyric sheet in the piano roll.** A free letter
  is not better: `\s` and `\h` tell nothing. The lyric sheet of the score
  stays on `:lyrics`.
- **A repeat is on `\b`, and not on a key of its own**, because it is a thing
  between bars.
- **Bars are commands with a range.** `dd` in the score deletes a bar of one
  staff today, and stays. A bar of all staves changes the time of the song.

## 4. Playback

ADR 0288 gives the way of each sign. **MIDI is the truth**, and most signs
write it. So the piano roll shows what they did, and the user can change it.

| Sign | What plays |
| --- | --- |
| dynamics, accents, staccato, tenuto | velocity and length of the notes, as now |
| hairpin on several notes | velocity, as now |
| hairpin on a held note | the expression curve |
| pedal line | CC 64 (the prototype writes it) |
| 8va, 15ma | nothing: the note keeps its sound and is written lower |
| `pizz.`, `arco`, `con sord.`, `sul pont.` | the attribute of each note up to the next word, through the map |
| trill, turn, tremolo, glissando, arpeggio, swing | `notation.play`, or the sample of the instrument |
| fermata | a hold in the tempo, for all parts |
| breath | the note before it ends early, on its staff |
| caesura | all parts stop: a hold on a silence |
| slur | the notes join: length up to the next onset, or the legato of the map |
| `colla voce`, bow signs, finger numbers | nothing |

**The swell of a held note.** Velocity acts at the start of a note only. The
question was which controller, and who writes it. The clip holds the curve, and
the instrument names it. With a map of articulations it is the linked dynamics
(CC 1 and CC 11).

For a singer it is `dyn`. In all other cases it is CC 11. A
piano gets none. CC 11 cannot go above full. So the velocity takes the loudest
point, and the curve starts lower.

**The fermata.** It waits for all parts, because the song has one tempo. The
hold belongs to a mark of the song, so it moves with the section and goes away
with the sign. The repair of *rit.* (TASK-1051) comes first: both write the
tempo with the same function.

**`colla voce`** paw does not follow a singer in real time. The sign is text. The
freedom is in the tempo: `\t` with `rit--` over the words of the singer, or a
fermata. The voice and the orchestra then agree, because both use this tempo.

**Swing** is a word at the tempo mark (`\t` `swing 60%`). It is an entry of the
same modifier, and the page keeps straight eighths.

### Repeats and jumps (ADR 0289)

The arrange view is linear time, and it plays what it shows. A repeat sign alone
does not play, and the title line says so. `:score.unfold` writes the passes out
as linked clips, in one undo step. Then all plays: tempo, automation, audio, each
part. The score folds the passes, so the composer sees the bars one time, with
their signs.

An edit of one pass changes the other. The cursor line gives "bar
12, second time".

Refused: a map of played bars in the engine. It gives two times for one song. It
breaks automation, tails, recordings and exports. A derived lane is refused for
the same reason. A subproject for a pass is possible by hand, and is not the
default.

## 5. Opera and voice

| Need | Answer |
| --- | --- |
| recitative with no meter | `\m` `free 11/4`: the bar has 11 beats, the sign is hidden, and `Recit.` is a text. The bar has a true length, so time and MIDI stay right |
| stage direction | text style `stage`: italic, in parentheses, over the staff |
| name of the character | from the name of the part: over the staff at the first entry after four bars of rest, and always when voices share a staff. `name:` writes one by hand |
| two voices on a staff | as now, or two singers condensed: `:s1,s2 staff.condense` |
| one lyric for the page and the singer | the core grammar (ADR 0172) for all: `an- co- ra`, `-` holds the vowel, `_` joins two vowels. The page draws hyphens, the extender line and the tie. The popover stops to write `_` for an extender |
| breath, caesura | the sign shortens the note. The singer gets a true gap and breathes |
| cues of the voice in the parts | `:staff.cue` exists. The list of staves gets "cue of the singer", for each entry after 8 bars of rest |
| piano reduction | a producer makes a derived part from chosen parts (see below) |
| scenes and numbers | a movement mark takes the name of its region, starts a page and starts the bar numbers again |

**The piano reduction** reads the parts, drops doublings, keeps bass and melody,
and limits a hand to a tenth and five notes. It is a derived lane with a recipe,
so it follows the orchestra. `:lane.render` makes it ordinary notes to edit. A
rehearsal score is the voices and this part. It is a start for the arranger, not
a finished reduction.

**Hands.** The harp of the scene is cut between the hands note by note. A hand is
data on the note, and it is decided for a beam group. `gH` moves a chord to the
other hand, as now. A run over two staves needs one beam over both (bundle 11).

## 6. A new score, instruments and sounds

`:score.new` opens a list in a text buffer (mock-up 1). Each line is an
instrument in any of four languages: `Violoncello`, `Cello`, `Cellos`. Paw shows
what it understood at the right of the line. `:w` makes the parts, the staves,
the order, the brackets and the empty bars, in one undo step. ADR 0290 has the
table of instruments.

- The clef and the number of staves come from the instrument. Notes decide them
  only for a part with no instrument.
- A part gets a template with the word of its instrument, when the user has one.
  If not, it is silent, and the message tells how many are silent.
- `:score.staves` opens the same buffer for a score that exists: order, names,
  pairs, cues, hidden staves.
- A voice stands over its piano.

A percussion line has a map: `snare = line 3, x head`. The drums extension gives
its lanes, and this map gives their lines and heads.

## 7. Style and page

`:score.style` is a text buffer (mock-up 4, ADR 0291). TASK-1048 puts the
constants of the layout in one table, and each row of it is a key here.

The opera scene shows why the staff size comes first. It has 18 parts:

| Paper, staff | Pages | Pages with a system that is too tall |
| --- | --- | --- |
| A4, 7 mm (now) | 30 | **22** |
| A4, 5 mm | 19 | 0 |
| A4, 4 mm | 14 | 0 |
| A3, 7 mm | 18 | 0 |
| A3, 5 mm | 12 | 0 |

So `staff-size = auto` takes the largest staff that holds the tallest system. A
part keeps 7 mm. Below 3.5 mm the message names a larger paper.

A movement, a page break and a system break are signs between bars. Empty staves
hide from the second system on. The full score can be in C or as written.

Scores use a serif face with a true italic. The serif face needs a change of the drawing
operation of text, which has one sans face.

## 8. What the cells show

The terminal is not a small page. It shows each sign, and never draws a sign that
is false. Rule: one or two cells, an ASCII form for each, and `K` for the rest.

| Sign | Cells | ASCII | Honest limit |
| --- | --- | --- | --- |
| up bow, down bow | `∨` `∏` | `V` `n` | |
| harmonic, stopped, snap | `○` `+` `ⓧ` | `o` `+` `@` | |
| staccatissimo, breath, caesura | `▾` `,` `//` | `v` `,` `//` | |
| finger number | `3` | `3` | only the first of a chord |
| 8va, 15ma | `8va╌╌╌┐` | `8va---.` | |
| pedal | `Ped.____*` | the same | |
| trill line, glissando | `tr~~~~`, `gl.────` | `tr~~~`, `gl.---` | a glissando is flat, not a slope |
| two-note tremolo | `≡` between the notes | `=` | |
| segno, coda | `𝄋` `𝄌` | `%` `(+)` | |
| D.S. al Coda, stage direction, name | the words | the words | cut with `…` when bars are narrow |
| x head, diamond head, slash | `x` `◇` `/` | `x` `<>` `/` | |
| beam over two staves | the beam on one staff, `↕` at the join | `|` | the page has the true beam |
| page and system break | `⏎` `⤓` in the row of bar numbers | `>` `v` | the cells do not break there |
| hidden staves | "2 staves hidden" in the name column | the same | |
| melisma | `notte____` | the same | |

Lyrics show for the first staff only today. Each staff that sings must show them.

## 9. What it costs

Instructions on a dev build, LuaJIT. A dense score has 14 notes in a bar.

| Work, for one bar of one staff | Instructions |
| --- | --- |
| read notes from the kernel | 0.1 M |
| notes to score | 1.3 to 1.6 M |
| lay out the score | 0.7 to 1.2 M (20 × 200: 4.0 M, see below) |
| engrave (spaces, systems, skylines) | 1.0 to 2.0 M |
| all the ink | 0.75 to 0.93 M |
| write MusicXML | 0.65 to 2.3 M |
| **read MusicXML** | **9 to 11 M** |

| One edit key and its frame | Now | With 64 scores kept |
| --- | --- | --- |
| 1 staff, 50 bars | 175 to 219 M | the same |
| 5 staves, 50 bars | 364 M | the same |
| 20 staves, 50 bars | 3,507 M | 875 M |
| 20 staves, 200 bars | 20,402 M | 3,389 M |
| the opera scene, 19 staves, 95 bars | 98 to 145 M | 79 to 110 M |

The reason for the jump: the view keeps eight derived scores
(`init.lua`, `derived_count > 8`). A score with more staves makes all of them
again at each key. The scene is thin and its clips are light, so it does not
show the jump. The limit of eight is a design fault, not the price of Lua. TASK-1049 has it.

**Memory** is the hard wall. 20 staves of 200 bars, engraved, use 564 MiB. The
Lua heap has a limit of 1 GiB, and the measurement hit it: "the Lua heap is
full … only :w and :q run". An act of 800 bars and 25 staves does not fit. The
scene uses 106 MiB.

**Rust.** Two parts of the engraver, written the same way in both languages, need
5.2 and 7.0 times fewer instructions in Rust. Memory in Rust is not measured.

## 10. For the owner: Lua now, or Rust first?

You said that notation moves to Rust later, when you say so. Here is what each
choice costs.

**What works today.** The opera scene, 95 bars with 18 parts, is fine in Lua. A
key is fast enough, and the whole score prints in about a second. A string
quartet of any length is fine too.

**What does not work.** A whole act does not fit. A dense score with 20
staves and 200 bars takes seconds for each key. We can make that about six times
better in Lua, because the main cause is a fault and not the language. The
memory cannot be repaired in the same way: paw stops Lua at 1 GiB, and a full act
needs more.

**What we would build twice.** Most of this design is not code that draws. When
the engraver moves, these parts stay: the tables of signs and instruments, the
style and the keys. The file formats, the tests and the rules for sound stay too.

In the prototype,
208 lines are the table, and they stay. Of the 389 other lines, 139 are keys and
commands, and they stay. The other 250 draw, read or write files, and they would
be written again.

| Choice | What you get | Price |
| --- | --- | --- |
| A. All in Lua, Rust later | every feature soonest | the page features are built twice: beams over staves, percussion, movements, line shapes. A full act does not open |
| B. Rust first, then features | nothing twice, full acts | the engraver, the model and the files are 12,600 lines to move before the first new sign. No new feature for musicians in that time |
| **C. Data and sound in Lua now, then Rust, then the page features** | signs, instruments, style, opera texts, sound and repeats now. Full acts and the hard page features later, once | the drawing part of bundles 1 to 8 is written again. For the prototype it was 250 lines |

**I recommend C.** Bundles 1 to 8 stay useful in both languages. Bundles 9 to 12
change the engraver deeply. Before them comes your
decision. You say "now" for the move of the model and the engraver to Rust
(TASK-135, 136, 137), or you accept that they are built twice.

You do not need to decide today. The question comes after bundle 8.

## 11. Bundles

One bundle is one area with one goal. "Twice" tells what a port to Rust writes
again.

| # | Bundle | ADR | After | Twice |
| --- | --- | --- | --- | --- |
| 1 | The table of signs | 0286 | 1046, 1047, 1048 | the readers in engraver and cells |
| 2 | Marks that move with an edit | 0287 | 1051 | nothing (kernel) |
| 3 | Signs of the song: bars, jumps, meter | 0286 | 1 | the drawing of barlines |
| 4 | Instruments, a new score, the order | 0290 | 1047 | nothing |
| 5 | Style, title, page that fits, serif text | 0291 | 1048 | little: the table stays |
| 6 | Opera text and one lyric | 0286, 0291 | 1, 5 | the drawing of the extender |
| 7 | Sound of signs: swell, fermata, breath, pizz. | 0288 | 1, 1051 | nothing |
| 8 | Made notes, and repeats written out | 0288, 0289 | 2, 3, 7 | the made notes (one function) |
| | **The owner decides on Rust: 135, 136, 137** | 0007 | 8, 1049 | |
| 9 | Percussion | 0290 | 4 | all, if before Rust |
| 10 | Movements, breaks, hidden staves, score in C | 0291 | 3, 5 | all, if before Rust |
| 11 | Hands and voices: beams over staves, two-note tremolo, nested tuplets, flips, slashes | 0286 | 1 | all, if before Rust |
| 12 | Piano reduction | 0019 | 4 | little |

Bundles 1, 2 and 4 can run together. Then 3, 5 and 7. Then 6 and 8. Bundle 8 can
be two tickets when it is too large: 8a made notes, 8b repeats.

**Acceptance criteria**

1. *Table of signs.* The signs of today are rows, and no other file names one.
   At least 25 rows are new, from the list of features of the ticket. One test types each
   row, undoes it, finds it in cells, and reads it back from MusicXML. `]a`,
   `+ -`, `} {`, `x` and `K` work on a sign. The cursor and note entry are right
   under an octave line.
2. *Marks that move.* `S`, `J`, a trim, a stretch, `:m!` and
   `paw.time.rearrange` keep each mark, also without the extension. A dynamic
   holds in the right clip of a split. The opera scene, with bars 45 to 62
   moved, prints with its keys and dynamics.
3. *Signs of the song.* Barlines and repeats are the same in each part and in
   MusicXML. Segno, coda, D.S., D.C. and fine are typed in `\b`.
   `:bar.insert` and `:bar.delete` act on all staves in one undo step. Pickup
   and free bars number right.
4. *Instruments.* The composer types the list of the opera scene (18 parts,
   Italian names) in an empty project. The score has the right clefs, brackets,
   transposition and order. A viola never gets a treble clef by itself. A harp run
   keeps its hands for a beam group. `:score` shows empty parts, and note entry
   makes the clip. `:s1,s2 staff.condense` acts on that pair only.
5. *Style.* No staff is cut at 30 parts on A4. A key in the buffer changes the
   page and undoes. Parts keep their own size. Title and composer have commands.
   Stage directions are italic, and page text is serif.
6. *Opera.* One typed line of the libretto is right for the singer and the page:
   hyphens, extender, elision. No clean-up macro is necessary before an export.
   Names stand over entries. A recitative of 11 beats prints with no meter. Cells
   show the lyrics of each singer.
7. *Sound.* A held note under a hairpin gets louder in an offline render, for a
   sampler, for a map with CC 1 and for the singer. A fermata makes the bar
   longer for all parts, one time for one beat. A breath gives the singer a gap.
   `pizz.` sounds up to `arco`.
8. *Made notes and repeats.* A trill, a tremolo and a glissando sound, and the
   page shows one note. The project plays without the extension. *D.S. al Coda*
   is written out, played, edited in one pass and seen in the other, and undone
   with one `u`.
9. *Percussion.* A drum part prints on a percussion staff with its heads, and
   goes to MusicXML and back.
10. *Movements.* Two movements print with titles, their own bar numbers and page
    breaks. Empty staves hide. The score prints in C and as written.
11. *Hands.* A run over two staves has one beam. A slur goes over two staves.
    `gX` turns a stem.
12. *Reduction.* A piano part of the opera scene follows an edit of the strings,
    and nobody needs more than two hands.

**Links to tickets that exist.** TASK-1046, 1047, 1048 and 1051 come first or run
at the same time, and no bundle repeats their work. TASK-1049 must keep one
score for each staff on the screen, and engrave only the pages that show. In the
port, 135 gets the table of signs as data and `tests_signs.lua` as its test. 138
(files) should come before 139, because paw spends the most
work on a MusicXML file that it reads. TASK-474 (notation as a program) needs the tables to be free of
`paw.*`, and they are.

## 12. What stays out

- Guitar tablature beyond today, figured bass, lute and early notation.
- Free placement of each object with the pointer. `} {` and the style move
  signs, and an engraver who needs more uses the MusicXML file.
- A playhead that jumps back.
- Aleatoric boxes and graphic scores.

The opera review is in this design. Three of its findings are faults and belong
to other tickets. They are the vibrato that is not sung (U2), the lost vowel (U4)
and the transposition that stops halfway (N2). N2 is a rule for all
bundles: **a command does all of its work or none**.
