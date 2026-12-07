---
id: TASK-703
title: >-
  The hand-kept counts of the api areas and the MCP reference come from the
  files
status: Done
assignee: []
created_date: '2026-12-07T13:51:00Z'
updated_date: '2026-12-07T16:04:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 971000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/paw-core/src/api/mod.rs (areas) and crates/paw-mcp/src/reference.rs (API) hold counts and lists of the files of api/ by hand. Each branch that adds an api file conflicts there at the merge. Derive them (a build step or a const from include of the folder), or replace the count with a test that lists the folder.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A new file in api/ needs no hand edit of a count or a list; two branches that each add one merge with no conflict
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
12-07: built (de5dd49), reviewed by the orchestrator (small); merge-b31 merge-check running.

On main in merge 2f442029f96d2 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
