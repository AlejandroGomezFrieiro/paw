---
id: TASK-653
title: Text buffers, the command line and the Ex grammar in Rust; handlers stay
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-09T03:14:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-636
priority: high
ordinal: 921000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D10 of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size L. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A rope with text motions and edits; the command line is a Rust reader; range, count, bang, register, arguments and names in Rust. Ex, cmdline and textbuf tests unchanged.
- [ ] #2 Guard: `:quantize 1/4`: 0 `key` calls until Enter, then 1 handler call; `w` in a text buffer: 1 `key` call before D2a, 0 after; bench: `:help` rows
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
12-09: merged the Ex grammar and the command line reader in Rust (guard: :quantize 1/4 gives 0 Lua calls until Enter, then 1 handler call), with the review fixes. The text buffers on a rope are TASK-735.
<!-- SECTION:NOTES:END -->
