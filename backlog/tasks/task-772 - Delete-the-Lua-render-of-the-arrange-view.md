---
id: TASK-772
title: Delete the Lua render of the arrange view
status: To Do
assignee: []
created_date: '2026-12-12T16:36:00Z'
labels:
  - agent:worker
milestone: m-13
dependencies:
  - TASK-769
  - TASK-770
  - TASK-771
references:
  - architecture/decisions/0163-arrange-scene-before-lua-render-goes.md
priority: medium
ordinal: 1027000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0163: view:render of arrange.tl and its helpers, the drawing of clip_looks.tl, the Lua marks copy (index_marks, draw_mark, clip_marks, time_marks, heads.part_marks) and the heads parity test go in one change. Moved here from TASK-702 (owner 12-12).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No Lua path draws arrange rows; the goldens of the kernel and the full suite pass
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
