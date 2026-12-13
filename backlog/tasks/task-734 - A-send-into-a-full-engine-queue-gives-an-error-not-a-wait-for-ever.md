---
id: TASK-734
title: A send into a full engine queue gives an error, not a wait for ever
status: Done
assignee: []
created_date: '2026-12-09T00:51:00Z'
updated_date: '2026-12-13T11:07:00Z'
labels:
  - agent:builder
  - terminal-first
milestone: m-25
dependencies: []
priority: high
ordinal: 350
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-729. The engine message queue holds 16384 messages (MSG_CAPACITY, crates/paw-engine/src/engine/mod.rs). When it is full, Handle::send (crates/paw-engine/src/engine/handle.rs) sleeps 1 ms in a loop for ever. On the stepped backend no block plays unless a test asks, so a test that sends many messages hangs until the 300 s guard, which then reports 'the Lua heap is full', a wrong message. tests/api_boundary.lua now plays a block after each function, but the design fault stays. Decide the behavior of a full queue for each backend: on the stepped backend, an error that names the cause ('the engine queue is full: play a block'); on a real backend, a bounded wait, then an error with a message to the user, never a silent hang of the UI thread. Check the audio-thread rules (no lock, no allocation, no wait on the audio side).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A Rust test fills the queue of the stepped engine: the next send gives the error, with no wait
- [ ] #2 On a real backend, a full queue never hangs the UI thread for ever: a bounded wait, then a clear error (Rust test with a fake clock)
- [ ] #3 tests/api_boundary.lua with the block line removed passes fast: the messages over the queue wait in the outbox, not a 300 s timeout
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
12-13: built on task-734-engine-queue-full (7afd41d5e8): outbox on EngineHandle, Patience NoWait/Bounded(1 s), flush each turn, one warning per stall; ADR 0165 pending. AC #3 changed: a fast failure would drop a message and let the engine and the mirror differ. In review.

12-13: merged (review MERGE, merge check all passed, ADR 0165 accepted). Follow-up TASK-780.
<!-- SECTION:NOTES:END -->
