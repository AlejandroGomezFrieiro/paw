# Benchmarks and stress tests

Scripts that measure this DAW, the same workloads on Tracktion Engine, and
tools that try to break the DAW. Results and the comparison are in
[RESULTS.md](RESULTS.md). The processor time of paw while it plays,
against REAPER, Ardour and LMMS, is in [DAWS.md](DAWS.md), with its
harness in [daws/](daws).
The speeds that the media design rests on (stretch, decode, hash,
`stat`) are in [media.md](media.md), with its harness in [media/](media).
[profile.md](profile.md) tells how to profile paw in a terminal, with
its scripts in [profile/](profile). It measures the latency of each key,
the processor time, the frames, the allocations and the memory.

[response.md](response.md) gives the baseline of the response of keys
and of the cost of the terminal on one song, and tells how to run it.

## Run the benchmarks

```sh
nix develop -c bench/build.sh                # the release paw that the benchmarks measure
bench/tracktion/build.sh                    # optional: Tracktion Engine and its driver
nix develop -c bench/run.sh <name>          # full matrix, both engines → bench/results/<name>.jsonl
nix develop -c bench/run.sh <name> quick    # smaller sizes
REPS=5 nix develop -c bench/run.sh <name>   # more repetitions (default 3; tables show the median)
```

`bench/tracktion/build.sh` clones Tracktion Engine (with JUCE) into
`third_party/`, which git ignores, and builds `te_bench` in a `nix-shell` of
its own (`bench/tracktion/shell.nix`). `run.sh` skips Tracktion if it is not
built. Everything runs with `XDG_*` and, for Tracktion, `HOME` pointed into
`$BENCH_TMP` (default `/tmp/paw-bench`), so neither program touches your real
configuration, caches or recordings.

Each script prints one JSON line per run. `summarize.lua` turns a results file
into Markdown tables:

```sh
./target/release/paw --clean --no-plugins -l bench/summarize.lua bench/results/<name>.jsonl
```

## What each number means

All times are wall-clock milliseconds on one machine. The DAW renders on one
thread. Unless stated, 48 kHz, blocks of 512 frames, 120 BPM, 4/4.

