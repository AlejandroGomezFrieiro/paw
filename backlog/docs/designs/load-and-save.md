# Load and save a big project safely (TASK-951)

Superseded by architecture/decisions 0230, 0231, 0232 (accepted 2026-12-19). The owner accepted each recommendation of the questions for the owner. Exception: `<C-s>` does not save the project. It keeps its meaning in each view (the snippet in the piano roll, the first place on the card in the inspector).


Status: design only, for the owner. Nothing is built.
Date: 2026-12-19.

Scope: items 1, 2, 5 and 8 of TASK-951. Items 3, 4, 6 and 7 are in the
design of TASK-948. The design below stops at the seam with TASK-948
(part 7).

Proposed ADRs: 0230, 0231 and 0232 (`.orchestrator/pending-arch/`).

## Summary

The symphonic review found four faults of a big project:

- A save lost the notes of five parts.
- Samplers stopped 0.6 s after an open.
- Samplers stopped after 45 s.
- The open took about 100 s.

Each fault has a cause in the code, and three of the causes are not
what the review thought.

1. **The lost parts were not a race of `:q` with `:w`.** The save is one
   call on the kernel thread, and a `:q` runs after it. The cause is the
   write of the files of one window: `:w` in a piano roll wrote the new
   lane files of other parts, but not the `part.json` that names them.
   The files were on the disk, and no file named them. The next full
   save moved them to `unused/`. Decision: each save writes a closed set
   of files, and moves to `unused/` only the files that it knows
   (ADR 0230).
2. **The samplers that stopped at once lost a race for the plugin
   cache.** Each helper process scans every plugin of the machine again
   and writes the shared cache. One helper marks the file of the sampler
   as `scanning`, and the next helpers take that mark as a crash.
   Decision: a helper makes only the plugin that the program names, and
   only the program writes the cache (ADR 0231).
3. **The samplers that stopped after a time lost a race for the
   machine, not the queue.** The queue time does not count. The limits
   are on the wall clock, and four samplers that decode every sample on
   eight threads each make each other slow. Decision: a load stops when
   its helper makes no progress, a failed load gives its cause, loads go
   in the order of need, and `:plugins.restart` restarts all that
   stopped (ADR 0232).

The open time of about 100 s is the work of the sampler: 30 loads of
13 s, four at a time. The core changes make the parts that play first
ready first, and show the progress. The open time itself falls only
when the sampler loads in two steps (part 2, fix F13).

## 1. Findings and causes

[B n] is bug n in the list of bugs of the symphonic review. "Item n"
is item n of TASK-951.

