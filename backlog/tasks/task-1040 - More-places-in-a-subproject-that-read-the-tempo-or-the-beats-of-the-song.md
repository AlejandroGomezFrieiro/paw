---
id: TASK-1040
title: More places in a subproject that read the tempo or the beats of the song
status: To Do
assignee: []
created_date: '2026-12-25T03:26:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
ordinal: 1312000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Read in the code by a builder (2026-12-25), not run; show each one first. (1) The audio clip tools read the tempo map of the song. (2) A block that moves over a tempo change of the song does not fit its length. (3) Harmony keys, the tempos of a MIDI export and the punch range from the piano roll. (4) The preview of the region picker.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A table shows each case on the old code, and which are real
- [ ] #2 Each real case uses the rule of ADR 0281 and has a test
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
