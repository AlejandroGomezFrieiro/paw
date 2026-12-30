# The piano roll

<!-- tags: pianoroll roll -->

The piano roll shows the notes of a MIDI clip, with pitches as rows and time as columns. `Enter` on a clip in the arrange view opens it in the same window, with the cursor at the time of the arrange cursor when that time is in the clip, else at the start of the clip.

The header names where the clip is, for example `Song › Keys › verse`. `zw` goes up: the window shows the arrange view again, and its cursor goes to the part of the clip at the time of the piano roll. When the piano roll has a window of its own beside the arrange view, it stays there and the arrange view gets the keys. `zW` also shows the whole song. A second `Esc` in normal mode says that `zw` goes up. `]z` and `[z` show the next clip of the part in the piano roll, or the clip before.

With `paw.opt.editor_open = "split"`, `Enter` opens the piano roll in a window under the arrange view. A window that shows the piano roll already gets the clip in both cases. A piano roll in a window of its own, beside the arrange view, shows the clip under the arrange cursor while the arrange view has the keys.

The piano roll is the default editor of MIDI clips. `:editor pianoroll` opens the clip under the cursor, or the clip of the editor with the keyboard, in the editor of that name, and `:editor` alone opens a picker of the editors of its kind, which marks the default. `paw.opt.editors` makes another editor the default of a kind, and an extension adds an editor with `paw.editor.define` (see [Editors of clips](lua-views.md#editors-of-clips)).

`<Space>vp` shows or hides the piano roll, on the clip under the cursor. `Enter` on an audio clip opens the [audio clip view](audio-clip-view.md), and `Enter` on a clip of a kind with no editor keeps the arrange view and says so. The keys that it shares with the arrange view are in [Motions, operators and modes](grammar.md). Its text objects name the objects of the music, which are the note, the chord, the phrase, the voice and the pitch (see [Objects of the piano roll](grammar.md#objects-of-the-piano-roll)).

## Keys

| Keys | Effect |
| --- | --- |
| `Enter` | Adds or removes a note. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | Transposes the note. A count first gives the semitones. |
| `Alt-l` `Alt-h` | Moves the end of the note to the next line of the grid, or the line before. |
| `H` `L` | Moves the note a grid step earlier or later, and keeps its distance from the grid. The cursor goes with it. |
| `}` `{` | Changes the velocity of the note, by 10. |
| `K` | Describes the note: its start as bar, beat and hundredths, how far that is after the grid, its length as a note value and in beats, its velocity, and its own pitch bend in cents. |
| `gh` | Plays the pitch. |
| `E` | Shows the clip in the event list, in the same window, which lists the notes and controller moves of the clip and lets you change them in place. `Ctrl-^` shows the piano roll again, and `zw` goes up to the arrange view. See [The event list](midi.md#the-event-list). |
| `<Space>ve` | Opens a picker of the editors of MIDI clips. The editor that you choose shows the clip in this window, with the same cursor. See [Two editors of one clip](#two-editors-of-one-clip). |
| `gC` | Gives the keys to the lane of the controller that moves last before the cursor, or adds that lane. With no controller there, it's the lane of modulation (CC 1). See [Lanes](#lanes). |
| `gX` | Gives the keys to the pitch bend lane of the note under the cursor, and adds the lane when it isn't there. See [The data of a note](#the-data-of-a-note). |
| `Esc` | In visual mode, ends the set, also the notes that the pointer chose. The view stays. |
| `Ctrl-w p` | Returns to the window before (the arrange view). When the piano roll is the only window, it shows the arrange view again, as `zw` does. |
| `Ctrl-s` | Writes a snippet, e.g., the dominant of the next chord, and `Tab` and `Ctrl-n` step through its choices. See [Completion](completion.md). |
| `z+` `z-` `z=` | Gives each key more rows, fewer rows, one row again. See [Vertical zoom](#vertical-zoom). |
| `zx` | Fits the time and the rows to the notes again, as at open. See [Fit and folds](#fit-and-folds). |
| `zM` | Hides every row without a note. |
| `zR` | Opens every row. |
| `za` | Opens the gap row at the cursor, or folds the run of empty rows at the cursor into a gap row. |
| `zK` | Shows the rows of the scale of the key at the cursor, and the rows with notes. |
| `\T` | Shows or hides the row of tools in the terminal. The graphical window always shows it. |
| `\l` | Opens the picker of lanes. See [Lanes](#lanes). |
| `Ctrl-w j` `Ctrl-w k` | Gives the keys to the lane below or above. From the last lane, `Ctrl-w j` goes to the window below. |

## Two editors of one clip

Two windows can show one clip, in the piano roll or in another editor of MIDI clips, such as the event list. `Ctrl-w v` shows the piano roll in a second window, and `<Space>ve` in one of them shows the clip in another editor. While `paw.opt.editor_follow` is on (the default), the cursor of each window of the clip follows the window that has the keys: its time and its pitch. Each window keeps its own zoom, folds and lanes.

## Vertical zoom

`z+` gives each key of the piano roll one more row, up to 3 rows, and `z-` gives it one row less. `z=` gives each key one row again. A count (`2z+`) repeats the step. A note fills all the rows of its key, and `j` and `k` still move the cursor by a key, not by a row.

The terminals herdr and ghostty keep `Ctrl-=`, `Ctrl--` and `Ctrl-0` for their own font zoom, so these keys are the keys of the graphical window, where they do the same as `z+`, `z-` and `z=`. `Alt` and the wheel do the same too. The message line says what changed, for example `piano roll: 2 rows per key`.

The zoom belongs to the window of the piano roll. A change of zoom is not an undo step, and the project keeps it in its `screen.json`.

## Fit and folds

When the piano roll opens a clip, it fits the time and the rows to the notes. For the time, it takes the most columns for each beat, out of 16, 8, 4, 2 and 1, that show all of the clip. For the rows, it takes these steps, and stops at the first one that fits the window:

1. It shows the notes from the lowest to the highest, with one more row above and below.
2. It folds the longest run of empty rows between the notes into one gap row, then the next longest, until the notes fit. A gap row shows `┄` and how many rows it holds, for example `┄11`.
3. It hides every row without a note, and only a run of 3 empty rows or more shows as a gap row.

If the notes still don't fit, the rows scroll. `zx` does the fit again. `j` and `k` move by the rows that show, so a gap row is one row, and a row with a note always shows.

The header names the fold, for example `fit, 2 gaps`, `zM` or `zK`. The folds and the columns for each beat belong to the window, as the vertical zoom does. A fold or a zoom isn't an undo step, and the project keeps them in its `screen.json`. `paw.opt.note_zoom` stays as you set it, and gives the columns for each beat of a window that has not fitted a clip yet.

## What the view shows

The first row is the header. It names the part and the clip (`Keys › verse`), and the fold. A piano roll that opened in place of the arrange view names the scope of the window first (`Song › Keys › verse`). On the right it gives the note at the cursor, its place in bars and beats, its velocity, and the grid, for example `C3 1.1.00 v80 · auto 1/16`. The grid of the piano roll is `auto` by default, and it follows the zoom of the roll (see [The grid that follows the zoom](grammar.md#the-grid-that-follows-the-zoom)).

Under the header is the ruler, with the bar numbers and the edges of the clips (`[` at a start, `]` at an end). In a window of 30 rows or more, the ruler has a second row with the key of the song at the left (`key C`) and the chords that sound, read over every pitched part. In a smaller window the chord names go on the row of the bars, where there is room. The chords show when `paw.opt.chords` asks for them. `:roll.rulerrows` sets the rows of the ruler of one window, from the top, for example `:roll.rulerrows bars chords tempo`, and the window keeps them until you give `:roll.rulerrows` with no names.

A small window shows the part of the grid that fits, down to one row of pitch. A window too small for one row of pitch or one column of the grid shows a message in place of the grid with the size that the roll needs, and the keys still work. A clip without notes shows the rows around the cursor and how to add notes. The cursor is in the middle of the keys that the instrument plays, when paw [knows them](#the-row-where-an-empty-clip-opens).

A note can have an articulation (its MIDI 2.0 attribute), and such a note shows a short tag of it (`pz` for pizzicato) in place of its pitch, and `K` names the articulation. The instrument of the part can name a key (a drum of a kit, a keyswitch of a sampler), and such a key shows its name on the keyboard, and `K` gives it.

A clip with a `transpose` at the top of its stack (`:clip.override transpose=3`, see [Modifiers of a clip](arrange-view.md#modifiers-of-a-clip)) shows each note at the pitch it plays at, 3 semitones above its stored pitch, and a note that you add or move there is stored 3 semitones lower. For example, a note that you add at E4 is stored as C#4, and the clips of its link get C#4 too. The keys `d`, `y`, `x`, `p` and `P` take and put the notes at the pitches they play too. A `velocity` entry doesn't change the notes that the piano roll shows.

A dot on the keyboard marks the keys that sound at the cursor.

### Notes of other parts

Behind the notes of the clip, the piano roll shows the notes of other parts that sound at the same time. Each is a dashed line (`╌`) in a faint shade of the color of its part, without a name, while the notes of the clip are solid and named, and drum parts do not show.

`paw.opt.roll_context` sets which parts show, with the values `"all"`, `"group"` (the parts of the group of the clip), `"none"`, or a list of part ids. `:roll.parts` lists the parts and their clips, and `Enter` on a part there shows or hides its notes.

### What a modifier stack plays

<!-- tags: roll-stack roll-look ghosts -->

A clip can have a stack of modifiers, and its lane can have one too (see [Modifiers of a clip](arrange-view.md#modifiers-of-a-clip)). The notes that you edit are the ink. A `transpose` or a `velocity` that only adds, at the top of the stack of the clip, is part of the ink. The other entries, and the stack of the lane, change what plays without a change of the notes. The piano roll shows what plays behind the ink:

| Mark | What it is |
| --- | --- |
| `░` with a name | A note that plays at another time, length or pitch than its note of the ink, or a note that an entry made, for example the second note of an echo. You can't edit it. |
| `✕` at the end of a note | The stack drops the note, so it doesn't play. |
| `▔` in the velocity lane | The velocity that a note plays at, in the column where it plays, where the stack moves the note, makes it, or changes its velocity. At the note under the cursor, the right of the lane gives both, for example `v96▔76` when the stack plays it 20 softer. |

The header names the stack of the clip after `≡` and the stack of the lane after `lane`, then the look, for example `Keys › verse ≡ q8 echo · notes+played`.

| Keys | Effect |
| --- | --- |
| `\m` | Shows the next look, in this order: `notes+played` (the ink, and what plays behind it), `played` (only what plays), `notes` (only the ink). The message line names the look. A look is not an undo step. On a clip without a stack, it says so and changes nothing. |
| `K` | On a note of the ink, adds what it plays, for example `plays E5 v96 at 1.2.00 and 1 more (echo)`, or `dropped by range`. On a ghost, names the entry that made or moved it and its note of the ink, for example `made by echo from E5 at 1.2.00`. |

- The look starts at `notes+played` when the stack has an entry that the ink doesn't hold, and else at `notes`. A clip with only a `transpose` shows its notes as before. Each window keeps its own look until it opens another clip.
- In the look `played`, the piano roll doesn't edit the notes. An edit key, an operator, insert mode and a key of a lane say `the roll shows what plays: \m to edit the notes` and change nothing.
- `zx`, `zM` and the fit at open keep the rows where something plays, in the looks `notes+played` and `played`.
- A line under the lanes gives the legend of the marks and the keys `\m` and `<Space>cs` (the panel of the stack). `paw.opt.roll_legend` sets when it shows: `"auto"` (default) the first three times that the piano roll opens a clip with ghosts after paw opens the project, and after `\m`; `"always"` whenever ghosts show; `"never"`.
- A modifier of an extension that has not run yet plays its notes as they come in, and its ghosts show when its result comes.

## Lanes

Under the notes, the piano roll shows lanes on the same time as the notes. A lane shows one kind of data of the clip:

| Lane | Name in the key column | Shows |
| --- | --- | --- |
| Velocity | `vel` | a bar for each note, as high as it plays hard |
| A controller, CC 0 to 127 | `mod` for CC 1, `cc74` for CC 74 | the moves of the controller |
| Pitch bend | `bend` | the moves of the pitch wheel, up and down from the middle |
| Channel pressure | `pres` | the moves of the pressure |
| Program | `prog` | each program change, with its number |
| Takes | `take` | a row for each take of the clip: `━` where the take plays, `─` where it doesn't, `┈` for a derived take, and at the right `source` or `derived` with its seed |
| A parameter of a device of the part | the key of the parameter, for example `cutoff` | the value of the parameter over time, faint while no automation lane of the part moves it |

A new window shows the velocity lane and a lane for each controller, the pitch wheel, the pressure and the program changes that the clip has. It also shows a lane for each parameter that the singer of the clip names, and for each parameter that an automation lane of the part moves. A window of 30 rows or more shows up to four lanes, a smaller window one lane, and a window under 16 rows none. A lane is 5 rows high in a window of 30 rows or more, and 3 rows in a smaller one. The lane with the keys always shows. The name of the lane is in the key column, with `▸` on the lane that has the keys, and the value at the cursor is at the right of the first row of the lane, for example `v80` or `cc1 64`.

The lanes, their order and their heights belong to the window, as the folds do. A change of them isn't an undo step, and the project keeps them in its `screen.json`. A split copies the lanes of the window.

`\l` opens the picker of lanes, which lists every lane by name and number (`CC 74 Cutoff`), and each parameter of each device of the part by the device and the parameter (`Synth › Cutoff`). A lane that shows is ticked. Choose a lane to add it, with the keys, or choose a ticked lane to hide it.

The lane of a parameter edits the automation lane of the part for that parameter, on the time of the song, so the curve stays where it is when the clip moves. The first point that you add makes the automation lane. Each edit is one undo step.

### Keys in a lane

`Ctrl-w j` gives the keys to the first lane, and again to the next one. `Ctrl-w k` gives them to the lane above, and from the first lane back to the notes. The cursor keeps its time.

| Keys | Velocity lane | Lane of a controller, the pitch wheel, the pressure or a parameter |
| --- | --- | --- |
| `j` `k` | The lane below or above. `k` on the first lane goes back to the notes. | The same. |
| `h` `l` | The note before or after. The notes of a chord come one by one, from the lowest. | A step of the grid. |
| `w` `b` `e` | The next note that starts later, or the one that starts before. | The next point, the one before, the end. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | The note louder or softer by 1, or by the count. In visual mode, each chosen note. | The value of the point. |
| `{` `}`, `<` `>`, `~`, `g~` | | The keys of the [curve editor](curve-editor.md): the bend of the curve, the point later or earlier, its shape, a wave over a motion. |
| `c` | Types the velocity. | Types the value of the point. |
| `o` `A` `i` `x` | | Adds a point at the value of the cursor, adds a point on the curve, draws, removes the point. |
| `K` | The note and its velocity, and each note of its chord. | The value at the cursor, the point there, and how many moves the clip has. |
| `z+` `z-` | The lane taller or shorter, from 1 to 12 rows. | The same. |
| `]e` `[e` | | The lane shows the next or the previous curve of its kind that the window doesn't show yet: the next controller, or the next parameter of the devices of the part. With a count, that many on. |
| `Ctrl-w f` | | Opens the curve of the lane in a window of its own. |

The velocity lane draws the tallest bar in each column, and the bar of the note under the cursor in front of the others, so each note of a chord shows its own velocity when the cursor is on it. The program and takes lanes only show their data.

### The data of a note

A note has data of its own, besides its pitch, start, length and velocity. It can have a lyric, an attribute (for example pizzicato), and controllers of its own, as MIDI 2.0 gives each note: its own pitch bend, its own pressure and its own controllers. The clip keeps these moves with the key of the note, and a move belongs to the note on that key that sounds when the move comes. When two notes on one key sound then, the move belongs to the note that started last.

Every edit of notes takes the data of a note with it. When you move a note with `H` `L`, `+` `-` or `>`, quantize it with `=`, copy and paste it, or delete it and put it back with `p`, its lyric, its attribute and its own moves go with it, to the new time and the new key. A delete takes the moves of the note away, and `u` puts them back with the note.

The lanes of a note show the data of the note under the cursor:

| Lane | Name in the key column | Shows |
| --- | --- | --- |
| Pitch bend of the note | `pitch` | the edges of the note on the first row, and its own pitch bend under them, in cents |
| Pressure of the note | `touch` | its own pressure, 0 to 127 |
| CC 74 of the note, and each number | `n74` | its own controller, 0 to 127 |
| Note line | `note` | the fields of the note: pitch, start, length, velocity and lyric, the fields of the producer that sings the clip, and the bend at its end |
| A curve of the producer that sings the clip | the name of the curve, for example `pitc` | the curve over the note, kept as moves of the note's own (see [Lyrics and a singer](#lyrics-and-a-singer)) |

A lane of a note follows the cursor. When the cursor is on no note, the lane says so, and `w` goes to the next note. `gX` gives the keys to the pitch bend lane, and `\l` adds the others. While the pitch bend lane shows, the pitch that the note bends to is a line of `╌` over the rows, where the bend reaches half a semitone or more.

The keys of a lane of a note are the keys of a controller lane, with these changes:

| Keys | Effect |
| --- | --- |
| `h` `l` | A step of the grid, inside the note. A step past its start or end stays and says so. |
| `w` `e` | The next move of the note. After its last move, the first move of the next note, or its start. |
| `b` | The move before. Before the first move, the last move of the note before. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | The value of the move at the cursor: 10 cents for a bend. |
| `c` | Types the value: `+100`, `-50 cents` or `64`. |
| `Ctrl-w f` | Opens the curve of the note in a window of its own. |

In the note line, the keys work on its fields:

| Keys | Effect |
| --- | --- |
| `h` `l` | The field before or after. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | The field a step up or down: a semitone, a step of the grid, or 1 of velocity. |
| `c` | Types the field, for example `2.1.50` for the start or `la` for the lyric. |
| `~` | Switches a field that has a switch on or off, for example the vibrato of a singer. |
| `w` `b` | The next note, or the note before. |

`:note.set` sets fields of the note under the cursor, or of each note of a visual selection, in one undo step, for example `:note.set velocity=90 lyric=la`. Its keys are `pitch`, `start`, `length`, `velocity` and `lyric`, and the fields of the singer of the clip, for example `gender`. A field with several values takes them apart by commas, as `vb=on,depth=40` and `phonemes=k,u`. `Tab` completes them and then the value of the note under the cursor.

`K`, the note line, the lanes of the note and the [event list](midi.md#the-event-list) give a time as bar, beat and hundredths, a length in beats, and a pitch bend of a note in cents.

In the graphical window and with the mouse in the terminal, a click on the name of a lane opens a menu of what the lane shows, with More lanes for the picker and Remove the lane. A drag across the velocity lane sets the velocities, and a drag on the lane of a controller draws its moves (see [Edit controller moves](midi.md#edit-controller-moves)).

## Several clips

The piano roll can edit several clips at the same time. One clip is active, new notes go into it, its name is in the title, and the title gives the number of the other clips edited.

To open several clips, select them in the arrange view (`v` over them, or the pointer) and press `Enter`.

| Keys | Effect |
| --- | --- |
| `ga` | Makes the clip of the note of a different part under the cursor the active clip, in place of the old one. |
| `gE` | Edits the clip of that note too, or stops the edit of it. |
| `gn` `gN` | Makes the next or the previous edited clip active. |
| `Tab` `Shift-Tab` | Make the next or the previous part shown the edited part (its clip at the cursor), and go round. The notes of the old clip then show behind. With no part shown, `Tab` goes to the next view. With `paw.opt.keys = "classic"`, `]t` `[t` do the same. |
| `:roll.only` | Edits one clip again. |

A click on a note behind makes its clip the active clip. In `:roll.parts`, `Enter` on a clip adds it or removes it, and `Ctrl-a` makes it active.

The motions, operators, visual mode, copy and paste act on the notes of all edited clips, and so do the keys on the note under the cursor and the operators of musicops. The beats of the cursor are those of the active clip.

- A moved note stays in its own clip and stops at the edges of the clip.
- Notes copied from several clips return into them when you paste while they are edited, and otherwise they go into the clip at the cursor.
- Each command is one undo step, for all the clips that it changes.

## Takes and comps

<!-- tags: roll-takes roll-comp ghost-take -->

The piano roll edits the takes of a clip (see [Takes](takes.md)). The title names the take that plays, for example `take 1 of 2`, or the take of each piece of a comp, for example `comp 2│1│2`, and the right of the title gives the take under the cursor.

| Keys | Effect |
| --- | --- |
| `]t` `[t` | Play the next or the previous take of the clip, round. In a comp, they change the take of the piece under the cursor, and pieces side by side that then play the same take join. Each is one undo step. |
| `\t` | Shows a take behind the notes as ghosts, `┄`, and the title adds `┄ take 1`. A count chooses the take, for example `1\t`, and with no count a list of the takes opens. The same take again hides the ghosts. |
| `\c` | Plays the take of the ghosts over the selection, in visual mode, or over the bar at the cursor, in normal mode. paw cuts the clip at the ends and the message line says what plays, for example `comp: 2.1.00 to 3.1.00 from take 1`. One undo step. |
| `\s` | On a derived take, opens the first clip that its producer read. |
| `:lane.render` | Makes a source take from the derived take that plays: a copy that you can edit, which keeps where it came from (see [Derived lanes](takes.md#derived-lanes)). |

When the clip is a piece of a comp, the piano roll edits every piece of that comp, and a row `comp` over the notes shows the take of each piece. `w`, `b` and `e` stop at the edges of the pieces, as at notes. A note that goes across an edge plays whole from the take where it starts, with its own bends and other moves of the note, as the [comp rules](takes.md#comp) say.

A derived take is a take that a producer made from other clips, with its provenance and a seed (see [Derived takes](takes.md#derived-takes)). Its notes show as `░`, and the title says `take s1 (derived) · read-only`, with `stale` or `absent` after it when its source changed or its producer isn't loaded. paw refuses an edit of it with a message, and `K` tells what made it, its seed, and whether its source changed since.

When the roll shows several clips and one of them refuses edits, a delete or a paste that would change that clip changes no clip at all, and the message line gives the reason. A count, as in `3p`, and a register of pieces count as one paste, so nothing lands when any round or any piece reaches a clip that refuses edits.

## Lyrics and a singer

<!-- tags: roll-lyrics roll-singer phoneme-row -->

A clip is sung when a producer in the part graph reads its lane, for example a singer that an extension defines (see [Derived lanes](takes.md#derived-lanes)). A clip is also sung when the kind of its part gives a singer (see [Kinds of part](extensions.md#kinds-of-part)), and a producer that reads the lane comes first. The roll then shows the lyric of each note on the note in place of its pitch name, the header names the singer, for example `Words › Lyrics · singer: voice`, and the right of the header starts with the lyric under the cursor. A note keeps its lyric as its own data, and the values of the singer in its `meta`, under the name of the singer.

The controls that the singer gives (`controls` of `paw.producers.define`, or of the singer of a kind of part) decide what the roll shows:

| Control | Shows as |
| --- | --- |
| A curve | A lane of the note, with the keys of a lane of a note. |
| A value | A field of the note line. `+` `-` step it, and `c` types it. |
| A record, for example a vibrato | A field of the note line with its values. `~` switches it on or off, and `c` types `on`, `off` and values such as `depth=25`, apart by commas. |
| A choice, for example the language of a note | A field of the note line with one of the names that the singer gives, or `none` for the part's own. `+` `-` go through the names, and `c` types one. |
| A parameter of a device of the part | A field of the note line with the value of the parameter where the note starts, and a lane of the parameter under the notes (see [Lanes](#lanes)). Its lane changes it, and the note line doesn't. |
| The phonemes | The phoneme row, a lane of the clip with the name `phon`, and a field `ph` of the note line. |

A new window on a sung clip shows the phoneme row, the velocity lane, the note line and the curves, as many as the window has room for.

| Keys | Effect |
| --- | --- |
| `\w` | Types the lyrics from the note under the cursor on. The prompt names the note. The text that you type replaces the lyric, `Tab` keeps it and goes to the next note, `Enter` keeps it and stops, and `Esc` drops the lyric that you are typing. The syllables of the text fill the notes in order, so `twin-kle` fills two notes (see [Syllables and the lyric sheet](#syllables-and-the-lyric-sheet)). The syllables after the last note wait for new notes. All of it is one undo step. With no note under the cursor, the prompt still opens and takes what you type, and `Enter` says that no lyric was typed and changes nothing. |
| `\L` | Opens the lyric sheet of the clip. |
| `gR` | The singer sings the clip again. For a producer, paw makes the lane of its store wire again, as `:lane.derive` does. |
| `gh` | The singer of a kind of part sings the note under the cursor. With another singer, or with no note there, you hear the pitch under the cursor. |
| `]p` `[p` | Give the keys to the phoneme row, with the first phoneme of the note under the cursor lit, or its last. |
| `~` | Switches the control that the singer of a kind of part names as its switch, for example the vibrato of the note under the cursor. |
| `\S` | Chooses the voice of the part, when the singer of its kind offers a choice. |

The keys `gh`, `]p`, `[p`, `~` and `\S` belong to the key scope `pianoroll.sung`, which holds while the clip has a singer. A kind of part also has the key scope `pianoroll.kind.<name>`, which holds while the clip is on a part of that kind, so an extension can map keys for its kind alone. Both come before the keys of the roll.

A singer of a kind of part adds more to the roll:

- The ruler shows the row `sung`, with each phrase and its state: `waiting`, `rendering`, `draft`, `sung` or `failed`. `K` on the ruler gives the message of a failed phrase.
- The pitch that the voice sang shows as a dashed line over the notes, on the row of its pitch.
- A singer that sings one note at a time refuses a chord. `c` and `C` in insert mode say so, and step input takes the highest key of the keys that you hold.

In the phoneme row, each phoneme shows where it starts, and the phoneme under the cursor is lit, with its offset at the right, for example `k -42 ms`. A phoneme keeps its start in steps of the beat, so it keeps its place in the music when the tempo changes. The offset in milliseconds is what that start is at the tempo there.

| Keys | Effect |
| --- | --- |
| `]p` `[p` | The next phoneme, or the phoneme before. After the last phoneme of a note, the first phoneme of the next note. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | The phoneme 5/480 of a beat later or earlier, or by the count. The step is about 5 ms at 120 beats a minute. |
| `c` | Types the phoneme. Words with spaces or commas between them become phonemes of their own. |
| `x` | Gives back the phoneme that the singer sings for the lyric. |
| `w` `b` | The next note, or the note before. |
| `K` | The lyric, its phonemes with their offsets, and whether the note changed them. |

A note keeps its phonemes only after you change them. Until then, the row shows the phonemes that the singer gives for the lyric. A singer can give them in the context of the phrase, and while it works on them, they show faint.

When the kind of the part isn't loaded, the clip has no singer, and its lyrics and the data of its notes stay as they are. When the producer isn't loaded, it's absent. The header says `singer: voice, absent`, the note line shows the data that the notes keep, and `K` says that the producer isn't loaded. Each key that would change that data is refused with the same message, and so is `gR`. The lyric is data of the note, so `\w` and `:note.set lyric=` still change it.

### Syllables and the lyric sheet

<!-- tags: lyric-sheet lyric-marks -->

A lyric is the syllable that its note sings, in any language, with the marks of its word. The marks are part of the text of the lyric, so a MIDI file keeps them as its lyric events, and a project without the singer still shows them.

| Text | Syllables | What the mark says |
| --- | --- | --- |
| `twin-kle` | `twin-` `kle` | A `-` at the end of a syllable: the word goes on at the next note. |
| `dón-de_es-tás` | `dón-` `de_es-` `tás` | A `_` joins two words that one note sings. |
| `la -` | `la` `-` | A `-` alone: the note holds the vowel of the note before. A `+` is the same as a `-`, so a lyric never holds `+`. |
| `read[r iy d]` | `read[r iy d]` | Text in `[` `]` goes to the singer as it is, spaces too, for example its phonemes. |
| `さくら、` | `さ` `く` `ら、` | Kana and other syllabic scripts give one character to each note. A small kana, `ー` and a mark such as `、` or `!` stay with the character before. |

The syllables go on the notes in time order, and at one start the highest note comes first. `\w`, `:lyrics` and the lyric sheet use the same rules, and so does `paw.lyrics.split` in Lua.

`:lyrics` opens the lyric sheet of the clip, `paw://clip/12/lyrics`, as a text buffer (see [Lists edited as text](lists-edited-as-text.md)). It has a line for each phrase, with `-` between the syllables of a word, and `paw.opt.phrase_rest` decides where a phrase ends. A note with no lyric shows as `-`. When a word goes on across a phrase break, its line ends with `-`, as in `my dar-` and then `ling` on the next line.

`:w` in the sheet puts the syllables on the notes as one undo step, and the message says what it did, for example `Song: 14 syllables on 12 notes: 2 wait for a note`. A note keeps its lyric when the sheet shows it the same. When the clip changed after paw read the sheet, `:w` refuses, and `:w!` writes the sheet over the change.

- When the sheet has fewer syllables than the clip has notes, each note after the last syllable gets `-`.
- When the sheet has more syllables than notes, the other syllables wait. The clip keeps them in `meta.lyrics`, and the sheet shows them on its last line. A new note that starts after the last note with a lyric takes the first syllable that waits, and the message says so, for example `took "ling": 1 waits`. A new note between notes with lyrics takes none.

`:lyrics <text>` puts the syllables of the text on the notes of the clip in the same way, without the sheet, for example `:lyrics twin-kle twin-kle lit-tle star`.

## Insert mode: draw notes

<!-- tags: insert-mode pencil -->

Insert mode draws a new note, or it changes the note under the cursor, with a pencil that has an edge. In the arrange view, `i` and `Enter` open the clip under the cursor, or a new clip (see [Insert mode](insert-mode.md)).

- On an empty place, `i` starts a new note at the cursor, and `a` starts it on the next line of the grid after the cursor. The new note is as long as the note length of the roll, which is one grid step until you set one, so `i` then `Esc` writes one step, and `il` writes two. A count before `i` or `a` is the length in steps, so `4i` draws a note of four steps. The note stops at the next note of its pitch.
- On a note, `i` holds the note at its start and `a` holds it at its end, in [grab mode](#grab-mode-hold-the-notes-that-are-there). After `e`, the cursor is where the note ends, and `a` holds it there.

The edge of the pencil is the start or the end of its note, and the cursor is on that edge. `h` and `l` move the edge, so at the end `l` makes the note longer, and at the start `l` makes it shorter. The note shows in the green of insert mode, and the title and the start of the bottom line give the note and its edge, as in `DRAW C4 end  2 steps · 0.5 beats  vel 100`.

| Keys | Effect |
| --- | --- |
| `l` `h` | Move the edge to the next line of the grid, or the line before. A count goes first, so `4l` is a beat at the usual grid. |
| `o` | Goes to the other edge. `^` and `0` go to the start, `$` to the end. |
| `k` `j`, `+` `-`, `Ctrl-a` `Ctrl-x` | Move the note a semitone. |
| `K` `J` | Move the note an octave. |
| `r` and a name | Moves the note to the pitch of that name in the key, at most three letters away, e.g., `ra`, `rf#` or `rbb`. In D minor, `rb` gives B flat. |
| `Alt-k` `Alt-j` | Bend the note up or down at its end, `bend_step` semitones for each key (one by default). |
| `>` `<` | Move the note one grid step later or earlier, at the same distance from the grid. |
| `=` and a value | Sets the note length of the roll as a note value, so `=4` is a beat, `=8` an eighth, `=8.` a dotted eighth and `=8t` a triplet eighth. The note takes it, and so do the next notes, rests and inserts until you set another, and the title shows it. The value is the longest one that the keys after `=` start, and the keys after it do their own work, so `=87.` is an eighth and then seven more, and `=12.` is a whole note and then two more. A key that starts no value, as in `=7`, changes nothing and says `= takes a note value: 1 2 4 8 16 32 64 128, then . for a dot or t for a triplet`. |
| `c` | Makes the note a chord (see [Chords](#chords)). |
| `C` | Makes the note a strummed chord (see [Chords](#chords)). |
| `~` | Ties the note to the next note: its end goes to the start of the next note of the clip, or of the next note that you kept. |
| `Ctrl-r` and a register | Puts the notes of the register at the note, as `p` pastes them. `Ctrl-r a` puts the notes of register `a`, `Ctrl-r "` the last yank, and a count first (`2 Ctrl-r a`) puts them twice. The pencil goes on where the last one ends. A register that holds no notes does nothing and says so. |
| `Tab` | Opens the picker of snippets, and the snippet that you choose writes its notes at the note (see [Snippets](snippets.md)). While a snippet is active, `Tab` goes to its next choice. |
| `e` and a kind | Puts a controller point where the note starts: `em` the modulation wheel, `ee` expression, `eb` breath, `es` the sustain pedal, and `e` and a number any controller. A count first is the value (`100em`), and otherwise paw asks for it. |
| `Ctrl-n` `Ctrl-p` | Suggest what comes next, in place of the note. After a chord, the suggestions are the chords of the key that often follow it, and after a note, they are the notes of the key near it. The next key that edits takes the suggestion, and `Enter` takes it and stays. |
| `Ctrl-e` | Puts back the note from before the suggestions. |
| `m` and a kind | Puts a mark of the song at the note (see [Marks of the song](#marks-of-the-song)). |
| `{` `}` | Change the velocity of the note and of the notes after it. |
| `Enter` | Keeps the note, and draws the next one where it ends (legato). The next note has one note length of the roll, like a note of `i`, so `i` `Enter` `4l` gives a second note of five steps. A count first draws that many notes, so `i=8` `3 Enter` gives four eighths. When a note starts there, the pencil takes it. |
| `Space` | Keeps the note, and draws the next one a step after it ends, with a rest between (`3 Space` three steps). A step is the note length of the roll, or a grid step when it has none. |
| `.` | Keeps the note or the chord, and draws it again after it. A count goes first: `3.`. |
| `x` | Erases the note. A note of the clip goes when insert mode ends. |
| `Backspace`, `Ctrl-w` | Take back the last kept note, to draw it again. |
| `Ctrl-u` | Takes back all that this insert drew. |
| `I` | Starts or stops [step input](#step-input). The pen stays as it is. |
| `Ctrl-o` | Does one command of normal mode (for example `w`, to the next note), and draws again. The notes are written when insert mode stops, and one `u` takes back the whole insert. |
| `Esc` | Writes the notes and returns to normal mode. |

At `Esc`, paw tells what the insert did, in the words that `u` says later: `added 3 notes and changed 1 in riff`. A note that you draw as the note that is there changes nothing and makes no undo step.

- Notes of one pitch do not overlap, so a note stops at the next note of its pitch, and paw tells you.
- A note does not go before the start of its clip.
- paw does not write a note with no length (the caret of step input, and the pen after `x` or `Ctrl-u`), and a note of the clip that you shorten to no length goes.
- A note drawn over a note of the same pitch with the same start replaces it.
- A note that you take keeps its articulation and its data, and its own controllers (its pitch bend, its pressure) move with it.
- The clip grows by whole bars to hold notes that go past its end.
- Nothing goes into the project until insert mode ends, and all of insert mode is one undo step. When `i` in the arrange view makes a new clip, the clip is in the same undo step.
- `.` in normal mode draws the same shape again from the cursor, moved to its pitch, as Vim repeats an insert.
- Where the roll edits several clips, the notes go into the active clip (or, outside it, into the clip where the note starts).
- When a suggestion shows, its keys come first, so `Esc` dismisses it and the next `Esc` leaves insert mode.

### The row where an empty clip opens

A clip with no notes opens with the cursor on the first of these rows that paw can find:

1. The middle of the keys that the instrument plays. A range that you set on the part (`part.meta.range`) comes first. Then the [articulations extension](../../extensions/articulations/README.md) gives them, from the `range` of the articulation map of the part or from what a sampler says of its samples. When the key in the middle has no sound, the nearest key that sounds takes its place. The keys are the keys that you write.
2. C4.
3. The middle of the range of the part (`paw.harmony.range`), when C4 is outside that range. So a part named Bass opens on F2.

A sampler can load after the roll opened. The cursor then moves to the row of the instrument, if the cursor and the view are still where the roll opened them.

A clip with notes opens on its first note.

### Grab mode: hold the notes that are there

<!-- tags: grab-mode grab -->

Grab mode holds notes that are in the clip and changes them, and it adds no note. The mode pill says `GRAB` (`GRB` in a narrow terminal), and the title gives the first held note, its edge and the number of notes held, as in `GRAB C4 end  4 steps · 1 beat  1 note  vel 100`.

| Keys | Holds |
| --- | --- |
| `i` on a note | The note, at its start. |
| `a` on a note | The note, at its end. After `e`, `a` holds the note that ends at the cursor. |
| `3a`, `3i` | The note and the next two notes of its voice, as `3x` takes them. |
| `I` in visual mode | The start of each note that starts in the selection. |
| `A` in visual mode | The end of each note that starts in the selection. |

Grab mode has the keys of insert mode, and these keys work in their own way.

| Keys | Effect |
| --- | --- |
| `l` `h` | Move the held edge of every held note to the next line of the grid, or the line before. A held note keeps one grid step, or its own length when that is shorter. |
| `z[` `z]` | Make the grid finer or coarser, which is the step of `l` `h` `>` `<`. |
| `w` `b` `W` `B` | Move the held edge to the start of the next note, of the note before, to the next bar, or to the bar before. After `r` and a note name, `b` is still a flat. |
| `:3.2.50`, `:+1/16`, `:+12ms` | Move the held edge to a typed place, or by a typed amount. |
| `k` `j`, `+` `-` | Move every held note a semitone. When one of them would meet a note at its new pitch, no note moves, and paw names that pitch. |
| `{` `}` | Change the velocity of the held notes. The velocity of new notes stays as it is. |
| `x` | Removes the held notes when insert mode ends, and the pencil draws again (`INSERT`). |
| `Backspace`, `Ctrl-w` | Take back the last key. |
| `Ctrl-u` | Puts every held note back as it was, and the notes stay held. |
| `Enter` `Space` `.` `c` `C` `Ctrl-r` `Tab` `Ctrl-n` `Ctrl-p` | Keep the held notes, and draw on after the held note that ends last. The pill says `INSERT` again. |
| `I` | Keeps the held notes, and starts step input after them. |
| `Ctrl-o` | Does one command of normal mode, and the cursor goes back to the held edge. |
| `Esc` | Writes the change as one undo step and returns to normal mode. |

- All held notes move together. When one of them meets the next note of its pitch, or the start of the clip, all of them stop, and paw names the pitch: `E4 stops at the next E4`.
- At `Esc`, paw says what changed, for example `changed 3 notes: end +2 steps`. When nothing changed, it says `grab: nothing changed`, and there is no undo step.
- `.` in normal mode does the grab again on the note under the cursor, with the same steps: after `all` and `Esc`, `w` then `.` makes the next note two steps longer too.

### Bends

`Alt-k` and `Alt-j` bend the note with its own pitch bend (MIDI 2.0 per-note pitch bend). The bend rises or falls from the middle of the note to its end, and a second `Alt-k` bends one step more.

paw writes the bend as short steps of the pitch bend of that key in the clip, and a plugin that takes MIDI 2.0 or MPE plays it. The note shows the bend as an arrow at its end in the terminal and as a line in the window, and `K` in normal mode gives the bend. `gX` gives the keys to the pitch bend lane of the note, to draw the bend by hand.

### Chords

`c` opens a list of chords at the note. The first chord is the chord of the key on the pitch of the note, in thirds, so `c Enter` gives a triad, `4c Enter` a seventh chord and `5c Enter` a ninth chord. The chords of the key come next, and then the usual chords on the pitch. Type to search, or type a symbol, and `Enter` draws the chord that you typed, or the chord on the line if you typed none.

| Symbol | The chord |
| --- | --- |
| `C`, `Cm`, `Cmaj7`, `Am7b5`, `Csus4`, `C(add9)` | A chord by its root and quality. The root is the nearest to the note. |
| `C3maj7` | With the octave of the root. |
| `F#m9/C#` | With a bass note below. |
| `I`, `ii`, `V7`, `ii7`, `bVII` | A degree of the key, where upper case is major and lower case is minor, `o` is diminished, `+` is augmented and `ø` is half diminished. `7` adds the seventh of the scale, and a `b` or `#` counts from the major scale on the tonic. |
| `V6`, `V64` (`V6/4`), `V65`, `V43`, `V42` | An inversion, by its figures. |
| `V/ii`, `V7/V`, `viio7/V` | An applied chord, which is the chord in the key of that degree. |
| `N6`, `It6`, `Fr6`, `Ger6` | The Neapolitan sixth and the augmented sixths. |

The key is the key of the last key change (`mk`) before the note, or the key of the project (`:key`) if there is none. With no key, paw tells you and uses C major.

`C` opens the same list and strums the chord, so each note starts a 64th note after the note below it (`paw.opt.strum`, in beats). A count gives the 64ths, as in `2C`, and `:set strum_dir=down` strums from the highest note. The notes of a strum end together.

The picker of `C` also reads words at the end of what you type: `up`, `down` or `updown` for the way of this strum, and `@` and a number for the gap in 64ths. For example, `Cmaj7 down @2` strums C major seventh from the highest note, two 64ths apart. `updown` rises through the first, third and fifth note and so on, and falls through the others. The words and the count of `C` replace `paw.opt.strum_dir` and `paw.opt.strum` for that strum.

The chord replaces the note, and all of its notes are the note that you draw, so `h` `l` `=` `<` `>` `+` `-` `k` `j` change all of them. The title gives the name of the chord. `Enter` keeps the chord and draws a note after it, and `Esc` keeps it and leaves insert mode.

### Marks of the song

The pencil's `m` and a kind puts a mark, a key change, a tempo or a region. In normal mode, `ma`, `'a` and `]'` work in the piano roll as in the arrange view: a mark is a beat of the song, so `'a` in the roll goes to the same beat as in the arrange view (see [Marks and regions](marks.md)).

`m` and a kind puts a mark of the song where the note starts, and paw asks for its value. The marks are in the undo step of the insert.

| Keys | Mark |
| --- | --- |
| `mk` | A key change, e.g., `D minor`. At the start of a song with no key, it sets the key of the project, and otherwise it is a key change at the pencil. The chords after it use that key. |
| `mt` | A tempo, e.g., `96`, and `96~` ramps to the next tempo. |
| `ms` | A time signature, e.g., `6/8`, from the bar of the note (or the next bar, when the note is in a bar). |
| `mr` | A region from the note to its end (a bar when the note has no length), with a name or none. |
| `m'` | A mark with a name (see [Marks and regions](marks.md)). |

### Keys of extensions

An extension adds keys to the pencil with `paw.roll_draw.key(lhs, spec)`. The articulations extension adds `a`, an articulation on the note by name, this way. `spec.run(count, char)` changes the notes that `paw.roll_draw.pen()` gives and then calls `paw.roll_draw.shown()`, and `paw.chords.quality(suffix, steps)` adds the name of a chord.

The key bar of the pencil shows the keys of extensions after its own keys, with the start of each `spec.desc`. `spec.order` gives their order: a lower number comes first, and keys with the same number go by their names. The default is 50. The registry `paw.roll_draw.keys` holds them by key, and when an extension unloads, its keys go.

## Step input

<!-- tags: step-input -->

Step input enters notes by their names from the keys of the computer, or from the keys of a MIDI controller, such as a keyboard, pads, a wind controller, or a guitar through vinput. `I` in normal mode starts it with a caret at the cursor, and the caret is a pen with no length. `I` in insert mode starts or stops it. Step input is the pencil of insert mode, so the other keys of the pencil work at the same time, and `Esc` writes all the notes as one undo step.

For example, `I` `=8` `4d` `2f` `2a` `Esc` in an empty clip of a part named Bass, in D minor, writes four eighths on D2, two on F2 and two on A2.

| Keys | Effect in step input |
| --- | --- |
| `c` `d` `e` `f` `g` `a` `b` | Enter a note of that name at the caret, one step long, and the caret goes to its end. The pitch is the one of that name in the key at the caret, so `b` is B flat in D minor, in the octave where it is at most three letters from the note before. The first letter counts from the row of the cursor. A count first enters it that many times: `4d`. |
| `C` `D` `E` `F` `G` `A` `B` | Add a note of that name above the top note of the last note or chord. `dFA` is the chord D F A. |
| `Alt-2` to `Alt-8` | Add the second to the octave in the key above the lowest note of the last chord, so `d` `Alt-3` `Alt-5` is D F A too. |
| `+` `#`, `-` | Move the last note a semitone up or down. In a chord, the last note is the note that you added last, so `dFA#` gives D F A sharp. In step input `b` is the note B, so a flat is the letter and then `-`, as in `b-` for B flat in C major. A key with flats does it for you: after `:key F major` (the musicops extension) or `mk` and F major, `b` is B flat. |
| `'` `,` | Move the last note an octave up or down. `K` `J` move the whole chord. |
| `Alt-c`, `Alt-C`, `Alt-e` | A chord, a strummed chord and a controller point, which are `c`, `C` and `e` out of step input. A key that an extension adds to the pencil on a letter of a name moves to Alt too, as the `Alt-a` of the articulations extension. |

| On the controller | Effect |
| --- | --- |
| A key, with no other key held | Keeps the pen if it has a length, and enters the note at its end, or at the caret when the pen has no length. The note is one step long and has the velocity of the key, and the cursor goes to its end. A count typed before it, e.g., `3`, enters the note that many times. |
| More keys while one is held | Join the pen as one chord, with the same start and length. |
| The last key released | Closes the chord, so the next key enters after it. |
| Other messages | Only sound, and step input doesn't enter them. |

| More keys | Effect in step input |
| --- | --- |
| `=` and a value | Sets the step, which is the length of the notes and rests that follow, e.g., `=8.` for dotted eighths and `=8t` for triplet eighths, as in a score editor. The notes that you entered keep their length. The step is the note length of the roll. |
| `Alt-=` and a value | Sets the step, and the length of the pen too: `d Alt-=2` makes the D that you just typed a half note, and the next notes too. |
| `Space`, `3 Space` | Keeps the pen and rests one step, or three steps. |
| `Backspace`, `Ctrl-w` | Takes back what you entered last. The pen goes, and the note or chord before it becomes the pen again. After a rest, the caret goes one step back. |
| `+` `-`, `K` `J`, `r` and a name | Change the pitch of the pen, so you can fix a wrong key without playing it again. |
| `h` `l`, `o` | Move the edge of the pen. They change only this note, not the step. |
| `x` | Erases the pen and leaves the caret at its start, so you can play again there. |
| `I` | Stops step input, and you stay in the pencil. |

The mode pill of the status line shows `STEP` while step input is on, or `STP` on a screen under 80 columns. The title shows what step input does, e.g., `STEP C4 E4 · 1 beat (=4) · D minor · vel key · from Keystation 49 and the keys`. Before the first note, it names the pitch where the letters start, as in `STEP at F#5 · 1 beat (=4)`, and while keys are held it shows `STEP holding C4 E4`. With no MIDI input, the end of the title is `from the keys`. The key bar shows the keys of step input.

- The step is the note length of the roll, or a grid step when the roll has no note length. The Note tool of the roll shows it.
- `paw.opt.step_velocity` is `"key"` to use the velocity of each key, or a number from 1 to 127 to use for all notes.
- Step input listens to the MIDI input of the part of the active clip, which is its port and its channel (`:part.midi`). A part with no MIDI input listens to all ports. While step input is on, that part plays the controller, even when another part is armed.
- Step input records nothing. While the song plays or records, the keys only sound, and the title shows `STEP (paused: playing)`.
- With no MIDI input, `I` starts step input all the same and says `step input: type c d e f g a b, or play a MIDI key. Esc writes the notes`. Keys of a controller that arrive later enter. Step input has no MIDI input when no MIDI port is listed, when no port is open (the engine runs without an audio device), or when the port of the part is missing.
- `:step.input` says what step input listens to, and opens the MIDI section of the list of inputs of the part.
- Step input starts on the row of the cursor, and [an empty clip opens](#the-row-where-an-empty-clip-opens) on a row that fits its instrument.
- When a port goes away, step input releases the keys held on it.
- A key that an input filter maps (`paw.api.engine_midi_filter`) doesn't enter.
- A view of an extension takes step input with `paw.step.target(name, spec)`. See `paw.step` in the [Lua API](api.md).

### Controls of the controller

<!-- tags: step-controls -->

A key, pad or pedal of the controller can do an action of step input in place of a key of the computer. The sustain pedal works with no setup: pressed with no key held, it rests one step, and pressed while keys are held, it makes them one step longer.

| Action | Effect, as the key of the pencil does it |
| --- | --- |
| `rest` | Rests one step (`Space`). |
| `tie` | Makes the pen one step longer. |
| `back` | Takes back what you entered last (`Backspace`). |
| `erase` | Erases the pen (`x`). |
| `again` | Enters the pen again after itself (`.`). |
| `legato` | Keeps the pen, and the next note starts where it ends (`Enter`). |
| `dur.1` `dur.2` `dur.4` `dur.8` `dur.16` `dur.32` | Sets the step to that note value (`=1` to `=32`). |
| `dot`, `triplet` | Turns the dot or the triplet of the step on or off. |
| `octave.up`, `octave.down` | Moves the pen an octave up or down (`K` `J`). |
| `chord` | While the control is held, the keys join one chord, also after you release them. |
| `finish` | Ends insert mode and writes the notes (`Esc`). |

| Command | Effect |
| --- | --- |
| `:step.learn {action}` | Waits for the next key, pad or pedal of the controller, and binds it to the action by its port, channel and note or controller number. `Tab` completes the actions, and `Esc` stops the wait. |
| `:step.controls` | Lists the controls. `Alt-d` removes one. |

- A control works while step input is on. Then it doesn't enter a note, doesn't sound and doesn't record, and the title shows what it did for a moment, e.g., `STEP rest`. When step input is off, the control plays as before.
- An action that the view doesn't have shows `not here: <action>`.
- The controls belong to you, not to the song. `:step.learn` and a removal in `:step.controls` write them to `step-controls.json` in the state folder, and paw reads that file when it starts. With `--clean`, paw reads and writes no such file.
- In `init.lua`, `paw.step.bind(source, action)` binds a control for the session. `source` is `{ port, channel, note }` or `{ port, channel, cc }`, where `port` and `channel` are optional. `action` is a name from the table, `{ keys = "=8t" }` to type those keys of the pencil, or `{ down = "rest", held = "tie" }` for one action with no key held and another while keys are held, as the pedal has.
- `paw.step.unbind({ cc = 64 })` takes the default away from the pedal, so it sustains again. `paw.step.bindings()` lists the controls, and `paw.step.action(name, fn)` adds an action from an extension.

```lua
paw.step.bind({ port = "nanoPAD", note = 36 }, "rest")
paw.step.bind({ port = "Keystation", note = 21 }, "dur.1")
paw.step.bind({ port = "Keystation", note = 23 }, { keys = "=8t" })
```

## Suggestions

<!-- tags: suggestions -->

With a completion source loaded (`extensions/continue`, a language server), the piano roll can suggest what comes next. A suggestion shows as dashed ghost notes in the color of the part, with a badge over them, e.g., `1/3 continue: the bar again`. Suggestions come after a pause in the edits (`paw.opt.complete_auto`), or when you press `Ctrl-Space`, and they do not come while the song plays or records.

| Keys | Effect |
| --- | --- |
| `Ctrl-Space` | Asks the completion sources for a suggestion. |
| `Tab` | Accepts all of the suggestion. |
| `Ctrl-l` | Accepts its next note or chord. |
| `Ctrl-n` `Ctrl-p` | Show the next and the previous alternative. |
| `Alt-1` to `Alt-9` | Show that alternative. |
| `gh` | Plays the suggestion from a bar before. |
| `Ctrl-e`, `Esc` | Dismiss the suggestion. In insert mode, the first `Esc` dismisses it and the second leaves insert mode. |

See [Completion](completion.md).
