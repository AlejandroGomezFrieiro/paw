---
id: TASK-515
title: 'Selections as sets: registers, dot, macros and counts (SS3)'
status: Done
assignee: []
created_date: '2026-11-30T20:21:00Z'
updated_date: '2026-12-01T03:50:00Z'
labels:
  - agent:builder
  - keys
  - bundle
milestone: m-10
dependencies:
  - TASK-513
priority: high
ordinal: 783000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle SS3 of the selection design backlog/docs/designs/selection-sets.md (ADR 0097). The acceptance criteria are in the TASK-500 report part 1; copy them here at the start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A yank of a set keeps pieces with offsets; `p` in normal mode keeps the gaps; `p` in visual mode by the rules of design part 5.1, with the refusal message; `:registers` shows count and span.
- [ ] #2 The last change is a record (operator, count, register, shape); `.` in normal and visual mode by part 5.2. Coordinate with TASK-355 (repeat declarations).
- [ ] #3 `@a` and `:'<,'>normal` at each member, one undo step, stop message on failure.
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
2026-12-01: the SS2 builder continues here, based on the SS2 branch.

2026-12-01: reported. Decided: @a on one v range plays once at its start (design 5.3); piece offsets in beats. In review.

2026-12-01: review: fix first (a warn stops a macro run; . across views; message counter at the cap; pieces dropped silently). Sent back.

2026-12-01: review fixes done (warn stops only a run that changed nothing; . refused across views; message counters; pieces that do not fit are counted). Merge queue after SS2.

On main in merge cd0782c44ca1 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
