# Motions, operators and modes

<!-- tags: terminal grammar -->

The keys of paw work like the keys of Neovim, on a timeline instead of a text. In the arrange view, a part is a line, a beat is a column and a clip is a word, and in the piano roll a pitch is a line and a note is a word. All keys are mappings in `runtime/lua/paw/defaults/`, made with the functions of [your configuration](../how-to/configure-paw.md), and you can change each of them.

The arrange view and the piano roll share the keys below. The keys of one view are on its page, which are [the arrange view](arrange-view.md) and [the piano roll](piano-roll.md), and [The key rule](key-rule.md) gives the meaning that a key has in every view.

## Motions

A motion moves the cursor. A count repeats it: `3W` moves three bars.

| Keys | Arrange view | Piano roll |
| --- | --- | --- |
| `h` `l` | the next line of the grid, the line before | the same, on the grid of the piano roll |
| `j` `k` | the next and the previous part | a semitone down and up |
| `Ctrl-d` `Ctrl-u` | four parts down and up | an octave down and up |
| `w` `b` `e` | the start of the next clip, the start of this clip, the last cell of this clip | the same for notes, at any pitch |
| `W` `B` `E` | the next and the previous bar, the last cell of the bar | `W` `B` the same. `E` lists the notes in the piano roll, so it does not move there. |
| `0` `^` `$` | the start of the project, the first clip of the part, the end of its last clip | the start of the clip, the first note, the end of the clip |
| `gg` `G`, `5G` | the first and the last part, part 5 | the highest and the lowest note |
| `]f` `[f` | | the next phrase, the start of this phrase or the one before |
| `]c` `[c` | | the next chord, the chord before: where two or more notes start together |
| `9\|`, `:9` | bar 9; in a scope with time, its bar 9 | |
| `@9\|`, `:@9` | bar 9 of the song, also in a scope with its own bars | |
| `]z` `[z` | the next scope beside this window's scope, the one before ([Scopes](narrowing.md)) | the next clip of the part, the clip before, in the same editor |
| `:3.2.50` | bar 3, beat 2, and 50 hundredths of a beat | the same |
| `:+2` `:-2` | two bars later or earlier, at the same place in the bar | the same |
| `:+1/16` `:-1/8t` | a sixteenth note later, an eighth triplet earlier | the same |
| `:+12ms` `:-12ms` | 12 milliseconds later or earlier, by the tempo of the song | the same |
| `/name`, `n` `N`, `*` | finds a clip or part by name, the next match, the previous match, the next clip with the name of this clip | finds a note by its pitch name (`/c4`) |
| `gP` | the playhead | |

### Motions and the grid

In the arrange view, on its lanes and in the piano roll, each key that moves in time follows one of a few rules, so that the cursor stays on the lines that the ruler draws. The piano roll uses its own grid setting (`paw.opt.note_grid`), and its lines start at the bars of the song, not at the start of the clip.

| Keys | Where they go |
| --- | --- |
| `h` `l`, the arrows | The next line of the grid, or the line before. From a place between two lines, the first press goes to the line next to the cursor in that direction. |
| `w` `b`, `0` `^` `$`, `gP`, marks | The exact place of the thing, which can be between two lines. The end of a recorded take is often between two lines. |
| `e` | The last line of the grid before the end of the clip or the note, or its start when it is shorter than one step. After an operator, the region ends at the exact end of the thing, so `de` and `ye` take the whole clip or note, as `de` takes the whole word in Vim. On the last cell, `de` takes that cell. |
| `j` `k` | The same time on the next or the previous row. When a scope, or the end of the clips in the piano roll, kept the cursor from the time that it was asked to go to, the next row gets that time back. |
| `H` `L`, `>` `<` | A whole clip, point or note moves by grid steps, and it keeps its distance from the grid. |
| `Alt-h` `Alt-l` | One edge goes to the next line of the grid, or the line before. |
| `=` | The one key that puts clips and notes on the grid: on the nearest lines. |

A new clip, a split, a paste and a recording start at the exact place of the cursor, and paw doesn't move the end of a take onto the grid. An operator takes the time from the cursor up to where the motion goes, and the end isn't part of it, so `dl` deletes up to the next line. A selection that didn't grow takes the time up to the next line.

The cursor is a block from its point up to the next line of the grid. The point is the left edge of the block, drawn brighter, and the ruler marks it with `▿`. Each action at the cursor acts at the point, not at the line of the grid before it: a split (`S`), a mark (`ma`), a paste (`P`) and the fades `\fi` `\fo`. Their messages give the exact place and time, for example `split loop at 1.2.50 · 0:00.750`.

