---
id: TASK-567
title: 'Design: the engine''s messages by concern, and no mirror enum for drops'
status: To Do
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-13T13:30:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-18
dependencies: []
priority: low
ordinal: 835000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 5 of the review, design first with a benchmark: Msg (paw-engine/src/engine/msg.rs:22, 45 variants, 481 refs in 51 files) into sub-enums by concern, as ADR 0068 does for sync; Garbage (msg.rs:238, 21 variants mirroring Msg boxes) replaced by one boxed value handed back without a new allocation. Audio thread: no lock, no allocation, no wait. Propose an ADR; implement if the bench and the no-alloc test stay green.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ADR proposed with the bench numbers before and after
- [ ] #2 no-alloc test, render-gate and engine tests pass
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
12-13 owner: m-22 keeps only the work of the API lock; this moves to m-18 unless it blocks a contract change.
<!-- SECTION:NOTES:END -->
