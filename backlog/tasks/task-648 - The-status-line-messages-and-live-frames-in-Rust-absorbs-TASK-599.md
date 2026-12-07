---
id: TASK-648
title: The status line, messages and live frames in Rust (absorbs TASK-599)
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-07T06:13:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-644
priority: high
ordinal: 916000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D5 of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size M. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `paw.status.component` (bound value, or Lua function with a policy: events, interval, never while playing). The message row and `:messages` in Rust, so Rust actions give feedback. Ticker in Rust.
- [ ] #2 Guard: 30 frames on the step clock while playing: 0 `render_live`, 0 ticker `timer`; bench: a frame under 0.3 M on both threads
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
From TASK-644: the status row and the command row still give 2 render_view calls in each whole frame; tests/frames.lua subtracts them. When D5 lands, tighten the guard to render_view == 1.

Left over from TASK-599, which this ticket absorbs and which is archived: (1) a test that checks live_changed, the flag that decides if the kernel sends a frame; (2) bench/profile/live.lua uses syscall 298, which exists on x86_64 only; (3) confirm the kernel-thread share while playing is 3 % or less with compare.py on a quiet machine (ADR 0120 guard). The status line cost and the real_ms calls of a frame are covered by the criteria above.

On main in merge b2eeea521be16 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
