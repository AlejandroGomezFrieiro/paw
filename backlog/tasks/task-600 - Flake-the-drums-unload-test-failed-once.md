---
id: TASK-600
title: 'Flake: the drums unload test failed once'
status: To Do
assignee: []
created_date: '2026-12-02T08:31:00Z'
updated_date: '2026-12-02T12:48:00Z'
labels:
  - agent:worker
  - tests
milestone: m-6
dependencies: []
ordinal: 868000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen by the m-23 R3 builder on 2026-12-02: the drums extension unload test failed once in a suite run, then passed alone and in the next run. drums uses no query, grep or derived code (the R3 reviewer checked), so it is older than R3. Find the cause (the extension loader, an order of the suite, a shared registry) and fix it; no retry.
<!-- SECTION:DESCRIPTION:END -->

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
Fixed by TASK-605 (6ed5385f: the unload test loads drums itself; 20/20).
<!-- SECTION:NOTES:END -->
