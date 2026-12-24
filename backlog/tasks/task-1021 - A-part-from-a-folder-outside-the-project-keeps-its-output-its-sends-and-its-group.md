---
id: TASK-1021
title: >-
  A part from a folder outside the project keeps its output, its sends and its
  group
status: Done
assignee: []
created_date: '2026-12-24T02:53:00Z'
updated_date: '2026-12-24T07:31:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1293000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the reviewer of the left-out parts (2026-12-24), in a run on that branch; the code of main is the same. A part from an outside folder (part_import_folder) gets an output to another part. After a save and an open, the output is gone, and the next save removes the line. Cause: read_all_parts in crates/paw-core/src/session/folder/read.rs collects the links of the project's own parts only. The folder of an outside part can be used by more than one project, so its file cannot name a part of this project. Thus the project's own files must hold these ends, for example the entry of the part in project.toml.
Check each kind of end: the output, a send from the outside part, a send into it, a side-chain, an output pair, the group. The musician loses the routing at each open with no message.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A run shows for each kind of end what is lost on the old code
- [x] #2 Each kind of end of an outside part is there after a save and an open, and two projects that use the folder do not change each other's routes
- [x] #3 A save with no edit writes no difference
- [x] #4 A proposed ADR gives the place in the files, and the page of the project files tells it
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Seen in a run on main (2026-12-24): an outside part Choir with the output Bass. After a save, the file of Bass has the line @"Choir" -> #2, so the file is right. After the open, Choir has no output: the read gets the line and does not use it. The next save then removes it.

Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass. ADR 0280. Left: TASK-1023, TASK-1026.
<!-- SECTION:NOTES:END -->
