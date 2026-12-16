---
id: TASK-206.3
title: 'Untangle U3: the MCP server asks the kernel for the API schema'
status: Done
assignee: []
created_date: '2026-12-16T13:56:00Z'
updated_date: '2026-12-16T21:50:00Z'
labels:
  - agent:builder
  - untangle
  - size-M
  - mcp
milestone: m-22
dependencies: []
parent_task_id: TASK-206
priority: high
ordinal: 1127000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U3 of the untangle run. The decision log and the area lists are in .orchestrator/untangle (the orchestrator gives the absolute path in the brief): decisions.md, and the area file named here. Do the fixes: area-crates.md Fix 3, 15. Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. Each fix removes the special cases that it makes unneeded. Own only the files of the part (decisions.md, table of parts). api_schema.json leaves git, with its rule in tools/stamp.sh and reference.rs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each named fix is done, or the report gives the reason to keep it; each Groma duplicate of the part is fixed or given a reason
- [x] #2 The full checks of the merge pass (suite, Rust tests, flake check); paw-gui is not changed (say if its build breaks)
- [x] #3 The docs and architecture lines that name a moved file or a changed contract are updated; Vale 0 alerts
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
Reviewed: Fix 3 and Fix 15 done, H4 to U12. ADR 0198 accepted (0115 amended). Without a kernel, tools/list gives the kernel fields with no type (the orchestrator agrees: the tools stay usable, the kernel still refuses a wrong value). Full suite 235/235. Skill edits for the owner: paw-code part 7 mcpscore line; teal 'Kernel types come from Rust' line. Groma mcp-server component: rescan.

Merged (b1ab8b0). Flake check passed.
<!-- SECTION:NOTES:END -->
