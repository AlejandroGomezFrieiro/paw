---
id: TASK-206.13
title: 'Untangle U13: typed snapshot and paste registers'
status: Done
assignee: []
created_date: '2026-12-16T23:56:00Z'
updated_date: '2026-12-17T07:45:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - core
milestone: m-22
dependencies:
  - TASK-206.8
parent_task_id: TASK-206
priority: high
ordinal: 1140000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Item 1 of U12, deferred because it needs runtime/lua/paw/objects.tl (Part:snapshot), which U8 owned. area-core-session.md F3: snapshot.rs, restore.rs and paste.rs copy field names and kinds as strings, so a new Part field needs hidden edits in four places. Give the registers one typed form. paw.restore_* is a Lua contract: write a proposed ADR. Same rules as the other parts: .orchestrator/untangle/PART-BRIEF.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A new Part field needs one edit, and a test shows a snapshot and a restore keep it
- [x] #2 The full checks of the merge pass; paw-gui is not changed
- [x] #3 The ADR is accepted and the docs of paw.restore_* are updated; Vale 0 alerts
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
Reviewed: snapshots and paste registers have one typed form (snapshot.rs, register.rs); a new Part setting is one field of PartSettings, guarded by two tests. A copied block keeps its subproject (it lost it before). ADR 0205 accepted. Full suite 235/235.

Merged (b2baae4).
<!-- SECTION:NOTES:END -->
