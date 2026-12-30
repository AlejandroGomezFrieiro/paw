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
   voicebank), and without them the tests say that they were skipped. Other
   tests take a classic English voicebank from `PAW_UTAU_TEST_EN_SINGER`,
   and a DiffSinger voicebank that sings Italian from
   `PAW_UTAU_TEST_IT_SINGER`. A DiffSinger voicebank needs more memory than
   a test gets, so set `PAW_TEST_MEMORY=12000000` with it. The tests are in `tests.lua` and
   `tests_singing.lua`.

When the file of the device changes, paw loads it again
(`:device.reload`).

### How to type lyrics

- In the piano roll, press `\w` and type the lyrics, with a `-` between the
  syllables of a word (`twin-kle lit-tle star`). Each syllable goes to a
  note, and `\L` shows the lyric sheet of the clip. See [Syllables and the
  lyric sheet](../../docs/reference/piano-roll.md#syllables-and-the-lyric-sheet).
- For one note, press `c` in the piano roll and type the lyric.
- For many notes, type `:lyrics` and the words, or press `\L` and edit the
  sheet as text.
- To change romaji to kana, put the cursor on the clip in the arrange view
  and type `:utau.batch romaji_to_hiragana`.

### How to shape the voice

- To switch vibrato on a note, press `~` in the piano roll.
- To draw a curve of the voice under the notes, press `\l` in the piano
  roll, choose `pitd` or `dyn`, and edit it in its lane.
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
- Enter, or a double click in the graphical window, on a clip of a vocal part opens the piano roll, with the rows and
  the keys of the singer (see [The piano roll](#the-piano-roll)). The roll
  opens in the same window, and `zw` shows the arrange view again. With
  `paw.opt.editor_open = "split"`, it opens in a window of its own beside the
  arrange view.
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
| `<Space>ul` | `lyrics` | opens the lyric sheet of the clip under the cursor |
| `<Space>ur` | `utau.render` | renders the vocal part again |
| `<Space>uf` `<Space>uF` | `utau.freeze`, `utau.unfreeze` | freezes the vocal part, or sings it again |
| `<Space>uo` | `utau.openutau` | opens the vocal parts in OpenUtau |
| `<Space>ui` | `utau.status` | tells what the singing engine does |

### The piano roll

A vocal part gives the piano roll its singer (see [Lyrics and a
singer](../../docs/reference/piano-roll.md#lyrics-and-a-singer)). On a
vocal clip, the roll has these rows and keys:

| Keys or row | Effect |
| --- | --- |
| `\w`, `\L` | type the lyrics of the notes, or open the lyric sheet of the clip |
| the header | the singer of the part (`no singer yet` before you choose one) |
| ruler row `sung` | the state of each phrase: `waiting`, `rendering`, `draft`, `sung` or `failed`. `K` on a phrase that you made silent, with the `dyn` curve or the volume of its notes, says so |
| phoneme row, `]p` `[p` | the phonemes that the engine sang for each note. `+` `-` move the chosen phoneme 5 ticks of 480 to a beat later or earlier, `c` types it, and `x` gives back the phoneme of the phonemizer. The row leaves out the language of the phonemizer, so `it/a` shows as `a`, and you can type `a` for it |
| `~` | switches the vibrato of the note on or off |
| `\S` | chooses the singer of the part from a list |
| `gh` | sings the note under the cursor |
| `gR` | sings the part of the clip again from the start. A phrase that failed is rendered again, and not read from the cache of the engine |
| the note line, `:note.set` | `tu` the tuning in cents, `vb` the vibrato, `on` or `off` and its numbers by name, apart by commas (`:note.set vb=on,depth=40`), `po` the phonemizer of the note (a part of its name, as for `:utau.phonemizer`: `:note.set po=Spanish`), `phonemes` its phonemes, apart by commas (`:note.set phonemes=k,u`), and `pitd` `dyn` the values of the pitch and dynamics curves at the note |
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
| Of words, the default (English, Spanish, and the others) | `twinkle` `+` | `la` `+~` | `dóndeestás` `+` `+` | `my` `dar` `ling` |
| Of words, for DiffSinger | `twinkle` `+` | `la` `+~` | `dón` `dees` `tás`, with the words | `my` `dar` `ling` |
| Of syllables (Japanese, Chinese, Korean) | `twin` `kle` | `la` `+` | `dón` `dees` `tás` | `my` `dar` `ling` |

- A held vowel stays on its vowel in the middle of a word too, so `u-` `-`
  `no` sings "u" on the first two notes and "no" on the third. A note with no
  lyric between the syllables of a word holds the vowel in the same way.
- For a note with `_`, the extension also gives a DiffSinger phonemizer the
  whole words, and the engine finds the phonemes of each word on its own. The
  note then sings the vowels of both words, as `no_ad` does in `uno adagio`.

- The language that the engine gives for the phonemizer decides it. Without
  the engine's list, a phonemizer with Japanese, Chinese, Cantonese or
  Korean in its name reads syllables.
- The phonemizer of a note (`po`) decides for the word that starts on that
  note. Else the phonemizer of the part (`:utau.phonemizer`), else the one
  of the singer.
- A word doesn't go across a rest that ends a phrase
  (`paw.opt.phrase_rest`): the syllables on each side are two words.
- A `-` or a next syllable after a shorter rest goes on without a stop, so the
  voice sings through that rest. A rest that ends a phrase is silent. A `-`
  after it has no vowel to hold, so the note is silent and gets a mark. Write a
  syllable on it.
- An import from OpenUtau splits a word over its notes, so `twinkle` `+`
  becomes `twin-` `kle`. A silent `e` at the end of a word in English or French
  makes no syllable, so `love` `+` becomes `love` `-`. An import writes `+~`,
  and a `+` with no syllable left, as `-`.

### Notes that can't be sung

The extension marks each note that the singer can't sing, in the piano roll
and in the Problems list (`]q`, `:copen`), and a message names the part when
it gets more such notes. While the engine still works on the phonemes of the
part, the message waits for them. A note is marked in these cases:

| Rule | When |
| --- | --- |
| `lyric-language` | The phonemizer of the note can't read its lyric: Latin letters that aren't romaji, or hangul, for a Japanese phonemizer, and kana or hangul for an English one. Words in Latin letters are marked too when the words of the clip are in Spanish and the phonemizer reads English, or the other way round. paw tells the two languages apart by accents, `ñ`, common short words, Spanish word ends such as `-mos` and `-ción`, and letters such as `th` and `w`. Each word gives a language one point, and a word with an accent or `ñ` gives Spanish two. The words of a clip are in a language when it has two points or more and the other has none. paw then marks only the words that have a point of their own, so `fade` in a Spanish line gets no mark. The message names the command that gives the notes such a phonemizer, `:note.set po=DiffSingerSpanishPhonemizer` for example, and a message names each part once. The fix (`<Space>la`) gives the part a phonemizer of the same family that reads the lyric, when the engine has one. |
| `phonemes` | The engine sang a phoneme that the voicebank doesn't have, or gave the note no phonemes, so it sings nothing. When the phonemizer refuses the lyric, the note is an error, and the message gives the reason, for example ``  `tide` is silent, the phonemizer refuses it (Unrecognized phoneme "tide")  ``. A render or an export that hears a refused note stops, and names its bar, its lyric and the reason. |
| `vowel` | A vowel of the lyric that no phoneme sings, for a DiffSinger phonemizer of Italian or Spanish. In other languages the letters don't tell which vowels sing (`little` has one in English), so they get no such mark. The message names the vowel and the phonemes that the note sings. Write the phonemes after the lyric in brackets, as in `no_ad[n o a d]`. |
| `silent` | You made the phrase silent, with its `dyn` curve at the minimum or with the volume of its notes at 0. The mark is on the first note of the phrase, and it isn't a problem, so the Problems list leaves it out, the part is `ready`, and a render or an export doesn't stop. When a phrase comes as silence and neither of them is the cause, the engine sings it once more, and then it fails with the rule `render`. |
| `phonemizer` | The note asks for a phonemizer of its own (`po`) that the engine doesn't have, so the note sings with the phonemizer of the part. The message names the phonemizer that the note asked for. |
| `render` | The engine couldn't sing the phrase. The message names the part, the bar, the lyric, the alias and the reason. When the voicebank is at fault, it also names the line of `oto.ini` and the voicebank, for example `the alias "l ah" ends before it starts (cutoff before offset), oto.ini line 212 of Milk/B4`. When the whole phrase failed, the note is its first note. When many phrases of a part fail at once, one message gives their count and the first, and `]q` goes through them. A render or an export stops when such a phrase is in its time or its tail, and its message gives the same words for the first phrase that it hears. With `missing=skip`, it plays the part without the phrases that failed. A change of the lyric, or a fix of the line in the voicebank, sings the phrase again, and the mark goes when the phrase is sung. |

`:utau.status` says `ready` for a part when the engine sang each of its phrases,
and it counts the phrases that you made silent apart. When a note or a phrase
can't be sung, it says `failed`, counts the phrases by their state, and names the
first such note with its bar and the reason.

The other errors that the engine writes in its log, such as a sound file that
a voicebank lacks, come in one message for each turn, with the first line of
each error, and `:utau.status` shows the last ten. A phrase that the engine sang, but whose audio didn't reach paw,
stays silent until paw asks the engine for it again.

### A part with no phonemizer

A classic UTAU voicebank can come with no phonemizer of its own. When a
vocal part has no phonemizer, and its singer has none, the extension
tells the engine the language of the lyrics. For lyrics in English, the
engine tries each English phonemizer on a few test words. It keeps the one
whose phonemes the voicebank has most often, and a message tells you which
one it chose:

```
utau: Lead: Milk has no phonemizer of its own, and the lyrics are English. It sings with English Arpasing (41 of 44 test phonemes in the voicebank). :utau.phonemizer changes it.
```

The choice isn't saved in the project. `:utau.phonemizer` gives the part a
phonemizer of your choice, which the engine then uses.

### Commands of the voice

| Command | Effect |
| --- | --- |
| `utau.part [singer]`, `utau.voice` | adds a vocal part, or makes the cursor part a vocal part |
| `utau.singer [name]`, `utau.renderer`, `utau.resampler`, `utau.color` | the voice of the part |
| `utau.phonemizer [name]` | the phonemizer of the part. With no name, it shows the phonemizers of the engine in a pager, with their tags, their names and their languages, and a dot at the one that sings the part. A name can be a part of the name: `Spanish` gives the Spanish phonemizer of the family of the one that sings the part now, so a part with a DiffSinger phonemizer gets DiffSinger's. Tab completes the short names, such as `DiffSingerSpanishPhonemizer`, and `default` gives back the singer's own. When the phonemizer reads another language than the phonemizer of the singer, a warning names both languages |
| `utau.batch [name]` | batch edits: `romaji_to_hiragana`, `kana_to_romaji`, `vcv_to_cv`, `remove_tone_suffix`, `remove_hint`, `plus_to_dash`, `lowercase`, `replace find=a replace=b`, `reset_pitch`, `clear_vibrato`, `vibrato_long`, `reset_exp`, `reset_phonemes`, `reset_po`, `reset_all`, `fix_overlap`, `fill_gaps`. See the note under the table for the notes that it changes |
| `utau.preset [name]` | tuning presets: breath at phrase starts, soft endings, swells, tension on high notes, overshoot and preparation on leaps, crisp consonants, vibrato styles, raspy, scream, growl, vocal fry, reset. An unknown name gives a warning |
| `utau.import <file>` | an OpenUtau `.ustx`, UTAU `.ust`, VOCALOID `.vsqx`, Synthesizer V `.svp`, MIDI or MusicXML file as vocal parts, read by the code of OpenUtau |
| `utau.render`, `utau.restart`, `utau.status` | renders a part again, starts the engine again, or shows what the engine does: where paw found it, its version and the version of its protocol, what it can do, and whether DiffSinger renders on the processor because there's no CUDA GPU |

`utau.batch`, `utau.preset`, `utau.retake` and `utau.timing` work on the
notes that you choose. In the piano roll, they change the notes of the
visual selection, else the note under the cursor. In the arrange view, they
change the vocal clips of the selection, else the vocal clip under the
cursor. A range (`:'<,'>utau.preset vib_gentle`) works too. The message
says what changed, for example `preset vib_gentle on 2 clips of Vocal: 4
notes`, and one `u` takes all of it back.

### Commands of parts, files and the engine

| Command | Effect |
| --- | --- |
| `utau.export <file> [all=1] [clip=1]` | writes the vocal part (with `all=1` every vocal part, with `clip=1` the clip under the cursor) to the `.ustx` of OpenUtau, the `.ust` of UTAU, or MIDI with lyrics (`.mid`), by the extension of the file. A `.ust` holds one part, and more parts go to `name-2.ust` and on |
| `utau.openutau` | writes the vocal parts to a `.ustx` file in the project folder, with the name of the folder (`song/song.ustx` for the project `song`), and starts OpenUtau on it. For a project that is not saved, the file goes to `~/.local/share/paw/utau/openutau/`. paw takes the program from `paw.opt.utau_openutau`, else `$PAW_UTAU_OPENUTAU`, else `OpenUtau` |
| `utau.freeze`, `utau.unfreeze` | renders the vocal part to audio on a part below it, "Vocal (frozen)", mutes the vocal part and stops its voice. `utau.unfreeze` sings it again and removes the audio |
| `utau.singer_save <name>`, `utau.singer_preset [name]`, `utau.singer_delete <name>` | saves the voice of the part as a singer preset, gives a part a preset (with no name, from a list), or deletes a preset |
| `utau.install <archive or folder>`, `utau.singers` | installs a voicebank (zip, rar, 7z, uar, a folder), a Vogen singer (`.vogeon`) or a dependency package (`.oudep`). `utau.singers` lists the installed singers, so that you can choose one for the part |
| `utau.harmony [3up\|3down\|5up\|4down\|6down\|8up\|8down] [key=Dm] [preset=name]`, `utau.double [take=2]` | make a part under this one that sings a harmony in the key, or doubles it. Without `key=`, a song with key changes or regions with a key gives each note the key written at its place, and else the harmony is in the project's key or the key read from the melody |
| `utau.ai_pitch [on\|off]` | starts AI pitch, where the pitch model of the voice sings, and the engine adds the vibrato of the notes and the drawn pitch to it. For a voice with no pitch model, the message says that AI pitch changes nothing |
| `utau.retake [new\|prev\|next\|info] [kind=timbre] [whole=1]` | a new AI pitch (or timbre) take of the phrases of the notes. The command also steps between takes |
| `utau.timing [take]` | makes a timing take, which humanizes the starts of the notes by up to 18 ticks, the same for the same take. `0` removes it |
| `utau.curve [abbr] [off=1]` | gives the vocal part a curve of the renderer (energy, voice color blends, and other) as the lane of a device slot `x1` to `x8`, and `off=1` takes it away. With no name, the command lists the curves. `\l` in the piano roll shows the lane |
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
| The voice that a device plays | the `voice` parameter of the device, and the extension numbers the voices. A part keeps its number when you add, copy or remove other parts |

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
piano roll work but nothing sings, and an offline render tells you so. The
message lists each place that paw looked at. An engine of another major
version of the protocol doesn't start, and the message says which version
each side speaks.

| Option | Default | Effect |
| --- | --- | --- |
| `utau_drafts` | `true` | sings a quick draft of each DiffSinger phrase before the final quality |
| `utau_final_delay` | `1500` | the milliseconds without an edit before the engine sings the final quality |
| `utau_render_timeout` | `600` | the seconds that a render waits while the singing makes no progress, before it stops |
| `utau_log_level` | `info` | the log level of the engine (`--log-level`) |

### How it works

```
 Lua: extensions/utau                       paw-utau-engine (.NET, OpenUtau.Core)
   project ── snapshot/diff ── msgpack ─────▶ phonemize, render phrases
   piano roll ◀── phonemes, sung pitch ─────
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
- The two sides speak version 1.3 of the protocol, and an engine of an older
  version 1 works. With version 1.2, the vibrato of a note is lost while AI pitch
  is on, a change of AI pitch isn't heard, and a note with syllables of two
  words can lose a vowel. With version 1.1, a phrase that comes twice in a part sounds
  only at its first place, and a note that the phonemizer refuses gives no
  reason. With version 1.0, a note with its own phonemizer also sings with the
  phonemizer of the part, and a phrase whose audio didn't arrive stays silent.
- A phrase that comes again in a part, as in a repeated chorus, is rendered once
  and plays at each of its places.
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
- The extension gives each render the singing that it needs
  (`paw.render.provide`). A render gets ready until every phrase of every
  vocal part is final, so offline renders are deterministic. An export
  gets ready in the background, so the keys work while it waits. After each layout of phrases, the
  extension asks an engine of protocol 1.1 or later for the audio that it didn't get,
  which sings nothing again. A part whose final phrases still have no audio
  is sung again, as `gR` does. When the engine is not there or fails, the render
  stops and names the part.
- A device that crashes stops alone, as any device in Lua, and
  `:device.restart` starts it again with its voice.
- The engine runs only while there is a vocal part or a command needs it, and it stops with paw.
- Curves follow clips because the extension answers each edit of a clip with
  edits of lanes in the same turn, so the core puts both in one undo step.
  The extension only notes changes that the core marks `restored` (undo, redo, an
  opened project) (`lua/utau/follow.lua`).

### Limits

- The extension has no expression pad and no panel for curves that only one renderer has.
- The sung pitch does not become pitch points.
- Pitch points and the fields of the vibrato have no keys. `~` switches the vibrato, and `:note.set vb=on,depth=40` and
  the note line set its numbers.
- `:note.set phonemes=` and `c` in the phoneme row give the phonemes of the
  phonemizer other names, in order. A name past the last phoneme isn't sung,
  so to add a phoneme, write all of them after the lyric in brackets, as in
  `no[n o]`.
- An export writes a note with `_`, and the other notes of its words, with their
  phonemes and without the marks. `no_ad` becomes `noad[it/n it/o it/a it/d]`,
  and an import reads it back in that form.
- The extension has no expression graphs and no macro lanes for them.
- paw cannot take a part back from OpenUtau over the DAW protocol of
  OpenUtau, so `:utau.openutau` writes the file and starts OpenUtau, and
  `:utau.import` reads back what you saved there.
- One clip is one part, and a clip cannot hold several parts.
- Clips cannot loop or play at another rate.
- For tempo ramps in OpenUtau, the engine and the `.ustx` export change a ramp
  into steps of a quarter beat, and an
  import away from the start of the song keeps the tempo map of the song.
- Curves do not go with a part of a clip, so when you yank and paste a time
  that cuts a clip, the paste has its notes but not its curves.

## About

The extension owns all its parts, and the core of paw has no code for
sung notes. See [About the core and
extensions](../../docs/explanation/about-core-and-extensions.md).

```
extensions/utau/
  init.lua, lua/utau/   the singer of the piano roll, the commands, the talk with the engine
  devices/utau.lua      the device that plays the voice (a device written in Lua)
  engine/               the C# source of the engine, on OpenUtau.Core (engine/README.md)
  nix/                  how the engine and the extension are built and packaged
```
