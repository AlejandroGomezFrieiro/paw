---
id: TASK-783
title: Value keys and clip deletes say what changed, in the words of their undo
status: Done
assignee: []
created_date: '2026-12-13T15:40:00Z'
updated_date: '2026-12-14T16:07:00Z'
labels:
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1038000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the UI review of 12-13. + on a part gives no message; x on a clip says 'deleted 16 beats' while its undo says 'Delete the clip'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 + - [ ] on a part say the new value (Bass volume +1.0 dB)
- [x] #2 x names the clip, and u says undid with the same words; real keys prove it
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
12-13 owner tried the browser prototype of the arrange view polish and approved it. Reference: .orchestrator/prototypes/arrange-polish.html (press \ to compare with main): quiet headers, dimmed silent clips, red REC pill and playhead, ▼ in the ruler, one focus rule, grouped ? sheet with search, messages that name the part, clip and value in Vim notation, 3d shown once with motions in the key bar, 'no audio'. Match its behaviour; paw's own palette and exact layout win where they differ.

12-14 merged: part volume/pan keys and kernel x on a named clip say the change in the words of the undo step (common.change_parts, Acting.names_clip); 9-row real-keys table. Rest (mixer, roll, takes, bar range) in TASK-811.
<!-- SECTION:NOTES:END -->
