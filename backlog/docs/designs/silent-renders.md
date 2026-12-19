# Renders and measures that never fail in silence

Superseded by architecture/decisions 0228, 0229 (accepted 2026-12-19). The owner accepted each recommendation of the questions for the owner.


Status: design, for the owner. No product code. Internal text
(ASD-STE100). Date: 2026-12-19. Base: main at f5d42e99.

Tickets: TASK-948 (all items and notes), TASK-951 items 3, 4, 6 and 7.
Proposed ADRs: 0228 and 0229. In ADR 0228, an offline span prepares its
needs apart, and plays only when each need is met. In ADR 0229, each
writer lists what it leaves out in the quickfix list.

Input: the third review of "Neon Tide" (problems [P1], [P2], [P3], [P9],
[P10]) and the symphonic review (bugs [B1], [B2], [B3], [B7], [B8],
[B11]).

## Summary

A render, a measure, a stem and a freeze are each an **offline span**.
paw builds a private engine for each span, with its own instance of each
device. The symptoms of the two reviews come from four gaps in how paw
builds and checks a span:

1. **A span does not know what it needs.** paw makes its devices in the
   kernel turn, one at a time. paw waits for a device that is busy for
   a fixed time (5 s), and then plays without it. A device that failed
   live is left out with a warning. An extension that makes sound (utau)
   waits in a handler of `render.before`, and the limit of handlers
   stops it after 2 s of processor time. Then the span plays silence.
2. **A span does not say what it heard.** A render gives one peak for
   the file. Only a measure gives a peak for each part, and the mix
   check reads it with its own rules.
3. **Each file of an export is a new span.** Each stem makes every plugin
   again, loads each state again and waits for the plugins again.
4. **Each writer hides its losses in its own way.** The interop writers
   show a pager that the next key closes. A writer stops at the first
   clip kind that it does not know.

The design gives one model:

- An offline span has a list of **needs**: its devices, the sound that
  paw or an extension makes for it, and the state of each instrument at
  its start. paw meets the needs apart from the kernel thread, shows
  them on the status row, and plays the span only when each need is met.
  A need that fails stops the span before it plays, with its name.
- A span gives what it **heard**: the peak of each part, and which parts
  the solo and the mutes silenced. The export and the mix check read the
  same record.
- An export of many files is **one span with many passes**: paw makes
  the devices once.
- Each writer gives a list of **losses**, in one record type, and paw
  puts the list in the quickfix list.

## 1. Findings and causes

"Confirmed" means that the code shows the cause, or that a run showed
it. "Guess" means that the code makes the cause likely, and no run
showed it.