| Fault | Cause, with the code | Status | Fix |
| --- | --- | --- | --- |
| [B6] `:q` one second after `:w` lost five parts | `:w` in a piano roll writes the files of that window (`runtime/lua/paw/defaults/project.tl:105`, `:188`). `folder::files_to_save` (`crates/paw-core/src/session/folder/commit.rs:251`) adds each new file that a written file names, and takes `project.toml` as a file that names all (`commit.rs:260`). So it wrote the new lane, take and clip files of the other brass parts, but not their `part.json`, which was on the disk already. | Confirmed by a probe test (part 4) and by the project of the review (next row) | F1, F4 |
| [B6] the next `:w` "deleted" the note files | The files were not deleted. The next full save found them in part folders and not in the layout, and moved them to `unused/` (`commit.rs:153`, `commit.rs:220`). The review project has 42 such files of the five brass parts in `unused/parts/`. The save said nothing about the move. | Confirmed | F2, F4 |
| [B6] `:q` did not wait for the save | The save is one call on the kernel thread (`crates/paw-core/src/session/project/as_folder.rs:200`), with the plugin states (`crates/paw-core/src/session/devices.rs:398`). A `:q` that is typed during the save runs after it. After the write of some files, the project stays changed (`as_folder.rs:102`), and `:q` in the last window refuses (`runtime/lua/paw/defaults/project.tl:725`). The message of `:w` (`wrote …`) looks like a full save, so a user who sees the refusal can take `:q!`. How the session of the review ended is not known. | The order is confirmed: not a cause. The `:q!` is a guess. | F1 (the messages), F5 (a test) |
| [B6] a crash in a save can leave names to files that are not there | The commit renames in the order of the paths, `project.toml` last (`commit.rs:201`). A `lane.json` is renamed before the `take.json` and the clip files of its takes. | Confirmed in the code. The review did not meet it. | F3 |
| [B4] `no plugin clap:dev.paw.sampler here` 0.6 s after the open | Each helper calls `crate::register` (`crates/paw-plugins/src/sandbox/serve.rs:249`). The helpers of the usual plugins get no added folders (`crates/paw-tui/src/plugins.rs:64`), so their `Cache::save` drops the sampler's entry and writes the cache (`crates/paw-plugins/src/lib.rs:401`). A sampler helper then reads the file again and writes the mark `scanning` first (`lib.rs:454`). The next helper takes the mark as a crash, records the file as failed (`lib.rs:365` to `:381`) and stops. Each later helper reads the failed record. All processes write through one temporary name (`lib.rs:394`). | Confirmed in the code. The log of the open at 12:32:53 matches: the first sampler loads, and 23 stop in 0.6 s, four at a time. | F6, F7 |
| [B5] the time in the queue counts against the limit of 45 s | It does not: the clock starts in `start_load` (`crates/paw-core/src/session/loading.rs:235`). The limits are on the wall clock (`crates/paw-plugins/src/sandbox/mod.rs:86`, `:87`). The sampler decodes each sample in full at the load of its state, on up to eight threads (`extensions/sampler/native/src/plugin.rs:640`, `engine.rs:62`, `audio.rs:166`). Four such loads make each other slow, and one passes the limit. | The mechanism is confirmed in the code. Which limit stopped the loads of session 9 is a guess: the log of that session is gone. | F8 |
| [B5] `:device.restart` on nine stopped others again | The same: the nine went four at a time, on a busy machine. | Confirmed in the code | F8, F10 |
| Item 1: no command restarts each stopped device | `:device.restart` restarts the devices of one part (`runtime/lua/paw/defaults/devices.tl:147`). | Confirmed | F10 |
| Seam with item 3: the message gives no cause | A failed load has `missing = true` (`crates/paw-core/src/session/devices.rs:213`), and the problems list tests `missing` first (`runtime/lua/paw/qf.tl:1279`). The cause is a string with no kind. | Confirmed | F9, and TASK-948 for the words |
| A slow load opens offline the next time | The memory of failed loads keeps each cause (`runtime/lua/paw/loading.tl:124`), and the next open sets the device offline (`loading.tl:161`). | Confirmed | F9 |
| Item 8: about 100 s before the project is ready | 30 loads of 13 s, four at a time, is about 98 s. The loads go in the order of the device ids (`loading.rs:183`). Nothing on the screen shows the loads. | The arithmetic matches the review. The share of each step is a guess until the profile (step 1 of part 5). | F11, F12, F13 |
| Item 8: each helper scans every plugin at its start | `serve.rs:249`: a walk of the CLAP, VST3 and LV2 folders and a read of a cache of 230 KB, in each of 54 helpers. | Confirmed in the code. Its cost is a guess. | F6 |

## 2. The design

### F1. A write of some files writes a closed set

What the user sees: `:w` in a piano roll writes the files of the clip,
as now. It never writes a file of another part. The message names what
is still not saved:

```text
wrote riff.midi2, part.json; 5 parts have changes that are not saved: :wa saves them
```

`:q` refuses as now, and its message names the parts and `:wa`:

```text
5 parts have changes that are not saved (Horns 1-2, Horns 3-4, Trumpets and 2 more): :wa saves them, :q! quits without them
```

What changes in the code:

- `folder/kinds.rs` gets `parent_file(rel) -> Option<PathBuf>`: the file
  that names `rel`. A clip file and a state file name nothing. The
  chain is clip file, `take.json`, `lane.json`, `part.json`,
  `project.toml`. A state file and a file of `clips/` have
  `devices.chain` or `part.json` as their parent. A file at the top of
  the folder has `project.toml`. A part of a nest has its `nest.toml`.
- `folder::files_to_save` uses `parent_file` in place of the rule
  "`project.toml` names all". It adds each new file that a file of the
  set names, and the parent of each new file of the set, up to the top.
- The Lua side of `:w` (`defaults/project.tl`) reads the parts that
  still differ from `api.project_files()` and puts them in the message.

Why: the per-window write is the Vim model that the owner chose
(buffers per file). It was wrong only in its closure. The other options:

