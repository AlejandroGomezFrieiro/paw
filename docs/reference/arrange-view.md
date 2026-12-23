# The arrange view

<!-- tags: arrange -->

The arrange view shows the parts as rows and the time as columns, and it is the first view you see when paw starts. The keys that it shares with the piano roll are in [Motions, operators and modes](grammar.md).

## What the view shows

- A rule between the part headers and the timeline.
- The ruler, with bar numbers and beat ticks. The playback loop shows as a bright band on the ruler and a shade over the lanes while looping is on. With looping off, the band stays on the ruler in dim colors (`RulerLoopOff`), so that you see the range that `gL` brings back.
- A thin amber playhead. Over the body of a clip or over a lane's curve, the playhead shades its column instead, so the notes, the waveform or the automation points under it stay in view. On the ruler it keeps off the bar numbers and the other labels: where a label is in its column, the label stays and takes the colors of the playhead. Where the playhead stands on the sign of a mark, the cap shows there in place of the sign, and the label stays next to it.
- The part headers. The chips of a header follow the kind of the part's head. A strip has `M` `S` `R` `I` (mute, solo, arm, monitor). A bus, a VCA and the row of a subproject have `M` `S`, because they have no lane that records. If there are enough rows, a header also shows the level and volume and the pan. A strip shows `in` before its level, a bus shows `bus` (`bus ←2` when two sends feed it), and a VCA shows `vca 3` for the three parts that it moves, with their names on the row under it. A folder shows `sum` and the chips `M` `S`, which act on its parts and show `m` or `s` when only some of them are on (see [Folders](routing.md#folders)). A header can also show the devices, the output (`→ Bus`), the sends (`↗ Reverb -9`) and the input. Only the header at the cursor shows the switches that are off, the volume `0.0`, the pan `C` and an `in` with no input. The other headers show a switch only when it's on, and a volume or pan only when it's moved. A long name uses the columns that this leaves free.
- `▸` before the name of a part with two or more clip lanes. `za` shows the lanes as rows under it (`▾`), and `za` again folds them.
- A letter before the name of a part of a kind that an extension defines.
- A muted clip has `⊘` before its name (`x` with `paw.opt.ascii`) and a faint body, as in `⊘ riff`.
- The master part, pinned at the bottom. Its header is like the others, with the levels of both sides in one row, and the timeline beside it shows its volume automation if it has any. `j` on the last part goes to the master, and `/master` finds it. A window too short for the master row doesn't show it, and there `j` stops on the last part. If a resize hides the master while the cursor is on it, the cursor goes to the last row. On the master, `+` `-` `grv` change its volume and `a` adds a device to it. It has no clips, and `dd` does not remove it.
- A line under the master while a part of the project is left out because paw could not read its files. It names the part, and `:checkhealth parts` tells why (see [A part that cannot be read](project-files.md#a-part-that-cannot-be-read)).

The parts share the rows of the window, and each part gets one to three rows, the most that let every part fit (`paw.opt.part_height`). `z+` and `z-` make the parts of the window taller or shorter, and `z=` fits them to the window again (see [Vertical zoom](#vertical-zoom)). The headers are 26, 22, 18 or 12 columns wide, depending on the width of the screen (`paw.opt.header_width`). The part column and the bar numbers of the ruler are described in [The part column](#the-part-column) and [Relative bars](#relative-bars).

A clip has a name row and a darker body that shows its notes or waveform in the color of its part. Each column of the body shows the notes or the sound of its own stretch of time, from the first column on, so a note on the first beat of a clip fills the first column. A thin line at the left end of the name row marks where the clip starts. The clip under the cursor shows in the full color, and the part of the cursor has a brighter header and a tinted lane.

## Keys

| Keys | Effect |
| --- | --- |
| `x` | Deletes the clip. |
| `D` `C` `Y` | Deletes, changes, copies to the end of the part. |
| `o` `O` | Adds a part below or above. A new part is in a group when it sits among the members of the group, and then it plays into the group. Below the row of an open group, it goes first into that group. Below the last member of a group, it goes after the group, outside it. A part template (`:template.insert`, `<localleader>Ti`) follows the same rule. |
| `grn` | Renames the part. |
| `Alt-j` `Alt-k` | Moves the part, or the selected parts, down or up. A count gives the places: `3 Alt-j`. |
| `:part.new` | Adds a part of a kind chosen from a list (a vocal part, a drum part: kinds that extensions define). |
| `:part.add vocal` | Adds a part of the named kind. |
| `M` `s` `r` | Mutes, solos, arms the part. `r` arms each lane of the part that records, and a part with no such lane gets a MIDI lane named Notes. On a clip lane row, the keys act on the lane, as [Clip lanes as rows](#clip-lanes-as-rows) gives. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | Changes the main value of what is under the cursor. On a MIDI clip, it moves the notes a semitone, so `12Ctrl-x` moves them down an octave. On an audio clip, it changes the gain a dB. Where no clip is, it changes the volume of the part a dB. A count first gives the steps. |
| `}` `{` | On a MIDI clip, makes its notes louder or softer by 10. Where no clip is, changes the pan of the part. An audio clip has no second value. |
| `grv` `grp` | Types the volume (dB) or the pan (`L30`, `R25`, `C`, -100 to 100). |
| `grt` | Types the tempo. |
| `I` | Selects the next input (audio, MIDI port and channel). |
| `Alt-i` | Monitors the input. |
| `R` | Records from the cursor, or stops the recording. While the song plays, the recording starts at the playhead. |
| `&` `S` `J` `~` | Repeats, splits, joins, mutes the clip. `J` joins the clip with the MIDI clips over it (a take over it), or else with the next clip. A count before `&` gives the copies: `4&`. |
| `grc` | Renames the clip. |
| `H` `L` | Moves the clip. |
| `Alt-h` `Alt-l` | Shortens and lengthens the clip. |
| `vic` `Ctrl-a` | Transposes the clip, as `Ctrl-a` on the clip does. On a selection, `Ctrl-a` `Ctrl-x` `+` `-` move only the notes that start in the selection, so `vib12Ctrl-a` moves one bar up an octave and leaves the rest of the clip. A count gives the semitones. The message says how many notes moved, how far and in which clips, for example `moved 4 notes up 12 semitones in Keys`. |
| `gw` `gW` | Puts a warp marker on the audio clip at the cursor. Removes the warp marker nearest to the cursor. |
| `<Space>cl` | Puts a linked copy after the MIDI clip, as `&` puts a plain copy. See [Linked clips](#linked-clips). |
| `<Space>cu` | Takes the clip out of its link, so that it is a plain copy again. |
| `<Space>cf`, `\ff` | Types the fade in and fade out of the audio clip, in beats (`1 2`, or one length for both). |
| `\fi` `\fo` | Fades the audio clip in from its start to the cursor. Fades it out from the cursor to its end. A count gives the beats: `2\fo`. `<Space>.` then changes the [curve of the fade](media.md#fades) with `+` and `-`. |
| `\Ti` `\Ts` `\Tr` | Makes a copy of a template at the cursor part, saves the part as a template, saves its devices as a rack. See [Templates](templates.md). |
| `\Tl` `\Tu` `\Tp` | Adds a linked rack from a template to the cursor part, makes the linked rack of the cursor part a plain copy, takes the template of a linked rack again. See [Linked templates](templates.md#linked-templates). |
| `\r` | Changes the ripple mode: off, `parts`, `all`. See [Registers](grammar.md#registers). |
| `\fx` | Crossfades the audio clip into the next clip, over a grid step. A count gives the beats. The fades have the curve -1, which keeps the power, and `<Space>.` then changes it with `+` and `-`. |
| `grC` | Chooses the color of the part from the colors of the theme. |
| `Enter` | Edits the clip at the time of the cursor: the notes of a MIDI clip in the piano roll, and the sound of an audio clip in the [audio clip view](audio-clip-view.md). `zw` comes back, with the cursor at the time of the editor. |
| `i` | Starts insert mode. Then `m` inserts a MIDI clip at the cursor, `a` an automation point, `r` a region, `'` a mark, `f` a file. `Enter` opens what you inserted. `i` `Enter` enters notes at the cursor. See [Insert mode](insert-mode.md). |
| `K` | Describes what is under the cursor in a float under the cursor, at most 72 columns wide and half the window high. The next key closes the float and does what it always does. `K` again moves the keys into the float, where `j` and `k` scroll and `q` or `Esc` close it. `:info` shows all of it in a page. A kind of part also says what it is. Off a clip, in the column of a mark, it shows each field of the mark (see [Marks and regions](marks.md)). |
| `a` | Adds a device. The list shows instruments first on a part with no instrument, else effects first. |
| `ge` | Shows the window of the plugin. |
| `<Space>dd` `<Space>mm` `<Space>vp` `<Space>vs` | Shows the devices view, the mixer, the piano roll, the session view (with the clip launcher extension). |
| `A` | Adds a volume automation point at the cursor. |
| `<Space>at` `<Space>ax` | Turns the lane off or on (read or bypass). Clears the lane. |
| `<Space>al` | Chooses what to automate (volume, pan, a device parameter), and shows its lane. |
| `<Space>aa` `<Space>aA` | Shows or hides the lanes of the part as rows. Shows the lanes of every part. |
| `<Space>am` | Sets the automation mode of the part: read, touch, latch, write, off, in turn. |
| `<Space><Space>` | Plays from the cursor, or stops. The cursor does not move, and the playhead stays where the song stopped. A playhead that you put with `gs`, `gp` or the ruler is where play starts, until the cursor moves or you open another project. `paw.opt.play_from = "playhead"` plays from the playhead. |
| `gs` `gp` | Moves the playhead to the start, to the cursor. |
| `gL` `gm` | Turns the playback loop on or off, and keeps its range. Turns the metronome on or off. |
| `gl` | Sets the playback loop to the selection or to what the motion covers, and turns looping on. The message says the bars, for example `loop: bars 5 to 8, on`. |
| `Shift-Enter` | Plays from the playhead. With `play_from = "playhead"`, it plays from the cursor. |
| `gM` | Counts a bar in before a recording, or not. |
| `gI` | Turns punch recording on or off. On a selection, punches over it. |
| `:preroll 2` | Plays two bars (`3s`: seconds) before the punch in, when you record from a stop. |
| `:click level=-6` | Sets the level, the accent (`accent=off`) and the output (`output=3`) of the metronome. |
| `zt` | Shows or hides the take lanes of the part. `za` on a clip with takes that is in no fold or region does the same. |
| `zT` | Shows or hides the tempo lane under the ruler. |
| `:tempo.move 9` | Moves the tempo change at the cursor, or the one change in its bar, to bar 9. |
| `]t` `[t` | Selects the next or the previous take of the clip. In visual mode, of each selected clip with takes. |
| `zi` `zo` | Zooms in and out. |
| `z+` `z-` `z=` | Taller rows, shorter rows, rows that fit the window again. See [Vertical zoom](#vertical-zoom). |
| `zs` `zz` `ze` | Puts the cursor at the left, in the middle or at the right of the timeline. |
| `zh` `zl` | Scrolls a bar left or right. |
| `z[` `z]` | Makes the grid finer or coarser. On the `auto` grid, they make the cells narrower or wider (see [The grid that follows the zoom](grammar.md#the-grid-that-follows-the-zoom)). |
| `zn{motion}` `znn` `zw` `zW` `]z` `[z` | Enter a scope in this window (`znag` the group, `znar` the region, `znn` the innermost at the cursor). Go up one level, up to the song. Go to the scope beside. See [Scopes](narrowing.md). |
| `<Space>tv` | Makes a VCA over the selected parts. |
| `<Space>ta` | Puts the selected parts under a VCA. |
| `<Space>tr` | Removes the selected parts from their VCAs. |
| `<Space>tx` | Removes the VCA at the cursor. |
| `<Space>tl` | Links the faders of a group. |
| `Tab`, `Ctrl-w w` | Goes to the next window. |
| `Ctrl-w <` `Ctrl-w >` | With the arrange view the only window: narrower or wider part headers. |
| `ZZ` `ZQ` | Saves and closes the window. Closes it without a check for unsaved work. In the last window, both quit. |

For the keys of windows, see [Windows, buffers and tabs](windows.md).

## Vertical zoom

`z+` makes the rows of the arrange view a row taller, `z-` makes them a row shorter, and `z=` gives them the height of `paw.opt.part_height` again, which is "auto" and fits the parts to the window unless your configuration sets a number. The terminals herdr and ghostty keep `Ctrl-=`, `Ctrl--` and `Ctrl-0` for their own font zoom, so these keys are the keys of the graphical window, where they do the same as `z+`, `z-` and `z=`.

| Keys | Effect |
| --- | --- |
| `z+` | Makes every part a row taller, up to 12 rows. On a selection of parts (`Vj`), or with a count (`3z+`), only those parts. With the cursor on an automation lane, the lanes get a row more, up to 8. |
| `z-` | Makes the rows shorter: a part down to 1 row, a lane down to 2. |
| `z=` | Gives every part the height of the option again, and the lanes 2 rows. On a selection or with a count, those parts get the height of the others. |
| `Alt` and the wheel | The same as `z+` and `z-`. `Ctrl` and the wheel over the part headers does the same, and over the timeline it zooms in time. |

The message line says what changed, for example `part height 5`. The zoom belongs to the window, as its folds do. A split starts with the zoom of the window that it comes from, a change of zoom is not an undo step, and the project keeps the zoom of each window in its `screen.json`. The piano roll has its own vertical zoom (see [The piano roll](piano-roll.md#vertical-zoom)).

## The part column

In paw a part works like a line of text, so `5j` goes down five parts, `5G` goes to part 5, and `dd` deletes a part. For this reason the left edge of the part headers has a column that corresponds to the number column and the `statuscolumn` of Neovim. The numbers are not part of the header width (`paw.opt.header_width`), so the timeline is narrower by their width. The signs and the tree of groups come and go with the project, so they take their columns from the part headers, and the timeline starts in the same column with and without groups. In a narrow window, where the headers are 12 columns wide, they take their columns from the timeline. The column has three parts, from the left:

- `number`: the number of each part. With `:set relativenumber`
  (`:set rnu`), each part shows how many `j` or `k` go to it. The part
  of the cursor shows its own number, or `0` when `:set nonumber`. The
  master has no number.
- `signs`: one character for each part that has one. The diagnostics of language servers show here, and the sign gives the worst diagnostic of the part, its devices and its clips.
- `fold`: the groups as a tree. An open group has `▾` on its row and a line down its members, with `╰` on its last member. A folded group has `▸`, and its name tells how many parts it holds (`Strings +3`). Each level of groups inside groups takes one more column. A fold of parts (`zf`) has `▸` on its row too. A click on `▾` or `▸` folds or opens the group or the fold, like `za`.

```text
 2   ▌ Drums
 1 ▾ ▌ Strings
 3 │ █ Violins
 1 │▾▌ Low
 2 ││▌ Cellos
 3 ╰╰▌ Violas
 4   ▌ Bass
```

The numbers count the way the motions count. A folded group is one row, like a fold in Neovim, so `4j` goes to the part that shows `4`. The automation lanes of a part can show as rows (`<Space>aa`), and in normal mode `j` and `k` then go onto the lane rows, which have relative numbers too. In visual mode and after an operator, only parts count.

| Option | Default | Effect |
| --- | --- | --- |
| `paw.opt.number` (`nu`) | `true` | Shows the number of each part. |
| `paw.opt.relativenumber` (`rnu`) | `false` | Shows how many `j` or `k` go to each part. |
| `paw.opt.partcolumn` | `number,signs,fold` | The components of the column that show. An extension that adds a component puts its name here. |

An extension adds its own components and signs with `paw.partcolumn`, which [The part column and the bar labels](partcolumn.md) describes. The highlight groups are `PartNr`, `PartNrCursor`, `PartFold`, `PartSign`,
`PartColumn` and `PartColumnCursor`.

## Relative bars

`:set relativebar` (`:set rbar`) shows on the ruler how many `W` or `B` go to each bar, in the same way that `relativenumber` does for parts. The bar of the cursor keeps its own number, in the accent color, so `4W` goes to the bar that shows `4`, and `4B` goes to the bar behind it that shows `4`. From inside a bar, the first `B` goes to the start of that bar, so the bars behind it count from 2. `17|` and `:17` still go to bar 17.

The option is separate from `relativenumber`, because commands such as `17|` and `:tempo 96 at 17` take the number of a bar. So you can keep the bar numbers on the ruler while you count parts.

| Option | Default | Effect |
| --- | --- | --- |
| `paw.opt.relativebar` (`rbar`) | `false` | Shows how many `W` or `B` go to each bar. |
| `paw.opt.rulerrows` | `bars,beats,regions,tempo` | The rows of the ruler that show, from the top. An extension that adds a row puts its name here. See [The ruler](ruler.md). |

The highlight groups are `RulerBarCursor` and `RulerBarRelative`.

## Audio waveforms

An audio clip draws its sound under its name. Each cell column shows the lowest to the highest sample of its part of the clip, around the middle of the rows, with eighth blocks. A block that grows from the top shows in reverse video, and a clip of three rows has about twenty levels in each direction.

- The scale is linear: a kick shows higher than a hat. `paw.opt.wave_scale = "db"` also shows quiet sound, but the hits are less clear.
- A column that reaches full scale after the gain of the clip shows in red.
- `zi` and `zo` draw the waveform again from the peaks that the kernel keeps, not from the file.

Waveforms are cells, also in a terminal that shows pictures. A terminal that shows images also gets a waveform in pixels, which [Pictures in the terminal](pictures.md) describes.

## Automation lanes as rows

`<Space>aa` shows the automation lanes of a part as rows under it, two rows for each lane, and `<Space>aa` again hides them. (`za`, `zM` and `zR` fold groups and parts, not lanes.) `<Space>al` chooses a lane to make or show, which can be the volume, the pan, or a parameter of a device of the part.

A lane header gives what the lane moves, its value at the cursor, and if the lane is read or bypassed. The curve and its points (`◆`) show along the timeline, and `j` and `k` go onto lane rows in the same way as onto parts.

When the lanes are closed, the part of the cursor draws its volume curve in the empty parts of its row, and not over clips. It draws the curve in sextants (`paw.opt.curve_glyphs`). If your terminal font has no sextants, `:checkhealth terminal` shows it, and `:set curve_glyphs=braille` draws the curves in braille dots. The other parts show an `A` in their header and draw no curve, so that the notes stay clear.

| Keys | On a lane row |
| --- | --- |
| `h` `l` and the other motions | Move in time. |
| `w` `b` | Go to the next and the previous point. |
| `A` | Adds a point at the cursor, at the value of the curve. |
| `+` `-` | Raise and lower the point under the cursor: a dB, 5% of pan, or 1/100 of the range of a parameter. `Ctrl-a` `Ctrl-x` by the count. |
| `c` | Types the value of the point. |
| `x` | Removes the point. |
| `gc`, `<Space>at` | Bypasses the lane. |
| `<Space>ax` | Clears the lane. |
| `dd` | Deletes the lane. The part and its clips stay. With a count, `dd` deletes whole parts, as on a part. |
| `>` `<` | Move points in time, with a motion or on a selection. |
| `gC`, `Enter` | Opens the curve of the lane in the [curve editor](curve-editor.md). |

In a selection (`v`) on a lane row, `x` and `d` remove the points in it.
`H` `L` move them a grid step, and they keep their distance from the grid. `+` `-` raise or lower them.
`v` then `m` on a point makes a set of that point, and `m` on other points adds them. The keys of the selection act on each point of the set in one undo step, so the points between them stay as they are.

`<` and `>` move all the points of the set together and the set goes with them. A point of the set that lands on a point outside the set takes its place.

## Clip lanes as rows

A part keeps its clips on clip lanes, for example a MIDI lane named Notes and an audio lane named Audio. When a part has two or more clip lanes, `za` on the part shows them as rows under it, one row for each lane, and `za` on the part or on a lane row folds them again. `<Space>aa` shows them too, before the automation lanes. The header of a clip lane row gives `↳`, the kind of the lane (`♩` for MIDI, `∿` for audio) and its name, then its input when there is room (`all` for every MIDI port, `in 1` for audio input 1), and the switches `M` and `R`. `M` is lit when the lane is muted, and `R` when it is armed. A lane whose part has no strip feeds nothing and is silent: it shows `∅` in place of `M`, and `K` on its row says so.

Each lane of an audio or MIDI clip records. An armed audio lane records a take of its own when you press `R`, so two armed audio lanes of one part record two takes at the same beat. An armed audio lane with no input records nothing, and paw says which lane has no input.

A part plays the input of one audio lane and one MIDI lane at a time. It plays the first armed or monitored audio lane with an input, and the first armed MIDI lane. The other armed audio lanes still record, but you don't hear their inputs. The other armed MIDI lanes record nothing. When you arm such a lane, and when you press `R`, the message names the lane that the part plays.

To hear two audio lanes of one part at the same time, give the second lane a strip of its own with `:lane.strip` on its row. A lane strip plays the clips and the input of its lane, and it plays into the strip of its part, so the fader of the part still sets the level of both. The mixer shows a lane strip as a column after its part, and the graph view and the text of the part graph show it as `#l1`. Only an audio lane takes a strip of its own, and a part with lane strips does not become a VCA. `:lane.strip off` plays the lane into the strip of its part again.

| Keys | On a clip lane row |
| --- | --- |
| `M` | Mutes the lane. A muted lane plays nothing. |
| `r` | Arms the lane. |
| `I` | Chooses the input of the lane from a list: audio channels for an audio lane, a MIDI port for a MIDI lane. `:part.input 1/2` sets it. |
| `Alt-i` | Monitors the input of the lane. |
| `<Space>tS` | Gives the lane a strip of its own, or takes it away. `:lane.strip` gives it, and `:lane.strip off` takes it away. |
| `s` | Solos the part and mutes the other lanes of the part, so that you hear only this lane. `s` again unmutes the other lanes and takes the solo off the part. If the part was soloed before, it stays soloed, also after `u` or after you save and open the project again. |

Each key is one undo step and says what it did, for example `armed Bass/Audio (input 1)`.

## The tempo lane

`zT` (or `:tempo.lane`) puts two rows under the ruler, and they show the tempo map as a curve. The curve is level where a tempo holds and slopes where it ramps (`↗`), and `◆` marks a change that holds. The header gives the tempo at the cursor. Inside a subproject with a tempo of its own, the lane shows that tempo, and a change that you make on the lane goes into that tempo. Inside a subproject that follows the song's tempo, a change goes into the song's tempo at the same place in the song.

| Command | Effect |
| --- | --- |
| `:tempo 96 at 17` | Adds a tempo change at bar 17. `here` in place of `at 17` adds it at the cursor. |
| `:tempo.ramp` | Makes the change before the cursor ramp to the next change. |
| `:tempo.move 9` | Moves the change at the cursor, or the one change in its bar, to bar 9. |
| `:tempo.remove` | Removes the change at the cursor, or the one change in its bar. |

Each command is one undo step. You can also draw on the lane with the mouse, as [The mouse](mouse.md) describes.

## Linked clips

The clips of a link share their notes and their controller moves, so an edit of the notes of one clip changes every clip of the link, as one undo step. Each clip keeps its own start, length, loop and mute.

- `<Space>cl` (`:clip.link`) puts a linked copy after the clip under the cursor, and moves the cursor to it. A clip that has no link yet starts one with the name of the clip, for example `riff`. The message says the link and its number of clips.
- `<Space>cu` (`:clip.unlink`) takes the clip under the cursor out of its link. The clip keeps its notes, and later edits of it change only that clip.
- `&`, `y` and `p` make plain copies, also of a linked clip.
- `S` on a linked clip takes it out of its link, then splits it, so the other clips of the link keep their notes.
- The arrange view shows `≡` after the name of a linked clip (`=` with `paw.opt.ascii`), as in `riff ≡`.
- A MIDI clip with controller moves shows a small curve on its name row, after its name. The curve is the controller that moves most often, one eighth block for each column, and it starts at its first move. So a linked copy shows the same curve as the clip that it shares the moves with.
- `K` on a linked clip says the link and its number of clips, for example `linked: riff, 3 clips`.
- The notes of a link are in one file of the project folder, `linked/notes/riff.midi2`. See [Project files](project-files.md#the-project-folder).

### Modifiers of a clip

A MIDI clip has a list of modifiers that change what it plays without a change of its notes. The list is the stack of the clip, and paw runs its entries from the first to the last, each on what the entry before it gives. Each clip of a link has its own stack, so one copy of a riff can play it a third higher while all the copies keep one set of notes. paw has the kinds of modifier in the table below, and an extension can add more.

Each kind has values with a name. The first value in the table is the main value, which `:clip.stack add quantize 0.5` sets when you give one bare value. A value that you leave out has its default, which is in parentheses.

| Kind | Values | Effect |
| --- | --- | --- |
| `transpose` | `semitones` (0), a whole number from -127 to 127 | Moves each note. A note that it takes below 0 or above 127 doesn't play. |
| `velocity` | `add` (0) from -127 to 127, `scale` (100) in percent from 0 to 400, `curve` (0) from -100 to 100, `fixed` (0) from 0 to 127 | With `fixed` above 0, each note has that velocity. Else the velocity goes through the curve, then the scale, and then `add` is added. A curve above 0 makes the soft notes louder. The velocity stays in 1 to 127. |
| `quantize` | `strength` (1) from 0 to 1, `grid` (0.25) in beats, `swing` (0) from 0 to 1, `lengths` (false) | Moves each start toward the grid, as `:quantize` does. `swing` makes every second line of the grid later by that part of a step, and `lengths` puts the lengths on the grid too. |
| `length` | `factor` (1) from 0.01 to 16, `legato` (false) | Multiplies each length. With `legato`, each note is first held until the next note starts. |
| `humanize` | `time` (0.02) in beats, `velocity` (8), `length` (0) as a part of the length, `seed` (1) | Moves each start, velocity and length by a random amount up to the value, either way. The same seed gives the same notes each time. |
| `range` | `low` (0), `high` (127), `mode` (`fold`) | Keeps the notes from `low` to `high`. `fold` moves the other notes by octaves into the range, and `drop` doesn't play them. |
| `delay` | `beats` (0) from -16 to 16 | Moves the notes and the controller moves later, or earlier below 0. |
| `chance` | `percent` (100), `seed` (1) | Plays each note with that chance. The same seed plays the same notes each time. |
| `arpeggiate` | `step` (0.25) in beats, `mode` (`up`), `gate` (1), `together` (1/16) in beats | Plays each chord as a broken chord, a note each step while the chord lasts, each note `gate` of a step long. `mode` is `up`, `down`, `updown` or `played`. A chord is the notes that start within `together` of its first note, and a note alone stays as it is. |

A value outside its range, or a name that the kind doesn't have, is refused with a message that says what the kind takes.

- An entry that is off changes nothing, and it stays in the stack.
- An entry of a kind of an extension runs a moment after you change the stack. Until then, the clip plays its notes as they are.
- An entry of a kind that no loaded extension defines lets the notes through as they are, and paw says so in a message. It plays again when you load the extension.
- `:export` plays these entries unchanged too, and says how many: `the render plays 1 modifier unchanged: it has not run yet`.

The commands work on the clip under the cursor, and each one is one undo step that says what it did:

| Command | Effect |
| --- | --- |
| `:clip.override transpose=3 velocity=-10` | Sets the first `transpose` and the first `velocity` entry of the stack. A kind that the stack doesn't have yet goes at the top, and a value of 0 removes its entry. You can give one of the two alone. |
| `:clip.override clear` | Removes the `transpose` and `velocity` entries that `:clip.override` sets. |
| `:clip.stack` | Says the stack, with the number of each entry, as `1 transpose +3, 2 velocity -10`. |
| `:clip.stack add transpose 3` | Adds an entry at the end of the stack. A kind with no main value takes its values as `name=value`. |
| `:clip.stack set 2 -20` | Changes the values of entry 2, as `add` does. |
| `:clip.stack off 2`, `:clip.stack on 2` | Turns entry 2 off or on again. |
| `:clip.stack move 2 1` | Moves entry 2 to place 1. |
| `:clip.stack rm 2` | Removes entry 2. |
| `:clip.render 2` | Puts the result of the first two entries into the notes of the clip, and removes the two entries. `:clip.render` alone does it for all of them. |
| `:clip.render!` | Takes a linked clip out of its link first, then renders it. |

`:clip.render` takes the entries from the top of the stack. It refuses a range that doesn't start at 1, and the message asks you to move the entry to the top with `:clip.stack move`. It also refuses a linked clip, because the notes of a link are shared, an entry of a kind that can't run, and an entry of an extension that hasn't run yet.

- The modifiers change what plays: the sound, `:export` to a sound file or a MIDI file, the export to REAPER and to DAWproject, the chord names, and the documents that a language server gets. Each of them reads what the clip plays through its stack and then the stack of its lane. `:export song.mid notes=source` writes the notes as they are kept. The piano roll edits the notes through the `transpose` entries and the `velocity` entries that only `add` at the top of the stack, and shows what the rest plays behind them (see [What a modifier stack plays](piano-roll.md#what-a-modifier-stack-plays)). An entry that is off doesn't end that top part. The score, `:select` and the queries read the notes as they are kept.
- A language server can't fix a clip whose stack changes its notes, because its fix is about the notes that play. The message asks you to render the stack first (`<Space>cA`) or to change the notes yourself.
- The label of the clip shows the entries that are on after its name, as in `riff ≡ +3 v-10 q16`. A kind of an extension shows the words that the extension gives, or `?` when no loaded extension defines it, and more than three entries show as `ƒ4`. `K` says them, for example `plays with transpose +3, quantize 1/16 swing 20%`.
- The piano roll shows the notes of the clip at the pitches they play. See [The piano roll](piano-roll.md#what-the-view-shows).
- `&`, `y`, `p` and `S` keep the stack in the copy and in each half. `J` keeps the sound of the joined clips, because it moves the notes of a clip with another stack than the first clip by the difference. It refuses a clip whose stack has a kind of an extension, and the message asks you to render that clip first.
- The stack is in the entry of the clip in the `take.json` of its lane, as `"modifiers": [{ "kind": "transpose", "params": { "semitones": 3 } }]`. See [Project files](project-files.md#the-project-folder).

### The stack panel

`<Space>cs` shows the stack panel at the right side of the screen and gives it the keys, and `<Space>cs` again hides it. The panel shows the stack of the MIDI clip under the cursor, or of the clip in the piano roll. On the row of a MIDI lane, which `za` shows on a part with two or more clip lanes, it shows the stack of the lane. On a part with one MIDI lane, the part row off a clip stands for the lane, so there the panel shows the stack of that lane. When the keys are in another window, the panel follows the cursor, and `\p` pins it to its stack.

Each entry has a heading row with its number, its words and `on`, `off` or `?`. A `?` means that no loaded extension defines the kind. Under the heading, each value of the entry has a row with its name, a bar for a number with a range, and the value as the recipe writes it, for example `1/16` or `60%`. The last row is `+ add a modifier`.

Each key that changes the stack is one undo step, and the message says what it did, for example `riff: quantize strength 61%`.

| Key | Effect |
| --- | --- |
| `j` `k`, `gg` `G` | Next and previous row, first and last row. |
| `w` `b` `e` | Next entry, the heading of this entry or the entry before, the last value of this entry. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | Raise or lower the value of the row by a step for each of the count. On a heading, the main value of the entry. |
| `}` `{` | Raise or lower the second value of the entry, for example the grid of `quantize`. |
| `c` | Type the value of the row, in the words of the recipe, as `1/8t` or `75%`. |
| `x` | Remove the entry. On a value, put it back at its default. |
| `a` | Add a modifier after the entry: choose its kind from a list. `Enter` on `+ add a modifier` adds one at the end. |
| `gcc` `~`, `gc{motion}` | Turn the entry off, or on again. |
| `Alt-j` `Alt-k` | Move the entry down or up, so that it runs later or earlier. |
| `dd` `yy` `p` `P` | Cut and copy entries, and put them after or before the entry. |
| `K` | Describe the entry and its values. |
| `\a` | Render the entries from the top down to this one into the notes of the clip, as `:clip.render 2` does. |
| `\p` | Pin the panel to its stack, or follow the cursor again. |

`<Space>ca` adds a modifier to the clip or the lane at the cursor without the panel. `<Space>cA` renders all the modifiers of the clip into its notes, as `:clip.render` does.

### The stack of a lane

A MIDI lane has a stack of its own, and each clip of the lane plays the result of its own stack and then of the stack of the lane. So `velocity scale=80%` on the lane makes each clip of the lane softer, and each clip keeps its own entries. The stack panel and `:clip.recipe` change it on a lane row, as they change the stack of a clip. A lane of audio has no stack. The header of the lane row shows the entries that are on after `≡`, as `↳ ♩ Notes ≡ v-10`.

A stack of a lane doesn't render, because the notes are in its clips: render the stack of each clip instead. The label of a clip and `K` show only the stack of the clip. The stack of the lane is in the `lane.json` of the lane, as `"modifiers"`. See [Project files](project-files.md#the-project-folder).

### The recipe of a stack

`:clip.recipe` opens the stack of the clip or the lane at the cursor as text, in a buffer such as `paw://clip/12/recipe`. Each line is one entry, from the top of the stack, in the words of the [chain language](chain-language.md):

```
transpose semitones=3
quantize strength=60% grid=1/16 lengths=on
off humanize time=0.02 seed=7 scope=8,12
```

- `off` before the kind turns the entry off.
- A value is a number, a number with `%` or `ms`, a note value such as `1/16`, `1/8.` (dotted) or `1/8t` (triplet), `on` or `off`, or a word.
- `scope=8,12` makes the entry change only the beats 8 to 12 of the clip.
- A line that starts with `--` is a comment, and a blank line is nothing.

`:w` gives the whole stack to the clip or the lane as one undo step, and the message says how many entries it has. A text with a line that doesn't read changes nothing. The quickfix list then has each such line and why, for example ``grid: `fast` is not a number``.

## Take lanes

`zt` shows the takes of a part as lanes under its clips. Each lane is as tall as an automation lane that shows as a row: the name of the take on its first row, and the waveform or the notes of the take under it, at the same time as the clip. With the mouse you can do three things:

- A drag across lane k marks the cells from the press to the release. At the release, take k plays over that time. The clips are cut at its ends on the grid (Shift: off the grid). The pieces that then play the same take are joined. It is one undo step.
- A click without a drag (shorter than a grid step) gives the piece under it take k.
- A click on the label of a lane (`↳ take 2`) makes that take play everywhere the part has it.

The head of a lane shows its take on the first row (`↳ take 2`, and `▶ take 2` when the piece under the cursor plays it). On the second row, it shows how many of the pieces that have the take play it, for example `1 of 3 pieces`.

The release can be anywhere on the screen, because a drag belongs to the view where it started.

With the keys, `j` and `k` go onto the take lanes as onto other rows. On a lane, `}` `{` change the take that plays in the piece under the cursor, and `\c` plays the take of the lane over the selection, or in the piece under the cursor with no selection. `za` on a lane hides the lanes. See [Takes](takes.md#take-lanes).
