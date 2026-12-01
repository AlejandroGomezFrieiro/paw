---
id: TASK-548
title: 'One lint runner: one walk, rules as adapters, one allow-list format'
status: Done
assignee: []
created_date: '2026-12-01T11:06:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:worker
  - tooling
milestone: m-21
dependencies: []
priority: medium
ordinal: 816000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/ has about 13 lint entry points (partlint, zoomlint, gridlint, writelint, layers, testlint, selectionlint, chaindeps, privatepath, tlcheck, hygiene and others). Four walk the files with io.popen find (partlint.lua:99, zoomlint.lua:37, selectionlint.lua:45, testlint.lua:74), hygiene.sh uses git ls-files, allow-lists have different formats, and .githooks/pre-commit:10-18 starts six luajit processes in sequence. flake.nix:473-665 wires each lint as its own check. Make one runner: one walk of the tracked files, each rule a small module with a file pattern and a check, one allow-list format with a reason per line. Pre-commit, the flake and the merge check call one entry.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One runner walks the tracked files once and runs every Lua lint rule; each old lint is a rule of it, with the same findings on main
- [ ] #2 One allow-list format with a reason on each line; the old allow-lists are converted
- [ ] #3 Pre-commit runs one luajit process for the lints; flake.nix runs the runner (one check, or one per rule through the runner); changes for .orchestrator/merge-check.sh (local) are listed
- [ ] #4 Each rule has a test through the runner with small inputs; docs and skills that name the old commands are updated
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
2026-12-01: started (m-21 cleanup, owner: clean coupling before more feature work).

2026-12-01: reported; one runner tools/lint.lua, nine rules, findings equal to the old lints on the base; review next.

2026-12-01: the worker also deleted the 26 old lint files in the main checkout (unstaged); the orchestrator restored them from HEAD. The review checks the branch only.

2026-12-01: review: merge. Fixes a7b321a (quotepath off, duplicate allow-list key is a problem). Queued after TASK-425. Skill edits wait for the owner (.claude read-only).

On main in merge 6f557886c657b (2026-12-01), set Done by tools/board-sync.sh.

On main in merge 6f557886c657.
<!-- SECTION:NOTES:END -->
