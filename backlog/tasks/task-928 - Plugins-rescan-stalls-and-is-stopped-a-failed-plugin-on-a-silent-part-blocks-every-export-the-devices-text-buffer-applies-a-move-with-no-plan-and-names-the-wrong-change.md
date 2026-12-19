---
id: TASK-928
title: >-
  Plugins: rescan stalls and is stopped, a failed plugin on a silent part blocks
  every export, the devices text buffer applies a move with no plan and names
  the wrong change
status: Done
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-19T10:09:00Z'
labels:
  - agent:builder
  - plugins
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1200000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, sessions 16-17. (1) :plugins.rescan froze the screen about 30 s with no progress, then 'stall: … waited 10.0 s in paw.api.plugins_rescan', and the limit stopped it; the second run finished but its result ('7 could not be used') is only in the log. The rescan runs off the main loop with progress, and its result is on screen. (2) An export failed because GxCabinet did not load on a scratch part that was not soloed and plays nothing; a device that cannot load on a part that the export does not hear must not block the export (warn, not fail). (3) In paw://part/<name>/devices, ':11m2' (move a device) and ':4d', then :w applied at once with no plan float and said 'changed band #1066; removed …': it named a band not touched and not the move. Same plan float as paw://parts; the message names each change. (4) 'Ugritone Drums was still busy when the render went on (see the render's settle)': the user does not know what to do; say what it means and what to do, or nothing when it does not change the result. (5) :chain.link in the devices text buffer says 'the cursor is in no rack' on a rack line.
<!-- SECTION:DESCRIPTION:END -->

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
review-2: the master devices buffer also wrote with no plan.

Merged. Left: 928.6 the start shows only 5 notes, the rest go to the log; the plan line for a device that did not load has no Lua test; the rescan Lua test in qf.lua may race (status read after the helper ends).
<!-- SECTION:NOTES:END -->
