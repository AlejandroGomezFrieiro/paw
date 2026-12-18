# Profile of paw in the terminal

The scripts in [profile/](profile) measure paw as a person uses it in a
terminal. They show where the processor time, the latency and the memory
go. They measure the kernel (the Rust program with its Lua runtime) and
the terminal frontend. They do not measure the graphical window.

## What you need

- A build with the `profiling` profile. It is the release build with line tables and
  symbols, for `perf` and `heaptrack`:
  `nix develop -c cargo build --profile profiling -p paw-tui`.
  The scripts use the newer of `target/profiling/paw` and
  `target/release/paw`.
- The profile shell: `nix develop .#profile`. It adds `perf`, `samply`,
  `inferno` (flame graphs), `heaptrack`, `valgrind` and `hyperfine` to
  the default shell.
- `perf` without root needs `kernel.perf_event_paranoid` at 2 or less.
  At 2, `perf` samples only the user space of your own processes. The
  scripts use the events `cycles:u` and `instructions:u` and
  `--user-callchains` for this reason.

## How to run a scenario

```sh
nix develop .#profile -c bench/profile/run.sh <scenario> [options]
```

`run.sh` takes the shared lock (`flock`) and runs on the processors 16 to
23 (`taskset`). `CORES` and `LOCK` change them. The driver is
[profile/drive.py](profile/drive.py). It starts paw in a private
pseudo-terminal with `--clean --no-plugins --audio null`, scratch `XDG_*`
folders and `HOME`, and a control socket of its own. It answers the
terminal probe, writes the keys and reads what paw draws. A frame is
what paw writes between the start and the end of a synchronized update.

The driver gives paw the variables `PAW_RUNTIME` and `LD_PRELOAD` of its
own environment. Use `PAW_RUNTIME` to measure the Lua of a checkout with
a binary of main (`tools/dev-runtime.sh`). The native binary links
mimalloc as its global allocator, so `LD_PRELOAD` changes the allocator
of the C code only. To compare two allocators, build two binaries and use
`allocator.sh`.

The first run makes the large project with
[profile/project.lua](profile/project.lua). It has 64 parts with a synth
each, 2 000 MIDI clips and 50 000 notes. Each fourth part has a volume
lane.
The results go to `$BENCH_TMP/profile` (`BENCH_TMP` is `/tmp/paw-bench`
when it is not set), one JSON line for each measurement in
`results.jsonl`.
The scratch folders of a run go to `$TMPDIR` (`/tmp` when it is not set).

