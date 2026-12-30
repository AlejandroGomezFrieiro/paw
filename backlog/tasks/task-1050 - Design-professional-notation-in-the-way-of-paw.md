---
id: TASK-1050
title: 'Design: professional notation in the way of paw'
status: Done
assignee: []
created_date: '2026-12-30T14:35:00Z'
updated_date: '2026-12-30T15:10:00Z'
labels:
  - agent:builder
  - architecture
  - extensions
milestone: m-29
dependencies: []
priority: high
ordinal: 1322000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design the missing features of a professional score editor, before any of them is built. The features, in the order of the copyist: (1) an instrument table (clef, key, range, order, names in English, Italian and German), a score from a list of instruments, the order of staves, a voice over its piano; (2) percussion staves, the drum map and noteheads; (3) articulations: bowings, harmonics, staccatissimo, open, stopped, snap, breath, caesura, fingering; (4) lines: pedal, octave lines, glissando, trill, tremolo of two notes; (5) voices over two staves with one beam, slurs over staves; (6) segno, coda, D.S., D.C. and the playback of repeats, jumps and ornaments; (7) text styles, system text, stage directions; (8) hidden empty staves, page breaks, movements, title and composer; (9) a style as a buffer to edit; (10) instrument changes, a transposed full score, bars in and out on all staves, a pickup bar, bars with no meter for recitative; (11) pizz. and con sord. that change the sound; then flips, offsets, slashes, measure repeats, nested tuplets, swing as a mark, cautionary accidentals. MIDI stays the truth, a project plays without the extension, and no palette is copied: each feature is an operator, a text object, a popover or an Ex command by the key rule. ADR 0007 (notation to Rust later, when the owner says so) holds: the design measures what the Lua code can carry and says which parts would be built twice, so that the owner can decide.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One model for marks, lines and text on notes, staves and systems, with how each is kept, moved by an edit, copied, undone, exported to MusicXML and drawn in the terminal and on the page
- [ ] #2 A table of each feature with its key, popover or Ex command, checked against the key rule and the keys in use
- [ ] #3 What plays is a derived lane or played notes in MIDI, with the reason; repeats and jumps in playback are generic in the core or are refused with a reason
- [ ] #4 Proposed ADRs, and build bundles of one area each with their order and what each depends on
- [ ] #5 Measured: the cost of the engraver and the model per bar and per staff, and which features ADR 0007 would build twice
- [ ] #6 Screens of the terminal and the page for the five features that a user meets first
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
Design accepted (ADR 0286, 0287, 0288, 0290, 0291); ADR 0289 (repeats) waits for the owner. Twelve bundles are on the board. The prototype stays on its branch and is not for main.
<!-- SECTION:NOTES:END -->
