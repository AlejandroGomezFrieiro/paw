# How to work on paw with a coding agent

<!-- tags: agent claude-code -->

The guide shows you how to work on a checkout of paw with Claude Code, so
that the agent follows the rules of the project and doesn't touch your own
files. It assumes Nix with flakes and the `claude` command on your `PATH`.
The steps need nothing outside the dev shell of the flake.

## Use the rules and hooks of the project

Start Claude Code in the checkout, inside the dev shell (`nix develop`, or
`direnv`). Claude Code reads `CLAUDE.md`, which loads
[the instructions for agents](../../AGENTS.md), and it finds the skills of the project in
`.claude/skills`.

The project settings in `.claude/settings.json` give each session these
hooks:

- Before each shell command, `tools/guard-hook.py` refuses the commands
  that `AGENTS.md` forbids, such as `cargo test --workspace`, a release
  build, or `cargo fmt` without `--check`. The refusal tells the agent what
  to run instead.
- After each edit, `tools/vale-hook.sh` checks a Markdown file with Vale,
  and `tools/comment-hook.py` tells the agent about each comment that the
  edit added, so that the agent removes it.
- When a session starts, a hook makes `/tmp/paw-suite-locks`, the folder of
  the slots that `tests/tools/suite.sh` shares between runs.

To run the same checks at each commit, turn on the hooks of git once:
`git config core.hooksPath .githooks`.

## Share the builds between agents

In the dev shell, `cargo` is `tools/bin/cargo`. It refuses a build into
the `target` folder of another checkout, so that two worktrees don't mix
their builds. It runs cargo at once.

If several agents build on one machine, you can make them wait for each
other. Put [heavy](https://github.com/mokevnin/heavy) on your `PATH`, and
`tools/bin/cargo` then waits for one of 3 slots of a queue that every
agent, terminal and checkout on the machine shares. A command that
compiles, such as `build`, `check`, `clippy`, `test` or `nextest`, gets an
equal share of the processor cores as its jobs. Other commands, such as
`cargo metadata`, run at once.

1. To see who builds and who waits, run `tools/queue.sh`.
2. To change the number of slots, set `PAW_CARGO_SLOTS` before you start
   the agents, for example `PAW_CARGO_SLOTS=2 claude`.

Each agent can build and test its own worktree: the test suite builds the
dev build of the worktree only when its Rust code differs from the main
checkout ([How to run the tests](run-the-tests.md)). The project hook
`tools/guard-hook.py` refuses a release build. CI runs the release builds,
and `bench/build.sh` builds the release paw that the benchmarks measure.

## Keep the agent in a sandbox

The project doesn't turn on the sandbox of Claude Code, because the folders
and hosts that it allows depend on your machine. To turn it on for your own
sessions, write it in `.claude/settings.local.json`, which git doesn't
keep. For example, the settings below keep the commands away from the
files of your own paw, and let them write to the caches of the build:

```json
{
  "sandbox": {
    "enabled": true,
    "filesystem": {
      "allowWrite": ["~/.cargo", "~/.cache/sccache", "~/.cache/nix", "/tmp/paw-suite-locks"],
      "denyRead": ["~/.config/paw", "~/.local/state/paw", "~/.cache/paw", "~/.ssh", "~/.gnupg", "/run/user", "/run/dbus", "/tmp/.X11-unix"],
      "denyWrite": ["~/.config/paw", "~/.local/state/paw", "~/.cache/paw"]
    },
    "network": {
      "allowedDomains": ["crates.io", "index.crates.io", "static.crates.io", "github.com", "cache.nixos.org"],
      "allowAllUnixSockets": true
    }
  }
}
```

- The tests start paw with a control socket, and `nix` talks to the Nix
  daemon through one, so the sandbox must allow Unix sockets. On Linux it
  allows all of them or none. So the settings hide the folders where the
  sockets of your desktop are: `/run/user` (the session bus, PipeWire and
  a paw that you have open), `/run/dbus` and `/tmp/.X11-unix` (your X
  display).
- The tests of `extensions/interop` that open a project in REAPER start
  REAPER in a sandbox of their own, which can't start inside the sandbox of
  Claude Code. The suite skips them there, and says why.
- A command that the sandbox refuses fails with an error such as
  `Read-only file system`. If the work needs another folder or host, add
  it to your settings.

## Check GitHub access

A coding agent can use `git` for local work and `gh` for pull
requests. The dev shell includes `gh`. To check which repository and
permissions are available to the agent, run from the checkout:

```sh
nix develop -c gh auth status --hostname github.com
nix develop -c gh repo view --json nameWithOwner,viewerPermission
```

The second command resolves the repository from the Git remote.

If GitHub CLI asks you to sign in, run
`nix develop -c gh auth login --hostname github.com --git-protocol https --web`.
If GitHub refuses a push that changes a workflow, run
`nix develop -c gh auth refresh --hostname github.com --scopes workflow`
and approve the request in your browser.

An agent in a sandbox may not see the GitHub login. In that case, run the
authenticated command from a signed-in terminal. Keep tokens out of the
checkout and out of the agent's chat.
