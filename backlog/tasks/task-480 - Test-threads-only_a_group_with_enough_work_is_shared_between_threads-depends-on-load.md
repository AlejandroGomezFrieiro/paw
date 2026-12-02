---
id: TASK-480
title: >-
  Test threads::only_a_group_with_enough_work_is_shared_between_threads depends
  on load
status: To Do
assignee: []
created_date: '2026-11-30T14:28:00Z'
updated_date: '2026-12-02T12:48:00Z'
labels:
  - bug
  - tests
  - agent:builder
dependencies: []
priority: medium
ordinal: 748000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
paw-engine test named in the notes of TASK-456; it can fail under a parallel suite. The tests must not depend on time or load (rust-testing): find what it times and make it count work, not wall time.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test gives the same result at any load: 20 runs under a parallel suite with no failure
- [ ] #2 It still fails when a group with too little work is shared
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
Fixed by TASK-605 (55cb1e66: engine WorkClock; 192/192 under load, fails with SHARE_NS=0).
<!-- SECTION:NOTES:END -->
