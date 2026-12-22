---
id: TASK-990
title: >-
  The guides of REAPER and DAWproject tell of the quickfix list, not of a page
  of losses
status: Done
assignee: []
created_date: '2026-12-21T23:34:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - bug
  - agent:worker
  - docs
milestone: m-24
dependencies: []
priority: high
ordinal: 1262000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Main fails tests/guides_render.lua in two guides (lines 126 and 164): move a song between paw and REAPER, and between paw and other DAWs. Since ADR 0229 the writers put their losses in the quickfix list, and the test looks for the old page. docs/how-to/move-a-song-to-another-daw.md (lines 22, 33) and docs/how-to/open-a-reaper-project.md (lines 18, 32) tell of the page too. Found by TASK-978.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tests/guides_render.lua passes, and its steps are the steps of the two pages
- [ ] #2 The two pages tell what the user sees now
- [ ] #3 The full Lua suite ran on the branch, and each other failure is named with its cause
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
2026-12-22: on main with waves 6 and 7 (merge checks, the Nix check and the sampler plugin tests passed).
<!-- SECTION:NOTES:END -->
