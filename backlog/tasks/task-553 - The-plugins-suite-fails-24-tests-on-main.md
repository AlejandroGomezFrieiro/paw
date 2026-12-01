---
id: TASK-553
title: The plugins suite fails 24 tests on main
status: Done
assignee: []
created_date: '2026-12-01T12:08:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - bug
  - tests
milestone: m-6
dependencies: []
priority: high
ordinal: 821000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/tools/suite.sh plugins (the dev shell's real test plugins) fails 24 tests on main fa0722e (2026-12-01). The merge check does not run this suite, so the failures came in unseen. TASK-381's branch fails a subset (21), so they are not from 381. Find the causes (group them), fix them, and decide how the plugins suite runs before a merge or a push. Failures:
- a click on a note makes a set of it, and the notes that the pointer chooses are note ids
- a curve lane shows in the part graph as a control line to its parameter, and not in the project graph
- a producer shows in the part graph between the lane it reads and the lane it keeps, and not in the project graph
- a stretch kept from other bytes of its file shows as stale and waits for the first edit
- :bakes run starts the held bakes and says how many, and :bakes says when nothing waits
- \c draws the control wires of the VCA in the margin, and \c again hides them
- device params: a clap plugin's lanes and values keep to its own ids
- device params: a vst3 plugin's lanes and values keep to its own ids
- g'a goes to the mark and leaves the jump list as it is; 'a adds to it
- g/ and g! keep the notes of the set that a query finds or does not, and Tab completes a field
- :graph Bass shows the part graph of Bass, with its text at 120 columns
- guide: arrange your screen: windows, tabs and layouts
- guide: build a drum bus for metal drums
- K on a node tells its role, inserts, output, send and VCA
- nohome: a start layout of the notation alone: one tab, one window, no arrange view
- opening a project starts no bake until the first edit, and :bakes says why it waits
- roll frame: \T shows the row of tools in the terminal, and again hides it
- roll grid: after l the cursor is a block on the next line and the note stays
- roll grid: off the grid the cursor is one column, the header gives 2.2.40 and the status line the offset
- roll takes: the screens of a comp at 80 by 24 and 120 by 40, and of a derived take
- <Space>mg shows the project graph over the windows, and <Space>mg again gives them back
- the velocity lane draws the bars of the notes of the set in front
- the warp commands and keys put, move, snap and take off markers
- tutor: every key in docs/reference/keys.md is a key paw has
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each failure is grouped by cause in the notes
- [ ] #2 tests/tools/suite.sh plugins passes on main
- [ ] #3 The plugins suite runs at a known point (merge check, flake or before push), written in docs/how-to/run-the-tests.md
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
2026-12-01: started.

2026-12-01: reported. A (21): the plugins run used one paw for all files, state leaked; now nextest, one part to a paw. B (1): picker ranked racks by line only; paw.fx.name_rank, racks and presets use it. C (2): device_params test renamed the key but not the lane wire. Decision (orchestrator): the plugins suite runs before each push with nix flake check, not in every merge check (merge throughput); revisit if a failure slips through. Review running.

2026-12-01: review: send back. Stale api.md/paw.lua from an older tree; document that racks/presets leave the a list when they do not match; guard the suite.sh re-exec.

2026-12-01: fix 27b0f22 (api files current, devices-view docs, re-exec guard). Merge; queued after 544, before 545 (545 removes api.md from git).

On main in merge a26a7585e8da4 (2026-12-01), set Done by tools/board-sync.sh.

On main in merge a26a7585e8da.
<!-- SECTION:NOTES:END -->
