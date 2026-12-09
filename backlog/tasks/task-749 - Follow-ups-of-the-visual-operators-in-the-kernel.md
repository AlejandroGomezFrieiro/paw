---
id: TASK-749
title: Follow-ups of the visual operators in the kernel
status: To Do
assignee: []
created_date: '2026-12-09T18:44:00Z'
labels:
  - agent:worker
  - m-18
milestone: m-18
dependencies: []
ordinal: 1017000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the report of the visual d and y in the kernel: 1) the cell of a v range comes from Lua at the last turn, so v then l then d goes to Lua when the cursor left the cell of the later end; 2) a burst v j d in one turn loses the net-zero mode.changed.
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
