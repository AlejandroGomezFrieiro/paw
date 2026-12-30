---
id: TASK-1071
title: 'Notation: repeats and jumps are written out as linked passes'
status: To Do
assignee: []
created_date: '2026-12-30T20:31:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1054
  - TASK-1055
priority: medium
ordinal: 1343000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second half of bundle 8 of the design of professional notation (design part 4). :score.unfold writes the passes of a repeat or a jump as linked clips, and :score.fold folds them. The owner must accept ADR 0289 first. A command does all of its work or none. Gate: terminal and keys first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 D.S. al Coda is written out, plays, is edited in one pass and shows the edit in the other, and one u takes it back
- [ ] #2 The written out project plays without the extension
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
