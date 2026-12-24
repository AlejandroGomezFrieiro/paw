---
id: TASK-1029
title: >-
  Small faults at the edge of a subproject: the part of the cursor after zw, and
  S on a block
status: To Do
assignee: []
created_date: '2026-12-24T07:42:00Z'
labels:
  - agent:worker
milestone: m-25
dependencies: []
priority: medium
ordinal: 1301000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen in runs (2026-12-24). (1) zw leaves the cursor on a part inside the subproject, which the song does not show, and the next znn narrows to that part and not to the block. (2) S on a block of a subproject fails with a Lua error: bad argument #1 to min (runtime/lua/paw/defaults/clips.tl), because a block has no fade.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After zw the cursor is on the part of the block, and znn goes in again
- [ ] #2 S on a block splits it, or a message says why not
- [ ] #3 Tests with real keys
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
