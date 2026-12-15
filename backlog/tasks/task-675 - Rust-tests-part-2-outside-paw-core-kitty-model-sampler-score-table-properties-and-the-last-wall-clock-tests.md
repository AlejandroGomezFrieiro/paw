---
id: TASK-675
title: >-
  Rust tests part 2 outside paw-core: kitty model, sampler score table,
  properties and the last wall-clock tests
status: In Progress
assignee: []
created_date: '2026-12-06T17:08:00Z'
updated_date: '2026-12-15T05:53:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies:
  - TASK-667
priority: medium
ordinal: 943000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-667: R4 kitty model terminal (paw-tui graphics.rs, paw-raster kitty.rs); R5 sampler score table and parser golden, and golden.rs writes to CARGO_TARGET_TMPDIR; paw-types and paw-scene properties; paw-raster vector golden; tables for paw-mcp music, chain-lsp and harness; one shared wait helper in paw-test-support; the safety.rs kill test on the manual clock and step audio. Rules: TEST-LESSONS.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Lines of test code in these crates fall by at least 15 % with no rule left unguarded
- [ ] #2 No test waits on the wall clock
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
