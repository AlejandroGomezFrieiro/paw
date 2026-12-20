# The devices view

<!-- tags: devices-view -->

`<Space>dd` shows the devices of the part under the cursor in two windows. The devices view at the top draws the chain of the part as a graph, and the inspector under it shows the parameters of the node under the cursor of the graph. The inspector gets the keys, and `Ctrl-w k` goes up to the devices view. A page that says "the devices view" for a key that sets a parameter means the pair of windows.

On a screen with fewer than 24 rows, the devices view keeps all the rows of the pair and the inspector has no window. `Enter` on a node then opens the inspector over the devices view, and `Esc` closes it. `\i` opens the inspector over the whole screen at any height.

The terminal and the graphical window show the same windows, from the same Lua views (`runtime/lua/paw/views/devices.tl` and `runtime/lua/paw/views/inspector.tl`), and the window paints its parts as widgets, which are sliders, a power button and buttons with icons.

## The devices view

The devices view draws each device as a card of two rows, with its name and a meter on the first row, and its preset or its first parameter on the second. Arrows join the cards in the order of the signal, from `in` to `out`. A row that is too long for the window ends with `↩` and goes on in the next row after `↪`.

A split has a lane for each branch, with the name and the gain of the branch, and a rack has a frame around its devices. A linked rack shows `≡` after its name (`=` with `paw.opt.ascii`), as in `▣ Glue ≡`, as a linked clip does in the arrange view. Splits and racks start folded, as one card with a summary. The path to the cursor opens. A split or a rack that does not fit in the window folds itself when the cursor is not in it. A window narrower than 72 columns shows an outline instead, with one row for each node.

The title of the view gives the number of devices and containers, the latency of the chain, the CPU while the song plays (paw measures it once a second), and the keys of the devices: the parts that the side-chains listen to, and the taps of the chain, such as `@in`. The row under it gives the path of the cursor, for example `Vocal › Sends › 2 Throw`, and at the right a chip for a branch that is soloed (`SOLO`), for a chain that is bypassed (`BYPASS`) and for a pinned view.

A split whose kind no loaded extension defines says `⚠ absent` in its header, and a folded one says `⚠ plays branch 1`. The engine plays its first branch until the extension loads again, and `K` says why.

The keys of the devices view work as the keys of Vim work on text. A node is a device, a split or a rack, and a motion goes from node to node. An operator such as `d` takes a motion, a text object or a selection, and each change is one undo step that says what it did.

### Motions

| Keys | Effect |
| --- | --- |
| `l` `h`, `w` `b` | Go to the next and the previous node, in the order of the signal. In an open split, the cursor stops on each branch before its devices. |
| `j` `k` | Go to the same place in the branch below or above. In a narrow window, go to the next and the previous row. |
| `gg` `G` | Go to the first and the last node. |
| `^` `$` | Go to the first and the last node of the branch. |
| `0` `e` | Go to the split at the start of the branch, and to the last device of the branch. |
| `%` | Goes from a split to its last node, and back. |
| `[{` `]}` | Go to the split or rack around the cursor, and to its last node. |
| `za` `zo` `zc` | Fold or open the split or the rack under the cursor, or around it. |
| `zR` `zM` | Open or fold all the splits and racks. |
| `zn{motion}` `znn` | Enters the split or the rack, so that the window shows only its inside. |
| `zw` `zW` | Show the whole chain again. |

### Operators

