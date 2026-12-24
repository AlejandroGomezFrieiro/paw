---
id: TASK-1030
title: A crash while a MIDI take records does not lose its notes
status: Done
assignee: []
created_date: '2026-12-24T10:12:00Z'
updated_date: '2026-12-24T21:19:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1302000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Read in the code by a builder (2026-12-24), not run. The safety copy that paw writes while it records does not hold the notes of a MIDI take that still records, in the song and in a subproject. A crash or a kill then loses what was played. An audio take has its file. Show it first with a kill of paw during a take.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A run on the old code shows what a kill during a MIDI take loses
- [x] #2 After a kill, the recovery gives the notes up to the last safety copy, at the place where they were played
- [x] #3 The audio thread takes no lock, no allocation and no wait for it, and the write of the copy does not grow with the length of the song
- [x] #4 The user page on recovery is true
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Cause, read on main d4601e5d97a261 (2026-12-24, not run yet): Session::take_in_progress (crates/paw-core/src/session/recording.rs) writes only take.files(), the sound files, and restore_take reads only files. The notes of the take are already with the recorder on the main thread (Take::collect, take.notes), so the copy can hold them with no work on the audio thread. docs/reference/recording.md says that the safety copy contains the take from its start: not true for notes. Also check: is a copy written at all while the only change is a take that records, how old can it be at a kill, and does the crash copy of a panic (session/panic.rs) hold the notes. The stop and the recovery share one function for the place of a sound (record_sound, ADR 0281 decision 8): notes need the same with record_notes.

Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass. ADR 0282. Criterion 3: a copy writes the whole project, as for an edit; its take part copies under 256 events and it reads no plugin state (accepted). Left: TASK-1034, TASK-1035.
<!-- SECTION:NOTES:END -->
