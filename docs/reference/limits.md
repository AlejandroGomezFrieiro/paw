# Limits: what paw does not do yet

<!-- tags: missing -->

The limits page lists what paw does not do, and the known limits of what it does. Each item is a fact about the current version, and an item goes away when paw gets the function.

## Edit and undo

- The undo steps share the notes of a clip in runs of a few hundred, but they do not share its controller moves, so a step that changes a clip keeps a full copy of its controller moves. The engine plays a changed clip again from all its notes, so an edit or an undo on a clip of 200,000 notes takes some milliseconds to reach the engine.
- A MIDI clip has its own length, so when you delete its last notes, the clip does not become shorter. `:clip.resize 16` makes it 16 beats long, and a drag on its end changes the length too.
- Harmony:
  - The reading uses steps of half a beat, so it reads a chord shorter than about a beat as passing tones.
  - The arrange ruler does not show the chords and the key. The piano roll
    shows them, and the `rulerplus` extension shows them on the ruler.
  - The reading does not use what a subproject plays: the parts inside it and the clips that place it are left out.
  - A send does not carry a solo to the reading, only the outputs of the parts do.
  - A slash chord can have a bass that is not a chord tone, and its name then comes from the full set of pitches, so C G B D is Cmaj9 and not G/C.
  - paw reads the full song again after each edit, which is fast for songs of some thousands of notes but is not incremental.
- Snippets:
  - Only the piano roll offers snippets, and a snippet can name other views, but nothing opens the picker there yet.
  - A snippet taken as a suggestion (`Ctrl-Space`) has no choices.
  - The preview of the picker uses the layer of the snippet, not
    `paw.complete.show`.
  - A melody of eighth notes alone can give chords, because a beat with
    two pitches is a sign of a chord.
- A smooth tempo curve from a drawn stroke makes a change about each beat, and each change is a ramp to the next. The curve editor writes a smooth part as ramps of a sixteenth of a beat.
- In the curve editor:
  - Clip gain is not a curve yet.
  - The moves of a controller only hold. A ramp is written as many moves.
  - The graphical window draws the held and smooth parts of a lane
    straight, but they play as shaped.
  - Waves are not `paw.snippet` snippets, which write notes.
- Stretch:
  - Ratios are 0.25 to 4 (also each part between warp markers). Shifts are
    24 semitones at most in each direction.
  - paw always makes a stretch from the start of its file, so if you put the playhead far into a long clip that changed a short time before, the clip is silent there until paw reaches that point.
  - Only the `tonal` method keeps formants.
  - The `tonal` method blurs two tones closer than about 16 Hz under
    500 Hz, two tones closer than about 130 Hz above 2 kHz, and two tones
    less than a semitone apart. It adds roughness between them, and their
    beat slows down or speeds up with the stretch. For about a quarter of
    a second before and after each onset, or half a second in a file with
    tones closer than about 32 Hz, it blurs tones closer than about
    130 Hz at any height.
  - Where the `tonal` method uses its long window, under 500 Hz and up to
    2 kHz in a file with close tones, it can make a vibrato up to a third
    deeper or a quarter shallower.
  - A looped clip that follows the tempo stretches evenly. paw does not
    bend it along a ramp inside it.
  - `:clip.warp onsets` puts a marker at each hit that the measurement finds, and it does not move a marker that is there. The other takes of a clip share its markers.
  - `paw.api.measure_tempo` finds one tempo for the whole stretch that it measures, from 60 to 200 BPM unless you give `min_bpm` and `max_bpm`. It can give half or double the tempo that you hear, so give a range when you know it.
- The piano roll with several clips:
  - `i` on a selection of clips in the arrange view does not open them,
    because `i` there starts a text object. `Enter` opens them.
  - The phrase and chord text objects of musicops see only the active
    clip.
  - The graphical window does not shade the gaps between the edited clips.
  - A click on a context note always makes its clip active, so a click cannot add a note on top of a context note, but a drag draws it.
- The drawing of insert mode writes nothing until the mode ends, so notes drawn are not heard when the song plays meanwhile, nor seen by suggestions or language servers, and the window shows them as marks, not as notes to drag. Notes drawn have no length shorter than the grid, and a count before `i` is the length of the new note in steps, so it does not draw the insert several times.
- Suggestions:
  - Sources can say that they offer suggestions in the arrange view (whole clips) and the drum view (`views`), but only the piano roll asks for them and shows them.
  - paw writes the controller moves of a suggestion when you accept it, but it does not draw them before.
  - The badge has no list of the details of the alternatives.
  - To play a suggestion, paw uses the live input of the part, so the timers of the kernel set its time and not the clock of the engine.

## Keys, views and the terminal

