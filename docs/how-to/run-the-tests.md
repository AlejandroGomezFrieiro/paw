# How to run the tests

You can run paw's tests in a checkout of the source. Run every command on
the page in the dev shell (`nix develop`).

## Read the checks on GitHub

Open **Actions** to see the checks for a commit. The **CI** workflow runs
`nix flake check` and the Lua suite on a dev build. The runner has 4
processor cores, so the suite runs 2 parts at a time, in the order of a
seed, and the seed is the number of the run. Open a failed job to read its
log. Download `lua-suite` from **Artifacts** to read the full suite
output, the JUnit report and `shuffle-seed.txt`.

To run the suite on your machine as CI runs it, give the seed and the
cores of a runner. For example, for seed `12345`, run:

```sh
PAW_SUITE_CPUS=0-3 sh tools/ci-lua.sh dev -j 2 --shuffle 12345
```

Open **Cargo on Linux** to check that Cargo installs `paw` from Git on
Ubuntu 24.04 x86-64 without Nix. The job checks the version and starts
paw from outside the checkout. Cargo installs the executable, not the
bundled extensions or the manual. GitHub release builds use Nix instead.

**Extended tests** runs every night, and you can start it with **Run
workflow**. It runs these jobs:

- The Lua suite on a release build, with the tests of every tier, one
  part at a time, and 2 parts at a time in the order of a seed. If the
  shuffled run fails, read `shuffle-seed.txt` in the artifact for that
  job, check out the run's commit and run
  `PAW_SUITE_CPUS=0-3 sh tools/ci-lua.sh release --tier all -j 2 --shuffle <seed>`.
  The job that runs one part at a time also builds the singing engine of
  `utau`, so it runs the tests that need the engine.
- The same suite in the order of a seed, with the small parts in groups
  (`PAW_TEST_GROUPS=1`). A failure there names a test file that depends on
  the part before it. The job fails like the others.
- Every Rust test except those of the paused window, with the ignored
  tests of the release and hardware tiers
  (`cargo nextest run --run-ignored all`). The quarantined tests and the
  MIDI port tests stay out.
- The property tests with 10000 cases each, and the number of the run as
  the seed. The log prints the seed, and the job keeps the files of
  `proptest-regressions/` that a failure writes.
