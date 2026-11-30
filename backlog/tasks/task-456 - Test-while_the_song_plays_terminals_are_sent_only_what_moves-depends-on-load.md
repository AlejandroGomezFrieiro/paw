---
id: TASK-456
title: 'Test: while_the_song_plays_terminals_are_sent_only_what_moves depends on load'
status: Done
assignee: []
created_date: '2026-11-29T19:21:00Z'
updated_date: '2026-11-30T14:38:00Z'
labels:
  - bug
  - tests
  - agent:builder
dependencies: []
priority: high
ordinal: 720000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/paw-tui/tests/remote.rs, the test while_the_song_plays_terminals_are_sent_only_what_moves, plays the transport in real time and asserts at most 4 more whole frames while the playhead moves from 1.3 to 2.1. At a load of 26 on 2026-11-29 it failed 2 times in 3 on the same binary (full frames 5 then 11). The tests must not depend on time or load (rust-testing). Make the count independent of the wall clock: a manual clock in the live instance, or a count of whole frames per transport step, not per real interval.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test gives the same result at any load: run it 20 times under a parallel suite with no failure
- [ ] #2 It still fails when each playhead step draws a whole frame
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
2026-11-29: a second load-dependent Rust test, paw-engine threads::only_a_group_with_enough_work_is_shared_between_threads: it failed in a nextest run under load during MX-2 and passed alone 3 times of 3. Fix both in this ticket.

2026-11-30: fails 1 run in 2 on main alone (few whole frames: full 11, live 216). No longer only under load.

2026-11-30: a builder takes it on branch task-456-remote-frames-flake (find the cause first).

2026-11-30 report: cause: the devices view CPU timer drew a whole frame on each terminal once a second while playing; it now asks only when a drawn figure changes. Also a reactor bug: paw.api.wait over the socket failed with RefCell already borrowed. The test steps a manual clock: 20/20 under load. Opus review runs. The engine threads test is its own ticket.

2026-11-30 review: merge (no hard findings). Soft: a test that an open devices window gets a whole frame when its CPU figure changes, and none when it does not (fold into the next devices ticket).

On main in merge 2c706fad99ea (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
