# notation: reference

<!-- tags: notation-reference -->

The reference describes the view, the keys, the commands, the options and the
Lua functions of the [notation](../README.md) extension. The README of the
extension has the steps to try it and the how-to guides.

## The view

<!-- tags: notation-view -->

<!-- tags: notation-opening-it -->

| | |
| --- | --- |
| `:notation` | the clip under the arrange cursor, or the piano roll's clip |
| `\n` | the same, in the arrange view and in the piano roll |
| `<Space>nn` `<Space>vn` | the same, from every view |
| Open as notation | in the window's right-click menu of a MIDI clip |

The domain `<Space>n` (notation) of the leader has the keys that work from
every view, and the extension adds the score workspace to the domain
`<Space>w`:

| Keys | Command | |
| --- | --- | --- |
| `<Space>nn` | `notation` | the clip under the cursor as notation |
| `<Space>ns` | `score` | every part with MIDI as a score, a staff each |
| `<Space>nl` | `score.staves` | the staves of the score as a list of names, to make or change the score |
| `<Space>nc` | `score.check` | the pages of the score as they will be exported |
| `<Space>ne` | `notation.export` | the clip as MusicXML, in a file with its name |
| `<Space>nE` | `notation.export pdf` | the clip as an engraved PDF, in a file with its name |
| `<Space>wn` | `workspace score` | the score workspace: a screen with the notation view |

The view opens in the window that you are in, or from a panel in the window
that shows time, and `zw` shows the arrange
view again at the time of the cursor (`zW` shows the whole song). With `paw.opt.editor_open = "split"`, it opens at the bottom
of the terminal and takes two thirds of the height. In the graphical
frontend, it opens in a window of its own. `\n` returns to the window before. `:q`, `ZZ` and `Ctrl-w c`
close the view. When you close its window, the view closes too.

`Esc` in normal mode stays in the view, as it does in Vim. It drops a
count, an operator or a selection, and if you press it again soon, it
tells you how to leave.

## MIDI is the truth

<!-- tags: notation-midi-is-the-truth -->

Every MIDI clip opens as notation, and you do not convert it first. Each
time the notes of a clip change, notation makes the score from them again,
with the data that notation keeps (below). It writes and lays out again
only the bars that changed.

| Kept | Where | What |
| --- | --- | --- |
| on each note | `note.meta.notation` | its spelling (`letter`, `alter`, and the `pitch` it was spelled for: a note given another pitch in the roll gets its spelling from the key again), `voice`, `staff` of a grand staff, `grace` (`acciaccatura`, `appoggiatura`), `strum`, `chord`, `beam`, the [signs](#signs) of its chord (`art`), `stem`, `lyrics` of verses after the first (the first is the note's `lyric` field, which the `utau` extension sings too), `at`: where notation wrote it, in beats of the clip (see [How written notes keep their place](#how-written-notes-keep-their-place)), `len`: how long it is written, `sounding`: how long notation made it, when that is not the same (a staccato), `from`, `by` and `held`: the start that plays at the written place, how far a command moved the note on the page since then, and the length that plays, and `loud`, `push` and `phrase`: the velocity that the marks gave it, how much of that is theirs, and whether the dynamic is in it or the accent alone |
| with the clip | `clip.meta.notation`, in beats of the clip | `version`, how all this is laid out (1; a clip without one keeps it as before versions were written); the transcription's `settings`; `tuplets` written (or a stretch said to be plain), each with `from` and `len`, its place and length when its notes were written; `marks` (dynamics, hairpins, slurs, the lines of a staff, text, tempo marks, chord symbols, playing techniques), where a dynamic and a hairpin keep `around`, the loudness of the phrase that they move; `bars` (barlines, repeats, endings, rehearsal marks, key and clef changes, the beats' grouping); `layout` (system breaks, bars to a system); `staves`, the clefs it was written on where its notes would now choose others |
| with the part | `part.meta.notation` | its clef, its tablature |
| with the song | the tempo map, the signatures | what tempo marks and time signatures say |

Notation names the written notes after their MIDI notes. `n41` writes note
41, and the note keeps its id wherever it moves. MusicXML that paw writes
carries these names as the `id` of each `<note>`.

The data that notation keeps is on the note, so it goes where the note
goes. A note that you move, copy, paste or undo in the piano roll keeps its
spelling and its voice, and a note that you delete takes its data away with
it. Marks along the clip keep their beats.

Each edit in notation is an ordinary edit of the notes of the clip
(`paw.api.clip_notes_edit`). It is one undo step, and it includes the data
that notation keeps:

