---
id: TASK-1043
title: A project with a very long part name saves
status: To Do
assignee: []
created_date: '2026-12-25T05:18:00Z'
labels:
  - agent:worker
milestone: m-25
dependencies: []
priority: medium
ordinal: 1315000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen by a builder (2026-12-25), main too: a part with a name of about 250 bytes or more (300 x) makes the save of the project fail, because the folder of the part gets a name that the file system refuses. Accents and other scripts use more bytes for each letter, so fewer letters are enough. The work on the names of takes has a rule that cuts a name at 200 bytes (session/recording/names.rs): use one rule.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test on the old code shows the failed save and what the user sees
- [ ] #2 The project saves and opens with the full name of the part, also with two parts whose cut names are equal
- [ ] #3 Names of folders of usual projects do not change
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
