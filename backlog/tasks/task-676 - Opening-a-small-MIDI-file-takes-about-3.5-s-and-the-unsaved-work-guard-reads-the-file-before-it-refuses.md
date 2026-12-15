---
id: TASK-676
title: >-
  Opening a small MIDI file takes about 3.5 s, and the unsaved-work guard reads
  the file before it refuses
status: Done
assignee: []
created_date: '2026-12-06T17:08:00Z'
updated_date: '2026-12-15T01:46:00Z'
labels:
  - bug
  - agent:builder
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 750
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-669: on the dev build, :open of a one-note MIDI file takes about 3.5 s, and a :open or :edit that the unsaved-work guard refuses takes about 3.7 s, so the guard reads the file first. tests/unsaved.lua takes 30 to 65 s for 6 tests because of it. Measure where the time goes (tools/profile or the startuptime report), fix the cause, and make the guard refuse before it reads.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A refused :open or :edit reads no file
- [x] #2 Opening a one-note MIDI file on the dev build takes under 300 ms (bench or a count of work, not a wall-clock test)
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
12-15 merged. Cause: not the guard; path completion read the typed path's folder again at each key (/tmp has 80951 entries here). Completion now keeps the last folder listed and filters it while the stem grows and the folder mtime is unchanged. :open of one note costs 1 ms of CPU; folder reads for a 73-character path 73 to 9; tests/unsaved.lua 22 s to about 1.5 s. A spy test shows refused :open, :edit, :recover and the picker read no file. The remaining one read of a huge folder is in TASK-687 notes.
<!-- SECTION:NOTES:END -->
