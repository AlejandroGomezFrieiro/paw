---
id: TASK-547
title: Session subsystems become modules that own their state
status: Done
assignee: []
created_date: '2026-12-01T11:06:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - architecture
  - refactor
milestone: m-21
dependencies:
  - TASK-546
priority: medium
ordinal: 815000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/paw-core/src/session.rs holds 43 field groups (lines 329-393), and 49 impl Session blocks in 43 files under session/ share one self, so each subsystem can reach every other. A feature touches session.rs, session/x.rs, api/x.rs and the Lua binding (session.rs: 119 commits since 2026-11-15). Make the large, independent subsystems (render 1602 lines, stretching 1322, files_watch 1153, recording 1059, media 1075 first) modules that own their state behind a small interface; Session holds them and passes each only what it needs. State that the audio thread reads, and state that many subsystems share (undo, the document), stays on Session. Design first: list each group, what it reads and writes, and the order of the moves.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design in the report lists each field group, its readers and writers, and which become modules
- [ ] #2 At least render, stretching, files_watch, recording and media are modules with their own state and interface, tested without building a whole Session where possible
- [ ] #3 No behavior change: the full suite and render-gate pass unchanged; no lock, allocation or wait added on the audio thread
- [ ] #4 A proposed ADR records the shape; architecture/05-building-blocks.md changes are listed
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
2026-12-01: started on the branch of TASK-546.

2026-12-01: reported. files_watch, recording, render, media logic and stretching logic moved to child modules of state; ast-grep rule session-module-state; ADR 0117 proposed. Review running.

2026-12-01: review: merge (behaviour kept, audio thread untouched). Small fixes asked (doc comments, rule globs). Accepted: media and stretching get logic modules only; their state stays in sounds until AudioCache splits (TASK-554).

2026-12-01: fixes 8103244 (doc comments, rule covers the folders by glob and catches Session paths). Merge queued after 545.

On main in merge fb9b98d4a6068 (2026-12-01), set Done by tools/board-sync.sh.

On main in merge fb9b98d4a606.
<!-- SECTION:NOTES:END -->
