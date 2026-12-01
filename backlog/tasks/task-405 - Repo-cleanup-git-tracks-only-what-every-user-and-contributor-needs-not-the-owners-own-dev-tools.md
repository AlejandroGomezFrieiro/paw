---
id: TASK-405
title: >-
  Repo cleanup: git tracks only what every user and contributor needs, not the
  owner's own dev tools
status: Done
assignee: []
created_date: '2026-11-26T22:29:00Z'
updated_date: '2026-12-01T10:02:00Z'
labels:
  - tooling
  - repo
  - agent:builder
milestone: m-6
dependencies: []
references:
  - AGENTS.md
  - CLAUDE.local.md
  - docs/reference/source-tree.md
  - docs/how-to/run-a-coding-agent-with-limits.md
priority: medium
ordinal: 593000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-11-27: the repository tracks many files that only the owner's development setup uses. Track only what all users and contributors need; move the owner's own tooling out of git (a local folder that .git/info/exclude names, the owner's nixos-config, or a separate repo), so a fresh clone builds, tests and contributes without it.

Inventory on 2026-11-27 (check each, the list is a start):
- Agent setup of the owner: .pi/ (agents, extension, models on OpenRouter, packages), .pi-lens.json, tools/pi-smoke.mjs and its pre-commit step, tools/agent.sh and the flake output .#agent, .claude/settings.json (the sandbox of the owner's sessions).
- The owner's multi-agent machine: the cargo queue (tools/bin/cargo, tools/queue.sh, tools/queue-defaults.sh, nix/heavy.nix, the slots of tests/tools/suite.sh), tools/guard-hook.py and its cases, tools/comment-hook.py and tools/ast-grep/comments, tools/board-sync.sh and .githooks/post-merge, tools/sweep.sh. Decide for each one: a check that every contributor runs (keep, made to work without the owner's machine), or the owner's tool (move out). A contributor with one build needs no queue: cargo must work without heavy.
- Agent instructions: AGENTS.md, CLAUDE.md and .claude/skills. Keep what helps any contributor who uses an agent (the paw skills, the rules); move what names the owner's workflow (orchestration, pi, herdr, the backlog of agents, labels agent:*). docs/how-to/run-a-coding-agent-with-limits.md is a user page about the owner's workflow: keep only what a contributor needs, or move it.
- Planning data: backlog/ and groma/ (about 900 files). The owner chose to develop in public on 2026-11-24. Ask the owner before moving them: keep in git, or move to a separate repo.
- docs/reference/source-tree.md, docs/reference/limits.md, docs/README.md and README.md name some of these: update them.

Method: an audit first, as a table in backlog/docs/designs/ (path, who needs it, keep / move / make optional, where it goes). The owner approves the table before files move. Then move in small commits, and check a fresh clone: nix develop, cargo build, tests/tools/suite.sh only <words>, nix flake check, with no file of the owner's home and no agent tool.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An audit table of every tracked dotfile, tools/ file, nix/ file and agent file says who needs it and where it goes; the owner approves it
- [x] #2 After the moves, a fresh clone in a scratch folder passes nix develop, the build, a suite run and nix flake check without the moved files
- [x] #3 cargo, suite.sh and the hooks work for a contributor without heavy, pi, herdr or the owner's sandbox
- [x] #4 The owner's setup still works from its new place (local files or nixos-config), with a short note where it lives
- [x] #5 No page of docs/, README.md or AGENTS.md names a moved file as part of the repository
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Each acceptance criterion is met, and the notes give its evidence
- [ ] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [ ] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [ ] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [ ] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [ ] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [ ] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [ ] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01: builder spawned for step 1 only, the audit table; no file moves before the owner approves it.

2026-12-01: step 1 done on branch task-405-repo-cleanup-audit: the audit page backlog/docs/designs/repo-cleanup-audit.md. 107 rows: keep 64, keep with edits 18, optional 4, move 17, owner decides 4. The moves wait for the owner's approval of the table and the answers to the seven questions in part 6 of the page.

2026-12-01 owner: approved the audit, all seven questions as recommended (backlog/ and groma/ stay in git until the first tagged release; the cargo queue optional, heavy out of the dev shell; settings.json split; the architecture skill and archlint.sh move out with architecture/; delete ste-check.lua; zerv stays only if the release uses it, so it goes; agent.sh and apps.agent move to the owner's NixOS configuration). Owner rule: no developer or user depends on the owner's personal setup; nix develop gives all that is needed, at once. Step 2, the moves, starts.

2026-12-01: moves done on branch task-405-repo-cleanup-audit (11 commits); fresh clone passes without heavy, pi, herdr, rtk. The .claude/ changes wait in .orchestrator/pending-claude and the owner's setup in .orchestrator/owner-setup. Merge held for a window with the owner: the merge removes .githooks/post-merge (board sync) and heavy from the dev shell (the cargo queue is off until heavy is on PATH through home-manager), and the owner applies the .claude/ changes in the same window.

2026-12-01: merged; the owner applied the .claude/ changes (ed39345518893) and connected the owner setup; guard cases 8 of 8, heavy queue on PATH, hooksPath set.
<!-- SECTION:NOTES:END -->
