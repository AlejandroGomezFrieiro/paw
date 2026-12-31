---
id: TASK-1078
title: 'Notation: cellos and double basses on one staff are written at written pitch'
status: To Do
assignee: []
created_date: '2026-12-31T00:53:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1056
priority: medium
ordinal: 1350000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A staff that a cello part and a double bass part share is drawn at sounding pitch. The basses stand an octave below the cellos, with up to three or four ledger lines. An engraver writes one line of notes there, because the double bass reads its part an octave higher than it sounds. The pitches are correct today, and the page is only unusual. The same is true for bassoon and contrabassoon, and for a tenor clef in a double bass part, which stands at sounding pitch in the full score.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Cellos and basses that play in octaves show one line of notes on their shared staff, and the MIDI does not change
- [ ] #2 Where the two parts differ, each has its voice at its written pitch
- [ ] #3 A note typed on the shared staff goes to the part and the octave that the staff shows, and K says how it sounds
- [ ] #4 MusicXML and LilyPond keep the sounding pitch of each part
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
