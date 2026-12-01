# The repository cleanup: an audit of what git keeps

Status: approved by the owner on 2026-12-01, with the recommendations of
part 6. Two changes from the table: `nix/zerv.nix` and `packages.zerv` go,
because no release process uses `zerv`. The guard rules of the queue go
to the owner's setup with the rule of Backlog, and `tools/bin/cargo` keeps
the queue only when heavy is on `PATH`.

## 1. The goal and the method

Git must keep only what each user and each contributor needs. The tools
of the owner's own setup go to a place outside git: a local folder that
`.git/info/exclude` names, the owner's NixOS configuration, or a
separate repository. A fresh clone must then build, test and accept a
commit without them.

The audit reads each file, and then finds its users with `git grep` in
`flake.nix`, `.githooks/`, `tests/tools/`, `tools/`, `docs/`, `AGENTS.md`
and `.claude/`. The audit is of `main` at commit `c766557`.

The table has one row for each tracked dot file and dot folder, each
file under `tools/` and `nix/`, each agent file, and each output of the
flake. A group of files that has one purpose and one verdict has one
row, with the count of its files. `.orchestrator/` and `architecture/`
are not in git, so they are not in the table.

### 1.1 The columns

- **Who needs it**:
  - **U**: any user of paw.
  - **C**: any contributor, and CI.
  - **A**: a contributor who works with a coding agent.
  - **O**: only the owner's machine and workflow.
- **Verdict**:
  - **keep**: it stays in git as it is.
  - **keep, edit**: it stays, but some lines name the owner's setup.
    The part "The lines of `AGENTS.md` that name the owner's workflow" gives the lines.
  - **optional**: it stays, and it works when the owner's tool is
    absent.
  - **move**: it goes out of git.
  - **owner decides**: the ticket tells the audit to ask the owner.
- **Breaks if it moves**: what fails in a fresh clone, and the files
  that must change in the same commit. "Nothing" means that no tracked
  file uses it.

## 2. The table

### 2.1 Dot files and dot folders at the top

