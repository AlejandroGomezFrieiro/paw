---
id: TASK-568
title: 'Design: a narrow Controller trait with capability traits'
status: To Do
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-13T13:30:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-18
dependencies: []
priority: low
ordinal: 836000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 6 of the review: Controller (paw-engine/src/device.rs:251, 26 methods, 22 default, 10 impls) into a small core plus capability traits (parameters, presets, state, editor) reached by accessors that return Option. Check Device (38 impls, 4 define nothing), Face (all default), Bake (4 of 7 define nothing). Delete traits with no impl: Change, Settable (session/document/values.rs:93-100), Named (api/mod.rs:434). Propose an ADR first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ADR proposed; each implementor states only what it has
- [ ] #2 nextest of paw-engine, paw-plugins, paw-core and the plugins suite pass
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
12-13 owner: m-22 keeps only the work of the API lock; this moves to m-18 unless it blocks a contract change.
<!-- SECTION:NOTES:END -->
