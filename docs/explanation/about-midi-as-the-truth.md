# About MIDI as the truth

In paw, the MIDI notes of a clip are the truth, which means that they are
what plays and that every view edits them. For example, the piano roll,
Ex, the language servers, MIDI export and the score of the notation
extension all edit the same notes. The page explains why paw keeps one
truth, and how extensions keep data that MIDI cannot hold.

The rule is changing to a wider one: lanes are the truth. The data that
you write is the truth, and paw keeps the result of each step that makes
new data from it, so a project opens and plays without the extension or
program that made the result. Today a part holds clips, automation lanes
and state lanes, and the notes of its MIDI clips are what plays. An
automation lane is a curve lane: it keeps its points, and a wire in the
part graph takes them to a parameter of a node, such as the fader of the
part or the level of a send. A kind of
clip from an extension already follows the wider rule: the project saves
what the kind makes, so its clips play without the extension. The page
tells how paw works today, and it changes when a part can hold lanes of
each kind.

## Why there is one truth and many views

A score shows more than MIDI can say. For example, it shows the letter
name of a pitch (G sharp or A flat), the voice of a note, a staccato or a
dynamic. The first design that comes to mind gives the score a model of
its own and renders MIDI from it, but then there are two truths. An edit
in the piano roll changes the MIDI and the score does not know about it,
so the two drift apart and one of them must win.

paw does not use that design. The notes belong to nobody, so any view or
extension edits them, and nothing asks for permission or refuses. A score
is a view of the notes. An edit in the
score is an edit of the MIDI, so a note that you enter is a MIDI note at
the written place with the written length. A dynamic moves the velocities of
the notes to its level when you write it, and the notes keep the differences
that a player gave them.

After you write it, the MIDI is free to change. The piano roll can give a
note marked `f` a different velocity, and the mark stays as a label.

## What is written and what plays

A score is an abstract version of the song. A player who reads two quarters
never plays them exactly one beat apart, and nobody wants to read the
difference. So a note has two times. The MIDI holds the time that plays, and
the note keeps the written time beside it, in the data of the notation
extension. A nudge, a groove or a humanize changes only the first one.

The two times can disagree on purpose, so paw must know which one an edit
means. The command says it. A step of the grid moves the note in both, and a
command for the feel changes only how the note plays. For a change that says
nothing, for example a change by a script, notation reads the amount. The
score shows a sign beside a note that plays far from where it is written, so
the page never hides a large difference.

The MIDI stays the truth of the sound. Without the written time, a clip plays
the same, and notation writes it from how it plays.

## Data that MIDI cannot hold

An extension keeps its data about a note in `note.meta`, under a key of its
own, and its data about a clip in `clip.meta`. For example, `meta.notation`
holds a letter name and a voice, and `meta.utau` holds the phonemes of a
sung note. The core keeps the data with the note through moves, copies,
undo and project files, but the core never reads it. The sung syllable
itself is not in `meta`: a note has a field `lyric`, because a MIDI file
keeps lyrics too.

The data goes where the note goes, because it is on the note. A note that
you move, copy or paste in the piano roll keeps its letter name and its
voice, and a deleted note takes its data with it.

## A project without the extension

Nothing in the core knows about notation or about sung notes. Without the
extension, a clip written in notation is a MIDI clip like all other clips,
so its notes play and every view edits them. The data of the extension
stays on the notes and paw saves it with the project. When the extension
loads again, it shows the notes as they are now, with the data on the
notes that are left.

The rule is strict for that reason. If an extension owned the clip data, a
project would need the extension to play, but with MIDI as the truth, a
project always plays.

## Attributes are MIDI

A MIDI 2.0 note-on can carry an attribute, e.g., an articulation of the
orchestral articulation profile. An attribute is MIDI and not `meta`, so
the core keeps it, plays it, records it and writes it in MIDI files. The
articulations extension only gives the numbers names for each instrument.
See [Project objects in
Lua](../reference/lua-objects.md#note-attributes-noteattr).

## Played music in the score

The notation extension keeps what MIDI cannot say in `meta`, both on the
notes (letter name, voice, articulation, text) and on the clip (dynamics,
clefs, key signatures). It also reads played music itself, e.g., strums,
swing, drift, voices, hands, grace notes and tuplets, so the score shows
played notes without a change to the MIDI. The settings of the
transcription belong to the clip (`:notation.set`).