| Path | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `.cargo/config.toml` | Sets `TARGET_CFLAGS` for the LuaJIT hook of the watchdog. | U | keep | | A build from source loses the stop of Lua that runs away. |
| `.config/nextest.toml` | The profiles of nextest: `default`, `gate`, `lua`, `lua-one`, and the test groups. | C | keep | | `tests/tools/suite.sh` and `tests/harness` stop. |
| `.envrc` | `use flake` for `direnv`. | C | keep | | Nothing. A contributor with `direnv` loses the shell. |
| `.git-blame-ignore-revs` | The commit of the whole-tree format, for `git blame`. | C | keep | | Nothing. `docs/explanation/about-teal.md` names it. |
| `.githooks/pre-commit` | The fast checks: hygiene, comments of staged lines, the Pi smoke test, the reformat check, six Lua lints, `rustlint.sh`. | C | keep, edit | | Remove the Pi step (lines 8 to 10) when `.pi/` moves. |
| `.githooks/post-merge` | After a merge on `main`, runs `tools/board-sync.sh`. | O | move | The owner's local hooks folder (step 4 of the moves) | Nothing in a clone. The owner's board sync needs the new hooks folder. |
| `.githooks/prepare-commit-msg` | Gives a merge of a branch `task-<id>-*` the subject `Merge TASK-<id>: ...` that `board-sync.sh` reads. | O | move | The owner's local hooks folder | Nothing in a clone. |
| `.github/workflows/ci.yml` | CI: `nix flake check` and `tools/ci-lua.sh dev -j 4`. | C | keep | | CI stops. |
| `.github/workflows/extended-tests.yml` | The four extended runs of the Lua suite. | C | keep | | The nightly runs stop. |
| `.github/workflows/cargo-linux.yml` | The smoke test of `cargo install` (`tests/tools/cargo-install-smoke.sh`). | C | keep | | The check of a build without Nix stops. |
| `.github/workflows/pages.yml` | Builds and publishes the website (`.#website-live`). | C | keep | | The website stops. |
| `.gitignore` | Ignores `target`, `result`, `.direnv/`, `.claude/worktrees/`, the fuzz output, `*.orig`, `*.rej`. | C | keep | | Nothing. The line `.claude/worktrees/` helps each contributor with Claude Code. |
| `.luacheckrc` | The settings of `luacheck`. | C | keep, edit | | Remove the entry `.orchestrator/` and its comment: the folder is the owner's. |
| `.luarc.json` | The settings of the Lua language server. `tests/guides_howto.lua` and `docs/how-to/configure-an-editor-for-paws-code.md` use it. | C | keep, edit | | Remove `.orchestrator` from `workspace.ignoreDir`. |
| `.styluaignore` | The files that StyLua does not format. | C | keep | | `tools/fmtcheck.sh` formats generated files. |
| `.vale.ini` | The kinds of Markdown and the rules of each kind. | C | keep, edit | | Remove `.pi/*.md,.pi/**/*.md` from line 151 and `.pi/**` from line 32 when `.pi/` moves. Remove `untangle-codebase` from line 37 when that skill moves. |
| `.vale/styles/**` (25 files: `Plain/` 10, `STE/` 14, the vocabulary 1) | The project's own Vale styles and words. | C | keep, edit | | Vale fails on every page. In the vocabulary, change the comment of line 306, which names `.pi/agents/paw-reviewer.md`. The word `herdr` stays: terminal pages name the terminal. |
| `.pi/agents/*.md` (5 files) | The paw agent types for pi, with the model of the owner on OpenRouter. | O | move | The owner's local folder | Nothing in a clone. Change `docs/how-to/run-a-coding-agent-with-limits.md`, `docs/reference/source-tree.md` line 37, `.vale.ini`. |
| `.pi/extensions/paw.ts` | The pi extension: the three hooks, the `Skill` tool, the slots folder, RTK, `CLAUDE.local.md` in the prompt. | O | move | The owner's local folder | Nothing in a clone. The first comments of `tools/comment-hook.py`, `tools/guard-hook.py`, `tools/vale-hook.sh` and the skill `no-comments` (line 13) name it. |
| `.pi/lib/agent-trace.ts` | The trace of agent calls for pi. `tools/pi-smoke.mjs` imports it. | O | move | With `.pi/` | Nothing in a clone. |
| `.pi/npm/.gitignore` | Keeps the `npm` folder of pi out of git. | O | move | With `.pi/` | Nothing. |
| `.pi/settings.json` | The packages, the model and the skills path of pi. | O | move | With `.pi/` | Nothing in a clone. |
| `.pi/subagents.json` | The settings of the agent package of pi. | O | move | With `.pi/` | Nothing. |
| `.pi-lens.json` | The settings of pi-lens: the Teal language server. | O | move | With `.pi/` | Nothing. `docs/reference/source-tree.md` line 38 names it. |

### 2.2 Dot files in other folders

| Path | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `backlog/.gitignore` | Keeps the agent files of the Backlog tool out of git. | O | owner decides | With `backlog/` | See the row of `backlog/`. |
| `bench/results/.gitkeep` | Keeps the empty folder of the bench results. | C | keep | | The bench scripts find no output folder. |
| `extensions/sampler/.gitignore`, `extensions/sampler/native/.gitignore`, `extensions/utau/engine/.gitignore` | Keep the build output of the extensions out of git. | C | keep | | Build output gets into commits. |
| `tests/render-gate/folders/mix-*/.gitattributes` (11 files) | Mark the audio files of the render gate as binary. | C | keep | | Diffs of audio as text. |
| `tools/tree-sitter-chain/.gitignore` | Keeps the generated parser out of git. | C | keep | | Generated files get into commits. |

### 2.3 The agent files

