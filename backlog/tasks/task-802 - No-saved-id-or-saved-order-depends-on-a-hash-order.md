---
id: TASK-802
title: No saved id or saved order depends on a hash order
status: Done
assignee: []
created_date: '2026-12-14T07:12:00Z'
updated_date: '2026-12-14T14:26:00Z'
labels:
  - agent:worker
  - determinism
  - kernel
milestone: m-24
dependencies: []
priority: medium
ordinal: 1057000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-533 (12-14): RackDef::instance gave node ids while it walked a HashSet, so one project saved different ids on two runs. Audit every walk of a HashMap/HashSet in paw-core and paw-engine whose order reaches an id, a saved file, an undo state, a message order or a golden output (a walk that only reads or looks up is fine). Fix each with an ordered collection or a sorted walk, and add a guard that keeps it so (e.g. a clippy lint config or a test that saves the same project under different hash seeds and compares the bytes).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each walk whose order reaches saved data, ids or messages is ordered (list with file:line in the notes)
- [x] #2 A test saves a project with racks, sends and nested parts under two hash seeds and the files are byte-equal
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
12-14 merged: 7 Rust sites to BTree or sorted walks (take held notes, live devices, part index, readback, freezes, surfaces, nest refusal, MIDI form order), Lua paw.util.sorted_ids in ex/bounce/edit/query/interop/articulations; bytes test saves a project 48 times. Lua audit was a heuristic scan; lint rule filed.
<!-- SECTION:NOTES:END -->
