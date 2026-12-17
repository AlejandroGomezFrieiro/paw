---
id: TASK-875
title: 'Untangle leftovers: the last records of types.tl that copy Rust types'
status: To Do
assignee: []
created_date: '2026-12-17T04:23:00Z'
labels:
  - agent:builder
  - untangle
  - teal
milestone: m-18
dependencies: []
ordinal: 1146000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0206 generates 69 of the 151 records of runtime/lua/paw/types.tl from the Rust types. About 50 records that copy a Rust type stay: the project file data (ProjectData and the other Data records), the bake jobs, the render result and status, the measurements, the tempo points, MidiEvent, the screen and scene options, and the Xml, Base64 and sound-write options. The report of the untangle part U15 (.orchestrator/reports/TASK-206.15.md, Risks) gives why each stayed. Derive schemars on each, add it to named_types of its area, regen.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 types.tl holds no record that copies a Rust type
- [ ] #2 any-allowed.txt does not grow; the full checks pass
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
