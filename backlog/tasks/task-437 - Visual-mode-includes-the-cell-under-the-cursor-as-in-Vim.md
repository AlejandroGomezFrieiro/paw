---
id: TASK-437
title: Visual mode includes the cell under the cursor, as in Vim
status: Done
assignee: []
created_date: '2026-11-29T15:10:00Z'
updated_date: '2026-11-29T18:05:00Z'
labels:
  - agent:worker
  - ux
  - keys
milestone: m-15
dependencies: []
priority: high
ordinal: 528000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-11-29: selecting 4 bars with hjkl needs 4 bars and one more step, because the selection stops before the cursor's cell. In Vim, v on 'c' of 'cat' and 2l selects 'cat'. Cause: runtime/lua/paw/keymap.tl selected(): c1 = max(anchor, cursor); the later end's cell is added only with grid.extent, or when the selection did not grow. Fix: in visual mode (char and block), the selection covers the cell at each end: from the start of the earlier cell to the end of the later cell (grid.cell, else one grid step). Operators with motions (d4l, dw) keep their exclusive rule. V (lines) is unchanged.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In the arrange view and the piano roll, v then 15l at a grid of beats selects 16 beats, the 4 bars from the first cell to the cursor's cell, and d deletes exactly 4 bars
- [ ] #2 Moving left works the same: v then 15h covers the cursor's cell and the start cell
- [ ] #3 Block mode (Ctrl-v) follows the same rule; V is unchanged
- [ ] #4 A view with grid.extent (a note in the score) still includes the whole item at the later end
- [ ] #5 Tests with real keys in each view that has a visual mode; existing tests that relied on the old end are corrected, not deleted
- [ ] #6 docs/reference/grammar.md and each page that describes the visual selection say the cursor's cell is included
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
PO 2026-11-29: built, waiting for the merge (in the merge chain now).

Merged on main 2026-11-29 (0a05258d) after the full suite; one guide test fixed at the merge (paw.messages is a module).
<!-- SECTION:NOTES:END -->
