---
id: TASK-603
title: >-
  Each paw of the test suite runs under a memory cap, and the suite reports peak
  memory per part
status: Done
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-02T10:36:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 871000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The harness starts paw with no resource limit. Measured on main 12-02: median 74 MB, p90 692 MB, largest healthy part 2.1 GB (guides_howto), api_boundary 5.2 GB (the bug). RLIMIT_DATA counts written memory, not reserved address space (Wasm), so it fits better than RLIMIT_AS.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tests/tools/run.sh (or the harness) sets RLIMIT_DATA to PAW_TEST_MEMORY (default 4 GB) for each paw of the suite;The suite output names each part over a memory threshold, as it names slow parts;A test shows that a paw that allocates without end fails with a clear message and leaves no process;The full suite passes under the cap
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
On main in merge 58f9832f7e289 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