| Path | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `AGENTS.md` | The rules for agents and contributors. | A | keep, edit | | The part "The lines of `AGENTS.md` that name the owner's workflow" gives them. |
| `CLAUDE.md` | One line, `@AGENTS.md`, for Claude Code. | A | keep | | Claude Code does not read the rules. |
| `CODING_STANDARDS.md` | The rules of review that need judgment. | C | keep | | The review has no standard. |
| `.claude/settings.json` | The sandbox of the owner's sessions, the RTK hook, the slots folder, and the three paw hooks (Vale, comments, guard). | A and O | optional | The sandbox block and the RTK hook go to `.claude/settings.local.json` (owner, not in git) | The sandbox allows `~/.groma` and `~/.local/share/rtk`, and runs `rtk hook claude`: they are the owner's. The three paw hooks and the `SessionStart` hook stay. Change `docs/how-to/run-a-coding-agent-with-limits.md` ("Know what the sandbox allows") and `AGENTS.md` lines 130 to 133. |
| `.claude/skills/paw-code/` (2 files) | The loop, the code style, the tiers of checks, the layers. | A | keep, edit | | Part 7 says that `cargo` waits in the machine's queue: make it say "when the queue is on". |
| `.claude/skills/lua-testing/SKILL.md` | The rules of Lua and Teal tests. | A | keep, edit | | Line 382 names "the orchestrator": write "before a push". |
| `.claude/skills/rust-testing/SKILL.md` | The rules of Rust tests. | A | keep, edit | | Line 462 names the queue: as for `paw-code`. |
| `.claude/skills/teal/SKILL.md` | The rules of Teal. | A | keep | | |
| `.claude/skills/paw-extension/SKILL.md` | How to write an extension. | A | keep | | |
| `.claude/skills/paw-gifs/SKILL.md` | How to make a GIF. `docs/images/make/` names it. | A | keep | | |
| `.claude/skills/diataxis-docs/SKILL.md` | The kinds of pages and the STE rules. | A | keep | | |
| `.claude/skills/plain-writing/` (4 files) | The style of external pages, with `PAW.md`. Copied from another project, with `LICENSE` and `SOURCE`. | A | keep | | `.vale.ini` and `PAW.md` name it. |
| `.claude/skills/prune-tests/` (3 files) | Delete tests that guard no behavior. Copied, with `LICENSE` and `SOURCE`. | A | keep | | |
| `.claude/skills/no-comments/SKILL.md` | What the comment hook keeps. | A | keep, edit | | Line 13 names pi: remove it when `.pi/` moves. |
| `.claude/skills/rust-skills/` (5 files and `rules/`, 272 files) | The Rust rules, copied and changed for paw, with `paw-crates.md`. | A | keep | | The owner chose to keep this copy in git. |
| `.claude/skills/untangle-codebase/` (3 files) | A refactor skill that only a person starts (`disable-model-invocation`). Copied, unchanged. No tracked file loads it. | O | move | The owner's skills folder | Nothing. Change `tools/vale.sh` line 47, `tools/partlint-allowed.txt` line 5, `.vale.ini` line 37. |
| `.claude/skills/architecture/` (2 files: `SKILL.md`, `archlint.sh`) | Read and check the local folder `architecture/`. `archlint.sh` reads `architecture/`, `backlog/` and `groma/`. | O | owner decides | With `architecture/`, unless the architecture becomes public | In a clone the folder is absent, so the skill has no use. `AGENTS.md` (Skills table and Architecture section), the skills `diataxis-docs` and `paw-code`, and `.claude/skills/paw-code/SKILL.md` name it. |

### 2.4 The files under `tools/`

