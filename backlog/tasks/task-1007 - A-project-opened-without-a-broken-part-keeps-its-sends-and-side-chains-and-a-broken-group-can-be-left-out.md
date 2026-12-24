---
id: TASK-1007
title: >-
  A project opened without a broken part keeps its sends and side-chains, and a
  broken group can be left out
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23T13:19:00Z'
updated_date: '2026-12-24T04:10:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
references:
  - >-
    architecture/decisions/0271-a-project-opens-without-the-parts-that-cannot-be-read.md
priority: medium
ordinal: 1279000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-995. (1) A send to a left-out part and a side-chain from it are dropped at the open, and the next save loses them. (2) A broken group or folder part that has parts in it stops the open, because its parts name it. (3) A link that only the broken part uses is not reserved: a new link with the same name writes over linked/notes/<name>.midi2 (the old file goes to unused/). (4) :pack leaves the part out and says nothing. (5) A MIDI export drops a program change that is before the start of a trimmed block.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A project opened without a part, saved, and opened again with the part put right has the sends to it and the side-chains from it
- [x] #2 A project with a broken group opens without the group, and its parts are in the group again when its file is put right
- [x] #3 A new link does not write over the notes of a link that a left-out part uses
- [x] #4 :pack names each part that it leaves out
- [x] #5 A trimmed block of a MIDI export starts with the program that is in effect there
- [x] #6 A missing devices.chain or part.json is named as a missing file, with what to do; only a file with an old key is called older
- [x] #7 A left-out part is visible while the project is open: a row or a mark in the arrange view, a line of :checkhealth parts, and a word at the save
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
Fourth symph review (2026-12-23), item 6: read_graph in crates/paw-core/src/session/folder/read.rs calls older::refused for each missing devices.chain, so a lost file reads as "saved by an older paw". A missing part.json gives the raw os error. A left-out part has no row, the save does not name it, and :checkhealth parts says OK.

Merged on main (2026-12-24) after three rounds. Merge checks, 1912 Rust tests, the Lua suite, the plugin suite and nix flake check pass. ADR 0278. Left for other tickets: TASK-1020, TASK-1021.
<!-- SECTION:NOTES:END -->
