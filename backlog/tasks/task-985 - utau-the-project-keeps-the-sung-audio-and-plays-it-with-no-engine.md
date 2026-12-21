---
id: TASK-985
title: 'utau: the project keeps the sung audio, and plays it with no engine'
status: To Do
assignee: []
created_date: '2026-12-21T22:07:00Z'
updated_date: '2026-12-21T22:40:00Z'
labels:
  - agent:builder
  - utau
milestone: m-28
dependencies:
  - TASK-984
  - TASK-981
priority: high
ordinal: 1257000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 3. Build the design of TASK-984 after the owner accepts it. The PO splits it into the build steps of the design.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A saved project opens and plays its vocals with no engine, and starts no engine until an edit or a command needs it
- [ ] #2 After a reopen, only phrases whose content changed are asked for
- [ ] #3 A stale or absent phrase is named, in the roll, in :copen and in an export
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
From the design, read in the code and not run: :utau.unison is not heard until gR, because the hash of the engine does not have it. Step A3 fixes it.
<!-- SECTION:NOTES:END -->
