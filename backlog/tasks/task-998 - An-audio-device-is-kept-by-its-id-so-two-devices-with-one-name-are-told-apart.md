---
id: TASK-998
title: An audio device is kept by its id, so two devices with one name are told apart
status: To Do
assignee: []
created_date: '2026-12-22T02:15:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: medium
ordinal: 1270000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the second review of TASK-978, on main too: :audio.input twin.a opened twin.b. session/engine.rs keeps the name of the chosen device, not its id, also in audio.json. Two equal USB interfaces are the real case.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With two inputs of one name, :audio.input opens the one that was chosen, also after a restart
- [ ] #2 The picker shows what tells them apart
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