| Symptom | Cause | Status | Fix |
| --- | --- | --- | --- |
| [P1] A new harmony part exports as silence, with no warning | (a) The utau handler of `render.before` waits in a loop: it pumps the engine and sleeps 10 ms, for at most `utau_render_timeout` (600 s) (`extensions/utau/init.lua:39-42`, `extensions/utau/lua/utau/init.lua:890-900` and `955-973`). Each handler runs under `paw.limit` (`runtime/lua/paw/events.tl:453-459`), and the limit stops it after 2 s of processor time (`runtime/lua/paw/limit.tl:136`, `263-276`). Then `render.tl:322-323` renders without the voice. | confirmed | F1, F5 |
| | (b) The parts stay "rendering 4 final" until `gR`. `rendered()` needs audio of quality 1 for each final phrase (`extensions/utau/lua/utau/init.lua:923-946`). The engine sends the audio of a phrase once: it marks the phrase as sent and does not send it again while the phrase stays in the layout (`extensions/utau/engine/PawUtau.Engine/RenderScheduler.cs:360-370`, `593-607`). The Lua handler drops audio when it finds no device for the part (`extensions/utau/lua/utau/init.lua:694-698`, the return when `vocal_device` gives nothing). One dropped message then holds the part in "rendering" until `gR` sings it again. Which drop happened is not known. | guess | F5 |
| | (c) A render gives no peak for each part. Only the measure reads the meters of the parts (`crates/paw-core/src/measure/mod.rs:296-340`). The export cannot say that a part with clips made no sound. | confirmed | F4 |
| [P2] A keyswitch articulation does nothing in an export | `downgrade` puts the keyswitch on the sample of its note, before the note (`crates/paw-model/src/attr_map.rs:347-400`). `:art.measure` puts it 0.5 beat before the note (`extensions/articulations/lua/articulations/measure.lua:23`, `54`), and there the articulations differ. Two causes fit: the plugin takes a keyswitch only before the sample of its note, or the key numbers of the map are an octave from the keys of the plugin. No run with MODO BASS 2 can tell, because the plugin is not on a test machine. | guess (two causes) | F6, F7 |
| | `:export clip x.mid` has no keyswitch notes: the MIDI writer uses `clip:played()`, which does not apply the map (`runtime/lua/paw/midifile.tl:1335-1346`). | confirmed | F6 |
| [P3] The bundled MODO BASS 2 map has wrong keys, and says nothing | The map uses keys of its own that the user must set in the Control tab (`extensions/articulations/articulations/plugins/ik-multimedia/modo-bass-2.art.toml:17-27`, `48-57`). Its field `checked` says "not checked with the plugin" (`:35`). paw keeps the field (`extensions/articulations/lua/articulations/maps.lua:300`) and nothing shows it. | confirmed | F7 |
| [P9] An export freezes the screen, and `<Esc>` stops it by accident | The kernel turn of `:export` does all of this before it returns: the handlers of `render.before` (the utau wait above), `await_loads`, the copy of the project, `build_render_engine`, which makes every plugin and loads its state on the kernel thread (`crates/paw-core/src/session/render.rs:489-541`, `739-790`, `crates/paw-core/src/sync/devices.rs:182-236`), and the waits for decodes and stretches (`render.rs:592-615`). ADR 0095 records the cost of the build in its consequences. No frame is presented during the turn. The keys typed during the turn run after it: the `<Esc>` that the user typed to close a float, which the frozen screen still showed, reaches normal mode, and the listener of `escape` stops the render (`runtime/lua/paw/render.tl:560-569`). | confirmed | F1, F8 |
| [P10] Stems take 32 minutes for 19 files of 40 s | Each file is one call of `render.render` (`runtime/lua/paw/export.tl:1746-1775`). Each call builds a new engine, makes each plugin and loads its state, and waits up to `settle` for its plugins (`render.rs:518-541`, `crates/paw-core/src/session/render/span.rs:435-460`). Each call also emits `render.before`, so the utau wait ran out once for each file. | confirmed | F3, F5 |
| [B1] A soloed part in a group renders silence; [B2] `<Space>mk` measures silence for it | The rule of the solo follows the outputs through the groups (`crates/paw-model/src/model/project_graph.rs:721-745`), and a probe with tones in nested groups renders and measures the soloed part (see "The probe" below). The parts that were silent in the review are samplers with keyswitched instruments of 13 s each. On that open, 24 samplers did not load (`no plugin clap:dev.paw.sampler here`). A span leaves out each device whose live load failed (`crates/paw-core/src/session/loading.rs:325-336`), and warns only after the render. A device that is busy after the settle time (5 s) plays as it is, with a warning (`span.rs:451-466`). The review shows both warnings (`paw sampler was still busy when the measurement went on`, `… did not load … the render leaves it out`). | guess, with evidence | F1, F4 |
| [B3] The mix check says "made no sound" for 20 samplers that play | The same cause as [B1]: the measure is a span with its own devices, and the hint reads the peaks of that span (`extensions/mixdiag/lua/mixdiag/rules.lua:539-573`). The hint also has its own test of the solo. | guess, with evidence | F1, F4 |
| Item 8: a render with a device that did not load, or with a solo that silences what is asked | The render warns after it ends (`render.rs:419-428`, `loading.rs:328-336`). A freeze refuses (`loading.rs:316-323`). Nothing tells the user that the mix has a solo. | confirmed | F1, F4 |
| [B11] `paw.api.measure` gives the share of a band in dB, and the README says a share | The code is right by its doc comment: "Share of the total energy, in dB (0 is all of it)" (`crates/paw-measure/src/analysis.rs:234-235`). The README does not give the unit (`extensions/mixdiag/README.md:165`, `262`). | confirmed | F10 |
| 951 item 3: "is not installed or did not load" hides the cause | A device whose load failed has no live instance, so it reads as `missing` (`crates/paw-core/src/session/devices.rs:213`). The problems list then gives one text for all causes (`runtime/lua/paw/qf.tl:1279-1284`). The reason of the load is in `Loads` and not in the view. | confirmed | F9 |
| 951 item 4: a render right after a failed open runs without the devices | `leave_out_failed` sets each failed device offline in the copy of the span (`loading.rs:325-336`). A restart that worked live clears the failure (`loading.rs:121-127`). A render before the restart has no instance and does not try to make one. | confirmed | F1 |
| [B7] The RPP export drops VST3 instruments and the list does not show it | The RPP writer writes a VST3 plugin only when it came from a REAPER project, because it needs REAPER's header (`extensions/interop/lua/interop/rpp/fx.tl:343-357`). A part with no written device gets no `FXCHAIN` (`rpp/export.tl:254-286`). The loss goes into the group "Plugins not written" (`rpp/export.tl:238-248`). The list is a pager of 30 rows with the groups in the order of first use, and the next key closes it (`runtime/lua/paw/formats.tl:217-230`, `runtime/lua/paw/views/help.tl:237-249`). The group of built-in devices came first and filled the page. | confirmed for the drop, guess for the hidden line | F11 |
| [B8] A subproject stops the RPP and DAWproject exports | Both writers send each clip that is not audio to the MIDI path (`rpp/export.tl:843-847`, `dawproject/export.tl:781`). A subproject clip has kind `nest`, and `clip_played` refuses it: "is not a MIDI clip: it plays no notes" (`crates/paw-core/src/session/played.rs:146-149`). | confirmed | F11 |

