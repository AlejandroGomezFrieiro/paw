---
id: TASK-700
title: A live test of slices counts slices of wall time and fails under load
status: Done
assignee: []
created_date: '2026-12-07T13:02:00Z'
updated_date: '2026-12-08T06:46:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 968000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-07 in a merge check under load (the merge of the clip bodies of the row painter, which does not touch slices): tests/live_limits.lua 'a long job runs in slices of at most its time, and a key comes in between' got 9 slices, want at least 10. The body spins on api.now() (busy) for 50 ms of wall time in slices of 4 ms; a preempted slice burns more time, so fewer slices run. That is a wall-clock pass condition (TEST-LESSONS rule 4). Quarantined the same day.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test drives the slices with the manual clock or counts work, not wall time
- [ ] #2 50 runs shuffled on 4 cores under load pass; the quarantine line is removed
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
12-08: bundled with TASK-697 (one worker, worktree task-697).

On main in merge e4dfebb719ac0 (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
