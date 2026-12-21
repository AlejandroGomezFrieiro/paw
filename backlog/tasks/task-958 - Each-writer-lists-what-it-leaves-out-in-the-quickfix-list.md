---
id: TASK-958
title: Each writer lists what it leaves out in the quickfix list
status: Done
assignee: []
created_date: '2026-12-20T11:29:00Z'
updated_date: '2026-12-21T03:28:00Z'
labels:
  - agent:builder
  - render
  - interop
milestone: m-25
dependencies: []
priority: high
ordinal: 1230000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 11 of backlog/docs/designs/silent-renders.md (ADR 0229), not done in the render-needs bundle: paw.formats.Loss (error, warning, info) for every writer, the quickfix list of losses sorted with addresses, the MIDI writer and :export of sound on it. Today the RPP list of what was not carried over is a pager that the next key closes ([B7] symphonic review). Then step 12 (VST3 plugins made in paw in the RPP, subprojects as audio) builds on it.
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
Built in TASK-969 (wave 3; moved from 965 when the symphonic review came).

Merged inside TASK-969: commit a6c36a98899371 (Each writer lists what it leaves out in the quickfix list) and the merge of TASK-969 on main. Writers give paw.formats.Loss records, the quickfix list keeps them, step 12 (VST3 in the RPP) is in the same merge. Set Done by the product owner pass.
<!-- SECTION:NOTES:END -->