### The probe

A probe test (not committed) made three parts of tones: Horns in Brass
in Orchestra, Piano in Band, and Drums. Brass and Orchestra are buses.
Then it rendered and measured, on the dev build of main at f5d42e99:

| Case | Result |
| --- | --- |
| Render of the mix | peak 0.43 |
| Render with Horns soloed (two groups deep) | peak 0.18 |
| Render with Piano soloed (one group deep) | peak 0.18 |
| Measure of the mix, peak of each part | Horns -14.9 dB, Brass -14.9 dB, Orchestra -14.9 dB, Piano -14.9 dB, Drums -15.1 dB |
| Measure of Horns alone (`part =`, as `<Space>mk`) | -14.9 dB |
| An attribute map with keyswitches on Horns, then a measure | Horns -9.0 dB (the tone plays the keyswitch notes too) |
| The same map, Horns soloed, render | peak 0.35 |

So the rule of the solo and the meters of the parts are correct for
devices that load at once. The silence of [B1], [B2] and [B3] comes from
the devices of the span, not from the rule of the solo.

## 2. The design

### F1. An offline span prepares its needs apart, and plays only when each is met

What the user sees. `:export` returns at once. The screen draws, and
the keys work. The status row shows what the export waits for:

```text
export 0 of 1: getting ready, 12 of 30 devices, utau: Harm ES 4 phrases · <Esc> asks to stop
```

When each need is met, the render plays, as today:

```text
export 1 of 1: harm-es.wav 40% · about 0:20 left · <Esc> asks to stop
```

When a need fails, paw does not play the span. One message names the
first need, and the quickfix list has each one:

```text
export not started: paw sampler on Vln II did not load (it took more than 45 s), and 2 more: :copen lists them, missing=skip renders without them
```

```text
Needs of harm-es.wav
  paw://part/12/device/35  error  paw sampler on Vln II did not load: it took more than 45 s
  paw://part/48            error  utau on Harm ES: the engine stopped (libcuda.so not found)
  paw://part/49            error  utau on Adlibs: the engine stopped (libcuda.so not found)
```

`:export missing=skip …` plays without them, and the end of the export
says so:

```text
wrote mix.wav (5:25, peak -2.8 dB), without paw sampler on Vln II (it did not load): :copen lists it
```

What changes in the code.

1. **A span has a list of needs.** A new module
   `crates/paw-core/src/session/render/needs.rs` keeps a `Needs`
   record: one `Need` for each item that the span must have, each with
   a state.

   ```text
   Need     = Device(id) | Sound(file, rate) | Stretch(clip) | Provided(source, part)
   State    = Waiting | Working { done, total } | Met | Failed(why)
   ```

   `Device` is a device of the span's engine. `Sound` and `Stretch`
   replace the loops `await_decodes` and `await_stretches` that wait in
   a span (`render.rs:592-615`). `Provided` is the sound that an
   extension makes (F5).

2. **The span makes its devices apart.** The offline sync gives each
   device that can start apart a stand-in, as the live sync does
   (`sync/devices.rs:196-206`, today only when `!ctx.offline`). The
   span starts each device with `DeviceFactory::start`, `AT_ONCE` at a
   time, through the jobs beside the kernel thread (`LoadJobs`,
   `loading.rs:363-380`). It puts each made device in place of its
   stand-in in the span's engine. A device that cannot start apart (a
   built-in device, a Lua device) is made in the turn, as today: it is
   fast.

3. **The kernel turn of a render only starts the span.** `render_start`
   copies the project, selects the parts and the solo
   (`select_render_parts`), builds the engine with stand-ins and the
   needs, and returns. It does not call `await_loads`, and it does not
   call `leave_out_failed`. The upkeep `Render` (and `Measures` for a
   measure) looks at the needs on each turn, starts the next loads, and
   ends the preparation. Then the render thread starts, as today
   (`Jobs::beside`). `render.status` gets `stage = "preparing"` and
   `needs = { met, total, waiting = { {what, part} } }`.

4. **A device whose live load failed is made again for the span.** The
   live failure can come from the queue (TASK-951) and not from the
   plugin. The span tries its own instance, and fails with its own
   reason. `leave_out_failed` goes. `refuse_failed_loads` (freeze)
   becomes a need of the freeze span too.