- Characters in text that paw draws, such as the name of a part:
  - A control character (a tab, an escape, a delete, or a character from `U+0080` to `U+009F`) shows as a mark and never reaches the terminal. A tab and the other characters of `U+0000` to `U+001F` show as their picture from `U+2400` to `U+241F`, delete shows as `U+2421`, and a character from `U+0080` to `U+009F` shows as `U+FFFD`.
  - A combining mark, such as an accent that follows a letter, a Thai tone mark or a vowel mark of Hindi, takes no cell of its own. It shows in the cell of the character before it, so a letter with several marks shows all of them. A joiner or a variation selector is left out, so an emoji sequence shows as its separate emoji.
  - After each character that is not ASCII, paw moves the terminal cursor to the next cell, so a terminal that counts the width of a character differently from paw moves only that character and not the rest of the row.
- Pickers that you can hear:
  - `paw.opt.audition_level` sets the level of sound files only. A phrase plays through the part at the level of the part, to give the sound of the preset in the mix.
  - The timers of the kernel time a phrase, not the engine, so under load a phrase can be a few milliseconds uneven.
  - A factory preset of a plugin takes as long to try as to load. Some plugins stop the program for up to a third of a second.
  - You cannot hear the pickers of templates, UTAU presets and singers, sends and drum maps.
  - The graphical window shows the pane of a picker as text, and the outline of a sound file in block characters, not as a waveform.
- The waveform of an audio clip in cells (`paw.opt.wave_scale`) shows the lowest to the highest sample of each column, and it does not show the loudness, because there is no darker inner band for the RMS. The graphical window draws the peaks of a clip from the same data as before (`paw.frontend.peaks`, which gives the lowest, the highest and the loudness of each point).
- Windows, buffers and tabs:
  - The arrange view, the piano roll, the notation view, the mixer, the devices view and the session view of the clip launcher have a state for each window. The views of extensions that name no state for each window show in one window at a time.
  - The edit cursor of the arrange view (the part and the time) and the selections are one for all the windows of a frontend.
  - Floats (help, pickers, pages) are not windows of a tab yet.
  - Each view draws its own window title bar (the winbar).
  - The project keeps a layout for each kind of seat (the graphical window, the terminal), not for each seat. Two terminals attached at the same time share one layout in the project, which is the layout of the terminal that saved it last.
  - `:new` starts a new project. `:vnew` and `Ctrl-w n` open an empty window, and `:enew` an empty text buffer in this window.
- The quickfix list:
  - `:g/pattern/` and `:vimgrep` fill it. paw has no `:grep` that runs a program on the files of the project folder. `/` does not fill it.
  - `:cfdo` runs one time for each part, not for each file of the project folder.
  - The project does not keep the lists, and they do not stay between runs.
  - A location list stays with the number of its window after the window closes.
  - The status bar of the graphical window does not count the entries.
- Ex (`:5,8d`, `:%s`, `:g`):
  - `:m` and `:co` without `!` do not take the automation of the bars with them.
  - A ripple in a subproject moves its marks and its own tempo and meter. A mark of a subproject that holds a time in seconds keeps its time.
  - `:m`, `:co` and `:>` move notes as the piano roll does.
  - Notation does not keep the name of a note typed in a replacement (`:s/c4/db4/`). It spells the note by the key.
  - A term of a pattern has no spaces, so `name=` cannot name a clip with a space in its name.
  - The `:t` of Vim (copy) is not there, because `t` starts a range of parts. `:k`, `:j!`, `:retab` and similar commands are not there.
  - The graphical window shows the matches and ghosts of the piano roll as the terminal draws them. It gets the count (`prompt.note`), but does not show it yet. It does not shade the range or light clips in the arrange view.
- Search:
  - The regex mode of the pickers and `:vimgrep` change the common kind of regular expression into Lua patterns, so a group cannot repeat (`(ab)+`), and there is no `\b`, no backreference and no lookaround.
  - The preview of a picker draws a clip as a piano roll or a waveform, not as a score (the notation extension draws staves only in its own view).
  - A picker over a hundred thousand notes takes most of a second to open.
  - The live grep of `<Space>fg` searches the text in the project, not the text that a plugin shows. It does not search the text of automation and of device parameters.
  - `:select` chooses notes and clips. The parts, devices, marks and points that it finds go only to the quickfix list.
  - `]c` and `[c` stay on the part of the cursor.
  - In a picker, the keys that open a split open only the first marked line. A view shows in one window at a time.
- Help (`:help`):
  - The pages are 78 columns wide, not the width of the window.
  - `:helpgrep` takes words, not patterns.
  - paw has no `:helptags`. paw makes the tags in short steps when it has no other work after it starts, or the first time that you ask for help before then.
  - Help is only in English.
  - The Nix package installs the extensions next to the program, but not `docs/`, so an installed paw has the pages of the extensions but not the manual, unless `PAW_HOME` names a source tree.
