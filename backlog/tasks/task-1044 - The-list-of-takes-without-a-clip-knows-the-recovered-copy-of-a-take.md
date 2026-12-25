---
id: TASK-1044
title: The list of takes without a clip knows the recovered copy of a take
status: To Do
assignee: []
created_date: '2026-12-25T05:18:00Z'
labels:
  - agent:worker
milestone: m-25
dependencies: []
priority: medium
ordinal: 1316000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Read in the code by a builder (2026-12-25), not run, main too. When paw cannot finish the file of a take, it copies the sound to <name>-recovered.wav and the clip plays the copy. The scan of media/ never offers such a copy when no clip uses it, and it can offer the unfinished original while a clip plays the copy. An import then adds the same sound twice.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A run shows both cases on the old code, or the ticket is closed with the reason
- [ ] #2 A copy that no clip uses is offered, on the part that recorded it
- [ ] #3 The original is not offered while a clip plays its copy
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
