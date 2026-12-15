---
id: TASK-404
title: Remake the arrange GIFs after the ruler work
status: Done
assignee: []
created_date: '2026-11-26T22:29:00Z'
updated_date: '2026-12-15T17:38:00Z'
labels:
  - docs
  - gifs
  - agent:worker
milestone: m-9
dependencies: []
priority: low
ordinal: 702000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The paw-gifs skill asks to remake the GIFs of the arrange view when the ruler changes (tui-tour, tui-arrange, tui-narrow, tui-takes). The playhead now keeps the ruler's labels and lane points in view. No current scene puts the playhead on a label, so no frame is wrong; remake them so the scenes show the current ruler, and consider a scene with the playhead on a bar number.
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
Merged into 836 (owner 2026-12-15: all GIFs made again).
<!-- SECTION:NOTES:END -->