- Lists edited as text (`paw://parts` and the others):
  - The input, MIDI ports, height and automation of a part are not fields of its line. The side-chain, outputs and parameters of a device are not fields either. The place of a send among the sends of a part is not a field. A copy keeps all of them.
  - An edit of the name of a device does not rename or replace the device.
  - paw puts the lines in columns again only when it reads the buffer again (`:w`, `:e!`).
  - `:s`, `:g` and `:v` take Vim's patterns as far as Lua patterns can match them. They have no `\|`, no count `\{n,m}`, no repeat of a group such as `\(ab\)\+`, and no `\` before a letter that the list of `:s` leaves out, such as `\n`. paw says so when a pattern has one of these.
  - The buffers do not complete part and device names while you type.
  - paw has no buffer of clips, lanes or notes yet.
  - The graphical frontend draws a text buffer as the terminal does, in the monospace font, not with its own widgets.
- The key rule ([The key rule](key-rule.md)):
  - A selection across mixer strips with different devices or sends chooses rows by their kind (the fader, the second send). It skips a strip that does not have that row.
  - `paw.opt.keys = "classic"` gives the old keys. It will go after a release.
- Pictures in the terminal:
  - paw sends pictures only by the kitty graphics protocol, as direct placements, and it does not use Sixel, the protocol of iTerm, or Unicode placeholders, so pictures do not go through tmux, which does not pass them on.
  - paw knows a terminal that puts images over images well only by its
    name (kitty, Ghostty, herdr). In any other terminal, paw draws the
    parts that move into the page.
  - paw also knows a terminal that puts text over images (a strip `under`
    the text) only by its name (kitty, Ghostty, herdr, WezTerm). In any
    other terminal (Konsole), paw paints the backgrounds of the cells into
    the picture. There, a single run along one row hides the line under
    it, e.g., a cursor block, the note under the cursor or a selection one row high.
  - The score, the plot of the curve editor, the controller lanes of the
    piano roll, audio waveforms, and the pitch and curves of the utau
    editor are pictures. The automation lanes of the arrange view, the
    velocity lane, the tempo lane and the meters are still cells.
  - In Konsole, a scrolled strip sends again the pieces at its edges, because their painted backgrounds changed.
- The mouse in the terminal:
  - You cannot drag the fades and gain of an audio clip. The keys and the
    commands of the clip set them.
  - You cannot drag the height of a part. The wheel with Alt, or with
    Ctrl over the headers, changes the height of the parts.
  - You cannot edit with the pointer the volume curve drawn over the lane
    of a part. You can edit its lane when it shows as a row.
  - Heights in a lane are as fine as its two lines. They are finer only
    when you drag a point.
  - Where the terminal keeps Shift for its own selection, Shift does not
    reach the program.
- The status line and the files:
  - The graphical window does not show the line of `paw.statusline` (it
    gets the pieces, `modal.statusline`). It does not draw the own sections
    of the tab line, and `tabline.always` is for the terminal only.
  - paw has no "scope" component, because a scope has no meaning there.
  - Disk recording shows as `take N`, with no count of bytes written. The
    engine does not report one.
  - The file manager moves nothing between disks as a folder: it copies a
    file and then moves it.
  - The file manager has no undo of a file operation other than the trash.
  - The file manager cannot drag a line into `paw://parts`. To bring a
    file in, use `Enter` or `go`.
  - The graphical window shows a files buffer as any text buffer.

## The graphical window

- Scenes (the panes of the graphical window, and windows of views that
  the kernel draws; see "Scenes" in [the protocol](protocol.md)):
  - A scene has runs, fills, pictures, the widget roles, hit regions
    (`buf:mark`, `buf:hit`), planes, and notes, clips and curves on them.
  - The graphical window paints only the roles of the core. The own
    role of an extension (`paw.ui.role`) shows in its cells there, because
    it has no `pixels` drawing yet.
  - A view can draw over a role in cells (the cursor and selection of the
    roll, the tag of an articulation). The graphical window shows this over
    the role in cells too, not as a part of the note.
  - The graphical window does not scroll or zoom a plane itself. The wheel
    goes to the kernel, which draws the plane again.
  - paw-raster makes pictures into images when their drawing changes. They
    are not drawn as egui shapes.
  - The name of a node is the place where it is written, so a view that scrolls sends again what scrolled.
  - A drag on a hit region costs a turn of the kernel for each move, also
    over `--connect`.
- The piano roll of the graphical window is the piano roll of the
  terminal, laid out in cells:
  - A key is one to three rows, at the cell size of the graphical window,
    as in the terminal. A key of half a row, with two keys in one row, is
    not there.
  - The parts near the roll are in the `:roll.parts` list, not in a side
    panel beside it.
  - The alternatives of a suggestion show with `Alt-1`…`Alt-9`, not as
    chips to click.
  - A note that the modifier stack drops has no cross at its end in the
    graphical window. The ghosts of what plays show in cells, as in the
    terminal.
  - While you drag a note, the note stays where it was and a copy of it
    follows the pointer.
