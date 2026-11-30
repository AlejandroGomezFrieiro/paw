---
id: TASK-503
title: >-
  Old project folder: a lane in automation/ gives a clear refusal, not a raw
  path error
status: To Do
assignee: []
created_date: '2026-11-30T16:58:00Z'
labels:
  - agent:worker
  - bug
milestone: m-18
dependencies: []
priority: low
ordinal: 771000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Since CV a project lists lanes as lanes/<name>/lane.json. An old project lists automation/volume.json and fails with 'reading .../lanes/automation/volume.json/lane.json'. Give a message that names a folder of an older paw, with one real-path test. No compatibility before release: a refusal is enough.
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
