---
id: TASK-771
title: >-
  Extension looks of the arrange view draw through surfaces that the kernel
  keeps
status: To Do
assignee: []
created_date: '2026-12-12T16:35:00Z'
labels:
  - agent:builder
milestone: m-13
dependencies: []
references:
  - architecture/decisions/0163-arrange-scene-before-lua-render-goes.md
priority: medium
ordinal: 1026000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0163 condition 3 (ADR 0154, 0158): clip kinds, modifiers and layers of extensions draw through kernel-kept surfaces, and the painter stops declining core cases (stretching, recording, derived lanes, lane target, a fold across a take, bare names, the two Lua-side declines). 40 decline frames in the full suite on 12-12.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each decline in the list is a golden case of the kernel, and the full suite counts 0 Lua arrange frames outside scenes and snapshots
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
