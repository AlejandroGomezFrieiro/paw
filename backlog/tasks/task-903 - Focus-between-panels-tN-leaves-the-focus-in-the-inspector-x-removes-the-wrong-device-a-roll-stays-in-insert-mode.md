---
id: TASK-903
title: >-
  Focus between panels: :tN leaves the focus in the inspector, x removes the
  wrong device, a roll stays in insert mode
status: Done
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-22T07:24:00Z'
labels:
  - agent:builder
  - ux
  - feedback
milestone: m-25
dependencies: []
priority: medium
ordinal: 1175000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). :t8 moved the arrange cursor but the focus stayed in the inspector, so i, Enter, J made automation points. x in the inspector removed the first device, not the one meant. A roll left in insert mode took typed text as notes. A jump command moves the focus to the view it moves; the focused panel is plain on screen.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test with real keys: :t8 then i acts on the arrange view; x in the inspector removes the device under the cursor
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
Partly merged 2026-12-18; the rest was not reproduced (see the bundle report). The second evaluation decides.

Bundle H fixed the focus part (ADR 0225); the roll left in insert mode stays open.

2026-12-22: fixed. tests/device_panel.lua 'in the inspector x removes the device whose heading the cursor is on'; :t8 then i acts on the arrange view (replayed with real keys). The test of that half is in TASK-996. A roll left in insert mode is there too.
<!-- SECTION:NOTES:END -->
