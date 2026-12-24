---
id: TASK-1020
title: Deleting a part never leaves two parts that feed each other
status: Done
assignee: []
created_date: '2026-12-24T02:44:00Z'
updated_date: '2026-12-24T22:48:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
ordinal: 1292000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the builder of the left-out parts (2026-12-24), on main too. Document::part_remove (crates/paw-model/src/document/parts.rs) sends the parts that played into the deleted part to their default output, and does not check the routes for a loop. Example: Strings is in the group Bass and has an output of its own to Hall, and Bass has a send to Strings. Delete Hall: Strings now plays into its group Bass, and Bass sends to Strings. The other edits of routes refuse a loop. Read from the code and reported by the builder; not yet seen in a run by the orchestrator.
Other edits that change a default output need the same look: a move into a group, a group that is dissolved, a delete of many parts, a paste, undo.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A model test shows the example on the old code, and after the fix no edit of the document leaves a loop
- [x] #2 The delete works, and the message names the route that paw changed or removed to avoid the loop
- [x] #3 One u brings back the part and each route as it was
- [x] #4 A property test makes random routes, groups and deletes, and checks that the project has no loop after each edit
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass. ADR 0283. Left: TASK-1037.
<!-- SECTION:NOTES:END -->
