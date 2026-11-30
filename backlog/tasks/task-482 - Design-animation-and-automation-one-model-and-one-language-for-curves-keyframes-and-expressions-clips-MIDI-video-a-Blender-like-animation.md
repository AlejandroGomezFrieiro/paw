---
id: TASK-482
title: >-
  Design: animation and automation, one model and one language for curves,
  keyframes and expressions (clips, MIDI, video, a Blender-like animation)
status: Done
assignee: []
created_date: '2026-11-30T15:29:00Z'
updated_date: '2026-11-30T15:42:00Z'
labels:
  - design
  - agent:builder
milestone: m-19
dependencies: []
priority: high
ordinal: 750000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner, 2026-11-30: a generic, well designed model and language for automation of clips (volume) and MIDI (velocity, CC), Blender-like animation fully compatible with paw, and the video editor; automation that is parametric with respect to other animations, keyframes and inputs. Design note: backlog/docs/designs/animation-and-automation.md. Design: backlog/docs/designs/curve-editor.md (approved 2026-11-30).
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
2026-11-30: the owner approved the design for now, with the five recommendations; refine as needed. Built in milestone m-20 (AN0 to AN9). AN0 designs the user experience first.
<!-- SECTION:NOTES:END -->
