---
id: TASK-714
title: >-
  A live test of stall warnings counts a live frame that falls in the stall
  under load
status: Done
assignee: []
created_date: '2026-12-08T09:05:00Z'
updated_date: '2026-12-13T11:31:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 982000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-08 in the merge check of the arrange move frames, under load. tests/live_limits.lua 'a key that waits in the kernel past paw.opt.stall_ms is named once, until stall_ms is 0' got 2 warnings, want 1. The second warning named a live frame: 'stall: drawing what moves waited 0.0 s in paw.api.grid_live_kernel and used no processor time'. It passed 5 of 5 alone. The key gS sleeps in the kernel; under load a live frame of the arrange view falls in the same stall and is named too. Note the 0.0 s wait: check whether the stall rule names a step that did not itself wait. Quarantined the same day.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is named: the test's wall-clock condition, or a stall rule that names a step that did not wait
- [ ] #2 The test passes 50 runs shuffled on 4 cores under load; the quarantine line is removed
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
12-08: bundled with TASK-712 (one worker, worktree task-712).

12-08: the 0.0 s warning was a real 20 ms pause of a live frame, and the stall rule is right to name it; the test now counts only the warnings that name the key gS. Under load (4 cores, 8 busy loops) one run of 50 (seed 116) gave no warning for the key at all: its 400 ms sleep was not named (the watchdog thread starved?). Not proved. The test stays in quarantine with that fix line. Next: show whether the watchdog runs late under load, and make the test read the stall from the kernel's own record, not the warning time.

12-13: fix e8ec15b2 (kernel_call reports its own stall at return; watchdog.rs stalled_in_call, report_call_stall); quarantine line removed; 50 shuffled runs under load pass. Cause from reading decide (watchdog.rs ~641), not reproduced. Sent back: the per-call clock cost (thread CPU clock is a syscall) must be cut and measured.

12-13: 76b5557e reads the thread CPU clock once per callback (watch) and once at return only when the call took stall_ms; clock_gettime syscalls 608044 -> 2126 for the same script, 20000-call callback 8 -> 2.6 ms (dev build, strace counts; release bench not run: no perf here, syscalls not seen by instruction counters). Merge check queued.

12-13 review: MERGE after the test fix; orchestrator commit ab69582 makes the short-wait case load-independent (stall 60 s, wall 0) and a failed CPU clock read returns. Soft: no Rust test of the kernel_call wiring (the Lua live test covers it).

12-13: merged (review MERGE after the test fix, merge check all passed).
<!-- SECTION:NOTES:END -->
