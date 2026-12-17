---
id: TASK-876
title: 'Flaky: a command to a MIDI thread that panicked sometimes still goes'
status: Done
assignee: []
created_date: '2026-12-17T05:18:00Z'
updated_date: '2026-12-17T06:44:00Z'
labels:
  - agent:worker
  - bug
  - flake
milestone: m-24
dependencies: []
priority: high
ordinal: 1147000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/paw-engine/src/midi_thread.rs test a_command_to_a_thread_that_panicked_is_an_error failed in a flake check on 2026-12-17 (panicked at :267 'a command to a stopped thread went'). The test waits until the channel did closes (the Fake client is dropped while the thread unwinds), then expects a send to fail. But the command receiver of the thread can still be alive at that moment: drop order in the unwinding thread decides it. Fix it in the code, not with a wait or a retry: make the thread drop its command receiver before the client (or give the test a signal that comes after the receiver is gone), so the order is fixed. Run the test some hundreds of times under load before and after.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is named; the fix gives a fixed order, with no sleep, no retry and no time limit
- [x] #2 The test passes some hundreds of runs under load; the report gives the counts before and after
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
Reviewed: the thread closure captured the client and the command receiver separately, and the drop order of captures was not fixed. A Worker struct (commands, then client) fixes it. 3/1000 failures before, 0/1000 after. Test unchanged.

Merged (99d0758).
<!-- SECTION:NOTES:END -->
