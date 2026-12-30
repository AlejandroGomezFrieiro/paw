---
id: TASK-1046
title: 'Notation: an import and an export keep the music, or say what they left out'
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
ordinal: 1318000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the copyist's review (2026-12-30). (1) A transposing part first in a MusicXML file gives its written key to the whole score: a violin in C gets two sharps, and the clarinet part prints in a wrong key. (2) A nonuplet of 32nds loses its last note, the next one starts with a rest and ends with a grace note; nested tuplets get a wrong rhythm. (3) Lost with no word: percussion clef and unpitched notes, measure repeats, slashes, noteheads, spiccato, a syllable of verse 2 on a tied note. (4) A grace note of the right hand goes to the bass staff; an arpeggio of one hand rolls both; cue notes that are left out change the bar to 3/4. (5) Double and final barlines reach MusicXML in the first part only, and each part goes out as MIDI program 1. (6) :open x.musicxml as the first command of a session with paw.ext.use("notation") says 'is not a project folder'; after :ext.load notation it works.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each part of an imported score has its sounding key, and a transposed part prints in its written key, with the transposing part first, last and alone
- [ ] #2 Nonuplets, septuplets and nested tuplets come back with each note at its place and length; what cannot be kept is named
- [ ] #3 A test takes a file with each element that paw does not keep: the message counts every one, none is lost in silence
- [ ] #4 Grace notes, arpeggios and cues stay on their staff and change no bar length
- [ ] #5 An export has the barlines and the MIDI program in each part, and MuseScore reads them
- [ ] #6 With real keys: :open of a score is the first command of a session with paw.ext.use, and opens it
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
Built; in review.

On main in merge 87cf473ed69036 (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