| Scenario | What it does | What it measures |
| --- | --- | --- |
| `startup` | Starts paw empty, then with the large project, `--reps` times each. | The time from the start to the first frame, the memory and the Lua heap after the start. |
| `idle` | The large project open, nothing moves, `--secs` seconds (60). | The processor share of each thread, frames and bytes, memory. |
| `idle-armed` | As `idle`, with a part armed on the test input of the null backend. | As `idle`. |
| `keys` | Each key of a list in the large project: moves, scrolls, edits, undo, the piano roll, the mixer, pickers, help, search. | For each key: the processor time of the kernel thread, the time to the first frame and to the last frame, the bytes. A move is measured `--reps` times (5): the median, smallest and largest value. The first time of each key also gets the probes of `scope`: the cycles of the collector, the traces and the Lua heap after it. |
| `play` | The large project plays in a loop for `--secs` seconds. | As `idle`, and the frames that the kernel drew (whole, live, unchanged). |
| `record` | A take on a new armed part from the test input. | As `play`. |
| `heap` | Starts paw with no project, then with the large project, and presses the keys of `keys`. | The Lua heap by owner ([profile/heap.lua](profile/heap.lua)) after each start and after the keys: each module, each node of `paw.derived`, the registry. Also the resident memory and the size of the undo history. |
| `long` | Edits, keys and playback in turns for `--secs` seconds (600). | Resident memory and the Lua heap every five rounds; the heap after a full collection; the undo history. |
| `repeat` | The keys of `--keys` (comma-separated, with Python escapes), `--times` times. | The processor time of the kernel for each round, and the time from each key to its first frame (median, smallest and largest value). Use it with the probes to profile one key. |
| `scope` | Adds regions (Intro, Verse with Verse A and Verse B in it, Chorus, End) and a group Strings of the first 16 parts after the start. The project file does not change. Then the keys of a scope in order: `znar`, moves, `zfar`, `zm`, `zr`, `znn`, `zw`, `]z`, `:%quantize 1/4` and `u`, the piano roll, `zW`, `znag`, moves, `zw`. | As `keys`, with the path of the scope after each key. Also the time of a full frame (`paw.api.ui_snapshot`, 40 frames after `j` or `k`) in the song, in the region and in the group: the median, smallest and largest value. |
| `scope-keys` | The regions and the group of `scope`, with the window in Verse B. Then the keys of `--keys` one after another, `--times` rounds. Give a key that changes the project with the key that takes the change back, for example `--keys ':%quantize 1/4\r,u'`. `--after` runs Lua in the scope before the keys: a fold, a group, the cursor. | For each key: the processor time of the kernel thread, the median, smallest and largest value, and why the painter of the kernel declined the window, if it did (`kernel_declined`). With `--budget`, the callbacks over it at the end. |
| `layers` | Loads the probe [profile/layers.lua](profile/layers.lua) after `--setup`. Each key of a list in the large project: moves, `G` and `gg`, an edit and its undo, the piano roll, and `h` and `l` in a controller lane of the piano roll. Then the project plays for `--secs` seconds. | For each key and for the playback: the instructions in user space, the kB of Lua and the calls of each layer of the kernel thread (the probe names the layers). A move is measured `--reps` times, and each layer is the median. The first line gives the cost of one probe (`probe_cost`): take away one cost for each call of a layer. The load of the machine does not change these counts. |
| `hot` | The keys that still run Lua (`HOT_KEYS` in `drive.py`): the arrange view and the piano roll, with `u`, visual mode, `p`, `P`, `r`, `+ - [ ]` and others. A key that changes the project is undone after each press. The first press and then `--reps` presses (5) after three warm-up rounds, each under `perf`. | For each key: the instructions (median, smallest and largest value), the kB of Lua, the cycles of each part of LuaJIT (`vm_states`; the interpreter share is `I / (I + N + J + G)`), the traces that LuaJIT started, compiled and stopped, and each stopped trace with its reason and place in the Lua file (`aborts`). The load of the machine does not change the kB, and changes the instructions and the aborts a little (see the spread). |

The thread named `kernel` is the main thread: Lua, the views, the
drawing and the terminal output. The thread of the null backend
processes the audio. It has the name `paw` and its number.

### The probes

These options add a probe to `idle`, `idle-armed`, `play`, `record` and
`repeat`:

- `--perf SECS`: `perf stat` for each thread: instructions, cycles,
  processor time, context switches, page faults. Instructions do not
  change with the load of the machine.
- `--record SECS`: `perf record` with call graphs from the debug data (`--call-graph dwarf`), then a flame
  graph (`<label>-<scenario>.perf.svg`) and its folded stacks.
- `--luaprof`: the tool of LuaJIT that takes samples (`jit.profile`) in the
  kernel. It gives the Lua functions that cost the most, as a flame graph
  (`<label>-<scenario>.lua.svg`). A stack that ends in `[C]` is time in
  Rust, `[N]` in compiled Lua, `[I]` in the interpreter, `[G]` in the
  garbage collector, `[J]` in the trace compiler. LuaJIT counts time in
  Rust at the next Lua line that runs, so use `--record` for the Rust
  side. In `keys` and `scope`, the probe runs for the first time of each key
  alone. The key gets the samples of each state (`lua_states`) and the
  file of its folded stacks (`lua_folded`). The start and the stop of
  `jit.profile` flush all compiled traces, so each key with this probe
  compiles all of its code again, and its share of `[J]` is too large.
  `jit.profile` counts the processor time of the whole process. While a
  song plays, the time of the audio threads goes to the next line of Lua
  that runs. Use `--record` for the share of Lua during playback.
- `--counters` (`keys`, `scope`, `scope-keys` and `layers`): `perf stat` of the kernel
  thread for the first time of each key. The key gets its instructions
  and cycles in user space (`counters`). A key that repeats also gets the
  median of the times after the first (`counters_warm`). The first time
  has the cold traces of the JIT, and the first key after a message goes
  to Lua. In `scope-keys`, each key gets only `counters_warm`: the
  median of its rounds after the first. In `layers`, `layers.lua`
  counts the kernel thread, and this option counts the terminal thread
  (`writer_instructions`): the diff of the grid and the bytes that it
  writes. The load of the machine does not change the instructions.
  Use the profile shell, which has `perf`.
