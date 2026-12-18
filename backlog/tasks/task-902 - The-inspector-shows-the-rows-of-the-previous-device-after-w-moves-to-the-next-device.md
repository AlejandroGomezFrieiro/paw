---
id: TASK-902
title: >-
  The inspector shows the rows of the previous device after w moves to the next
  device
status: Done
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:worker
  - devices
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1174000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). <Space>dd on a part with Surge then a compressor; w to the compressor: the title says Compressor but the rows are Surge's. The same on the master (compressor then limiter). Wrong rows mean wrong edits.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test with real keys: w from a plugin to a built-in device shows the rows of the built-in device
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
On main in merge d5e4409121ca7b (2026-12-18), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
