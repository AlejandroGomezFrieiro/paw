# utau

The utau extension adds vocal parts whose notes and lyrics the engines of OpenUtau sing, including classic
UTAU voicebanks, DiffSinger, ENUNU, Vogen and VOICEVOX. The engines sing through the
own engine of the extension, `paw-utau-engine`. The piano roll edits the
notes, the lyrics and the voice of a vocal clip.

```lua
local vocal = paw.part_kinds.add("vocal", { name = "Vocal", ask = false })
require("utau").configure(vocal.id, { singer = "Kitane sno act5 VCV" })
vocal:add_clip({ start = 0, length = 4, notes = {
  { pitch = "A3", start = 0, length = 1, lyric = "- あ" },
  { pitch = "C4", start = 1, length = 1, lyric = "- い" },
} })
paw.render("vocal.wav")   -- waits until every phrase is sung at final quality
```

![A vocal part added to the demo song with :part.add vocal, its singer chosen with \Vs and its phonemizer with :utau.phonemizer, the melody pasted in, lyrics typed in romaji with :utau.lyrics and made kana with :utau.batch. The phrases turn green as the engine sings them](images/tui-utau.gif)

![The vocal editor on the sung melody: the phonemes under the notes, ~ puts a vibrato on the long note, \]e and } raise its dynamics, r sings it again, and Space pressed twice plays it](images/tui-utau-editor.gif)

## Try it

