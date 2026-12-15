---
id: TASK-765
title: Stop idle redraws and bound CPU and GPU cost during playback
status: In Progress
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-15T00:30:00Z'
labels:
  - agent:builder
  - terminal-first
  - performance
milestone: m-25
dependencies:
  - TASK-760
  - TASK-694
references:
  - bench/DAWS.md
  - bench/profile.md
  - crates/paw-tui/src/terminal/writer.rs
priority: medium
ordinal: 850
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Use the measured differences from the same headless engine. Find polling and redundant output in paw and distinguish it from work the terminal does. The limits are proposed performance targets, not current results.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After settling with no state changes, emit no frame bytes and schedule no periodic paint. Hidden views do not request meter updates. A state change wakes the right views.
- [ ] #2 Target under 0.5 percent of one extra CPU core at rest and under 5 percent during playback. Target under 2 percentage points of extra GPU busy time during playback including terminal costs. Report each run and uncertainty. An unavailable counter is not a pass.
- [ ] #3 Keep recording warnings, meters and playhead current. Do not meet the budget by removing feedback. Show no extra xruns and meet the key budgets during playback.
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
