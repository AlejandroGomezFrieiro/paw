---
id: TASK-855
title: A kernel event when a measurement ends, so callers do not poll
status: To Do
assignee: []
created_date: '2026-12-16T05:08:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: medium
ordinal: 1110000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the onset and tempo measurement: callers of paw.api.measure_* learn the end of a job only through measure_poll on a timer (mixdiag polls every 50 ms; the audio clip view and warp markers would do the same). Emit an event (for example measure.done with the job id) when a job ends, and move mixdiag to it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Lua test: a measurement job emits its event once when it ends, with its id
- [ ] #2 mixdiag uses the event and keeps no timer for measurements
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
