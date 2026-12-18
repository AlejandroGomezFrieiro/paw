---
id: TASK-899
title: >-
  utau: a part that sings nothing, a note with a phonemizer error, and engine
  errors are shown in paw
status: Done
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:builder
  - utau
  - feedback
milestone: m-25
dependencies: []
priority: high
ordinal: 1171000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). Harmony parts sang Japanese phonemes or nothing for six sessions; the Adlibs part was silent; the engine log had 215 errors per sync and paw showed none. The default phonemizer of the voices was Japanese for English lyrics. Show phonemizer and render errors in the quickfix list and as a message, mark notes with errors in the roll, and warn when the lyric language does not fit the phonemizer (or pick the phonemizer from the lyric language).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: an English lyric on a voice with a Japanese phonemizer gives a visible warning and a quickfix entry per failed note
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
On main in merge a948fd68bbb130 (2026-12-18), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