- `:w` writes the whole project in each window. It is simpler, but it
  removes a model that the owner chose. It is question 1 of part 6.
- A full save at each `:w`, and a per-window write only for a file that
  is not in a project. Rejected for the same reason.

### F2. A save moves to `unused/` only the files that it knows

What the user sees: a file in a part folder that no file of the project
names stays in its place. The open says so, as a problem with a fix:

```text
Horns 1-2: parts/Horns-1-2/lanes/Notes holds a lane that part.json does not name (9 files): :cfix opens it
```

`:cfix`, or `<CR>` and the fix on the entry, reads the lane folder into
the part. One `u` takes it back.

What changes in the code:

- The session keeps `known: BTreeSet<PathBuf>`: the paths that the open
  read and the paths that each save wrote. `commit` takes it, and
  `leaving` becomes `managed_files ∩ known − layout`.
- The reader returns the lane folders that no `part.json` names
  (`Read::orphans`). The open adds one problem for each folder.
- `paw.api.lane_adopt(part, folder)` reads the lane folder with the code
  of the reader of `lanes/`, and adds the lane in one edit.

Why: rule 4 of the instructions for agents says that lanes are the
truth. A save must not move notes that it did not read. ADR 0032 says
that paw does not delete a file. With F2, paw also does not move a file
that it did not read.

An automatic adoption at the open was the other option. It was rejected
because a lane folder that no file names can be a change from outside.
Examples are an edit of `part.json` by hand, or an old branch of git. The
user decides.

### F3. Children first in the commit

What the user sees: nothing. A crash or a power cut in a save leaves a
folder that opens.

What changes in the code: `commit` sorts the renames by the depth of the
path, deepest first, and `project.toml` last. The moves to `unused/` come
after `project.toml`.

Why: with F1 and F3, each state of the folder on the disk is a project
that opens. The parts are a mix of before and after the save, and each
name points at a file that is there. A swap of a whole part folder was
the other option (`renameat2` with `RENAME_EXCHANGE`). It was rejected:
it needs a copy of each file of the part that did not change, and it is
specific to Linux.

### F4. A save says what it did

Each save message gives the files that it moved to `unused/`:

```text
saved ~/song/project.toml; 42 files that the project no longer uses went to unused/
```

`Committed::unused` has the list already. The message is in
`saved_message` (`defaults/project.tl`). The event `project.saved`
carries it already.

### F5. `:q` waits for a save

The save is one call (row 3 of part 1), so no code changes. A Lua test types
`:w<CR>:q<CR>` in one turn and checks that the save ends first.

### F6. A helper makes the plugin that the program names

What the user sees: no `no plugin … here` at the open. A helper starts
faster.

What changes in the code (`crates/paw-plugins`):

- A new `PluginSource { format, library, id, lv2_folders }`, made from
  the factory that the scan made. `RemoteFactory` keeps it.
- `RemoteFactory::spawn` passes the source to the helper in place of the
  kind and the cache path.
- `serve` opens the library or the bundle of the source with the code
  of its format, and makes the plugin with the id. It does not call `crate::register`, and it
  does not open the cache.
- The kind names (`vst3:<name> (2)`) are only in the program.
  `Rescan::register` no longer needs to start from no kind to agree with
  the helpers (`rescan.rs:24`).

Why: the helper needs one plugin, and the program knows which one. The
other options:

- Keep the scan in the helper, and only lock the cache. Rejected: each
  helper still pays for a scan, and the kind must still agree.
- Give the helper the added folders of now in place of those of the
  time of the wrap. Rejected for the same reasons, and the race of the prune
  stays for the startup scan.

### F7. One writer of the plugin cache

What changes in the code (`crates/paw-plugins/src/lib.rs`):

- `Cache::write` takes an advisory lock (`flock` on `plugins.json.lock`
  beside the cache) and writes `plugins.json.<pid>.tmp`, then renames.
- `Cache::load` reads under the same lock.
- The mark `scanning` becomes `{ pid, path }`. `Cache::load` records the
  file as failed only when `kill(pid, 0)` says that the process is gone.
- `Cache::save` drops only the files under the folders of the scan
  (`seen` and the folders searched). The entries of the folders that an
  extension adds stay until a scan of those folders.

Why: with F6, only the program writes the cache. But a second paw on
the machine and the scan thread of ADR 0226 are still two writers. The
lock is the cheap guard for both.