| Path | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `tools/agent.sh` | Starts `claude` in a systemd scope with limits for a machine of 30 GB and 24 cores. The app `.#agent`. | O | move | The owner's NixOS configuration | Nothing in a clone. Remove `apps.agent` from `flake.nix`. Change `AGENTS.md` lines 131 to 133 and the how-to page. |
| `tools/apidoc.lua` and `tools/apidoc/**` (22 files) | Makes `docs/reference/api.md`, the Teal declarations and the schemas. | C | keep | | The check `apidoc` and the suite fail. |
| `tools/ast-grep/rules/*`, `tools/ast-grep/tests/*` (14 files) | The pattern rules of the Rust code, with tests. | C | keep | | `tools/rustlint.sh` and the check `rustlint` fail. |
| `tools/ast-grep/writes/**` (6 files) | The rule that only own writes change the files of a project. | C | keep | | `tools/rustlint.sh` fails. |
| `tools/ast-grep/comments/**` (15 files) | The rules of the no-comments check, for seven languages, with tests. | C | keep | | `tools/comment-hook.py`, `tools/comment-staged.sh` and the pre-commit hook fail. |
| `tools/bin/cargo` | The dev shell's `cargo`: waits for a slot of the machine's queue (heavy), refuses a target folder of another checkout, writes `paw.stamp`. | C, with a part for O | optional | Stays. The queue part runs only when `heavy` is on `PATH` | Today a clone without heavy gets "heavy is not on PATH" (exit 127). Change it to run cargo at once without heavy. Keep the target check and `paw.stamp`. Add a case to `tests/tools/devtools-test.sh`. |
| `tools/board-sync.sh` | Sets Done the tickets that the merges on `main` land, and commits the board. | O | move | The owner's local hooks folder | Nothing in a clone. It goes with `.githooks/post-merge`. |
| `tools/chaindeps.lua` | Checks that no chain crate depends on a paw crate. | C | keep | | The check `chaindeps` fails. |
| `tools/ci-lua.sh` | Runs the Lua suite in CI with one build. | C | keep | | CI fails. |
| `tools/comment-hook.py` | The no-comments hook of an agent edit. | A | keep, edit | | The pre-commit hook (through `comment-staged.sh`) and `devtools-test.sh` use it. Remove pi from its first comment. |
| `tools/comment-staged.sh` | Runs the comment rules on the staged lines, at each commit. | C | keep | | The pre-commit hook skips it when the file is absent. |
| `tools/dev-runtime.lua` | Makes the runtime folder of a checkout for another binary. | C | keep | | `tests/teal.lua`, `kernel.rs` and the flake's `tests` check use it. |
| `tools/dev-runtime.sh` | The shell entry of `dev-runtime.lua`. | C | keep | | `tests/tools/env.sh` fails. |
| `tools/fmtcheck.sh` | Checks StyLua and cerulean format. | C | keep | | The check `format` fails. |
| `tools/fuzz.sh` | Builds and runs the fuzz targets. | C | keep | | The nightly fuzz tier stops. |
| `tools/gridlint.lua`, `tools/gridlint-allowed.txt` | No grid arithmetic outside the grid module. | C | keep | | The check `zoomlint` fails. |
| `tools/guard-hook.py` | Refuses commands that the rules forbid, before an agent runs them. | A, with rules for O | keep, edit | | Four rules are the owner's: three of the queue (`cargo` with no queue, a `heavy` with slots, the queue variables) and `backlog task edit -l`. Make the queue rules apply only when the queue is on. Move the Backlog rule with the board tools. Change `tests/tools/guard-cases.txt` lines 7 to 10. |
| `tools/hygiene.sh` | No `*.orig` or `*.rej`, and no ticket id outside `backlog/` and `groma/`. | C | keep | | The check `hygiene` and the pre-commit hook fail. If `backlog/` and `groma/` move, the exception stays harmless. |
| `tools/layers.lua`, `tools/layers.txt`, `tools/layers-allowed.txt` | The order of layers in the runtime. | C | keep | | The check `layers` fails. |
| `tools/mcpscore.sh` | Audits `paw-mcp` with mcpscore before a push. | C | keep | | The audit before a push stops. |
| `tools/partlint.lua`, `tools/partlint-allowed.txt` | The word "part" for the container. | C | keep, edit | | Line 5 of the allow-list names `untangle-codebase`: remove it with that skill. |
| `tools/pi-smoke.mjs` | The smoke test of the pi setup. | O | move | With `.pi/` | The pre-commit hook runs it when `.pi/` is staged: remove that step. Change the how-to page ("Check `pi` after a change"). |
| `tools/privatepath.lua`, `tools/privatepath-allowed.txt` | No module outside the piano roll names it. | C | keep | | `tests/privatepath.lua` fails. |
| `tools/queue-defaults.sh` | The slots and jobs of the cargo queue, and a check that a pi sandbox shares the locks folder. | C, with a part for O | keep, edit | | `tests/tools/suite.sh` sources it. Remove the pi check `paw_locks_shared` when `.pi/` moves. |
| `tools/queue.sh` | Shows who holds the cargo and suite slots. | O | optional | Stays, beside `tools/bin/cargo` | Nothing breaks. It needs heavy, and says so when heavy is absent. |
| `tools/reformat-check.sh` | Refuses a commit that only changes the format of Rust files. | C | keep | | The pre-commit hook skips it when absent. |
| `tools/render-gate.lua`, `tools/render-gate.sh` | Renders the songs and compares the hashes. | C | keep | | The render gate stops. |
| `tools/rustlint.sh` | Runs the ast-grep rules. | C | keep | | The check `rustlint` and the hook fail. |
| `tools/selectionlint.lua` | No old names of the selection. | C | keep | | `tests/selectionlint.lua` and the hook fail. |
| `tools/stamp.sh` | The hash of the sources of a binary. | C | keep | | `tests/tools/env.sh` cannot pick a binary. |
| `tools/ste-check.lua` | An old STE checker. No tracked file runs it. Vale's `STE` style does the same job. | O | move | Delete it (owner question 5) | Nothing. Remove it from `docs/reference/source-tree.md` line 32. |
| `tools/sweep.sh` | Frees the disk of old builds, and removes merged worktrees under `.claude/worktrees`. No tracked file runs it. | O | move | The owner's local folder | Nothing. Remove it from `docs/reference/source-tree.md` line 32. |
| `tools/testlint.lua` | No test that depends on time or the machine. | C | keep | | The check `testlint` fails. |
| `tools/tlcheck.lua`, `tools/tlcheck.sh` | The strict check of each Teal file. | C | keep | | The check `teal` fails. |
| `tools/tree-sitter-chain/**` (7 files besides `.gitignore`) | The tree-sitter grammar of the chain language, with tests. | U | keep | | The check `tree-sitter-chain` fails. A how-to page uses it. |
| `tools/vale-hook.sh` | The edit hook of an agent: Vale on the changed Markdown. | A | keep, edit | | Remove pi from its first comment when `.pi/` moves. |
| `tools/vale.sh` | Vale with the project's styles. | C | keep, edit | | The check `docs` fails. Line 47 names `untangle-codebase`. |
| `tools/website/**` (10 files) | Builds the manual as a website. | C | keep | | The checks `website` and the pages workflow fail. |
| `tools/writelint.lua`, `tools/writelint-allowed.txt` | No file write by Lua's own functions. | C | keep | | The check `zoomlint` fails. |
| `tools/zoomlint.lua`, `tools/zoomlint-allowed.txt` | No column arithmetic outside the time axis. Other lints load it. | C | keep | | Five lints fail. |