- The arrange view of the graphical window is the arrange view of the
  terminal, laid out in cells. Before, the window had its own drawing of
  it. Some details of that drawing are not there now:
  - A part's height is a whole number of lines.
  - The timeline has no box of zoom buttons in its corner. `Ctrl -`,
    `Ctrl +`, `Ctrl 0` and the arrows with `Ctrl` do the same.
  - The ruler is one row. A drag along it loops. The lower half of the
    ruler of the old drawing moved the playhead.
  - Automation shows the lanes of the selected part as rows, not one lane
    of each part over its clips.
  - The bar numbers, the names on the ruler and the text in the headers
    are in cells. The clips, the bar lines, the curves and the playhead
    are where they are, between cells. At a zoom that is not a whole
    number of columns a beat, a bar's number can be up to half a cell
    from its line.
- The mixer of the graphical window is the mixer of the terminal, laid out
  in cells. Its switches are a cell wide. Its devices have rows of their
  own only when the mixer is at least twenty rows tall. At the usual
  height of the graphical window, they fold into one row that counts them.
  The accent of the theme still differs between the terminal (amber focus)
  and the graphical window (blue selection), by decision of the owner.
- The devices view of the graphical window is the devices view of the
  terminal, laid out in cells:
  - A row is one cell high, lower than the cards of the earlier panel of
    the window. A parameter has no row of its own for its buttons.
  - You add a device with the picker of devices, not with a box in the
    panel that lists the matches as you type. `Ctrl-f` in the picker makes
    a device a favorite.
  - The heading of a device has a menu of presets, but no buttons for the
    next and the previous preset. `]p` and `[p` step through them.
  - A drag of a device onto the header of a part does not move it to that
    part. A drag in the panel moves it along the chain. `:device.move_to`
    and `:device.copy_to` move it to a different part, and `dd` and `p`
    too.
  - The wheel over a slider moves the cursor from row to row. `Ctrl` and
    the wheel change the parameter, as in the terminal.
  - The pictures of the built-in effects (the curve of the equalizer, the
    gain reduction, the loudness, the tuner) are drawn in cells. While one
    shows, the window gets a new scene while the song plays.
- The drum grid is one view for both frontends, in cells. In the graphical
  window:
  - A step is three cells wide for all lengths of clip.
  - The wheel does not zoom the steps or scroll them sideways. The grid
    follows the cursor.
  - A hit is a block character, not a box shaded by velocity.
- A drop of files where the pointer is: the graphical window cannot learn
  where you drop a file from a file manager (winit 0.30 reports no
  position). On Wayland, it gets no drops at all. When the graphical window
  is attached to a kernel, it shows the file dialog of the desktop only to
  import, and sends the chosen file to the kernel. Open and Save as browse
  the disk of the kernel.
- The graphical window measured on a real graphics card: it is tried only
  on Mesa's llvmpipe so far. There, playback costs more than a core.
- In the window, kanji, hanzi and hangul where the system has no font for
  them: only kana are built in, and the rest show as boxes then.
- The window's position on Wayland: the compositor places windows and a
  program cannot ask for a place, so only X11 keeps it.

## Record, MIDI and play

- MIDI-CI has no discovery, profiles or property exchange. MIDI-CI uses SysEx, and the MIDI ports do not send or read SysEx yet, so a loopback test is not possible.
- MPE for plugins that take only MIDI 1.0 (LV2, some CLAP plugins): the
  bend and controllers of a note do not reach them. MPE is a form of MIDI
  output only.
- The MIDI 2.0 attribute of a note (articulations):
  - The velocity of a note stays seven bits (1 to 127) in the project. The
    sixteen bits of MIDI 2.0 reach and leave the engine.
  - paw does not keep the attribute of a note-off (the endings of M2-123).
  - The `attr_map` of a part does not change notes played on a MIDI
    keyboard into keyswitches. It changes clips and `part:play_note`.
  - In a chord on one channel with different articulations, each keyswitch goes before its note, but a controller or a program change applies to the full chord (route one with `ch=`).
  - A MIDI file keeps the attribute in an event of paw, not in the NRPN
    form that some other programs read.
  - `paw.plugins.add_dir` finds CLAP and VST3 plugins, not LV2 plugins.
  - paw reads key names only from CLAP plugins. The piano roll of the
    graphical window shows the articulation of a note as a chip, but does
    not show the names on its keyboard.
  - A note that the `delay` of an articulation moves before the loop start
    is late after the loop turns. It starts with the loop, not before its
    end.
  - In a clip that a cue plays (a slot of the clip launcher), paw moves
    notes by the tempo of the song at the beats of the clip.
- MIDI 2.0 output through the sequencer is not tried: the test computer
  has no `CONFIG_SND_SEQ_UMP`, so its MIDI ports are MIDI 1.0. The tests try
  the MIDI 1.0 forms (plain, MPE and 14-bit) through the ports of paw.