5. **Each need fails with a reason, or the span waits.** A device has
   the limits of its helper (`CREATE_LIMIT` 45 s, `STATE_LIMIT` 30 s,
   `crates/paw-plugins/src/sandbox/mod.rs:86-95`), counted from its own
   start, not from the start of the queue. `settle` stays: it is the
   most time to wait for a plugin that is made and still busy
   (`Ask::Start`, ADR 0111). A provider fails when it says so (F5).

6. **The default is to stop.** A span with a failed need does not play.
   The render option `missing` takes `stop` (the default) or `skip`.
   With `skip`, the span plays without the failed needs, and the result
   lists them in `left_out`, as today. `:export` passes `missing=` from
   its words. A measure takes `missing` too. The mix check uses `stop`.

7. **The solo is a need too.** When the span is of the mix (no
   `parts=`) and the project has a solo, the plan and the end of the
   export say `with Horns 1-2 soloed`. When the soloed parts have no
   clips in the span, the span stops: `nothing to export in bars 33-36:
   Vln I is soloed and has no clips there`.

Why this design. The needs come from one place, so a render, a measure,
a stem, a freeze, a bounce and a glue get the same rules. The kernel
already makes plugins apart for the live engine, with limits, reasons
and jobs. The span uses that path, and the kernel thread never blocks on
a plugin. A failed need stops the span before it plays, so no file of
silence exists.

Options looked at:

- Render with the live devices, as REAPER does. The span then has no
  second instance, no second load and no settle. But live playback stops
  during each render and each measure, and a device must move between
  two engines on the audio thread. paw renders in the background today,
  and the mix check measures while the user plays. Not chosen now. The
  needs model does not stop a later change to this.
- Keep the build in the turn and present frames during it (ADR 0220).
  The screen draws, but the keys still wait for the turn, and a plugin
  that hangs still blocks the kernel thread. Not chosen.
- Warn and go on, as today, with a clearer warning. The file is still
  silence. Not chosen.

### F2. A handler of `render.before` does not wait

What the user sees: no error "a handler of `render.before` ran for more
than 2 s". The export waits for the voices on the status row (F1).

What changes. `render.before` stays an event that tells listeners that a
span starts. Its handlers run under the normal limit. The docs of the
event say that a handler must not wait, and that sound that an extension
makes is a need (F5). The mix check stops its own emit of
`render.before` before a measure (`extensions/mixdiag/lua/mixdiag/init.lua:100-104`),
because the needs of the measure come from the providers.

### F3. One export of many files is one span with many passes

What the user sees. `:export stems` gets ready once, then writes each
file. The status row counts the files:

```text
export 4 of 19: Synth Bus.wav 30% · about 6:10 left · <Esc> asks to stop
```

Expected time for 19 stems of 40 s: one preparation and 19 passes of
40 s of music, in place of 19 preparations. In the review, each file
took about 100 s (32 minutes for 19 files), and the preparation was most
of it. The share of the preparation is an estimate: no log gives the time of each stage.

What changes.

1. `paw.api.render_start` takes a batch: `{ files = { { path, opts }, … } }`.
   The options that change the engine (the sample rate, the threads)
   must agree in a batch. The options of a pass (the parts, the tap,
   `returns`, the start and end, the gain, the format) can differ.
2. The kernel prepares one span for the union of the passes: one engine,
   one list of needs, one `settle`.
3. For each pass, the span's mirror brings the project of that pass
   (`select_render_parts` on a copy). The mirror keeps each device by its
   id, so a pass changes only the solo, the mutes and the routes. Then
   the engine stops each voice, goes to the start of the pass, and plays
   silent blocks until each device rests (`Device::resting`,
   `crates/paw-engine/src/device.rs:137`), at most the tail of the
   span. Then the pass plays and writes its file.
4. `render.progress` and `render.done` name the pass (`index`, `total`).
   `runtime/lua/paw/export.tl` gives one batch in place of its queue of
   renders (`start_next`).
5. A set of stems that needs the gain of its mix (`gain_sets`) renders
   the mix as the first pass.

Why. The cost of a stem today is the cost of the plugins, not of the
music. A pass on the same engine gives the same sound as a new engine.
Only a plugin that plays at random differs, and the stems plan names
such plugins already.

Options looked at: one pass that taps each stem at its group. The stems
of `tap=groups` hear their returns and the compressors of their groups
alone, so one pass cannot give them. Not chosen. A kept engine between
two exports or measures: faster again, but it keeps a second copy of
every plugin in memory. It is a question for the owner (Q4).

### F4. A span says what it heard