### 2.5 The files under `nix/`

| Path | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `nix/heavy.nix` | Builds heavy, the lock tool of the cargo queue. | O | optional | Stays for the check `devtools` only. Out of the dev shell and of `packages` | The dev shell has heavy today. Remove it from `devShells.default.packages` and remove `packages.heavy`. The owner adds heavy in the NixOS configuration. |
| `nix/lua-tools.nix` | teal-language-server and cerulean. | C | keep | | The dev shell and the check `format` fail. |
| `nix/zerv.nix` | Packages `zerv`, a tool that reads a version from Git tags. No script uses it. | C | keep | | Nothing uses it today. Owner question 6. |

### 2.6 The outputs of the flake

| Output | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `packages.default`, `paw`, `paw-gui`, `paw-mcp`, `chain`, `chain-lsp` | The program and its parts. | U | keep | | |
| `packages.paw-utau`, `utau-engine`, `paw-sampler`, `paw-ara`, `ara-test-plugin` | The extensions with native parts. | U | keep | | |
| `packages.website`, `website-live`, `paw-pod`, `paw-pod-bin` | The website and the BrowserPod image. | C | keep | | The pages workflow fails. |
| `packages.zerv` | `zerv`. | C | keep | | Owner question 6. |
| `packages.heavy` | heavy. | O | move | The owner's NixOS configuration | Nothing in a clone. `docs/reference/nix-package.md` does not list it. |
| `checks` of Rust: `clippy`, `clippy-portable`, `tests-portable`, `deny`, `fmt`, `tests` | The Rust checks. | C | keep | | |
| `checks.paw`, `docs`, `teal`, `apidoc`, `lua`, `format`, `testlint`, `layers`, `zoomlint`, `partlint`, `hygiene`, `rustlint`, `machete`, `chaindeps`, `tree-sitter-chain`, `website` | The other checks. | C | keep | | |
| `checks.devtools` | `tests/tools/devtools-test.sh`: the cargo queue, the comment hook, the guard hook, the runtime folder of `env.sh`. | C | keep, edit | | Add the case "no heavy: cargo runs at once". Keep heavy as an input of this check only. |
| `apps.default`, `paw`, `paw-gui`, `paw-mcp`, `paw-utau` | Run the program. | U | keep | | |
| `apps.gifs` | Makes the GIFs of the manual. | C | keep | | |
| `apps.agent` | `tools/agent.sh`. | O | move | The owner's NixOS configuration | Nothing in a clone. `AGENTS.md` and the how-to page tell the agents to start with it. |
| `formatter` | `alejandra`. | C | keep | | |
| `homeManagerModules.default` | `programs.paw` for home-manager. | U | keep | | |
| `devShells.default` | The dev shell. | C | keep, edit | | Remove heavy from `packages`. `SCCACHE_CACHE_SIZE = "40G"` suits the owner's disk: owner question 2. |
| `devShells.profile` | The dev shell with tools that measure speed and memory. | C | keep | | |
| `devShells.browserpod` | The cargo of the BrowserPod toolchain. | C | keep | | |

