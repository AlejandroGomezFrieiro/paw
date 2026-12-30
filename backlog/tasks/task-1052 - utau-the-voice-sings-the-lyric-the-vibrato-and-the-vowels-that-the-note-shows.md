---
id: TASK-1052
title: >-
  utau: the voice sings the lyric, the vibrato and the vowels that the note
  shows
status: Done
assignee: []
created_date: '2026-12-30T15:00:00Z'
updated_date: '2026-12-30T20:25:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-28
dependencies: []
priority: high
type: bug
ordinal: 1324000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From an opera scene sung by a DiffSinger voice in Italian (2026-12-30). (1) A held note takes the next syllable: vocal part, Italian phonemizer, three notes of a beat, :lyrics la la la, then :lyrics u- - no: 'no' is sung on note 2. On notes that never had a lyric it is right, and +~ works. Seen 2 of 2 times. (2) The vibrato of a note is not sung: the note shows 60 cents, the measured pitch stays within 12; a drawn pitd curve works (38 cents). (3) :utau.ai_pitch on and off give the same file, byte for byte. (4) The a of no_ad in 'u-no_ad u- - no' is missing from the phonemes with no warning. (5) phonemes=it/u,it/n is taken as one phoneme. (6) _ from the lyric popover makes an extender that the phonemizer refuses, 15 messages. (7) The README is wrong for :note.set ph= and :note.set vb depth=. (8) Each phoneme shows 'it/', which fills the row, and +~ prints in the score.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of the first four has a test at the seam where it goes wrong, and one run with the real engine whose pitch and phonemes are measured
- [ ] #2 One sign for a melisma works in the popover, the lyric sheet, the score and the singer
- [ ] #3 A vowel of the text that no phoneme sings gives a warning at its note
- [ ] #4 What a voice cannot do (vibrato, AI pitch) is said at the command
- [ ] #5 The README's commands run as written, by a test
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
Reviewed three times; ready to merge at ead9faee493438. Left: anhelo splits as a- nhelo (the sound is right); an export to OpenUtau loses the _ of two words on one note.

On main in merge d7eb2fe3a3860f (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
