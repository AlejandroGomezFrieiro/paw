---
id: TASK-1066
title: >-
  Notation: the page keeps what was written, and the playing keeps its own time
  and loudness
status: To Do
assignee: []
created_date: '2026-12-30T16:40:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies: []
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1338000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner, 2026-12-30: notation is an abstract version of the song. Dynamics change the MIDI, but humanization does not show in the notation. Tried on main with typed notes at 120 bpm. A note typed in notation has no written place in its data: the page guesses it from the MIDI each time. A nudge of up to 40 ms (0.08 beat) does not change the page. A larger nudge of an eighth note rewrites the beat as a sextuplet or a triplet; -0.125 beat gives a 48th, a 96th and a 32nd with ties. All notes loosened by up to 0.08 beat broke the rhythm of one bar in 1 of 4 tries. A dynamic writes one velocity on each note that it reaches, so a phrase with velocities 55 to 73 becomes 96 on each note, and the player's accents are lost. Direction: a note that notation wrote keeps its written place and length beside its spelling, in note.meta.notation; the MIDI note plays with an offset from it. A free nudge, a humanize and a groove change the offset; a move by a step of the grid, or an edit in notation, changes the written place; a note played far from its written place is shown, never silently rewritten. A dynamic moves the level of the phrase and keeps the differences between its notes. g= still writes the page again from the playing, and = still makes the playing exact. Needs an ADR: it says what 'MIDI is the truth' means for the written place.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A typed phrase, then a nudge of each note by less than half of its written value, a humanize and a groove quantize: the page does not change by one sign, and the sound does
- [ ] #2 A move by a grid step in the roll changes the page, and K tells how far a note plays from its written place
- [ ] #3 A dynamic, a hairpin and g@ keep the differences of velocity between the notes; a way to make them equal exists
- [ ] #4 Recorded or imported notes, with no written place, are read as today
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
Gate (owner, 2026-12-30): terminal and keys first. Each feature works in cells with no pictures, by operators, text objects, popovers and Ex, with count, . and u, before the engraved page.

TASK-1046 adds the key at in note.meta.notation: where notation wrote the note. Build on it.

From TASK-1046, what this ticket must change: keep the start that a note had when at was written and compare shifts with it (a split after a humanize leaves no shared shift now); give a lone note off the grid its written place, the rest is the nudge; keep len on each note. places.lua holds the rule of today.

A typed dotted rhythm humanized by 0.01 beat becomes even eighths (also on main, 2026-12-30).

Already built by the import work: each note that notation writes keeps at (the written place) and len (the written length) in meta.notation, and places.lua reads them. A length or a start changed by playing does not show. Left for this ticket: keep the start that the note had when at was written (a humanize after a split leaves no shared shift), a lone note 1/8 beat or more off the grid, the humanize modifier of a clip (not tested), and dynamics that keep the differences of velocity.

TASK-1054 runs at the same time and moves times in meta at a cut, a join and a stretch. The written place is a time too. Test it after S, J and :m!, and use the rule of ADR 0287 if it covers note meta.
<!-- SECTION:NOTES:END -->