- `--alloc` (`keys` and `scope`): the key gets the kB of Lua that its
  first time allocated (`lua_alloc_kb`). The count comes from the
  allocator of the kernel (`allocated_kb` of the module `paw.collector`),
  and the collector runs as in normal use. The load does not change
  this count. `layers` always gives the kB of each layer from the same
  count.
- `--vmstates` (`keys` and `scope`): `perf record` of the kernel thread for the
  first time of each key. The key gets the millions of cycles in each
  part of LuaJIT (`vm_states`): `J` the trace compiler, `I` the
  interpreter and the rest of LuaJIT, `G` the garbage collector, `N` the
  compiled traces, `C` Rust, the C library and the C API of LuaJIT. The
  probe finds the part of a function from the object file of
  `libluajit.a` that has it: the newest one under `target/`, or the
  file in `LIBLUAJIT`. It does not change the traces. Use the profile
  shell, which has `perf`.
- `scope` always gives the full cycles of the garbage collector during
  each key (`gc_cycles`) and the Lua heap after it (`lua_kb`). With
  `--collect`, a full cycle runs before each key, outside the
  measurement. Then no key pays for the garbage of the keys before it.
- `scope` always gives the work of the trace compiler during each key
  (`traces`): the traces that LuaJIT started, compiled and stopped
  (`aborted`), and its flushes of all traces. The load does not change
  these counts. `keys`, `scope` and `hot` also name each stopped trace
  with its reason and its place in the Lua file (`aborts`: the reason, then
  `@ file:line`; the file is the Lua that the build makes from the Teal
  module, so read the line in `target/dev-runtime/lua` or `luajit -bl`).
- `--wrap "heaptrack -o <file>"`: runs paw under `heaptrack`. To get the
  allocations of the steady state, run the scenario twice with different
  `--secs`, and give both files to
  `heaptrack_print -f <long> -d <short>`.
- `--budget MS`: the value of `paw.opt.budget_ms` (5 when you do not
  give it, 0 disables it). paw names each callback that takes longer.
  `keys` writes these callbacks in the field `slow` of the key that ran
  them. `repeat` writes all of them in `slow` at the end.
- `--setup LUA`: Lua that the kernel runs after the start. For example,
  `--setup "paw.harmony.provide('builtin', nil)"` stops the chord
  analysis.

## Without the scenarios

Two tools in paw itself give the same view without `drive.py`:

- `paw --startuptime FILE` writes the time of each step of the start to
  `FILE`, in the format of Neovim's `--startuptime`. Each module that
  `require` loads, each extension and the `init.lua` of the user is a
  line with three times: the clock, the whole time, and the time of the
  item alone (without the modules that it loads). The other lines give
  the clock and the time since the line before. The last steps are the
  project load and the first frame. Sort the lines by the third column to
  find the slow modules:
  `grep -E '^[0-9.]+ +[0-9.]+ +[0-9.]+:' FILE | sort -k3 -rn | head`.
  The option adds less than 2 ms to the start.
- `:profile start [file]` in paw starts `jit.profile` in the
  kernel, and `:profile stop` puts the 30 Lua functions with the most
  samples in the quickfix list, with their file and line. With a file,
  it also writes the folded stacks there, as `--luaprof` does: give them
  to `inferno-flamegraph` or `profile/top.py`.

## The other tools

