---
id: TASK-562
title: 'Seam: the other API areas return typed values'
status: To Do
assignee: []
created_date: '2026-12-01T17:00:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-22
dependencies:
  - TASK-561
priority: medium
ordinal: 830000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0118 after the tracer: move the remaining api/*.rs areas and scene.rs, fs_api.rs, toml_api.rs, tempo_api.rs, measure to typed results and arguments by the tracer's pattern; split into parallel tickets by area at start if large. After the last area, apidoc check refuses a // @return comment in api/, and the hand records that mirror Rust leave types.tl.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No // @return in crates/paw-core/src; apidoc check refuses one
- [ ] #2 types.tl keeps only shapes that only Teal has
- [ ] #3 Full suite, apidoc check, tlcheck, render-gate pass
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
