---
id: TASK-1005
title: 'Tutor lesson 4 (piano roll): step 14 counts as done before its last key'
status: To Do
assignee: []
created_date: '2026-12-22T10:27:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: medium
ordinal: 1277000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the checks of wave 6, release tier: extensions/tutor/tests.lua:132 got 15 and wanted 14. A step of a lesson ends one key early, so the learner is told to go on before the key of the step is typed. Find if the step's check or the test is wrong.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Step 14 is done only after its last key, with a test in the normal suite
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
