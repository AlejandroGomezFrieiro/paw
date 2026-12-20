---
id: TASK-955
title: >-
  Feedback and containment: each action reports what it changed, a failure stays
  in its window and says it in one line
status: Done
assignee: []
created_date: '2026-12-20T07:44:00Z'
updated_date: '2026-12-20T13:13:00Z'
labels:
  - agent:builder
  - ui
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1227000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADRs 0233 and 0234. Design: backlog/docs/designs/feedback-and-keys.md part 5, steps 1 to 6 and 10 to 12 (V1 the draw boundary; V2 W1 W2 a buffer only with its kind, the tab invariant, the restore filter, the property test of window commands; R2 the report of a turn; R1 R3 StepWords and the words of u; R5 plans by a dry run that name each removal; R4 own messages for gc, <A-j> and the others; S1 one line at a start error and a new project for a missing path; S2 one socket for each instance; S3 the doctor asks before it opens a device). Steps 7 to 9 and 13 (ADR 0235) are the next wave.
<!-- SECTION:DESCRIPTION:END -->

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
On main in merge ff47ce6f618388 (2026-12-20), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
