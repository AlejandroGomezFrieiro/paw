---
id: TASK-444
title: 'Devices view: port views/inspector.lua to Teal'
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-11-29T19:33:00Z'
labels:
  - agent:worker
milestone: m-16
dependencies:
  - TASK-285
priority: low
ordinal: 708000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
views/inspector.lua is still Lua. Port it to Teal after the macro and modulator work (G6) has landed, so the port does not conflict with it. No new contract.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The module is a .tl file with no any, and the Lua file is gone
- [ ] #2 tlcheck and the devices view tests pass unchanged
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
2026-11-29: a worker ports it on branch task-444-inspector-teal.

2026-11-29: the worker reports the port done: inspector.tl with no any; contracts.tl gains HitAction fields key, bar, status and records ParamMark, PowerMark, BandMark (the pattern of ButtonMark and LabelMark). In review.

2026-11-29 review: merge, no hard findings. The logic matches in each restructured place; the contracts.tl records describe props the roles already read, so no new contract. Merge checks run.

On main in merge 9e3b0e3c (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
