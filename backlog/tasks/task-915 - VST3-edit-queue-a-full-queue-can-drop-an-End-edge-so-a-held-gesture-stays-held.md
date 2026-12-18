---
id: TASK-915
title: >-
  VST3 edit queue: a full queue can drop an End edge, so a held gesture stays
  held
status: Done
assignee: []
created_date: '2026-12-18T15:37:00Z'
updated_date: '2026-12-18T22:34:00Z'
labels:
  - agent:worker
  - plugins
milestone: m-18
dependencies: []
priority: low
ordinal: 1187000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of the host-thread fix: when more than 1024 edits arrive between two main-thread reads, an End(id) can be lost and Taken::held keeps the id; a later plugin edit of that parameter is then marked as a gesture. Clear held when the main thread takes a new read of all values that an overflow caused.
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
