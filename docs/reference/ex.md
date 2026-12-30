# Ex commands: ranges, `:s` and `:g`

<!-- tags: ex ex-ranges-s-and-g ranges -->

The command line takes the Ex commands of Vim, and they act over time and parts where the commands of Vim act over lines. A line is a range followed by a command, so `:5,8d` empties bars 5 to 8. Each line is one undo step with the line as its name, so `u` undoes `:%s/c4/d4/g` at once, and the line goes into the history (`:` then `Up`).

## Ranges of time

A bar is a number, and a beat is `bar.beat` (`5.3`), counted from 1 in the beats of the time signature. Both include the whole of the last one, so `:5,8` ends where bar 9 starts, and `:5.3,5.4` is two beats.

| Range | Covers |
| --- | --- |
| `5`, `5,8`, `5.3,6.1` | a bar; bars 5 to 8; from beat 3 of bar 5 to the end of beat 1 of bar 6 |
| `@19`, `@19.3` | bar 19 of the song, and its third beat, also in a scope with its own bars |
| `%` | the whole song, to the end of the bar where its last clip ends. In a scope with time, the time of the scope. |
| `.`, `$` | the bar of the cursor; the last bar (in a scope with time, its last bar) |
| `.+4`, `$-1`, `5.3+2` | four bars on; the bar before the last; two beats on (after a beat, offsets count beats) |
| `'a,'b` | from mark `a` to mark `b`, exactly. `'a` alone is the bar of the mark. |
| `'<,'>` | the last selection of the focused view: its time, and its parts in the arrange view, its pitches in the piano roll (a `Ctrl-v` or `V` selection), or the clips and notes that the pointer chose: the pointer chooses into the same set |

## Ranges of parts

A range of parts comes before a range of time.

| Range | Covers |
| --- | --- |
| `t2`, `t2,t4`, `t2,4` | part 2, parts 2 to 4 |
| `t.` | the part of the cursor |
| `t$` | the last part |
| `t*` | every part |
| `t/Drums/` | every part whose name holds `Drums` |
| `t'<,'>` | the parts of the selection |

- The text in `t/…/` is a pattern of a name. It is found anywhere in the name, and case does not count. As in Vim, `^` at its start holds it to the start of the name, and `$` at its end holds it to the end, so `t/^Bass$/` is only the part `Bass`. To find these characters in a name, type `\^`, `\$` or `\\`. The terms `name:` and `part:` and the search `/` read a name in the same way.
- A range of time alone covers every part. In the piano roll and the score, it covers the notes of the clips that the view edits.
- A range of parts alone covers whole parts.
- Both together cover that time on those parts, so `:t2 5,8d` empties bars 5 to 8 of part 2.
- A range with no command goes there: `:$`, `:t3`, `:'a`, `:@19`. In an editor of a clip (the piano roll, the event list, the drum grid, the notation view), `:9` moves the cursor of the editor to bar 9, and in the curve editor it moves the cursor of the song, which is also the cursor of the curve. A range of parts gives the keys to the arrange view, when the keys were in another view. A bar or a time (`:89`, `:89.2`) typed in a panel such as the devices gives the keys to the window that shows time.
- `:t` with the name of a part goes to that part, as `:t3` goes to the third: `:t Lead Vox`. The name follows the rule of every command that takes a part, so a name that two parts hold gives a message and the cursor stays. Digits alone are a number, also after a space: `:t 25` goes to the 25th part, even when a part is named `25`. To go to a part by such a name, type `:t/25/`.
- In a window narrowed to a scope ([Scopes](narrowing.md)), the ranges see only its parts and its time. The bars that you type are the bars of the scope, from 1 at its start, and `@19` is bar 19 of the song. In `Song › Bridge`, where the bridge starts at bar 17 of the song, `:%quantize` snaps only the notes of the bridge, and `:3` and `:@19` go to the same bar.
- A number before a command that takes no range is its count: `:3snippet arp`.
- A command that an extension makes with a range gets one: `:5,8notation.transpose 2`.

## Commands

Without a range, most commands take the bar of the cursor (`.`), in the same way that the commands of Vim take the line of the cursor. `:g` and `:v` take the whole song, and the part commands take the part of the cursor.

