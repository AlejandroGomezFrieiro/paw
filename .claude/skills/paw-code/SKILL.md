---
name: paw-code
description: "How to write and change code in paw (Rust, Teal and Lua). The loop of implement, test and three rounds of refactor, and the rules for code style, tests, maintainability, comments and logic. Use it for each ticket that changes code, and for each review of code."
---

# Code in paw: implement, test, refactor

Use this skill for each change of code. It adds a method to the rules for agents
(the instructions for agents). The language skills give the details: `rust-skills` for
Rust, `teal` for Teal, `paw-extension` for extensions, `prune-tests`
for tests. The owner took these rules from the workflow
`rust-programming.md` of `stackpress/rust` (2026-11-22) and adapted
them to paw.

## 1. The loop

1. **Find the contract.** Read the code, its callers, its tests and the
   ticket. Find the owner of the feature: the module that a person
   opens first to change it. Write down what must change and what must
   stay the same: the order of effects, the errors, the undo step, the
   message to the user. Keep the changes of other people. If the
   change alters a contract (a trait, a saved type, a file format, a
   `paw.*` function, a layer), use the skill `architecture` first.
2. **Make it work with little code.** Write the smallest clear code
   that gives the behavior. Do not add a layer, a trait or a registry for a
   future need. Refactor only what stops you now.
3. **Prove it.** Write the tests of part 3. Fix each real failure before
   you say that the code works.
4. **Round 1: logic.** Read each path of the code with the signals of
   part 6. Make hard decisions clear: a named predicate, an early return,
   a short function, a table. Keep the behavior: the order of matches,
   the first error, the undo step. Run the tests again.
5. **Round 2: responsibility.** Ask the questions of part 4. Move code to
   the module that owns it. Keep code that belongs together in one place.
   Remove a wrapper that adds nothing. Run the tests again.
6. **Round 3: consistency and comments.** Make the code like the code
   next to it: names, errors, options, how a command or key is added.
   Apply part 5 to the comments. Run the tests, the format check and the lint checks again.
7. **Repeat a round when it is necessary.** Do three rounds at least. A
   round with no change is correct when you write what you examined and
   why the code is clear. Do not make changes only to fill a round. Do
   not change the style of code that is already clear.
8. **Report each round.** Give what each round found and changed, or
   what it examined. Give the checks that you ran, and what you are not
   sure of.
9. **Check the Definition of Done.** Each ticket has a Definition of
   Done. Before you hand back the work, give the evidence for each item:
   the acceptance criteria, the tests, the checks, the docs, the
   architecture documentation and the report. Start the report with the
   changes that you need outside your branch: the file, the place and
   the exact edit. Do not make these changes yourself.

## 2. Code style

- Use clear names. Do not abbreviate. Name the domain, the stage or the
  owner: `take_lane`, `fold_state`, not `helper`, `manager`, `util2`.
- Make imports and exports explicit. A module exports what its callers
  need and no more. In Rust, use `pub(crate)` where it is possible. The
  lint `unreachable_pub` finds a `pub` item that no other crate can use.
- Use a concrete struct, record or function first. Add a trait or an
  interface only when two adapters use it now (one adapter is a seam on
  paper). No Factory in paw's own types; use a Builder for a value with
  many optional settings.
- Make a wrong state difficult to write: one `enum` type with all of its
  cases, not two flags that can disagree. In Teal, use a record type and
  an `enum` type, and no `any` where a value has a shape.
- A fallible input (a file, a project, a user command, a plugin) gives
  an error or a message, not a panic or a stack trace (rule 6).
- A fix of a crash has a test that crashed on the old code.
- Do not weaken a lint with `allow` or with a cast to make a check pass.
  If a rule is wrong, write why in the report.
- In Rust: borrow a value in place of a clone, but not when lifetimes
  make clear ownership hard to read. On the audio thread: no lock, no allocation, no wait.
- In Rust: each crate uses the lints of the workspace (`[workspace.lints]`
  in the top `Cargo.toml`). `cargo clippy --workspace --exclude paw-gui
  --all-targets -- -D warnings` reports 0 warnings. Keep it at 0. Write a
  `// SAFETY:` comment above each `unsafe` block, in tests and examples too.
- Today's debt is `#![expect(clippy::<lint>, reason = "debt: pay down")]`
  at the top of a module. Do not add one for new code: fix the cause.
  When a module is clean, `unfulfilled_lint_expectations` fails the build
  until you delete the line, so the debt only goes down. Do not write
  `#[allow]`: `allow_attributes` refuses it. Count the debt of a crate
  with `grep -rc 'expect(clippy::' crates/<crate>`.

