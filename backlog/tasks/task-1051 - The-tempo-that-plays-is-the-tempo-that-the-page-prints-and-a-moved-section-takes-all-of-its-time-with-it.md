---
id: TASK-1051
title: >-
  The tempo that plays is the tempo that the page prints, and a moved section
  takes all of its time with it
status: Done
assignee: []
created_date: '2026-12-30T15:00:00Z'
updated_date: '2026-12-30T20:25:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
type: bug
ordinal: 1323000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From an opera scene written in paw (2026-12-30). (1) A rit. overwrites the next tempo mark. Empty project, a few bars of notes, :tempo 100 at 3, :2notation.tempo rit.: bar 3 plays at 38.4. In the opera the page printed 'Agitato = 108' and paw played 57.6. Seen 5 of 5 times. (2) A section that moves leaves its tempo points, key signatures, rehearsal marks and most dynamics behind: :45,62m! 81 says 'moved bars 45-62 to 81.1.00', and 108 bpm stays at bar 45, also with paw.opt.ripple = "all". The score then has blocks of empty bars at each join. Seen 2 of 2 times. An earlier fix moves the tempo, meter, key and marks of a section with it for another command: find why m! does not take that path.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A rit. or accel. ends at the next tempo mark and leaves its value; property: after any edit of tempo marks, each mark on the page has the tempo that plays there
- [ ] #2 With real keys: a range of bars moved, copied and deleted takes its tempo, meter, key, marks and notation data with it, as one undo step, or the message names what stays
- [ ] #3 The page of sections and the page of tempo are true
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
On main in merge 9c260e84f1cc2a (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
