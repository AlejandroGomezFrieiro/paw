---
id: TASK-560
title: >-
  Test scratch folders live on the disk of the checkout, so a move to the trash
  works in each test
status: Done
assignee: []
created_date: '2026-12-01T16:27:00Z'
updated_date: '2026-12-15T00:16:00Z'
labels:
  - agent:worker
  - tests
milestone: m-24
dependencies: []
priority: low
ordinal: 828000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-559: T.scratch is under TMPDIR, and the trash is under the checkout's target/test-scratch/xdg/data. When they are on two disks, fs_trash refuses a rename, and a test that deletes a file it made in T.scratch fails only in some checkouts. tests/files.lua and tests/templates.lua work around it. Make T.scratch (or the trash of the tests) one disk for all tests, and drop the local work-arounds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test that trashes a file under T.scratch passes in the main checkout and in a worktree under /tmp
- [x] #2 The work-arounds in tests/files.lua and tests/templates.lua are gone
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
12-06 triage: moved to m-24 (no flaky or order-dependent tests before the release).

12-15 merged after a merge-check round: tests/tools/env.sh sets XDG_DATA_HOME (the trash) to PAW_TEST_RUNTIME/d<pid>, under TMPDIR like T.scratch, so both are on one disk and socket paths stay short. The work-arounds in tests/files.lua and tests/templates.lua are gone. The first try (T.scratch under the data folder) made socket paths longer than SUN_LEN.
<!-- SECTION:NOTES:END -->
