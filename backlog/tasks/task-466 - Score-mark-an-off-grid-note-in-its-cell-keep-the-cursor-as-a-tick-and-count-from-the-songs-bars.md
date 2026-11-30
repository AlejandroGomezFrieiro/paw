---
id: TASK-466
title: >-
  Score: mark an off-grid note in its cell, keep the cursor as a tick, and count
  & from the song's bars
status: To Do
assignee: []
created_date: '2026-11-30T06:37:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-11
dependencies: []
ordinal: 730000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-329 (TM3). The score draws notes quantized by the engraver, so an off-grid note has no mark; ADR 0036 wants the mark of a cell view. view.beat stays in clip beats (rounded to a tick by view:set). & counts bars from the clip start, while ib and ab use the song's bars. Do this in the Rust port of notation.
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
