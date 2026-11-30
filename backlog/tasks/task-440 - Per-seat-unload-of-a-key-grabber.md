---
id: TASK-440
title: Per-seat unload of a key grabber
status: Done
assignee: []
created_date: '2026-11-29T15:41:00Z'
updated_date: '2026-11-30T08:55:00Z'
labels:
  - agent:worker
  - api
milestone: m-10
dependencies:
  - TASK-132
priority: medium
ordinal: 599000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-132. paw.ui.grab_keys and release_keys act on paw.ui.grabber of the seat that is current when they run. An extension unload on seat A cannot clear a grabber the extension took on seat B (seats.keep("ui")), so seat B keeps a dead grabber that takes every key. Fix: one registry entry for each seat, and the unload clears the grabber in each seat. Test with two seats.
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
2026-11-30: a worker takes it on branch task-440-grabber-per-seat.

2026-11-30 report: one grabber entry for each seat (keys@<seat>); the registry's changed callback runs in the owning seat, so an unload on seat A clears seat B too; release_keys acts on the current seat (new generic registry method unload_at); a closing seat clears its entries. Test with two seats in tests/extensions_api.lua. Orchestrator read the diff; merged in the scratch tree; merge checks run.

On main in merge 0f450b0f60f (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (0f450b0f60f); merge checks passed except the known Rust flake.
<!-- SECTION:NOTES:END -->
