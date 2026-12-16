# The mixer

<!-- tags: mixer -->

The mixer shows a column for each part, and `<Space>mm` opens it. A column is the head of the part: a strip, a bus or a VCA. The columns form a grid, where `h` and `l` go from column to column and `j` and `k` go along the rows of a column, from the top to the bottom. The rows of a strip are its devices (inserts), its sends, the fader, the pan, mute, solo, arm and the input monitor. A bus has mute and solo and no arm or monitor, and a VCA has only its fader, mute and solo.

## What the view shows

- The title counts the heads: `6 strips, 2 buses, 1 VCA`. At the right it names the part and the row under the cursor, and the row's value: `Kick volume 0.0`.
- The columns are the heads of the mix in the [graph view](graph-view.md): the strips, buses, VCAs and the master. They come in the order of the rows of the arrange view. A group is a bus over its parts, and a bracket over the columns names it (`╭─Drums────╮`). A folded group shows only its bus, with `▸` before the name, and `h` and `l` go past its parts. `za` on the column of the bus folds the group or opens it, as in the arrange view.
- A folder (`:group.sum`, see [Routing](routing.md#folders)) has a column that is only a header: the name, `sum`, the switches `M` and `S`, and the bracket over its parts. `M` and `s` there mute and solo the parts of the folder, and a switch is in lower case when only some of them are on. The column has no fader, meter or pan, and `j` and `k` find no rows in it. `+`, `-`, `[` and `]` there say that a folder has no fader or pan and name `:group.bus`.
- A row under the name says what the column is and what it holds: `bus` on a bus, `⧉` on the row of a subproject, then the number of devices, `↗1` for a send to one part, `←2` for a bus that two sends feed, and `F` for a frozen part: `bus 1 ←2`.
- `›` after the last column says that more columns are to the right. The columns move with the cursor.
- A strip has a name plate, meters with the peak held, a fader with 0 dB marked, the pan and the chips. If there is room, it also shows its first devices and sends.
- The row under the cursor has a mark on the left edge of the strip (a switch is lit) and a color of its own across the strip, and the title bar shows its name and value at the right.
- The scale to the left of the first strip is the scale of the fader for every strip, from `+6` to `-48`, and the fader uses most of its travel for the top twenty decibels.
- The meters next to the fader follow the scale on the left, so a level stands at the mark of its decibels, for example a peak of -6 dB reaches the mark `-6`. The highest recent peak shows in numbers under them, and nothing shows there until a level of -60 dB or more has come.
- The meters show the peak by default. `:set strip_meter=rms` makes them show the RMS level over the last 300 ms, and `:set strip_meter=lufs` the momentary loudness, so a quiet pad and loud drums show how loud each sounds. The held peak and its numbers still show the peak in each mode ([`paw.opt.strip_meter`](options.md)).
- The top row of the meters is the clip light, which goes red when a peak reaches full scale and stays red until you click it (or the peak) or until the transport starts again.
- If there is room, the row under the name of a strip gives the part that it plays into (`→ Master`, `→ Drum bus`). A click there, or `:part.output`, chooses it. Four rows name its first devices, and the last row counts the others (`+2 more`). With less room, one row counts the devices and the sends.
- The Master strip comes last, after a heavier rule, and the cursor goes to it with `$` or `l`. Its rows are its devices, the fader and the pan, and `a` adds a device to it, e.g., a limiter.
- A clip lane with a strip of its own (`:lane.strip` in [the arrange view](arrange-view.md#clip-lanes-as-rows)) has a column after the column of its part. The column shows the name of the lane on a plate in the color of the part, the part that it plays into, the meters, the fader, the pan, and mute and solo. The cursor goes onto it with `h` and `l`. On it, `+` `-` and `Ctrl-a` `Ctrl-x` change its fader, `[` `]` its pan, and `M` and `s` mute and solo it. The mouse drags its fader and its pan and clicks its switches, as on the column of a part. Each change is one undo step, and paw says what changed, for example `Drums/Room: volume -2.0 dB`. A lane strip has no inserts, no sends and no curves. The text of the part graph (`\t` in the [graph view](graph-view.md)) also changes its gain, pan, mute and solo.
- VCAs have a part of their own after the other columns, after a thin rule with the word `VCA` on top. A VCA column names the parts that it moves, and it has no pan. The arrange view makes VCAs (`<Space>tv` and the other keys of [the arrange view](arrange-view.md)). See [Export](export.md).

## Keys

| Keys | Effect |
| --- | --- |
| `h` `l` | Go to the previous and the next strip. A lane strip is a strip after the strip of its part. `l` on the last part goes to the Master strip. |
| `0` `$`, `5\|` | Go to the first strip, the Master strip, the fifth strip. In a selection, `$` goes to the last part. |
| `/master` | Goes to the Master strip. `/` finds a strip by its name. |
| `j` `k` | Go along the rows of the strip. |
| `gg` `G` | Go to the top and the bottom row. |
| `w` `b` | Go to the next and the previous kind of row. |
| `+` `-` | Change the row: a dB on the fader or a send, a tenth of pan, a switch on or off, an insert on or bypassed. `6 Ctrl-x` is six dB down. The fader goes from -60 to +6 dB. A level above +6 dB (typed with `grv`, up to +24 dB) goes down one dB at a time. |
| `}` `{` | Pan the strip, from any row. A VCA has no pan, and paw says so. |
| `Enter` | Types the value of the row. On a switch, switches it. On an insert, shows its window. |
| `x` | Clears the row: 0 dB, the center, off. A send or an insert goes away. |
| `gC` | Opens the curve of the fader or the pan in the [curve editor](curve-editor.md). |
| `K` | Describes the row, then the part: its head, what feeds it, where it goes, its VCAs, its lanes and its sends. On a lane strip, it describes the row and the strip, for example `Room, a strip of the lane Room of Drums, plays into Drums`. |
| `za` | On the column of a group's bus, folds the group or opens it. |
| `M` `s` `r` `Alt-i` | Mute, solo, arm, monitor the part. On a lane strip, `M` and `s` mute and solo the strip. |
| `dj` | Clears the fader and the pan. |
| `yj`, then `p` | Copies the fader and the pan to a different strip. |
| `gcc` | Mutes a strip. `gc2l` mutes three strips. |
| `dd` `yy` `p` | Cut, copy and paste whole parts. |
| `V`, then `-` | Lowers every selected fader. `.` does it again. |
| `v` `m`, then `m` | Make a set of the strips under the cursor, which need not be side by side. `gc` and `M` mute the parts of the set and `s` solos them, and a folder's strip gives its parts: when all of them have it on, it goes off; else it goes on for all. `+` `-` change the row under the cursor on each strip. |
| `grv` `grp` | Type the volume and the pan of the strip. |
| `grC` | Chooses the color of the part. |
| `\g` | Shows the [graph view](graph-view.md) of the routes of the song. |

## The session view

<!-- tags: session-view -->

The clip launcher extension (`:ext.load launcher`) adds the session view:
a column of slots under each part, and a scene for each row. `<Space>vs` shows the view, `Enter` launches a slot, and `L` launches a row as a scene. The keys of the view are in [the README of the launcher](../../extensions/launcher/README.md).