### F8. A limit of progress

What the user sees: a slow load on a busy machine ends, also after 45 s.
A load that makes no progress stops after 45 s, as now, with a cause:

```text
Kontakt on Strings stopped: it did nothing for 45 s while it loaded its state (no processor time, no disk reads): :device.restart tries again
```

TASK-948 owns the words of the messages. F8 and F9 give the cause.

What changes in the code:

- A new `LoadWatch` in `crates/paw-plugins/src/sandbox/`. It takes a
  sample `(now, counts)` and gives `Wait`, `Hung { step }` or
  `TooLong`. It holds the time of the last change of the counts. It has
  no clock and no thread, so a test feeds it.
- A `Progress` trait gives the counts of a process group. The Linux
  adapter sums the fields `utime` and `stime` of `/proc/<pid>/stat`, and
  `read_bytes` of `/proc/<pid>/io` when it can read that file, for each
  process whose group is the helper. Another system gives no counts, and
  the watch then uses the wall limits of today.
- `wait_for_helper` (`factory.rs:267`) polls the socket for one second
  at a time. After each poll it gives the counts to the watch. It reads
  the answer only when the socket has data. The same loop waits for the
  answer to `LoadState`.
- The limits: 45 s with no progress (`IDLE_LIMIT`), 10 minutes in all
  (`LOAD_CEILING`). `sandbox.deadline` of the tests sets the idle limit.

Why: the limit is there to find a plugin that is stuck, for example a
Windows plugin that waits for a lost network folder. A plugin that is
stuck uses no processor time and reads nothing. A plugin that works on a busy
machine uses both. ADR 0124 made the same choice for the time limit of
Lua. The other options:

- A longer wall limit (for example 120 s). Rejected: a busy machine
  makes any wall limit too short, and a plugin that is stuck costs the
  user the whole limit.
- A heartbeat from the helper. Rejected: the helper's own thread answers
  while the plugin is stuck, so a heartbeat proves nothing. A Windows
  plugin does its work in the Wine process, a child of the helper, which
  only the process group shows.
- Fewer loads at a time. It is part of F11 (the profile decides). It
  does not remove the cause, because one plugin alone can be slow on a
  busy machine.

### F9. A failed load gives its cause

What changes in the code:

- A new type `LoadCause` in `paw-engine` (the trait `Starting` gives
  it): `Hung { step }`, `Crashed { signal, code }`, `Refused { words }`,
  `NotFound`, `Broken { words }`. `HelperError` in
  `sandbox/factory.rs` maps to it.
- `Load::Failed` holds a `LoadCause`. The event `device.stopped` gets the
  field `cause` (a table with a `kind` and its fields).
- `DeviceView::missing` is true only when the registry does not have the
  kind (`devices.rs:213`). A failed load has the status `stopped`, its
  reason and a fix.
- The memory of failed loads (`loading.tl`) records the device only for
  `hung`, `crashed` and `refused`.

Why: a cause with a kind lets each reader say a true sentence. The
readers are the message, the problems list, the memory, and a render
that leaves the device out (TASK-948). A string cannot be read by code.

### F10. `:plugins.restart`

What the user sees:

```text
:plugins.restart
restarting 9 stopped devices: they load in the background
```

Then one message when the last of them ends:

```text
9 devices are running again
7 devices are running again, 2 stopped again: :copen lists why
```

With no stopped device: `no device has stopped`. The command changes no
data of the project, so it is no undo step, as `:device.restart` today.

What changes in the code: a command in `runtime/lua/paw/loading.tl`
beside `:plugins.online`, and `paw.plugins.restart()`. It calls
`api.device_restart` for each device whose status is `stopped`, and
the queue (F11) orders them. The final message comes from the field
`left` of F12.

Why this name: `:plugins.online`, `:plugins.offline` and
`:plugins.rescan` act on each plugin of the project, and
`:device.restart` acts on the devices here. The other option was a count
or a bang on `:device.restart`, which hides an action on the whole
project behind the name of one device.

### F11. Loads in the order of need

What the user sees: the parts at the cursor and the parts that play
first are ready first.

The order:

1. Effects, because they are fast and each source plays through them.
2. The instruments of the part under the cursor of seat 0. The kernel
   keeps the cursor (`crates/paw-core/src/view_state.rs:69`).
