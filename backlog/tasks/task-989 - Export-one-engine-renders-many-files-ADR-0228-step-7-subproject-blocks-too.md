---
id: TASK-989
title: 'Export: one engine renders many files (ADR 0228 step 7), subproject blocks too'
status: To Do
assignee: []
created_date: '2026-12-21T23:03:00Z'
labels:
  - agent:builder
  - render
milestone: m-18
dependencies: []
priority: medium
ordinal: 1261000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rest of criterion 5 of TASK-973. Each file of a batch, and each subproject block of an export, makes an engine of its own. The kernel has no batch yet. The engine cannot put a device back to its first state between two files, so a shared engine could make renders that do not repeat (criterion 1 of TASK-973). Decide that first, with a proposed ADR.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Subproject blocks of an export render through the batch, not one at a time in the foreground
- [ ] #2 Two exports with no edit between them give the same files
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
