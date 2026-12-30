---
id: TASK-1054
title: Marks of a clip move with each edit that cuts, joins or moves the clip
status: To Do
assignee: []
created_date: '2026-12-30T15:10:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1051
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1326000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 2 of the design of professional notation. ADR 0287: a meta key declares its times and the kernel moves them. Generic: the kernel reads no name of an extension. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `S`, `J`, a trim, a stretch, `:m!` and `paw.time.rearrange` keep each mark, also without the extension.
- [ ] #2 A dynamic holds in the right clip of a split.
- [ ] #3 The opera scene, with bars 45 to 62 moved, prints with its keys and dynamics.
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
