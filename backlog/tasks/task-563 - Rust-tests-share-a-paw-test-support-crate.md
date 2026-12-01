---
id: TASK-563
title: Rust tests share a paw-test-support crate
status: Done
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-01T17:51:00Z'
labels:
  - agent:worker
  - tests
milestone: m-22
dependencies: []
priority: medium
ordinal: 831000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 3 of the review: one dev crate for the Rust test helpers that are copied: fn scratch (10 copies: paw-tui tests safety/screen/remote/join/chain, paw-mcp tests/protocol.rs, paw-core undofile.rs, safe.rs, session/folder/tests.rs, folder/nests.rs), the TUI harness (visible, wait_for, paw spawn in paw-tui/tests/screen.rs and cells.rs), tests/sealed/mod.rs copied into paw-mcp. Use tempfile per paw-crates.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each listed helper has one copy, in the crate
- [ ] #2 cargo nextest of the touched crates passes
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
2026-12-01: reported: crates/paw-test-support replaces 11 scratch copies, sealed, TUI helpers; net -120 lines. Review running.

On main in merge bc80b598fb0b8 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
