---
id: TASK-415
title: >-
  Devices view: the rest of G3 and section 5 (cin with links, \i, inspector
  below 24 rows, G3 review items)
status: Done
assignee: []
created_date: '2026-11-29T09:02:00Z'
updated_date: '2026-11-29T18:36:00Z'
labels:
  - agent:builder
milestone: m-16
dependencies: []
references:
  - >-
    architecture/decisions/0066-the-inspector-floats-below-24-rows-and-pin-is-of-the-part.md
priority: medium
ordinal: 594000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from TASK-283 (2026-11-29). cin that keeps the macro links; \i; the inspector closes below 24 rows (design rule); the G3 review items: + - on a device node (key rule), the devices header CPU figure sampled per draw (move to a timer or the kernel), rows() and node() write state during render, the inspector reads the module graph and not a window seat (two pinned devices windows), decide what \p pins. Design: backlog/docs/designs/devices-graph.md sections 5, 5.6, 9.8.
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
PO 2026-11-29: built, waiting for the merge (behind the merge chain).

Merged on main in ea2e4f25 (2026-11-29).
<!-- SECTION:NOTES:END -->