### 2.7 The planning data

| Path | What it does | Who | Verdict | Where it goes | Breaks if it moves, and what must change |
| --- | --- | --- | --- | --- | --- |
| `backlog/` (719 files) | The task board: tickets, milestones, design documents, decisions. | O, read by C | owner decides | Git, or a separate repository | `tools/hygiene.sh` (the exception), `AGENTS.md` lines 137, 138 and 162 to 165, `archlint.sh`, `tools/guard-hook.py` (the Backlog rule), the how-to page, the owner's board sync. |
| `groma/` (360 files) | The C4 map of the code, with the Teal scanner plugin. | O, read by C | owner decides | Git, or a separate repository | `tools/hygiene.sh` (the exception), `AGENTS.md` lines 162 to 165, `archlint.sh`, the skill `architecture`. |

## 3. The lines of `AGENTS.md` that name the owner's workflow

- Lines 130 to 133: each session runs in the sandbox of
  `.claude/settings.json`, and `nix run .#agent` starts an agent. Keep a
  line on the three project hooks. Move the rest.
- Lines 134 to 136: Pi. Move.
- Lines 137 and 138: the `Agent` description `TASK-<id>:` and the labels
  `agent:`. Move.
- Lines 145 to 147: the cargo queue. Write "when the queue is on".
- Lines 162 to 165: the board and the map. Keep or move with the owner's
  decision on `backlog/` and `groma/`.
- The sections "Skills" and "Architecture": keep, but the row of the
  skill `architecture` follows owner question 4.

## 4. The moves, in the order of small commits

Each step is one commit. Each commit runs the pre-commit hook, Vale on
the changed pages, and the checks that the step names.

1. Remove the tools that nothing runs: `tools/ste-check.lua`,
   `tools/sweep.sh`, `.claude/skills/untangle-codebase/`. Change
   `docs/reference/source-tree.md` (line 32), `tools/vale.sh` (line 47),
   `tools/partlint-allowed.txt` (line 5), `.vale.ini` (line 37). Run
   `luajit tools/partlint.lua` and `tools/vale.sh`.
2. Move the setup of pi: `.pi/**`, `.pi-lens.json`, `tools/pi-smoke.mjs`.
   Change `.githooks/pre-commit` (the Pi step), `tools/queue-defaults.sh`
   (`paw_locks_shared` and its callers in `tools/bin/cargo` and
   `tests/tools/suite.sh`), `.vale.ini` (lines 32 and 151), the
   vocabulary (line 306), the first comments of
   `tools/comment-hook.py`, `tools/guard-hook.py`, `tools/vale-hook.sh`,
   the skill `no-comments` (line 13), `AGENTS.md` (lines 134 to 136),
   `docs/reference/source-tree.md` (lines 37 and 38), the how-to page
   (the sections on Pi) and `docs/README.md` (line 178). Run the check
   `devtools` and `tools/vale.sh`.
3. Move the agent launcher: `tools/agent.sh` and `apps.agent`. Change
   `flake.nix`, `AGENTS.md` (lines 131 to 133), the how-to page (the
   sections "Start the agent" and "Limit all the agents together").
4. Move the board tools: `tools/board-sync.sh`, `.githooks/post-merge`,
   `.githooks/prepare-commit-msg`, and the Backlog rule of
   `tools/guard-hook.py` with its line in `tests/tools/guard-cases.txt`.
   The owner sets `core.hooksPath` to a local folder. Its `pre-commit`
   calls `.githooks/pre-commit`, and its `post-merge` and
   `prepare-commit-msg` are the moved files. Change `AGENTS.md`
   (lines 137 and 138).
