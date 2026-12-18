---
id: TASK-877
title: 'Interop: the curve of a fade goes to REAPER and comes back'
status: To Do
assignee: []
created_date: '2026-12-17T09:06:00Z'
labels:
  - agent:worker
  - interop
milestone: m-18
dependencies: []
ordinal: 1148000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A fade has a curve (ADR 0207). The RPP export always writes fade shape 1 (extensions/interop/lua/interop/rpp/export.tl, the fade lines), and the import reads no shape. Map paw's curve to the nearest REAPER fade shape and its curve value, and back. DAWproject has no field for the shape: keep it in paw's meta or write it as a straight fade and say so in the README.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A project with curved fades goes to RPP and back with the same curves (or the nearest shape), in a test
- [ ] #2 The interop README tells what travels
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
