---
id: TASK-433
title: Nests keep the sections of their project folder
status: Done
assignee: []
created_date: '2026-11-29T12:57:00Z'
updated_date: '2026-11-29T18:05:00Z'
labels:
  - agent:builder
  - nest
  - store
milestone: m-10
dependencies: []
priority: high
ordinal: 522000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A nest has no ext/ and templates/ sections (ADR 0050). When a first edit makes a referenced nest the song's own, adopt writes it inline with no ext/ or templates/, so the song's copy loses the extension data of the folder. The source folder keeps its files.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 read_nested keeps the sections of a referenced folder in the nest
- [ ] #2 A nest made the song's own (adopt) keeps its ext/ and templates/ bytes, and a save writes them under nests/<name>/
- [ ] #3 Selection to subproject and a nest made standalone carry the sections that belong to them
- [ ] #4 Tests: a Rust round trip of a nest with ext/ bytes through adopt, save and open, and undo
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
PO 2026-11-29: built, waiting for the merge (in the merge chain now).

Merged on main 2026-11-29 (0a05258d) after the full suite; one guide test fixed at the merge (paw.messages is a module).
<!-- SECTION:NOTES:END -->