What the user sees. The end of the export names each part with clips in
the span that made no sound. It is a warning and an entry of the
quickfix list:

```text
wrote harm-es.wav (0:30, peak -120.0 dB): Harm ES made no sound with 4 clips in bars 89-100: :copen lists it
```

The mix check gives the same hint from the same record. When a part is
soloed, it names only the parts that the solo leaves audible.

What changes.

1. The span reads the peak of each part's slot on each block, as the
   measure does today (`measure/mod.rs:320-340`). The code moves into
   `Span::play`, so a render and a measure share it.
2. `RenderResult` and the result of `paw.api.measure` get
   `parts = { { id, peak, clips, heard } }`. `peak` is in dBFS. `clips`
   is the count of clips in the span that play (not muted). `heard` is
   false for a part that the solo or a mute silences, by the rule of the
   project graph (`project_graph.rs:721-745`). They also get
   `soloed = { ids }`.
3. `runtime/lua/paw/export.tl` adds a warning for each part with
   `heard`, `clips > 0` and a peak under -100 dBFS. The mix check rule
   `no_sound` reads the same fields and drops its own test of the solo.

Why. The export knew nothing that the measure knew. One record from the
kernel gives both the same answer.

### F5. Sound that an extension makes is a need: the utau provider

What the user sees. `:export` of a new harmony part waits for its
phrases on the status row (F1). A part that stays "rendering" gets its
phrases asked for again, as `gR` does. When the engine is not there or
fails, the export stops and names it.

What changes.

1. A new function `paw.render.provide(name, provider)`. The provider is
   a Teal record with two functions:

   ```text
   pending(span): {Pending}   -- cheap: what the span still waits for
   ensure(span)               -- start the work that the span needs
   Pending = { part, what, state = "working" | "failed", why }
   ```

   `span` is `{ start, end, parts }` in beats. The kernel calls `ensure`
   once when the span starts to prepare, and `pending` on each turn of
   the preparation. An empty list is met.
2. The utau extension registers a provider in place of its handler of
   `render.before`. `pending` lists each vocal part in the span that is
   not `rendered()`, with the count of its phrases. `ensure` syncs the
   parts, and for each part whose final phrases have no audio, it asks
   the engine to sing them again (the path of `gR`). The engine pump
   stays on its timer: nothing waits.
3. A provider that says `failed` fails its need, with its `why`. A
   provider with no change of its list for `utau_render_timeout`
   (counted on the clock of the session) fails with "no progress for
   600 s".
4. The engine side of "rendering 4 final" (the audio that does not
   arrive) is a fault in the utau engine. TASK-949 owns the utau engine.
   The provider makes the export safe whatever that cause is.

Why. A wait inside a handler blocks the kernel thread and hits the
limit of handlers. A provider is polled, so the screen draws and the
limit does not apply. An extension describes what it waits for, and the
core decides when the span plays.

### F6. A keyswitch reaches the instrument in a render and in a MIDI file

What the user sees. A render with Slap sounds as Slap. `:export clip
x.mid` holds the keyswitch notes:

```text
exported 33 notes and 4 keyswitch notes of the map MODO BASS 2 to bass-slap.mid
```

What changes.

1. The attribute map gets `lead`, in ms (default 0). `downgrade`
   (`attr_map.rs:347`) puts each keyswitch of an articulation `lead` ms
   before its note. A note that starts at the start of a span gets its
   keyswitch in a pre-roll: the span plays `lead` ms before its start
   and drops those frames, as it drops its latency (`span.rs:264`).
   The chase of the articulation in force at the start
   (`paw-engine/src/launch.rs:362-372`) goes on the first frame of the
   pre-roll.
2. A map file can set `lead`. `:art.lead 20` sets it for the map of the
   part.
3. The MIDI writer applies the map of a part when it writes its notes:
   the notes and the keyswitches that the instrument gets. The word
   `keyswitches=off` writes the notes only. The attribute stays in its
   meta event, as today (`midifile.tl:446-453`).

Why. `:art.measure` (0.5 beat ahead) gives each articulation its own
sound, and the render (on the same sample) does not. A lead is what a
player does on a keyboard. The MIDI file of a part must play the same
in another program.

### F7. A map says if its keys work with the plugin

What the user sees. The binding of a map that nobody checked says so:

```text
MODO BASS 2 (factory keys): 6 articulations, Finger by default; its keys are not checked with the plugin: :art.verify checks them
```

`:art.verify` renders one note for each articulation of the map with
the part's instrument (as `:art.measure` does) and compares the files.
It also renders each pair again with a lead of 20 ms and with each key
an octave up, to find the cause:

```text
art.verify: Slap sounds as Finger in MODO BASS 2; with each key an octave up it differs: :art.shift +1oct fixes the map
art.verify: the 6 articulations of MODO BASS 2 sound different: the map is checked
```

