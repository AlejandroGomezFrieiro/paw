---
id: TASK-1055
title: >-
  Notation: barlines, repeats, segno, coda, jumps, pickup and bars with no meter
  are signs of the song
status: In Progress
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-31T07:26:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1053
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1327000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 3 of the design of professional notation. ADR 0286. Bars go in and out on all staves with :bar.insert and :bar.delete. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Barlines and repeats are the same in each part and in MusicXML.
- [ ] #2 Segno, coda, D.S., D.C. and fine are typed in `\b`.
- [ ] #3 `:bar.insert` and `:bar.delete` act on all staves in one undo step.
- [ ] #4 Pickup and free bars number right.
- [ ] #5 After an export and an open, a pickup bar stays a pickup bar, and no bar gets a double barline that the file did not have
- [ ] #6 A WAV export with marks writes no cue point for a mark that an extension owns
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

AC 5: two files of the round trip give a pickup back as a full bar, and b-vocal gets a double barline on bar 2 (2026-12-30).

From the work on the marks of a clip: a bar in the key of the song, with no key written, has nothing that a move can take. After :7,8m! 1 with D major from bar 7, bar 3 has D major in the full score too. The notation page gives \k as the cure. Decide here if the key of the song is a sign at a bar.

From the review of the sign table: the marks of the score are in paw.marks. The keys of the user on marks (ma, m Enter, :mark, :mark.move, <leader>rx, the next-mark key, the ruler) must not change them or stop at them. A generic field of paw.marks.kinds does this, in TASK-1053 if it is small, else first here. A metronome with two note values, chord symbols and figured bass are nested elements in MusicXML and need a hook of the row.

Built: signs of the bar with \b, endings, jumps, rehearsal marks, pickup as bar 0, :bar.insert and :bar.delete. In review.

Review 1: HOLD. :bar.insert and :bar.delete cut a held note at the edge and lose notes of linked clips, with no message. :d! and :co! on main do the same. All else passes, and the render with no pickup is bit for bit the same.
<!-- SECTION:NOTES:END -->
