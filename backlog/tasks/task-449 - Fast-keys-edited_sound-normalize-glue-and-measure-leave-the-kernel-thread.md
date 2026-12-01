---
id: TASK-449
title: 'Fast keys: edited_sound, normalize, glue and measure leave the kernel thread'
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-12-01T01:56:00Z'
labels:
  - agent:builder
  - performance
milestone: m-10
dependencies:
  - TASK-413
priority: medium
ordinal: 713000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The ticket for decode, resample and peaks moves those jobs off the kernel thread. edited_sound, normalize, glue and measure still run on the kernel thread, so a key on a large file can stall.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of the four runs as a job off the kernel thread, and the key returns at once with a status
- [ ] #2 A test shows that the kernel thread does not wait for any of the four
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
2026-12-01: builder started (slot of TASK-458).

2026-12-01: reported; ADR 0103 proposed. In review.

2026-12-01: review: merge, with one round (glue and tempo race tests, edits path test, stale check narrowed, dropped glue file to unused/, untracked Ended jobs). Sent back.

2026-12-01: fix round done (race table for normalize and glue, edits path, narrow stale check, dropped glue file to unused/). Merge queue after TASK-308, full suite.

On main in merge 873da2f0a480 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
