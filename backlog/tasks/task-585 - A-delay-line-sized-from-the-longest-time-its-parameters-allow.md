---
id: TASK-585
title: A delay line sized from the longest time its parameters allow
status: To Do
assignee: []
created_date: '2026-12-02T06:34:00Z'
labels:
  - agent:builder
  - perf
milestone: m-18
dependencies: []
ordinal: 853000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A delay line takes 2 MB (two lines of 1 MB) whatever its time. Since the undo memory work of 2026-12-02 the pages come from a mapping of their own and become resident only when written, but a delay that hears sound writes its whole line in about 5.5 s and holds 2 MB, and the audio thread takes a page fault for each new page meanwhile (about 47 a second a line). Size the line from the longest delay time that its parameters allow now, and make a longer line off the audio thread when the range grows.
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
