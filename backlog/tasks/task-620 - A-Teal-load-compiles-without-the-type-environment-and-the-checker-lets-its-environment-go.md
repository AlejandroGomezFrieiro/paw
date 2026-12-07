---
id: TASK-620
title: >-
  A Teal load compiles without the type environment, and the checker lets its
  environment go
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-07T06:13:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies:
  - TASK-619
priority: high
ordinal: 888000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0125 step 0 (TASK-615). A load of a .tl file parses and generates Lua without type checks; paw.lang.check builds the environment and lets base (about 234 MB live, lang.tl) go after use. Absorbs part of TASK-613. Open owner question (held until TASK-617 decides the language): an extension with type errors then loads with no warning; :checkhealth teal and the suite still report them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The Lua of each shipped .tl file is the same with and without types (a list of the files that differ, explained)
- [ ] #2 The heap after a load and a check returns to under 50 MB over the heap before (a count of KB)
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
On main in merge a15572b2c363d (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
