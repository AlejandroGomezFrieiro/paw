---
id: TASK-555
title: Edits record their changes; the sync stops comparing snapshots
status: To Do
assignee: []
created_date: '2026-12-01T14:40:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-18
dependencies: []
priority: low
ordinal: 823000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Target of ADR 0116: in place of Part::changed_fields comparing a part before and after, each edit records what it changes, and the sync and the undo history read that list. A large engine change; design first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design in the report and an ADR; no behaviour change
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
12-06 triage: same change list as TASK-590 and TASK-634 (chord analysis from the change list). Do it with or after them.
<!-- SECTION:NOTES:END -->