3. The instruments by the time of the first clip of their part at or
   after the playhead.
4. The instruments of parts with no clip after the playhead.
5. The instruments of muted parts.

When the transport starts, the loads that wait take the order again
from the play position. A device that the user adds or restarts goes in
the same order.

What changes in the code: `Loads` keeps a `BTreeMap<Id, Load>` and
starts the first four by id (`loading.rs:183`). It gets a function
`need(&Project, cursor, playhead) -> Vec<Id>` that gives the order, and
`poll_loads` starts the first queued devices of that order. `AT_ONCE`
becomes a field of `Loads`, which the profile of step 1 sets.

Why: the review's goal is "usable in about 20 s". A device that a part
does not play for minutes can wait. The playhead and the cursor say
which parts play first. The other option was to load only the devices
that the user plays, and the others when asked. It was rejected because
a render and a solo need them all, and a device that loads at the first
note plays the note late.

### F12. The progress of the loads on the screen

What the user sees: the status line shows the loads while any wait:

```text
NORMAL·arrange   loading 12/30   song   bar 1
```

When the last load ends after an open or after `:plugins.restart`, one
message:

```text
30 devices are ready (41 s)
28 devices are ready, 2 stopped: :plugins.restart tries them again, :copen lists why
```

What changes in the code: the events `device.ready` and `device.stopped`
get the field `left`: the count of devices that wait or load in
`Loads`. A status line component in
`runtime/lua/paw/loading.tl` shows `loading <ready>/<total>`. The total
is the count of loads since the queue was last empty.

### F13. The sampler loads in two steps

The work of F13 is in the sampler extension, not in the core. ADR 0005
and rule 5 of the instructions for agents put the work of an extension's
plugin in the extension.

What the user sees: a sampler is ready in about a second. It plays the
start of each note at once, and the whole note when the rest of the
sample is read. A render waits for the rest.

What changes in the code (`extensions/sampler/native`):

- `state_load` reads the SFZ file, then reads only the first frames of
  each sample (for example 32768 frames), and returns.
- A thread of the plugin reads the rest of each sample, the most used
  keys first. While the thread works, the plugin answers that it is
  busy, as it does now for the measure (`paw sampler was still busy`).
  A render waits for a busy plugin (TASK-948, ADR 0228).
- A voice whose sample is not complete plays the frames that are there,
  then a short fade. The audio thread never waits for the disk.

Why: the open time is the work of the sampler. The core can order and
show the work, but cannot make it smaller. The other options:

- Stream from the disk on a thread, with a ring buffer for each voice.
  This is what large samplers do, and it uses less memory. It is a
  larger change of the engine of the sampler, and it can come after F13.
- Map the sample files into memory. Rejected for live play: a page that
  is not in memory makes the audio thread wait for the disk.

The estimate: one load of 13 s becomes a load of the SFZ file and the
heads, then the rest in the background. The profile of step 1 gives the
real numbers. The estimate is a guess.

## 3. Contracts

| Contract | Change | ADR |
| --- | --- | --- |
| The save of a project folder (ADR 0032) | A write of some files writes a closed set. Renames go children first. A save moves only known files to `unused/`. | 0230 |
| `paw.api.lane_adopt(part, folder)` | New: reads a lane folder into a part, one edit | 0230 |
| The open: `Read::orphans`, a problem for each orphan lane folder | New | 0230 |
| The arguments of the plugin helper | A `PluginSource` in place of the kind and the cache path | 0231 |
| The plugin cache file | A lock file, a temporary name for each process, a mark `scanning` with the process id | 0231 |
| The trait `Starting` (`paw-engine`) | Gives a `LoadCause` with a failure | 0232 |
| The event `device.stopped` | New fields `cause` and `left` | 0232 |
| The event `device.ready` | New field `left` | 0232 |
| The record of a device (`device_get`) | `missing` only for a kind that is not installed | 0232 |
| `:plugins.restart`, `paw.plugins.restart()` | New | 0232 |
| The limits of a load | Progress of the process group, and a ceiling | 0232 |

No change of the saved format of a project. No change of a layer.

## 4. Tests

A probe test confirmed the cause of the lost parts on the code of
main (2026-12-19). It was not committed. It did these steps:

1. Make the parts `Horns` (no clip) and `Tromb` (one clip), and save the
   folder. The `part.json` of `Horns` has no `lanes` entry.