| Command | Effect |
| --- | --- |
| `:5,8d`, `:5,8d!`, `:t2d` | Empties bars 5 to 8 of every part, and cuts clips at the edges. `d!` removes the time and closes the gap ([The time of a range](#the-time-of-a-range)). A range of parts alone deletes the parts. The deleted music goes to the register (`:5,8d a` to register `a`), for `p`. In the piano roll: the notes. |
| `:5,8y`, `:5,8y a` | Copies them to the register. |
| `:5,8co 17`, `:5,8co! 17` | Copies bars 5 to 8 to bar 17, over the music there. `co!` makes room there and copies the time too ([The time of a range](#the-time-of-a-range)). `:t2 co 4` copies part 2 below part 4 (`0` for the top). |
| `:5,8m 17`, `:5,8m! 17` | Moves them. `m!` moves the time too: it closes the gap that they leave and makes room where they go ([The time of a range](#the-time-of-a-range)). |
| `:5,8>`, `:5,8>>`, `:5,8< 3` | Moves the clips that start there a grid step later, two steps later, three steps earlier. In the piano roll: the notes, by its grid. |
| `:5,8j` | Joins the MIDI clips on each part into one. |
| `:5,8loop`, `:'<,'>loop` | Sets the playback loop to bars 5 to 8, or to the selection, and turns looping on. `:loop off` and `:loop on` turn looping off and on, and `:loop` alone toggles it. |
| `:5,8region Verse` | Makes a region over bars 5 to 8 with the name Verse. |
| `:5,8transpose 12` | Moves notes by semitones. `:adjust` can change the number afterwards. |
| `:%quantize`, `:%quantize 1/16`, `:%quantize 1/16 strength=50` | Snaps notes to the grid of the piano roll, or to a note value or a count of beats. `strength` is from 0 to 100 (100 is the default) and moves each note that part of the way to the grid. A note on the grid already stays where it is, and when no note moves, paw tells you so. `:adjust` can change both afterwards. |
| `:adjust grid=1/8`, `:adjust 7` | Does the last command again with other parameters, in place of its undo step. See below. |
| `:t2,t4 mute`, `:t* unmute`, `:t/Drums/ solo`, `:t* unsolo` | Mutes and solos parts. `mute!` and `solo!` switch each part. `:5,8 mute` mutes the clips in bars 5 to 8. |
| `:t* volume -=3`, `:t2 volume -6` | Steps the volume of parts down 3 dB. Sets it to -6 dB. |
| `:t2 pan -0.5`, `:t2 pan +=0.1`, `:t2 pan -80` | Sets the pan, from -1 (left) to 1 (right), or from -100 to 100 when the number is past 1. Steps it to the right. The message gives the name of the part and the pan that it got, for example `Drums pan L80`. |
| `:t2,t4bounce`, `:'<,'>bounce` | Renders the parts to one new audio part and mutes them. With a range of time, it renders that time and mutes only the pieces of the clips in it. See [Bounce](export.md#bounce). |
| `:5,8normal x`, `:t* normal gcc` | Types keys at the start of each bar of the range, on each of its parts. With a range of parts, at each part. With `'<,'>` on a selection of several members or of things, at each member, from the last to the first, in one undo step: a run that fails stops the rest, and the message names the member. |
| `:%s/pattern/replacement/flags` | Changes what matches (below). |
| `:&`, `:&&` | Does the last `:s` again on a range, without and with its flags. |
| `:g/pattern/command` | Runs a command on every match: `:g/vel<20/d`, `:g/name:Verse/mute`, `:g/c4/normal x`. With no command, `:g/vel<20/` puts the matches in the quickfix list, for `]q` and `:cdo`. |
| `:g!`, `:v` | Runs a command on everything that does not match. |
| `:selection.keep query`, `:selection.keep! query` | Keeps the members of the selection that a [query](queries.md) finds, or that it does not. A test alone is a test of the things of the view (`vel<40`). `g/` and `g!` in visual mode do the same. |
| `:selection.split how` | Splits the ranges of the selection: `bar`, `2bar`, a note value (`1/8`), or a pattern of steps (`x.`). On a selection of things, a pattern keeps the members by their order. `Alt-S` in visual mode does the same. |
| `:selection.primary` | Keeps only the primary member of the selection. |
| `:'<,'>select query` | Selects the things in the selection that the query finds. `s` in visual mode does the same. |

### The time of a range

With `!`, the commands `d`, `co` and `m` edit the time of the song and the
music in it. What belongs to the time depends on whether the range names
parts.

| Range | What goes with `d!`, `co!` and `m!` |
| --- | --- |
| Bars alone (`:5,8m! 17`) | The clips and the automation of every part and of the master part, the tempo, the time signature, the key, the marks and the regions. The bars start at their new place with the tempo, the time signature and the key that they had, and the music after them goes on with its own. |
| Parts and bars (`:t2 5,8m! 17`) | The clips and the automation of those parts. The tempo, the time signature, the key, the marks and the regions do not move, and the message tells you so. |

- To move the music of every part without its time, name all the parts with
  `:t* 5,8m! 17`.
- A selection of rows and bars counts as bars alone when it covers every
  part, and in a window narrowed to some of the parts, a range takes only
  those parts.
- The place of `m!` and `co!` is counted before the edit, so `:5,8m! 17` puts
  the bars in front of the music that starts at bar 17. The message gives the
  new place and what moved, such as `moved bars 5–8, now bars 13–16: 14
  clips on 9 parts, 2 marks and 1 region, with 78 bpm and A minor`.
- A region that is wholly in the bars goes with them. When only some of its
  bars are taken, `m!` and `d!` make the region shorter. When `m!` or `co!`
  puts bars inside a region, the region gets longer. The message names each
  region that changed, for example `Verse is 3 bars now`.
- When an edge of the edit is inside a tempo ramp, the bars keep the tempo
  that they had. The ramp ends at the edge, and its other part starts with the
  tempo that it had there.
- The loop range stays where it is.
- With `paw.opt.ripple = "all"`, `d!` and `co!` on some parts also remove the
  time from the rest of the song, or make room in it.
- When a clip is cut, each piece keeps the data that extensions store at its
  beats, such as the marks of a score. Only the first piece keeps the data of
  an extension that doesn't declare its times (see
  [Times in the `meta` of a clip](lua-objects.md#times-in-the-meta-of-a-clip)).
- Without `!`, the commands edit the clips only, and the automation, the tempo
  and the marks stay where they are.

## Adjusting the last command

`:adjust` changes the parameters of the last command and runs it again. paw puts the project back as it was before the command, runs the command again on the same range with its first parameters and the new ones, and the result takes the place of the command in the undo tree. `u` then returns to the state before the command.

A parameter has a name, and you give it as `name=value` or by position. `:quantize 1/16` followed by `:adjust strength=50` is the same as `:quantize 1/16 strength=50`. `<Space>.` opens the [adjust panel](keys.md#the-adjust-panel). Tab completes the names and the values on the command line. After `:adjust`, `.` does the adjusted command again.

| Command | Parameters, in the order of the positional form |
| --- | --- |
| `:quantize` | `grid` (a note value or beats), `strength` (0 to 100) |
| `:transpose` | `semitones` |
| `:clip.fade` | `in`, `out` (beats), `curve` (-1 to 1, both fades) |
| `:clip.fade.cursor` (`\fi` `\fo`) | `curve` (-1 to 1), `beats` |
| `:clip.crossfade` (`\fx`) | `curve` (-1 to 1), `beats` |

`:adjust` works only on the last change. After `u`, it says `adjust works on the last change`. After a change that has no parameters to adjust, it says `the last change (Delete) has nothing to adjust`. A change that you saved or named cannot change, so `:adjust` says so. Undo it and run the command again.

## Patterns

A pattern matches notes, clips or parts by their properties. All terms next to each other must match, `|` in a term gives alternatives, and `!` before a term gives "not".

| Term | Matches |
| --- | --- |
| `c4`, `c#4`, `bb3`, `60` | notes on that key |
| `c`, `f#` | notes on that key, in any octave |
| `vel>100`, `vel<=20`, `vel=64` | notes by velocity |
| `len<1/8`, `len>=2` | notes by length, as a note value or in beats |
| `beat=1`, `beat>=3` | notes by where they start in their bar: 1 is the downbeat, 2.5 is the "and" of 2 |
| `name:Verse`, `name=Verse` | clips whose name holds `Verse`, or is `Verse`. Case does not count. A term has no spaces. |
| `part:Bass` | things on parts whose name holds `Bass`, or the parts |
| `*` | everything: notes in the piano roll, clips in the arrange view |

The deepest field in the pattern gives what matches, so `c4` matches notes, `name:Verse` matches clips, and `part:Bass` alone matches parts. `name:Verse c4` matches the C4 notes of clips named Verse. A different character can delimit the pattern, as in Vim, for example `:%s#len<1/8#len=1/8#g`. An empty pattern is the last pattern.

## Replacements

A replacement sets fields of what matches, as the table below shows.

| Replacement | Sets |
| --- | --- |
| `d4` | the key. A key without an octave (`d`) keeps the octave of the note. |
| `+12`, `-3` | the pitch, in semitones |
| `vel=90`, `vel+10` | the velocity |
| `len*2`, `len=1/16` | the length |
| `name:Chorus` | the part of the name that the pattern found: `Verse 2` becomes `Chorus 2` |
| `name=Chorus` | the whole name |

A replacement can set several fields, for example `vel=90 len=1/8`. An empty replacement removes what matches, for example `:%s/vel<10//g`.

## Flags

| Flag | Effect |
| --- | --- |
| (none) | Only the first match in each bar changes, because a bar is the line of Ex. |
| `g` | Every match changes. `:set gdefault` reverses `g`. |
| `c` | Asks about each match in turn, lit in the view that shows it: `y` yes, `n` no, `a` this and all the others, `l` this and stop, `q` or `Esc` stop. The changes occur when the questions end, as one undo step. |
| `n` | Only counts the matches. |

## The preview

While you type, the line shows what it will do, in the same way as `inccommand` of Neovim.

- The range is shaded on the rulers, and its parts are marked in the headers.
- The matches are lit: clips in the arrange view, with the number of their notes that match.
- A replacement shows each note as it will be, as a ghost in the piano roll.
- The right end of the command line counts the matches ("12 notes match", "12 notes match, 4 change (g: all)"), or says what is wrong with the line.

Nothing changes until `Enter`, and `Esc` keeps everything as it was. `Tab` completes command names after a range, marks after `'`, part names after `t/`, and field names in a pattern.

The query language of [Structural queries](queries.md) is a different way to find things in the project.
