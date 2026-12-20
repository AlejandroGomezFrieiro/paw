---
id: TASK-956
title: >-
  Render needs: a render prepares what it needs apart, plays only when each is
  met, and lists what it left out
status: Done
assignee: []
created_date: '2026-12-20T07:44:00Z'
updated_date: '2026-12-20T13:12:00Z'
labels:
  - agent:builder
  - render
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1228000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADRs 0228 and 0229. Design: backlog/docs/designs/silent-renders.md part 5, steps 1 to 5, 7, 11 and 13 (the peaks of each part and soloed in results, the export warns of a silent part, no_sound reads the record; Needs and the preparation apart from the kernel turn, missing=; sounds and stretches as needs; paw.render.provide, the status row, the refusal message; the utau provider in place of the render.before handler; <Esc> asks before it stops an export; paw.formats.Loss in the quickfix list; the mixdiag README unit). Step 10 goes with the plugin-loads bundle. Steps 6, 8, 9 and 12 are the next waves.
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
On main in merge 3480f90e9777e9 (2026-12-20), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