5. Make the cargo queue optional. `tools/bin/cargo` runs cargo at once
   when `heavy` is not on `PATH`. The guard rules of the queue apply only
   when heavy is on `PATH`, with their lines 7 to 9 of
   `tests/tools/guard-cases.txt`. Remove heavy from the dev shell and remove
   `packages.heavy`. Keep `nix/heavy.nix` as the input of the check
   `devtools`. Add a case without heavy to
   `tests/tools/devtools-test.sh`. Change `AGENTS.md` (lines 145 to
   147), the skills `paw-code` (part 7) and `rust-testing` (line 462),
   `docs/how-to/run-the-tests.md`, the how-to page ("Share the builds
   between agents"). Run the check `devtools`.
6. Split `.claude/settings.json`. The sandbox block, the RTK hook and the
   owner's paths go to `.claude/settings.local.json`, which Claude Code
   does not commit. The three paw hooks, `PAW_SUITE_LOCKS` and the
   `SessionStart` hook stay. Change the how-to page ("Know what the
   sandbox allows") and `AGENTS.md` (line 130). Remove `.orchestrator`
   from `.luacheckrc` and `.luarc.json`.
7. Make the how-to page fit a contributor. Rename it to "How to work on
   paw with a coding agent", with the project hooks, the slots of the
   suite and the skills. Change `docs/README.md`, `AGENTS.md` and each
   link (`git grep run-a-coding-agent-with-limits`). Change the line of
   the skill `lua-testing` (382).
8. Do the owner's decision on `backlog/`, `groma/` and the skill
   `architecture`, in one commit for each folder.

### 4.1 The owner's setup after the moves

The moved files go to one local folder, for example `.owner/` in the
main checkout, named in `.git/info/exclude`. `CLAUDE.local.md` gets a
short note that names the folder and the hooks path. heavy, the agent
launcher and the slice of the agents go to the NixOS configuration.

## 5. The check of a fresh clone (acceptance criterion 2)

Run the check in a scratch folder, with a scratch `HOME`, and with no
heavy, pi, herdr or RTK on `PATH`:

1. `git clone <main> "$TMPDIR/fresh"` and `cd "$TMPDIR/fresh"`.
2. `git config core.hooksPath .githooks`.
3. `nix develop -c sh -c 'command -v heavy || echo no heavy'` prints
   `no heavy`.
4. `nix develop -c cargo build -p paw-tui` builds, with no queue message.
5. `nix develop -c tests/tools/suite.sh only "teal layers"` passes.
6. A commit of a changed Markdown page passes the pre-commit hook.
7. `nix flake check` passes. The orchestrator runs it.
8. `git ls-files | grep -E '^\.pi|pi-lens|agent\.sh|board-sync|sweep\.sh|ste-check|untangle'`
   prints nothing.
9. `git grep -n -E '\.pi/|pi-smoke|nix run \.#agent|board-sync|tools/sweep'`
   in `docs/`, `README.md` and `AGENTS.md` prints nothing.

## 6. Questions for the owner

1. `backlog/` and `groma/`: keep them in git, or move them to a separate
   repository? Recommendation: keep them in git until the first tagged
   release. The owner chose to develop in public on 2026-11-24, and the
   hygiene check, the merge tools and the board sync use the paths.
2. The cargo queue: make it optional (step 5), or move all of it out of
   git? Recommendation: optional. `tools/bin/cargo` also guards the
   target folder and writes `paw.stamp`, and each contributor can use
   these. Also: keep `SCCACHE_CACHE_SIZE = "40G"`, or make it smaller?
3. `.claude/settings.json`: split it as in step 6? Recommendation: yes.
   The paw hooks help each contributor with Claude Code. The sandbox
   paths and the RTK hook are the owner's.
4. The skill `architecture` and `archlint.sh`: move them with the local
   folder `architecture/`, or keep them? Recommendation: move them, until
   the architecture documentation becomes public.
5. `tools/ste-check.lua`: delete it? Recommendation: yes. Vale's `STE`
   style replaces it, and no file runs it.
6. `nix/zerv.nix` and `packages.zerv`: keep them? No script uses `zerv`
   today. Recommendation: keep them if the release process will use
   `zerv`, else remove them.
7. `tools/agent.sh`: move it, or keep it as an optional tool for each
   contributor? Recommendation: move it. Its limits suit the owner's
   machine, and the sandbox of Claude Code gives the other limits.
