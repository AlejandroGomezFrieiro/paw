---
id: TASK-206.15
title: 'Untangle U15: the hand-written records of types.tl come from the Rust schema'
status: Done
assignee: []
created_date: '2026-12-17T00:17:00Z'
updated_date: '2026-12-17T09:30:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - teal
milestone: m-22
dependencies:
  - TASK-206.8
parent_task_id: TASK-206
priority: medium
ordinal: 1142000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From U8 (206.8), area-runtime.md F7: runtime/lua/paw/types.tl keeps 145 hand-written records that copy Rust shapes. Give the Rust types schemars derives in paw-core and paw-model, and let tools/apidoc write the records into runtime/types/paw/types/schema.d.tl, so types.tl keeps only what Lua owns. Same rules: .orchestrator/untangle/PART-BRIEF.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 types.tl holds no record that copies a Rust type; each such record is generated
- [x] #2 The full checks of the merge pass; any-allowed.txt does not grow
- [x] #3 Docs updated; Vale 0 alerts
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
Reviewed: 69 of 151 records generated (named_types per api area, schemars in paw-core, paw-model, paw-types, paw-engine); four wrong hand records fixed (RenderTags track, ClipContentData custom, RackDef devices, DeviceData.outputs). AC1 partial: the rest goes to the new m-18 ticket. ADR 0206 accepted. part-allowed.txt line for schema.d.tl (album track of RenderTags) confirmed. Skill edit for the owner: teal 'Kernel records' row and the schema path.

Merged (1567d2c). AC1 partial: the rest of the records went to TASK-875 (m-18).
<!-- SECTION:NOTES:END -->