2. Add a clip to `Horns`, and change a note of the clip of `Tromb`.
3. Open the clip of `Tromb` in the piano roll, and type `:w`.

The results:

```text
wrote lane.json, h1.midi2, take.json, t0.midi2   (the message of :w)
Horns part.json names a lane: false
Horns h1.midi2 is on the disk: true
the project is changed: true
after a new open, Horns has 0 clips
after a full save, h1.midi2 is in unused/parts/Horns/lanes/Notes/takes/1/
```

The test of F1 is this probe, with the expected values of the fix.

| Fix | The test that guards it | The test that would have caught the bug |
| --- | --- | --- |
| F1 | `tests/project_folder.lua`, with the keys: a script adds a clip to part A, `:w` in the piano roll of part B, the message names part A, the folder opens with A as before, `:q` refuses, `:wa`, the folder opens with A's clip | A property test in `session/folder/props.rs`: after the commit of `files_to_save` for any set of window files, no file under `parts/` is left that no file names |
| F2 | A Rust test in `session/folder/tests.rs`: a full save leaves an orphan lane folder in its place. A Lua test: the open lists the orphan, `:cfix` adopts it, `u` takes it back. | The same Rust test: the old code moves the folder to `unused/` |
| F3 | A Rust test of `commit`: the order of `Committed::written` has each file before its parent, and `project.toml` last | The same test |
| F4 | A Lua test: a save after a removal of a part says the count of files that went to `unused/` | none: a new message |
| F5 | A Lua test: `T.keys(":w<CR>:q<CR>")` in the last window, on a project with a change in one part. The folder is complete when `:q` runs, and `:q` quits. | none: the order is right today |
| F6 | A Rust test: a helper with a `PluginSource` and a cache path that does not exist makes the stub plugin and writes no cache. The stub tests of `crates/paw-plugins/tests/stub*.rs` with the sandbox. | A Rust test of two `Cache` values: one writes the mark, the next loads it and must not record the file as failed |
| F7 | Rust tests of `Cache`: a mark of a process that runs, a mark of a process that is gone, a scan without an added folder keeps its entries, two writers on threads leave a file that parses | The same tests |
| F8 | A Rust test of `LoadWatch` with counts and times from the test: counts that move never stop, still counts stop at the limit, the ceiling stops. A Lua test with `sandbox.hang` and `sandbox.deadline`: the event has `cause.kind == "hung"`. | The `LoadWatch` test with a busy load past 45 s |
| F9 | A Lua test: a hung load gives `status = "stopped"`, `missing = false`, and the memory records it. A load that the helper did not find is not in the memory. | The same test: the old code gives `missing = true` |
| F10 | A Lua test with the keys `:plugins.restart<CR>` on two devices that a test stopped: the first message, then one message at the end. With none stopped: `no device has stopped`. | none: a new command |
| F11 | A Rust test in `loading.rs` with the `Gates` factory of its tests: parts for each row of the order, and the order of the calls of `start` | none: a new order |
| F12 | A Lua test with `sandbox.hold`: the status line shows `loading 1/2`, and the message comes when the last load ends | none: new |
| F13 | Rust tests of the sampler: `state_load` returns before the rest of the samples is read; the plugin says busy until the thread ends; a render of a test instrument is the same as with a full load (a null test) | none: new |

No test reads the clock or depends on the load of the machine. The watch
of F8 takes its times from the test. The waits of the Lua tests wait for
events.

## 5. The build plan

Each step is one commit. "Worker" is a step that a paw-worker can do
after the steps before it. "Builder" is a step that changes a contract or
the engine.

