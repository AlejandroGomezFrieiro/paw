---
id: TASK-566
title: paw.fs and paw.util own the shared helpers; dead code goes
status: Done
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-01T18:23:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies: []
priority: medium
ordinal: 834000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 7 of the review. paw.fs.read, read_json, write_json return nil, message (never raise; owner decision). paw.util: shallow copy, sorted_keys, shell_quote, dirname/basename, exists(id). Replace the copies: file readers (doctor/report.lua:8, projdiff/init.lua:18, notation/files.lua:126, articulations/gen.lua:28 and maps.lua:426, chainlsp/init.tl:135, help.tl:233, lang.tl:121, dawproject/export.tl:81), JSON (fx.lua:219, shada.tl:123), copy (takes.tl:177, harmony.tl:209, render.tl:178, options.tl:482, musicops/init.lua:20), sorted_keys, shell_quote, dirname, exists, fail. Delete dead code: chain.tl:405-417 apply_rack/reset_rack/unlink_rack, draw.tl:542 db_cell, scope.tl of_tab and saved_names if unused, paw-engine device.rs:1019-1077 remove_dir/add_dir/rescan, sampler engine.rs:545 active_voices (check each).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One copy of each helper; doc comments; api.md shows them
- [ ] #2 Dead functions removed after a check of each
- [ ] #3 Full suite passes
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
2026-12-01: reported: paw.fs (read, read_json, write_json: nil and a message, never raise) and paw.util (shallow_copy, sorted_keys, shell_quote, dirname, basename, exists(get, id), fail) are the one copy; 36 copies replaced; dead code removed after rg (chain apply_rack/reset_rack/unlink_rack, draw.db_cell, scope.of_tab/saved_names, sampler active_voices); registry remove_dir/add_dir/rescan are used by api/devices.rs and stay. Net -152 lines. Review running.

2026-12-01: review: merge (each caller keeps its behaviour; dead code checked by git grep).

On main in merge f86f7d0ae999d (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
