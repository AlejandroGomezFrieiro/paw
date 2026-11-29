---
id: TASK-432
title: >-
  Template store: one broken preset does not break the list, one user folder,
  sections cached in the undo file
status: Done
assignee: []
created_date: '2026-11-29T12:57:00Z'
updated_date: '2026-11-29T15:13:00Z'
labels:
  - agent:worker
  - store
milestone: m-10
dependencies: []
priority: high
ordinal: 501000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups from the review of the template store (B3).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A preset file that does not parse shows in :export.preset and the picker as broken, with its file and the error, and the other presets still list and work (test with real keys)
- [ ] #2 paw.store.user_dir() honours paw.opt.templates_dir, and the templates extension and the store use the same user folder (test)
- [ ] #3 The undo file write copies and hashes a section only when its Arc changed, as PartCache does for parts (a test counts the hashes)
- [ ] #4 A file symlink under ext/ or templates/ is left where it is on save, not moved to unused/
- [ ] #5 Sections::set refuses a path that is a folder of another section or has a section as its folder, with a clear message
- [ ] #6 tests/store.lua makes its folders with paw.api.fs_* and removes what it made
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
Merged 2026-11-29. Merge checks passed (mcpscore cannot run in the sandbox). Soft: the row count of the preset list is not the pager's own wrap; it can be off by a row on long text.
<!-- SECTION:NOTES:END -->
