---
id: TASK-531
title: 'utau editor: use the roll window''s map of rows, and a zoom per window'
status: To Do
assignee: []
created_date: '2026-12-01T00:30:00Z'
updated_date: '2026-12-15T01:01:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-18
dependencies: []
priority: low
ordinal: 799000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-450 (ADR 0106). extensions/utau/lua/utau/editor.lua:732-802 keeps its own arithmetic of rows and draws at paw.opt.note_zoom.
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
2026-12-01 PO: from the TASK-450 report: paw.vzoom.key_rows() has no caller; keep it as API or remove it when the utau editor moves to the roll window map.

12-15 PO: stale. The old utau editor (editor.lua) was removed in TASK-807. The roll window already owns its map of rows and zoom. Archived. Check that paw.vzoom.key_rows has a caller; if not, TASK-821 or a cleanup can remove it.
<!-- SECTION:NOTES:END -->
