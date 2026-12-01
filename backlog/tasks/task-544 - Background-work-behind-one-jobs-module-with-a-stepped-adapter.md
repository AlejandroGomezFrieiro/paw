---
id: TASK-544
title: Background work behind one jobs module with a stepped adapter
status: Done
assignee: []
created_date: '2026-12-01T11:06:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - architecture
  - flake
milestone: m-21
dependencies: []
priority: high
ordinal: 812000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bakes, stretch previews, plugin loads and renders run on wall time even under --clock manual. A test can only wait for api.settle, and a worker that does not ring makes a stall or a race (19 flake fixes since 2026-11-15; TASK-543 'missed wakes' failed a merge on 2026-12-01). Put all background work of the session behind one jobs module with a small interface: submit a job, and know when it is done. Two adapters: the worker pool in production, and a stepped adapter under --clock manual that runs jobs in order when the test steps the clock or settles. The wall paths of the harness (tests/suite.lua until_, catch_up_on_the_wall, next_block, STALL_MS) shrink to what live tests need. Includes TASK-543. Read the branch task-381-stepped-engine-sleeps and its ADR 0111 (proposed) first: it changes the sleeps of the stepped engine.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each kind of background work of the session (bakes, stretch previews, plugin loads, renders, and any other worker) is submitted through the jobs module; no subsystem spawns its own worker thread for this work
- [ ] #2 Under --clock manual the stepped adapter runs jobs deterministically, so the missed-wake check of TASK-543 cannot race; a deterministic test shows the old race and the fix
- [ ] #3 The wall-time paths of the Lua harness are removed or limited to T.live tests, and the T.live list is shorter or each remaining entry has a reason
- [ ] #4 A proposed ADR records the jobs seam and its two adapters; architecture/06-runtime.md and 08-concepts.md changes are listed for the orchestrator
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
2026-12-01: started (m-21 cleanup, owner: clean coupling before more feature work).

2026-12-01: reported. Jobs seam crates/paw-core/src/jobs.rs; bakes, hash worker, normalize, measures, preview read, tidies, undo-file writer, render moved. Plugin loads not moved (follow-up after ADR 0111). Suite 222/222, paw-core 715/715. ADR 0114 proposed. Review running.

2026-12-01: review: send back. Lost wake in Slot::fill/Handle::wait (done and notify outside the lock); nits: a test name, ADR text block_on.

2026-12-01: fix 8f22497 (one State under one Mutex; test of the order through the lock); nits done. Orchestrator checked the fix: merge. Queued after 548.

On main in merge 85f1a9d13feea (2026-12-01), set Done by tools/board-sync.sh.

On main in merge 85f1a9d13fee.
<!-- SECTION:NOTES:END -->
