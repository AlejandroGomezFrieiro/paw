---
id: TASK-759
title: Keep a recovery copy through a second crash
status: Done
assignee: []
created_date: '2026-12-11T21:27:00Z'
updated_date: '2026-12-13T12:50:00Z'
labels:
  - agent:builder
  - terminal-first
  - safety
milestone: m-25
dependencies: []
references:
  - runtime/lua/paw/autosave.lua
  - tests/safety.lua
  - tests/offline.lua
priority: high
ordinal: 300
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Opening a safety copy removes it before the user saves. Protect the source until a confirmed save or an explicit discard. Check both the recover command and the project event handlers.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Recover a named and an untitled project. End the session before another timer tick. Recover the same edits and take again, including with plugins offline.
- [ ] #2 A failed save, a canceled prompt or another session opening the same project cannot remove the copy. A successful save retires only the right copy.
- [ ] #3 Offer recovery at startup with project, time and offline choice. Esc preserves it. Keep old copies and .bak files readable.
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
12-13: built on task-759-recovery-copy (675bf41..146f26d): copy kept until save or :q!, per-session names <name>-<hash>-<pid>.json, start picker with offline lines, typed RecoveryNote, autosave.tl; ADR 0166 pending. Sent back: no start picker in script runs (-l, headless); message only. In review.

12-13: merged (review MERGE after round 2, merge check all passed, ADR 0166 accepted).
<!-- SECTION:NOTES:END -->
