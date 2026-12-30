---
id: TASK-1013
title: >-
  utau: a phonemizer of another language warns, and an error of the engine names
  its note
status: To Do
assignee: []
created_date: '2026-12-23T18:23:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - agent:builder
milestone: m-28
dependencies: []
priority: medium
type: bug
ordinal: 1285000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fourth symph review, section 4, item 12. (1) :utau.phonemizer with a German phonemizer on an English voice says how many notes cannot be sung, but not that the languages differ; lyric_language in problems.tl judges the letters only, and German and English share them. (2) "Sound file missing" and "Failed to parse oto.ini" come as a line of the log of the engine (engine.handlers.Log in init.lua), with no part, note or alias, at each open. (3) A singer chosen in the list undoes as "undid <CR>".
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A phonemizer whose language is not one of the voice gives a line that names both languages
- [ ] #2 A missing sound file names the part, the note and the alias that asked for it; a file that no note uses goes to the log only
- [ ] #3 The undo of a singer choice names the singer and the part
- [ ] #4 With too little memory for the engine, paw gives the cause and does not wait until the time limit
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
AC 4: with too little memory the engine stays alive, writes nothing in its log and never renders (seen under the 2 GB limit of the test suite, 2026-12-30).
<!-- SECTION:NOTES:END -->
