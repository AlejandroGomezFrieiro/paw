---
id: TASK-885
title: >-
  A key that takes the Lua heap past its cap: the message of the frame can come
  before the message of the key
status: Done
assignee: []
created_date: '2026-12-18T09:05:00Z'
updated_date: '2026-12-18T12:07:00Z'
labels:
  - agent:worker
  - flake
milestone: m-24
dependencies: []
priority: high
ordinal: 1157000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen once 12-18 in a full suite run on the audio clip view branch (after U11 merged): tests/flow.lua 'a key that takes the Lua heap past its cap...' failed: the message said 'drawing the screen took...' where the message of the key was expected. It passed alone with repeat 5 and in the next full run. Likely from main, not that branch. Find the cause (order of messages when a frame is slow under load, or the clock of the test) and fix it; no retry.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is named with file:line and fixed; the test passes 50 runs in a loaded suite (seed noted)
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
12-18: seen a second time on a branch after the U11 checkpoint (fbd2d26) merged; passes alone 10 of 10. Lead from the builder: the test's single string.rep allocates past the cap, and the heap check can fire first while the screen is drawn ('drawing the screen took the Lua heap past').

Cause (12-18): crates/paw-core/src/admission.rs admit(): after a key stopped at the cap, LuaJIT still held the key's string.rep buffer; one full cycle frees half of it, and the loop released the reserve when the heap went under the cap after cycle 1. The next callback (the frame) had about 9 MiB of room instead of 25 and was stopped. Fix: at least 3 cycles while over the cap, more while a cycle frees >= 1 MiB (max 16).

12-18: merged (9e80bcb; flake ok). Deterministic Rust test a_start_after_a_stop_frees_the_buffer_of_the_call_of_c_that_caused_it; heap assertion in tests/flow.lua; 50 runs with shuffle seed 885 passed. ADR 0152 amended.
<!-- SECTION:NOTES:END -->
