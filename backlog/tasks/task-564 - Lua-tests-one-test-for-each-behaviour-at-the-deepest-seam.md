---
id: TASK-564
title: 'Lua tests: one test for each behaviour at the deepest seam'
status: Done
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:worker
  - tests
milestone: m-22
dependencies: []
priority: medium
ordinal: 832000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 3 of the review, owner rule: one test per behaviour at the deepest seam; table-driven cases where only the input varies; a guide test checks only its steps; no reads of private state. Clusters: tests/guides_howto.lua (40 tests, 44 s) into the guides files by topic, keeping only the steps; tests/roll_ux.lua and roll_note.lua near-copies into tables; the key rule checked in keys_constitution.lua:31, keys_gaps.lua:99, keys_ux.lua:66 once; device_params.lua:86-157 one loop; interop tests_rpp.lua and tests_dawproject.lua shared helpers and the WAV writers onto T.write_wav (also mixdiag, utau); the ~40 reads of paw._kernel and package.loaded. Use prune-tests.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 About 60 fewer tests with no behaviour left unguarded (the report lists each removed test and the test that guards it)
- [ ] #2 Lua suite time lower; full suite passes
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
2026-12-01: partial pass: 4 tests merged into tables, T.write_wav mono replaces 8 WAV writers, 20 files read paw.ext.loaded. The worker found most survey clusters were not duplicates (distinct operations, already loops, guide tests prove their pages). paw._kernel.key stays where paw.keymap.feed does not reach the kernel key path. Review running.

2026-12-01: review: merge. The survey's 60-test estimate was too high: the reviewer agrees the guides, roll, key-rule, device_params and interop clusters check distinct behaviours. Remaining pairs: TASK-575 (m-18).

On main in merge 3557f0c76f80c (2026-12-01), set Done by tools/board-sync.sh.

On main in merge 3557f0c76f80.
<!-- SECTION:NOTES:END -->
