---
id: TASK-1077
title: 'Notation: kanji, hanzi and hangul print with a font of the system'
status: To Do
assignee: []
created_date: '2026-12-31T00:34:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1057
priority: medium
ordinal: 1349000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The page draws Latin, Greek, Cyrillic and kana with the faces that paw ships. Kanji, hanzi and hangul are empty boxes, and a message names them. Lyrics for the singing extension and titles can have them. The work on the style of a score measured a fallback: the search for a font of the system takes 10 to 60 ms and a usual file is 33 MB. The widths and the pages must be made again when the font arrives. Arabic (shaping, right to left) and emoji are not part of this.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A title, a lyric and a staff name in kanji and in hangul print in the terminal pictures, PNG and PDF when the system has a font for them
- [ ] #2 The search and the load are never on a key, and the page is laid again one time when the font arrives
- [ ] #3 With no font the boxes and the message stay, and the message says which package or option helps
- [ ] #4 The tests use no font of the machine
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