## 3. Tests

The skills `rust-testing` and `lua-testing` give the details for each
language: the helpers, the commands, and the kinds of test to write.

- A test proves a behavior that a user or a caller relies on. It fails
  only when that behavior breaks (`prune-tests`). It does not copy the
  steps of the implementation.
- Test the edges: empty, zero, the first and the last item, an unknown
  value, an error, the undo step. A fix of the user experience uses the
  real keys.
- Where a result depends on a combination (mode and selection and view,
  for example), write a small table of the cases that change the result,
  and test each row.
- Make each new test fail once. Break the rule in the code by hand (one
  line: `>` to `>=`, `and` to `or`, a negation removed, an error lost),
  see the test fail with a clear message, and put the line back. Name the
  mutation in the report. A property or model test prints its seed and
  the shrunk case.
- Before you write a test, read the rules for it in `lua-testing` (part
  13) or `rust-testing` (parts 1, 3, 6 and 15), and the rules for a cut in
  `prune-tests`. A change of tests reports the count, the lines of test
  code and the time, before and after.
- **No test depends on time or load.** No sleep, no deadline as an
  assertion, no count of frames, no "done when idle". Wait for an event
  or a state, or step the clock. A time in milliseconds goes to
  `bench/` and not into a pass or a fail. A test that fails under load is
  a bug in the test.
- A test leaves no state behind: options, keys, hooks, tabs, files.
- Do not make a test pass by a retry, a wider tolerance, a skip, or an
  assertion that is always true.

## 4. Maintainability

Look for these signals in the code that you change:

- **Too much in one file.** One file holds several concerns that are not
  related: state, keys, drawing, the file format, rules of the domain.
  Split it only when the file makes the next change hard to find.
- **No owner.** The behavior of one feature is in many places that are
  not related.
- **A place for left-over helpers.** A helper of one feature belongs
  next to that feature. A shared module holds only what all use.
- **Hidden links.** A caller must know the internals of another
  module, or a small change needs edits in files that are not related.
- **Too many small files.** Do not split a small file that is about one
  thing, or a private flow that only one caller uses.
- **A column of time that a view computes itself.** A view finds the
  column of a beat only through the time axis (`paw.axis`, the file
  `runtime/lua/paw/axis.tl`). The axis puts a beat in the cell that holds
  it. A box starts in the cell of its first beat, and what is inside it
  is placed with the box's `phase`. the rule zoom of `tools/lint.lua` refuses `* zoom`
  and `/ zoom` outside the axis.
- **A reference to a higher layer.** A module of the runtime reads only
  its own layer and the layers below it. [The layers](layers.md) gives
  the order, and the rule layers of `tools/lint.lua` checks it.

Ask these questions, and name what moves:

- Where does a person look for this behavior first?
- Which module owns this code?
- Which file must become smaller?
- What must stay where it is, because a move adds only ceremony?

Do not write "clean this up". Name the responsibility that moves and
where it goes.

## 5. Comments

- Write no comments in the code. Clear names, small functions and tests
  tell how the code runs. The hook `tools/comment-hook.py` reports each
  comment that an edit adds; the skill `no-comments` gives what stays.
- Doc comments (`///`, `//!`, `---`, `/** */` in Nix) give the contract
  of an item, and the reason when the code cannot show it. For a field
  of state: what it holds and what must always be true of it.
- A doc comment that only repeats the name is noise: delete it.
- Change the doc comment in the same edit as the code. A doc comment
  that is not true is a defect.
- Language: doc comments are internal text, in Simplified Technical
  English. The doc comments that `tools/apidoc.lua` reads are external
  text: they use `plain-writing`.

## 6. Logic signals

These are lenses for a review, not numbers to report.

- **Paths.** How many paths through the code must a test prove?
- **Depth.** A condition in a condition in a loop; a callback with
  guards in it.
- **Hard conditions.** Many `and` and `or` in one condition, mixed
  negation, the same part twice, concerns that are not related in one
  condition.
- **Combinations.** Modes, selections, options, kinds of part, states of
  the transport: which combinations change the result, the effect or the
  error?
- **Untested branches.** The `else`, the default, the error, the empty
  case, the first match in an order, a failure of a process or a file.
  Line coverage does not prove branch coverage.
- **Fan-out.** A function that both decides and calls many modules is a
  risk. Split the decision from the calls.