What changes.

1. `articulations` shows `checked` when it binds a map and in `K`.
2. A new command `:art.verify` in `extensions/articulations`. It keeps
   its result in the part's `meta.articulations.verified` (the plugin,
   its version, the date, the result), and the binding shows it.
3. The bundled MODO BASS 2 map takes the factory keys that the reviewer
   read in the Control tab. The keyswitches are Finger C#0, Pick D#0 and
   Slap F#0. The held keys are Hammer-on C0, Ghost A#-1 and Harmonics F0.
   The controllers are the mute CC 9, Pluck position CC 3 and Legato
   slide CC 65. Its `checked` says "keys read from the Control
   tab, not verified by sound".

Why. The cause of [P2] is a guess, and no test machine has MODO BASS 2.
`:art.verify` finds the cause on the machine of the user, for any
plugin, and turns the text "not checked" into a fact.

### F8. `<Esc>` asks before it stops an export

What the user sees. With an export that runs, `<Esc>` in normal mode
with nothing else to cancel asks:

```text
stop the export? 3 of 19 files are written, and they stay (y/n)
```

`y` stops it. Any other key keeps it. `:export.cancel` stops it at once,
as today.

What changes. The listener of `escape` in `runtime/lua/paw/render.tl:560-569`
asks with `paw.ui.input` for a render of an export, and stops a short
render (a preview, a glue) at once, as today. The status row says
`<Esc> asks to stop`.

Why. With F1 the screen no longer freezes, so most accidents go. But an
export of 30 minutes is too much to lose for one key. Only `y` stops it.
By ADR 0217, a question that a key opens takes the next key, so a second
`<Esc>` typed ahead answers no. The owner decides it (Q1).

### F9. A device that did not load says why

What the user sees. The problems list and `K` give the reason of the
load and the fix:

```text
paw sampler on Vln II did not load: it took more than 45 s; :device.restart tries again
```

What changes. `DeviceView` gets `status = "failed"` and `why` from
`Loads` (`loading.rs:79-84`), and `missing` stays for a kind that is not
installed. `qf.tl:1279-1293` uses them and gives the restart fix. The
words of the reason (for example the time in the queue) come from
TASK-951, which owns the queue.

### F10. The README of the mix check gives the unit of the share

`extensions/mixdiag/README.md:165` and `:262` say that `share` is in dB
of the whole energy: 0 dB is all of it, -10 dB is a tenth. The code does
not change.

### F11. Interop writers write VST3 plugins and subprojects, and list each loss

What the user sees.

```text
wrote song.rpp; 2 parts lose their instrument (Drums, Lead Vocal) and 31 more things are not carried over: :copen lists them
```

The quickfix list puts the errors first, and `]q` goes to each device or
clip.

What changes.

1. ADR 0229: a typed list of losses for each writer (F12).
2. The RPP writer writes a VST3 plugin made in paw. It builds REAPER's
   header from the plugin's class id, its name, its file and its ports,
   and the state with `vst3_state_to_reaper` (`rpp/fx.tl:347`). When the
   state cannot be written, it writes the plugin with no state and lists
   "written without its settings". A test of the release tier opens the
   file in a real REAPER (skill `reaper-dev`).
3. A Lua device (utau) and a built-in device on a part with no other
   instrument are an error loss: "Lead Vocal: utau is not written: the
   track plays nothing in REAPER".
4. A subproject clip (kind `nest`) is written as an audio clip of its
   block. A frozen block uses its freeze file. Another block is rendered
   with `paw.render({ block = clip })`, as a pass of the export's span
   (F3). The loss list says "Toll: the subproject is written as audio
   (Toll.wav)", with the level `info`.

### F12. Each writer lists what it leaves out, in the quickfix list

What changes (ADR 0229).

1. A record `paw.formats.Loss`:

   ```text
   Loss = { level = "error" | "warning" | "info", group, what, why,
            part?, device?, clip? }
   ```

   `error`: a part or clip sounds different or plays nothing in the
   file. `warning`: a device, a lane or a setting that changes the sound
   is not written. `info`: something is written in another form.
2. `paw.formats` `export` returns `{ said, losses }`. The interop
   `Report` (`extensions/interop/lua/interop/report.tl`) makes the
   records. The MIDI writer (`midifile.tl:155-164`, `1422-1430`) and `:export` of
   sound (its `left_out` and the parts of F4) make them too.
3. `formats.tl` `say` puts the losses in the quickfix list, with the
   title `what song.rpp leaves out`, sorted by level, each with the
   address of its part, device or clip. The message names the count of
   each level and the first error. The pager goes.