| Script | Workload | Numbers |
| --- | --- | --- |
| `render.lua <parts> <audio\|midi> <fx> <automation> [bars] [threads]` | N parts, 16 bars (32 s). Audio: one 2 s clip per bar from the same WAV. MIDI: per bar a 4-note chord and 8 eighth notes into the built-in `synth`. `fx`: a `delay` after it. `automation`: a volume lane with a point per bar. | `render_ms` time of the whole render loop, with the write of the file; `processing_ms` the engine alone; `realtime_x` audio seconds per second; `block_p50/p99/max_ms` per 512-frame block, against a budget of 10.7 ms. |
| `blocks.lua <parts> <kind> <fx> <automation> <buffer> <seconds> [edit\|play] [threads]` | Real-time playback on the null backend, which calls the engine on a real-time clock. With `edit`, a clip move and a volume change every 20 ms. Tracktion (`te_bench blocks`) plays the same project through its hosted audio device, which it calls back to back rather than on a clock. | Per callback: `budget_ms` (buffer / rate), `p50/p99/p999/max_ms`, and `max_load` = worst / budget (above 1 would be a dropout on a real device). From the engine's own histogram (four buckets per octave, so quantiles are within 19%; the maximum is exact). |
| `edit.lua clips <n> [nosync]` | Add n clips, move each, delete each, each a turn of its own (call, sync to the engine, undo step); then undo and redo everything. With `nosync`, without the sync to the engine: what Tracktion's `edit` measures, since Tracktion rebuilds its playback graph later on its message loop. | Totals per phase; `*_first_ms` / `*_last_ms` the mean per edit over the first and last tenth: a ratio well above 1 means edits slow down as the project grows. |
| `edit.lua notes <n> [nosync\|sync] [list]` | Add n notes to one clip one at a time, then move each, then delete each, with the calls for one note, as the piano roll does. With `list` (and on builds from before those calls), a move reads the notes, changes one and writes them all back. | As above. |
| `edit.lua scale <parts>` | One edit (a volume, a clip move, a note added), undo and redo, in a project of N synth parts with a delay each. | Median ms per edit, with the sync to the engine; `note_add_p90_ms` and `note_add_max_ms` for the spread of a note edit. |
| `edit.lua stacks <n>` | One 16-bar MIDI clip and n-1 linked copies, each with the same stack of four modifiers. Then 50 changes of entry 3 on one copy, and 50 changes of entry 3 on each copy to one new value. Each change is one turn. | Median and largest ms of each change. The sync runs one stack one time for all copies with the same stack, and runs only the entries from the changed entry to the end. |
| `edit.lua turn <parts>` | The end of a turn alone (the kernel's `close_turn` and the undo step), with nothing changed and after one volume edit, in a project of N synth parts. Each request of a connection pays it once. | Median and largest ms of each. |
| `saveload.lua <parts> <clips>` | N parts, each a synth, a delay and `clips` one-bar MIDI clips of 12 notes. | `save_ms`, `load_ms` (load includes the rebuild of the engine), `file_bytes`. |
| `memory.lua project <parts> <clips> <steps>` | The same project, then `steps` one-note edits as undo steps. | Resident memory (kB) after building and after the undo history. |
| `memory.lua bigclip <notes> <steps> <adds>` | One clip of many notes, `steps` one-note changes as undo steps, all undone and redone, then `adds` notes added one by one. | `history_bytes_per_step` (what the undo history holds for each step), `rss_kb_per_step`, `edit_p50_ms` (the change, the sync to the engine and the step), `undo_ms_per_step`, `redo_ms_per_step`, `adds_per_second`. |
| `memory.lua churn <rounds>` | Build, edit, undo, render, save and load the same project over and over. | Resident memory per round; `growth_kb_per_round` over the second half (near 0 when nothing leaks). |
| `memory.lua play <frames> [width] [height]` | The demo song plays in a loop on the null backend, which the script starts. The terminal frame is drawn whole once, then `frames` times with only its live parts (the playhead, the meters, the status line), each 5 ms after the last, as the terminal draws it while a song plays. Run as `paw --clean --no-plugins -l bench/memory.lua play 3000`; `run.sh` runs it. | Resident memory at each tenth of the frames; `growth_kb_per_1000_frames` over the second half. It is near 0 when nothing leaks. A frame that keeps a buffer of cells gives more than 100 000 kB. |
| `memory.lua longclip <seconds>` | One stereo clip of `seconds` (1500 is 25 minutes), written as a WAV file one second at a time, decoded into the media store by a render of its first beat, then rendered whole. Run as `paw --clean --no-plugins --audio null -l bench/memory.lua longclip 1500`. | `rss_idle_kb`, `peak_decode_kb` (the peak from the clip to its decode), `peak_render_kb` (the peak of the whole render), `rss_after_kb`, `render_ms`. A render that keeps the clip resident gives about 590 000 kB more after it. |
| `redraw.lua [parts] [frames]` | Drawing the terminal UI: N parts (a synth, eight one-bar MIDI clips, a volume lane on every third), then `frames` full redraws through `ui_snapshot` with the arrange view alone (150×45 and 80×24) and with the mixer, device panel and piano roll open (150×45 and 100×30). Run as `paw --clean --no-plugins -l bench/redraw.lua`. | `p50_ms` and `max_ms` per frame, for each layout. |
| `roll_sung.lua [notes] [reps]` | A clip of a part with a singer, N notes with lyrics (default 2 000), in the piano roll alone at 120 by 40 with the phoneme row, the velocity, the note line and the lane of a parameter. Each run is one key through the input of the kernel: `j`, `l` and `w`, then `l` with the keys on the phoneme row and on the lane of the parameter. Run as `paw --clean --no-plugins -l bench/roll_sung.lua`. | `minstr_median`, `minstr_min` and `minstr_max`, millions of instructions of the kernel thread over `reps` runs, without the whole frame that `input_keys` draws first; `calls`, the calls into Lua of the last run (`render` is a whole frame, `moved` a frame of the move alone). |
| `selection.lua [clips] [reps]` | N clips of 20 notes each, ten clips to a part, in the arrange view. Each run is one key with its prompt and one frame: `g/` on a set of three clips, `s` on a range of four bars, `g/` on a set of 20 notes in the piano roll. One more line gives a query of every note of the project, for comparison. Run as `paw --clean --no-plugins -l bench/selection.lua`. | `cpu_ms_median`, `cpu_ms_min` and `cpu_ms_max` of the kernel thread over `reps` runs; `clips_read`, the clips that the query of the key reads, which does not change with the load of the machine. |
| `notes.lua [notes] [reps]` | One MIDI clip of N notes (default 10 000). Each run is one read of the notes as tables: `clip_notes` (all notes), `clip_notes` with a range (one eighth of the clip, with the places of the notes) and `clip_played`. Run as `paw --clean --no-plugins -l bench/notes.lua`. | `cpu_ms_median`, `cpu_ms_min` and `cpu_ms_max` of the kernel thread over `reps` runs (default 50), and the load average. |
| `note_set.lua [notes] [reps]` | One MIDI clip of N notes (default 10 000) open in the piano roll. Each run is one key with its prompt and one frame: `g/` on a set of all the notes, and `g/` on a set of one eighth of them. Run as `paw --clean --no-plugins -l bench/note_set.lua`. | `cpu_ms_median`, `cpu_ms_min` and `cpu_ms_max` of the kernel thread over `reps` runs; `set_notes`, the notes of the set, which does not change with the load of the machine. |
| `devices.lua [parts] [seconds] [kind...]` | N parts of audio rendered on one thread, without effects and then with one instance of each built-in effect on every part (with settings that keep it busy). | `processing_ms` per render (best of three); `core_percent`, one instance's share of one core in real time. |
| `quality.lua [parts] [seconds] [rounds] [kind]` | N audio parts with one device each (default a `saturation` at 4x; `none` for no device). The song plays live on the null backend on one thread, with `paw.opt.quality` at `full` and at `edit` in turn. A build without edit quality measures `full` only. Run as `paw --clean --no-plugins --audio null -l bench/quality.lua`. | `audio_core_percent`: the processor time of the audio thread from `/proc/self/task/*/schedstat`, as a percent of one core. `mean_ms` and `p99_ms`: the engine's own time per block, against `budget_ms`. |
| `meters.lua [parts] [seconds] [rounds]` | N audio parts (default 64) without devices. The song plays live on the null backend on one thread, with `paw.opt.strip_meter` at `peak`, `rms` and `lufs` in turn, for `rounds` rounds. Run as `paw --clean --no-plugins -l bench/meters.lua`. | `audio_core_percent`: the processor time of the audio thread from `/proc/self/task/*/schedstat`, as a percent of one core. `mean_ms` and `p99_ms`: the engine's own time per block, against `budget_ms`. |
| `cargo bench -p paw-engine --bench regions -- <regions> [backward]` | One part, one clip cut into N audio slices of a quarter beat each, given out of order. The two slices under the playhead are the same for each N, so the time per block shows what the other slices cost. With `backward`, each slice plays backwards. | `median_ns`, `min_ns` and `max_ns` of the mean time per block of 128 frames, over 400 rounds of 40 blocks. |
| `cargo bench -p paw-engine --bench midi_lateness -- [notes]` | N notes, 50 ms apart, that are stamped from 200 ms ahead. They go out of the MIDI output to a port of paw's own MIDI input, through the ALSA sequencer. It needs the sequencer and makes only its own ports. | `early_median_ns`, `early_max_ns`, `late_median_ns` and `late_max_ns`: how early or late each note arrives against its stamp. `arrived` gives how many notes arrived. |
| `bench/nest.sh [out]` (runs `cargo bench -p paw-core --bench nest_expand -- <count> <notes> <reps>`) | The planned nest clips: 100 and 1 000 copies of an 8-bar clip of 96 or 384 notes, end to end on 10 synth parts. `place`: the copies synced as plain clips. `expand`: the copies made from the nest clips. `expand+sync`: both. `edit plain`: one note of one plain clip changed. `edit nest`: one note of the nest changed, so each copy is made again and synced; the copies share one compiled list of events. `edit nest cut`: the same, with each window that starts 4 beats into the nest. `edit nest sync`: `edit nest` without the time to make the copies. On cores 16-23, under a lock. Results: `results/nest-2026-11-21.jsonl` (before the copies shared their events) and `results/nest-2026-11-22.jsonl`. | `cpu_ms_median`, `cpu_ms_min`, `cpu_ms_max`: the processor time of the thread, over the repetitions, with the load average. |
| `profile/response.py keys [--song large\|small] [--reader fast\|slow] [--samples N]` | The keys of four classes in the arrange view of a song: motion (`j`, `k`), selection (`j`, `k` after `v`), paste (`p`) and undo (`u`). Each class runs while the song stops and while it plays, with the keys of paw and with Lua mappings of the same keys. The terminal reads fast or slowly. See [response.md](response.md). | For each sample: `input_ms`, `kernel_ms`, `write_ms` and `visible_ms` (a proxy: the last byte of the frame at the terminal). The instructions and the processor time of the kernel thread and of the writer thread, and the bytes. For each class: the frames that the kernel drew, the frames that the terminal got, and the difference (`superseded`). |
| `profile/response.py cost [--song large\|small] [--secs N]` | Four modes, in the terminal and headless: idle, playback, a recorded take with safety copies, and scroll keys. See [response.md](response.md). | For each thread: the processor time, the instructions and the wake events. The bytes, the frames, the resident memory and the xruns. |
| `idle.lua [seconds]` | Eight synth parts. Each setup lets `seconds` (default 60) of the manual clock pass: the arrange view at rest, safety copies each 60 seconds, a frontend that watches the state and the scenes, the devices view, `files_hear` on in the arrange view, the song that plays, the song with the devices view, and the song with a frontend that watches. Run as `tests/tools/run.sh --clean --no-plugins --clock manual --audio step -l bench/idle.lua`. | `timer_fires` (the Lua timers that fired), `scenes` (the scenes drawn for the frontend), `pushes` and `push_bytes` (what the frontend got), `frames` of the terminal, and `waiting_ms` (what waits for the clock at the end). The load of the machine changes none of them. |
| `response.sh <name>` | Three runs of `response.py keys` and `cost`: the large song and the small song with a fast terminal, and the large song with a slow terminal. | `results/<name>.jsonl` (the raw samples), and the tables in `$BENCH_TMP/response-<name>/summary.md`. |
| `heavy.lua [case...] [reps=N]` | Large inputs that the suite timed before: a notation clip of more than 10 000 notes opened and drawn, and twenty cursor moves in it; a picker of 6 000 items with eight keys; a query, a grep and the notes picker over 100 parts of 100 notes; legato on 10 000 notes; the pattern text that asks for too many notes; the first `:help` of a session, with the help index; 400 blocks of the vocal device where four phrases sound; 22 moves on the grid of time (`grid_moves`: 20 `l`, `999l` and `999h`, each with a draw) in a song of 500 bars with 50 meter changes, which must stay well under 100 ms a key. Each case runs `reps` times (default 5) on a new project. Run as `paw --clean --no-plugins -l bench/heavy.lua`. | `cpu_ms_median`, `cpu_ms_min`, `cpu_ms_max`: the processor time of the kernel thread, with the load average. `utau_block` adds the time for each block. |
| `startup.sh` | Start, run an empty script, exit. | Median of 10. With plugins: the dev shell's LSP Plugins and Surge XT, with an empty scan cache (cold) and a filled one (cached). |
| `extstart.sh [runs]` | Start with a configuration and exit, in the environment of the tests. The configuration has no extension (`none`), loads each bundled extension at once (`load`), or uses each with `paw.ext.use`, so that the extensions with triggers wait (`use`). | `median`, `min` and `max` in ms of the wall time, over `runs` starts (default 20). |

## Stress tests

| Script | What it does |
| --- | --- |
| `fuzz.lua <seed> <steps>` | Random API calls (edits with good and bad values, undo, redo, save, load, render, transport, recording on the null backend, engine restarts, routing, devices, automation) with a fixed seed. Checks that every error is a clean rejection, that undo then redo give back the same project, that a project folder saved, loaded and saved again gives the same files and project (after the first load puts notes on the tick grid), that renders of the same project are bit-identical and finite, and that every listed id resolves. Stops at the first broken invariant with the seed and step. |
| `abuse.sh` (cases in `abuse.lua`) | Damaged and hand-made project files, absent and broken audio, NaN and infinite values, absurd sizes and rates, thousands of parts past the engine's limit. Each case in its own process under a time and memory limit, so a freeze or a crash is reported rather than ending the run. |
| `session-soak.lua <minutes> <dir>` | A long session of work on the null backend: per round a new 10 s sound file, six parts, a take recorded from the test input, edits, undo, playback, save and reopen. Prints resident memory every ten rounds; it stays flat (about 30 MB over 20 minutes and 450 rounds). |
| `soak.lua <minutes>` | Playback for several minutes with continuous edits, with checks for dropouts, the worst block, leaks and resident memory. |
| `crates/paw-engine/tests/no_alloc.rs` | A global allocator that counts: fails if the audio thread allocates or frees anything, across every engine message, every built-in device, recording, loops and a full garbage queue. |

`nix develop -c bench/stress.sh` runs the fuzzer over several seeds, the
abuse cases and a short soak.
