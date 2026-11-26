---
id: TASK-403
title: >-
  Window (paused): the playhead's cap and line keep the bar number and lane
  points in view
status: To Do
assignee: []
created_date: '2026-11-26T22:29:00Z'
labels:
  - gui
  - ux
  - agent:worker
milestone: m-13
dependencies: []
priority: low
ordinal: 472000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The terminal does this since the ruler fix (architecture/08-concepts.md, One time axis; paw.draw.playhead_cap). crates/paw-gui/src/roles.rs:503-537 still paints the cap triangle and the playhead line from PlayheadProps (crates/paw-scene/src/props.rs:145, no cap prop), so the window hides the bar number under the cap and a lane point under the line. docs/reference/arrange-view.md says the points stay in view. Waits for the window to be unpaused.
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
