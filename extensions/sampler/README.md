# sampler

The sampler extension is the sample player of paw, and it plays SFZ and Decent Sampler instruments.
Each note can choose its articulation by its MIDI 2.0 attribute, so a
chord can mix sustain and staccato on one channel. The player is a CLAP plugin
(`dev.paw.sampler`) that the extension builds from its own source, in
Rust, and it works in any CLAP host too. It does not contain sfizz or another
player.

```
extensions/sampler/
  init.lua, lua/sampler/   the kind of part, the instrument picker, describe
  native/                  the source of the plugin (its own Cargo workspace)
  nix/                     how the plugin and the extension are packaged
```

![:part.add sampler on the demo song: the instrument picker loads each instrument of a small library and plays a phrase through it as the selection rests. Then viol narrows it to the violins, Enter keeps them, and :sampler.info. Then 2u undoes the part](images/tui-sampler.gif)

## Try it

1. Build the plugin (see [How to build the plugin](#how-to-build-the-plugin)).
   Put an `.sfz` instrument in `~/.local/share/paw/instruments`.
2. Type `:ext.load sampler`, then `:sampler.part`. The instrument picker
   opens.
3. Move the selection to an instrument and wait a moment, and a short phrase
   plays through the instrument.
4. Press Enter, and the new part keeps the instrument.
5. Type `:sampler.info`, and paw shows the range of the instrument and its
   articulations.

## How to

### How to build the plugin

- With Nix, build the plugin and its command alone:

  ```
  nix build .#paw-sampler        # lib/clap/paw-sampler.clap, bin/paw-sampler
  ```

- To get paw with the extension, use `paw.withExtensions (exts: [ exts.sampler ])`,
  or `programs.paw.extensions = [ "sampler" ]` in home-manager.
- From the source tree, in the dev shell, run
  `extensions/sampler/native/build.sh`, which builds into `target/sampler` and
  puts `clap/paw-sampler.clap` and `bin/paw-sampler` beside this file.

The extension adds the folder of the plugin to the plugin scan
(`paw.plugins.add_dir`). The `sampler_plugin_dir` option names another
folder. If your build of paw does not have `add_dir`, put the folder in
`CLAP_PATH`, or link the plugin into `~/.clap`.

### How to add a sampler part

Type `:sampler.part` with a file, or with words to filter the picker. The
graphical window, `:part.add sampler` and `:part.new` do the same.

### How to change the instrument of a part

Put the cursor on the sampler part, and type `:sampler.load`. In the
graphical window, choose "Sampler instrument…" in the menu of the part.

### How to add a folder of instruments

Add the folder to `paw.opt.sampler_libraries`, and separate folders with `:`.

### How to see an instrument from a shell

Run `paw-sampler describe file.sfz`, which prints the description as JSON.

## Reference

### Commands

| Command | Effect |
| --- | --- |
| `:sampler.part [file or words]` | adds a sampler part. With a file, whose path can have spaces, it loads that file and names the part after it, and with words or with nothing it opens the instrument picker |
| `:sampler.load [file or words]` | chooses the instrument of the sampler part at the cursor |
| `:sampler.info` | tells you what the instrument is, including its range, its articulations with their codes and keyswitches, the controllers that it follows, and what in the file does not play as written. It also looks for changed files, and says so when it finds one |

- The picker lists every `.sfz` and `.dspreset` under the folders in
  `paw.opt.sampler_libraries` and under `~/.local/share/paw/instruments`.
  When the selection stays on one, paw loads it for a trial, and a short
  phrase in its range plays through the part. Enter keeps the instrument (one undo
  step), and Escape restores the instrument that was there.
- `K` and the part header show `Sampler part · Violins · SFZ · 3
  articulations`.
- A load is an edit, as the load of a preset is, and undo removes it. The
  project keeps the state of the plugin, which names the file and the
  parameters.
- When a project opens and the file of an instrument is not there, the
  sampler of the part fails, and the message line and the problems list
  (`:copen`) give the path. Put the file back and type `:device.restart`,
  or type `:sampler.load` with another file. The project keeps the path,
  and the next open tries the file again.
- An instrument that names a sample or an `#include` that is not there
  plays the rest of its regions. The load says so, and so does one message
  when a project opens, for example `Vln II: Violins plays without 2 of its
  files (~/sfz/a4.wav: No such file or directory (os error 2)): :copen lists
  them`. An export of the part stops before it writes anything, unless you
  give it `missing=skip` (see
  [Before a file plays](../../docs/reference/export.md#before-a-file-plays)).
- When a file of the instrument changed on the disk, the sampler reads the
  instrument again and says which file changed. The files are the instrument
  file, its `#include`s and its samples, and a sample that was not there and
  came back counts too. paw looks at them when its terminal or window gets
  the focus, when you start to play, and at `:sampler.info`. A read is not
  an undo step. If the changed file can't be read, the instrument from before
  plays on.
- The look runs beside your work: the keys, the start of the song and the
  sound do not wait for it, also when the disk is slow. A note that sounds ends
  with the sound that it began with, and the notes after the read play the new
  files. The controllers, the pedal and the keyswitch stay as they are. If you
  hold notes through several changes, the message can say `read again, and plays
  when a held note ends`: the sampler plays at most four versions of an
  instrument at once.
- A changed sample that does not decode, or that is shorter than its header
  says, does not replace the one before. Another program may still write it.
  The message names the file, and the next look tries it again when it changed.
  For FLAC the header has the length only when the encoder wrote it, and Ogg
  Vorbis has none.
- An instrument that cannot make a sound says so when it loads, and the
  problems list tells why.

The plugin has these parameters:

- gain, polyphony (1 to 256 voices), tune and transpose
- attack and release scale, velocity sensitivity, and release trigger level
- filter cutoff offset and the interpolation (linear, Hermite, sinc).

### Articulations

The articulations of an instrument come from its keyswitches:

- the `sw_last` keys of SFZ (named by `sw_label`, `label_keyN` or the label
  of the group)
- the `<midi><note>` bindings of Decent Sampler that enable or disable
  groups or tags (named after the groups that they enable)
- the options of a menu of Decent Sampler that does the same

Each articulation gets a code of the MIDI 2.0 orchestral articulation profile (M2-123)
from its name, so `Staccato` is 11.0, `Pizz` is 11.A, and `Legato` is 10.2. If the name
tells nothing, the articulation gets a custom code (classifications 1A to 1F, in order).

- A note whose MIDI 2.0 attribute is an articulation (types 0x10 to 0x1F)
  plays that articulation, for that note only. If the instrument does not
  have it, the player uses another articulation, as the profile says, which is
  another variation, then subclass 0, then 10.0.
- The reset-round-robin bit of the attribute starts the round robins
  again.
- A note with no attribute plays what the keyswitches chose, and a keyswitch
  note at the same time, before the note, counts. The keyswitch stays, as in SFZ.
- The plugin gives names to its keyswitch keys through CLAP `note-name`.

### `describe`

`paw.api.device_call(device, "describe")` returns JSON:

| Field | Value |
| --- | --- |
| `name`, `format`, `path` | the instrument |
| `range` | `[lo, hi]`, without keyswitches |
| `keyswitches` | `{ pitch, name }` |
| `articulations` | `{ name, m2, keyswitch?, default?, custom?, delay_ms }` |
| `delay_ms` | the delay of the attack for the instrument |
| `ccs`, `keys` | labels |
| `regions`, `samples`, `memory` (bytes), `load_ms` | the size and the load time |
| `round_robin`, `release_triggers` | what the instrument uses |
| `controllers` | `{ number, moves }`: each controller that the file makes the sound follow, and what it moves (`amplitude`, `cutoff`, `crossfade`, `choice` and others) |
| `warnings` | `{ text, file?, line? }`: what the player does not play, and where the file writes it |
| `missing` | `{ count, file, why }`: how many files the instrument plays without, the first of them and why it could not be read, or null |
| `silent` | why no note of the instrument can sound, or null |
| `error` | why the file could not be read |
| `params` | the parameters |

`paw.api.device_call(device, "refresh")` starts a look for files that changed
on the disk, on a thread of the plugin, and returns at once. It returns true
while a look runs, and a second call starts no other. When a file changed, the
look also reads the instrument again.

`paw.api.device_call(device, "refreshed")` returns `{ looks: true }` until the
look ends, and then, once, what it found: null when no file changed, else
`{ changed, file, error, kept, waits }`. `changed` is how many files changed and `file`
the first of them. `error` is why the changed instrument is not played. `kept` is
`{ count, file, why }` for the samples that keep their sound from before.
`waits` is true when the new instrument plays only after a held note ends. After
a change, call `paw.api.device_sound_changed(device)`, or the next export can
name the part as one that plays at random.

The plugin also answers `missing-files` with the field `missing`.

It answers [`silent-notes`](../../docs/reference/attachments.md#the-silent-notes)
with the notes that play no region: the key, the velocity, the channel or
the articulation has none, the sample file is missing, the region plays at
amplitude 0, or a round robin has a gap. A region that waits for a
controller, a held key or a keyswitch can sound, so the plugin says
nothing of its notes.

`delay_ms` is how late the attack comes in the samples. The player measures it once for each sample, at the load, from the start of
the region (after its `offset`) to the first frame at a tenth
(-20 dB) of the peak of the sample. For an articulation, the value is the median
over the attack regions that it plays, and for the instrument it is the
median over all of them (null when there are none).

The articulations
extension writes the value into the `.art.toml` of the instrument as `delay`, so
that paw can play such notes earlier.

### What it reads

**SFZ.** Headers `<control> <global> <master> <group> <region> <curve>`,
with opcodes inherited down the chain. `#define`, `#include`, comments.

| Kind | Opcodes | Values and limits |
| --- | --- | --- |
| Mapping | `sample default_path key lokey hikey lovel hivel lochan hichan note_offset octave_offset loccN hiccN lorand hirand seq_length seq_position` | `sample` names a file or a generator: `*sine *saw *square *triangle *noise *silence` |
| Keyswitches | `sw_lokey sw_hikey sw_last sw_lolast sw_hilast sw_default sw_label sw_down sw_up sw_previous` | not `sw_vel` |
| Triggers | `trigger rt_decay` | `trigger` is `attack`, `release`, `release_key`, `first` or `legato` |
| Pitch | `pitch_keycenter pitch_keytrack tune transpose pitch_veltrack bend_up bend_down pitcheg_delay pitcheg_start pitcheg_attack pitcheg_hold pitcheg_decay pitcheg_sustain pitcheg_release pitcheg_depth` | `pitch_keycenter` is a key or `sample` |
| The sample | `offset offset_random end delay loop_mode loop_start loop_end loop_crossfade` | the loop and the key of a WAV (`smpl`) too |
| Level | `volume gain amplitude pan width position amp_veltrack amp_velcurve_N ampeg_delay ampeg_start ampeg_attack ampeg_hold ampeg_decay ampeg_sustain ampeg_release ampeg_vel2attack ampeg_vel2decay ampeg_vel2sustain ampeg_vel2release ampeg_dynamic` | `amplitude=0` mutes a region unless a controller sets its level, see below |
| Filter | `fil_type cutoff resonance fil_keytrack fil_keycenter fil_veltrack fileg_delay fileg_start fileg_attack fileg_hold fileg_decay fileg_sustain fileg_release fileg_depth` | `fil_type` is `lpf_1p`, `hpf_1p`, `lpf_2p`, `hpf_2p`, `lpf_4p`, `hpf_4p`, `bpf_2p` or `brf_2p` |
| Crossfades | `xfin_lokey xfin_hikey xfout_lokey xfout_hikey xfin_lovel xfin_hivel xfout_lovel xfout_hivel xfin_loccN xfin_hiccN xfout_loccN xfout_hiccN xf_keycurve xf_velcurve xf_cccurve` | |
| Controllers | `amplitude_onccN volume_onccN gain_onccN pan_onccN pitch_onccN tune_onccN cutoff_onccN resonance_onccN amplitude_curveccN volume_curveccN pan_curveccN pitch_curveccN cutoff_curveccN resonance_curveccN set_ccN set_hdccN label_ccN label_keyN` | `_ccN` is the same as `_onccN`. `set_ccN`, `set_hdccN`, `label_ccN` and `label_keyN` belong in `<control>`, and paw reads them in any header |
| Voices | `group off_by off_mode off_time polyphony note_polyphony` | |

In the table, `N` is a number: `amplitude_oncc11` follows controller 11.
A test of the player reads this table and loads each opcode in it.

paw puts other opcodes into `warnings`, with the file and the line, and
they are never errors. The problems list (`:copen`) shows the warnings of
each sampler part as `Tuba: Tuba.sfz:12: unknown opcode`, and Enter there
goes to the sampler of the part.

A value outside the limits of its opcode plays as the limit, and paw warns
with the file and the line, for example `Tuba.sfz:12: pan=150 plays as 100,
its limit`. The limits of SFZ are in this table.

| Opcodes | Limits |
| --- | --- |
| `pan`, `amp_veltrack` | -100 to 100 |
| each opcode whose value is a key, `lovel`, `hivel`, `set_ccN` | 0 to 127 |
| `set_hdccN` | 0 to 1 |
| the `start` and `sustain` of an envelope | 0 to 100 |
| the times of an envelope, `delay`, `off_time`, `offset`, `offset_random` and the loop points | 0 or more |
| `seq_length`, `seq_position`, `polyphony`, `note_polyphony` | 1 or more |
| `cutoff` | 10 or more. Above half of the sample rate, the filter is open |
| `resonance` | -3 or more |

The end of a sample and of its loop also stop at the length of the file, with
no warning.

The attributes of Decent Sampler have the same limits, but `ampVelTrack` goes
from -1 to 1 and `sustain` from 0 to 1.

`volume` has no limit: `volume=14` plays 14 dB louder than the sample. An
opcode of a region replaces the same opcode of its group or of `<global>`, so
a region with `volume=-6` does not follow a `volume` in `<global>`.

The controllers of `amplitude` set the level of a region:
`amplitude_oncc11=100` plays a region from silence at CC 11 = 0 to its
full level at 127. Unlike sfizz, which multiplies, paw lets the controller
set the level when the file says `amplitude=0`: the base of 0 gives way to
the default, and the controller sweeps from silence to full. With no
controller of the amplitude, `amplitude=0` mutes the region for good, paw
warns at the line, and when no note of the instrument can sound at all the
load says so.

Every instrument follows CC 7 (volume), CC 10 (pan), CC 11 (expression)
and CC 64 (the sustain pedal). `:sampler.info` names the other controllers
that the file follows.

**Decent Sampler.**

- `<groups>`, `<group>` and `<sample>`, with their attributes inherited
  down: `path rootNote loNote hiNote loVel hiVel start end tuning
  groupTuning globalTuning pitchKeyTrack volume` (linear or dB) `pan
  ampVelTrack attack decay sustain release ampEnvEnabled trigger
  releaseTriggerDecay seqMode seqLength seqPosition loopStart loopEnd
  loopEnabled loopCrossfade delay loCCN hiCCN previousNotes tags
  silencedByTags silencingMode silencingDecay`
- `<tags>` (`enabled`, `polyphony`)
- keyswitches as `<midi><note>` bindings of `ENABLED` and `TAG_ENABLED`
  (and `swallowNotes`), and `<ui>` menus whose options do the same
- `<effects>`, `<modulators>` and `<buses>` go into the report, and they do not
  play.

**Sound files**: WAV (8, 16, 24 and 32-bit, float), AIFF, FLAC and Ogg
Vorbis (the last two through symphonia). Files with more than two channels
play their first two.

A format is one reader (`native/src/formats/`) that fills the one model in
`native/src/model.rs`, so to add a format you change nothing else.

### How it plays

- The player reads all samples into memory when the instrument loads, on
  up to eight threads, and it keeps 16-bit samples as 16-bit.
- Voices come from a fixed pool of the size of the polyphony parameter (at most 256),
  and 32 more for stolen voices to fade. A stolen voice is a released voice
  first (the quietest), else the oldest, and it fades in 6 ms.
- Nothing on the audio thread allocates, locks or reads a file, and a test
  counts the allocations.
- Events are accurate to the sample.
- Resampling is a windowed sinc (16 taps, Kaiser β 8, 256 phases
  interpolated), with tables for eight speeds up to four times the rate of
  the sample, so the player filters a note pitched up before it folds.
  Hermite and linear cost less.
- Round robins and random choices start the same at every reset, so
  renders repeat exactly.

### Performance

Measured with `paw-sampler bench`, the best of five runs, on a machine
busy with other builds:

- A voice of a stereo sample costs about 20 nanoseconds a frame with sinc, 10 with
  Hermite, and 6 with linear, so 64 voices at 48 kHz take 6 % of a core with sinc,
  and 256 voices take 25 %.
- A library of 1000 stereo 24-bit files (550 MB on disk, 770 MB in
  memory) loads in about 110 ms when the files are in the cache of the
  system.

Through the plugin helper of paw, each instance costs about 8 µs a block
more than in the process of the program. The cost is the same for
each block, so it adds up more with small blocks, and `--plugins-in-process` saves
it.

| Instances, each with a note | Engine load in real time (null backend, 512-frame blocks) | In process | Offline render of 20 s | In process |
| --- | --- | --- | --- | --- |
| 1 | 0.8 % | 0.5 % | 132 ms | 118 ms |
| 16 | 3.1 % | 1.3 % | 525 ms | 211 ms |
| 64 | 8.1 % (at most 13 %) | 3.5 % (at most 5 %) | 1549 ms | 506 ms |

### Events

| Event | Payload | When |
| --- | --- | --- |
| `sampler.loaded` | `{ device, path }` | an instrument file loaded into a sampler device |

### Tests

- `cargo test` in `native/` (in the dev shell):
  - the readers
  - seventeen renders of the fixture instruments, checked by pitch and
    level, which test the order of round robins, keyswitches, attributes
    for each note with the fallback, release triggers and the pedal, and
    also loops without clicks, envelopes, choke groups, velocity
    layers, a FLAC sample and polyphony
  - the plugin through its CLAP entry, with MIDI 2.0 note-ons that carry
    attributes
  - `assert_no_alloc` around all that the audio thread does, which counts each allocation and free
- `nix flake check` runs clippy and the same tests, as the checks
  `extension-sampler-clippy` and `extension-sampler-tests`.
- `native/test.sh` builds the plugin and runs the tests of the extension in
  paw (`tests.lua`) with the plugin on the plugin path, while the suite alone
  runs the tests that need no plugin.
- `paw-sampler fixtures <dir>` writes the fixture instruments (sines of
  known pitches), so that you can try things by hand.