- MIDI files:
  - paw does not import sysex, text and copyright events, and SMPTE
    offsets. The message counts them. The project has no place for them.
  - paw writes a key as a key signature only when it is a major or minor
    key. The quickfix list counts the other keys that it leaves out. paw
    writes only the keys that you set, not the keys that it reads from
    the notes.
  - Lyrics go only on notes of their own part, so a karaoke file with its words in a separate part keeps no words.
  - paw does not import controller moves on a channel or part with no
    notes.
  - A format 1 part that plays on several channels stays one part. Each
    note keeps its channel in `meta.channel`, and paw merges the controls.
  - A melodic part gets no instrument. Only channel 10 gets the drum kit.
  - `:export` writes only MIDI clips, and lists the audio clips, the
    blocks of subprojects and the devices that it leaves out. It writes a
    looped clip one time, a tempo ramp as steps a sixteenth apart, and
    every control on the channel of its part. A MIDI file has 16
    channels: from the 16th part that is not drums, parts share a
    channel. It does not write the bend and controllers of a note (MIDI
    2.0).
- Cues and the clip launcher:
  - No follow actions (a clip that launches the next clip, or a random
    clip, after some bars).
  - Under a tempo ramp, a clip that a cue plays spreads the beats of each block evenly, so its notes can be about one frame from where the timeline puts them.
  - paw does not render cues directly. Capture them into the timeline
    first.
  - In the graphical window, a clip dragged from the timeline onto the
    session view shows no mark of the slot that takes it until you let it
    go.

## Mix, devices and plugins

- A part has at most 1023 sends and 1024 lane strips. paw refuses one more with a message.
- paw's sampler (extensions/sampler):
  - It reads the samples of an instrument whole into memory while the program waits, and nothing streams from disk. The time limit of the plugin helper stops a library that takes more than 30 s to read.
  - It does not play these parts of SFZ: the LFOs (`amplfo_*`, `fillfo_*`,
    `pitchlfo_*`, `lfoN_*`), the v2 envelopes (`egN_*`), `<effect>`,
    `amp_keytrack` and `sw_vel`. It also does not play controllers on
    envelope times and offsets, and smoothing for each controller
    (`_smoothccN`). The problems list names each opcode that it does not
    play, with its file and line.
  - `amplitude=0` with no controller of the amplitude mutes a region for
    good, and paw warns at its line. With a controller (`amplitude_onccN`),
    the controller sets the level from silence instead: unlike sfizz, which
    multiplies, paw gives the base of 0 way to the default.
  - It does not play these parts of Decent Sampler: effects, modulators,
    buses, glide, `legatoInterval` and oscillators.
  - It does not read SoundFont 2, folders of samples or `.dslibrary`
    archives.
  - It keeps FLAC samples as floats (two times the memory of 16-bit).
  - The plugin lists no presets for `:preset`. It has no editor window of
    its own and only one stereo output. It ignores per-note controllers,
    MPE and note-off velocity.
- Plugins with main buses wider than stereo (surround), and inputs other
  than the main pair and one side-chain.