- **The same rule twice.** The same decision in two modules, or in the
  code and the docs. Put it in one place when that removes a risk of
  disagreement.

## 7. The tiers of checks

Each check runs in one tier. A tier runs its own checks and the checks
of the tiers above it in this list. Run the commands in the dev shell.

The dev shell's cargo is `tools/bin/cargo`. When `heavy` is on `PATH`,
each cargo command waits in the machine's queue, so that many agents can
build and test their own worktrees together. Use `cargo check` and
`cargo clippy` for most checks of Rust: they do not link. The suite
builds the dev paw of the worktree only when its Rust differs from the
main checkout. Do not make a release build: CI makes it.

The hook `.githooks/pre-commit` runs at each commit, in each worktree.
The command `git config core.hooksPath .githooks` turns it on once. It
runs `tools/hygiene.sh`: no `*.orig` or `*.rej` file, and no id of the
local task board. It also runs `luajit tools/lint.lua` (one walk of the kept files,
the rules in `tools/lint/`), and `tools/rustlint.sh` when that file
exists.

`tools/rustlint.sh` runs the ast-grep rules of `tools/ast-grep/rules` (`ast-grep scan` and
`ast-grep test`). `nix flake check` also runs `cargo machete` (unused
dependencies) and `cargo deny check bans licenses sources`
(`deny.toml`).

The project hook
`tools/guard-hook.py` refuses `cargo test --workspace`, a build of
paw-gui, `tests/tools/loaded.sh` and `tests/tools/e2e.sh` before they
run.

`tests/tools/suite.sh` runs the Lua suite under cargo-nextest. The test
binary `paw-lua-suite::lua` (`tests/harness`) gives nextest one test for
each part: a file of `tests/`, or the test files of one extension. Each
part runs in a paw of its own, in the environment of `tests/tools/env.sh`.

`.config/nextest.toml` holds the limits: the profile `lua` runs four
parts at a time, `lua-one` (for `only` and `repeat`) one, and the test
group `lua` never more than four. The harness stops a part that runs
five minutes after it has its slot (`PAW_SUITE_LIMIT`, `TIMEOUT`);
nextest's timer is an outer bound of 30 minutes. A part that leaves a process fails (`LEAK-FAIL`). A paw of
the suite has `PAW_TEST_IN_SUITE`, and the suite does not start when it
is set: a test cannot start the suite again.

The environment of a part is sealed: `tests/tools/env.sh` and the harness
set `TERM`, `COLORTERM`, `LANG`, `LC_ALL` and `TZ`, remove `NO_COLOR` and
the display, and give a scratch home. A test gets the same result in your
terminal, on CI and in the Nix build. By default each part runs in a paw
of its own. `PAW_TEST_GROUPS=1` (off by default) lets the small parts
share a paw, and `tests/harness/alone.txt` lists the parts that run alone.

The slots of the machine cap all the runs of the suite together. Before
it starts paw, each part takes one slot: a lock file in
`$PAW_SUITE_LOCKS` (else `/tmp/paw-suite-locks`). `$PAW_SUITE_SLOTS`
gives the number of slots (else 4). A part waits for a free slot. A part
that cannot take a slot fails with "suite: cannot take a slot".

| Tier | When | Commands |
| --- | --- | --- |
| Edit loop | After each change, on one area | `cargo check -p <crate>`, `cargo clippy -p <crate> --tests`, `cargo nextest run -p <crate>` (one crate only), `tests/tools/suite.sh only "<words>"` |
| Before a commit | The tests of the change, and the lints | `tests/tools/suite.sh only "<words>"` for each area that the change touches, `cargo nextest run -p <crate>` for each crate that it touches, `tools/render-gate.sh` (when the change can alter the sound), `tools/tlcheck.sh`, `luacheck .`, `tools/fmtcheck.sh`, `luajit tools/lint.lua`, `tools/vale.sh <pages>`, `paw --clean --no-plugins -l tools/apidoc.lua check` |
| Before a push | All the tests, in the shape of CI | `PAW_SUITE_CPUS=0-3 tests/tools/suite.sh -j 2 --shuffle` (the full suite on 4 cores, shuffled; it prints the seed), `tests/tools/suite.sh` (the full suite), `nix flake check`, `cargo nextest run --workspace --exclude paw-gui --profile gate` (the Rust tests: the profile leaves out the Lua suite), `tests/tools/quarantine.sh` (it runs and reports the quarantined Rust tests, and does not fail), `tools/mcpscore.sh --changed-since main` (see below) |
| Test tiers | Nightly and on demand in GitHub Actions; `--tier` on your machine | The tests that a tier holds (below) |
| Extended tests | Nightly and on demand in GitHub Actions | The jobs of the workflow Extended tests (below) |
| Other extended checks | Only when the owner asks | `tools/fuzz.sh` (each fuzz target), the property tests with `PROPTEST_CASES=10000` and a new `PROPTEST_RNG_SEED`, `bench/fuzz.lua` with the seeds 1 to 50 (`paw --clean --no-plugins -l bench/fuzz.lua <seed> 1000` through `tests/tools/run.sh`), `cargo mutants --in-diff <the diff of the day>`, a coverage report (information only), `tests/tools/e2e.sh --seeds 1-3` |
| Release | Before a tagged version | `tests/tools/e2e.sh` (all the days), `tests/tools/suite.sh plugins`, the build and tests on each platform |

