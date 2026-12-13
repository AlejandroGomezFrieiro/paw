---
id: TASK-597
title: >-
  Seam: tempo, fs, luadev, measure and ext return typed values; the comment
  reader goes
status: To Do
assignee: []
created_date: '2026-12-02T07:44:00Z'
updated_date: '2026-12-13T13:31:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-18
dependencies:
  - TASK-596
ordinal: 865000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The pattern of TASK-561 and TASK-562 (ADR 0118): each function of the area in a functions! block with Rust types and schemas, its hand records out of types.tl, api.d.tl the same shape for callers. Last step of the seam: apidoc check refuses every // @return, and define! and the comment reader are deleted.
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
2026-12-02, from the review of the TASK-562 part: BakeRow state and why are &'static str with x-teal to hand enums in base.tl (use Rust enums, ADR 0118 decision 1); tools/apidoc/read/rust.tl kernel_functions reads API_DIR with its own loop (use api_files()); section_get copies the bytes into a Vec before the Lua string; OpenOpts.as_path is accepted by project_load with no effect; the api_schema.rs test checks 3 derived structs only (also the hand schemas NoteNames, LiveAttr, or a walk of all Signature results); doc comments with rustdoc links reach schema.tl and api_schema.json, which are text for MCP users.

12-13 owner: m-22 keeps only the work of the API lock; this moves to m-18 unless it blocks a contract change.
<!-- SECTION:NOTES:END -->
