---
id: TASK-1076
title: 'Teal: a syntax error in a file names that file and its line'
status: To Do
assignee: []
created_date: '2026-12-30T23:40:00Z'
labels:
  - core
  - agent:worker
milestone: m-18
dependencies: []
priority: medium
ordinal: 1348000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the work on the style of a score: a syntax error in a Teal module shows as a failure of math.tointeger on another file, and it hides the real error.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A syntax error in a .tl module of an extension or of the runtime gives one message with the file, the line and the text of the error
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
