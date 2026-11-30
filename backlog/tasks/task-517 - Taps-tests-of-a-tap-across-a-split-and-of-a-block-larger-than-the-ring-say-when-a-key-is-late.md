---
id: TASK-517
title: >-
  Taps: tests of a tap across a split and of a block larger than the ring; say
  when a key is late
status: To Do
assignee: []
created_date: '2026-11-30T21:02:00Z'
labels:
  - agent:worker
  - follow-up
  - tests
milestone: m-18
dependencies: []
priority: low
ordinal: 785000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-446 review. Add engine tests: a tap across a split with branch latencies that differ, a tap of a split node, a ring count change across a plan swap, a block larger than the ring. Say in routing.md (or the doc comment of hold_taps) that a key from a branch with more latency than the listener's arrives late (behind saturates at 0). Reword 'arrives 64 frames late' as 'the key is held back 64 frames, so it meets the signal'. The ring does not advance while the listener has no key buffer: clear it when the key buffer returns.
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
