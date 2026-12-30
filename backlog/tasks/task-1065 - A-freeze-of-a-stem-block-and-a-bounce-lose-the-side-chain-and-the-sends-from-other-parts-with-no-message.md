---
id: TASK-1065
title: >-
  A freeze of a stem block and a bounce lose the side-chain and the sends from
  other parts, with no message
status: To Do
assignee: []
created_date: '2026-12-30T16:27:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - bug
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1337000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of TASK-1038 (2026-12-30), also on main. A kick ducks a bass. A :bounce of the bass, in the song or in a subproject, renders it without the duck (peak 0.301 to 0.421), and says nothing. A :freeze of a stem block of a subproject loses the side-chains and the sends between its parts (0.454 to 0.239 with a reverb send), and says frozen. The user gets a wrong sound without a word.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A bounce and a freeze of a stem block sound as before, or paw refuses with the reason and with what to do
- [ ] #2 One rule for a freeze of a part, a freeze of a block and a bounce (freeze/whole.rs has the rule of TASK-1038)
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
Test gap from the review of the tempo work (2026-12-30): no test proves that paw tells a rest of a freeze one time over two changes. Add that test. Also from the freeze work: a change of only the meter does not make a freeze rest (a limit on the user page).
<!-- SECTION:NOTES:END -->
