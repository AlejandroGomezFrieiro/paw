# The key rule

<!-- tags: key-rule keys-one-grammar -->

Every view obeys one rule for its keys, which is that a key has the same meaning in each view. `tests/keys_constitution.lua` examines the mappings of every view, also those of the bundled extensions, and fails on a mapping that breaks the rule. `:lua =paw.keyrule.broken()` does the same check on your own mappings.

Buffers of text (`:e paw://parts`) keep the keys of Vim for text, so `Ctrl-a` adds to the number under the cursor there, and `-` goes up to the buffer above, as in oil.nvim. Their motions and operators obey the rule.

The rule is for normal mode, visual mode and the motions after an operator. In insert mode, keys insert, in the same way that letters insert text in Vim. In the arrange view, `m` inserts a MIDI clip (see [Insert mode](insert-mode.md)), and in the piano roll, `l` makes the note longer. Grab mode is a kind of insert mode in the piano roll, so its keys change notes too: `l` moves the edge of the held notes, and `k` `j` move their pitch. In visual mode, `I` and `A` start grab mode, as `i` and `a` start it in normal mode (see [Grab mode](piano-roll.md#grab-mode-hold-the-notes-that-are-there)).

In every view, `}` and `{` change the second value at once, and `]` or `[` with a letter goes to the next or the previous item of a list, as in Vim, such as `]q` for the next entry of the quickfix list.

[About the key rule](../explanation/about-the-key-rule.md) gives the reasons for the rule.

## The keys in every view

| Keys | Meaning in every view |
| --- | --- |
| `h` `j` `k` `l` and the arrows, `w` `b` `e` `0` `^` `$` `gg` `G`, with counts | Motions only. `e` goes to the last cell of the clip or the note, and `E` (not in the piano roll) to the last cell of the bar. After an operator, they take the whole clip, note or bar. They work after an operator and in visual mode. `h` `l` go along the columns of the view, `j` `k` along its rows. In the mixer, `h` `l` go from column to column (a folded group is one column), and `j` `k` along the rows of a column. In the devices view, `h` `l` go along the chain and `j` `k` across the branches of a split. In the inspector, `j` `k` go over the devices and their parameters, `w` `b` from device to device, and `e` to the last parameter of a device. After an operator, `w` takes the device, rack or branch under the cursor, and `2w` also the next one. |
| `a` to `g`, `A` to `G` in step input | Note names, which step input of the piano roll takes in place of the motions and keys on those letters, such as `b`, `e`, `G` and `gg`. The pencil keys on them move to Alt (see [Step input](piano-roll.md#step-input)). |
| `+` `-`, `Ctrl-a` `Ctrl-x` | The main value of what is under the cursor, up and down. A count first gives how much: `6 Ctrl-x` is 6 dB down on a fader, six semitones down on a note. On a selection, the value of all of it. |
| `}` `{` | The second value, up and down. They act at once and never wait, because no key starts with them: `}}` is two steps. |
| `>` `<` | The time operators: later and earlier (`>>`, `>ic`, `3>` on a selection). In the devices view, later and earlier in the order of the signal. Never pan. |
| `K` | Describes what is under the cursor. `gK` gives what the diagnostics and language servers say about it. |
| `ge` | The plugin window of what is under the cursor (an insert in the mixer, a device in the devices view or the inspector), else of the part. |
| `gc` | Mute: an operator over clips and parts (`gcc` the part), and over strips in the mixer. A lane of automation off or on. A device bypassed or a branch muted in the devices view and the inspector (`gcc`). |
| `gC` | Opens the curve of what is under the cursor: a lane row, a parameter, the fader or pan of the mixer. In the piano roll, it gives the keys to the lane of the controller at the cursor. `Enter` does the same on a lane row and a parameter. `gX` gives the keys to the pitch bend lane of the note. |
| `Alt-h` `Alt-l`, `H` `L` | Shorter and longer. Earlier and later. For a clip, a note, a chord in the score. |
| `zw` `zW` | Up one level of scope, and up to the whole song. In each editor of a clip, `zw` leaves the editor for the view that it opened from, and the cursor of that view takes the time of the editor. |
| `Esc` | Cancels: a count, an operator, a selection (also the clips and notes that the pointer chose), insert mode, a suggestion, a check that runs. When nothing else is left to cancel, it ends a recording: it stops the song and keeps the take, as leaving insert mode keeps the text. During the count-in, it calls the take off. While an export runs, it asks before it stops the export. It never stops a song that only plays. It never leaves or closes a view. A second `Esc` says how to leave: `zw` in an editor of a clip that opened in place of the arrange view, else `Ctrl-w p` returns to the window before, and `:q`, `ZZ`, `Ctrl-w c` or the key of the view (`<Space>mm` `<Space>dd` `<Space>vp`, `q` on a page) close it. Pickers, menus and floating lists are prompts, and close on `Esc`. A prompt that opened from insert mode closes on `Esc` back into insert mode. |
| `s` `M` `r` | Solo, mute, arm the part: in the arrange view, the mixer, the session view of the clip launcher (the part of the column) and the devices view (its part). |
| `gc` `M` `s` on a set in the mixer | Mute (`gc` `M`) or solo (`s`) the parts of all the strips of the set as one: when all of them have it on, it goes off, else it goes on for all. A folder's strip gives its parts. `s` selects in a set only in the views whose things hold other things, such as clips and notes. |
| `a` | Append: a device after the chain of the part (arrange view, mixer, devices view) or after the node (devices view), notes after the note (piano roll, score), a drawing from the curve (curve editor). |
| `A` | Automate the main value: a point at the cursor on the volume of the part, the parameter, the lane. In the arrange view, `A` on a clip also puts the point on the volume of its part, because the values of a clip that `+` and `-` change have no lane. |
| `c` | Change what is under the cursor: an operator over clips and notes. On a lane point or a parameter, type its value. On a device, choose a preset. |
| `~` | Switch a property of what is under the cursor: the mute of a clip, the shape of a part of a curve, the vibrato of a note. |
| `]x` `[x` | The next and the previous item of a list, with a count, and as a motion after an operator where the list is of things in time (`d]c`): `]d` diagnostics, `]q` the quickfix list (`]Q` `[Q` its ends), `]l` the location list, `]t` takes, `]p` presets (phonemes in the phoneme row of the piano roll, where `x` gives back the phoneme that the producer sings), `]c` chords (piano roll) and clips of the same kind (arrange view), `]e` curves (a lane of the piano roll), `]'` marks (`` ]` `` on their part too), `]r` regions, `]z` scopes (arrange view) and the clips of the part (each editor of a clip), `]f` phrases (piano roll, score). No key starts with `(` or `)`, and `[` or `]` alone is no key. |
| `m` `Backspace` `,` `]m` `[m` `s` `g/` `g!` `Alt-s` `Alt-S` in visual mode | The members of a selection: `m` adds the thing under the cursor or keeps the range that grows, `Backspace` takes out the primary member, `,` keeps only it, `]m` and `[m` go from member to member. `s` selects the things in it that a query finds, `g/` and `g!` keep the members that a query finds or does not, and `Alt-s` and `Alt-S` split its ranges. The keys change the selection and no music, and each view with things to select has them: the arrange view, the piano roll, the devices view, the mixer, and the views of extensions that declare a kind with `paw.selection.kind`. See [Sets in each view](grammar.md#sets-in-each-view). |
| `.` `@a` in visual mode | Repeat a change and play a macro at each member of the selection. They are the keys of normal mode, run on the selection. See [Repeat and macros](grammar.md#repeat-and-macros). |
| `Ctrl-d` `Ctrl-u` | A big step along `j` `k`: four parts, an octave (piano roll, score), ten steps of a curve. |

## An Alt key with no mapping

An Alt key that nothing takes does what `Esc` and then the key do. For example, `Alt-:` opens the command line, and `Alt-j` in insert mode goes back to normal mode and moves down. A terminal sends `Esc` and a key that you type fast after it as one Alt key, so `Esc` `:w` runs `:w` at any speed.

The rule is the same in normal, visual and insert mode, after an operator or a count, in a prompt and in a picker, and in the terminal and the graphical window. An Alt key with a mapping in the current mode does what the mapping says, as `Alt-l` does on a clip. In a prompt and in a picker, `Alt-Backspace` deletes the word before the cursor, as `Ctrl-w` does.

In a window that floats over a view, such as the list of keys, an Alt key that nothing takes closes the window, and then the key acts on the view under it. For example, `Alt-r` there arms a part for recording, as `Esc` `r` does.

## The main and the second value

| View, under the cursor | Main: `+` `-` `Ctrl-a` `Ctrl-x` | Second: `}` `{` |
| --- | --- | --- |
| Arrange view, a MIDI clip | the pitch of its notes, a semitone | the velocity of its notes, by 10 |
| Arrange view, an audio clip | its gain, a dB | |
| Arrange view, a part where no clip is (and `V` over parts) | the volume, a dB | the pan, a tenth |
| Arrange view, a selection of clips (`v`, `Ctrl-v`) | the pitch of their notes, a semitone | |
| Arrange view, a lane row | the value of the point | |
| Mixer | the row: the fader or a send in dB, the pan in tenths, a switch on (`+`) or off (`-`), an insert on or bypassed | the pan of the strip |
| Devices view, a device | its wet mix, 5 % | its output gain, 1 dB |
| Devices view, a branch | its gain, 1 dB | its pan, a tenth |
| Devices view, a split | its mix, 5 % | its gain, 1 dB |
| Inspector, a parameter | 1/100 of its range. On the row of a device, its wet mix. On a link, its depth, 1 % | the depth of a link, 5 % |
| Piano roll | the pitch of the note, a semitone | its velocity, by 10 |
| Piano roll, the phoneme row | the start of the phoneme, 5/480 of a beat | |
| Score (notation) | the pitch of the note: sharpen, flatten | the pitch of the note, an octave |
| Score, on a sign | the sign: the next of its kind, or its number | its second value (the accidental of a trill, how long a fermata holds), or its distance from the staff, half a space |
| Drum grid | the velocity of the hit, by 16 | the same: a hit has no pitch |
| Curve editor | the value of the point | the bend of the smooth part after it |
| Piano roll, on a vocal clip, on a phoneme | the start of the phoneme | |
| Virtual inputs | the setting. On the row of an input, on or off | |

## Leaders

| Leader | Meaning |
| --- | --- |
| The leader | `<leader>` in a mapping. It is `paw.opt.leader`, the space bar by default (`" "`). It starts the keys that mean the same in every view: `<Space>mm` the mixer, `<Space>dd` the devices view. `<Space><Space>` plays and stops at once: no other key starts with it. `<Space>.` adjusts the last change. |
| The local leader | `<localleader>` in a mapping. It is `paw.opt.localleader`, a backslash by default, as in Vim. It starts the keys of one view, for example the notation popovers (`\d` dynamics, `\t` tempo), the fades of a clip and the templates in the arrange view (`\fi`, `\fo`, `\Ti`, `\Tl`), and the racks in the devices view (`\Ri`, `\Rl`). |

A key of one view must not use a key of the global leader, or the leader alone. One exception is that a view can play in its own way on the keys that play (`role = "play"`). `:lua =paw.keyrule.broken()` lists the keys that do not obey. The key hints show both leaders as you type them.

When you set `paw.opt.leader` in `init.lua` or with `:set`, every key on the leader moves to the new leader, also the keys that paw mapped before. With `paw.opt.leader = ","`, the mixer is `,mm` and `,<Space>` plays.

The keys of an extension for one view are on the local leader. In the arrange view, `\S` is sections, `\t` patterns, `\k` drums, `\V` vocal parts, `\i` virtual inputs and `\n` notation. The keys of an extension after the leader work from every view (`<Space>ma`, `<Space>pu`, `<Space>vs`), and `:lua =paw.keyrule.broken()` lists a key of an extension for one view that is on the leader.

After the leader, the first key is a domain, so `<Space>f` finds, `<Space>m` is the mix, and `<Space>t` the parts. The second key is what to do or what to find, and [The leader keys](keys.md#the-leader-keys) lists the domains. An extension puts its keys in the domain of what they do, so mixdiag uses `<Space>m` and undotree uses `<Space>p` (project).

The core keeps some keys of its own views after the leader, on keys that no global mapping uses. In the arrange view, these are the automation (`<Space>a`), the parts (`<Space>t`, for groups, VCAs, sends and outputs) and fades (`<Space>cf`). In the devices view, they are the presets (`<Space>dw` `<Space>dW`). `<Space>la` gives the fixes and actions in each view.

## Keys and the word part

Earlier versions of paw called a part a track. The keys kept their letters when the word changed, so `<Space>t` is still the domain of the parts. Only the words changed: the commands are `:part.*` (`:part.name`, `:part.midi`), the list of keys after `<Space>` names the domain `parts`, and the messages say part.

## The classic keys

`paw.opt.keys = "classic"` in `init.lua` (or `:set keys=classic`) gives the keys as they were before the rule, for a time, and `:set keys=default` removes them again. The table below lists the changes.

| View | Before | Now |
| --- | --- | --- |
| Arrange | `Ctrl-a` `Ctrl-x` transpose the clip | the same on a clip. Where no clip is, the volume |
| Everywhere | `gC` count a bar in | `gM` |
| Lane row | `gc` the curve | `gC` or `Enter`. `gc` turns the lane off or on |
| Mixer | `j` `k` the fader | `+` `-`. `j` `k` move along the strip |
| Mixer | `<` `>` pan | `{` `}` |
| Mixer | `gg` `G` first and last part | first and last row. `0` `$` first and last strip |
| Inspector | `h` `l`, `H` `L` the parameter | `+` `-`, with a count |
| Inspector | `b` bypass | `gc` |
| Inspector | `e`, `Enter` the plugin window | `ge`. `Enter` on a parameter opens its curve |
| Inspector | `s`, `<` `>`, `w`, `W` presets | `c` on a device, `[p` `]p`, `<Space>dw`, `<Space>dW`. `s` solos |
| Inspector | `K` side-chain | `gS` |
| Inspector | `gc` the curve | `gC`, `Enter` |
| Piano roll | `J` `K` an octave | `Ctrl-d` `Ctrl-u` |
| Piano roll | `+` `-` length | `Alt-l` `Alt-h`. `+` `-` the pitch |
| Piano roll | `gc` the lane of the controller, `gC` the curve of the note | `gC`, and `gX` then `Ctrl-w f` |
| Piano roll, drum grid, virtual inputs | `Esc` back to the window before, after it ends a take | `Ctrl-w p`. `Esc` stays |
| Doctor | `Esc` closes the page when nothing runs | `q`. `Esc` stops a run |
| Curve editor | `J` `K` ten steps | `Ctrl-d` `Ctrl-u` |
| Curve editor | `s` shape, `<` `>` bend | `~`, `{` `}`. `<` `>` move points in time |
| Curve editor | `gn` a wave, `gw` its own window | `g~`, `Ctrl-w f` |
| Session | `s` `S` stop, `b` `B` back, `e` notes | `S` `gS`, `B` `gB`, `i`. `s` solos |
| Virtual inputs | `h` `l`, `H` `L` the setting | `+` `-`, with a count |
| Score | `+` `-` length, `Alt-h` `Alt-l` move the chord, `J` `K` octave, `ge` respell | `Alt-l` `Alt-h`, `H` `L`, `Ctrl-d` `Ctrl-u`, `g~`. `+` `-` sharpen and flatten |
