---
id: TASK-1048
title: >-
  Notation: the engraved page has no collision, and lyrics, tremolo and text
  look as in print
status: Done
assignee: []
created_date: '2026-12-30T14:35:00Z'
updated_date: '2026-12-30T20:25:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies: []
priority: high
type: bug
ordinal: 1320000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the copyist's review (2026-12-30), beside MuseScore Studio 4.7. Severe: a time signature inside a system prints on the first note; tremolo strokes float over the heads and not on the stem. Major: dots of a start repeat touch the note; no line at the left joins the families of a system; rests of an empty voice in the left hand; a lyric hyphen is glued to the syllable and _ prints as a character (centred hyphens and an extender line are right); accents inside heads and ledger lines in chords; a half note of voice 2 shares a quarter head; an ending over two bars is drawn in two pieces. Minor: the tempo note is too large with a gap; text is sans serif (a serif text face is usual); expression text is bold and not italic; Bb in a chord symbol has a letter b; bar number 1 shows; systems do not spread over the page. A beam over two staves is part of the design of professional notation, not of this ticket.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 For each fault, a test of the layout or the skyline shows the clear space, not a picture compare alone
- [ ] #2 A vocal score, a quartet and a page with repeats are exported before and after, and the pages are looked at
- [ ] #3 The terminal view keeps its look or gets the same repair
- [ ] #4 The time of the paint bench does not grow by more than 5 percent in instructions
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
From the opera scene (2026-12-30): when a system is taller than the page, the PDF cuts off the lowest staves with no message (18 parts: no cellos, no basses). Never cut a staff: a smaller staff for that system or page, and a message. The harp is cut between the hands note by note. A melisma prints a line of underscores, one under each note, and must be one extender line. Stage directions are bold and must be italic.

Built; in review. Left: the harp is still divided between the hands note by note; serif and italic text are in the bundle of the style.

On main in merge 20dbfb0e543424 (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
