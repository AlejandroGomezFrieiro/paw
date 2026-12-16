---
id: TASK-869
title: 'MIDI clock: an option to send the clock while the song is stopped'
status: To Do
assignee: []
created_date: '2026-12-16T14:22:00Z'
labels:
  - agent:builder
  - midi
  - sync
milestone: m-18
dependencies: []
priority: low
ordinal: 1136000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0192 sends the MIDI clock only while the song plays. Some gear reads the tempo from a running clock even when stopped. Add an option for that, as other DAWs do.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With the option on, ticks go at the tempo while stopped and Start/Stop still follow the song; a test checks the frames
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
