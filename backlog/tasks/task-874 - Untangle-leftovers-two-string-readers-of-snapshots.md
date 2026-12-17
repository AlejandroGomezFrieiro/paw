---
id: TASK-874
title: 'Untangle leftovers: two string readers of snapshots'
status: To Do
assignee: []
created_date: '2026-12-17T02:50:00Z'
labels:
  - agent:worker
  - untangle
milestone: m-18
dependencies: []
ordinal: 1145000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After ADR 0205 two readers still read snapshot and register words as strings: crates/paw-core/src/session/words.rs taken, and the notes register of roll_notes.rs. Read them through the typed forms of snapshot.rs and register.rs, if the cost of a parse stays low (words::taken only writes a message).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No reader of a snapshot or register uses a string key, or the report gives the measured reason to keep one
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
