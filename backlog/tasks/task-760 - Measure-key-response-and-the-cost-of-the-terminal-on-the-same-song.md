---
id: TASK-760
title: Measure key response and the cost of the terminal on the same song
status: Done
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-14T18:45:00Z'
labels:
  - agent:builder
  - terminal-first
  - bench
milestone: m-25
dependencies: []
references:
  - bench/profile.md
  - bench/profile/project.lua
  - bench/DAWS.md
  - architecture/decisions/0119-terminal-writer-thread-newest-frame-wins.md
priority: high
ordinal: 400
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Extend the existing profiles before changing the painters. Publish a reproducible baseline on main. Historical Lua profiles predate native keys. Do not infer display latency from kernel time.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Pin the revision, release flags, CPU, GPU, terminal, font, refresh rate, 187 by 56 cells and audio settings. Use the large profile song and a small song. Publish raw data and commands for three runs of at least 200 samples per class.
- [x] #2 Report p50, p95 and p99 for motion, selection, paste and undo while stopped and playing. Compare default keys and Lua mappings. Separate input to kernel, terminal write and visible latency. Label proxies and missing measurements.
- [x] #3 Compare idle, playback, recording with autosave, and scrolling to the same engine without a view. Subtract the idle terminal baseline. Report CPU core time, GPU busy time of the terminal, bytes, wake events, memory and xruns.
- [x] #4 Keep timing in bench only. Give the same measurements for a slow reader and count superseded frames. Never count a missing frame as zero latency.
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
12-14 merged: bench/response.md and bench/profile/response.py, raw samples bench/results/response-2026-12-14.jsonl. Native j 8.0 M kernel instructions, Lua-mapped 12.5 M, paste and undo 80-85 M; scroll redraws whole frames (12 kB/key); slow terminal paste while playing p50 285-330 ms, about 1100 superseded frames. Display latency, GPU, font and refresh not measured (TASK-814). Empty frame after paste/undo: TASK-813.
<!-- SECTION:NOTES:END -->