| Step | What | Files | Who | Size |
| --- | --- | --- | --- | --- |
| 1 | The profile of an open: a bench with 50 parts and 30 samplers on generated WAV files of the size of VSCO. It gives the time to `device.ready` of each device, the processor time and the bytes read of each helper, at 2, 4 and 8 loads at a time. It sets `AT_ONCE` and checks the estimate of F13. | `bench/open.lua`, `bench/README.md` | builder | M |
| 2 | F1: `parent_file`, `files_to_save`, the property test, and the `:w` message | `folder/kinds.rs`, `folder/commit.rs`, `folder/props.rs`, `defaults/project.tl`, `tests/project_folder.lua` | builder | M |
| 3 | F3 and F4: the order of the renames, the `unused/` message | `folder/commit.rs`, `defaults/project.tl`, tests | worker | S |
| 4 | F2: the known paths, `Read::orphans`, the problem, `paw.api.lane_adopt` | `project/as_folder.rs`, `folder/commit.rs`, `folder/read.rs`, `api/`, `runtime/lua/paw/qf.tl`, tests | builder | M |
| 5 | F6: `PluginSource`, the helper without a scan | `crates/paw-plugins/src/sandbox/*`, `lib.rs`, `rescan.rs`, the stub tests | builder | M |
| 6 | F7: the lock, the temporary name, the mark with a process id, the prune rule | `crates/paw-plugins/src/lib.rs`, tests | worker | S |
| 7 | F9: `LoadCause`, the field `cause`, `missing`, the memory | `paw-engine/src/device.rs`, `sandbox/factory.rs`, `session/loading.rs`, `session/devices.rs`, `events`, `loading.tl`, tests | builder | M |
| 8 | F8: `LoadWatch`, `Progress`, the wait loop | `crates/paw-plugins/src/sandbox/*`, tests | builder | M |
| 9 | F11: the order of need, and `AT_ONCE` from step 1 | `session/loading.rs`, tests | builder | M |
| 10 | F12 and F10: the field `left`, the status line, the end message, `:plugins.restart` | `session/loading.rs`, `events`, `loading.tl`, `docs/reference/plugins.md`, `docs/how-to/`, tests | worker | S |
| 11 | F13: the sampler loads in two steps | `extensions/sampler/native/src/*`, its README, its tests | builder | L |
| 12 | The profile again, on the bench of step 1, with the numbers in the report | `bench/RESULTS.md` | worker | S |

Steps 2 to 4 (the save) and steps 5 to 10 (the load) are two bundles that
do not touch the same files. They can go in parallel. Step 11 needs step
1, and it is the step that brings the open time down.

The docs that change: `docs/reference/plugins.md` (the limit, the
status, the order, `:plugins.restart`), `docs/explanation/about-the-plugin-sandbox.md`
(four at a time, the limit), the page of `:w` in `docs/reference/`, and
the sampler README.

## 6. Questions for the owner

1. **Does `:w` in a piano roll write the whole project?** Today it writes
   the files of the clip (the Vim model of one buffer for each file).
   `<C-s>` is the same command. A user of other DAWs expects `<C-s>` to
   save the project. Recommendation: keep `:w` for the window, with F1
   and its message, and map `<C-s>` to `:wa`, which saves the project.
2. **Does an orphan lane folder open by itself?** F2 lists it with a fix.
   The other choice is to read it at the open with a message.
   Recommendation: list it with a fix, because the folder can be a change
   from outside that the user did not want.
3. **The order of need puts the effects first.** An effect that takes
   long to load (a convolution reverb with a large file) waits before
   the instruments. Recommendation: effects first, because the profile
   of step 1 can move a slow kind back, and each instrument plays through
   its effects.
4. **The sampler plays the start of a note before the rest is read.**
   During the first seconds, a long note can end early, with a fade.
   Recommendation: accept it while the status line says `loading`. A
   render always waits for the whole sample.

## 7. Overlaps with the other designs

- **TASK-948 (renders and readiness).** Item 4 of TASK-951 is theirs: a
  render after a failed open. F9 gives them the typed cause of
  a failed load (F9) and a load that does not stop on a busy machine
  (F8). A render waits for the verdict of a load, not for a wall limit:
  `await_loads` waits up to 120 s today (`LONGEST`, `loading.rs:42`),
  and a load can now take longer. Their ADR 0228 owns that wait. The
  sampler of F13 says busy until its samples are read, and their render
  waits for busy plugins.
- **TASK-948 (item 3, the message).** The words of each message of a
  failed load are theirs. The cause of the wrong message is in two
  places: `missing` in `devices.rs:213` (F9 here) and the order of the
  tests in `qf.tl:1279` (their step). Both steps must land together.
- **TASK-948 (stems speed).** A render of stems makes its own copies of
  the devices, so each stem loads each sampler again. F13 makes each of
  those loads short. F6 makes each helper start faster.
- **TASK-950 (feedback).** F4, F10 and F12 add messages. Their rule of a
  message for each action holds. The message of `:q` with changes that
  are not saved is in F1, and it uses their format.
