---
id: TASK-478
title: >-
  Editors: sessions of an outside program in its own window (open, watch, return
  as a take, permit)
status: To Do
assignee: []
created_date: '2026-11-30T13:12:00Z'
updated_date: '2026-11-30T13:31:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies:
  - TASK-177
  - TASK-319
  - TASK-476
priority: low
ordinal: 745000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of the outside program placement of TASK-476. Open a subject in an outside program (a wave editor, Blender for a video lane) in its own window: export in the exchange format, watch, bring the result back as a new take with provenance (the editor and its version) in one undo step, cancel; the permit of ADR 0029 for each program, a scratch HOME, never on project open; a missing program keeps the data and K names it. Acceptance criteria come from the accepted ADR of TASK-476. First users: an outside wave editor for an audio clip, video lanes (TASK-320).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 paw.editor.formats with midi, midi2 and wav
- [ ] #2 EditStamp on ClipTake, saved in take.json (Rust round trip)
- [ ] #3 With a stub program: the permit is asked once; a return makes a take with a stamp in one undo step; a later save of the same session replaces that take (owner 2026-11-30); a return after an edit in paw makes a new take; a gone clip refuses the return and keeps the file; cancel works; an absent program keeps the data and K names it; nothing starts on open
- [ ] #4 A scratch HOME by default, and the permit of each program has a 'use my settings' choice (owner 2026-11-30)
- [ ] #5 :editors lists the sessions
- [ ] #6 :utau.openutau becomes a program editor with ustx
- [ ] #7 Docs change; Vale 0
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
