---
id: TASK-922
title: >-
  Mouse input does not reach a yabridge plugin's window on its first open in paw
  (MODO BASS 2): some clicks work, some do not
status: In Progress
assignee: []
created_date: '2026-12-18T20:48:00Z'
updated_date: '2026-12-19T08:19:00Z'
labels:
  - agent:builder
  - plugins
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1194000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner report 2026-12-18 on the owner's desktop (Wayland, XWayland): in MODO BASS 2's window opened from paw, some clicks reach the plugin and some do not, on the first open. Find the cause in paw's editor window host (embedding, the size and position paw reports to the plugin, the XEmbed handshake, focus, scale) and compare with what yabridge expects (yabridge docs: editor_coordinate_hack, editor_force_dnd, editor_xembed). Fix it in paw where the cause is paw.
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
