---
id: TASK-651
title: The mixer and the devices and graph views in Rust
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-09T04:38:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies:
  - TASK-646
priority: high
ordinal: 919000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D8 of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size M. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Strips and meters are widgets. Mixer golden screens and key tests unchanged.
- [ ] #2 Guard: `j` `l`: 0 `key`, 0 `render`; meters while playing: 0 `render_live`; bench: `j` under 1 M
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
12-07 bundle: absorbs TASK-652 (devices view and graph view in Rust): both are list and grid views that follow the arrange template.

12-09: review MERGE AFTER FIXES (send name chars vs bytes, decline reasons untested, duplicated meter rule, parity with no signal). Fix worker running. AC bench (1 M) not met: 3.4 M; the arrange j is 4.2 M in the same harness, so 1 M was not calibrated. Moved to TASK-731 (m-23). VCA/folder/lane strips in the kernel: TASK-732 (m-18). The merge waits for TASK-729 (api_boundary).

On main in merge a58dd3dad13ac6 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
