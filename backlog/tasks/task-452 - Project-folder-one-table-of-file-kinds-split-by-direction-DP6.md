---
id: TASK-452
title: 'Project folder: one table of file kinds, split by direction (DP6)'
status: Done
assignee: []
created_date: '2026-11-29T17:52:00Z'
updated_date: '2026-12-01T05:38:00Z'
labels:
  - agent:builder
  - files
  - deepening
milestone: m-10
dependencies: []
priority: medium
ordinal: 716000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Deepening review candidate 6. Deepening review 2026-11-29: https://claude.ai/artifact/BA73QsK4AiRK7GWpSBTYz9. session/folder.rs (2928 lines) holds the layout, the writes, the read with id renumbering, the names and Session commands; file names are literals (racks.json 8 times). Make one table of file kinds (path, layout, read, write); split the module into a pure layout, the commit and the read; move the Session commands to the modules that own them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each file name of the project folder is in one table. A new file kind is one row.
- [ ] #2 The layout is pure and has byte tests with no disk. The Session commands leave folder.rs.
- [ ] #3 The tests of the folder and nests pass, and a folder saved before and after the change has the same bytes.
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
2026-12-01: builder spawned.

2026-12-01: reported, all ACs met (762 saved files byte-identical, render gate 18/18, full suite). No ADR. Merge queue after TASK-313.

On main in merge b2fd4646aa02 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