Why. One record lets every writer say the same thing in the same place.
The quickfix list stays after the next key, `]q` goes to each item, and
`:colder` finds it again.

## 3. Contracts

| Contract | Change | ADR |
| --- | --- | --- |
| `RenderOpts` (Rust, `paw.render` options) | `missing = "stop" \| "skip"` | 0228 |
| `paw.api.render_start` | a batch: `{ files = { { path, opts } } }` | 0228 |
| `paw.api.render_status`, `paw.render.status` | `stage = "preparing"`, `needs` | 0228 |
| `RenderResult`, the result of `paw.api.measure` | `parts = { { id, peak, clips, heard } }`, `soloed` | 0228 |
| events `render.progress`, `render.done` | `index`, `total` of the pass | 0228 |
| `paw.render.provide(name, provider)` | new | 0228 |
| `render.before` | a handler must not wait (no change of shape) | 0228 |
| attribute map (saved in `devices.chain`) | `lead` in ms | 0228 |
| `DeviceView` (`paw.api.device_get`) | `status = "failed"`, `why` | 0228 |
| `paw.formats` export result | `losses = { Loss }` | 0229 |
| interop pager of losses | replaced by the quickfix list | 0229 |

The ADRs are in `.orchestrator/pending-arch/0228-an-offline-span-prepares-its-needs-apart-and-plays-only-when-each-is-met.md`
and `.orchestrator/pending-arch/0229-each-writer-lists-what-it-leaves-out-in-the-quickfix-list.md`.
ADR 0228 amends ADR 0111 (the render waits for its plugins) and ADR 0171
(a measurement plays its span as a render does).

## 4. Tests

Each test is sealed and steps the clock. The stub plugins of
`paw-plugins` and the hold of a load (`sandbox.hold`, `LoadTest` in
`crates/paw-core/src/session/loading/load_test.rs`) give the slow and the
failed device.

| Fix | Test that guards it | Test that would have caught the bug |
| --- | --- | --- |
| F1 | Rust, `session::render::needs`: a table of spans (a device made, a device that fails, a device held, a provider that waits, a provider that failed) against the state of the needs and if the span plays. | Lua, `tests/export_sound.lua`: a device that a test holds. `:export x.wav` with real keys returns, `:t2` moves the cursor during the preparation, and the status row says `getting ready`. On the old code the turn blocks. |
| F1 | Lua: a device that fails to load. `:export x.wav` stops with the message and a quickfix entry, and no file is written. `missing=skip` writes the file and names the device. | The same test: the old code writes the file and warns after. |
| F1 | Lua: a live load that failed, then a render. The span makes its own instance and the render has sound. | 951 item 4. |
| F2 | Lua: a provider whose list empties after three turns. The export waits, then renders. No handler error shows. | [P1] and [P10] errors. |
| F3 | Rust: a stub plugin that counts its instances. A batch of 5 stems makes one instance of each device. Lua: the stems of a batch add up to the mix (the test of ADR 0218 on the batch). | [P10] |
| F4 | Lua: a part with a muted instrument device and clips. The export names it in a warning and the quickfix list. A soloed part in a nested group is heard, and `soloed` names it. | [P1] (c), [B1], [B3] |
| F5 | `extensions/utau/tests.lua` with the fake engine: a part with final phrases and no audio. `pending` lists it, `ensure` asks again, the audio arrives, the list is empty. An engine that is not there fails the need with its reason. | [P1] |
| F6 | Lua, `tests/attr.lua`: a Lua instrument that takes a keyswitch only on a sample before its note. With `lead = 0` the note plays the old articulation, with `lead = 2` the new one. A render from a start that is on a note plays the right articulation. `:export clip` writes the keyswitch notes. | [P2] |
| F7 | `extensions/articulations/tests.lua`: `:art.verify` with a Lua instrument that ignores one key: it names that articulation. The binding of a map with `checked` shows it. | [P3] |
| F8 | Lua with real keys: an export in the background, `<Esc>` asks, `n` keeps it, `<Esc>` `y` stops it, `:export.cancel` stops at once. | [P9] |
| F9 | Lua: a device whose load fails. The problems list has the reason and the restart fix. | 951 item 3 |
| F11 | `extensions/interop/tests_rpp.lua`: a stub VST3 made in paw is in the `FXCHAIN` with its state, and reads back with the importer. A subproject clip is an audio item. `tests_dawproject.lua`: the same subproject. | [B7], [B8] |
| F12 | Lua: an RPP export with a Lua device and a built-in device. The quickfix list has an error and a warning with addresses, in that order. | [B7] list |

## 5. The build plan

Each step is one commit. "Builder" is `paw-builder`, "worker" is
`paw-worker`.

