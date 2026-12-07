---
id: TASK-688
title: >-
  The arrange RowPainter draws the head of a part row in Rust, the same cells as
  Lua
status: Done
assignee: []
created_date: '2026-12-07T05:27:00Z'
updated_date: '2026-12-07T09:57:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-646
ordinal: 956000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Port heads.tl, heads/pieces.tl and the hue groups of a part row to a Rust RowPainter keyed by part revision, row index, song revision, axis and width (ADR 0140). Exact parity with the Lua row: a Rust test against golden rows and the ui_shown_snapshot parity test.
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
Start from commit c249460 of branch task-646-arrange-painter (the part revision: session/document/revisions.rs, paw.api.part_revision, tests/model.lua); take its code and test, not its doc edits (they describe the hybrid looks that were not merged). The key of the row cache holds the row index and a song revision too (solo dims other parts; a delete renumbers rows). ADR 0140 (pending-arch) is the decided design.

12-07: built (5fe7723, 604f985); report in; under review.

12-07 review: sent back once (a held peak is drawn as MeterOff after a stop; a second copy of fit; the Lua parity test misses sends, automation, arm, narrow/wide, ascii, cut and wide names; device edits raise the song revision; a closed fold is not declined).

On main in merge f0eea1e8854e1 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
