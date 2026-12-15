---
id: TASK-791
title: >-
  The exit bounds its wait for a safety copy in flight, and the panic copy turns
  the generations
status: In Progress
assignee: []
created_date: '2026-12-13T18:09:00Z'
updated_date: '2026-12-15T07:51:00Z'
labels:
  - agent:worker
  - safety
milestone: m-25
dependencies: []
priority: medium
ordinal: 1046000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the safety copy generations (12-13). At the end of a session paw waits for the copy in flight with no bound; a hung disk hangs the exit (the old synchronous write also did). Bound the wait and give a clear message that names the copy left behind. The panic-hook copy and doctor still use project_backup, which writes no generations.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test with a writer that never ends: the exit ends after the bound and says which copy may be missing
- [ ] #2 The panic copy keeps the generations of the session (a test)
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
12-15: moved to m-25 as a stability fix (an exit that can hang).
<!-- SECTION:NOTES:END -->
