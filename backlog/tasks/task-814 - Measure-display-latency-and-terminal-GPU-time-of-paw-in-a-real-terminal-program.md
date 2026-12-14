---
id: TASK-814
title: >-
  Measure display latency and terminal GPU time of paw in a real terminal
  program
status: To Do
assignee: []
created_date: '2026-12-14T18:45:00Z'
labels:
  - agent:builder
  - bench
  - terminal-first
milestone: m-18
dependencies: []
priority: low
ordinal: 1069000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the key response bench (12-14). The bench reads a pseudo-terminal, so its visible latency is a proxy and the terminal's GPU time is not measured. A run needs a display and a terminal program (foot, kitty, alacritty) with a frame capture. Tests and agents never use the owner's display: use a private display.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 bench/response.md gives display latency and terminal GPU time for the same keys in at least one terminal program, on a private display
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
