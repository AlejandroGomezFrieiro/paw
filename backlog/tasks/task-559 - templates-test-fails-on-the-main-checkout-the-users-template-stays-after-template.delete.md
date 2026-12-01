---
id: TASK-559
title: >-
  templates test fails on the main checkout: the user's template stays after
  :template.delete
status: Done
assignee: []
created_date: '2026-12-01T16:16:00Z'
updated_date: '2026-12-01T16:27:00Z'
labels:
  - agent:worker
  - tests
  - bug
milestone: m-21
dependencies: []
priority: high
ordinal: 827000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/templates.lua:245 ':template lists each layer, layer=project saves into the song, :template.delete removes one' fails every run in the main checkout (the user's is deleted: got 1, want 0) and passes in the merge worktree at the same commit f912d63 with the same paw.stamp. Find the cause (checkout state, the scratch folders, the order of tests, a real bug), fix it, and say whether other tests share it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is named with evidence
- [ ] #2 The test passes in any checkout; the fix is a test or code change, not a cleanup by hand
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
On main in merge dd2d4abd8a85b (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
