---
id: TASK-968
title: >-
  Instruments sound as their files say: every sampler opcode, a missing file
  fails at open, ranges for plugin instruments
status: Done
assignee: []
created_date: '2026-12-20T19:17:00Z'
updated_date: '2026-12-21T03:21:00Z'
labels:
  - agent:builder
  - sampler
  - ux
milestone: m-25
dependencies: []
priority: high
ordinal: 1240000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes of the second symphonic review (the second symphonic review, section 4; the problem number in brackets). The theme: an instrument sounds as its file says, or paw says why not, at open and not after a render.
1. [S2-1] Regression: the sampler ignores `set_ccN` and `amplitude_onccN`, which its README lists, so an SFZ with `<global> set_cc11=127 amplitude=0 amplitude_oncc11=100` renders silence (the whole orchestra of the song). The load says `unknown opcode set_cc11` once. Find the commit that lost them, and the cause. Play every opcode that the README lists. An opcode that the sampler does not play is a problem in the problems list with the file and the line, and the README list is true (a test reads the README list and loads each opcode).
2. [S2-5] A missing instrument file (an SFZ that was moved) makes the device failed at open (ADR 0243), with the path, in the problems list and in the open message; `:device.restart` loads it again. Today the open says `51 devices are ready`, and only `:sampler.load` brings it back. TASK-965 makes a failed device stop a render: give it the status, and do not change the render code.
3. [S2 section 7 item 1] A part whose instrument cannot sound (all regions at zero amplitude with no controller that raises it, no region for its notes) is a warning at open and in `:art.check`, not a silent part after a render.
4. [S2-2, 2.5] Instrument ranges for plugin instruments: a range from the articulation map (or a new field of the map) is checked as the ranges of the sampler are, and `:art.check` flags notes outside it. `:art.check` ends with a message, not only a count in the status line. TASK-967 finds why MODO BASS 2 is silent below D3; you give the range its check.
5. [S2-12] `:art.generate` on a sampler of one articulation gives a clear message, once (today: `no device of the part describes its instrument …`, twice).
6. [S2 2.3] `:sampler.info` says which controllers the instrument follows (CC1, CC11). `voice.voice` with note names gives a clear error, not `voice.tl:74: attempt to perform arithmetic on a string value`.
Area: the sampler extension (Rust and its Lua), its README, articulation maps and :art.check, the device status at open for instrument files.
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
On main in merge 6e0371f696c090 (2026-12-21), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
