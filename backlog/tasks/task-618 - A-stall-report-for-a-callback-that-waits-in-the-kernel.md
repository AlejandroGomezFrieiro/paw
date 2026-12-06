---
id: TASK-618
title: A stall report for a callback that waits in the kernel
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-06T09:42:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: medium
ordinal: 886000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0123/0124 (TASK-615). paw.opt.stall_ms (10 s, owner 12-02): when a callback waits that long without using processor time, one log line (the callback, the kernel function it waits in, the wall time) and one warning on the message line. A lint rule: limit.tl wraps no paw.api function.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A Rust unit test of the watchdog decision (fire, report, nap) with times that the test gives
- [ ] #2 The lint rule fails on a wrapped paw.api function
- [ ] #3 docs/reference/options.md names stall_ms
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
12-02: agent stopped by the owner's request (only TASK-617 runs). Uncommitted partial work stays in its worktree; the next agent reads it or starts fresh.

On main in merge f5f5891c70d1b (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
