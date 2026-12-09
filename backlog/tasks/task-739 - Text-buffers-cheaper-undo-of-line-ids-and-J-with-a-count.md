---
id: TASK-739
title: 'Text buffers: cheaper undo of line ids and J with a count'
status: To Do
assignee: []
created_date: '2026-12-09T05:28:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
ordinal: 1007000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The review of the rope found two costs: each edit that changes the line count copies the whole ids Vec, one copy for each undo step (about 120 MB at 500 steps of 10 000 lines); J with a big count, or visual J, is O(n^2). Keep the ids in a shared structure, and join in one pass.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A table test counts the work of 500 edits and of 1000J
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
