---
id: TASK-516
title: 'Selections as sets: the other views and kinds (SS4)'
status: Done
assignee: []
created_date: '2026-11-30T20:21:00Z'
updated_date: '2026-12-01T03:50:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-10
dependencies:
  - TASK-513
priority: high
ordinal: 784000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle SS4 of the selection design backlog/docs/designs/selection-sets.md (ADR 0097). The acceptance criteria are in the TASK-500 report part 1; copy them here at the start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Devices view: node sets (discontinuous), `gs` refuses many pieces with its message, inspector values on each member.
- [ ] #2 Lane rows of the arrange view (points), controller moves and the velocity lane of the roll (the `paw.controls` store moves into the set), mixer strips, the event list of ADR 0096.
- [ ] #3 Drum grid, score and vocal editor declare their kinds with `paw.selection.kind`; their READMEs name the keys.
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
2026-12-01: the SS3 builder continues here, based on the SS3 branch.

2026-12-01: reported (one branch, full suite 218/218). In review.

2026-12-01: review: fix first (point moves of a set lose points; M/s on a mixer set; inspector guard). Sent back with a merge of main (PR7 conflicts). SS3 lands with SS4.

2026-12-01: review fixes and the merge of main done (full suite 219/219). Decided: in the mixer, x-mode s solos the set (kinds without inside keep s free). Last small round, then SS3+SS4 merge together.

2026-12-01: mixer x-mode s solos the set. Merge queue (with SS3) after TASK-470.

On main in merge cd0782c44ca1 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
