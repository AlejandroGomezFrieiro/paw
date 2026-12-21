---
id: TASK-951
title: >-
  Big projects load and save safely, and interop exports never drop things in
  silence
status: Done
assignee: []
created_date: '2026-12-19T14:14:00Z'
updated_date: '2026-12-21T17:26:00Z'
labels:
  - agent:builder
  - project
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1223000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the symphonic review (the symphonic review (review.md of the eval folder symph); [B n] is its bug number; section 6 Scale).
1. [B5] Queue time counts against the 45 s load limit of a device: with 30 samplers of 13 s each, 9-24 fail on open and :device.restart of nine pushes others past the limit. Count only the device's own load time. A command restarts every stopped device.
2. [B4] Samplers fail 0.6 s after open with 'no plugin clap:dev.paw.sampler here' on some opens of a 54-part project. Find the race (the sampler extension's registration vs the project's devices).
3. 'paw sampler on Vln II is not installed or did not load' says the real cause (the queue, the limit) and names :device.restart.
4. A render made right after a failed open must not run without the devices, or must say clearly what it left out (see TASK-948 item 8).
5. [B6] :q one second after :w lost five parts: part.json had no lanes entry and the next :w deleted the note files. :q waits for a save in progress; a save is atomic for each part; a write never deletes note files of a part whose lanes it did not read.
6. [B7] :export x.rpp drops VST3 instruments (Ugritone Drums, MODO BASS 2 via yabridge) with no FXCHAIN and no line in the report. Write them, or list each loss.
7. [B8] A subproject (:nest.new) makes :export of RPP and DAWproject fail ('Toll is not a MIDI clip'). Export it as audio or MIDI and list it.
8. Open time: aim at a 50-part orchestral project usable in about 20 s (load in parallel within the limit, devices that are not heard yet load later).
<!-- SECTION:DESCRIPTION:END -->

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
Design done and accepted 2026-12-19: backlog/docs/designs/load-and-save.md. Build tickets come from part 5 of the page when the owner says go.

After wave 3: items 4, 6 and 7 are done (TASK-965 stops a render with a failed device; TASK-969 writes VST3 instruments to the RPP and a subproject as audio). TASK-968 made a missing instrument file a failed device at open. Left: items 1, 2, 3, 5, 8. Risk from TASK-968: loading.tl keeps the devices of the last session as offline when they did not load, so a sampler that failed at open can stay offline at the next open; look at it with item 3.

Wave 4: items 1, 2, 5, 8 already fixed by TASK-953 and TASK-954 (review-2 measured them on the real project). Item 3: the memory of failed loads keeps only hung and crashed loads (ADR 0255), and the problems-list line of a refused state has a test. F13 and the open profile are not built: the open goal is met without them.

On main in merge 3d3ea1f40e6119 (2026-12-21), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
