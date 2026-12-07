---
id: TASK-678
title: The jump list of each seat and view in Rust
status: Done
assignee: []
created_date: '2026-12-06T21:36:00Z'
updated_date: '2026-12-07T08:53:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-638
  - TASK-640
priority: high
ordinal: 946000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D1a/D1c follow-up (ADR 0127, ADR 0131). The places of <C-o>/<C-i> (push_jump, jump, '', shada_project in runtime/lua/paw/keymap/marks.tl) move to ViewStates in the kernel, per seat. A place is a value that each view defines; it keeps the scope as levels (paw.scope.same compares levels).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The jump list of each seat is in ViewStates; paw.keymap jump functions are a facade; shada reads and writes it
- [ ] #2 Guard (T.input, kernel_calls): G then <C-o> gives 0 key calls and the cursor back at the old place; a second seat has its own list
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
12-07: built (19d01db); report in; under review.

12-07: round 2 done (ec534c4): kernel hand-off into a scope tested with T.input, the seat test can fail, damaged shada places dropped. Ready to merge.

On main in merge ba9bc0b701dbc (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
