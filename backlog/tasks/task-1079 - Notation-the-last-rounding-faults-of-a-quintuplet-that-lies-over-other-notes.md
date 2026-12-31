---
id: TASK-1079
title: 'Notation: the last rounding faults of a quintuplet that lies over other notes'
status: To Do
assignee: []
created_date: '2026-12-31T03:37:00Z'
labels:
  - extensions
  - agent:worker
milestone: m-18
dependencies:
  - TASK-1066
priority: low
ordinal: 1351000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the two properties of the work on written and playing time (1 of 14000 and 5 of 6000 random runs). 1: a visual selection that ends in a 16th cell with two notes of a quintuplet takes one note less after a humanize. 2: a paste of a quintuplet over other notes, off the beat, is rounded by 1/40 beat on the page, and the MIDI is right. 3: gzr or gzD of a part puts a quintuplet over other notes with the same rounding.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The two properties run 20000 times with no difference
- [ ] #2 Each of the three cases has a golden page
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
