---
id: TASK-911
title: >-
  Small UX faults of the evaluation: pager too small, export replace differs by
  format, f picker makes an empty undo step, count in insert mode, bVI names
status: To Do
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-22T07:24:00Z'
labels:
  - agent:worker
  - ux
  - bug
milestone: m-25
dependencies: []
priority: low
ordinal: 1183000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). (1) the 'not carried over' list in a split opens a window that says only 'too small'; (2) :export to an existing WAV shows a plan, to an existing MIDI file it refuses, and keys after the WAV export go into the plan float; (3) f then <CR> in the inspector makes an undo step 'Parameters' that changes nothing; (4) 32l in insert mode moves one step though the docs say a count goes first; (5) the chord picker names minor-key chords VI/VII, paw.harmony and the docs say bVI/bVII.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One test for each of the five items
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
Partly merged 2026-12-18; the rest was not reproduced (see the bundle report). The second evaluation decides.

The f-picker part is merged with bundle J (f then Enter selects, Ctrl-s puts it first).

2026-12-22: what is left is in TASK-996. Archived.
<!-- SECTION:NOTES:END -->
