---
id: TASK-534
title: >-
  Clip jobs: reverse and edits.clear probes leave the kernel thread, and a clip
  job shows progress
status: To Do
assignee: []
created_date: '2026-12-01T06:20:00Z'
labels:
  - agent:worker
  - follow-up
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 802000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-449 (ADR 0103). Normalize, glue, edited_sound and measure run as clip jobs off the kernel thread. Two things are left. 1. The length probes of clip.reverse and edits.clear still run on the kernel thread. 2. A clip job shows no progress, while a bake shows it in the status line.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 clip.reverse and edits.clear read their length in a clip job, with a race test like the one of normalize and glue
- [ ] #2 A running clip job shows its progress in the status line, as a bake does, with a test with real keys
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
