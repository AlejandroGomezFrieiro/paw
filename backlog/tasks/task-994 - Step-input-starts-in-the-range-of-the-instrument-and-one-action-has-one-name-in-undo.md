---
id: TASK-994
title: >-
  Step input starts in the range of the instrument, and one action has one name
  in undo
status: Done
assignee: []
created_date: '2026-12-22T00:01:00Z'
updated_date: '2026-12-22T10:24:00Z'
labels:
  - bug
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1266000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, items 11 and 15. Step input starts at C4 on each instrument, so a line for a flute came two octaves low. An undo of one move of 729 notes lists it clip by clip, and some steps have the words of the key and not of the change (Paste at the cursor; Enter D and step on, as many as the count ...). Notation writes notes with no message.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Step input on an empty clip starts near the middle of the range that paw knows from the map or the samples, and at C4 when it knows none; the screen shows where
- [ ] #2 u after one action on many clips names the action and its total once
- [ ] #3 A paste and a step-input note say what changed in undo; notation says what it wrote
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
Decided at the review: with no map and no samples, step input keeps the guess by the name of the part (a Bass opens on F2), and C4 is for a part that says nothing. docs/images/cast-basics.cast shows the old words of undo; it goes with the pictures of TASK-975.

On main in merge ec11f9fc6eb436 (2026-12-22), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
