---
id: TASK-992
title: 'sampler: a missing sample is a failed device, and a changed file is read again'
status: Done
assignee: []
created_date: '2026-12-22T00:01:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - bug
  - agent:builder
  - sampler
milestone: m-25
dependencies: []
priority: high
ordinal: 1264000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, items 5 and 16. TASK-968 says that a missing sample fails the device at open. It does not: engine.rs:69 of extensions/sampler/native adds a warning, and the load is a success. The export then has no word of it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A project whose instrument lacks a sample file says so at open, with the count and the first path, and an export that needs the part stops unless missing=skip
- [ ] #2 A file of the instrument that changed on disk is read again, or paw says that it changed and which command reads it
- [ ] #3 A value that paw clamps (volume=14) gives a line with its file and line number
- [ ] #4 After :sampler.load of another file, \a offers the articulations of the new file
- [ ] #5 No message of a developer shows at the start (sampler.loaded matches no event)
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
