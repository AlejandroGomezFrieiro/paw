---
id: TASK-413
title: >-
  Fast keys: no decode, resample or peaks summary of a large file on the kernel
  thread
status: Done
assignee: []
created_date: '2026-11-29T08:38:00Z'
updated_date: '2026-11-29T18:13:00Z'
labels:
  - agent:builder
  - performance
milestone: m-10
dependencies: []
references:
  - architecture/decisions/0060-a-long-sound-file-is-decoded-on-a-bake-thread.md
priority: high
ordinal: 514000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-10.1 (2026-11-29): some work still runs on the kernel thread and can stall a key on a huge audio file: the resampling in sync/audio.rs get, peaks Summary::new, and the file decode. Principle 7 says a key stays well under 100 ms on a large project. Move this work to the bake/worker threads with a rough preview meanwhile (as stretching does), so that a key never waits for a file.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Adding or opening a 1-hour 96 kHz file in a test keeps each key under the budget (a counter or a step test, no wall clock): the kernel thread does no decode, resample or summary
- [ ] #2 The clip shows and plays its preview until the work is done, then the real sound, with no gap or old version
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
PO 2026-11-29: built, waiting for the merge (in the merge chain now).

Merged on main 2026-11-29 (0a05258d) after the full suite; one guide test fixed at the merge (paw.messages is a module).
<!-- SECTION:NOTES:END -->
