---
id: TASK-1031
title: A take in a subproject that two blocks play goes to the block that was heard
status: To Do
assignee: []
created_date: '2026-12-24T11:44:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
ordinal: 1303000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the work on recording in a subproject (2026-12-24). The path of the window wins when a take starts. With one subproject in two blocks, the window on the second and the take all inside the first, the take moves to beat 0 of the second and a message tells it. The rule 'the block that plays at the start wins' is worse in another case: blocks at 16 and 32, window on the second, R at beat 30, a note at 34: the note lands after the end of the first block and a render has no sound there. The builder's proposal solves both: choose at the end of the take, the block of the window if the take reaches it, else the block that played. ADR 0281 decision 9 changes with it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Both cases of the description are a test, and each note sounds in a render where it was played
- [ ] #2 The recovery of a take gives the same place as the stop
- [ ] #3 ADR 0281 tells the rule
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