When the cursor is between two lines, its block is in amber. The status line then gives how far it is after its line in hundredths of a beat (`grid 1/4 · +.31`), the window bar gives the position with its hundredths (`Song 2.2.31`), and `K` on an empty place gives the bar, the beat and the ticks of 1/960 of a beat. Press `h` or `l` to put the cursor back on a line.

The piano roll shows the same: the block of the cursor is in amber, the status line gives the offset (`grid 1/16 · +.15`), and the title of the roll gives the pitch and the position (`G4  2.2.40`). A note that starts in the second half of its first column starts with `▐`, and `K` on a note gives its start, how far that is after the grid, and its length.

The [drum grid](../../extensions/drums/README.md#the-grid) and the [score](../../extensions/notation/doc/reference.md) draw cells, not a stretch of time, and `h` `l` put their cursor on a line. Their lines start at the bars of the song too: the drum grid has the grid of its step, and the score has the grid of the chosen value. A hit of the drum grid that starts between two lines shows in the cell that holds it, with a dot after it (`▇·`).

### The grid that follows the zoom

The grid is `auto` by default (`paw.opt.grid` in the arrange view, `paw.opt.note_grid` in the piano roll). An `auto` grid picks its step from the zoom, so that each cell is at least `paw.opt.grid_density` columns wide (`paw.opt.note_grid_density` in the piano roll, 2 by default). The steps go from 1/4096 of a beat up to a beat, then a bar, then 2, 4, 8 and 16 bars. A step under the bar divides each bar of the time signature, so that a bar line never cuts a cell. `zi` and `zo` change the step, and `z[` `z]` make the cells narrower or wider: they halve or double the density, from 1 to 16 columns. The status line gives the step that the grid has now (`grid auto 1/16`).

When the time signature changes in the song, a step under the bar divides the bars of each signature, and the shortest bar sets the width of a group of bars. So the step can be coarser than one signature alone would give.

A grid of a fixed step, such as `1/16`, keeps its step while it's wider than one column. When you zoom out further, its step doubles until a cell is one column wide, and the status line gives both (`grid 1/64 → 1/16`). Each line of the doubled grid is a line of the grid that you set, so `h` and `l` never move less than one column. A step that would no longer divide each bar of every time signature in the song becomes the bar lines. `:grid 1/16` sets a fixed step, and `:grid auto` gives the `auto` grid back.

To see the counts, `:set relativenumber` shows how many `j` or `k` go to each part, and `:set relativebar` shows how many `W` or `B` go to each bar. [The part column](arrange-view.md#the-part-column) has the details.

## Marks and jumps

| Keys | Effect |
| --- | --- |
| `ma`, `m Enter` | Sets mark `a` at the cursor. Names the mark at the cursor, or puts a new named mark. The project saves the marks, and the ruler shows them. |
| `'a`, `` `a ``, `''` | Goes to the beat of mark `a` on the same part. Goes to its beat and its part. Goes to the place before the last jump. |
| `g'a`, `` g`a `` | Goes to mark `a`, and the jump list stays as it is. |
| `]'` `['` | Goes to the next mark, or the one before. `` ]` `` `` [` `` also go to its part. |
| `:delmarks a b c-e Solo`, `:delmarks!` | Removes marks, the same as in Vim (`:delm`). `Tab` completes the marks that are set. With `!`, removes every lowercase mark, and the uppercase marks stay. |
| `Ctrl-o` `Ctrl-i` | Moves back and forward through the places of the jumps. To enter a scope, to leave it and `]z` are jumps, and a jump keeps the scope of the window. |
| `g;` `g,` | Moves back and forward through the places of the edits (`3g;` three edits back). Each view keeps its own list. |
| `` `. ``, `'.` | Goes to the place of the last edit. |
| `:changes` | Lists the places of the edits. |
| `gX` | Removes the region that the cursor is in. |

[Marks and regions](marks.md) has each key, command and field of a mark.

## Operators

An operator acts on what a motion moves over, on a text object, or on a selection. An operator typed two times acts on whole lines, so `dd` deletes a part and `3dd` deletes three parts. On the row of an automation lane, `dd` deletes only the lane. `Esc` drops an operator that waits. So does each other key that is no motion and no text object: `dx` does nothing. A key that opens something for the next keys (`:`, `/`, `?`, `<leader>`, a picker) drops the operator and then opens it.

| Keys | Arrange view | Piano roll |
| --- | --- | --- |
| `d` | deletes: `dw` up to the next clip, `d2W` two bars, `dd` the part | deletes notes: `dw`, `d4l`, `dd` every note of the pitch |
| `y` | copies to a register, for `p` | the same |
| `c` | empties the time, and opens a new clip there to enter notes | deletes, then enters notes |
| `>` `<` | moves clips a grid step later or earlier, and each keeps its distance from the grid (`>>` all clips of the part) | the same for notes |
| `=` | snaps clips and their notes to the nearest lines of the grid | puts the start and the end of each note on the nearest lines |
| `gc` | mutes or unmutes clips, `gcc` the part | |
| `gl` | sets the playback loop to it and turns looping on: `glic` the clip, `gl4W` four bars, `glar` the region | the same |
| `zn` | enters it as a scope, in this window: `znar` the region, `znag` the group, `znit` the part; `znn` the innermost scope at the cursor ([Scopes](narrowing.md)) | |
| `zf` | folds it: `zfar` the region into one column, `zfag` the group into one row, `Vjjzf` the parts into one row ([Folds](narrowing.md#folds)) | |

## Text objects

A text object names a part of the project. A letter names the same thing in every view: `c` is the clip, `h` the chord and `n` the note (a hit in the drum grid).

| Keys | Arrange view | Piano roll |
| --- | --- | --- |
| `ic` | the clip under the cursor | every note of the clip under the cursor |
| `ac` | the clip and the gap after it | the same |
| `ih` | | the chord at the cursor |
| `ah` | | the chord as the harmony reads it |
| `ib` | this bar (`2ib` two bars) | this bar |
| `il` | the loop | |
| `ir` | the innermost region that the cursor is in, on this part (`2ir` the region around it) | the region that the cursor is in |
| `ar` | the innermost region that the cursor is in, on every part (`2ar` the region around it) | the same |
| `it` | everything on the part | |
| `ie` | the entire project | every note of the clip |

In a window narrowed to a scope ([Scopes](narrowing.md)), the text objects take only what the scope shows. `ie` is the entire scope, its parts in its time. `ar` is the region on the parts of the scope, cut at the edges of its time, and `ir` and `it` are cut there too. So in `Song › Bridge › Strings`, `dar` deletes the clips of the strings in the region, and the other parts keep theirs.

In visual mode, the same text object again takes in one more, as `iw` does in Vim, so `vih` and then `ih` selects this chord and the next.

### Objects of the piano roll

In the piano roll, the text objects are the objects of the music. `i` names the object, and `a` names the object with what is around it. A count takes more of the same object, and each operator acts on each object, so `div` deletes a voice, `>ih` moves a chord later, `yip` copies a phrase, and `vi=` and then `+` transposes every note of a pitch.

| Keys | `i`: the object | `a`: with what is around it | A count |
| --- | --- | --- | --- |
| `in` `an` | the note under the cursor | the note and the rest after it, up to the next note of its voice | `3in`: the note and the next two notes of its voice |
| `ih` `ah` | the chord: the notes that start with the note under the cursor. Away from a note, the notes that sound at the cursor | the chord as [the harmony](harmony.md) reads it: every note of its phrase that starts while that chord holds, also the notes of a broken chord. Where the harmony reads no chord, the notes that sound with the chord | `2ih`: the chord and the next place where two or more notes start together |
| `ip` `ap` | the phrase: the notes with no rest between them longer than `paw.opt.phrase_rest` (half a beat). From a rest, the next phrase | the phrase and the rest after it | `2ip`: two phrases |
| `iv` `av` | the voice of the note: the bass if the note is the lowest of the notes that sound with it, else the line at its place from the top (the top line, the second line) | the voice and the notes that double it, on the same pitch class, at the same time | |
| `i=` `a=` | every note of the pitch | every note of the pitch class, in every octave | |
| `ib` `ab` | the bar | the same | `2ib`: two bars |
| `ic` `ac` | every note of the clip under the cursor | the same | |
| `ir` `ar` | the region of the song that the cursor is in | the same | `2ir`: the region around it |
| `ie` `ae` | every note of the clip, or of the clips that the roll edits | the same | |

A note that sounds alone is in the top line and in the bass. Two notes can overlap for less than an eighth of a beat, and they are then legato, which means the first note is not a second voice.

A voice, a pitch class or a chord can leave other notes between its notes. The object names its notes, and an operator does not touch the other notes. In visual mode, such a selection shows on its notes.

`]f` and `[f` go to the next phrase and to the start of this phrase. Extensions add objects with `paw.keymap.textobject`, and the articulations extension adds `ia` (the notes with the same articulation).

## Visual mode

Visual mode selects first, and an operator or a key then acts on the selection.

| Keys | Arrange view | Piano roll |
| --- | --- | --- |
| `v` | selects time, across the parts that `j` and `k` add | selects time at every pitch |
| `V` | selects whole parts | selects whole pitches |
| `Ctrl-v` | | selects a rectangle |

| Keys | On a selection |
| --- | --- |
| `x` | Deletes it. |
| `~` | Mutes it. |
| `J` | Joins the clips. |
| `Ctrl-a` `Ctrl-x`, `+` `-` | Transposes it. Over whole parts (`V`), changes the volume. |
| `}` `{` | Over whole parts (`V`), changes the pan. |
| `p` | Replaces it with the register. |
| `o` | Goes to the other end. |
| `gv` | Selects the last selection again. When some of its clips or notes are gone, it says how many. |
| `:` | Types a command for the selection. The line starts with `'<,'>`, the name of the last selection. |

### A selection of several members

A selection is a set of members. Each member is a range of `v`, `V` or `Ctrl-v`, or a thing, such as a clip in the arrange view or a note in the piano roll. One member is the primary member, and the status line shows the set when it has more than one member. The keys below change the set and make no undo step:

| Keys | Effect |
| --- | --- |
| `m` | On a range that grows, keeps it, so that `v` starts another range. Right after `v`, on a clip or a note, makes a selection of that thing. In a selection of things, adds the thing under the cursor, or takes it out. |
| `Backspace` | Takes out the primary member. |
| `,` | Keeps only the primary member. |
| `]m` `[m` | Go to the next member and to the member before, and make it the primary member. |
| `K` | Describes the selection and its primary member. |
| `s` | Selects the things in the selection that a query finds: the notes in each range of the piano roll, the clips in each range of the arrange view, or the notes of each clip of a selection of clips. Press `Enter` with nothing typed to take all of them. The selection becomes a selection of things. In the mixer, `s` solos the parts of the set instead. |
| `g/` | Keeps the members that a query finds. A range stays when a thing in it matches, and a clip stays when it or one of its notes matches. |
| `g!` | Keeps the members that a query does not find. |
| `Alt-s` | Splits each range at the bar lines. A count gives the bars of each piece: `2 Alt-s` makes pieces of two bars. |
| `Alt-S` | Splits each range by what you type: `bar` or `2bar`, a note value (`1/8`, `1/8t`), or a pattern of steps (`x.`). |
| `gv` | Swaps the selection with the one before it. After `s`, `g/`, `g!`, a split or `,`, it gives back the selection as it was, and `gv` again gives back the new one. |

`s`, `g/`, `g!` and `Alt-S` open the command line on their command, so `Tab` completes the names of the fields and `Esc` cancels. The query is the language of [Structural queries](queries.md). A test alone is a test of the things of the view: `vel<40` is `note[vel<40]` in the piano roll, and `name~=pad` is `clip[name~=pad]` in the arrange view. A query that keeps nothing leaves the selection as it was, and the message says so: `no note matches vel<40: the selection stays`.

The lines of a split come from the grid of the window, so they follow the time signature, the swing and the scope. A pattern of steps uses the grid of the window, starts again at each bar line, keeps the cells under an `x` and drops the cells under a `.`: on a grid of 1/8, `.x` keeps the off-beats. On a selection of things, a pattern keeps the members by their order (`x.` keeps every other note), and the other splits refuse.

An operator acts on every member, from the last to the first, and the change is one undo step. `u` names the change with its count, as in `undid removed 3 notes of riff`. The same change in more clips is one name with the total, as in `undid moved 729 notes up 12 semitones in 12 clips`. A step that adds, changes and removes notes names each kind with its total, as in `added 1 note and removed 2 in 2 clips`. In the arrange view, `Ctrl` and a click, `Shift` and a click, and a box drawn with the pointer choose clips in the same set. Each window has its own selection, and the windows of one clip in an editor share one selection while `paw.opt.editor_follow` is on.

### Sets in each view

Each view below has the keys of a set, and `m` takes the thing under the cursor:

| View | What `m` takes | Notes |
| --- | --- | --- |
| Arrange view | a clip, or a point on an automation lane row | On a lane row, `+` `-`, `x`, `L` and `H` act on each point of the set. |
| Piano roll | a note | The velocity lane draws the bars of the notes of the set in front, in the color of the selection. |
| Devices view | a node | The nodes need not follow each other. `gc` bypasses each one. |
| Mixer | the part of a strip | `gc` mutes each part, and `+` `-` change the row under the cursor on each strip. |
| Drum grid | a hit | `+` `-` and `x` act on each hit. |
| Notation | a note | `+` `-` and `x` act on each note. |

Some views add keys of their own for a set:

- In the devices view, `gs` wraps only nodes that follow each other in one branch. On a set of nodes apart it refuses with `gs wraps nodes that follow each other in one branch: the selection has 2 pieces`. `Enter` takes a set of nodes to the inspector, and the inspector shows the primary member. Its value keys and `c` then change the parameter on each device of the set that has it, and the message says `Threshold on 2 devices`. The inspector changes one device again when the keys go to another view.
- In the piano roll, the controller moves that the pointer chooses in the lane under the notes are a set of moves. `x` and `d` take them away in one undo step, and the other operators refuse with `this key acts on notes: on a set of controller moves, x and d take them away`.
- In the event list, `m` adds the note of the row to the set of its clip, or takes it out, and a bar at the left of the row shows each member. The set is the last set of the clip, so `gv` in the piano roll opens it. A row of a controller move refuses, because the moves of a set are chosen in the lane under the piano roll.

A selection of `v` or `Ctrl-v` includes the cell under the cursor, in the same way that the selection of Vim includes the character under the cursor. At a grid of one beat, `v15l` selects 16 beats, which are four bars of four beats, and `v15h` from beat 15 selects the same 16 beats. When the cursor is on a note (or a drum hit), the selection includes the whole note. `V` selects whole rows.

`vW` takes in the first cell of the next bar, in the same way that `vw` in Vim takes in the first character of the next word. `ve`, `vE` and `vNib` end on the last cell of the clip, the bar or the bars, so `v3E` selects three bars and no more. A motion after an operator keeps its own end, so `d4l` deletes four steps.

## Registers

| Keys | Effect |
| --- | --- |
| `p` | Pastes after the clip or note under the cursor. Parts go below. |
| `P` | Pastes at the cursor. Parts go above. |
| `3p` | Pastes three times, one after the other. A next `p` continues from the last one. |
| `"a` | Names register `a` for the next command (`"ayy`, `"ap`). `"A` adds to register `a`. |
| `"_` | The register that keeps nothing. |
| `"0` | The register of the last copy. |
| `:registers` | Shows the registers. A register of a selection of several ranges shows its count of pieces, how many beats they span, and the clips or notes in them: `pieces  2 pieces over 12 beats, 2 clips`. |

Pasted time replaces the music that was there. With ripple on, a delete
closes the gap and a paste moves the music after it. `\r` in the arrange
view, or `:ripple`, goes from off to `parts` to `all`, and the status line
shows `ripple` or `ripple all` while it's on.

| Mode | What moves after the edit |
| --- | --- |
| `off` | Nothing. A delete leaves a gap, and a paste covers the music there. |
| `parts` | The clips and the automation points of the parts of the edit. An edit on every part also moves the marks, the regions, the tempo changes and the time signatures. |
| `all` | The clips and the automation points of every part, the master too, with the marks, the regions, the tempo changes and the time signatures. The time also goes from the parts outside the edit, but the register holds only the parts of the edit. |

A delete takes out the automation points and the marks in the deleted time.
The last automation point, tempo change or time signature in that time moves
to the start of the gap, so the value after the gap stays the same. A region
keeps the part of it that stays. `:ripple parts` and `:ripple all` set a mode
by its name, and `paw.opt.ripple` holds it.

A yank or a delete of a selection of several ranges keeps one piece for each range, with its place from the first range in rows and beats. `p` and `P` in normal mode put every piece at the cursor at its place, so the gaps between the pieces stay, and the message says `pasted 2 pieces over 12 beats`.

The pieces go in one after another, in the order of the members, so a later piece replaces what an earlier piece put where they overlap. A piece that would go below the last part, before the start of the song, or outside the pitches 0 to 127 stays out, and the message warns: `pasted 1 of 2 pieces over 4 beats: the others do not fit`. `p` in visual mode puts a register of one piece into each member, and a register of as many pieces as members puts piece 1 into member 1, piece 2 into member 2, and so on. Other counts refuse with `the register has 3 pieces and the selection 2`.

## Repeat and macros

| Keys | Effect |
| --- | --- |
| `.` | Repeats the last change, with a new count if you give one. |
| `.` in visual mode | Does the last change on each member of the selection, in one undo step. |
| `qa` | Records keys into register `a`, until the next `q`. |
| `@a` | Plays the keys of register `a`. `5@a` plays them five times. |
| `@a` in visual mode | Plays the keys of register `a` at each member of the selection. |
| `@@` | Plays the last macro again. |
| `@:` | Repeats the last command line. |

After an operator that changes something in visual mode (`d` or `c`, for example), `.` remembers the operator and the selection, not the keys that made them. In normal mode, `.` then acts on a selection of the same size at the cursor: after `Vjd`, `.` deletes the same count of parts from the part under the cursor, and after `vjd`, it takes the same stretch of time on the same count of parts. With several members, the primary member goes to the cursor, and each other member keeps its place from it. A register, a count and a remapped key of the operator stay as they were. The repeat is one undo step. `y` changes nothing, so it leaves the last change as it was, and `Esc` in visual mode keeps it too.

After a change on a selection of things, such as clips or notes, `.` in normal mode acts on the thing under the cursor. In another view than the one of the change, `.` changes nothing and says where the change was. In visual mode, `.` does the last change on each member of the selection that is open now. When a project opens, paw forgets the last change, so `.` says `nothing to repeat yet` until you make one.

A key that opens a picker or a popover, such as `\a` of the articulations extension or `Ctrl-s` for a snippet, makes a change only when you choose. Then `.` repeats the choice as its command line, so after `\a` and `col`, `w.` gives the next note the same articulation, with no picker. A picker that names no command line for its choice leaves nothing to repeat, and `.` then says `. cannot repeat the last change` and names the key. An extension names the line with `paw.keymap.repeat_line(line)` in the function of the choice.

`@a` in visual mode and `:'<,'>normal keys` type the keys in normal mode at each member, from the last member to the first, with the cursor on the thing of the member or at the start of its range. All of it is one undo step, and the message says where it ran: `played @a at 3 clips`. `.` in visual mode after a change of normal mode types the keys of the change at each member in the same way.

A run fails when a key gives an error, or when it gives a warning and changes nothing. A run that fails stops the rest, and the members that ran before it stay changed in that undo step. The message names the member and the reason: `played @a at 1 of 3 clips: stopped at Pad 7: no notes`. A warning of a run that did its work does not stop the rest, and the message counts the warnings at the end: `played @a at 50 clips, 3 warnings`.

## Prompts in insert mode

A key of insert mode can open a prompt, such as the name of a rack in the devices view or the file of `f` in the arrange view. The prompt keeps the insert. When you press `Enter` or `Esc` in the prompt, you are back in insert mode, at the same place, and the next key goes on with the same insert. `Esc` in the prompt cancels only the prompt, as `Esc` does on the command line that Vim opens with `Ctrl-o :`, so a second `Esc` stops insert mode.

What the prompt changes is part of the insert. One `u` takes back the whole insert, with the answer to the prompt, and the message of the insert comes once, when insert mode stops.

## One command from insert mode

`Ctrl-o` in insert mode does one command of normal mode, such as a motion, an operator or a command line, and then goes back to the same insert. The insert stays open while the command runs, so the command is part of the one undo step of the insert, and the message of the insert comes once. The insert goes on at the cursor that the command leaves. `Esc` before the command cancels the command and goes back to insert mode. If the command moves the focus to another view, insert mode stops. The arrange view, the text buffers, the piano roll, the devices view and notation have this key.

## Undo

| Keys | Effect |
| --- | --- |
| `u` | Undoes the last step, and shows its name: the name that the action gave (`undid delete the clip bassline`), else what changed, with the count and the amount (`undid moved 8 notes of riff up 12 semitones`), else the description of the key (`undid Snap notes to the grid`). A value key and a clip delete say the same words when they act, for example `Bass volume +1.0 dB` and `deleted the clip bassline`. |
| `Ctrl-r` | Redoes the step. |

The key or the command that changed something names a step, and a motion before it does not. A line typed after `:` names its step, and a value set to the value that it has makes no step. The undotree extension adds `g-`, `g+`, `:earlier 2m` and `:later 5`, to return in time across branches. [Options](options.md#undo-and-safety) gives the size of the history.

## Ranges

`:` also takes the Ex commands of Vim over bars and parts, for example `:5,8d`, `:%s/c4/d4/g` and `:g/vel<20/d`. A command can also take bars before its name, as in `:5,8notation.transpose 2`. [Ex commands](ex.md) describes them.