| Keys | Effect |
| --- | --- |
| `d` `dd` `x` | Cut nodes into a register. `2dd` cuts two nodes in series. |
| `y` `yy` | Copy nodes into a register. |
| `p` `P` | Paste the register after or before the node. |
| `gp` `gP` | Paste the register as a new branch below or above. |
| `c` | Cuts the nodes, then opens the picker of devices at their place in insert mode. After `cin` on a device, the new device keeps the macro links and the automation lanes of each parameter that it has with the same key or name, and the message says what it kept, for example `kept 1 link and 1 lane`. `cc` on a device chooses a preset, and on a split or a branch it asks for a name. |
| `>` `<` | Move nodes later or earlier in the signal. `3>>` moves the node three places. At the end of a branch, the node goes out of the split. |
| `gc` `gcc` `~` | Bypass devices and mute branches. Again, they play. A muted branch keeps the bypass of each device inside it, so the devices are as you left them when the branch plays again. |
| `=` | Matches the output gain of each device to the loudness of its input (short-term loudness in LUFS) over the last 3 seconds that played. `==` matches the device, and `=ib` each device of the branch. If less than 3 seconds played since the window opened, `=` matches on what played, and the message gives the time, for example `matched the loudness of 1 device over the 1.2 s that played since the window opened`. The message also names each device that `=` left as it was, and why, for example `skipped EQ (no input measured)`. |
| `gs{motion}{kind}` | Wraps the nodes that the motion, the text object or the selection covers in a split, then waits for the letter of the kind: `r` rack, `l` layer, `b` band, `m` mid/side, `s` left/right, `k` key, `v` velocity, and `x` select. A count before the letter gives the branches, as in `gsin3b`. A rack asks for its name. |
| `ds` | Unwraps the split around the cursor. The branch of the cursor stays, and the other branches go into the register. |
| `cs{kind}` | Changes the kind of the split, with the letters of `gs`. |
| `gm` | Links a macro or a modulator of the container to the main parameter of each device, at 25 % of its range. Out of a split, the container is the whole chain. With no source in the container, `gm` makes the macro `Macro 1` first. With more than one, it asks which one. |
| `gM` | Makes the main parameter of the devices a macro of their container. |
| `zf{motion}` | Folds the containers that the motion covers. |
| `Alt-j` `Alt-k` | Move the node to the branch below or above, at the same place. |
| `+` `-`, `Ctrl-a` `Ctrl-x` | On a device, change its wet mix by 5 %. On a branch, change its gain by 1 dB. On a split, change its mix by 5 %. A count multiplies the step. |
| `}` `{` | On a device, change its output gain by 1 dB. On a branch, change its pan by 0.1. On a split, change its gain by 1 dB. |

### Text objects

| Keys | Effect |
| --- | --- |
| `in` | The node: a device, or a container with its inside. |
| `ab` `ib` | The branch, and the nodes of the branch. |
| `as` `is` | The split around the cursor, and its branches. A count goes out that many splits. |
| `ar` `ir` | The rack around the cursor, and its devices. |
| `im` | The devices that the macros of the container move. |
| `ie` | The entire chain. |

### Visual mode

`v` selects nodes along the signal, `V` selects whole branches, and `Ctrl-v` selects a block: the same places in several branches. An operator then acts on all the selected nodes, so `Ctrl-v` `jj` `gc` bypasses the device at one place in three branches. `J` on two or more branches of one split that `V` selects joins them: the nodes of each go in series in the first branch, and the other branches go. The title of the view says what is selected, for example `2 nodes`, `1 branch` or `2 x 3 block`, and the status line says `VISUAL`, `V-LINE` or `V-BLOCK`.