- Channels of a node ([Routing](routing.md#channels-and-converters)):
  - The engine plays two channels. A node of three or more channels
    plays its sound on two channels, and only the checks of the wires
    use its count.
  - A lane of one channel plays its clips as they are: paw does not sum
    a stereo file in it to one channel. A part of one channel sums all
    its sound to one channel before its devices: its own clips, its
    input as you monitor it, and what plays into it.
  - A node of more than two channels can only play into a node of the
    same count, because paw has no converter from or to it yet.
  - The graph view marks with `×` only the nodes that make a loop or are
    a VCA. A node with no converter for the wire says why when you press
    `Enter`.
- A tap from a branch that a `select` split does not choose gives no key.
  See [Routing](routing.md#keys-from-the-chain).
- ARA plugins ([ara](../../extensions/ara/README.md)):
  - Only CLAP plugins with ARA 2. Not ARA as VST3, and not ARA 1.
  - Windows plugins through yabridge give no ARA. See
    [About ARA plugins](../explanation/about-ara.md).
  - The plugin plays the files of the clips without their gain, fades and
    edit list.
  - paw reads only the notes that a plugin found, not its tempo, key or
    chords.
  - An edit of the archive in the window of the plugin (notes, audio) is not
    an undo step of paw.
  - Attachments take CLAP plugins only.
- A freeze after the fader: paw takes a freeze before the fader, so the
  mix stays live (`:bounce` also renders the fader).
  - A send from a part inside a frozen group to a part outside it is not
    heard while the group is frozen.
  - On a part of the song, the file of a freeze has no sound that other
    parts send to it, and no side-chain from after the fader of another
    part. If the part is a return row with devices, the subproject plays
    past the devices while the row is frozen.
  - paw does not render a frozen part again when the tempo changes.
  - A freeze renders in the background, but paw makes the plugins that
    don't load in a helper process before the render starts. A part with
    many of them that load slowly can make that moment noticeable.
  - The graphical window does not draw `F` on the header of a frozen part
    yet. The terminal does, and `paw.freeze.state(id)` tells it.
- Scopes:
  - `:layout save` does not keep the scope of a window, because the id of
    a group belongs to its project. The project keeps them.
  - The graphical window has no mark for a scope other than the name of
    the tab and the status line.
  - With `scope_rest=frozen`, a part of the rest that you edit from a
    different window plays live until paw renders it again. Renders always
    play it live.
  - A terminal and a graphical window can attach at the same time, each
    with its own windows. Then the last frontend to change windows sets
    what the rest does.
  - `<CR>` does not enter a fold yet: paw has no folds of time.
- Subprojects:
  - A subproject on two rows plays into the first row, and its devices run
    once.
  - An audio clip or a looped clip that a block cuts at its start does not
    play, and promote leaves it out.
  - Promote works on a subproject with one block, on a row that holds
    nothing else.
  - `<Space>zw` and `<Space>zW` refuse a view with an audio clip or a
    looped clip over one of its edges: paw cannot cut those there yet.
  - A view inside a subproject saved as a subproject keeps its marks
    where they are.
  - Promote of a subproject saved per part works when all of its blocks
    are at one place.
  - The parts that `za` shows under a return row find their clips at the
    cursor. Keys that work on a time at the cursor (`i`, `p`, `d` with a
    motion) still work in the time of the song there. In a subproject with
    its own tempo, `za` draws the parts at the tempo of the song, so only
    the start of the block is at its right place. Enter the subproject
    with `znn` to edit it.
  - `:freeze` on a part inside a subproject is refused when the file would
    lose sound, for example with a side-chain from another part
    ([Frozen parts](freezing.md#frozen-parts-inside-a-subproject)). Freeze
    a block that plays all of the subproject instead.
  - `:bounce` on a part of a subproject that plays in more than one place
    renders the place that plays the most of the part. When one block
    plays only the start of the subproject and another block only the
    end, the bounce has one of the two.
  - When a block of an outer subproject moves to a place with another
    tempo, the blocks inside with their own tempo keep the length that
    they had.
- Folders:
  - The mute and solo of a folder set those of its parts. A folder has no
    arm or input monitor.
  - No command takes the bus from a group. Take the parts out of the group
    with `:part.ungroup` and make a folder of them with `:group.sum`.
  - A subproject saved from a view (`<Space>zw`) keeps a folder as a part
    with no sound, not as a group.
- VCAs:
  - No VCA over the own fader of a group, no VCA under a VCA, and no VCA
    gain on the master.
  - A VCA is a part, so it shows in the arrange view as a row, with lanes
    as any other part.
  - A VCA moves the parts assigned to it, not the parts that they play
    into. The solo of a VCA makes its members the only sound. It does not
    solo what they feed.
- Per-part loudness and spectrum in the painted mix report: the measurement
  gives each part only its peak, so the report shows peaks, not LUFS or
  RMS, whatever `paw.opt.strip_meter` the live meters show. What an extension draws on the terminal's arrange view shows in
  the window only as a band it adds too.
- The meters of the strips in `"lufs"` mode (`paw.opt.strip_meter`) show
  the momentary loudness only, the same on the left and the right meter.
  The short-term and the integrated loudness of a part are in the `meter`
  device ([Devices](devices.md)).
- Lua devices do not have:
  - a window of their own drawn by the script. They show their parameters
    as sliders, as any device.
  - parameter moves inside a block. A block reads each parameter one time.
  - state other than the values of the parameters (for example, the
    pattern of an arpeggiator).
  - more than one stereo output.
  - their own latency for delay compensation.

## Files, render and other computers

- MP3, Ogg Vorbis and Opus without `ffmpeg`. No encoder for these formats
  in pure Rust has enough quality, and paw links no C library for them.
  They need `ffmpeg` (see [Export](export.md)). The Nix package puts one on
  the PATH.
- Tags:
  - No cover in a WAV file, because players do not read one. The other
    formats have the cover.
  - The render dialog has no file dialog for the cover: you type its path.
  - Tags are text only: no lyrics, ISRC, composer, disc number or replay
    gain.
- For instances on other machines:
  - paw sends the sound as plain 16-bit samples (about 1 Mbit/s), not as
    Opus. Opus has no encoder in pure Rust that is good enough.
  - paw sends nothing the other way, so you cannot record from the
    microphone of the client.
  - paw sends and imports only sound files from the disk of the client. It
    cannot import a MIDI file from there. Projects open and save on the
    disk of the instance.
  - Every seat shares the options, for example the zoom, and the
    automation lanes and tempo lane that show.
  - The seat of a window does not survive `:reload`.
- The flake's `flake.lock` names the `nixpkgs` of this machine as a path in
  its Nix store, so the package builds here but not from a URL elsewhere
  until it is locked to a release (`nix flake update`). The package is built
  for x86_64 and aarch64 Linux, and tried only on the first.
- Project diff and merge (extensions/projdiff):
  - The diff and conflict views are drawn in cells, as the graphical window
    draws any such view. They have no painted version of their own (they
    were tried in the terminal, not in the graphical window).
  - The folds are the own folds of the view, because a text buffer has no
    folds.
  - A merge keeps a note edited on both sides as a conflict only when its
    id is the same. A note that an edit on each side gives a new id is two
    notes.
  - Lists with nothing to name their items (controllers) merge as sets. So
    a controller moved on both sides shows two times.
  - To settle a conflict, you take one side whole. You cannot edit the two
    sides together.
  - Two sides can give different things the same id. Then paw renumbers
    subprojects, parts, devices, clips and lanes, with what points at them in
    the own fields of the model only. It does not follow what an extension
    keeps in `meta` and points at ids with.
  - `:Pmerge` takes a file that git merged on its own as git merged it. When
    git merged two changes to one text file line by line without a conflict,
    paw doesn't check what the two changes mean together.
  - `:Pmerge` reads a merge from the index of git, so it works only while
    git still has the conflicts there: before `git add`.

## Extensions and Lua

- Language servers:
  - paw sends each document complete. It does not send incremental changes.
  - paw keeps the related notes of other parts that a diagnostic names,
    but does not draw them.
  - paw draws annotations on mixer strips, devices and the ruler, not yet
    on clips or notes.
  - A fix that renders again is not an undo step, because a render is not
    an edit of the project.
  - The graphical window shows the marks only on notes, while the terminal marks parts, devices, time and renders. The graphical window shows those through `:diagnostics` and the float.
  - The settings check of MIDI LSP names the render dialog of REAPER in its
    messages.
- Kinds of part:
  - A kind says how a part is made and how its clips open. It does not
    say how a new clip on it starts. Kinds have no `new_clip`: a double click
    makes an empty clip on any part.
  - Commands of the extension change the kind of a part (`:utau.voice`, `:drums.map off`), and not a list.
  - A head draws only the header of a part. The rows of a part's lanes
    have no head of their own until parts have lanes.
  - An extension finds the CLAP and VST3 plugins of its own with
    `paw.plugins.add_dir`. It cannot add LV2 plugins that way.
- Packaged extensions (`paw.withExtensions`) load at startup, and to leave them out for one run, you must run the plain program.
- Extensions:
  - `paw.ext.unload` takes away what an extension registers later only
    when a function of its files is in it, or its code put it there. A key
    mapped later to the name of a command from a module of the core that
    it called is not its own.
  - `paw.ext.unload` does not stop the timers that an extension started
    with `paw.api.timer_start`. It stops only those of `paw.every` and
    `paw.defer`.
  - Requirements name extensions and the version of the API, not versions
    of the program or of plugins.
  - `:checkhealth` has no check of the latency of MIDI ports or of the
    frontends attached. The graphical window does not show it in a view of
    its own: it is a page, as `:messages` is.
  - `edit.before` sees the edits of a turn as the change events that they
    made, not as the calls that made them. paw does not ask it during an
    audition trial, but it asks at the end of the trial.
  - The API reference documents the `paw.api` functions whose definition
    it can read in `crates/paw-core/src/api/`. It lists the others (the
    functions of the tempo map, and a few written across lines) without
    their parameters.

## Notation and articulations

- Notation:
  - A tempo mark writes the tempo of the song when you edit the tempo marks in the score. If you move its clip in the arrange view, the tempo stays where it was until the next edit of a tempo mark, which moves it. If you delete its clip, the tempo stays in the song, and `:tempo` changes it. A tempo that you change with `:tempo` does not change the text of a mark.
  - Repeats and endings are written, not unfolded.
  - Trills, mordents, turns and tremolos are written, not played. A fermata
    holds the whole value of its note, but it does not stop the time.
  - Techniques (`pizz.`, `con sord.`) switch an articulation only on a
    part with an articulation map (extensions/articulations). They switch
    it only from where they are written to the end of the clip or the range.
  - paw does not render swing. It writes no CC1 or CC11 for sustained
    instruments.
  - `paw.harmony` does not read a key change after the first bar. The core
    has no key part: the key that the score starts in is the key of the
    project.
  - A time signature written in notation is the time signature of the
    song, for every part.
  - A mark writes the MIDI only when it is written. Notes that the piano
    roll moves under a dynamic later keep their velocities. A note that you
    cut or copy and paste in notation gets the level of the marks and not the
    difference that it had. A slur writes
    nothing (the notes are as long as they are).
  - What notation keeps of a note does not hold a tie that the meter does
    not need. A tied note is one MIDI note, written again as the meter
    divides it.
  - A grace note before the first beat of a clip stays before the clip.
    There it is hidden and does not play.
  - paw keeps the clefs that a clip was written on, where its notes would
    choose others. So a note that the roll puts far below a treble staff
    does not make it a grand staff.
  - The notation window outlines the note of the roll only in the terminal.
    The export of a part transcribes what the clips play.
  - Tuplets are read from the MIDI within a beat (and quarter-note triplets
    over two beats). Nine to a beat, five over two beats and similar
    tuplets are written only when you write them in notation.
  - The full score is at concert pitch only.
  - A staff of the score and a part are every MIDI clip of their part.
    But a tie does not join two clips.
  - In a clip that starts after the first clip of the score, the beat of a
    mark does not move with the clip.
  - A note entered before the first clip of a part goes nowhere. A note
    entered in a gap goes into the clip before.
  - In a transposed part, the keys and clefs of the popovers and `:s` go
    by the notes that sound (concert pitch).
  - A selection over staves takes every pitch of each staff. A block keeps
    its pitches within one staff only.
  - A pasted passage is written as it was. paw does not move it to the
    clef or range of the instrument that it goes to.
  - A condensed staff pairs two players, as two voices where they part. An
    edit applies to both only where they are written `a2` (`:score.split`
    parts them).
  - `:score` takes the parts of an arrange selection, not a selection of
    clips.
  - Cues are flagged, not beamed.
  - A part has one instrument for the whole song. A player who changes from
    the flute to the piccolo needs two parts.
- MusicXML in notation:
  - A file that paw writes does not keep a stem direction set by hand or
    a beam joined over a beat. It does not keep a system kept on the line
    before (`zj`) or the count of bars in a system.
  - In a file that paw reads, the layout sets the stems. Cross-staff chords
    are split by staff. A tuplet inside a tuplet becomes one tuplet of the
    same length.
  - paw counts these parts of a file and leaves them out: D.C., D.S.,
    segno, coda, the sostenuto pedal, figured bass and a metronome with two note
    values. It also leaves out
    cue notes, microtones and noteheads that are not a cross, a diamond, a
    slash or a triangle. It leaves out a tablature staff when another staff has its notes, and it reads any
    other tablature staff as notes.
  - Many files don't say where the line after a syllable stops. paw then
    reads it up to the next syllable or the next rest.
  - A percussion staff reads as MIDI notes in the treble clef.
  - A pickup is a first bar whose start is before the clip. The clip shows
    its rests.
  - A `rit.` read from a file is written, not ramped in the tempo map.
  - Only the time signatures of the first part go to the song.
  - A drag of a file onto the graphical window does not take MusicXML.
    `:open` and `:import` do.
  - A score read from a file goes out again as the transcription of the
    clip.
  - MusicXML carries no multi-measure rests or cues, and of the style of a
    score only the paper and the staff size, which paw writes and does not
    read.
  - The text of a printed page has Latin, Greek, Cyrillic and kana letters.
    Kanji, hanzi, hangul, Arabic and emoji are empty boxes, and a message
    names them. Kana have one weight and are not bold in a bold title.
  - MusicXML and LilyPond do not keep how long a fermata holds, and the song does not wait at one.
  - LilyPond output writes chord symbols as text, not `ChordNames`. A slur or a
    slide to the other staff ends on the staff that it starts on.
- The grammar for music in notation:
  - `!` does not run a snippet (snippets expand in the piano roll). It does
    not give MusicXML to a filter: it gives the filter a line of text for
    each event.
  - `in` takes no count.
  - If you move or paste a chord that is tied only in some of its notes,
    paw writes it again without those ties.
  - `Tab` takes suggestions made for the clip of the piano roll (notation
    does not ask for them).
  - `Ctrl-t` asks on the command line, not in a popover.
- Articulations (extensions/articulations):
  - The graphical window shows the tags and colors of the notes and the
    shaded, named rows. It does not show the band, the labels of the
    keyboard or menus of its own.
  - Keyswitch rows are labeled, not folded away.
  - The score draws the mark of an articulation in the same ink as a
    written mark. The techniques popover does not offer the articulations
    of the map first.
  - A modifier writes MIDI 1.0 controllers, not the registered controllers
    of the profile (mute type, playing position).
  - A map switches with keys, controllers, programs and channels, not with
    a parameter of a plugin.
  - The maps of SINE Player come from its documentation. They are not
    checked with the plugin. The map of MODO BASS 2 gives the range of
    its default model, so a note that another model plays can show as
    out of range.
  - `:art.edit` (a map edited in a text buffer) is not available.
  - paw does not make a generated map again when its library changes.
  - paw does not read Kontakt and SF2 libraries.
  - `:art.measure` finds onsets by level alone (a sample with a slow swell
    reads late). It does not yet use the onsets that the `describe` of a
    sampler could report.
  - Linked controllers are a curve of their own, not one of the choices of
    the lanes under the roll.
- Engraved notation does not have:
  - Page breaks of your own (pages fill as systems come).
  - Articulations inside a slur.
  - Systems whose skylines interlock.
  - Skylines in the cell view of the terminal: there, marks keep fixed rows.
  - Searchable text in an exported PDF: its text is outlines.
