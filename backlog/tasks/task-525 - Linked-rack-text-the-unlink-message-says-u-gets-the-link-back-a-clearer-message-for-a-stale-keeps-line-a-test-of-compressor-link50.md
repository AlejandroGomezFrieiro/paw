---
id: TASK-525
title: >-
  Linked rack text: the unlink message says u gets the link back; a clearer
  message for a stale keeps line; a test of compressor link=50
status: To Do
assignee: []
created_date: '2026-11-30T22:13:00Z'
labels:
  - agent:worker
  - follow-up
  - ux
milestone: m-18
dependencies: []
priority: low
ordinal: 793000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-458 review. (1) racks.rs ~190 'unlinked rack #9 from Glue' adds that u gets the link back (docs and the test string too). (2) A text printed before the definition changed names a line that is gone: say to print the text again, not only to remove keeps. (3) One example test and one corpus entry for compressor link=50 (a parameter named link) and a branch named keeps.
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
