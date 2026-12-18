---
id: TASK-206.8
title: >-
  Untangle U8: type the paw global once, one owner per data shape, split the
  largest modules
status: Done
assignee: []
created_date: '2026-12-16T13:57:00Z'
updated_date: '2026-12-17T01:15:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - runtime
  - teal
milestone: m-22
dependencies:
  - TASK-206.1
  - TASK-206.2
  - TASK-206.3
  - TASK-206.4
  - TASK-206.5
  - TASK-206.6
  - TASK-206.7
parent_task_id: TASK-206
priority: high
ordinal: 1132000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U8 of the untangle run (wave 2). The decision log and the area lists are in .orchestrator/untangle (absolute path in the brief): decisions.md and the area file named here. Do the fixes: area-runtime.md F1, F7, F12. Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. Check for a load cycle between the .d.tl files first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each named fix is done, or the report gives the reason to keep it
- [x] #2 The full checks of the merge pass; paw-gui is not changed
- [x] #3 The docs, ADRs and architecture lines of each changed contract are updated; Vale 0 alerts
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
Reviewed: F1 done (107 private Paw records to 0, with a strict-check guard); F7 partly (one schema copy: runtime/types/paw/types/schema.d.tl; the 145 records go to 206.15); F12 partly (paw.time out of objects.tl; layout, ui, scope splits go to U9). Three type errors fixed. Full suite 235/235. Skill edits for the owner: teal SKILL.md, four edits in part 1 of the report (the head of a runtime module uses the typed global paw). Groma types-schema: rescan.

Merged (52ca8c4). Flake check passed.
<!-- SECTION:NOTES:END -->