| Step | What | Files | Agent | Size |
| --- | --- | --- | --- | --- |
| 1 | The span reads the peaks of the parts. `parts` and `soloed` in the render and measure results. The export warns of a silent part. `no_sound` reads the record. | `session/render/span.rs`, `measure/mod.rs`, `session/render.rs`, `runtime/lua/paw/export.tl`, `extensions/mixdiag/lua/mixdiag/rules.lua` | builder | M |
| 2 | `Needs` and the preparation of a span apart: stand-ins in the offline sync, loads through `LoadJobs`, the upkeep, `stage = "preparing"`, `missing=`. No `leave_out_failed`. | `session/render/needs.rs` (new), `session/render.rs`, `session/offline.rs`, `session/loading.rs`, `sync/devices.rs`, `session/upkeep.rs` | builder | L |
| 3 | Sounds and stretches as needs: the loops of a span that wait go. | `session/render.rs`, `session/stretching.rs`, `session/media` | builder | M |
| 4 | `paw.render.provide`, the poll of providers, the status row, the refusal message and its quickfix list. `render.before` docs. | `runtime/lua/paw/render.tl`, `runtime/lua/paw/statusline.tl`, `runtime/lua/paw/export.tl`, `docs/reference/export.md` | builder | M |
| 5 | The utau provider in place of the handler. | `extensions/utau/init.lua`, `extensions/utau/lua/utau/init.lua`, `extensions/utau/tests.lua` | worker | M |
| 6 | The batch: one span, many passes. `export.tl` uses it. | `session/render.rs`, `session/render/job.rs`, `sync/mirror.rs`, `runtime/lua/paw/export.tl` | builder | L |
| 7 | `<Esc>` asks before it stops an export. | `runtime/lua/paw/render.tl`, `runtime/lua/paw/export.tl` | worker | S |
| 8 | `lead` in the attribute map, the pre-roll of a span, keyswitches in MIDI files. | `crates/paw-model/src/attr_map.rs`, `session/render/span.rs`, `runtime/lua/paw/midifile.tl` | builder | M |
| 9 | `:art.verify`, `checked` on binding, the MODO BASS 2 map. | `extensions/articulations/` | worker | M |
| 10 | `status = "failed"` and `why` in `DeviceView`, and the problems text. | `session/devices.rs`, `runtime/lua/paw/qf.tl` | worker | S |
| 11 | `paw.formats.Loss`, the quickfix list of losses, the MIDI writer and `:export` of sound on it. | `runtime/lua/paw/formats.tl`, `runtime/lua/paw/midifile.tl`, `extensions/interop/lua/interop/report.tl` | builder | M |
| 12 | VST3 plugins made in paw in the RPP, subprojects as audio in RPP and DAWproject. | `extensions/interop/lua/interop/rpp/fx.tl`, `rpp/export.tl`, `dawproject/export.tl` | builder | L |
| 13 | The unit of the share in the README of the mix check. | `extensions/mixdiag/README.md` | worker | S |

Order: 1, then 2 to 4 (the needs), then 5 and 6. Steps 7 to 13 do not
need the needs and can go in parallel. Step 12 needs step 6 for the
render of a subproject, and step 11 for its losses.

## 6. Questions for the owner

1. **`<Esc>` during an export.** (a) `<Esc>` asks, and `y` stops it
   (recommended). (b) `<Esc>` stops it at once, as today. (c) Only
   `:export.cancel` stops it. Recommendation: (a). The key rule says that
   `Esc` cancels, and the question keeps one key from a loss of 30 minutes.
2. **A render that cannot get a device.** (a) It stops before it plays,
   and `missing=skip` goes on (recommended). (b) It goes on and warns,
   as today. Recommendation: (a), because a file of silence is the fault
   of both reviews.
3. **A subproject in RPP and DAWproject.** (a) An audio clip of the
   block (recommended). (b) Its parts as a folder of tracks, with their
   devices. Recommendation: (a) now: it always plays the same. (b) can
   come later as an option.
4. **Keep the engine of a span between two exports or measures.** It
   saves the preparation of the next one, and it keeps a second copy of
   each plugin in memory (gigabytes for an orchestra of samplers).
   Recommendation: no, only within one export (F3), and an option later.

## 7. Overlaps with the other designs

- TASK-951 (load and save): the queue, the 45 s limit that counts
  the time in the queue, and the race of the sampler at open. The design
  of TASK-948 covers only the span's own devices and the text of F9. The reason
  text of a failed load comes from TASK-951.
- TASK-949 (utau): the engine does not send the audio of some final
  phrases. F5 asks again and names the part, and the engine fix is
  TASK-949's.
- TASK-950 (windows, feedback, keys): F8 changes what `<Esc>` does while
  an export runs. The status row text of F1 and F3 uses the status line
  that TASK-950 designs.
