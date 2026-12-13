---
id: TASK-758
title: Keep recorded parts in time when the disk falls behind
status: Done
assignee: []
created_date: '2026-12-11T21:27:00Z'
updated_date: '2026-12-13T10:46:00Z'
labels:
  - agent:builder
  - terminal-first
  - safety
milestone: m-25
dependencies: []
references:
  - crates/paw-engine/src/engine/mod.rs
  - crates/paw-engine/src/record.rs
  - crates/paw-core/src/session/recording.rs
priority: high
ordinal: 200
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Capture advances the clock when a ring is full but the writer gets only samples. Carry the position of each gap to the writer. Keep all allocation, locks and waits off the audio thread.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Force one of two inputs to overflow between impulses. Insert silence for exactly the missing frames. Both later impulses land on the same sample.
- [ ] #2 Cover first, last and consecutive missing blocks, stereo, loop and punch boundaries. A full queue of gap data must not silently shift samples.
- [ ] #3 Warn during recording and mark the lost ranges on each affected clip after stop and reopen. K gives the range and part without relying on color.
- [ ] #4 Run the no allocation check and verify an unaffected take against the original signal.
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
12-13: merged at 8b846e7ce7bd4b (review MERGE, merge check all passed, ADR 0167 accepted).
<!-- SECTION:NOTES:END -->
