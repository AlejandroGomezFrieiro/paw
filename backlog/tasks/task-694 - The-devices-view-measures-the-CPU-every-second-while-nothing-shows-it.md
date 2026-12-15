---
id: TASK-694
title: The devices view measures the CPU every second while nothing shows it
status: Done
assignee: []
created_date: '2026-12-07T05:57:00Z'
updated_date: '2026-12-15T02:26:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: high
ordinal: 425
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the kernel bars merge: views/devices.tl runs paw.every(1000, measure_cpu) while the view is hidden: one Lua timer a second. Run it only while the view shows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a manual clock count samples across show, hide, two splits and close. No samples while hidden and only one sampler when visible again.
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
12-15 PO: TASK-765 (running) says hidden views do not request meter updates. Start this only after 765 merges, and drop it if 765 already stops the sampler of the devices view.

12-15 done in TASK-765: the devices CPU timer runs only while the song plays and a window shows the view, and measures only the shown parts (test counts samples across show, splits, close, other buffer, show again, stop).
<!-- SECTION:NOTES:END -->
