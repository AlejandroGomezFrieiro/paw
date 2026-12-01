# How to run a coding agent with limits

<!-- tags: agent claude-code -->

The guide shows you how to work on a checkout of paw with Claude Code, so
that the agent obeys the rules of the project and can't write outside the
checkout and the caches of the build. It assumes Nix with flakes and the
`claude` command on your `PATH`.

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
`tools/guard-hook.py` refuses a release build. CI runs the release builds.

## Know what the sandbox allows

The project settings in `.claude/settings.json` turn on the sandbox of
Claude Code for each command that the agent runs. The settings apply to
every session of Claude Code in the checkout.

- A command can write in the checkout, in the temporary folder of Claude
  Code (`/tmp/claude-` and your user id), in `~/.cargo`, in
  `~/.cache/sccache`, in `~/.cache/nix`, in `~/.groma` and in
  `/tmp/paw-suite-locks`. A hook of the settings makes
  `/tmp/paw-suite-locks` when a session starts, and `tests/tools/suite.sh`
  keeps the slots of the machine there.
- A command can't read `~/.config/paw`, `~/.local/state/paw`,
  `~/.cache/paw`, `~/.local/share/OpenUtau`, `~/.config/REAPER`, `~/.wine`,
  `~/.local/share/wineprefixes`, `~/.ssh` and `~/.gnupg`. In the sandbox,
  each of these folders is an empty folder in memory. A command can write a
  file there without an error, but the file is gone when the command ends,
  and the real folder doesn't change.
- A command can't read `~/.config/gh`, `~/.claude.json` and
  `~/.claude/.credentials.json`, which hold sign-in tokens.
- A command can reach crates.io, GitHub, the Nix cache and the Nix flake
  registry, and the Rust documentation sites, and no other host.
- A command can open Unix sockets, because the tests start paw with a
  control socket, and `nix` talks to the Nix daemon through one. On Linux,
  the sandbox allows all Unix sockets or none. So the settings hide the
  folders where the sockets of your desktop are: `/run/user` (the session
  bus, PipeWire and a paw that you have open), `/run/dbus` and
  `/tmp/.X11-unix` (your X display). The Nix daemon builds and downloads
  in a sandbox of its own, so `nix develop`, `nix build` and
  `nix flake check` work in the sandbox.
- The tests of `extensions/interop` that open a project in REAPER start
  REAPER in a sandbox of their own, which can't start inside the sandbox of
  Claude Code. The suite skips them there, and says why.

The commands of git that reach a remote over SSH, `git push`, `git fetch`,
`git pull` and `git ls-remote`, run outside the sandbox, because they need
the keys in `~/.ssh`.

A command that the sandbox refuses fails with an error such as
`Read-only file system`, and the agent can't run it outside the sandbox. If
the work needs another folder or host, add it to `.claude/settings.json`
in a commit of its own, so that each agent gets the same rules.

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