`tools/mcpscore.sh` audits `paw-mcp` with a pinned mcpscore (PyPI,
through `uvx`). It runs before a push and in the merge checks, because
it needs the network and `nix flake check` has none. With
`--changed-since <rev>`, it runs only when the diff touches one of these:

- `crates/paw-mcp` or a crate that it builds from (`cargo tree`).
- `crates/paw-core/src/api` or `runtime/lua`, which the server embeds.
- `Cargo.toml` or `Cargo.lock`.

It uses the binaries of `target/debug`, or `PAW_MCP_BIN` and `PAW_BIN`.
It exits 3 when the score is under `MIN_SCORE`, in points. When a change
raises the score, write the new score in `MIN_SCORE` in the same commit.

A test that is too costly for each commit gets a test tier and stays in
the suite. The default run skips it, and it runs nightly and before a
release:

| Test tier | What goes in it | How to mark it |
| --- | --- | --- |
| `window` | A Lua test of a path that only the graphical window uses | `{ tier = "window" }` |
| `release` | A test of real REAPER, of plugin packages that the dev shell lacks, or of full lessons of the tutor | `{ tier = "release" }` in Lua, `#[ignore = "release tier: <why>"]` in Rust |
| hardware | A Rust test that needs an audio or MIDI device | `#[ignore = "hardware: <why>"]` |

`tests/tools/suite.sh --tier window|release|all` runs the Lua tiers
(`PAW_TEST_TIERS`), and `cargo nextest run --run-ignored all` runs the
Rust ones. The end of a run names the count that each tier skipped.

On GitHub, the workflow CI runs on each push. It runs `nix flake check`.
It also runs the Lua suite on a dev build, on 4 cores, with the number of
the run as the seed: `sh tools/ci-lua.sh dev -j 2 --shuffle <seed>`. The
workflow Extended tests runs each night:

| Job | What it runs |
| --- | --- |
| `lua` | The suite on a release build with `--tier all`: one part at a time, 2 parts at a time shuffled, and with `PAW_TEST_GROUPS=1` (it does not fail the workflow) |
| `properties` | The property tests with `PROPTEST_CASES=10000` and the number of the run as `PROPTEST_RNG_SEED` |
| `rust-tiers` | Every Rust test, the ignored ones too (`--run-ignored all`), without the quarantined tests, `midi_ports::` and paw-gui |
| `e2e` | `tests/tools/e2e.sh --short` |

The workflows keep `target/nextest/lua/junit.xml` and
`target/test-scratch/suite.out`. A shuffled run also keeps its seed. To
get the same run again, run `PAW_SUITE_CPUS=0-3 sh tools/ci-lua.sh
<dev|release> [--tier all] -j 2 --shuffle <seed>` in the dev shell.

The flake policy:

- No retries anywhere. nextest keeps `retries = 0`.
- A flaky test goes into quarantine: a line in `tests/quarantine.txt`,
  with the full name of the test, a tab, and the fix that it waits for.
  Write the fix in words, not as a ticket id. A Rust test also gets
  `#[ignore = "quarantine: <the fix>"]`.
- A quarantined test runs and reports. Its failure does not fail the run.
- The list only gets shorter. When the fix is merged, remove the line.
- To find a flaky test, use `tests/tools/suite.sh repeat 20 only
  "<words>"` and `--shuffle <seed>` (skill `lua-testing`, part 10).

## 8. Not in force yet

- Coverage floors (70 % of lines for each crate that changes). paw has no
  coverage tool for Lua and Teal yet. Measure Rust coverage only when a
  ticket asks for it.
- The lints `missing_docs` and `unwrap_used` as errors. The workspace
  lints do not have them yet.
