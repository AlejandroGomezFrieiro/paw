---
id: TASK-823
title: >-
  Grays stay gray at 16 colours; text aligned around wide and combining
  characters
status: Done
assignee: []
created_date: '2026-12-14T22:13:00Z'
updated_date: '2026-12-15T20:05:00Z'
labels:
  - agent:builder
  - ui
milestone: m-25
dependencies: []
priority: medium
ordinal: 1078000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rest of AC2 of the visual hierarchy ticket. At 16 colours a faint gray on a gray strip maps to blue on some palettes (off switches, labels, -inf, fader rails): a gray source maps to the nearest gray (0, 8, 7, 15) or a cue (ADR 0173 colour depth). Combining marks with no precomposed form drop today (Thai, Hindi, Vietnamese stacked marks, a mark after a wide character): a cell of paw-scene holds one char, so it needs a grapheme per cell. A paw-scene change can stop the paused paw-gui build: say so.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A 16-colour golden of the dense song has no blue on gray
- [x] #2 Labels with wide characters and stacked marks stay aligned, proved by a golden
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
12-15 PO: TASK-388 (Done) fixed wide and emoji cells in the terminal writer and the Café case of TASK-766 AC10. This ticket is only what is left: a grapheme per cell in paw-scene and the gray rule at 16 colours. No duplicate.

12-15 PO: start after TASK-821 is on main (colour and text width code, many test strings).

12-15 builder: AC1 golden tests/screens/heads/dense_187_16.txt plus a check that no cell whose 24-bit color is a gray shows as blue 4 or 12 (fails with the rule taken out). AC2 golden tests/screens/heads/stacked_marks.txt (Thai, Hindi, decomposed Vietnamese, a mark after a wide character, an enclosing mark). Found and fixed: the terminal writer showed a part of an old frame after a failed write. Proposed ADRs 0180 (a cell holds a grapheme) and 0181 (a gray takes a gray at 16 colors). Reviewed: paw-gui makes no paw-scene Cell. Queued after 836.

Merged. ADR 0180 and 0181 accepted; ADR 0173 point 3 and 08-concepts updated.
<!-- SECTION:NOTES:END -->