| In notation | The MIDI |
| --- | --- |
| a note entered | a note where it is written, as long as its written value (a tied note one note; a tuplet's on exact thirds or fifths; a grace note a 32nd before its note), as loud as the dynamic in force or as the piano roll enters notes |
| a pitch, a respelling, a step of the key | the note's pitch; its spelling kept on it |
| a chord moved, lengthened, dotted | its notes moved or made longer by the written amount, whatever their played lengths |
| a note or chord deleted, a bar taken out | the notes gone; the notes after a bar taken out moved earlier |
| a voice, a staff, a beam, an arpeggio sign, an ornament, a bowing, a finger, a head of another shape, a lyric | nothing in the MIDI: kept on the notes |
| a dynamic, a hairpin | the velocities of the notes it reaches (to the next dynamic), which move together and keep their differences (see [Loudness](#loudness)), a hairpin ramps them (to its end, or to a dynamic written inside it, where it is drawn to end), `sfz` `fp` and other marks of that kind at their place |
| an accent, a marcato | 20, 30 louder |
| a staccato, a portato, a spiccato, a staccatissimo | the note is a half, three quarters, about a third or a quarter of its written length |
| a tenuto, a fermata | all of its written length |
| a tempo mark, a time signature | the song's tempo map ([Tempo marks](#tempo-marks)), its signature from that bar |

A mark writes the MIDI when you write the mark, and after that the MIDI is
free. In the piano roll, you can give a note marked `f` another velocity, or
a staccato note another length, and the mark stays as a label.

When you remove a dynamic, a hairpin or an accent, paw takes off what the
mark added to each velocity, so a phrase has the velocities that you played
again (see [Loudness](#loudness)). When you remove a
staccato or a tenuto, a note that is still as long as the mark made it gets
its length back. A slur, an octave line, a pedal, text, a repeat sign or a
playing technique writes nothing.

### Loudness

<!-- tags: notation-loudness -->

A dynamic says how loud a phrase is, and the notes of the phrase keep their
differences. The levels are `pppppp` 6, `ppppp` 10, `pppp` 16, `ppp` 25,
`pp` 38, `p` 52, `mp` 66, `mf` 80, `f` 96, `ff` 112, `fff` 124, and 127 from
`ffff` to `ffffff`.

- The middle note of the phrase gets the level, and each other note is as
  much louder or softer than it as before. The phrase is the notes from the
  dynamic to the next one.
- A dynamic that replaces another one starts from the velocities that you
  played, so two dynamics don't add up, and `p`, then `f`, then `p` gives the
  first result again.
- A velocity stops at 1 and at 127. The note keeps how much the mark
  added, so it gets its own loudness back.
- A mark that goes changes only the notes that it pushed. A note that you
  record or put in under it keeps its velocity, and so does a note that you
  give a velocity with `:note.set` or by drawing. A new mark that reaches such
  a note takes it into its phrase, and so does `g@`. When you use `g@` on a
  part of a phrase, the rest of the phrase doesn't change. `g@` on each bar
  gives the same loudness as `g@` on the whole phrase. A note whose velocity
  you change after a `g@` counts with its new loudness in the next one.
- When you make a note a step louder or softer (`}` `{`, `+` `-` in the
  velocity lane, `:clip.velocity`) or humanize it, the note stays in its
  phrase, and the step stays when the mark goes.
- A hairpin with no dynamic before it starts from the loudness of the phrase.
- A note that you enter is exactly at the level.
- Notes that you record or import don't change until you write a mark.

`:notation.dyn even` makes the notes as loud as each other. It works on the
notes of the range or the selection, or else on the notes that the dynamic at
the cursor reaches. In the popover, type `\deven`.

| | |
| --- | --- |
| `:notation.quantize`, `=` | quantize to the notation: each note starts where it is written and lasts as long as written (or as marked) |
| `:notation.apply-marks`, `g@` | make the notes play as the marks say again, after the piano roll changed them: each phrase goes to the level of its dynamic and keeps its differences, and staccato and tenuto set the length |
| `:notation.dyn even`, `\deven` | make the notes as loud as each other, at the level that the marks say |
| `:notation.retranscribe`, `g=` | forget what notation decided about the notes (spellings, voices, hands, tuplets): written again from how they play |

An older version of this extension kept the score of a clip written in
notation in `clip.meta.score`, and rendered the notes from it. Without this
extension, the notes of such a clip play and edit as they are. With the
extension, the clip shows as that score said, and the first edit in
notation moves what the score said onto the notes and the clip. The undo
step of that edit takes it back.

## The piano roll beside it

<!-- tags: notation-piano-roll-beside-it -->

The roll edits the same notes. Nothing asks for permission and nothing
refuses an edit, because the roll is a plain MIDI editor. The roll and the
notation view can be on screen together, on one clip and both with
`:setlocal timebind`. Then the note under the cursor of one view has an
outline in the other, which is `⟦ ⟧` in the roll and a `◉` head in the
staff. The views find the note by its id.

## What is written of a MIDI clip

<!-- tags: notation-what-is-written-of-a-midi-clip -->

A transcription (`notation.score`) is between the notes of a clip and the
page. It transcribes the notes into written chords, and each chord knows
which played notes it stands for. The written chords, with the data that
notation keeps, are the score (`notation.midi`). The data that the score does
not show stays in the notes as played, and it is the offset of each note
from its written place, its real length and its velocity.

### How written notes keep their place

A note that you write in notation, or that comes from a file, keeps its
written place (`notation.places`). The rules in the next part, for example
for swing, drift, grace notes and staccato, are only for notes that were
played.

- When notes move together, they keep their rhythm. They move together when
  you split or trim the clip, move or paste a phrase, or make it longer or
  shorter by a ratio of small numbers such as 2 or 2/3. If their new place
  has no value of its own, they go on the page at the nearest 32nd.
- A command that moves notes by the grid moves them on the page too. In the
  piano roll, these are `L` `H`, `>` `<`, `Alt-l` `Alt-h`, `:m`, `:>` `:<`,
  a paste, and a drag that snaps to the grid. So do the commands that make
  other music of the notes, for example reverse, double time and arpeggio.
- A command in the piano roll or in the arrange view counts from the written
  place of a note that plays less than an eighth of a beat from it. The bar of
  a selection and a cut use that place too. So a command writes the same page
  when you humanize the phrase first.
- A paste starts to play at the cursor, and its notes play as far from each
  other as before. On the page it starts at the written place of the note that
  starts at the cursor, or else on the line there. So `xP` changes nothing, and
  a late note that you paste at a beat plays at that beat.
- When the grid swings (`:set swing=58`), the lines that play later are the
  straight lines on the page. You can quantize to the swing and move the notes
  by steps, and the page keeps plain eighths or sixteenths. `>` moves all the
  notes by the same time, so some of them can then play off the lines, and `=`
  puts them back. A note has the sign of a late note only when it is far from
  the line that swings.
- A command for the feel changes only how the notes play. Examples are `=`
  in the piano roll, `:quantize`, a drag with `Shift` or with snap off, the humanize, strum,
  legato, staccato, quantize and swing operators of the `musicops` extension,
  the swing of the drum grid, and `:clip.render` of a clip with such
  modifiers. A note that then plays a beat or more from its place, and at least
  half of its written length, was moved: notation writes it nearer to where it
  plays, by half beats.
- Any other change, for example one of a script or of `:note.set`, or a paste
  at a time that is near no line of the page, is read by its amount. A note
  that goes alone by whole quarter beats, or to a 16th an eighth of a beat away
  or more, was moved there. By any other amount, the
  note stays at its written place. The next command that counts from the
  written places first writes down what the page shows, so the page doesn't
  change by itself.
- A note that plays an eighth of a beat or more from its written place has a
  sign beside its head, which is `»` when it plays late and `«` when it plays
  early (`}` and `{` in ASCII). On the engraved page, the sign is a faint arrow
  over the head, and it isn't printed. A note that starts near its place has
  the same signs when it plays less than half or more than one and a half of
  its written length, and ends an eighth of a beat or more from its written
  end: `»` when it plays longer, and `«` when it plays shorter. `K` says how
  far the note plays from its place, in milliseconds and in beats, and how long
  it plays.
- `=` plays the notes where they are written, and `g=` writes them again from
  how they play.
- A small change of the length does not show either. The note keeps its written
  value while it sounds between two thirds and one and a half times as long,
  for example when you hold it into the next note.
- When you give a note the length of another value in the piano roll, notation
  writes that value: a quarter that you make an eighth is an eighth and a rest.
  A change of less than about a fifth shows only for a note that starts where
  it is written and then lasts whole half beats.
- Any other length is read as the length of a played note.
- The next change that you make in notation keeps the new places and values.
- A modifier of the clip changes what plays and not the page, and the clips of
  a link show one page.
- A project that you saved before notation kept written lengths opens with the
  places as they were, and reads each length from how the note plays. The first
  edit of a note in notation keeps its written length.

### How marks keep their place

The marks, the signs of the bars and the page breaks of a clip stay at their
notes when you edit the clip in another view, because the core moves them with
the notes. They also stay when this extension isn't loaded.

- When you cut a clip with `S`, or move, copy or delete bars with `:m!`,
  `:co!` and `:d!`, each piece keeps its own marks. A slur or a hairpin over
  the cut goes on in the next clip, and the full score draws it once. When
  you delete bars in the middle of a slur or a hairpin, it gets shorter.
- The dynamic, the key and the clef that hold at the cut also hold in the
  right clip. Its page shows them in its first bar. The full score shows the
  dynamic only where it differs from the one before, for example after you
  move the bars.
- When you take such a dynamic away from the right clip, or write another one
  there, the left clip keeps its own.
- Bars that only have the key of the song take the key of the bars before
  them in the full score. If you move such bars after a change of the key,
  write their key with `\k`.
- `J` joins the clips, and the marks are as they were before the cut. A slur,
  a hairpin or a tempo mark that you changed in only one of the clips becomes
  two marks. A dynamic at the end of the first clip gives way to the one that
  the next clip starts with.
- A clip with marks and no notes, such as bars of rest that you cut off,
  still prints its marks in the full score.
- A trim keeps the marks outside the clip, as it keeps the notes there. They
  come back when you make the clip longer. A stretch moves the marks by the
  same ratio as the notes.

### How played notes are written

- Chords and strums: onsets within 35 ms are one chord, in any order.
  A strum or a roll is one chord too, written where it starts. In a strum,
  each string starts up to 70 ms after the last, low to high or high to
  low, while the earlier ones still sound. A strum lasts at most 450 ms. A
  roll slower than 160 ms gets an arpeggio sign with its direction.
- Onsets go on the plainest grid that explains each beat. The grid is the
  beat, its halves, quarters or eighths, triplets or sixths, or fifths and
  sevenths. In 6/8 it is the eighths of the beat, or two or four in its
  time. The transcription chooses the grid for each beat by how well it
  fits against how complex it is. A tuplet must fit better than the
  straight grid by a large amount, and its notes must not be shorter than
  the `finest` value. A tuplet alone among plain duple beats needs a better
  fit again, so a straight part played loosely does not get tuplets.
- Drift: the transcription follows the distance of the player from the
  grid. First it follows it beat by beat, then by a line fitted through the
  onsets around each beat, so a part played ahead of the beat, or a part
  that slows down (a ritardando against the grid), is still written on the
  beat.
- Swing: the transcription recognizes eighths played long-short and
  writes them straight.
- Lengths: a chord lasts to the next onset in its voice when the
  silence before that onset is short, because that silence is articulation
  and not a rest. A note much shorter than that, within a beat, is a
  staccato. A note held into the next note is legato, not a tie. Other notes
  get the value nearest to what was played, by proportion, so a long note
  released early is still a long note.
- Grace notes: a grace note is a note shorter than 100 ms (and a sixth
  of a beat) immediately before a longer note of another pitch. It ends
  before the longer note sounds, and it is not a step of an even run (the
  last note of a fast tuplet).
- Voices: a note held well past the next onset, under (or over) notes
  that move, is a second voice. It has stems down (or up) and its own rests.
- Hands: on a grand staff, the transcription divides the notes of each
  chord between the hands by the recent positions of each hand, so a melody
  that goes below middle C stays in the right hand.
- Tuplets have a bracket with their number. `3` is for triplets, and
  quarter-note triplets over two beats are one bracket. `6` is for a beat
  of sixteenths in sixes. `5` and `7` are for quintuplets and septuplets of
  sixteenths (in the time of four). In 6/8, `2` is a duplet and `4` is four
  eighths in the time of three. A tuplet that you set in notation (`\3`)
  has priority over what the notes suggest. A beat that you set as
  plain has priority too.
- Dots: a note takes one dot or two (a quarter with two dots, then a
  sixteenth) when it starts on a division of the bar and its value
  without the dots ends on one. Otherwise it is written as tied notes.
- Rests merge as the meter divides the bar.
- Notes drawn exactly on the grid (in the piano roll) are written as they
  are, because the interpretation is for played music. A played note can
  land on the grid by chance, because the ticks of a MIDI file allow it now
  and then, and the transcription reads such a note as played. But if the
  notes next to it are also drawn, or notation wrote it, it is written as
  it is.

Each of these behaviors has a setting. The clip keeps the settings in
`clip.meta.notation.settings`:

| `:notation.set` | default | |
| --- | --- | --- |
| `chord` | 35 | ms: onsets this close are one chord |
| `strum`, `strum_span` | 70, 450 | ms between strings of a strum (0 off); its longest |
| `arpeggio` | 160 | ms: a strum this long gets an arpeggio sign (0 never) |
| `triplets` | on | beats may be written in triplets (duplets and quadruplets in 6/8) |
| `tuplets` | on | beats may be written as quintuplets and septuplets |
| `finest` | 0.25 | the shortest duple subdivision, in beats |
| `simplicity` | 1 | how strongly the transcription prefers plain grids (0 to 2) |
| `gap` | 0.3 | a silence shorter than this share of the time to the next onset is articulation |
| `staccato` | on | short detached notes written with a staccato mark |
| `grace` | 100 | ms: the longest grace note (0 off) |
| `swing` | auto | `auto`, `off`, or the long eighth's share of the beat (0.66) |
| `voices` | on | held notes as a second voice |
| `split` | auto | or a pitch: the hands split there |
| `follow` | on | follow the player's drift from the grid |
| `mode` | score | `raw`: every note as played, rounded to `paw.opt.notation_grid` |

`:notation.set` alone lists the settings on a page, with the default of
each setting that the clip changed. `:notation.set swing off` sets one
setting. `:notation.set swing default` forgets it, and `:notation.reset`
forgets all of them. `:notation.raw` (`gR`) shows or hides the raw view,
for a check. The raw view shows every note as it is, rounded to the grid.
It has one chord for each start, and middle C splits the hands.

What you decide stays, also after changes in other views (see
[MIDI is the truth](#midi-is-the-truth)). For a note, that is its voice,
hand, spelling and articulations, and if it is a grace note, and it is also
the arpeggio sign of a strum, notes that are one chord, and a broken beam.
For the clip, it is the tuplets, marks and bars.

Notes that you enter in notation are drawn exactly on the grid, and are
written as they are. A note marked staccato keeps its written length while
it is as short as the mark made it. Notation does not keep a tie. A tied
note is one note, and notation writes it again as the meter divides it.

The page has the following other parts:

- Measures follow the bars of the song. Where the kernel keeps time
  signatures along the song (`paw.time.signature_at`), each bar takes its
  own signature. The page shows the new signature where it changes.
- Clef: treble when the notes stay above A3, bass when they stay below
  E4, and a grand staff when they need both. `:notation.clef bass` sets the
  clef for the part (`treble`, `treble8` for guitar, `bass`, `bass8`,
  `alto`, `tenor`, `grand`, `auto`), and `part.meta.notation` keeps it. A
  clip written in notation keeps the clefs it was written on, where its
  notes would now choose others. For example, a melody taken a little under
  the treble staff stays on it. A clip also keeps a clef change at a bar
  (`\C`, see [Popovers](#popovers)).
- Key: the key of the project (`paw.harmony.project_key`). Modes and minor
  keys take the signature of their relative major. `:notation.key Eb major` sets the key, and
  `:notation.key off` clears it. With a clip open in the view, the command
  writes a key signature from the bar of the cursor (`\k`, see
  [Popovers](#popovers)). The key of the first bar is also the key of the
  project.

  With no key set, the title names the minor key that the music reads in
  (`A minor`, not `C major`). In a song of more than 2000 notes, this
  step is slow, so it runs when the edits pause, and the title changes a
  moment later.
- Spelling: notes of the key take its letters. The other notes lean the
  way the key does. An accidental stays in force to the end of the bar. A
  tied note keeps its accidental across the barline without a sign. A note
  altered in one bar gets a reminder sign in the next bar.
- Stems go by the note furthest from the middle line, or by the voice.
  Beams join eighths and shorter notes within a beat (four eighths in
  half a 4/4 bar, three in 6/8), and within a tuplet, with part beams.
- Tablature: `:notation.tab guitar` puts a tab staff under the notation
  of the part. The other choices are `bass`, `dropd`, `dadgad`, `7string`
  and `bass5`, or the notes of the strings from the lowest
  (`E2 A2 D3 G3 B3 E4`). `part.meta.notation.tab` keeps the choice. The
  command also writes a guitar in its treble clef an octave up. The notes
  of each chord go on different strings within the reach of a hand, and the
  hand moves as little as possible. `meta.notation.string` on a note sets
  its string.
- Lyrics: the page writes the `lyric` of a note under it. The vocal
  clips of the `utau` extension keep their lyrics there.
- Several parts: `:notation.parts` (`zS`) shows a score of every part
  with MIDI over the stretch of the open clip, a staff for each. You edit
  the staff of the open clip. The same command again returns to the clip
  alone. [The score](#scores) shows every part, the parts of a group or
  the parts of a selection. [Parts](#parts) shows the parts.

## Keys

<!-- tags: notation-keys -->

In the notation view, counts, registers, `.`, macros and marks work as
they do in all views. The operators and text objects work on the written
score (see [The grammar](#the-grammar)). The rows of the view are pitches,
so a visual selection, and the single keys of the roll on it, work as in
the piano roll. Every key that edits writes the MIDI of the clip (see
[MIDI is the truth](#midi-is-the-truth)), as one undo step.

<!-- tags: g3 g4 g5 g6 -->

| Keys | |
| --- | --- |
| `h` `l` | back, on to a line of the grid of the chosen value. The lines start at each bar of the song, and from a place between two lines the first step goes to the line next to it |
| `j` `k`, `Ctrl-d` `Ctrl-u` | down, up a line or space; an octave |
| `w` `b` `e` | next, previous note or rest; end of the note |
| `W` `B`, `0` `^` `$`, `gg` `G` | next, previous bar; start of the clip, first note, end; the highest, lowest note's line |
| `:9`, `@9\|`, `'a` | to a bar of the song, or to a mark |
| `zw` `zW` | up to the arrange view at the time of the cursor; and the whole song |
| `]z` `[z` | the next and the previous clip of the part, as notation |
| `Enter` | add a note of the chosen value at the cursor, or take away the one there |
| `x` | delete the note under the cursor |
| `]a` `[a` | go to the next, the previous sign on the staff ([Signs](#signs)). `+` `-` `}` `{` `x` and `K` are for the sign then, until you move |
| `+` `-`, `Ctrl-a` `Ctrl-x` | sharpen, flatten it (a semitone, spelled with a sharp or a flat); a count first is how many |
| `Alt-k` `Alt-j` | move it up, down a step of the key |
| `}` `{` | move it up, down an octave |
| `Alt-l` `Alt-h` | lengthen, shorten its chord by the chosen value, ties included |
| `g.` | dot its chord, or take the dot away |
| `g2` … `g7` | choose the value: 32nd, 16th, eighth, quarter, half, whole (the numbers MuseScore uses) |
| `gd` | dotted values on or off |
| `d` `y` `c` `>` `<` `=` `gl` | operators: delete, yank, change, move later or earlier by the chosen value, quantize the notes to the notation, loop; the others are in [The grammar](#the-grammar) |
| `v` `V` `Ctrl-v`, then `x` `Ctrl-a` `Ctrl-x` `Alt-k` `Alt-j` `}` `{` | on a selection, which takes in the note under the cursor, as Vim's takes the character |
| `:` on a selection | a command for it: the line starts `:'<,'>` (`:'<,'>notation.cresc`) |
| `p` `P` | paste after the note, at the cursor (a bar yanked with `yab`: after, before the cursor's bar) |
| `i`, `a`, `I`, `R` | enter notes at the cursor; after the note; and push later music along; as new pitches for the notes there |
| `gh`, `gp` | hear the cursor's pitch; playhead to the cursor |
| `zi` `zo` | spread the notes out, draw them closer; in the cell view zoomed in, a row for every line and space; on the engraved page, a larger, smaller staff |
| `zg` | the engraved page as one long system that scrolls sideways (the galley), or wrapped |
| `zp` | the engraved systems on pages of paper, under the title and the other texts of the first page (the page view), or without pages |
| `zs` | start a system at the cursor's bar; again, let the bar go where it fits |
| `zj` | keep the cursor's bar on the system before; again, let it go where it fits |
| `:notation.bars-per-system 4` | that many bars on every system; without a number, as they fit |
| `K` | what is under the cursor: the note as written (its value, voice, marks and the dynamic in force), how far it plays from its written place and for how long, and the MIDI note it is, the rehearsal mark, the ending and the tempo of the bar in full, then the clip and the part. In a score it also describes the staff, and says when an edit is for both players of a staff (`a2`) |
| `\n` | back to the window before |
| `:q` `ZZ` `Ctrl-w c` | close the view |
| `Esc` | stay: drop a count, an operator or a selection; with nothing to drop, stop a recording and keep the take |

Note entry (`i`) works as in other notation programs. A letter `c` to
`b` enters that note at the cursor, with the chosen value, and steps on.
The note goes in the octave nearest the note before (within a fourth), and
the key alters it. A capital letter stays, to build a chord (`CEg`).

Notes go on the staff of the cursor, whatever their pitch. On a grand
staff, a note that you take an octave down with the right hand stays on the
upper staff, on ledger lines. `Ctrl-j` and `Ctrl-k` go to the staff below
and above while you enter notes, and in a score they go on into the next
instrument. In normal mode, the line of the cursor decides which staff of a
grand staff it is on, and middle C is the lowest line of the upper staff.
After `Ctrl-j`, `Ctrl-k`, a click or note entry, the cursor keeps its staff
until you move it to another line.

The voice is the voice of the note under the cursor when you press `i`, and
otherwise it is the chosen voice, which is 1 unless `v` or `:notation.voice`
sets another.

Notes replace what that voice had there. If a note cuts into a chord, the
chord keeps the part before, and the remainder becomes a rest. A note
longer than what is left of the bar gets a tie over the barline. Note entry
does not touch other voices or other staves.

A clip on a single staff becomes a grand staff only when you put the cursor
more than three ledger lines under or over the staff, press `i` and enter a
note there, for example a bass under a melody. The ledger lines are those of
the page, so in a transposed part paw counts from the written note, and a
staff where you changed the clef stays one staff. The notes then go on the
new staff. In all other cases, the notes stay on the one staff, on ledger lines,
and replace what the voice had there. For example, the letters `g e a a` on
a sketch of C4 D4 E4 F4 replace all four notes, and a low key of a MIDI
controller does not add a staff.

| Keys | |
| --- | --- |
| `a` … `g`, `A` … `G` | enter a note and step on (with a count, that many: `4d` four D notes); enter it and stay |
| `=` and a value | the value of the next notes and rests, until you type another: `=1` a whole note, `=2` a half, `=4` a quarter, `=8` an eighth, `=16`, `=32`; `.` after the number dots it (`=4.`), a second `.` gives it two dots (`=4..`), `t` makes that value a triplet (`=8t`) |
| `1` … `9` | a count for the next key: `4d` enters four D notes, `3r` three rests, `2Space` steps on two values. The digits right after a value are its count: `=8 7.` is an eighth, then the chord seven more times |
| `.` | enter the last chord (or note) again here, and step on; with a count, that many times |
| `+` `#`, `-` | sharpen, flatten the last note entered |
| `'` `,` | the last note entered an octave up, down |
| `Alt-2` … `Alt-8` | add a second … an octave above the last note entered, in the key, to its chord (`C` `Alt-3` `Alt-3` is a C major triad) |
| `~` | hold the last note entered on by the chosen value, tied where it crosses a beat or a barline, and step on |
| `t` | enter triplets of the chosen value (a triplet of rests is made where there is none, and filled), or plain values again; `=` and another value keeps the triplets. A tuplet that you started is filled first: a value too long for the rest of it is made shorter to fit. A plain value at the start of a tuplet that is already there goes into it when the value is shorter than the whole tuplet. In `I`, values keep their length ([the grammar](#the-grammar)) |
| `Ctrl-j` `Ctrl-k` | go on entering on the staff below, above (with a count, that many staves), and in a score in the next instrument |
| `v` | enter in the other voice (1 or 2); `:notation.voice 3` chooses any of four. A clip that you open starts in voice 1 |
| `R` | enter the last chord (or note) again here, and step on, as `.` |
| `r` `0` | a rest: clear the chosen value and step on (`0` after a digit is a digit of the count) |
| `Space` | step on, and leave what is there |
| `Backspace` | step back and remove what starts there |
| `Esc` | back to normal mode |

## The grammar

<!-- tags: notation-grammar -->

A Vim grammar for music: an operator, then a motion or a text object, with
counts, registers, `.` and undo as in all views. Text objects are parts of
the score (events, measures, voices), not groups of notes in time. Every
operator changes the written score, and so the notes that the score
writes. So `d3ab`, `gUip`, `y2iv` and `.` after any of them are exact, and
each is one undo step. A motion acts in the staff and voice of the cursor.
A visual selection acts in every staff and voice (a block, in its pitches).

In visual mode, `v` then `m` on a note makes a set of that note, and `m` on
other notes adds them or takes them out. `Backspace`, `,`, `]m` and `[m`
change the set as in [the grammar of paw](../../../docs/reference/grammar.md#sets-in-each-view),
and `x`, `+` `-` and the other keys of a selection act on each note of the
set in one undo step. A set holds the notes of the clip of one staff.

<!-- tags: i. a. iv av -->

| Object | `i…` | `a…` |
| --- | --- | --- |
| note `n` | the note under the cursor | with the notes its ties join |
| chord `h` | the chord (`3ih` three) | with its grace notes and ties |
| beat `.` | the beat, in the cursor's voice (`2i.` two) | the beat in every staff and voice |
| bar `b` | what the bar holds, every staff and voice (`2ib`) | the bar itself: `dab` takes it out and the music closes up (with no note after it, the clip gets shorter by the bar, unless the clip loops or a controller plays from there on), `yab` then `p` or `P` puts it in after or before the cursor's bar |
| phrase `p` | the notes under the cursor's slur, else between the rests around it (`2ip`) | with the rests after it |
| voice `v` | the cursor's voice in the bar (`2iv`) | the voice through the score |
| staff `s` | every voice of the staff in the bar | the staff through the score |
| tuplet `t` | the tuplet's notes | the tuplet, rests and all |
| slur `l` | the notes under the slur | and the slur |
| clip `c` or `e` | the whole clip | the whole clip |

The letters are the same in every view: `ic` is the clip and `ih` is the
chord, in the score, the piano roll and the arrange view.

| Operator | |
| --- | --- |
| `d` `y` `c` | delete (chords become rests, notes leave their chords, bars go), yank (a fragment of the score, which pastes as written here and as played in the piano roll), change |
| `>` `<` | move later, earlier by the chosen value, as written: the notes move by as much, with their marks, and what is there gives way |
| `gU` `gu` | up, down a step of the key, and chromatic notes stay chromatic; a count is the steps (`3gUib` a fourth up) |
| `g+` `g-` | up, down a semitone, spelled as the key has it (an octave keeps the spelling); a count is the semitones |
| `g~` | respell each note: G sharp, A flat, G sharp again; E, F flat (`g~in` the note under the cursor) |
| `g(` | a slur over the notes (`g(ip`, `g(3w`; on a slur's start again, taken away; on a selection too). `s` is solo wherever there is a part |
| `g?` | retrograde: backwards, rhythm and pitches, grace notes with their chord; with a count (`2g?ib`) an inversion about the first note, in the key |
| `gq` | tidy: spelled as the key has it, beams as the meter has them, values and ties written again as the meter divides the bars |
| `!` | filter: asks for a filter, `reverse`, `transpose 12`, `rhythm 1/8`, or any shell command, which reads the music a line an event (`1/4 C4 E4`, `1/8 r`, lengths as parts of a whole note) and writes it back so: `!ib tac`, `!ip sed s/D4/G4/`. A shell command needs a build of paw with `processes` (`paw.ext.build_has`), and the named filters work in every build |
| `=` `g=` `gl` | play as written, write again from the playing, loop |

| Motion | |
| --- | --- |
| `f` `F` + letter | to the next, previous note of that name in the voice (`2fe`); with an operator the note found is taken in, as Vim's `df` |
| `t` `T` + letter | to the note before (after) it |
| `;` `,` | the last `f` `F` `t` `T` again, the other way |
| `]f` `[f` | the next, previous phrase: a note after a rest |
| `]v` `[v` | the next, previous voice (then the next staff's); note entry goes into it |
| `Ctrl-j` `Ctrl-k` | the staff below, above |

`i` writes over what is there in its voice, and MuseScore and Dorico do the
same by default. `I` pushes later music in the voice along by what you
enter, over barlines, which is the Insert of Dorico. In the middle of a
tuplet, the notes after the cursor go on in a tuplet of their own, one tuplet
later, and the next notes that you enter fill the rests between. A value that
is too long for the rest of the tuplet keeps its length in `I`, tied over the
end of the tuplet, and the later notes move by that length. A plain value at
the start of a tuplet keeps its length too, and moves the tuplet. During
entry, `Insert` toggles between the two modes.

`r` and a letter change the note under the cursor to the nearest pitch of
that name, and keep its rhythm. On a chord, they change the top note.
`3rc` changes three chords.

`R` is re-pitch mode. Each letter makes the next chord of the voice that
note, and keeps the rhythm, and a capital adds a note to the chord. You can
copy a rhythm, then press `R` and type the letters. In this view,
`R` is not record.

The badge of insert mode shows `INS`, `PUSH` or `REPITCH`, and
a tuplet or grace note that comes next. The mode pill of the status line
shows `INSERT`, `PUSH` or `REPITCH`, and `INS`, `PSH` or `RPT` on a
screen under 80 columns.

### A MIDI controller in insert mode

In every insert mode (`i`, `a`, `I` and `R`), the keys of a MIDI controller
enter notes, and no setup is needed. The note has the pitch that you play,
written as the key of the music spells it: in F major, pitch 70 is Bb. The
controller does not enter notes while the song plays or records.

| On the controller | Effect |
| --- | --- |
| A key | enters a note of the chosen value at the cursor. In `R`, it changes the pitch of the next chord and keeps its rhythm. In `I`, it pushes the later music along. |
| More keys while one is held | join the chord |
| The last key released | steps on by the chosen value |
| The sustain pedal, no key held | a rest of the chosen value (`0`) |
| The sustain pedal, keys held | ties the chord: it holds on by the chosen value (`~`) |
| A control from `:step.learn` | its action: `rest`, `tie`, `back` (`<BS>`), `dur.1` to `dur.32` (the value), `dot`, `triplet`, `octave.up`, `octave.down`, `again` (`R` in insert mode) and `finish` (`Esc`) |

The whole insert is one undo step, as with the letters. See
[How to enter notes from a MIDI keyboard](../../../docs/how-to/enter-notes-from-a-midi-keyboard.md)
for the controls.

| Keys in insert mode | |
| --- | --- |
| `/`, `//` then a letter | a grace note before the note at the cursor: an acciaccatura, an appoggiatura |
| `Ctrl-t` | a tuplet to enter: `3` (three in the time of two), `5` (in four), `5:4`, `2:3`, `off` |
| `Ctrl-o` | one command of normal mode, then back to note entry; `Esc` before the command cancels it |
| `Ctrl-r` and a register | paste it at the cursor and step past it (`Ctrl-r "`) |
| `Tab` | take the suggestion `paw.complete` shows as ghost notes; in normal mode `3 Tab` takes three notes or chords of it (with none shown, `Tab` is the next view) |

The Ex commands `:s`, `:g` and `:d` over notes change the notes of the clip
as they do in the piano roll, and the score shows the change. `:%s/c4/db4/g` raises
the C4s a semitone, spelled as the key has it. `:g/e4/d` deletes the E4s, and
`:g/e4/notation.sign up` puts an up bow on their chords.

The following keys work on the written chord under the cursor. Its notes
move and get longer by the written amount, whatever their played lengths:

| Keys | |
| --- | --- |
| `L` `H` | move the chord later, earlier by the chosen value, with its grace notes and marks; what is there in its voice gives way |
| `Alt-l` `Alt-h` `g.` | its written length longer, shorter, dotted, ties included |
| `X` | delete the chord: a rest (`x` deletes the one note) |
| `=` | an operator: the notes quantized to the notation, start where they are written and as long, for example `=in`, `=ib`, or on a selection |
| `g=` | an operator: what notation decided about the notes forgotten, the bars written again from how they play |
| `gV` | the note (or the chord) into the other voice, and enter in that voice |
| `gH` | the chord onto the other staff of a grand staff, in a voice free there |
| `gs` | arpeggio sign up, down, none; on a selection, the chords one chord (a strum) |
| `gG` | the chord a grace note of the next (its time goes to the chord before), or the chord's grace notes become notes again |
| `gb` | break the beam before the chord, or join it |
| `g'` `g>` `g_` `g^` | staccato, accent, tenuto, marcato on the chord (or a selection), and played so. Again, the sign goes. The other signs are in the popover `\a` ([Signs](#signs)) |
| `g(` | on a selection: a slur, the notes played legato (it is the slur operator: `g(ip`) |
| `Alt-l` `Alt-h` | on a selection: each chord longer, shorter by the chosen value |
| `gR` `zS` | the raw view; several parts |

`:notation.quantize` quantizes the whole clip to the notation.
`:notation.retranscribe` writes it again from how it plays.
`:notation.transpose 2` moves the chord under the cursor up two semitones,
spelled by the key (`-1 steps` moves it a step of the key down).

Every `notation.*` command that works on notes or puts marks takes a range
in front, as in Vim. `:'<,'>` is the last selection (what
`:` types from visual mode), `:5,8` is bars 5 to 8, and `:5` is bar 5.
Examples are `:5,8notation.transpose 2`, `:'<,'>notation.slur`,
`:9notation.dyn p`, `:1,4notation.repeat` (both signs around bars 1 to 4)
and `:5,8notation.quantize`. The following commands take a range: `sign`, `line`, `dyn`,
`cresc`, `dim`, `slur`, `text`, `repeat`, `quantize`, `apply-marks`,
`retranscribe` and `transpose`. The commands that the popovers run take
one too: `tempo`, `meter`, `key`, `clef`, `bar`, `rehearsal`, `chord`,
`lyric`, `orn`, `tech`, `interval`, `tuplet` and `voice`.

A range that is outside the clip changes nothing, and paw says which bars
the clip has. In the full score, the command goes to the clip of the same
part that holds the bars. At the end of the clip, after its last bar,
paw refuses a time signature, a key, a clef, a rehearsal mark, a start
repeat and an ending, because there is no bar for them yet.

| Command | |
| --- | --- |
| `:notation.open` | show the clip under the cursor as notation (as `:notation`) |
| `:notation.value eighth` | the value of the notes that you enter (`g2` … `g7`) |
| `:notation.sign up` | a sign on the chord or the range ([Signs](#signs)): `accent`, `up`, `f3`, `breath`, `fall`. `count=4` at the end is for the next four chords, and `off` takes the signs away |
| `:notation.line 8va` | a line of the staff over the range, or to the end of the bar: `8va`, `ped`, `gliss`, `tr~`. `count=4` goes over the next four chords, and `off` takes the lines away |
| `:notation.sign-change 1` | the next sign of its kind in place of the sign under the cursor, or a number one higher (`+`); `-1` the one before (`-`) |
| `:notation.sign-move 1` | the sign under the cursor half a space up; `-1` down |
| `:notation.sign-second 1` | the second value of the sign under the cursor one step up, or the sign half a space up when it has none (`}`); `-1` down (`{`) |
| `:notation.sign-delete` | take the sign under the cursor away (`x`) |
| `:notation.orn tr` | an ornament or a pause: `tr`, `mordent`, `prall`, `turn`, `trem`, `fermata`, `breath`, `off` |
| `:notation.tech pizz.` | a playing technique, written: `pizz.`, `arco`, `con sord.`, `off` |
| `:notation.bar :\|` | a barline at the cursor or the range's end: `\|\|`, `\|.`, `\|:`, `:\|`, `:\|:`; endings `1.` `2.` over the range; `off` |
| `:notation.meter 6/8` | the time signature from the cursor's bar, the music written again in its bars (`3+3+2/8`, `C`) |
| `:notation.trim` | take the empty bars from the end of the clip; in the full score, of every staff, up to the last bar that holds something on any staff. A controller holds its bar, and a clip that loops keeps its length. When no bar goes, the message says what the last bar holds |
| `:notation.rehearsal` | a rehearsal mark at the cursor's bar (the next letter), and a mark of the song with that name |
| `:notation.chord Cmaj7` | a chord symbol at the cursor (`G/B`, `N.C.`, `off`) |
| `:notation.lyric la-` | a syllable under the note at the cursor; `verse=2` for the second verse |
| `:notation.interval 3` | a note an interval above (`-6` below, `m3`) each chord of the range |
| `:notation.tuplet 3` | the beat or the range as a tuplet (`5:4`); on a tuplet, `off` gives plain values; in insert mode, enter in it (`off` plain) |
| `:staff.bars-per-system 4` | in the part shown, that many bars to every system; without a number, as they fit |

`:notation.dyn mf` puts a dynamic at the cursor (`pppppp` to `ffffff`, `off`), and
it moves the velocities of the notes from there to the next dynamic to its
level, and keeps their differences (see [Loudness](#loudness)). `:notation.cresc` and `:notation.dim` put a hairpin over the
selection or range, or to the end of the bar, and the hairpin ramps the
velocities to the next dynamic.

`:notation.slur` puts a slur over the selection. The slur goes from the first
to the last note of its own voice there. `:notation.text Allegro` writes text above the
staff (`off` takes it away), and `:notation.repeat start` (`end`, `off`) puts a repeat sign at
the bar of the cursor.

The slur, the text and the repeat sign are only written: the timeline of
the song plays as it is. A staccato makes a note half its written length,
and a tenuto all of it. An accent makes a note 20 louder, and a marcato 30.
Each mark writes the MIDI when you write the mark, and after that the notes
are free to change (see [MIDI is the truth](#midi-is-the-truth)).

A note that you enter or paste in notation gets the loudness that the
marks ask for where it lands, which is the dynamic in force, the ramp of a
hairpin there, or the push of an accent. A note that you move to another
dynamic gets its level and keeps its own difference. A note that stays under
the same marks keeps its velocity, and a note that no edit touched never changes, so
a notation edit at one place leaves a piano roll edit at another place
alone.

To make MIDI agree with the marks again, use `:notation.apply-marks`. With
a range (`:5,8notation.apply-marks`) or on the selection, it writes what
the marks ask for into the notes in that part, as one undo step. `g@` with
a motion or selection (`g@ib`, `vjg@`) does the same with a prompt. While
the prompt is open, you hear the change, and the page shows it in the
accent color. `Enter` writes it, and `Esc` leaves nothing.

A second run has no effect (an accent does not add twice).

## Signs

<!-- tags: notation-signs -->

A sign is a row of one table, which gives its words, its form in cells and
on the page, its MusicXML and LilyPond, and what it plays. You type a sign by
its word in the popover for its place: `\a` for a sign on a chord, `\L` for a
line over notes, `\d` for a dynamic and `\p` for a playing technique. `Tab`
lists the words with their meaning, and a few letters are enough to find one.

| Signs | Popover | Words |
| --- | --- | --- |
| articulations | `\a` | `staccato`, `spiccato`, `portato`, `staccatissimo`, `tenuto`, `soft accent`, `accent`, `marcato`, `stress`, `unstress` |
| ornaments | `\a`, `\o` | `tr`, `mordent`, `prall`, `turn`, `inverted turn`, `vertical turn`, `haydn`, `trem` with its strokes (`trem2`) |
| pauses | `\a`, `\o` | `fermata` (also `short`, `long`, `very short`, `very long` after it), `breath`, `caesura` |
| strings | `\a` | `down`, `up` (a bow), `harm`, `open`, `thumb`, `snap`, `stopped`, `finger` and its number (`f3`, or `f135` for a chord), `string` and its number |
| wind | `\a` | `double tongue`, `triple tongue`, `fall`, `doit`, `scoop`, `plop` |
| arpeggios | `\a` | `arp`, `arp up`, `arp down`, `arp bracket` |
| heads | `\a` | `x`, `diamond`, `slash`, `triangle`, `circle x` |
| lines | `\L` | `8va`, `8vb`, `15ma`, `15mb`, `ped`, `ped line`, `ped bracket`, `tr~`, `gliss`, `slide` |
| dynamics | `\d` | `pppppp` to `ffffff`, `sf`, `sfz`, `sffz`, `fz`, `rf`, `rfz`, `fp`, `pf`, `sfp`, `niente` |

A sign replaces the other sign of its kind on the chord, for example an up bow
replaces a down bow. To take a sign away, go to it and press `x`, or type `off`
in its popover. `\Loff` takes away the lines, the slurs and the hairpins at the
cursor, or those of the selection.

Some words take a value after them:

| Typed | Writes |
| --- | --- |
| `\a` `tr flat` | a trill with a flat over it, also `natural` and `sharp`; the line `tr~` takes the same words |
| `\a` `fermata 2.5` | a pause that holds its note two and a half times as long; without a number, each kind of fermata has its own usual length. The number is kept with the score. The page and the files do not show it, and the song does not wait for it yet |
| `\L` `gliss staff=2` | a slide from the chord at the cursor to the next chord of the second staff; `slide` and `slur` take it too |
| `\L` `8va count=3` | a line over three chords |

A breath and a caesura stand on the top line of the staff. When a beam goes over
their place, they stand above the beam.

A fermata, a breath and a caesura also go on a rest: put the cursor on the
rest and type the sign as on a chord. A note that you write in place of the
rest takes the sign. When you delete rests with `d`, their signs go too, and `p`
puts them back.

When no sign has the word that you typed, the popover names the nearest one, or
the popover that has it.

A staff has one octave line at a time. When a second one starts under the
first, the first ends there. When a staff has two voices, the signs of
the lower voice go below it.

`]a` and `[a` go to the next and the previous sign on the staff of the cursor,
and a count goes further. The message names the sign, and the sign has the
color of the cursor. The keys are then for the sign:

| Keys | |
| --- | --- |
| `+` `-` | the next, the previous sign of its kind (a staccato, a spiccato, a portato), or a number one higher, one lower |
| `}` `{` | the second value of the sign: the accidental of a trill, or how long a fermata holds. A sign with no second value goes half a space of the staff up, down |
| `x` | take it away |
| `K` | what it is, what it plays and how to change it |
| `.` | do the last change of a sign again, on the sign under the cursor |

`:notation.sign-move 1` moves any sign half a space up, also one that has a second
value, and `-1` moves it down. A motion returns to the notes.

Under an octave line, the notes are drawn an octave away and sound where they
sounded. The cursor, a click and the letters of insert mode go by the staff as
it is drawn.

A project of an older paw can have ornaments that this one does not read. When
you open such a clip, one message gives their number and the clips and bars that
have them. Write them again with `\a`.

An extension adds a sign with `require("notation.signs").put(name, row)`, and
the sign is in the popover, in the cells, on the page and in the files. When
the extension is gone, a score that has the sign keeps it and shows its name in
the color of an error.

## Popovers

<!-- tags: notation-popovers -->

You write all that is not a note with a popover, as in Dorico, in the
shape of a Vim prompt. The local leader (`\`, option
`paw.opt.localleader`) and a letter open a prompt of one line at the
caret. In visual mode, the popover is for the selection. In insert mode,
`Ctrl-o` comes first (`Ctrl-o \d`), and note entry continues after it.

`Tab` completes, and shows the meaning of each choice. `Up` and `Down` go
through what you typed before in that popover. While you type, the page
shows what the popover would write, in the ink of the accent color, and you
also hear it as a trial (`paw.audition`). The line tells what the popover
would do, or why it cannot. `Enter` writes it as one undo step, and `Esc`
leaves no trace.

Each popover is an Ex command with what you typed after it. If there is a
selection, the command runs with its range: `\d` `mp<f` on a selection
runs `:'<,'>notation.dyn mp<f`. Then `.` writes it again at the cursor, `@:`
runs the line again, and a macro records it. `:5,8notation.dyn p` and
`:9notation.tempo rit.` do the same without the popover. `\.` opens the
last popover again, with what you typed in it.

| Keys | Popover | Accepts | Writes |
| --- | --- | --- | --- |
| `\d` | dynamics | `mp`, `sfz`, `fp`, `p subito`, `mp<f`, `<`, `>`, `niente<`, `off` | a dynamic at the cursor (the start of the selection); a hairpin over the selection, or to the next dynamic when there is no selection, and the dynamic it reaches. `sfz` `sf` `fz` `rfz` accent the notes there, `fp` `sfp` are loud there and soft after |
| `\t` | tempo | `Allegro q=132`, `q.=60`, `Andante`, `rit.`, `accel.`, `a tempo`, `off` | a tempo mark, and the tempo of the song from there ([Tempo marks](#tempo-marks)); a word alone has its tempo (Allegro 132) |
| `\m` | time signature | `6/8`, `3/4`, `3+3+2/8`, `C`, `¢` | the song's signature from the cursor's bar: every note stays where it is and is written in the new bars, tied over the new barlines; a grouping (`3+3+2/8`) and `C` `¢` kept with the clip |
| `\k` | key | `Eb`, `f#m` (a small letter is minor), `D dorian`, `off` | a key signature from the cursor's bar, for every part of the song, or of the subproject that you are in; in the song, when no part begins before that bar, the project's key too |
| `\C` | clef | `treble`, `bass`, `alto`, `tenor`, `treble8`, `bass8` | a clef change at the cursor's bar on its staff (for both players of a staff that two share); in the first bar of the part, the part's clef |
| `\b` | barlines, repeats, endings | `\|\|`, `\|.`, `\|:`, `:\|`, `:\|:`, `1.`, `2.`, `off` | at the cursor's barline (the one before the bar when the cursor is at its start, else after it); an ending over the bars of the selection; `off` takes away each sign of the bar or the selection, and the one of the barline before the cursor, and names what it took away. `:\|:` writes nothing when no clip holds the bar after the barline. The signs go to every part of the song, or of the subproject that you are in |
| `\X` | text | `dolce`, `Solo` | text over the staff |
| `\r` | rehearsal mark | `A`, `Intro`; Enter alone writes the next letter | a boxed mark at the bar, and a mark of the same name in the song |
| `\q` | chord symbols | `Cmaj7`, `G/B`, `F#m7b5`, `N.C.` | over the staff; `Space` writes it and goes to the next beat, the prompt still open; `Tab` offers first what the notes there sound (`paw.harmony`) |
| `\l` | lyrics | a syllable; `Space` the next note, `-` a hyphen, or on an empty line a held vowel (as `_` does there), `_` between two words that one note sings, as in `no_ad`; `verse=2 ` first for verse 2 | under the note at the caret (from a rest, the next note), and on to the next of its voice; after the last note, paw takes no more syllables and says so |
| `\i` | intervals | `3`, `-6`, `8`, `m3`, `M6`, `P5` | a note that far above the top (below the lowest) note of each chord of the selection, in the key |
| `\3` | tuplets | `3`, `5`, `5:4`, `7:8`, `off` | the beat at the cursor (or the selection) as that tuplet; on a tuplet, `off` gives plain values again; in insert mode, the notes entered next |
| `\v` | voice | `1` to `4` | the voice of the notes that you enter; with a selection, its chords moved into it |
| `\a` | signs | `up`, `harm`, `f3`, `breath`, `fall`, `x`, `arp up`, `off`, and each other [sign](#signs) of a chord | on the chord, or on each chord of the selection |
| `\L` | lines | `8va`, `8vb`, `15ma`, `15mb`, `ped`, `ped line`, `gliss`, `slide`, `tr~`, `slur`, `<`, `>`, `off` | a line of the staff over the selection, or to the end of the bar; `gliss`, `slide` and `slur` go to the next chord, and `staff=2` after them to the next chord of that staff; `off` takes away lines, slurs and hairpins |
| `\o` | ornaments | `tr`, `mordent`, `prall`, `turn`, `fermata`, `trem`, `breath`, `off` | the ornaments and the pauses of `\a`; a fermata holds its note's whole value, and it is drawn over the last note when the chord is tied |
| `\p` | playing techniques | `pizz.`, `arco`, `con sord.`, `sul pont.` | text at the cursor (written only) |
| `\.` | the last popover again | | with what was typed in it |

### Tempo marks

A tempo mark writes the tempo of the song, so the song plays what the page
prints. When you write, change or delete a tempo mark, paw changes the tempo
at that mark in the same undo step. It also changes the marks that depend on
it: a ramp that ends or starts at the mark, and an `a tempo` that goes back to
its tempo. The tempo everywhere else stays as it is. The order in which you
write the marks makes no difference.

| Mark | Tempo |
| --- | --- |
| `Allegro q=132`, `Andante` | The tempo holds from the mark. |
| `rit.`, `accel.` | The tempo ramps from the mark to a fifth slower or faster. With a selection or a range (`:5,8notation.tempo rit.`), the ramp ends with it. Without one, it ends at the next tempo mark, or at the end of its bar when no mark comes after it. |
| `a tempo` | The tempo goes back to the tempo from before the `rit.` or `accel.`. |
| Words with no tempo (`Misterioso`) | The tempo goes on, and a ramp before the words ends there. |
| `off` | The mark goes, with the tempo that it wrote. A tempo that you changed, and the tempo of a mark from an older project or from a file, stays in the song. |

- A ramp never goes past the next tempo mark or the next tempo change of the
  song, and that mark or change keeps its own tempo. When the next tempo is
  slower than the end of a `rit.`, or faster than the end of an `accel.`, the
  ramp goes to that tempo.
- A beat of the score has one tempo mark. If another instrument has a tempo
  mark on the same beat, the new mark replaces it.
- Tempo changes from `:tempo` and curves that you draw stay where they are. A
  mark on the same beat covers such a change, and the change comes back when
  you delete the mark.
- If you change the tempo at a mark with `:tempo`, the mark keeps its text and
  your tempo plays. An edit of another mark never writes over it. When your
  change is on a mark that depends on the edited mark, the message names it,
  for example `the rit. at 3.1.00 keeps the tempo that you gave it`. To play
  the tempo of the text again, write the mark again.
- The marks of an older project or of a file can have a tempo that paw did not
  write from them. An edit of another mark leaves that tempo, and the message
  says that the mark `keeps the tempo that the song has there`.
- When `off` leaves a ramp or a tempo in the song, the message gives its values
  and the commands that take it away, for example `:tempo.ramp 3.1 off` and
  `:tempo.remove 4.1`. An `a tempo` further on can then play another tempo. The
  message names it with its old and its new tempo.
- When you move a clip in the arrange view, its marks go with it, but the tempo
  that they wrote in the song stays behind. The next edit of a tempo mark moves
  it to the new place of the marks. `:m!` moves the tempo with the bars.
- When you delete a clip, the tempo that its marks wrote stays in the song.
  `:tempo.remove` and `:tempo.ramp` take it away.

The letters are the letters of Dorico, where the letter of Dorico is not a
note name. They are on the local leader (`\`), not on the leader (`<Space>`), so
the leader keeps its meaning in the notation view. There, as in all views,
`<Space>dd` is the devices view, `<Space>mm` the mixer, `<Space>vs` the session view and `<Space>vp`
the piano roll. `<Space>l` starts the keys of the language servers (`<Space>la`, fixes and actions) and
`<Space>m` the keys of the mix, as in all views. The clef is `\C` and text is `\X`. `\.`
repeats the last popover.

`paw.opt.localleader` changes the local leader. A key of a view of your
own that would be on a leader key of the whole program belongs on
`<localleader>` too. The check of the key rule tells you so.

The prompt shows under the system of the caret, in the terminal, in a
window, and on the pixel surface of a terminal, so what it previews stays
in sight. It shows only there, and the status line of the window does not
repeat it. Before you type, it shows dim examples of what to type, and `Tab`
offers the choices.

## The staff in cells

<!-- tags: notation-staff-in-cells -->

Where the terminal cannot show pictures (tmux, a plain terminal, a remote
shell), paw draws the staff in text cells. It uses characters that every
common monospace font has (DejaVu Sans Mono, JetBrains Mono, Fira Code,
Noto Sans Mono). The staff lines are unbroken from the clef to the end of
the system, and the barlines join them (`┬ ┼ ┴`). A grand staff has a
brace. Heads are two cells wide, filled (`██`) or open (`()`). Stems go up
from the right side and down from the left side, with flags (`╲ ╱`) or
beams (`━`) at the tips.

Dots come after the heads, accidentals come before them, and ledger lines
go through or under them. Rests look like rests. The whole rest is under
the fourth line and the half rest sits on the third (`▄▄` `▀▀`). The
quarter rest is a zigzag (`╲ ╱ ╲`), an eighth rest is a `7`, and a
sixteenth rest is two.

Ties and slurs are arcs (`╰──╯`, `╭──╮`), and tuplets are a bracket with
their number, over the notes when they have syllables. Notes move apart so
that no syllable runs into the next one of its row, and a stem or a beam
never covers a word. Dynamics and hairpins are under the staff (between the
two staves of a grand staff). A hairpin continues over barlines to its end.
The prompt of a popover opens under the staves, or under the staff of the
cursor when the panel scrolls, so a dynamic that it previews stays in
sight.

Lyrics are under the staff, a row for each verse, with the same hyphens and
lines as on the engraved page: `fiam - ma____`. When two voices of a staff
sing words of their own, the rows of the second voice are under those of the
first.

At the usual zoom, the staff is dense. Each line has a row and each space
is between two rows, so a staff takes five rows, and a grand staff takes
eighteen, with room for two ledger lines and the stems. A head in a space
covers the rows on each side (`▄▄` over `▀▀`, an open one `╭╮` over `╰╯`).
`zi` spreads the staff to a row for every line and space, nine for each
staff, which is easier to read, and the pointer can reach the spaces. `zo`
returns to the dense staff.

With `paw.opt.ascii`, the staff is open and in
plain ASCII (`-` `|` `+`, heads `@@` and `()`, `#` `b` `n`, the treble
clef `&`, the bass clef `?:`, a C clef `B`). A clef or key that
changes inside a system shows at the bar, and the clef is smaller.
Naturals cancel the old signs of a key.

The accidentals `♯ ♭ ♮` are the one exception to the common set, because
Fira Code and JetBrains Mono do not have all of them. Terminals then take
them from a font that has them (DejaVu Sans Mono or Noto Sans Mono, which
nearly every system has), and they stay one cell wide.

### The rows of a staff

Each staff of a system gets the rows that it needs, so no sign covers a
note or a syllable. A staff has its lines, and rows above and below them
for ledger lines and stems. Above the lines, it gets more rows for notes
that go higher, and then for its bar numbers, its marks and the name of
its instrument. Below the lines, the order from the top is the low notes,
a row for each verse of lyrics, and one row for dynamics and hairpins.
Stems that go down from the last staff get rows too.

When more than one system fits in the panel, paw shows them one under the
other. In a panel that is lower than one system, it keeps the rows of each
staff and scrolls up and down, as Vim scrolls a file:

- The cursor is always on the screen, and so is its staff. When the panel is
  lower than one staff, its five lines are. The one exception is a cursor
  that is very far above or below its staff. When the panel cannot show both,
  the view follows the cursor.
- Both staves of a grand staff stay together when they fit.
- One staff above and one below stay in sight when they fit, so you see
  what comes next.
- The view moves only when it must, and it starts at the top of a staff.
- A click on a staff that is wholly in sight does not scroll.
- When the view scrolls past the row of bar numbers, that row stays at the
  top of the panel. A panel that cannot hold the staff of the cursor and one
  more row does not keep it.

On the row of bar numbers, each thing comes after the one before: the bar
number, a new time signature, a rehearsal mark, an ending, and the tempo.
A bar number stands at its bar or it is not drawn. It never moves to
another bar. A bar is as wide as its number and the shortest form of each
of its signs need.

A sign can run on into the next bar when that bar has no sign of its own.
A sign that is too long for its place loses text, and `…` (`~` in ASCII)
stands for what it loses. A tempo keeps its metronome mark (`♩=120`) before
its words, and before the words of a rehearsal mark. A sign with no room at
all is the `…` alone. `K` on the bar gives each sign in full.

A name of an instrument that would be above the panel is written on its
first staff that is in sight. A panel too low for both staves of a grand
staff shows only the staff of the cursor.

## The engraved page

<!-- tags: notation-engraved-page -->

In a window, and on the pixel surface of a terminal that shows images, paw
engraves the staff with the SMuFL font Leland. It uses the note heads,
clefs, accidentals, flags, rests and marks of the font. The engraving
defaults of the font set the thickness of staff lines, stems, beams, ties
and slurs. Stems attach where the font says.

Each line is on whole pixels. The staff space is a whole number of pixels
(`zi` `zo` step through 6 to 24). On a terminal it is a third of the height
of a cell (9 px in a 27 px cell). So the staff of one hand fits in five or
six rows, as in the cell view.

On a terminal, each measure is a whole number of columns wide and each
system is a whole number of rows high. The drawing tells where the
barlines are, so paw sends the page to the terminal as images cut at
barlines, and an edit sends again only the measure that it changed.

Behind Bars (Gould) is the reference for the details. Beams slope by not
more than a staff space. They sit on, straddle or sit under a staff line,
and they stand apart by the beam spacing of the font, on whole pixels. Ties
are flat and near the heads, on the side away from the stem.

The upper
notes of a chord tie up, and its lower notes tie down. A longer tie rises a
little more, to a maximum of 0.6 of a space. Slurs are rounder.

Ties and slurs are thicker in the middle. The accidentals of a chord stand
in columns. A tuplet under a beam of its
own has only its number, past the beam. All other tuplets have a bracket
from the first head to the last, clear of the stems and what is on them.

With two voices on a staff, a rest moves out of the way of the notes of the
other voice. A bar where only one voice has notes shows no rests of the
other, and its stems go as if the voice were alone on the staff.

Two voices share a head only when it is the same for both: the same pitch, the same kind
of head and the same dots. In other cases, such as a half note and a quarter
on one line, or C sharp and C, the head of the lower voice stands to the
right. The dots of a voice are after its own heads, and each dotted note has
one. When the two heads have different signs, such as C and C sharp, each head
shows its own. The accidentals of both voices stand in the same columns.

A new time signature, a new key and the dots of a repeat have room of their
own between the barline and the first note. The clef, the key and the time
come before the sign of a start repeat. An accent (`>` or `^`) is outside
the staff, and a dot or a line is in one of its spaces, clear of the heads and
the ledger lines.

The strokes of a tremolo cross the stem, and the stem of a
note with a flag gets longer for them. On a whole note, they are over or under
the head.

A lyric gets the room that it needs: paw spaces its note so
that syllables do not touch. paw prints the words, and never the signs that
say how they are sung:

| Sign in a lyric | What the page shows |
| --- | --- |
| `twin-`, then `kle` | a hyphen in the middle between the two syllables, also over notes that have no lyric, and more of them when the gap is wide |
| `-`, `+`, `+~`, `+*` or `_` alone | one line from the syllable before to the last note that holds it, or the hyphens of a word that goes on |
| a syllable on a tied note | the line too, up to the last note of the tie |
| `te_` | the line too, over the notes after it that have no lyric |
| `la_e` | two words sung on one note, joined by a tie: `la‿e` |
| `la[l a]` | `la`: the text in `[ ]` is for a singer |

A line or a hyphen that does not end on its system goes on in the next one.

A placer puts the items outside the staff. Each staff of a system has a
skyline (`notation.skyline`), which is the outline of its notes, stems,
beams, flags, accidentals, ledger lines, articulations, ties and tuplets,
seen from above and from below. The placer puts items against it, nearest
first. The items are slurs, the bar number, lyrics, dynamics and hairpins,
text, and the kinds that other features add (chord symbols, rehearsal
marks, tempo text). Each item is clear of all the items before it, and then
becomes part of the outline.

The first bar has no number. Flats and sharps in chord
symbols and in the names of instruments are signs of the music font: `Bb7`
shows a flat. The bracket of an ending is one piece over all its bars, with a
hook at its end where the music goes back.

The dynamics and hairpins of a system stand on one line along it (the
magnetic layout of Sibelius). The line is under the staff, or over it on a
staff with lyrics (Gould). A hairpin continues over barlines and systems.
It stops short of a dynamic at each end, and at the next dynamic inside it.
The space between the staves of a system, and the height of each system,
is what their skylines need, so nothing overlaps. For example, a grand
staff with dynamics between its hands gets more space only there.

A slur goes under the heads when every stem under it points up, and
otherwise over them. In two voices, the slur of the upper voice is over, and
the slur of the lower voice is under, also from a grace note. A slur belongs
to the voice of the cursor's note. The ends of a slur are half a space from
the end notes, at the heads or past the stems.

A slur is as round as its length asks, and rounder where the notes under
it need it. Where a slur cannot be rounder and still look correct, its ends
rise, each for what is near it. When one slur is inside another, the placer
places the inner slur first. A slur over a system break has two parts, and
the second part starts after the clef and key.

A quarter note takes 3.5 staff spaces, and a value twice as long takes 1.45
times the room (the options `note-spacing` and `note-spacing-ratio` of the
[style](style.md)). Where the values of two staves cross, the shorter ones
set the room. The notes also stand as far apart as their signs need:
accidentals, dots, flags, grace notes and arpeggios on one staff, the
syllables of a verse, the dynamics under a staff and the chord symbols over
it. Signs on two staves never push each other.

A system gets its width from the room between its notes and never from the
room that signs need. So a quarter is as wide in each bar of a system, and a
bar with many signs takes its room from the calm bars beside it. Words at the
end of a system, such as a tempo, move left to stay on the page.

The breaker divides measures into systems over the whole clip at once
(`notation.breaks`). It does not fill one system at a time, but finds a
total fit, as Knuth and Plass describe.

The cost of a system grows with the square of how far its bars stretch, so
all systems share the stretch. The bars can also move together a little, to
0.85 of the room between notes, when one more bar then fits. No
system stretches past twice the own width of its bars while another way
exists. A bar stands alone on a system only when all other ways are
worse. Every system but the last fills the width, and the last does too
when it is three quarters full.

`zs` starts a system at the bar of the cursor, `zj` keeps that bar on the
system before, and `:notation.bars-per-system 4` sets the count. The clip
keeps these (`clip.meta.notation.layout`, each break at the beat of its
bar), and undo works on them as on any edit. The cell view of the terminal
breaks the same way, in whole cells. A tie into a new system starts after
the clef and key, and has the length of a tie.

The ink is the foreground color of the terminal (the text color of the
window). Staff lines are lighter. The selection, the cursor, suggestions
and diagnostics take the accent colors of the theme. Light ink on a dark
page is a little thinner, because it looks heavier.

The page is systems wrapped down the screen. With `zg`, it is one long
system that scrolls sideways (the galley). The galley keeps the start of
the system at the left. While the song plays, it keeps the playhead a third
of the way across. With `zp` (the page view), the systems are on sheets of
paper.

The style of the score gives the paper, the height of a staff, the
distances and the letters. `:score.style` shows it as text to edit, and
[The style of a score](style.md) lists its options. The text of a page is in a
serif face, with tempo marks in bold and stage directions in italics.

A staff is 7 mm high when nothing says otherwise. When a system is taller than
the page, first its staves move together, down to `tight-staff-distance`. When
that isn't enough, all the staves of the score get smaller, to the largest size
that fits. The title of the page view shows the size (`A4, staff 6.2 mm,
serif`), and the export says it too: `the staff is 6.2 mm high, so that a
system of 19 staves fits on the page`.

No staff is cut. When the staves are smaller than `smallest-staff-size` (3.5
mm), the export writes the pages and gives a warning that they are too small to
read. It says what helps: a larger paper, two players on a staff
(`:staff.condense`), or the parts.

The page view has the same systems, on the same pages, as the export, and its
text is as small beside the staff as on paper. While you edit, the staves get
smaller at once when a system stops fitting. They get larger again when you
have not edited for a moment.

Pages have margins. The first page has the title, the composer and the other
[texts of the first page](style.md#the-texts-of-the-first-page) at the
head, and the copyright at the foot. The other pages have page numbers. A system
that does not fit starts the next page. The systems of a page that is more than
half full, and the staves in them, spread over it, except on the last page. When
one bar would be alone on the last page, the system before it goes to that page
too.

The paper is
white with black ink, unless the option `notation_paper` is `"theme"`: then
the page keeps the colors of the theme. The staff space is the largest
whose page fits the width, unless you zoom.

Over the page, separate from it, paw draws the following items:

- the selection: a faint band, and its notes in the accent color
- the suggestions from `paw.complete`: the notes laid out as notation would
  write them, faint
- the diagnostics from `paw.diagnostic`: a wavy line under the staff, the
  notes tinted, a mark in the margin, and the message on the info line when
  the cursor is on it
- the cursor: a hairline at its beat, and the note that `Enter` or a click
  would put there, half transparent. On a note, the cursor shows that note
  in the accent color.
- the playhead.

In the window, the toolbar has the following controls:

- the value (whole to 32nd), the dot, rests, and the accidental of the
  notes that you enter (flat, natural, sharp, or none for the accidental of
  the key)
- marks on the chord under the cursor (staccato, accent, tenuto, marcato,
  slur, triplet, second voice)
- marks at the cursor (p, mf, f, crescendo, diminuendo)
- the zoom.

The line at the bottom shows what is under the cursor. At the right, it
shows the key, the time signature and the part. On a terminal, the
toolbar and the bottom line are not there, because the bars of the terminal
show the same data.

| Pointer | |
| --- | --- |
| click | the cursor to that note (and hear it), or to that line or space and time: on the chosen value within the beat (an eighth chosen, on an eighth; in triplets, on a third of the beat), so notes typed next fall on the beat |
| Alt-click | the same, on the sixteenths' grid (`notation_grid`) |
| Shift-click | a selection from the cursor to there |
| drag on the paper | select a box (a block) |
| drag a note | move it in time (on the grid) and up or down the staff; it keeps its distance from the key (a sharp stays a sharp) |
| double click | enter notes from there (insert mode) |
| click in insert mode | put a note of the chosen value there, at that line or space and time (snapped as a click is; Alt on the grid), and hear it; with Rest on, clear that stretch. The note to enter follows the pointer |
| right click | a menu of what can be done there: delete, sharpen, flatten, respell, marks, voice, triplets; on the paper, a note or a rest of the chosen value, paste; the galley |
| wheel | scroll the systems (the galley sideways); with Ctrl, zoom |

Every key of the terminal view works in the window too. The pointer works
the same in the cell view of the terminal, one cell at a time. A click on a
head chooses that note, and a click on a line or space chooses that place
and time. On the dense staff a row is a line, so to reach a space, use
`zi` or the keys. The drag, Shift, the double click, the click in insert
mode and the menu of the right click are as above. The wheel scrolls by
measures.

In the cell view, the cursor off a note shows as the note that you would
enter (a shadow note). In insert mode, the shadow note follows the pointer,
and the status line shows the note and time under the pointer.

## Scores

<!-- tags: notation-scores -->

You edit a score of several parts where you read it, as Dorico and
MuseScore edit theirs. Each staff is a line, and the staff of the cursor is
the part that every key writes. No other state is necessary, because a move
between staves is a move of the cursor, and an edit is an ordinary edit of
the clip of that part (see [MIDI is the truth](#midi-is-the-truth)).

![The quartet's score in the terminal: `[[` and `]]` go from instrument to instrument, the clarinet's staff marked and the others dimmed; a block over three staves, then gU on each, and u undoes it](../images/tui-score.gif)

![The score in the terminal, the clarinet's staff the one edited, the others dimmed](../images/tui-score-active.png)

![The score in the terminal: a block of bars 5 and 6 over the flutes and the clarinet (Ctrl-v, Ctrl-k)](../images/tui-score-block.png)

![The score in the window: a block of bars over the flutes and the clarinet, the first flute's staff marked as the cursor's](../images/gui-score-block.png)

| | |
| --- | --- |
| `:score` | the score of the parts the window is narrowed to (`:narrow`, `znag`; it follows the scope), else of every part |
| `:score all`, `:staff.score`, `\Ps` | every part with MIDI or with an instrument |
| `:score Strings` | a group's parts (by its name, or some of it) |
| `:score selection`, `:'<,'>score` | the parts of the arrange view's selection |
| `:notation.parts`, `zS` | the parts with MIDI over the open clip's stretch |
| `:score off`, `:part off`, `\Po` | the clip alone |
| `:score.check`, `zp` | the score's pages as they will be exported, to read: the one view where nothing is edited, and it says so; again to edit |

The instruments are in score order (see [Parts](#parts)). A staff is every
MIDI clip of its part on the timeline of the song (with `zS`, the clips
over the stretch of the clip). Clips pasted one after another read as one
line. A bar that no clip plays is a bar of rest. Where clips overlap, the
staff shows the clip that starts later.

A part with an instrument has a staff before it has music. The staff is as
long as the score, or as long as the option `score_bars` says (32 bars)
when no part has music. The first note, mark or paste on such a staff makes
its clip, in the same undo step. A part has an instrument when
[the list of the staves](#the-list-of-the-staves) or a MusicXML file made
it, or when its name is the name of one instrument, as `Viola`.

The open clip is the clip under the cursor. A move past its end (`l`, `w`,
`W`) continues into the next clip, which becomes the clip that you edit. A
move back past its start goes into the clip before. A note that you enter
in a gap goes into the clip before the gap, and that clip grows to hold
it. A clip also grows when you enter notes past its end. Before the first
clip of a part, you cannot enter notes.

Clips of one part whose notes would choose different clefs share one
grand staff. The staff of the cursor has full ink and a mark at its start.
The title (in the window, the line at the bottom) names its part and
tells which staff it is: `the full score, staff 4 of 6`. With
`:set score_dim`, the other staves are dimmer. With `:set score_colors`,
they have the colors of their parts. Both options work in the cells of the
terminal, on its pixels and in the window.

`j` and `k` move the pitch of the cursor, as in all of the view, and note
entry follows them. The structural keys of Vim reach the staves, in the same
way that they reach the nodes of Tree-sitter:

| Keys | |
| --- | --- |
| `Ctrl-j` `Ctrl-k` | a staff down, up: a grand staff's two, then on into the next instrument |
| `]]` `[[` | the next, previous instrument (a grand staff is one) |
| `]s` `[s` | the next, previous instrument in the same group |
| `[{` `]}` | the first, last instrument of the group (Woodwinds, Strings); there already, of the group before or after |
| a click | on another staff, makes it the cursor's, on its note or its line |

Each key takes a count (`3]]`) and is a motion. `d]]` deletes this staff
and the next, whole. `Ctrl-v` stretches a block over the staves that it
reaches, and `V` over staves takes them whole.

The group is the group of the part (`paw.groups`), else the family that
its name tells. The brackets of the score show it. On a grand staff,
`Ctrl-j` goes to the lower hand first. `]v` `[v` reach the voices of the
hands.

Every edit goes to the staff of the cursor, including note entry by
letter, the operators and text objects, the popovers, `:art`, the marks,
`x`, `p` and undo. A passage yanked on one staff pastes into another
(`yib`, `]]`, `P`), written as it was.

A selection over staves (`Ctrl-v` then `Ctrl-j`, or `V`) is bars by
staves. `x`, `d`, `y`, `gU`, `g+`, `>`, `<`, `g@`, `g'` and the other keys
act on the clip of each staff over those bars. They act on every pitch of
each staff, but within one staff a block keeps its pitches. A popover or
`:` on the selection runs on each staff in turn (`\d` `p` writes a `p` on
each). All of it is one undo step, for any number of parts.

In a score, a staff is a clip to Ex. `s4` is the fourth staff, `s2,s5` the
second to the fifth, `s.` the staff of the cursor and `s$` the last. The
name of a group or a family (`Strings`, `Woodwinds`) is its instruments.
The words below go before or after the bars:

| | |
| --- | --- |
| `:5,8 s4 d` | bars 5 to 8 of the fourth staff, emptied |
| `:s2,s3 5,8>` | moved later, on the second and third staves |
| `:5,8 Strings notation.dyn p` | a `p` at bar 5 on each string instrument |
| `:5,8 Woodwinds art stc` | staccato on the woodwinds' notes (with the articulations extension) |
| `:s1,s4 g/c4/d` | the C4s of the first four staves deleted |

The commands of Ex itself (`d`, `y`, `>`, `<`, `s`, `g`, `transpose`) work
on the notes of the staves. A command of the view runs on the clip of each
staff in turn, as if the cursor were there.

You edit a transposed part as written. In a part (`:part Clarinet`), the
letters that you type are the written notes. In a part in B flat, `c`
writes a C, and the MIDI of the clip keeps the B flat that it sounds. The
cursor, a click and the motions follow the written staff. The layout of
the part (`zs` and `zj` there, `:staff.break`, `:staff.join`) stays with the
part.

A double bass, a contrabassoon and each other part that sounds an octave
below its bass clef has an 8 under that clef in the score, also after a
change to the treble clef. When it shares a staff with another part, the
staff has the plain clef, and the notes of the part stand where they sound.

A condensed staff (`:staff.condense`) is two players. Voice 1 is the clip of
the first player, and voice 2 is the clip of the second player. `]v` `[v`,
and `v` in insert mode, go from one to the other.

An edit in bars written `a2` applies to both players. `:score.split` writes
the two players apart there, as two voices, so that an edit is for one
player. It works on the bar of the cursor, a range or a selection, and
running it again joins the players.

## The list of the staves

<!-- tags: notation-staves score-staves instruments -->

The buffer `paw://score/staves` has the staves of the score as text, one on
each line and from the top of the score to the bottom. It is a
[list edited as text](../../../docs/reference/lists-edited-as-text.md), so
all the keys of the text work.

| Keys or command | Effect |
| --- | --- |
| `:score.staves`, `<Space>nl`, `\Pl` | opens the list, and in an empty project a list with no line |
| `:score.staves <name>` | opens the list with the lines of a template after those that are there; some of the name is enough |
| `:score.staves.save <name>` | keeps the list as a template of yours, and with the word `project` as a template of the project; `:score.staves.save!` replaces one of that name |
| `:w` | makes the score from the lines, as one undo step |
| `Enter` | opens the score on the staff of the line |
| `Tab`, `Ctrl-n`, `Shift-Tab`, `Ctrl-p` | in insert mode, the next and the previous name that fits: first those in the language of the list |
| `==`, `gg=G`, `=` on a selection | puts the lines in the order of a score |
| `K` | says how the staff of the line is written, and its range |
| `u`, `Ctrl-r` | undoes and redoes the text, and then the project, so `u` after `:w` takes back what `:w` did |

The text beside a line says how paw reads it, for example `Horn, treble
clef, in F`.

| Line | Staff |
| --- | --- |
| `Viola` | an instrument by its name |
| `2 Flauti`, `Violini I`, `Flute 2`, `1st Violin` | the same with the number of the player or of the players, which stays in the name |
| `Horn in F`, `Clarinetto in La`, `Klarinette in B` | an instrument in a key. `B` alone is the B flat of German scores, and `H` is B natural |
| `Isolde (soprano)`, `Anna (Clarinet in A)` | a name of your own, and its instrument in parentheses |
| `Lead (bass clef)` | a name of your own with a clef alone: `treble clef`, `treble clef 8`, `alto clef`, `tenor clef`, `bass clef`, `bass clef 8` or `grand staff` |
| `Flute 1 + 2`, `Flute + Piccolo` | two parts that share a staff |
| `# Tuba` | a part that the score does not show |

The names are in English, Italian, German, French and Spanish, as one
instrument, as more than one or as the short name of a score: `Viola`,
`Bratschen`, `Vle.`. Capitals, accents and points make no difference.

Some names mean more than one instrument. `Altos` is a voice in English and
the violas in French, and `Bass` can be a singer, a double bass or a bass
guitar. For a new line and a changed line, the first of these rules that fits
gives the instrument:

| The name | Its instrument |
| --- | --- |
| in parentheses after a name of your own, `Filippo (basso)` | the voice |
| beside a line of voices or strings | the one of that family |
| in a list with a guitar or drums | the bass guitar |
| in a list of only voices and keyboards | the voice |
| in a list in another language, `Alto` beside `Flûte` | the string, if that language calls the string so |
| any other | the one that is most usual in a score, such as the double bass for `Bass` |

The text beside the line then has the other instruments that the name can
mean, for example `Bass voice, bass clef (or Bass guitar, Double bass)`.
Type one of those names to choose it. After `:w` the part keeps its
instrument when the lines beside it change, and also when you give it another
name that can mean the same instrument.

Each staff has a short name for the systems after the first, such as `Vl.`.
If two staves would have the same one, paw adds the number of the player, the
key or more letters: `Cor. 1` and `Cor. 2`, `Cl. in A` and `Cl. in Bb`,
`Marth.` and `Marta`. A short name from `:staff.name` stays as you typed it,
and the other staves take another one.

What `:w` does with a change of the lines:

| Change | Effect |
| --- | --- |
| a new line | adds a part with no clip. Its staff is where the line is |
| a line moved | moves the staff. The order of the parts in the arrange view stays |
| a line changed | renames the part and gives it the clef and the transposition of the new name. The notes and the sound stay |
| a line copied | adds an empty part with the next number that is free, and the message says so |
| a line deleted | deletes the part. If the part has clips, or devices that you added or changed, a float names them first, and only `y` deletes the part |
| a line that paw cannot read | nothing changes for any line. The message gives the line and the nearest names, and the cursor goes to it |

A new part gets a sound. If you have a
[part template](../../../docs/reference/templates.md) with the name of the
instrument, in any of the languages, the part takes the devices of that
template. So a template `Viola` with a sampler plays each new viola. If
not, a drum kit takes the device `drums`, and each other instrument takes
the device `synth`. The message says which sounds the new parts have.

The lists of paw are `Big band`, `Lead sheet`, `Piano`, `SATB with piano`,
`Small orchestra` and `String quartet`. A list of your own is a text file
in `~/.local/share/paw/templates/notation.staves/`, for example
`Trio.staves`, with a line for each staff. A line that starts with `#` is a
comment there, so a saved list leaves out the parts that the score does not
show.

From Lua, `require("notation.instruments")` is the table of the
instruments. `add({ id, family, en, it, clefs, range, program })` adds one,
with the names of a language as `"Lute/Lutes/Lt."`. For a transposing
instrument, `written = "Bb octave"` is what `:staff.transpose` takes. When a
name gives another key, paw takes the smallest interval that is not more than
a fifth from that one. `keys = { C = "C octave" }` gives the interval of a key
where that is wrong. `read(name)` gives the
`row` of a name, its `key` and its `language`.

## Lua of the score

From Lua, `require("notation.staves")` has `show(parts, label)`,
`split(frame, region)` (a region of the score as each clip has it),
`operate(fn, region, ctx)`, `within(clip_id, fn)` (run with another clip
open), and the motions `staff`, `unit`, `sibling` and `edge`.
`view:frame()` tells what the view shows and where the open clip is in it.
`view:activate(clip_id)` makes a staff the staff of the cursor.

## Import and export

<!-- tags: notation-import-and-export -->

| | |
| --- | --- |
| `:open song.musicxml` | a new project of the score: a part for each part of the score, each with a MIDI clip of what it plays and what its score says kept as notation data |
| `:import song.mxl` | the parts of the score on new parts below the cursor's, the first bar at the cursor; `tempo=yes` brings the tempo marks and time signatures too |
| `:notation.import song.xml` | the same as `:import` |
| `:notation.export song.musicxml` | the clip's score as MusicXML; `.mxl` zipped, `.ly` LilyPond |
| `:export song.musicxml`, `:notation.export score.mxl all` | the score: every part with all its clips, in the order of the score |

paw reads `.musicxml`, `.xml` and `.mxl` (compressed) files, as MuseScore,
Dorico, Sibelius and Finale write them, partwise or timewise
(`notation.musicxml`, with its own small XML reader, and `paw.zip`). A part
becomes a part with one MIDI clip, and the part keeps the clef or grand
staff of the part. paw reads the file into a score, and writes the score
into the clip as notation writes it (see
[MIDI is the truth](#midi-is-the-truth)). Its notes become MIDI notes, and
what MIDI cannot hold becomes notation data.

paw reads the following items into the score:

- the staves and their clefs
- the voices of each staff (the voices 5 to 8 of MuseScore on a second
  staff are its voices 1 to 4)
- chords and rests with their written values from `<type>`, dots, and
  tuplets (`<time-modification>`, split where the file starts or stops a
  tuplet)
- the length from `<duration>` where a note has no type, or a type that
  doesn't fit it (a file counts in whole numbers, so the notes of a tuplet
  are a little too long or too short in it, and paw goes by their values)
- ties, grace notes (slashed or not) and spellings
- key, clef and time signature changes (a clef at the end of a bar is the
  clef of the next bar, as MuseScore writes it, and a key or a time
  signature inside a bar goes to the next bar)
- a pickup (the origin of the score), and a bar of another length (it gets
  a time signature of its own, the first that holds the bar)
- barlines, repeats and endings, rehearsal marks, and tempo marks (the
  text, the metronome mark and `<sound tempo>`)
- dynamics (`p` with `subito`, `n` as niente), hairpins (niente too),
  slurs, text and playing techniques
- chord symbols (the `text` of `<kind>`, else its kind and degrees, the
  bass, N.C.)
- articulations, fermatas, breaths, ornaments and arpeggios
- bowings, fingers, strings, harmonics, mutes and tonguing, the four
  slides of a brass player (`fall`, `doit`, `scoop`, `plop`), and heads that are a cross, a diamond, a slash or a triangle
- octave lines, pedals, glissandi, slides and the line of a trill
- lyrics in verses, with their hyphens (each note that a syllable holds gets
  a `-`, up to the next syllable, the end of its line or a rest, and
  `_` joins two words on one note)
- system breaks, and beams where the file breaks a beam that the meter
  would join
- bars under a measure repeat sign, with the notes that they repeat
  written out
- a tablature staff as notes, unless another staff of the part has the same
  notes.

A transposing part plays at concert pitch, and the part keeps its
transposition, so `\Pp` shows it as it is written. The name and the short
name of the part come from the file.

paw counts what it leaves out or changes, and the message names each kind:
`opened song.mxl: 412 notes on 3 parts; left out: 12 <segno>, 2 <harp-pedals>`.
An element that notation doesn't know has its name in the file between
angle brackets. The message also names what paw writes in another way, for
example `1 nested tuplet (written as one)`. It says nothing about the look
of the page or about hints for a player: positions, stem directions,
courtesy accidentals, fonts, sizes, and the volume and pan of a part.

An unpitched note plays the drum that the file gives by its MIDI note. If
the file gives none, paw takes the drum from the name of its instrument,
then from the name of the part, and then from its place on the staff.
Notation has no percussion clef yet, so the notes show at the pitches of
their MIDI notes in the treble clef.

`:open` names the project after the file and gives it no file of its own
(`:w` asks where to save it). It also takes the following items:

- the [texts of the first page](style.md#the-texts-of-the-first-page): the
  title, the composer and the others
- the key that most parts start in, at concert pitch
- the tempo map of the song, from the tempo marks, and its time
  signatures, from the bars
- a mark of the song at each rehearsal mark
- the drum kit, for a part on channel 10 or in a percussion clef
- the MIDI program of each part, as a program change in its clip.

paw writes MusicXML and LilyPond from the score of the clip, so all that the
score holds goes out. When paw reads a written file, it gets the same score,
bar for bar and mark for mark (the tests check each feature). A score
brought into a clip and written out again is the transcription of the clip,
so what the transcription writes its own way (a tie that the meter does not
need) returns as the transcription writes it.

MusicXML also carries the decisions of the page (accidentals, stems,
beams). Every part has the barlines, repeats and endings of the score, and
its channel and MIDI program. The program is the one in the clip of the
part, or the General MIDI program of its instrument (`Violini I` is 41). A line goes after a syllable that a tie or more
notes hold, by the same signs as on [the page](#the-engraved-page). A part named `Basso` or `Bass` is a voice when it has
words or stands beside a soprano, an alto, a tenor or a baritone, and
an acoustic bass otherwise. A drum part goes out on channel 10 as unpitched notes
on a percussion staff, with a drum for each note.

LilyPond has the staves,
voices, `\partial`, `\tuplet`, grace notes, `\key`, `\clef`, `\time` and
barlines. It also has `\repeat` endings as volta brackets, `\mark`,
`\tempo`, dynamics and hairpins, and slurs, and it has text and chord symbols
as markup, the signs of a chord, octave lines and pedals, and `\noBeam`
for a beam broken by hand. The lyrics are under their voice (`--`, `__`). A
staff has its long and its short name, and a `StaffGroup` or a `ChoirStaff`
holds a family.

`:notation.export lead.ly part` writes every MIDI clip of the part on one
timeline, as the views draw them. Without a path, the file has the name of
the clip and goes to the working directory. The clip is the clip of the
notation view when that view has the keyboard, and otherwise it is the clip
under the arrange cursor on the part of the cursor. The message names it:
`wrote 'melody' (Lead) to lead.pdf, 2 pages`.

`:notation.export pdf` (or a path that ends in `.pdf`) writes the engraved
pages as the page view lays them out, on white paper. The PDF has all the
pages. `svg` and `png` write each page as a file of its own, numbered after
the first, and the last page ends under its last system there. The files come from the same drawing operations as the
screen (`paw.api.canvas_export`, in `crates/paw-raster`). The glyphs of the
music font and the text are outlines, so the files need no fonts.

## Parts

<!-- tags: notation-parts -->

A song of several instruments is a score, and each instrument has a part
to play from. Every part with MIDI is an instrument, made of every MIDI
clip of the part on the timeline of the song (see [The score](#scores)),
and so is a part that [the list of the staves](#the-list-of-the-staves)
made.
Nothing is copied. The score and the parts come from the MIDI of the clips
each time it changes, with the data that notation keeps on the notes, so a
part is always current.

![The quartet's full score in the terminal: flutes, clarinet and cello in orchestral order, a bracket over the woodwinds](../images/tui-parts-score.png)

![The clarinet's part in the window, on a page: written in B flat in D major, two bars of rest as one, the flute's notes as a cue](../images/gui-parts-clarinet.png)

| | |
| --- | --- |
| `:staff.score`, `\Ps` | the full score in the notation view, to edit ([The score](#scores)) |
| `:staff.condense`, `\Pc` | two players of each woodwind and brass instrument on one staff, or each on their own |
| `:s1,s2 staff.condense` | the first two staves on one staff, or on their own again, and no other pair; `on` and `off` say which |
| `:part`, `\Pp` | the printed part of the open clip's part, to edit as it is written; `:part Flute 1` an instrument's (by name, its start, or its place in the score) |
| `:staff.next` `:staff.prev`, `\Pn` `\PN` | the next, previous part, in score order |
| `:part off`, `\Po` | the clip alone again |
| `:staff.transpose Bb` | how the part's printed part is written (below) |
| `:5,8staff.cue Oboe` | the oboe's notes as a cue in this part's rests of bars 5 to 8 (or a selection); `:staff.cue off` |
| `:staff.break`, `\Pb`; `:staff.join`, `\Pj` | in the part: a system starts at the cursor's bar; the bar stays on the system before; again, as it fits |
| `:staff.bars-per-system 4` | in the part: that many bars to a system |
| `:staff.name Flute 1 \| Fl. 1` | the names the score and the part give the instrument, in full and short |
| `:staff.export flute.pdf`, `\Pe` | the part shown (or the score) as engraved pages; `all` a file for each part, `score` the full score; `.musicxml` or `.mxl` every part in one file |

The [style of a part](style.md) gives its paper, its staff size, its distances and
its letters, and `\Py` opens it.

You edit the score and the parts as you read them: see
[The score](#scores). Only their pages for a check before export
(`:score.check`, `zp`) are read-only.

In the full score, the instruments are in the order of an orchestra:
woodwinds, brass, percussion, harp and keyboards, voices, strings. Within
a family, they are in the order that an orchestra uses (piccolo, flutes,
oboes, clarinets, bassoons, and horns before trumpets). The family comes
from the instrument that the list of the staves gave the part. Without one,
it comes from the name of the group of the part (a group "Strings" or
"Flutes", see `paw.groups`), else from the name of the part. A part whose
name tells no family comes after, in the order of the parts.

The list of the staves can give the score another order, which the project keeps
(`meta.notation.order`). A score that you open from a MusicXML file keeps
the order of the file.

A line at the left joins all the staves of a system. A family of two or more
instruments has a bracket, and keyboards have none. The barlines of a family
go through its staves and stop at the next family. Between singers, the
barlines stop at each staff, because the words are there. An instrument of
two staves has a brace.

The names are at the left of the staves, in full on the first system and short after
(`Fl. 1`, `Cl.`, `Vc.`). The score shows tempo marks once, and rehearsal
marks once, from the part that has them. The full score is at concert
pitch. A double bass has an 8 below its bass clef there, so its notes stand
at the same places as in its part. The part has the bass clef alone.

Barlines, repeats, endings and key changes belong to the whole score. When
you write one on any staff, paw writes it in every MIDI clip of the song that
holds the bar, also in the clips that the view does not show. It replaces the
one that was there, and `off` takes it away from all of them. A clef change
is only for its own staff.

With `:staff.condense`, two players of one woodwind or brass instrument
share a staff, `Flute 1.2`. They are two parts with one name and different
numbers (`Flute 1` and `Flute 2`), on the same clef in every bar. Before
the command, `s1,s2` names two staves of any instrument. In a bar where only
one of them has a clip, the clef of that player counts.

Where they play the same notes with the same signs, the staff has the notes
once, with `a2` over them. Where one
player rests, the staff has the notes of the other, with `1.` or `2.`.
Where they play different notes, the staff has both as two voices, with the
stems of the first up and of the second down. The label shows where it
changes.

A sign that both players have is there once. The signs, lines and
techniques of the second are below the staff. Where the two have different
dynamics, those of the first are above it.

A part is one instrument as its player reads it, with its name at the top
left of the page:

- Transposed: a clarinet in B flat reads a major second above how it
  sounds, in the key two sharps up. `:staff.transpose Bb` sets this, and the
  part keeps it in `meta.notation.transpose`. Without it, paw takes a
  part named "Clarinet in Bb" (or `in A`, `in F`, `in Eb`) at its word,
  and an instrument with a usual key, as an alto sax, at that key.
  The key names an instrument that sounds that far below C: `Bb` a clarinet
  or trumpet, `A` a clarinet in A, `F` a horn, `Eb` an alto sax. `up` is
  for an instrument that sounds above (`Eb up`, an E flat clarinet, and
  `D up`, a trumpet in D).

  `octave` adds an octave in each direction (`Bb octave` a tenor sax,
  `C up octave` a piccolo, `C octave` a double bass when its clef does not
  tell it). `off` writes the part as it sounds. paw moves each note by the
  interval and spells it in that key. A key that would have more than
  seven sharps or flats takes the enharmonic interval.
- Multi-measure rests: bars of rest in a row are one bar, with a thick
  bar across it and their count over it. The count starts again at a
  rehearsal mark, a tempo mark, a change of key, clef or time, a repeat or
  a double barline. The bars after it keep their numbers.
- Rehearsal marks and tempo: those of the whole score are in every part,
  from any part.
- Cues: `:5,8staff.cue Oboe` writes the notes of the oboe small in the
  bars of rest of this part from 5 to 8. It writes them as this part is
  written (transposed, on its clef), with the short name of the oboe over
  them. The rest of the part stays under them. The part keeps the cue
  (`meta.notation.part.cues`, in beats of the song), and paw makes it again
  from the MIDI of the oboe each time.
- Page turns: where possible, the systems of a part break after a bar
  of rest. The player turns after each odd page. Such a page ends with a
  system that ends in rests, if a system in its second half ends in rests.
  The systems after it go to the next page.
- Its own size and distances (`:staff.style`). The paper and the staff size of
  the score do not change the part.
- Its own layout: breaks (`:staff.break`, `:staff.join`) and bars to a
  system belong to the part (`meta.notation.part`), not to the score. The
  breaks of the score (`zs`) do not move the breaks of the part.

`:staff.export` writes PDF (or SVG, PNG) pages as the page view lays them
out. `:staff.export parts.pdf all` writes `parts-Flute_1.pdf` and
one file for each other part. `:staff.export score.pdf score` writes the
full score. With a part shown, `:staff.export` alone writes that part, with
the name of the song.

`:staff.export score.musicxml` writes every part in one file. Each part is
written as it is played, with a `<transpose>` that tells how it sounds, and
a reader brings it back to concert pitch, as this extension does. The
families are part groups with brackets, and the short names are
abbreviations. MuseScore, Dorico and Sibelius make their own parts from
the file.

From Lua, `require("notation.parts")` has `instruments()`,
`score_layout({ condensed })`, `part_layout(part_id)` (layouts that the
engraver and the cell view draw, and that `page.export` writes),
`interval(spec)`, `transposition(part_id)`,
`transpose_score(score, interval, fifths)`, `multirests(layout)` and
`condense(a, b)`.

## From Lua

<!-- tags: notation-from-lua -->

```lua
local model = require("notation.model")
local layout = model.layout(clip:notes(), { length = 8, num = 6, den = 8, fifths = -1, tempo = 100 })
print(model.text(layout))           -- "q. F4 e G4 ... | R"
model.layout(notes, { length = 4, settings = { mode = "raw" } })   -- note for note
require("notation.score").transcribe(notes, ctx)   -- the score events alone
model.spell(70, -1)                 -- { letter = 6, alter = -1, octave = 4, step = 41 }: B flat
require("notation.export").lilypond(layout, { title = "tune" })   -- a transcription's layout, or .musicxml(layout, { title, part })

-- MusicXML and LilyPond of scores.
local mx = require("notation.musicxml")
local file = mx.read("song.mxl")    -- { texts, parts = { { name, short, transpose, score, program, drums, tempos } }, skipped }
local text = mx.write({ { name = "Piano", score = file.parts[1].score } }, file.texts)
require("notation.lilypond").write({ { name = "Piano", score = sc } }, { title = "tune" })
require("notation.files").open("song.musicxml")   -- or .import(path, { start = 8, tempo = true })

-- Scores.
local view, D = require("notation"), require("notation.doc")
local midi = require("notation.midi")
local sc = view.score_of(clip:get())            -- the score its notes are written as, to read
local s = sc.staves[1].id
D.put_chord(sc, 2, s, 1, D.Q, 2 * D.Q, { { step = 4, alter = 0, octave = 4 } })   -- a half G4 on beat two of bar two
midi.written(sc)                                -- the notes it writes, by id (n41 is MIDI note 41)
require("notation.layout").layout(sc, { length = 8 })   -- its layout, as model.layout's
```

The method `write(fn)` of the view changes a score. It gives `fn` a copy
of the score of the clip to change, and then it writes what changed as MIDI
edits (with the data that notation keeps on the notes and the clip), as one
undo step: `view:write(function(sc) ... end)`.

`midi.derive(notes, own, opts)` makes the score of notes (as
`clip:notes()` gives them) with the data that a clip keeps
(`clip.meta.notation`). It writes each measure once for what the measure
comes from. `midi.memo = false` writes all measures each time, for the
comparisons of the tests. `midi.sync(clip_id, before, after, own)` writes
the change from one score to another into the clip. It compares only the
measures that changed, and touches only the notes that it changes.

`notation.engrave` turns a layout into drawing operations for `paw.canvas`
(`engrave.style`, `engrave.systems`, and the ink of each measure and
system). `notation.smufl.font()` is the metadata of the font as the
engraver reads it, and it comes from the fonts that the kernel embeds
(`paw.api.smufl`): Leland, Bravura and Petaluma, under the SIL Open Font
License, in `crates/paw-raster/fonts`. `tools/paintbench.lua` times the
paint, and you run it with
`paw --clean --no-plugins --no-listen --audio null -l extensions/notation/tools/paintbench.lua 64`.

A feature with marks of its own (chord symbols, rehearsal marks, tempo
text, lyrics drawn its own way) tells the placer their kind. The feature
puts them on the measures of the layout (`m.marks`, from a decorator), or finds them
itself with `collect`:

```lua
local skyline = require("notation.skyline")
skyline.kind("chord", {
  order = skyline.ORDER.chord,   -- nearer the staff first: number 5, slur 10, lyric 20,
                                 -- dynamics 30, text 40, chord 50, rehearsal 60, tempo 70
  side = "above",                -- or "below", or function(item) return ... end
  pad = 0.6,                     -- staff spaces clear of what is there already
  row = "chords",                -- optional: a row's marks on a system share one line
  stack = "words",               -- optional, with `row` and side "below": the rows of a stack stay
                                 -- in their order, each at least `step(st)` px under the one before
  step = function(st) return 2 * st.sp end,
  staff = 1,                     -- optional: default the mark's `staff`, else 1; "last" the lowest
  ink = function(ink, st, item)  -- draw at item.x, its line at y 0; the placer moves it clear
    ink:text(item.x, 0, item.value, st.ink, math.floor(1.4 * st.sp), st.letters.chord)
  end,
  collect = function(m, add) end, -- optional: add({ at = beat, staff = k, value = ... }) for marks not on m.marks
})
```

A mark on `m.marks` is `{ at, kind, value, to?, staff? }`, in beats of the
clip. `item` has its fields and `x`, `staff` and `system`. `ink` takes the
ink calls of the engraver
(`glyph(st, x, y, name, colour, scale)`,
`text(x, y, text, colour, size, letters, align, width)`, `rect`, `path`). The
letters of a kind of text in the style of the score are in `st.letters`, for
example `st.letters.chord`.
What it draws is the shape of the mark.

`notation.breaks.lines(widths, prefix, width, { least, breaks, joins, per })`
is the line breaker alone, and `notation.spacing` gives the notes of a bar
their places.

A kind of mark that shares its line with others has a `row`. With
`apart(look)`, the least room between two of them in staff spaces, the notes
under them stand far enough apart.

`layout.score.events` are the written chords (`start`, `length`, `staff`,
`voice`, `notes` with the `index` and `offset` of each played note,
`grace`, `arpeggio`, `detached`, and its signs in `art`). `layout.measures[i].staves[s]` lists what
is drawn on each staff: notes and rests with their start, value (`base`,
`dots`), `tuplet`, `voice`, ties, accidentals, stems and beams.

## Limits

<!-- tags: notation-limits -->

<!-- tags: notation-not-done -->

The following items are not done yet, starting with the score and the parts:

- a score written transposed (the score is at concert pitch, so a piccolo
  or a celesta stands an octave above the notes of its part)
- in a transposed part, a key or clef from a popover as written (it is the
  sounding key or clef), and `:s` by written pitches (it uses sounding
  pitches)
- a passage pasted into another instrument that moves into the range of
  that instrument (it stays as it was)
- chord symbols transposed in a part
- ties across the join of two clips (the notes of each clip are its own)
- cue notes with beams (they have flags), and cues on the second staff of a
  part
- condensed staves of more than two players, chords of two players on one
  stem (they are two voices), and accidentals that carry from one player to
  the other on a condensed staff
- every part as one book of pages
- multi-measure rests and cues in MusicXML (readers make their own)
- the printed parts in LilyPond
- tablature in the view of several parts, and as its own staff in
  MusicXML (the string and fret are on each note)
- D.C., D.S., segno and coda
- endings and repeats that play (they are only written), and trills and
  other ornaments that play (they are only written)
- percussion clefs, and repeat signs of a bar
- what MusicXML and LilyPond leave out (see
  [Limits](../../../docs/reference/limits.md))
- room of its own for a mark in the terminal when the panel is low
  (dynamics then fall below what shows)
- in the cell view, the slash of a grace note and the slope of a beam
  (beams are flat).

On the engraved page, these are not done:

- page breaks of your own (pages fill as systems come)
- the thickness of lines and the height of slurs as options of the style
- a choice of Bravura or Petaluma (the kernel has them, but nothing
  chooses them yet)
- staccato and tenuto inside a slur (a slur goes over every
  articulation), and slurs that stay clear of the staff lines
- systems that interlock (the band of each system holds all of its ink)
- in the cell view, marks placed against skylines (the cell view puts its
  marks on fixed rows)
- a beam over the two staves of a grand staff
- a warning of a new key or time at the end of the system before
- text in a PDF that you can search (the text is outlines).

Of the transcription and playback, these are not done:

- tuplets read from the MIDI other than the tuplets of one beat (and
  quarter-note triplets over two beats). Others, such as nine in a beat or
  five over two beats, are written only when you set them in notation.
- repeats unfolded, trills played, and swing written into the MIDI
- a snippet through the filter `!` (snippets work in the piano roll)
- a filter that reads and writes MusicXML (the filter reads and writes the
  line text above).

Of what notation keeps, these are not done:

- a tie that the meter does not need (a tied note is one note, written as
  the meter divides it)
- a spelling typed in an Ex replacement (`:s/c4/db4/` takes its spelling
  from the key)
- a grace note before the first beat of a clip: it stays before the clip,
  where it does not play.

After each change, notation reads all the notes of a clip again, because
their chords, swing, drift, hands and voices reach across bars. The read takes
about 6 ms for 64 bars. Then notation keeps what each measure is written
as, by what the measure comes from, and it writes, lays out and engraves
again only the measures that changed.