- The end-to-end scenarios in their short mode (see
  [Run the end-to-end scenarios](#run-the-end-to-end-scenarios)).

## Run the tests of a tier

Some tests are too slow or need too much of the machine for each commit,
so they belong to a tier. The default run of the suite, the merge check
and CI on each push skip them, and **Extended tests** runs them each night
and before a release. Paw has these tiers:

| Tier | What goes in it |
| --- | --- |
| `window` | Lua tests of paths that only the graphical window uses, while work on the window is paused |
| `release` | Lua and Rust tests that use real REAPER, real plugins or the full lessons of the tutor |
| hardware | Rust tests that need an audio or MIDI device |

A test file says its tier itself, so the tiers hold only the tests that
their authors gave a tier. On GitHub, **Extended tests** runs the hardware
tests that skip themselves when the runner has no device. It doesn't run
the MIDI port tests (`midi_ports::`), because they need the ALSA
sequencer, which the runner doesn't have. Run them on your machine with
`cargo nextest run -p paw-engine --run-ignored all -E 'test(/midi_ports::/)'`.

To put a Lua test in a tier, give it `tier` in its options:

```lua
T.test("the tutor's lessons run to their end", function()
  -- ...
end, { tier = "release" })
```

A Rust test of a tier has an ignore with the name of its tier, such as
`#[ignore = "release tier: loads real plugins"]`.

The end of the suite's output says how many tests each tier skipped. To
run them too, give `--tier`:

```sh
tests/tools/suite.sh --tier window
tests/tools/suite.sh --tier release
tests/tools/suite.sh --tier all
```

`--tier` sets `PAW_TEST_TIERS`, which a run of nextest also reads. A tier
that paw doesn't know is an error. To run the ignored Rust tests of a
crate, run `cargo nextest run -p <crate> --run-ignored all`.

Some tests of `utau` need the singing engine. When they don't find it,
they skip themselves, and the output of the suite names each one with the
reason. To run them, build the engine and name it:

```sh
nix build .#utau-engine -o target/utau-engine
PAW_UTAU_ENGINE=$PWD/target/utau-engine/bin/paw-utau-engine tests/tools/suite.sh --tier release only utau
```

The tests that sing also need a voicebank, and without one they still skip
themselves.

## Run the Lua suite

The Lua suite is the end-to-end test of paw, and it runs on the dev
build of your checkout.

1. Run `tests/tools/suite.sh`.
2. Read the last line, which is `all passed` or the number of failed
   tests.

The suite builds paw when it needs to. Each build writes `paw.stamp`
beside the binary, with a hash of the Rust code and of the Lua runtime
it was built from. Before a run, the suite compares that hash with your
checkout. If the Rust code is the same, it uses the binary as it is. If
only the Lua or Teal differs, it makes a runtime folder from your
checkout with `tools/dev-runtime.sh` and runs the binary with it. If the
Rust code differs, it builds your checkout first, so a test never runs
a binary of other sources.

When a Teal file of an extension changes, the suite compiles those files
again into `target/lang-built` with `tools/lang-build.lua`, so the tests
load your change with no step of yours.

In a git worktree, the suite also tries the
binary of the main checkout, so a branch that changes only Lua or Teal
needs no build.

Only one run of the suite can use a checkout at a time, because the parts
write to `target/test-scratch/parts`. A second run in the same checkout
stops at once with status 2, and its message gives the process number and
the start time of the run that holds the folder. The lock ends with the
run, also when the run crashes. Set `PAW_TEST_SCRATCH` to give a run
another scratch folder.

The suite writes its full output to `target/test-scratch/suite.out`, and
the output of each part to `target/test-scratch/parts/<part>/suite.out`.
Each line of a test ends with its wall time, for example
`ok    a test [12 ms]`, and at the end the suite names the five slowest
tests.
A part is a test file of `tests/`, or all the test files of one extension.
cargo-nextest runs the suite, and it writes
`target/nextest/lua/junit.xml`, which lists each part with its result and
its time in the JUnit format that CI tools read. The times are there to
help you find a slow part, and they never make a test fail.

The tests never use your own files or plugins. Each test run gets a scratch
home folder and empty plugin folders under `target/test-scratch`, so your
plugins, your settings and your Wine prefix stay untouched. The run also
gets its own folder for sockets and a user name that isn't yours, so a test
can't reach a paw that you have open. The terminal, the language and the
time zone are the same on each machine (`TERM=xterm-256color`,
`COLORTERM=truecolor`, `LANG` and `LC_ALL` `C.UTF-8`, `TZ=UTC`), and the
run has no `NO_COLOR` and no display, so a test gives the same result in
your terminal, on CI and in the Nix build. To run paw by
hand in the same setup, use `tests/tools/run.sh` in place of `paw`, for
example `tests/tools/run.sh --clean --no-plugins -l tools/apidoc.lua check`.
A paw that you start with `run.sh` keeps your `TERM`, `COLORTERM` and
`NO_COLOR`, so it draws as your terminal can.

`tests/suite.lua` is the runner and the helpers (`T`). The helpers that
the runner doesn't need, such as `T.last_message()`, `T.click()` and
`T.need()`, are in `tests/tools/helpers.lua`. The tests of the
core are in `tests/<area>.lua`, and the tests of an extension are beside
it, in `extensions/<name>/tests.lua` and `tests_<part>.lua`. The runner
loads each of the test files, in the order of their names.

A helper has one home. When two test files need the same function, put it
in `tests/tools/helpers.lua` and call it as a field of `T`. The rule
`testhelpers` of `tools/lint.lua` fails when two test files write a function
the same way, also with other numbers in it. A function that only calls a
helper of `T` with the values of its file, such as
`local function start() return T.start({ engine = true }) end`, is allowed.

A test that needs a program, such as `ffmpeg` or `python3`, asks for it with
`T.need(program)`. Outside the dev shell, a missing program gives the reason
to skip the test. Inside the dev shell, a missing program is an error,
because the dev shell brings each program that the tests use.

- To run only some tests, give words of their names:
  `tests/tools/suite.sh only "loop on"`. To run the tests of several
  areas in one go, give each word: `tests/tools/suite.sh only fold "K o" timegrid`
  runs each test whose name holds any of them.
- To run the suite with the test plugins, run `tests/tools/suite.sh plugins`.
  The dev shell gives the plugins (LSP Plugins and Surge XT) through
  `PAW_TEST_PLUGINS`. Outside the dev shell, the command starts the dev
  shell first. `tests/tools/suite.sh plugins "<words>"` runs only the
  tests whose name holds the words, as `only` does.
- To test the plugins that are not in nixpkgs, give their package:
  `PAW_TEST_TONE3000=<store path> PAW_TEST_SOUNDSHED=<store path> tests/tools/suite.sh plugins plugstate`.
- To run another build, give its folder:
  `PAW_TEST_BIN=<folder> tests/tools/suite.sh only "loop on"`. The folder
  holds `paw`, `paw.stamp` and `examples/libstub_clap.so`. If the stamp
  shows other Rust code than your checkout, the suite stops and says so.
- To run the suite on the release build, as CI does, set
  `PAW_TEST_PROFILE=release`.

## Run the parts of the suite at the same time

`tests/tools/suite.sh` runs the suite with cargo-nextest. The test binary
of `tests/harness` gives nextest one test for each part, and each part
runs in a paw of its own, with its own scratch home, plugin and XDG
folders under `target/test-scratch/parts/<part>`. A part that has live
tests then runs them in a second paw.

A run of all the tests runs four parts at a time by default. A run with
`only` or `repeat` runs one part at a time. To run another number of
parts at a time, give `-j` and a number from 1 to 4 before the other
words: `tests/tools/suite.sh -j 1` runs the parts one after the other.
The `plugins` run works the same way. Each part also gets the plugin
folders of the dev shell, and paw scans them when it starts.

Each part runs in a paw of its own by default. Set `PAW_TEST_GROUPS=1`,
and the small parts share a paw, because the start of a paw takes about
1.6 seconds and the tests of a small part take less than a second. Groups
are off by default until a measure on an idle machine shows that they make
the run faster.

In a run with groups, the parts in `tests/harness/alone.txt` run in a paw of
their own, and the other parts run in groups of up to 8, in the order of
their names. Between two parts of a group, the runner puts back what the
tests changed and checks for leaks, as it does at the end of a part, and
`--shuffle` changes the order of the parts and of their tests in the
group. The name of a group in the report of nextest lists its parts. When
a part of a group takes 3 seconds or more, the suite says
`SLOW IN A GROUP` at the end: add that part to `tests/harness/alone.txt`.
A run with `only` runs each part alone. A part that fails only in a group
depends on a part before it: fix the cause, and do not add it to
`tests/harness/alone.txt`, which lists slow parts only.

The profiles `lua` and `lua-one` of `.config/nextest.toml` hold these
numbers, and the test group `lua` lets no more than four parts run at a
time, whatever the command asks. A part that leaves a process behind
fails with `LEAK-FAIL`.

A part also fails when its paw ends with an exit status other than 0, or
when a signal stops it, even if its output ends with `all passed`. The
message of the part then names the exit status or the signal, and the
process id of the paw. The same line is at the end of the file
`suite.err` in the folder of the part. When the kernel kept a core dump,
the line says so, and on a system with systemd `coredumpctl info <pid>`
shows it.

A part has five minutes to run, and the five minutes start when the part
has its slot (see below). The test runner stops the paw of a part that runs
longer and the part fails with `TIMEOUT`. Set `PAW_SUITE_LIMIT` to a number
of seconds to change the limit. The wait for a slot does not count, so a
busy machine does not make a part fail for waiting. The timer of nextest
counts the wait, so `.config/nextest.toml` gives it an outer bound of 30
minutes, which only a stuck run reaches.

Each part also takes one of four slots of the machine before it starts
paw, so two runs at the same time share the four slots, and a part waits
for a free one. The slots are lock files in `/tmp/paw-suite-locks`. Set
`PAW_SUITE_LOCKS` to use another folder, and `PAW_SUITE_SLOTS` to change
the number. If a part can't take a slot, it fails and says why. A part that
waited 1 second or more for a slot says how long on its error output, and
the run names the total wait at the end.

At the end of a run, the suite names each part that ran longer than 60
seconds (`SLOW PART`), with its run time, the CPU time of its paws and its
wait for a slot. The three numbers of each part are in the file `times-ms`
of its folder in `target/test-scratch/parts`. Set `PAW_SUITE_SLOW` to change
the 60 seconds. The report never makes a test fail.

The suite also limits the memory of each paw. A paw of a part can use
2 GB of data memory (2000000 kB). A paw that asks for more fails with a
message that names the limit, so a test that allocates without end can't
fill the memory of the machine. Set `PAW_TEST_MEMORY` to a number of
kilobytes to change the limit. The limit applies only to the paws that the
suite starts. When you run `tests/tools/run.sh` by hand, the paw has no
limit.

Two guards stop a run that starts itself. `tests/tools/suite.sh` and the
test binary refuse to start when `PAW_TEST_IN_SUITE` is set, and
`tests/tools/run.sh` refuses to start inside a paw that `run.sh` started
(`PAW_TEST_UNDER_RUN` is set). Each refusal exits with code 2 before any
paw starts.

At the end of a run, the suite names each part whose paw used more than
500 MB at its peak, for example `HEAVY PART: tests-guides_howto-lua used
600 MB at its peak`. Set `PAW_SUITE_HEAVY` to a number of kilobytes to
change that threshold. The peak of each part is in the file `peak-kb` of
its folder in `target/test-scratch/parts`. The report never makes a test
fail.

To find the test that makes a part heavy, set `PAW_TEST_MEMLOG` to the
path of a file. After each test, the suite adds one line to it, with
tabs between the fields: the part, the Lua heap in kB, the resident
memory and its peak in kB, the name of the test, the heap again, the data
memory (the amount that `PAW_TEST_MEMORY` limits) and the peak of the
address space.

Before the line, the suite lets the garbage collector finish the work
that it does at idle, so the heap after a test is the same in each run.
With `PAW_TEST_MEMLOG_LIVE=1` the suite runs a full cycle of the
garbage collector first, so the last field is the memory that is live.
For example:
`PAW_TEST_MEMLOG=$PWD/mem.tsv tests/tools/suite.sh only "nested"`.
To see the parts with the largest peak, run
`python3 tests/tools/memtable.py mem.tsv`. It takes more than one file, to
compare two runs.

You can also run the suite with cargo-nextest itself, for example to run
the parts whose name holds a word:
`cargo nextest run -p paw-lua-suite --profile lua -E 'test(/modal/)'`.
It uses the binary of `PAW_TEST_BIN`, or `target/debug/paw`. Run it
from `tests/tools/suite.sh` when you can, because only the suite checks
the stamp and builds paw.

On a machine of 12 processor cores or more, the suite runs on a third of
the cores, so that the builds keep the rest. On a smaller machine, it runs
on all of them. To choose the cores, set `PAW_SUITE_CPUS` to a list that
`taskset` takes, for example `PAW_SUITE_CPUS=0-3`. On a machine that other
people or programs use, give a smaller `-j`, so
that the suite leaves some processor cores free. The load doesn't change
the result of a test, because the tests move the clock and the audio
themselves. Only the few live tests run on the wall clock, and they check
outcomes only.

## Run the suite with the test plugins before you push

The plain suite runs with empty plugin folders, so a change can pass it
and still fail with real plugins. For example, a picker can rank a plugin
over a rack, or a project file can lose the parameter of a plugin. Run
`tests/tools/suite.sh plugins` before you push, after the full suite
passes. It runs every test of the suite, and also the plugin tests that
the plain suite skips. It takes about as long as the full suite.

When a test fails only in the plugins run, run its part alone with the
plugins, for example `tests/tools/suite.sh plugins "device params"`. A
test that can't pass with a real plugin returns a skip with its reason,
as the plugin tests do when the plugins are missing.

## Find a flaky test

A flaky test passes on one run and fails on another. It usually depends on
the order of the tests, on state that an earlier test left, or on time.
The suite has two options that help you find one, and you give them
before the other words.

- To run some tests many times in the paw of each part, give `repeat` and a
  number: `tests/tools/suite.sh repeat 20 only "loop on"`. The suite stops
  after the first run that fails, and its output says which run it was, for
  example `repeat: run 2 of 20 failed`. Each run loads the test files
  again, as the first run did.
- To run the tests in another order, give `--shuffle` and a seed:
  `tests/tools/suite.sh --shuffle 7`. The suite prints the seed on its first
  line, and the same seed always gives the same order, so you can run a
  failed order again. With no number, the suite picks a new seed. The tests
  of each part change places. The parts don't need an order, because each
  one runs in a paw of its own.

When you can't fix a flaky test at once, put it in `tests/quarantine.txt`.
Each line has the full name of the test, a tab, and the fix that it waits
for. The suite still runs the test, and it prints `quarantined` when the
test fails, but the run doesn't fail. When a test in the list passes, the
suite says so, so that you can remove its line once the fix is in. A line
with no fix makes the suite stop before the first test, and the message
names the line.

A Rust test in quarantine has `#[ignore = "quarantine: <the fix>"]` and a
line in the same list, with its binary and its name as cargo-nextest
prints them, for example `paw-core::it model::a_test`. Run
`tests/tools/quarantine.sh` to run those tests and see their results. It
doesn't fail when they fail.

## Read the leak check

A test file must put back what its tests change, so that the next file
starts in the same state, whatever ran before it. The runner gives back
the options that paw had when the suite started after each test.
`T.fresh()` gives a new project and the default layout, with no view in a
window of its own and no window before it for `<C-w>p`. It also gives
normal mode, no open float and no quickfix list. `T.start()` also types `<Esc><Esc>` and moves the focus to the
arrange view. `T.screen(w, h)` gives the text of the screen.

The runner checks each file of `tests/`, and the test files of each
extension together, because a test file of an extension can use what an
earlier one set up. After the last test of a file or an extension, the
runner puts back the following things as they were at the start of the
run:

- the event handlers, timers and key mappings that the test code made
- the loaded extensions, so it unloads each extension that the tests
  loaded
- the audio engine, with its backend, sample rate and buffer size
- the MIDI test ports that `api.midi_test_ports` lists, and the MIDI
  ports that paw opened during the tests
- the step input controls that Lua code bound and no file saved
- the parts that the engine plays from a file (`api.engine_hold`)
- the plugin folders that Lua code added, and the kinds of plugin devices

If a handler, timer or key mapping of the test code was still there, or
an extension can't be unloaded, the runner fails a test named
`tests/<file>.lua leaves no state behind` or
`extensions/<name>/ leaves no state behind`. A change of the engine, the
MIDI test ports, the step input controls, the held parts or the plugins
fails the same test, whatever code made the change. paw reads this state
with `api.test_state`, and it puts the state back with
`api.test_state_restore`. The `changed:` line names what changed and the
first test that left the change, for example
`midi ports {} -> ports {Test Keys} (test "a song with a controller")`. To
fix the failure, put back the change in the test that made it, with
`T.after(function() ... end)`.

The runner checks a file only when all of its tests ran, so a filter with
`only` does not fail the check. The file `tests/leaks-allowed.txt` lists
the leaks that are known, one on each line, for example
`tests/model.lua hooks` or `extensions/utau/ timers`. Don't add
lines to the list. When a file no longer leaks, the runner fails until you
remove its line.

## Expect an error on the message line

paw shows an error of an event handler, a timer or a key on the message
line, and it does not stop. The runner keeps each such error while a test
runs, and the test fails when an error came that the test did not expect.
The failure names the error and where it came from, for example the
event handler or the key, and then gives the whole error with its list of
calls.

When a test checks a message that a command gives on purpose, it says so
first with `T.expect_error(pattern)`. The pattern is a Lua pattern of the
message, and the test fails if no message matches it:

```lua
T.expect_error("^a tempo is from 1 to 999 bpm")
T.keys(":tempo 0<CR>")
```

## Write a test that runs in any order

A test makes all the state that it reads, so it gives the same result
alone, under each `only` filter, and in any order of the tests of its part. The rules
below keep a test independent of the tests that ran before it:

- Start with `T.fresh()` or `T.start()`, and set each option that the
  test needs.
- Paint a view before a click in it, because a pointer handler can use
  the size and place of the last paint, which an earlier test made.
- Take the id of a part, a device, a clip or a lane from the value that
  the kernel returns, and don't write a number. The kernel counts ids
  across the tests, so a number in a test can be the id of another thing.
- Make each file and folder that the test reads under `T.scratch` in the
  test itself, and not in a test before it.
- Put back with `T.after` what the test changes outside the project, for
  example the MIDI test ports or the audio engine.
- A file does not change the start state of the paw as it loads, for
  example with an engine restart. Start the engine in the tests that need
  it, and put the state back. To check a test file for order, run the
  suite shuffled on 4 cores: `PAW_SUITE_CPUS=0-3 tests/tools/suite.sh -j 2 --shuffle`.

## Make the suite smaller without hiding tests

A smaller suite has fewer lines of test code and takes less time, and it
still guards the same rules. The count of tests is not the measure. To make
the suite smaller, follow these rules:

- Delete a test when another test already guards its rule.
- Turn tests that differ only in their input into the rows of one table.
- Measure the change with the lines of test code and the time of the
  suite, before and after. A lower count of tests alone is not a cut.
- Don't put old tests in sequence inside one test. Don't build the same
  fixture a second time inside it, and don't give it a name that joins
  rules with "and". The rule `testlint` of
  `tools/lint.lua` refuses a Lua test with three or more `do ... end`
  blocks at the top of its body, or with a call of `option.restore`, and
  `tools/rustlint.sh` refuses a Rust `#[test]` with three or more bare
  blocks `{ ... }`. The message says what to do instead.

## Check the screen with golden files

A golden file holds the screen as a person read and accepted it. A test
that checks a layout calls `T.expect_screen(name, width, height, opts)`,
and the runner draws the screen at that size and compares it with the
file `tests/screens/<file>/<name>.txt`, where `<file>` is the name of the
test file. For a test file of an extension, the file is in
`extensions/<extension>/screens/<file>/<name>.txt`. With
`opts.rows = { first, last }` and `opts.cols = { first, last }`, the test
keeps only part of the screen, and with `opts.styles = false`, it keeps
only the text. With `opts.mask_ids = true`, each digit of a node id (a
`#` and digits) is written as `N`, because the ids depend on the tests
that ran before.

Each line of a golden file is a row of the screen. Text in a style other
than the most common one is marked with the number of its style, for
example `{3:NOR}`. After the rows, a line `--` starts the list of the
styles, with the colors and attributes of each number.

To write or update the golden files of a test, follow these steps:

1. Run the test with `PAW_BLESS=1`, for example
   `PAW_BLESS=1 tests/tools/suite.sh only "a screen too small"`. The
   output has a line `bless <path>` for each file that it wrote.
2. Read each file and its diff, and check that the new screen is right.
3. Commit the files with the change, and name them in the commit message.

When a golden file is missing or different, the test fails. The message
gives the path, the first rows that differ, and the command that writes
the file. A golden file that no test uses also fails the run, with a test
named `every golden screen has a test`. The runner checks a test file only
when all of its tests ran to the end, so a filter with `only` doesn't fail
the check. A run with `PAW_BLESS=1` removes the files that no test uses.

A golden file must not hold anything that changes from one run or one
machine to the next, such as a time, a path, the user name, the load of
the processor or a list of the installed plugins. Choose a size and a
part of the screen that leave those out. Use `T.screen(w, h)` and
`find()` to check that one piece of text is on the screen, and use a
golden file to check where things are.

## Write a test that does not depend on time

The tests run on a machine that also builds and runs other programs, so a
test must give the same result on an idle machine and on a loaded one, in
a dev build and in a release build, and in any order or filter of the
tests. Follow these rules when you write a test:

- Check the behavior and never the speed. A test does not compare a time
  on the clock, a processor time or a count of frames with a number. When
  the cost is the behavior, count the work, for example the builds of an
  index or the compiles of a clip. To measure a speed, write a script in
  `bench/`, for example `bench/heavy.lua`, which reports the processor
  time with the load of the machine and does not fail.
- Don't rely on the time limit of Lua. On the clock of the tests, the
  suite sets `paw.opt.lua_limit` to 30 seconds of processor time, because
  one call of a long test can use more than the 2 seconds that paw gives by
  default. A loop that never ends still fails with a clear error. A test
  of the limit sets it itself. A shorter limit inside a call, such as the
  limit of a kind of clip's `compile`, still holds.
- Wait for an event or a state, not for a time. `T.until_` waits for a
  condition, `T.next_block` for the audio blocks, and `T.until_beat` for
  the playhead. Don't call `api.sleep` or `paw.wait` to let time pass. In
  a lesson of the tutor, an `advance` step lets the time pass, not a
  `wait` step.
- Move the clock with `T.advance` when a timer or a delay is the
  behavior, for example a double click or a delay before a stretch is
  made. The section below tells how the clock of the tests works.
- Don't set a limit of your own on a wait, and don't write a local wait
  with a deadline. The waits of `T` share one limit, and a wait that gets
  to it shows a fault.
- Check that a thing does not happen only after the kernel did its work,
  for example after `T.next_block`. A check that nothing happened in some
  milliseconds passes on a slow machine for the wrong reason.
- Check sound in an offline render with `T.render`. To check a meter,
  play some blocks with `T.next_block` and read the meter with
  `T.meter`, not with `:meter()` after a wait. To wait for a level, use
  `T.level(part)`, which reads the meter after the engine plays one more
  block, for example in `T.until_`.
- To check that a device plays while you type keys or send notes, use
  `T.wakes`. A device sleeps through silence and wakes when it makes
  sound, so `T.wakes` reads no meter.
- Make a plugin or a helper process that the test controls wait for the
  test, and don't compare a delay with a deadline. A plugin takes these
  test commands through `paw.api.device_call(id, command, data)`:
  - `sandbox.hold` and `sandbox.release`: a plugin that is loading stays
    loading until the test releases it. `T.settle` doesn't wait for it.
  - `sandbox.hang`: a plugin that has not started to load hangs while it
    is made, and a running plugin stops answering, with the plugins of its
    kind that paw makes after it. The data `0` ends it.
  - `sandbox.deadline`: paw gives up on that plugin after the milliseconds
    in the data, as it would on one that hangs. For a running plugin, a
    render waits that long for a block of a plugin of its kind.
- Wait for `device.state_applied` to know that a plugin took on a state
  that paw gave it, and not for a time.
- Make all of the state that the test reads. Start from `T.fresh()`, and
  put back what the test changes with `T.after`.

### Step the clock of the tests

The suite runs paw with `--clock manual --audio step`. On the manual
clock, the time that timers and delays wait for (`paw.api.now()`) moves
only when a test moves it, so a test of a delay always gives the same
result. On the `step` backend, the audio engine plays a block of sound only
when the clock gets to the end of that block, so a meter after some blocks
has the same value in each run. A test that starts the engine again with
`paw.api.engine_restart` names no backend, and the engine stays on `step`.

The background work of paw, such as a bake, a render or a measurement of the mix, waits on this clock until the next turn of the kernel, and then runs to its end in the order it was asked for. So a test sees the end of each job in the same turn in each run. The loading of a plugin, the threads of a plugin and a helper program still take their own time.

| Helper | What it does |
| --- | --- |
| `T.settle()` | Runs the loop of the kernel until the timers that are due have fired, and the bakes, plugin loads, renders and measurements of the mix have ended. It also waits until the files of stretched clips are hashed, so the stretches that wait for them are asked for. The clock doesn't move. Work that paw does when it has nothing else to do, such as the garbage collector, doesn't count as work. A job that looks again and again at no delay doesn't count either. |
| `T.advance(ms)` | Moves the clock by `ms` milliseconds. Each timer and delay that comes due in that time runs in its order, the audio engine plays the blocks of that time, and then the kernel settles. |
| `T.next_block(n)` | Plays `n` blocks of sound, so that a change that the test made is heard. The clock moves by the time of the blocks. |
| `T.meter(part)` | Gives the left and right levels of the meter of a part after the blocks that played last. |
| `T.level(part)` | Plays one more block and gives the left level of the meter of a part. Use it to wait for a level in `T.until_`. |
| `T.until_(cond, what)` | Settles, and then checks `cond`. When nothing is left to do and `cond` is still false, it fails with `nothing is left to do, and <what> is false`. A timer that waits for the clock isn't work that is left. Before it fails, the audio engine plays about two seconds of blocks, so a meter can fall. The clock moves with these blocks. |
| `T.advance_until(cond, what, ms)` | Moves the clock from one timer or delay to the next until `cond` holds. When no timer waits, or while a helper program works or the song plays, the clock moves by one audio block at a time. While a helper program owes an answer, or works until it ends, the clock doesn't move: the wait is for the program. It fails when `ms` milliseconds have passed on the clock. |
| `T.until_beat(beat)` | Plays the song until the playhead gets to `beat`. |
| `T.until_meters_at_rest()` | Waits until no meter of the audio engine shows a level. A meter falls while the engine plays, so the sound of an earlier test can still show. The clock moves one block at a time, for at most five seconds. Then it puts out the peaks that the screen holds and the clip lights. Use it before a test draws or compares a meter, or waits for the engine to rest. |

A test fails with `missed wakes` when work on another thread ended and
paw found it only on its safety check, a quarter of a second later.
The bug is in paw, not in the test: the thread did not wake paw when
it ended. The `:messages` log names the kind of work. The background
jobs of paw can't cause it, because paw wakes itself at the end of each job.

For example, a test of a delay of 150 ms checks the state after
`T.advance(149)` and again after `T.advance(1)`. On this clock,
`paw.wait(ms)` in a test does the same as `T.advance(ms)`.

A wait for work on another thread has one limit of real time, the same for
all tests. A wait that gets to the limit fails with `stalled`, and it shows
a fault.

A test also has a limit of ten minutes on the clock. A test that waits
again and again past it fails with `the test ran more than 600000 ms of
the clock`.

A test that needs real time is a live test. Mark it with a third argument,
for example `T.test(name, fn, { live = "it plays in real time" })`. After
the other tests of a part, the suite runs its live tests in a second paw
on the real clock (`PAW_TEST_LIVE=1`). Keep the live tests few, and
say in `live` what needs real time. A file can hold only live tests, for
example `tests/live_limits.lua`, so that the reads of the clock stay out of
the other test files.

The rule `testlint` of `tools/lint.lua` checks the test files for a sleep, a read of the clock
or a speed check, and the commit hook and `nix flake check` run it. The file
`tools/lint/testlint-allowed.txt` lists the uses that the tests have today, one
line `<file>#<pattern> <count> <reason>` for each. A count that goes up fails, so a
new test can't add one. A count that goes down also fails until you make
its line smaller, so the list only gets shorter. Run
`luajit tools/lint.lua testlint` to check the tree, and
`luajit tools/lint.lua testlint counts` to print the counts of today.

The same check also fails on a test file that reads your computer: a read
of `HOME`, `USER` or `LOGNAME`, a read of `/etc/passwd`, or a path that
starts with `/home/`. The check has no allow-list for such a read. A Lua test of `~`
uses `T.home()`, which gives the test a home folder of its own.

## Count the Lua that a key runs

A test that guards the cost of a key counts the calls of the kernel into
the Lua runtime, and never a time. `T.keys` types keys straight into the
keymap of the runtime, so the kernel makes no call for them. Type the keys
with `T.input` instead:

```lua
local calls = T.input("j")
T.eq(calls.key, 1, "the kernel gave the key to Lua")
T.eq(calls.render, 1, "and Lua drew the frame that the key asked for")
```

`T.input` first draws the whole frame that waits, as paw draws it after
the turn before a key, and doesn't count it. So the frame that the setup
of the test asked for isn't counted as the frame of the key. Then
`T.input` sends each key to the input of the kernel, as the terminal
sends it, and takes one turn of the kernel for each key. After each turn,
the kernel draws the frame that the turn asked for, also when no terminal
shows the screen. `T.input` returns when the turns end, and the clock
doesn't move. A reload or a quit that a key asks for isn't done.

`T.input` gives a table with the count of each call that the kernel made
in the turns of the keys, by the name of its entry point in
`paw._kernel`, for example `key`, `render`, `render_live`, `close_turn`
and `timer`. The field `refused` counts the calls that a full Lua heap
didn't let start, and no Lua ran for them.

The field `events` counts the change events that Lua took.
The fields `cursor_reads`, `scroll_reads` and `zoom_reads` count the
times that Lua read the cursor, the scroll of a window and a zoom from
the kernel: the vertical zoom of a window, or the columns of a beat of
the arrange view. The field `rows_built` counts the times that the
kernel built the rows of a window of the arrange view again, because a
part, a fold, a scope or an open row changed. The field `styles_made`
counts the styles of highlight groups that the kernel made again, because
a view read a group that changed since its last read, or that it never
read. Each field is a number, and 0 when no such call was made.
`paw.api.kernel_calls()` gives the counts since paw started, in the same
shape.

## Run the Rust tests

1. To test one crate, run `cargo nextest run -p <crate>`. The tests of
   `paw-mcp` start the `paw` program, and they don't build it. When you
   test `paw-mcp` alone, run `cargo build -p paw-tui` first, or set
   `PAW_BIN` to the path of a `paw` program.
2. To run all the Rust tests, run
   `cargo nextest run --workspace --exclude paw-gui --profile gate`. The
   profile `gate` leaves out the Lua suite, which `tests/tools/suite.sh`
   runs.
3. If a test of a file format fails because its output changed, run
   `cargo insta review`. It shows the difference from the saved file in
   a `snapshots/` folder. Accept the change only when the new output is
   correct, and commit the changed file with the code.
4. Some tests need the hardware of the machine: a user that may run a
   thread in real time, and an ALSA sequencer. They're marked
   `#[ignore = "hardware: ..."]`, and the normal run skips them. To run
   them on a machine that has that hardware, run
   `cargo nextest run -p paw-engine --run-ignored all`.

## Check the MCP server with mcpscore

`tools/mcpscore.sh` checks `paw-mcp` against the MCP specification and
its good practices with mcpscore, and fails when the score is lower than
the score that the script expects. It fetches mcpscore from PyPI with
`uvx`, so it needs the network, and `nix flake check` doesn't run it.
Run it before you push a change to `crates/paw-mcp`, to a crate that
`paw-mcp` builds from, to `crates/paw-core/src/api`, to `runtime/lua` or
to `Cargo.lock`.

1. Build the server and the kernel with `cargo build -p paw-mcp -p paw-tui`.
   The script uses `target/debug`, or the binaries that `PAW_MCP_BIN` and
   `PAW_BIN` give.
2. Run `tools/mcpscore.sh`. It prints each rule, and the last line says
   whether the score passes. A rule that fails has a line that starts
   with ❌ and says why.
3. To check only when your branch changed the server or what it builds
   from, run `tools/mcpscore.sh --changed-since main`.
4. If your change raises the score, write the new score in `MIN_SCORE` at
   the top of the script, so that a later change can't lower it.

The run is sealed like the other tests. It has a scratch home and a scratch
cache for `uvx`, and the server starts a kernel of its own with `--audio null
--clean --no-plugins`.

## Run the fuzz targets

The fuzz targets in `fuzz/` feed random input to the code that reads files
and messages from outside paw, and they report each input that makes paw
panic, stop responding or run out of memory. They need cargo-fuzz and a nightly Rust,
which the dev shell doesn't have, so they are meant for CI.

1. To check that the targets compile on stable Rust, run
   `cargo check -p paw-fuzz`. A plain `cargo build` or `cargo test` skips them.
2. With cargo-fuzz and a nightly Rust, run `tools/fuzz.sh` to run each target
   for 200000 inputs, or `tools/fuzz.sh build` to only build them.
3. If a target fails, its input is in `fuzz/artifacts/<target>/`. Write a
   plain test in the crate that crashed, from that input, and fix the code.

## Check that the sound did not change

The render gate renders the demo song, the song of the render tests, the
saved demo project and four songs of the lessons. It hashes each file and
compares the hashes with `tests/render-gate/hashes.sha256`. It takes a few
seconds.

1. Run `tools/render-gate.sh`. It says that the files render bit-identical,
   or it names each file that changed and exits with 1.
2. If you meant to change the sound, run `tools/render-gate.sh --update`.
   Commit the new hashes with the change, and write in the message why the
   sound changed.

The gate does not cover the end-to-end scenarios. They build their
projects with keys and keep no project file.

The hashes depend on the processor and on the build, because a sum of
floating point numbers can come out a little different on another
processor or with other compiler settings. Run the gate with the release
binary, on the machine that made the hashes. If the gate fails on main
with no change, the hashes don't fit your machine, so don't run
`--update` there.

## Run the end-to-end scenarios

The end-to-end scenarios act as a person who works on a song for many
days. The **Extended tests** workflow runs the short mode every night. Run
them yourself only for the release check before a tag, and run
the Lua suite to test a change. The suite and the default
`nix flake check` do not run the scenarios. Their design is in
[About the end-to-end scenarios](../explanation/about-the-e2e-tests.md).

1. Build paw: `cargo build --release`.
2. Run the mode that fits the check:
   - For a pull request, run the short mode: `tests/tools/e2e.sh --short`.
   - For the check of each night, run all the days with some seeds:
     `tests/tools/e2e.sh --seeds 1-3`.
   - For a release, run all the days: `tests/tools/e2e.sh`.
3. Read the last line, which is `all passed` or the number of scenarios
   that failed.

You can choose what runs:

- To run one scenario, give its name: `tests/tools/e2e.sh song`. To run
  another seed, give it: `tests/tools/e2e.sh song --seed 7`.
- To run some seeds, give a range or a list: `--seeds 1-5`, `--seeds 3,7,12`.
  Each seed has its own approved renders.
- To run only the first days, give their number:
  `tests/tools/e2e.sh song --days 2`.

If a failure shows, run the command that its `repeat:` line gives, and
look at the folder that its `kept:` line gives. If the sound of a scenario
changes on purpose, approve the new renders with
`tests/tools/e2e.sh song --seeds 1-3 --approve`, and commit
`tests/e2e/golden/song.json` with the reason for the change.

The scenarios use `--audio null`, no plugins, and their own home and XDG
folders under `target/test-scratch`. They need no display and no network.
The GitHub Actions workflows don't run these recording scenarios.

## Run the tests of the graphical window

1. Run `cargo test -p paw-gui`.
2. If a scenario fails, look at `target/tmp/window/<scenario>`, which
   holds `failure.png` and the output of the window.
3. To run the tests marked `#[ignore]`, run `cargo test -p paw-gui -- --ignored`.
   They are a measurement of how reliably the tests read the screen
   (several minutes), and known bugs, if there are any.

The window tests need `Xvfb`, `openbox`, `xdotool`, ImageMagick and
`tesseract`, and the MP3 test also needs `ffmpeg`. The dev shell has all of
them. If one is missing, the tests say which one and pass.

Each scenario starts Xvfb on a free display from `:120` up, with openbox
and no session bus. A scenario claims its display number with a file in
`/tmp`, so two test runs at the same time do not share a display. Nothing
goes to your desktop. A scenario opens its window when openbox
runs, and it gives the window the input focus before the first key.

The tests use xdotool for the pointer and the keys. They find menu entries
and buttons with tesseract, which reads a picture of the window, and then
they ask the kernel what it holds.

## Check the documentation

1. To check the docs with Vale, run `tools/vale.sh`. Vale must report 0
   errors. To check only the pages that you changed, give them:
   `tools/vale.sh docs/how-to/run-the-tests.md`.
2. To check the Lua API, run
   `tests/tools/run.sh --clean --no-plugins -l tools/apidoc.lua check`.
   It names each function that has no doc comment, and it says if a
   Teal declaration or a schema that git keeps is out of date.
3. If you changed the signature of a function, or a Rust type of the
   kernel's data, or you added a Teal module, make the declarations again
   and commit them: `tools/apidoc.sh regen`. The API
   reference (`docs/reference/api.md`) is not in git: the tests make it
   again when a doc comment changes, and `tools/apidoc.sh` makes it at
   any time.
4. If you changed a lesson of the tutor, make the course again:
   `tests/tools/run.sh --clean --no-plugins -l extensions/tutor/make-docs.lua`.

Vale checks `README.md`, `AGENTS.md`, `docs/`, the READMEs of the crates
and the extensions, the `doc/` pages of the extensions, `bench/README.md`
and `bench/DAWS.md`. It does not check `bench/RESULTS.md`, because
`RESULTS.md` is a log of measurements with their dates. The Lua suite
checks that the API reference and the course agree with their sources.

## Run the checks of the flake

Run `nix flake check`, which builds paw and runs the following checks:

- The Rust tests that need no display, audio device or Lua suite, with
  cargo-nextest. They must pass, and a test fails when its output is not
  the same as the saved file in a `snapshots/` folder. The tests of
  `crates/paw-tui/tests/remote.rs` and `safety.rs` don't run there. They
  start paw processes and wait for them on the wall clock, for example 3.5
  seconds before a kill, so in the build, with 2 cores, their result would
  depend on the load. The `gate` profile runs them.
- Clippy with `--deny warnings`, which fails on a finding of the lints in
  `Cargo.toml`. A module that still has findings says so with
  `#![expect(clippy::<lint>, reason = "debt: pay down")]`. When you fix the
  last finding of a lint in a module, clippy fails until you delete that
  line, so the list of debts only gets shorter.
- rustfmt, which reports what it finds and does not fail.
- The check for WebAssembly (`tools/wasmcheck.sh`), which fails when
  `paw-scene` or `paw-model` does not build for `wasm32-unknown-unknown`.
  Run the script in the dev shell to check it before a push.
- The pattern rules of the Rust code (`tools/rustlint.sh`), which run
  `ast-grep scan` and `ast-grep test` on the rules in `tools/ast-grep`. The
  rules refuse a function that only gives a constant, a
  `#[serde(default = "...")]`, a helper such as `is_zero`, `deny(warnings)` in
  the source, a module of
  the model in `paw-model` that names a higher module of that crate, a field of paw-core's `Session`
  that is not a group of state from a module of its own, and the name
  `Session` in a module that keeps the state of a part of the session. The rule of `tools/ast-grep/writes`
  refuses a write of a file in paw-core that does not claim its path,
  outside the files of `tools/ast-grep/writes/allowed.txt`.
- The check of the writes of files by Lua (the rule `write` of
  `tools/lint.lua`), which fails on `io.open` to write, `os.rename` or
  `os.remove` in the runtime or an extension outside
  `tools/lint/write-allowed.txt`.
- `cargo machete`, which fails on a dependency that no code uses, and
  `cargo deny check bans licenses sources`, which fails on a license that
  `deny.toml` does not allow.
- Clippy with `--deny warnings` and the tests of each Rust crate of an
  extension, for example `extension-sampler-clippy` and
  `extension-sampler-tests` for the crate in `extensions/sampler/native`.
- Vale on the documentation, which fails on an error.
- The checks of the Lua and Teal code, which fail on a problem: the types
  of the Teal files (`tools/tlcheck.sh`), `luacheck` on the Lua files, and
  the format of both with StyLua and cerulean.
- The check of the API reference and the Teal declarations
  (`tools/apidoc.lua check`), which fails when a file that it makes and
  git keeps is out of date, when a public function has no doc comment, or when an `any` is
  not on its allow-list.
- The check against tests that depend on time or on your computer,
  the rule `testlint` of `tools/lint.lua`, which fails on a count over
  `tools/lint/testlint-allowed.txt` and on any read of the home folder or the
  user name.

The Lua suite and the window tests do not run in the build. They need an X
server, plugins and their own directories, and a build sandbox does not
have them.
