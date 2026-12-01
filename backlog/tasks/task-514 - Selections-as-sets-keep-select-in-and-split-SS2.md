---
id: TASK-514
title: 'Selections as sets: keep, select in and split (SS2)'
status: Done
assignee: []
created_date: '2026-11-30T20:21:00Z'
updated_date: '2026-12-01T01:40:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-10
dependencies:
  - TASK-513
priority: high
ordinal: 782000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle SS2 of the selection design backlog/docs/designs/selection-sets.md (ADR 0097). The acceptance criteria are in the TASK-500 report part 1; copy them here at the start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `s` select in, `g/` and `g!` keep by a query of queries.md, with a bare test meaning the main kind of the view; Tab completes fields; an empty result leaves the set with a message.
- [ ] #2 `Alt-s` split at bar lines (count = bars), `Alt-S` by `Nbar`, a note value or a step pattern `x.`; lines from `paw.timegrid`; a pattern on objects keeps by order.
- [ ] #3 `:selection.keep[!]`, `:selection.split`, `:selection.primary`; `:'<,'>select` selects in. Tests with real keys for each, and for meter changes and swing.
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
2026-12-01: the SS1 builder continues here, based on the SS1b branch.

2026-12-01: reported; ADR 0107 proposed. Decided: after a split the primary is the first piece; notes the roll cannot show drop out with a count. Its fix of an SS1b regression (a set of one marks no primary) is cherry-picked onto task-522. In review.

2026-12-01: review: merge after a short round (queries over the set only, with a bench; 0bar refused; completion of the held kind).

2026-12-01: round 2 done (queries read only the set's clips: g/ 8.6 ms on 3 of 500 clips; gv swaps with the set before). Merge queue after SS1b.

On main in merge 3a93b3e202b3 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