`v` then `m` on a node makes a set of that node, and `m` on other nodes adds them, so a set can hold nodes that do not follow each other. The keys of a set in [the grammar](grammar.md#sets-in-each-view) work here, and an operator acts on each node, as `gc` bypasses each one in one undo step. `gs` refuses a set of nodes apart, because it wraps only nodes that follow each other in one branch: `gs wraps nodes that follow each other in one branch: the selection has 2 pieces`. `Enter` takes the set to the inspector. Its value keys and `c` then change the parameter on each device of the set that has it, and the title says how many devices, for example `Inspector · Compressor · 2 devices`. A device of the set that `u` took away drops out, and the message says so: `Threshold on 1 device; 1 device gone`.

### Insert mode

`i` starts insert mode with a caret before the node, and the title says where the caret is, for example `INSERT before ▣ layer`. Each insert key adds one node at the caret, and the caret moves past it. A count before a device key adds that many devices. A count before a split key gives its branches, as in `3B`. `Escape` ends insert mode and says what was inserted, and one `u` takes back all of one insert.

| Keys | Effect |
| --- | --- |
| `c` `e` `s` `g` `l` `d` `r` `u` `m` | Insert a compressor, an EQ, a saturation, a gate, a limiter, a delay, a reverb, a utility and a meter. |
| `R` `L` `B` `M` `S` | Insert a rack, a layer split, a band split, a mid/side split and a left/right split. The caret goes into its first branch. `R` asks for the name of the rack on the command line, with a name such as `Rack 1` selected in it: type the name and press `Enter`. The keys of the command line work there, such as `Left`, `Right`, `Home`, `End`, `Ctrl-w` and `Ctrl-u`. `Esc` keeps the name that it shows, and you are back in insert mode with the caret in the rack. |
| `Tab` | Chooses a device at the caret from the picker. |
| `\|` | Adds a branch to the split around the caret, and moves the caret into it. |
| `Ctrl-r` | Inserts the nodes of a register at the caret. |
| `Backspace` `Ctrl-u` | Take back the node inserted last, and all that the insert added. |
| Arrows | Move the caret along the branch and across the branches. |
| `Ctrl-o` | Does one command of normal mode, then goes on with the same insert, with the caret before the node of the cursor. `Esc` before the command cancels it. |
| `Enter` | Goes to the inspector of the node inserted last. |
| `K` | Says what each insert key adds. |

`a` adds one device after the node from the picker. The picker of `a` also lists the rack templates and the presets of the built-in devices, as [Racks](#racks) tells. `o` and `O` add a branch below or above the node and start insert mode in it. Out of a split, they first put the node in a layer.

`paw.opt.graph_insertkeys` gives the insert keys that work, in their order. `paw.insert.add(key, {view = "devices", device = "chorus"})` adds a key, and `split = "band"` in place of `device` adds a split. See [Insert mode](insert-mode.md).

### What you hear

| Keys | Effect |
| --- | --- |
| `\s` | Solos the branch under the cursor alone. Again: no solo. |
| `\S` | The solo follows the cursor across the branches, and the title says `SOLO follows`. Again: the solo stays where it is. One `u` takes back `\S` and each move of its solo. |
| `\b` | Bypasses the effects after the instrument and keeps the state of each one. The instrument stays on, so you hear the instrument alone, and so does an effect before the first instrument, such as one that changes the notes. Again: each effect plays as it was. |
| `:chain.ab.store`, `\a` | `:chain.ab.store` keeps the chain as a second variant, and `\a` flips between the two variants. The title says `B` while the second plays. |
| `:chain.ab.clear` | Forgets the second variant. |
| `:keys` | Lists each device of the chain that listens to a key, and where the key comes from: a part, the input of the chain (`@in`) or a node (`@3 EQ`). See [Routing](routing.md#keys-from-the-chain). |
| `s` `M` | Solo and mute the part. |

The project saves the states that `\b` keeps and the second variant of `\a`, in the `meta` of the part. Each `\b`, `\a`, `:chain.ab.store` and `:chain.ab.clear` is one undo step. After `u` takes back a `\b`, the next `\b` bypasses the chain again.

With `paw.opt.ab_match`, which is on by default, `\b` and `\a` move the volume of the part, so that what you hear next is as loud as the chain was over the last 3 seconds. paw measures how loud the sound is as the EBU R 128 standard does: the short-term loudness in LUFS, which weights the frequencies as the ear hears them. The message says by how much the volume moved, for example `bypassed the effects, the instrument plays (level matched, +6.0 dB)`. On a part with more than one instrument, `\b` matches to the last one, and the message names it: `(level matched to Synth, +6.0 dB)`. The next `\b` takes its move back. `\a` matches a variant only after it played once, so play each variant for 3 seconds before you compare them.

paw measures loudness only where you need it, because it costs work while the song plays. A part is measured while a devices window shows it, and while it has a variant that `\a` matches. Two devices windows on two parts measure both parts. Other parts read silence, so play a few seconds after you open the window, before you use `=` or `\b`.

### Other keys and commands

| Keys | Effect |
| --- | --- |
| `Enter` | Goes to the inspector. When the inspector has no window, it opens over the devices view. |
| `\i` | Opens the inspector over the whole screen. `\i` or `Esc` there closes it. |
| `K` | Describes the node. On a split: its kind, its branches with their gain, and what the engine plays. |
| `\p`, `:devices.pin` | Pins the view to the part that it shows, as in the inspector. The inspector follows the cursor of the view, so it shows the pinned part too. |
| `:wrap <kind> [branches]` | Wraps the node or the selection in a split. `:wrap band 120 2k` makes three bands with crossovers at 120 Hz and 2 kHz, and `:wrap layer 3` makes three branches. |
| `:unwrap`, `:unwrap all` | Unwraps the split around the cursor and keeps the branch of the cursor. `all` puts all the branches in series. |
| `:branch add [name]`, `:branch remove`, `:branch solo` | Add a branch to the split, remove the branch of the cursor, and solo it. |
| `:xover <hz>...` | Sets the crossovers of the band split, as in `:xover 120 2k`. |
| `:zone <range>` | Sets the notes or the velocities that the branch hears, as in `:zone C1-B2` or `:zone 64-127`. |
| `:macro <name>` | Adds a macro to the split or the rack around the cursor, or to the whole chain out of a split. |
| `:mod` | Lists the macros and the modulators of the chain with their values, their container and their links. The one you choose asks for its new values as `key=value` words, as in `rate=2 shape=saw`. A macro takes `value=50`, in percent. |
| `:mod <kind> [words]` | Adds a modulator of the kind to the container: `:mod lfo 1/4`, `:mod random 4`, `:mod follower`, `:mod midi velocity`. The [modulators](#modulators) table gives the values of each kind. |
| `:mod link <param> [depth]` | Links the first source of the container to a parameter of the device, with a depth in percent (100 if not given). |
| `:mod.bake [from to]` | Writes the links of the device into the automation lanes of their parameters, from beat `from` to beat `to` (the loop if not given), and removes the links, as one undo step. The links of one parameter add up, the sum adds to what its lane plays (or to the value of the parameter when it has no lane), and the result stays in the range of the parameter, as while the song plays. So the lane sounds as the links did. Outside the stretch, the lane plays as it did. A lane that is off is refused, and so are a follower and a MIDI source, which move with what plays and have no lane to write. |

Under the graph, the row `~ mods` names each macro and modulator of the chain with its value, as in `~ mods  Drive 50 % · lfo 1/4`. A folded split says how many modulators it holds, as in `~2 mods`.

### Racks

A rack template is a rack that you saved under a name, as a file of the [chain language](chain-language.md). It keeps the devices with their settings, and the macros and modulators of the rack with what they move. The keys of racks are under `\R`, and each change is one undo step with a message. [Templates](templates.md) tells where the files are and which file wins when two have the same name.

| Keys | Command | Effect |
| --- | --- | --- |
| `\Rs` | `:rack.save [layer=project] [name]` | Saves the rack at the cursor as a rack template, or the whole chain when the cursor is in no rack. With no name, it asks for one, and starts from the name of the rack. `layer=project` saves it into the project. `:rack.save!` replaces a template of the same name. |
| `\Ri` | `:rack.load [name]` | Adds a copy of a rack template after the node, as a rack with the name of the template, and with its macros, which move the new devices. When a macro moves a node that the template does not have, paw leaves that link out, and the message names it, for example `Glue: 1 macro link not kept: #21 is not in the rack`. With no name, you choose from a list with a preview. |
| `\Rl` | `:rack.link [name]` | Adds a linked rack of a template after the node. Each linked rack of that name in the song follows one definition. See [Linked templates](templates.md#linked-templates). |
| `\Rp` | `:rack.update` | On a linked rack, takes its template again, and each linked rack of it follows. On a copy, puts the devices of the template of the same name in the rack again. |
| `\Rr` | `:rack.reset` | Gives the linked rack at the cursor each value of its definition, so it has no overrides. |
| `\Ru` | `:rack.unlink` | Makes the linked rack at the cursor a plain copy. |
| | `:chain.copy <part>` | Adds a copy of the rack at the cursor, or of the whole chain, to the end of the chain of another part. |
| | `:chain.link <part>` | Makes the rack at the cursor a linked rack, when it is not one, and adds a linked rack of it to the end of the chain of another part. A rack needs a name that no other linked rack of the song has. |

In the picker of `a`, a rack template shows `▣` and a preset shows its device. Racks and presets rank by name the same way as devices, so a rack whose name you type comes before a device whose name only starts with those letters. A rack or a preset that doesn't match what you typed leaves the list. `Enter` adds a copy of the rack or the device with the preset, and `Ctrl-l` adds the rack linked. The preview of a rack gives what it adds, its macros, the keys that it fills, the latency that its checks allow, and its devices. The CPU of a rack shows in the title of the view once the song plays.

A key is a part that a device listens to, as a side-chain. A rack template names a key in a comment at the end of the line of the device, as in `compressor ratio=4 -- key Kick`. When you add the rack, paw fills each key with the part of that name, or with the one part whose name holds it, and a window shows each guess:

| Keys | Effect |
| --- | --- |
| `Enter` | Adds the rack with the parts shown. |
| `Tab`, `Shift-Tab` | Go to the next key or the key before. |
| `Ctrl-n`, `Ctrl-p` | Give the key the next part or the part before. After the last part, the key is empty. |
| `Esc` | Adds the rack with every key empty. |

The message names each key and its part. A device whose key is empty listens to nothing, and a diagnostic on it says which key to set, for example `Compressor listens to nothing: set the key Vox (gS)`. `gS` on the device sets it.

paw has five racks for heavy music, each with a checks block that `paw chain test` passes, and each made only of built-in devices:

| Rack | What it holds |
| --- | --- |
| `Parallel crush` | A dry branch and a branch with hard compression, a band of 200 Hz to 5 kHz and tube saturation, 12 dB lower, for drums or a bass. |
| `Metal guitar bus` | A high and low cut, a band split that tames the lows (with a key `Kick`), the low middle and the fizz, a parallel crush, more width on the sides, and a rack `Glue` with a key `Vocal` that lowers the middle of the guitars while the vocal sings. |
| `Drum bus smash` | A parallel crush, a slow glue compressor, fast limits on the lows and the highs, a tilt and a meter. |
| `Scream vocal` | A high-pass, a de-esser, two compressors in series, presence, a parallel branch of hard clip distortion, and a soft de-esser. |
| `Bass split` | A clean sub below 100 Hz, a driven middle band, quieter highs, and two compressors over all of it. |

### Modulators

A modulator moves the parameters that it links by itself, while the song plays. A link adds the value of its source, times its depth, to the value of the parameter, and the depth is a share of the range of the parameter, from -100 % to 100 %. Two links on one parameter add up, and the sum stays in the range of the parameter. A modulator that no link reads costs nothing.

The value that a link adds to is the value of the parameter, or the value of its automation lane while the lane plays. The lane sets that value, and the link moves the parameter around it.

A plugin that takes a modulation of a parameter gets the sum as a modulation, in the units of the parameter, and keeps its own value of the parameter. The plugin keeps the sum in the range of the parameter itself.

When a chain gets its first link, or loses its last one, it fades over 5 ms to the new sound. A link from a follower can make the same fade. Other changes of links and depths go on with no fade, and each LFO and random source keeps its place.

The second variant of `\a` keeps the parameters of the devices, but not the values of the macros and the modulators.

| Kind | Values | Defaults |
| --- | --- | --- |
| `lfo` | `rate` in Hz, or `sync` as a note length such as `1/4`, `1/8.` or `1/8t`. `shape` is `sine`, `triangle`, `square` or `saw`. `phase` is in percent of a cycle. | `rate=1 shape=sine phase=0` |
| `random` | `rate` in steps a second, and `smooth` from 0 (steps) to 1 (glides). | `rate=4 smooth=0` |
| `follower` | `attack` and `release` in ms. It follows the level of the sound that comes into its split. | `attack=10 release=200` |
| `midi` | `source` is `velocity`, `key`, `cc`, `pressure` or `bend`, and `cc` the number of the controller. | `source=velocity cc=1` |

A click on a card puts the cursor on it.

## The inspector

The inspector is a grid of rows, with the heading of a device, then its parameters, then the next device. On a device, it shows that device and the devices in series with it, so on a part with no splits it shows the whole chain. On a split or a rack, it shows its macros, each with a slider, its modulators with their values, and a row for each link with its depth. On a branch, it shows the gain and the pan of the branch, then its devices. Under the last row are the add line, the part that this part plays into, and its sends.

The inspector does not show some parameters of a VST3 plugin. A JUCE plugin gives a parameter for each MIDI controller on each channel, named `MIDI CC <channel>|<controller>`, and a MIDI controller from a clip or a lane moves it. A plugin can also mark a parameter hidden or read only. When a plugin shows no parameters for these reasons, the row under its heading says why, for example `Played by MIDI: its 2080 parameters are MIDI controllers.`, and `K` on the plugin gives the count of each kind and the names of the parameters that the plugin hides.

The row of the inspector and the cursor of the devices view go together. When the row goes to another device, the cursor of the devices view goes there too.

## Keys of the inspector

| Keys | Effect |
| --- | --- |
| `j` `k` | Go to the next and the previous row. |
| `w` `b` | Go to the next and the previous device. |
| `e` | Goes to the last parameter of the device. |
| `gg` `G` | Go to the first and the last row. |
| `+` `-` | Change the parameter by 1/100 of its range (`10+`, `5 Ctrl-x`). On the row of a device, change its wet mix. On a macro, change its value by 1 %, and on a link its depth by 1 %. On an LFO or a random modulator, change its rate by 0.1, and on a follower its release by 10 ms. An LFO with a `sync` keeps its rate, and `:mod` edits it. A count multiplies each step. |
| `c` | Types the value of the parameter. A number alone is in the unit that the row shows now, which the prompt names (`decay 400 ms` reads `250` as 250 ms, and `decay 2 s` reads `1.5` as 1.5 s), and a number with a unit of the same kind is read in that unit (`250 ms` or `0.25 s` for a time, `2.5 kHz` or `2.5k` for a frequency). A number alone that is past the range in the unit of the row, and inside it in the parameter's own unit, is read in its own unit, and the message says so (`cutoff 2.5 kHz` reads `800` as 800 Hz). A unit of another kind is refused with a message. A choice takes its name. `-6` is the value -6. `+=2` and `-=3` step from the value. A value past the limits of the parameter is set to the limit, and the message says so. |
| `x` | Sets the parameter to its default. On the row of a device, removes the device. |
| `Enter`, `gC` | Open the curve of the parameter in the [curve editor](curve-editor.md). On the row of a device, `Enter` shows the window of the device. |
| `A` | Automates the parameter (`:param.automate`): makes its lane with a point at its value, at the beat of the arrange cursor, and shows the lanes of the part with the cursor on the new lane. On a macro, makes the lane of the macro. When the macro goes, its lane goes with it. |
| `}` `{` | On the row of a link, or on a parameter with one link, change the depth of the link by 5 %. A count multiplies the step. |
| `gm` | Links a source of the container of the device to the parameter at 25 %, as `gm` in the devices view does. |
| `gM` | Makes the parameter a macro of the container of the device, linked in full. |
| `c` | On the row of a device: chooses a preset. |
| `ge` | Shows the window of the plugin. On a plugin that is not loaded, it says why, for example that the plugin is not installed. |
| `[p` `]p` | Step through the presets. |
| `<Space>dw` | Saves a preset. |
| `<Space>dW` | Makes the preset the default of the device. |
| `dd` | Cuts a device. On a parameter, sets it to its default. |
| `yy` | Copies a device. |
| `p` `P` | Paste a device after or before the cursor, also on a different part. |
| `y` over parameters | Copies their settings. `p` then puts them on the device under the cursor, so `yj` and then `p` on a different synth copies two settings. |
| `gcc` | Bypasses the device. |
| `V` | Selects several devices or parameters, for the keys above. |
| `.` | Repeats the last change. |
| `Alt-j` `Alt-k` | Move the device down or up the chain. |
| `f` | Finds a parameter of any device of the part. The device under the cursor comes first, and each line names its device. When nothing matches, `Enter` says where the cursor stays. |
| `t` | Goes to the last parameter that you changed. |
| `gS` | Chooses the key of the device: a node of the chain before it (a tap, such as `@in`), or another part as its side-chain. |
| `O` | Chooses where the further output pairs of the device play. |
| `K` | Describes the device or the parameter. |
| `s` | Solos the part. |
| `:device.copy_to <part>` | Copies the selected device to a part. |
| `:device.move_to <part>` | Moves the selected device to a part. |
| `\p`, `:devices.pin` | Pins the devices view to the part that it shows. Again: the view follows the cursor part. `:devices.pin Bass` pins it to the part Bass. |
| `\i` | Opens the inspector over the whole screen, and closes it there. |
| `Esc` | Closes the inspector where it is open over the devices view. In its window, `Esc` cancels and stays. |

## Two panels on two parts

The devices view shows in any number of windows, and each window has its own cursor, folds, scroll and part. A view follows the cursor part until you pin it, and a pinned view shows its part wherever the cursor goes. The title of a pinned view says `pinned`. The inspector shows the node of the devices view that has the keys, or that had them last.

- `:vs devices://Bass` puts a second devices view beside this window, pinned to the part Bass, and a number also names a part, as in `devices://3`.
- `:e devices://Bass` pins the view in this window.
- In a pinned view, the keys and the commands act on its part, so `a` adds a device to that part and `p` pastes there.
- A saved layout and the project keep the part of a pinned view.

## The parts of a row

| Row | Parts, from the left |
| --- | --- |
| Heading of a device | The name. The preset, or a caret when no preset is loaded. At the right: the buttons `⧉` `↑` `↓` `×`, the format, the wet mix, the outputs and the side-chain, and the power chip (`on` or `off`). A device that does not run shows its state in place of the chip. |
| Picture | What a built-in effect does: the curve of the equalizer, the gain reduction, the loudness, the needle of the tuner. |
| Parameter | The name, a slider, the value in its unit, and, when the panel is 36 columns wide or more, `A` (automate) and `L` (learn). `A` shows on the row of the cursor while the panel has focus, and on a row that has a lane. `L` shows on the row of the cursor, on a row that a controller moves, and on the row that waits for a controller. A click where a hidden button would be still works. |
| Add line | `+ add a device`. |
| Output | The part that this part plays into, and `+ send`. The master has no output row. |
| Send | The part, a slider for the level, the level in dB, `pre` and `×`. |

A parameter that a lane moves shows the value of the lane at the playhead, and in the graphical window its slider is amber and moves while the song plays.

## The pointer

The pointer works in the same way in the terminal and in the graphical window.

| Gesture | Effect |
| --- | --- |
| Click a row | Selects the row. |
| Click or drag a slider | Sets the parameter. With `Shift`, the drag moves in small steps. While you hold it, the slider writes automation in touch mode. |
| Double-click a slider | Sets the parameter to its default. |
| `Ctrl` and the wheel over a slider | Changes the parameter in steps of 1/100. |
| Wheel | Moves the cursor from row to row. |
| Right-click a row | A menu: automate the parameter, edit its curve, and what the language servers say about it. |
| Drag the name of a device up or down | Moves the device. On a later device, it goes after it. On an earlier device, it goes before it. With `Ctrl`, the drag copies it. |
| `on`, `off` | Bypasses the device, or lets it play again. |
| The preset, or the caret | A menu of the presets: load one, save one, make one the default. |
| `⧉` `↑` `↓` `×` | Show the window of the plugin, move the device up or down the chain, remove it. |
| `outs`, `key` | A menu of where the further outputs play, or of the part that the device listens to. |
| `offline: o`, `stopped: gR restarts` | Puts the plugin online again, or starts it again. |
| `A`, `L` | Automates the parameter, as the menu does. Learns a MIDI controller for it. |
| `+ add a device` | Opens the picker of devices, as `a` does. |
| The output, `+ send` | A menu of the parts to play into, or to send to. |
| Slider of a send | Sets the level, from -60 dB to +6 dB. A double-click sets 0 dB. |
| `pre`, `×` of a send | Takes the send before the fader. Removes the send. |