1. Start paw with the extension (see [How to enable the
   extension](#how-to-enable-the-extension)). Install a voicebank for
   OpenUtau.
2. Type `:part.add vocal`, and a vocal part appears, with `V` before its name.
3. Press `\Vs` and choose a singer.
4. Put the cursor on an empty place of the part. Press `i`, then `u`, to
   insert a vocal clip, and press Enter, and the piano roll opens.
5. Press `i` to add a note and `Esc`, then `\w`, type `la` and press Enter.
   The ruler row `sung` says `sung` when the engine has sung the phrase,
   and you press Space two times to hear it.

## How to

### How to enable the extension

In a Nix configuration, take paw with the extension in it, and the engine,
OpenUtau and the Lua come with it, so you install nothing more.

```nix
# home-manager, with the flake of this repository as `paw`:
imports = [ paw.homeManagerModules.default ];
programs.paw = { enable = true; extensions = [ "utau" ]; };

# or a package of your own:
paw.packages.${system}.default.withExtensions (exts: [ exts.utau ])
```

- To run it from the source tree, type `nix run .#paw-utau`, because `nix run .`
  has no .NET in it.
- The package loads the extension at startup, whatever `init.lua` says.

You also need to install voicebanks for OpenUtau, in
`~/.local/share/OpenUtau/Singers`, and `:utau.install` can do it.

### How to work on the extension without Nix packages

1. Link the extension into `~/.config/paw/extensions/utau`, or add
   `paw.ext.load("/path/to/paw/extensions/utau")` to `init.lua`. The device
   is Lua and needs no build.
2. Build the engine alone with `nix build .#utau-engine`, or with `dotnet`
   (see `engine/README.md`).
3. To try a change of the engine, point `utau_engine` at
   `result/bin/paw-utau-engine`.
4. Run the tests with `tests/tools/suite.sh only utau`. The tests that sing
   need the engine, and `PAW_UTAU_OPENUTAU_DIR` set to the OpenUtau folder
   that has the test voicebank (`PAW_UTAU_TEST_SINGER` names another
   voicebank), and without them the tests say that they were skipped. The tests
   are in `tests.lua` and `tests_singing.lua`.

When the file of the device changes, paw loads it again
(`:device.reload`).

### How to type lyrics

- In the piano roll, press `\w` and type the lyrics, with a `-` between the
  syllables of a word (`twin-kle lit-tle star`). Each syllable goes to a
  note, and `\L` shows the lyric sheet of the clip. See [Syllables and the
  lyric sheet](../../docs/reference/piano-roll.md#syllables-and-the-lyric-sheet).
- For one note in the old vocal editor (`:utau.edit`), press `c` and type
  the lyric. `Tab` goes to the next note.
- For many notes, type `:utau.lyrics` and the words, from the cursor on, or
  paste several words at `c`.
- From a text file, type `:utau.lyrics_file <path>`.
- To change romaji to kana, type `:utau.batch romaji_to_hiragana`.

### How to shape the voice

- To switch vibrato on a note, press `~` in the piano roll.
- To choose the curve under the notes, press `)e` or `(e`, and to raise or
  lower it at the cursor, press `}` or `{`.
- To apply a tuning preset, type `:utau.preset` and choose one.

### How to add a harmony or a double

- Type `:utau.harmony 3up`, and a part under this one sings a third up, in the
  key.
- Type `:utau.double`, and a part under this one doubles the voice.

### How to open the parts in OpenUtau

Type `:utau.openutau`, and paw writes the vocal parts to a `.ustx` file and
starts OpenUtau on it. To read changes back, save in OpenUtau and type
`:utau.import <file>`.

### How to make a vocal part into audio

Type `:utau.freeze`, and to sing the part again, type `:utau.unfreeze`.

## Reference

### Vocal parts

A vocal part is a kind of part (`paw.part_kinds`).

- `:part.add vocal [singer]`, `<localleader>Vt` (`:utau.part [singer]`) or
  `:part.new` adds one. The graphical window offers "New vocal part"
  where it makes a part.
- `<localleader>Vs` (`:utau.singer`) chooses its singer from a list.
- The header shows `V` before the name of the part. `K` and the header in
  the graphical window tell who sings.
- Enter on a clip of a vocal part opens the piano roll, with the rows and
  the keys of the singer (see [The piano roll](#the-piano-roll)). The roll
  opens in the same window, and `Ctrl-^` shows the arrange view again. With
  `paw.opt.roll_open = "split"`, it opens in a window of its own beside the
  arrange view. `:utau.edit` opens the old vocal editor.
- In insert mode of the arrange view (`i`), `u` inserts a vocal clip at
  the cursor, and Enter after it opens it in the piano roll. On a part that
  is not a vocal part, `u` tells you so and inserts nothing. See [Insert
  mode](../../docs/reference/insert-mode.md).
- Without the extension, a vocal part is an ordinary MIDI part.

### Keys after the leader

The keys below work from every view, and they are in the domain `<Space>u` (utau).

| Keys | Command | Effect |
| --- | --- | --- |
| `<Space>ut` | `utau.part` | adds a vocal part |
| `<Space>uv` | `utau.voice` | makes the part at the cursor a vocal part |
| `<Space>us` | `utau.singer` | chooses the singer of the vocal part |
| `<Space>ue` | `utau.edit` | opens the clip under the cursor in the vocal editor |
| `<Space>ul` | `utau.sheet` | shows or hides the lyric sheet |
| `<Space>ur` | `utau.render` | renders the vocal part again |
| `<Space>uf` `<Space>uF` | `utau.freeze`, `utau.unfreeze` | freezes the vocal part, or sings it again |
| `<Space>uo` | `utau.openutau` | opens the vocal parts in OpenUtau |
| `<Space>ui` | `utau.status` | tells what the singing engine does |

### The vocal editor

`:utau.edit` and `<Space>ue` open the vocal editor of the extension, which
has these keys.

| Keys | Effect |
| --- | --- |
| `h` `l` | go to the next line of the song's note grid, or the line before. The lines start at the bars of the song, also in a clip that starts between two lines. From a place between two lines, the first step goes to the line next to it |
| `j` `k`, `<C-d>` `<C-u>` | move the cursor a semitone, an octave |
| `w` `b`, `Tab` `S-Tab`, `0` `$`, `W` `B` | go to the next and previous note, the start and end of the clip, and the next and previous bar of the song. A note or a clip that starts between two lines puts the cursor there: it shows as one column in its own color, and the status line gives how far it is after the line (`grid 1/16 · +.06`) |
| `d` `y` `>` `<` `gl` with a motion, `in` `ib` `ic`, or a selection (`v` `V` `<C-v>`) | delete, yank, move or loop notes, as in the piano roll. The notes keep their lyrics and tuning |
| `p` `P` | paste after the note, or at the cursor |
| `/` | finds a note by its lyric. `n` and `N` continue |
| `i` `x` | add a note, or remove the note (`x` and `Del` remove the selected notes, if any) |
| `I` | step input from a MIDI controller: each key adds a note at the cursor, `2 * note_grid` long, with the default lyric, and the cursor goes to its end. A chord enters its highest note, because a voice sings one note at a time. `<Space>` rests one step, `<BS>` takes the last note back, `Esc` ends, and `u` takes back the whole insert. The controls of `:step.learn` work (`rest`, `back`, `dur.8`), and nothing enters while the song plays |
| `c`, `Enter` | type the lyric of the note. The first key replaces the lyric, `Tab` keeps it and goes to the next note, `S-Tab` goes to the previous note, `Enter` keeps the lyric, and `Esc` drops it. Several pasted words fill the notes from this note on |
| `+` `-` (`C-a` `C-x` with a count), `A-l` `A-h`, `H` `L` | move the selected notes (or the note under the cursor) up and down a semitone, make them longer and shorter, and move them |
| `gA`, `ip` `ap` | select every note, and use the phrase as a text object (`yip`, `vap`) |
| `<C-c>`, `d` `x` | copy the selected notes (or the note) and cut them, and `p` `P` paste them with their pitches |
| `)e` `(e`, `:utau.curve <abbr>` | the curve under the notes: next, previous, by name |
| `}` `{` | raise or lower that curve at the cursor (the pitch by 10 cents, the others by their own step, and a count multiplies) |
| `=` | an operator that resets that curve to its default over what it covers, as in `=in` under the note, `==` in the full clip, and `=` on a selection |
| `(p` `)p` | choose the previous or next phoneme (in the phoneme row and the bottom line) |
| `[` `]` | make that phoneme start 5 ticks earlier or later |
| `grp`, `gR` | type the phoneme to sing in its place, or restore it from the voicebank |
| `~`, `:utau.note key=value ...` | turn vibrato on or off, and set properties of the selected notes, such as `tuning`, `vibrato=on`, `length` `period` `depth` `in` `out` `shift` `drift` `volume`, `po` (phonemizer, `default` for the part's), `transition=default`, and any expression (`vel=120`) |
| `<Space><Space>`, `gh` | play from the cursor or stop, and hear the note under the cursor |
| `S`, `s`, `r` | choose the singer, show the lyric sheet, render again |
| `Esc`, `<C-w>p`, `<C-w>c` | forget the selection (the editor stays), return to the window before, and close the editor |

- The selection is the same in both frontends. It is the notes in a visual
  selection while there is one, and otherwise the notes chosen with the pointer.
  Each key above that says "selected" acts on the selection, or on the note under the
  cursor when nothing is selected.
- In visual mode, `v` then `m` on a note makes a set of that note, and `m` on
  other notes adds them or takes them out. `Backspace`, `,`, `)m` and `(m`
  change the set, and `d` and the keys that say "selected" act on each note of
  the set in one undo step.
- When the engine runs and the part has a singer, you hear notes when you
  place or click them, with the voice of the part, and otherwise you hear a soft
  tone. `paw.opt.utau_audition = false` stops the sound.
- While the transport plays, the editor scrolls to keep the
  playhead in view.

The editor shows the following:

- the lyric of each note, and in the row under it the phonemes that the engine made (red when the
  voicebank does not have one, orange when changed here)
- the state of each phrase in the ruler (gray pending, yellow rendering,
  blue draft, green final, red error)
- the sung pitch as a white line across the rows (`▔`, `─` and `▁` for the
  upper, middle and lower third of a semitone), and the bends that you drew, as orange dots
- under the notes, the chosen curve in cells (`paw.opt.curve_glyphs`), with
  its value at the cursor

In a terminal that shows pictures (`buf:strip`, see [Pictures in the
terminal](../../docs/reference/pictures.md)), the pitch and the curve are lines in pixels
under the notes. Orange is the pitch of each note, with its transition from the
note before, its vibrato (a vibrato of 25 cents shows), and your bends,
and white is the pitch that the engine sang. The curve has the area under it,
and the notes, lyrics, cursor and playhead stay cells over the lines. `:set
graphics!` returns to cells.

The lyric sheet (`s`, `:utau.sheet`) shows the lyrics of the clip, one
line for each phrase, with the sung note lit. `c` types a line again, and
the words go to its notes in order, and `K` splits Japanese into one kana for
each note.

### The piano roll

A vocal part gives the piano roll its singer (see [Lyrics and a
singer](../../docs/reference/piano-roll.md#lyrics-and-a-singer)). On a
vocal clip, the roll has these rows and keys:

| Keys or row | Effect |
| --- | --- |
| `\w`, `\L` | type the lyrics of the notes, or open the lyric sheet of the clip |
| the header | the singer of the part (`no singer yet` before you choose one) |
| ruler row `sung` | the state of each phrase: `waiting`, `rendering`, `draft`, `sung` or `failed` |
| phoneme row, `)p` `(p` | the phonemes that the engine sang for each note. `+` `-` move the chosen phoneme 5 ticks of 480 to a beat later or earlier, `c` types it, and `x` gives back the phoneme of the phonemizer |
| `~` | switches the vibrato of the note on or off |
| `\S` | chooses the singer of the part from a list |
| `gh` | sings the note under the cursor |
| `gR` | sings the clip again from the start |
| the note line, `:note.set` | `tu` the tuning in cents, `vb` the vibrato, `on` or `off` or one of its numbers by name (`depth=40`), `po` the phonemizer of the note, `ph` its phonemes, and `pitd` `dyn` the values of the pitch and dynamics curves at the note |
| `\l` | adds the lane of a curve of the voice under the notes, such as `pitd` or `dyn`, which the curve keys edit |

A phoneme keeps its start in ticks, so it stays at its place in the beat
when the tempo changes.

### Lyrics for each phonemizer

A lyric of paw is one syllable with the marks of its word: `twin-` goes on
at the next note, `-` alone holds the vowel, and `_` puts two words on one
note. OpenUtau's phonemizers read lyrics in one of two ways, and the
extension gives each its own:

| Phonemizer | `twin-` `kle` | `la` `-` | `dón-` `de_es-` `tás` | `my dar-`, a rest, `ling` |
| --- | --- | --- | --- | --- |
| Of words, the default (English, Spanish, and the others) | `twinkle` `+` | `la` `+` | `dóndeestás` `+` `+` | `my` `dar` `ling` |
| Of syllables (Japanese, Chinese, Korean) | `twin` `kle` | `la` `+` | `dón` `dees` `tás` | `my` `dar` `ling` |

- The language that the engine gives for the phonemizer decides it. Without
  the engine's list, a phonemizer with Japanese, Chinese, Cantonese or
  Korean in its name reads syllables.
- The phonemizer of a note (`po`) decides for the word that starts on that
  note. Else the phonemizer of the part (`:utau.phonemizer`), else the one
  of the singer.
- A word doesn't go across a rest that ends a phrase
  (`paw.opt.phrase_rest`): the syllables on each side are two words.
- An imported OpenUtau project turns `+` into `-`, so `twinkle` `+` stays
  `twinkle` `-`.

### Commands of the voice

| Command | Effect |
| --- | --- |
| `utau.part [singer]`, `utau.voice` | adds a vocal part, or makes the cursor part a vocal part |
| `utau.singer [name]`, `utau.phonemizer`, `utau.renderer`, `utau.resampler`, `utau.color` | the voice of the part |
| `utau.edit`, `utau.sheet` | opens the vocal editor, or the lyric sheet |
| `utau.lyric <text>`, `utau.lyrics <words...>`, `utau.lyrics_file <path>` | set the lyric of a note, of the notes from the cursor on, or from a text file |
| `utau.vibrato`, `utau.tuning <cents>`, `utau.bend <cents>`, `utau.flatten` | properties and pitch of each note |
| `utau.batch [name]` | batch edits: `romaji_to_hiragana`, `kana_to_romaji`, `vcv_to_cv`, `remove_tone_suffix`, `remove_hint`, `dash_to_plus`, `lowercase`, `replace find=a replace=b`, `reset_pitch`, `clear_vibrato`, `vibrato_long`, `reset_exp`, `reset_phonemes`, `reset_po`, `reset_all`, `fix_overlap`, `fill_gaps`. `note=1` for the note under the cursor only |
| `utau.preset [name]` | tuning presets: breath at phrase starts, soft endings, swells, tension on high notes, overshoot and preparation on leaps, crisp consonants, vibrato styles, raspy, scream, growl, vocal fry, reset |
| `utau.import <file>` | an OpenUtau `.ustx`, UTAU `.ust`, VOCALOID `.vsqx`, Synthesizer V `.svp`, MIDI or MusicXML file as vocal parts, read by the code of OpenUtau |
| `utau.render`, `utau.restart`, `utau.status` | renders a part again, starts the engine again, or shows what the engine does |
| `utau.inspector` | shows or hides the note inspector in the window of the vocal editor |

### Commands of parts, files and the engine

| Command | Effect |
| --- | --- |
| `utau.export <file> [all=1] [clip=1]` | writes the vocal part (with `all=1` every vocal part, with `clip=1` the clip under the cursor) to the `.ustx` of OpenUtau, the `.ust` of UTAU, or MIDI with lyrics (`.mid`), by the extension of the file. A `.ust` holds one part, and more parts go to `name-2.ust` and on |
| `utau.openutau` | writes the vocal parts to `<project>.ustx` beside the project file (`~/.local/share/paw/utau/openutau/` for a project that is not saved), and starts OpenUtau on it, using `paw.opt.utau_openutau`, else `$PAW_UTAU_OPENUTAU`, else `OpenUtau` |
| `utau.freeze`, `utau.unfreeze` | renders the vocal part to audio on a part below it, "Vocal (frozen)", mutes the vocal part and stops its voice. `utau.unfreeze` sings it again and removes the audio |
| `utau.singer_save <name>`, `utau.singer_preset [name]`, `utau.singer_delete <name>` | saves the voice of the part as a singer preset, gives a part a preset (with no name, from a list), or deletes a preset |
| `utau.install <archive or folder>`, `utau.singers` | installs a voicebank (zip, rar, 7z, uar, a folder), a Vogen singer (`.vogeon`) or a dependency package (`.oudep`). `utau.singers` lists the installed singers, so that you can choose one for the part |
| `utau.harmony [3up\|3down\|5up\|4down\|6down\|8up\|8down] [key=Dm] [preset=name]`, `utau.double [take=2]` | make a part under this one that sings a harmony in the key, or doubles it |
| `utau.ai_pitch [on\|off]` | starts AI pitch, where the pitch model of the renderer sings and paw adds the drawn pitch to it |
| `utau.retake [new\|prev\|next\|info] [kind=timbre] [note=1] [whole=1]` | a new AI pitch (or timbre) take of the phrases of the clip, or of the note under the cursor of the editor. The command also steps between takes |
| `utau.timing [take]` | makes a timing take, which humanizes the starts of the notes by up to 18 ticks, the same for the same take. `0` removes it |
| `utau.curve [abbr] [off=1]` | shows a curve under the notes of the editor. A curve of the renderer (energy, voice color blends, and other) first gets the lane of a device slot `x1` to `x8`. With no name, the command lists the curves |
| `utau.unison <voices> [spacing= pitch= timing= level=]`, `utau.shift <semitones> [cents=]` | `utau.unison` sings with several voices, and `utau.shift` sings higher or lower without a move of the notes |

- Export and import go through the engine. `paw-utau-engine --export`
  makes the OpenUtau project from the description that the engine sings
  and saves it with the writers of OpenUtau, and `--convert` reads it back with
  the readers of OpenUtau. A `.ustx` returns with the same notes,
  lyrics, note properties, singer and curves (on the whole-number grid of
  OpenUtau), and OpenUtau gives its default pitch points to notes that have
  none.
- Freeze is the bounce of the core (`paw.bounce`), after the engine
  sang every phrase at final quality. The frozen part keeps its notes,
  curves and voice, and the bounced file is in the media folder of the project.
- Singer presets are JSON files in `~/.local/share/paw/utau/presets`
  (`paw.opt.utau_presets_dir`). A preset holds the singer, phonemizer,
  renderer, resampler, wavtool and voice color, and it also holds the options
  of the engine (AI pitch, unison, shifts) and the value of each curve with
  no lane. A preset replaces the full voice of the part.
- Install runs `paw-utau-engine --install`, which finds the type of the
  singer and the encoding of the file names. A folder is copied into
  `Singers`, and the singers go into the folder of OpenUtau
  (`~/.local/share/OpenUtau`, or `utau_openutau_dir`), and then the engine finds
  the singers again.
- A harmony is a copy of the part (voice, curves, lyrics and note
  properties), 3 dB quieter and panned 0.3 to one side, and its notes move by
  scale degrees in the key. The key is the key of the project when the
  `musicops` extension has one, and otherwise the key of the melody
  (Krumhansl-Schmuckler).
- A double keeps the notes, and it moves the start of each note by up to 18
  ticks and its pitch by up to 8 cents. The same take gives the same
  result.
- AI pitch, retakes and the curves of the renderer belong to the
  engine, and its cache keeps the takes across sessions. You hear them with
  DiffSinger and other renderers that have a pitch model or such curves, but a
  classic UTAU voicebank sings the same with or without them.

### In the graphical window

A double click on a clip of a vocal part opens the piano roll. The vocal
editor (`:utau.edit`) can open in a window of its own, and the extension paints the window (`lua/utau/gui.lua` and the
`gui_*.lua` panels beside it), through `paw.canvas`.

| Where | With the pointer |
| --- | --- |
| Toolbar | the name of the singer opens the list of singers, `Notes`, `Select` and `Pitch` choose the tool, and `Curves` and `Inspector` show or hide those panels. The grid and the zoom follow |
| Ruler | a click moves the playhead, and the colored line shows how far each phrase is rendered |
| Notes tool | a drag on empty space draws a note, a click on a note selects it, and Shift+click adds or removes it. Ctrl+drag on empty space selects the notes in a box. A drag on a note moves the selection, and a drag on its right edge stretches it. A double click types the lyric (Tab goes to the next note), and a double click on empty space selects the phrase there. A right click removes the note, or its selection |
| Select tool | as the Notes tool, but a drag on empty space always draws a box |
| Pitch tool | draw over the notes to bend the pitch (orange), and a right click on a note restores its pitch. You drag the transition points of each note (green). A double click on a note adds a point, and a right click removes one. Ctrl+click on a point changes how the line leaves it (circle for ease in and out, diamond for straight, triangles for ease in or ease out), and Ctrl+click on a note switches its vibrato. On the selected note, you drag its handles (start, fade in, fade out, depth, period, shift, drift). The white line is the sung pitch |
| Phoneme row | drag the start of a phoneme (the line on its left) to move it, with Shift for single ticks. A double click types the phoneme to sing in its place, and a right click restores it |
| Curve panel | the tabs choose the curve (a dot marks curves with a lane), a drag draws it, a right drag restores its default, and a double click restores it under a note |
| Inspector | lyric, tuning, phonemizer, vibrato and its numbers, transition, expressions of each note, and the phonemes of the note, for the selected notes (else the note under the cursor). You drag a value to the side (Shift for small steps), or click it and type, and a right click restores it. Several words typed as the lyric go to the notes in order |
| Wheel | scrolls, and with Shift it scrolls to the side. With Ctrl, it zooms, and with Ctrl and Shift the rows grow or shrink |
| Keys | every key of the editor in the terminal. `Ctrl+V` pastes at the cursor here, while in the terminal it selects a block |

### Where the data is

All the data is ordinary project data, so the project saves it, and undo
applies to it.

| Data | Where |
| --- | --- |
| Notes | the notes of the clip. The lyric of a note is its `lyric` field, and a note without one sings `paw.opt.utau_default_lyric` (`a`). `R` is a rest |
| Note properties (tuning, vibrato, pitch transitions, phoneme overrides, expressions, phonemizer override) | `note.meta.utau`, in the shape that `paw-utau-engine --convert` writes (see `lua/utau/payload.lua`) |
| Curves (pitch deviation `pitd`, dynamics `dyn`, tension, breathiness, gender, voicing, tone shift, growl, cross synthesis) | the parameters of the `utau` device (`lua:utau`). An automation lane on a parameter is that curve, and a parameter with no lane holds the curve at its value |
| The kind | `part.kind = "vocal"`. A part with the device and no kind (made before kinds of part) is a vocal part too, and a project saved when the device was a piece of the program (kind `utau`) gets the device in Lua |
| The voice (singer, phonemizer, renderer, resampler, wavtool, voice color, other options of the engine) | `device.meta.utau`, which also holds the curve of the renderer that each slot `x1` to `x8` draws (`curves`) and, for a frozen part, its audio part (`frozen`) |
| The id of a vocal clip | `clip.meta.utau_clip`, which lets a copy know its original |
| The voice that a device plays | the `voice` parameter of the device, and the extension numbers the voices |

- Curves follow their clip. When you move a vocal clip, on its part or
  to another vocal part, its curves go with it, and a copy, a duplicate or a
  paste gets a copy of them. A delete removes them, and a paste brings them
  back, while a split or a trim leaves them in place. All of this happens in the same
  undo step as the edit.
- paw does not save the rendered audio, because the engine keeps it in a cache, and a
  project that opens again is sung again from that cache.

### Files

| Path | Contents |
| --- | --- |
| `~/.local/share/OpenUtau/Singers` | the voicebanks (`utau_openutau_dir` or `$PAW_UTAU_OPENUTAU_DIR` names another folder) |
| `~/.local/share/paw/utau/openutau-data` | the data of the engine (`utau_data_dir` names another folder) |
| `~/.cache/paw/utau` | the render cache, with the AI pitch takes (`utau_cache_dir` names another folder) |
| `~/.cache/paw/utau-voices/<pid>` | the rendered phrases as files. paw removes them when it stops |

paw finds the engine through the `utau_engine` option, `$PAW_UTAU_ENGINE`,
`bin/paw-utau-engine` beside the extension (where the package puts it), or
`paw-utau-engine` on the `PATH`. Without the engine, the device and the
editor work but nothing sings, and an offline render tells you so.

| Option | Default | Effect |
| --- | --- | --- |
| `utau_drafts` | `true` | sings a quick draft of each DiffSinger phrase before the final quality |
| `utau_final_delay` | `1500` | the milliseconds without an edit before the engine sings the final quality |
| `utau_render_timeout` | `600` | the seconds that an offline render waits for the singing |
| `utau_log_level` | `info` | the log level of the engine (`--log-level`) |

### How it works

```
 Lua: extensions/utau                       paw-utau-engine (.NET, OpenUtau.Core)
   project ── snapshot/diff ── msgpack ─────▶ phonemize, render phrases
   editor  ◀── phonemes, sung pitch ────────
   phrase files, device_post("voice.N") ◀── PhraseAudio ─
          │
   devices/utau.lua (lua:utau) maps the files and plays each phrase at its time
```

- The extension starts `paw-utau-engine --socket <path>` with
  `paw.api.proc_spawn`, and listens on that socket with
  `paw.api.sock_listen`. The engine connects, and the two send msgpack frames
  (`lua/utau/proto.lua` and `msgpack.lua` on this side,
  `engine/PawUtau.Protocol` on the other side). After each edit, the
  extension compares the vocal parts with what it sent last and sends
  the difference.
- Rendered phrases return as audio, with their place in seconds. The
  extension writes each phrase to a file of 32-bit floats and posts the list of
  files of a voice to every `utau` device (`paw.api.device_post(kind,
  "voice.<n>", list)`, `lua/utau/voices.lua`).
- Each device maps the files (`dsp.map`) in its own process and plays the
  phrases of its voice under the playhead, so the sound is in memory once,
  in the files. paw drops old phrases, but an old phrase plays until
  its replacement arrives.
- A device made later, including the device of an offline render, gets the same
  lists before its first block, so it plays the same phrases.
- The device places phrases by whole frames of the song, so live playback and a
  render agree bit for bit (`tests.lua` checks it). A block of 512 frames
  with four phrases costs about 16 µs of its 10.7 ms.
- `paw.render` sends `render.before`, and the extension then waits until every
  phrase of every vocal part is final before the render starts, so
  offline renders are deterministic.
- A device that crashes stops alone, as any device in Lua, and
  `:device.restart` starts it again with its voice.
- The engine runs only while there is a vocal part or a command of the
  editor needs it, and it stops with paw.
- Curves follow clips because the extension answers each edit of a clip with
  edits of lanes in the same turn, so the core puts both in one undo step.
  The extension only notes changes that the core marks `restored` (undo, redo, an
  opened project) (`lua/utau/follow.lua`).

### Limits

- The extension has no expression pad and no panel for curves that only one renderer has.
- The sung pitch does not become pitch points.
- In the terminal, there are no keys to move pitch points and vibrato (you drag them
  in the graphical window), and no inspector panel (`:utau.note` and the
  bottom line do the work of the inspector).
- The extension has no expression graphs and no macro lanes for them.
- paw cannot take a part back from OpenUtau over the DAW protocol of
  OpenUtau, so `:utau.openutau` writes the file and starts OpenUtau, and
  `:utau.import` reads back what you saved there.
- One clip is one part, and a clip cannot hold several parts.
- Clips cannot loop or play at another rate.
- For tempo ramps in OpenUtau, the engine and the `.ustx` export change a ramp
  into steps of a quarter beat, and an
  import away from the start of the song keeps the tempo map of the song.
- Curves do not follow a clip through a ripple delete
  (`paw.opt.ripple`), and the pieces after the cut move without their curves.
- Curves do not go with a part of a clip, so when you yank and paste a time
  that cuts a clip, the paste has its notes but not its curves.

## About

The extension owns all its parts, and the core of paw has no code for
sung notes. See [About the core and
extensions](../../docs/explanation/about-core-and-extensions.md).

```
extensions/utau/
  init.lua, lua/utau/   the vocal editor, the commands, the talk with the engine
  devices/utau.lua      the device that plays the voice (a device written in Lua)
  engine/               the C# source of the engine, on OpenUtau.Core (engine/README.md)
  nix/                  how the engine and the extension are built and packaged
```

The window of the vocal editor is an example of how an extension makes a
painted window.
