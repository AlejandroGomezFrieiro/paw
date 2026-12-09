---
id: TASK-735
title: Text buffers on a rope in the kernel
status: Done
assignee: []
created_date: '2026-12-09T02:13:00Z'
updated_date: '2026-12-09T09:03:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-653
ordinal: 1003000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rest of D10 (ADR 0127), after the Ex grammar and the command line reader of TASK-653. The text of a text buffer is a rope in the kernel (plan: the crate ropey), with its motions and edits in Rust; runtime/lua/paw/textbuf.tl (about 3400 lines) keeps only what Lua must describe. The plan is at the end of the TASK-653 report. The :help bench rows (':help CR' of bench/profile/drive.py) are measured before and after.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 w, b, e, j, k and the edit keys in a text buffer: 0 key calls (kernel call count, real keys)
- [ ] #2 The textbuf tests stay unchanged and green
- [ ] #3 Bench: the :help rows before and after, with the spread
- [ ] #4 Each motion and edit has a Rust table test at the edges (empty buffer, end of line, wide chars)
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
On main in merge df87a6d004649b (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
