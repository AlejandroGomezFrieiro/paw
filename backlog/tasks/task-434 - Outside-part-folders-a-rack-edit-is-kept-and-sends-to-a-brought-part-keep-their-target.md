---
id: TASK-434
title: >-
  Outside part folders: a rack edit is kept, and sends to a brought part keep
  their target
status: Done
assignee: []
created_date: '2026-11-29T13:47:00Z'
updated_date: '2026-11-29T18:13:00Z'
labels:
  - agent:builder
  - nest
  - racks
milestone: m-10
dependencies: []
references:
  - architecture/decisions/0061-a-part-from-outside-has-a-stable-id.md
priority: high
ordinal: 523000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups from the review of TASK-420. A part with a source (an outside part folder) gets new ids on each open, above the ids of the project (Project::bring_racks).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit of a rack definition that only parts with a source link is not lost: the edit makes those parts the song's own (source taken), or the definition is written back to its folder, and a test saves, opens again and finds the edit
- [ ] #2 A send, an output or a VCA reference from another part to a part with a source still names that part after the project grows and opens again (stable ids, or the references move with the part), and validate refuses a reference that names no part
- [ ] #3 bring_racks restores or moves meta.vcas and the nest references of clips like parent, output and sends
- [ ] #4 The templates test of TASK-420 (extensions/templates/tests.lua:183) guards a behavior, or goes (prune-tests)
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
PO 2026-11-29: built, waiting for the merge (in the merge chain now).

PO 2026-11-29: the builder of TASK-433 reports that the VCA and group membership of outside parts are still kept by index. AC 2 and 3 must cover them by path.

Merged on main 2026-11-29 (0a05258d) after the full suite; one guide test fixed at the merge (paw.messages is a module).
<!-- SECTION:NOTES:END -->
