---
id: TASK-768
title: Compare a complete terminal session with other DAWs and choose the next fixes
status: To Do
assignee: []
created_date: '2026-12-11T21:29:00Z'
updated_date: '2026-12-13T08:48:00Z'
labels:
  - agent:builder
  - terminal-first
  - bench
milestone: m-25
dependencies:
  - TASK-734
  - TASK-694
  - TASK-701
  - TASK-756
  - TASK-720
  - TASK-687
  - TASK-705
  - TASK-695
  - TASK-743
  - TASK-676
  - TASK-757
  - TASK-758
  - TASK-759
  - TASK-760
  - TASK-761
  - TASK-762
  - TASK-763
  - TASK-764
  - TASK-765
  - TASK-766
  - TASK-767
references:
  - bench/DAWS.md
  - bench/RESULTS.md
priority: medium
ordinal: 950
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Repeat the baseline on the release candidate. Use the same musical result, not the same keystrokes. Keep the release suite and its load checks independent. Do not claim a win on an unmeasured workflow.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 For each loss or missing measurement name a follow up, owner and next check. Rank the next work by musical impact before expanding features.
- [ ] #2 After the other 21 tasks in this milestone are done, run the release checks. Replay a recorded phrase through editing, repeat, undo, recovery, portable save and reopen. Verify timing and sound.
- [ ] #3 Measure paw on the same machine, project content, sample rate and buffer as the owner's comparison in TASK-778: completion time, CPU, GPU, memory, latency and xruns, with versions and raw runs. Mark unsupported comparisons
- [ ] #4 Report the results against the latency and resource budgets with no hidden misses, with the notes of TASK-778 on where users needed help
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
12-13: this is the closing checklist of m-25, not a build ticket; the sessions with people are TASK-778 (owner).
<!-- SECTION:NOTES:END -->