| Script | What it does |
| --- | --- |
| [profile/top.py](profile/top.py) `<file.folded> [n] [--thread NAME] [--under FRAME]` | The functions with the most samples in a folded stack file: their own share and the share with what they call. |
| [profile/calls.py](profile/calls.py) | Counts the calls of each `paw.api` function, and the line that calls it, per frame while paw plays (or with `--press j,k`, per key). With `--alloc`, the result gives the kB of Lua that each function gives, and the kB of all Lua, from the count of the allocator of the kernel, with the collector on. |
| [profile/compare.py](profile/compare.py) `<paw A> <paw B> <pairs> <scenario> [options]` | Two builds in turns, A B A B, and the median, smallest and largest value of each measure. |
| [profile/counter.lua](profile/counter.lua) | The counter of instructions in user space of the thread that reads it, from the kernel (`perf_event_open`), for the other Lua scripts here: `local instructions = dofile("bench/profile/counter.lua")` from the top of the checkout. `layers.lua` runs in the folder of the project, so it loads the counter from its own folder. It picks the number of the system call for x86_64 or aarch64. |
| [profile/live.lua](profile/live.lua) | Run it with `run.sh play --setup "dofile('bench/profile/live.lua')"`. It counts the instructions in user space that the kernel thread runs in `render_live`, in the timers and at the end of the turn, and in each call of `paw.api` there. The counter is read on the thread itself, so the load of the machine does not change the counts. It writes the counts for each frame every 300 frames to `$TMPDIR/live.txt`, or to the file in the global `PAW_LIVE_OUT` that `--setup` sets first. The first frames draw the screen whole, so run it 30 s or more. |
| [profile/ticks.lua](profile/ticks.lua) | Run it with `tests/tools/run.sh --clean --no-plugins --clock manual --audio step -l bench/profile/ticks.lua`. It plays the song on a screen that the kernel draws with no Lua: one view in which nothing moves, the status line and the command line. Then it draws 600 frames with `paw.api.ui_ticks` and prints the instructions in user space of the kernel thread for each frame, and the calls into Lua with their instructions. With `--audio step` the count holds the blocks of the engine too. On the manual clock each block of the engine is a turn, so the count holds about three turns for each frame. |
| [profile/frame.lua](profile/frame.lua) `<project> [rounds] [keys] [size]` | The time of a full frame of the arrange view after each key (`j,k` by default), with no terminal. With `PAW_FRAME_PROF=<file>`, the folded Lua stacks of the frames, for `top.py`. Under `perf stat`, run it with 0 rounds and with N: the difference divided by N is the instructions of a key and its frame. The frame is drawn as the terminal draws it (`paw.api.ui_snapshot`), and it is not written to a terminal. Run it with [profile/headless.py](profile/headless.py). |
| [profile/harmony.lua](profile/harmony.lua) | The time to read all the chords and keys of a project, as when paw opens it, with a hash of the result to compare two builds. Run it with [profile/headless.py](profile/headless.py), which gives paw scratch folders. |
| [profile/allocator.sh](profile/allocator.sh) `<paw glibc> <paw mimalloc> [pairs]` | Two binaries that differ in the allocator, in turns, under the lock and on the cores of `run.sh`: `help.lua` with no project, then `compare.py` with `repeat --keys j --times 20 --budget 5` on the large project. It checks that only the second binary has mimalloc, and gives the load at the start and at the end. |
| [profile/icount.py](profile/icount.py) `[--out=FILE] <command>` | The instructions in user space of a command and of all its threads, from the counter of the kernel. The load does not change the count, so it compares two builds on a shared machine. Without `perf`. Give it to `drive.py` as `--wrap "python3 bench/profile/icount.py --out=FILE"`: each run adds a line to `FILE`. For the start with no project, give it the start in the environment of the tests: `PAW_TEST_STAMP=off PAW_TEST_BIN=<folder of paw> python3 bench/profile/icount.py tests/tools/run.sh --clean --no-plugins --audio null -l <a script with paw.api.quit(0)>`. |
| [profile/gc.lua](profile/gc.lua) `<project> [rounds] [pause]` | The cost of the Lua collector on a project: the instructions of one whole cycle and of its largest step, after the garbage of 5 and of 40 moves; then, for each key of a list (`rounds` times), the instructions of the kernel thread for the key, its turn and a whole frame, and the largest Lua heap. `pause` sets the pause of the collector (200, LuaJIT's own). The counts come from the counter of the thread (`perf_event_open`), so the load does not change them. Run it with `tests/tools/run.sh --clean --no-plugins -l`. |
| [profile/response.py](profile/response.py) `keys\|cost\|summary` | The latency of four classes of key in stages, and the cost of the view against the same engine headless. It uses `Paw` of `drive.py` with a terminal that reads fast or slowly. [response.md](response.md) tells how to run it and gives the baseline. |
| [profile/help.lua](profile/help.lua) `[project] [alloc]` | The first build of the help index, as the first `:help` of a session makes it: the processor time of the build, the pages, the pages that it scans (the pages with no outline in `runtime/help-index.json`) and the tags. With `alloc`, it also gives the MB that one build allocates (`allocated_kb` of the module `paw.collector`, with the collector on). Run it a few times for the spread. Run it with [profile/headless.py](profile/headless.py). |

## Numbers on a shared machine

The machine runs other work. The processor time of the same work goes up
with the load. Give the load average with each number. Run before and
after in turns with `compare.py`. A difference smaller than
the spread is no measurable difference. Instructions (`--perf`) are the
measure that the load does not change.
