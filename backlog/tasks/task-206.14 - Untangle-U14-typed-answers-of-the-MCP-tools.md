---
id: TASK-206.14
title: 'Untangle U14: typed answers of the MCP tools'
status: Done
assignee: []
created_date: '2026-12-16T23:56:00Z'
updated_date: '2026-12-17T03:44:00Z'
labels:
  - agent:builder
  - untangle
  - size-M
  - mcp
milestone: m-22
dependencies: []
parent_task_id: TASK-206
priority: medium
ordinal: 1141000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Item 15 of U12 (H4 of area-crates.md): about 40 answers of mcp.lua are read in paw-mcp format.rs with f() and s(), which give a silent zero for a missing key. Give each answer a schema and a serde type, so a changed answer fails a test, not a client. Same rules: .orchestrator/untangle/PART-BRIEF.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 No answer of mcp.lua is read with a default for a missing key; a test fails when an answer drops a field
- [x] #2 The full checks of the merge pass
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
Reviewed: each answer of mcp.lua is a serde type (answer.rs); a missing required field is a tool error that names it. Five client-visible texts fixed (wrong values before). ADR 0201 accepted. Full suite 235/235, paw-mcp 34/34. mcp.lua stays Lua (U10 may port it).

Merged (468a7c3). Flake check passed.
<!-- SECTION:NOTES:END -->
