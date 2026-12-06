---
id: TASK-135
title: Notation and utau as native Rust extensions (design)
status: To Do
assignee: []
created_date: '2026-11-22T19:00:00Z'
updated_date: '2026-12-06T07:59:00Z'
labels:
  - architecture
  - extensions
  - lua-review
milestone: m-11
dependencies:
  - TASK-96
priority: low
ordinal: 628000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner, 2026-11-22: notation and utau should move to Rust as native extensions later, not to Teal. Design how. Constraint from the owner's decision on the Rust review (Q6): paw never loads Rust libraries into the kernel. So compare a separate process that speaks a protocol (as the utau engine does now), a WebAssembly extension (TASK-2), and a native module in the Lua host process if that is not the kernel. Say what stays in Lua (keys, commands, views) and what moves (the music logic, the data work). MIDI stays the truth: the extension keeps its data in meta.

Read first: backlog/docs/designs/architecture-review-lua.md (L10), backlog/docs/designs/architecture-review.md (E1, E6 and the owner decisions), the READMEs of extensions/notation and extensions/utau.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design note in backlog/docs/designs/ compares the three ways, with measurements where they decide
- [ ] #2 The note gives the order of the move and the tickets for it
- [ ] #3 The owner approves the note before any code moves
- [ ] #4 The note compares four ways: a separate process, WebAssembly, a native module outside the kernel, a Cargo feature of the paw binary
- [ ] #5 The note measures the calls that cross the boundary on a key and on a frame for each extension (count and size), on the bench project
- [ ] #6 The note designs notation as an independent terminal tool (core, its own front end, a paw adapter) that a user runs without paw, as the owner asked on 2026-11-30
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
Owner, 2026-11-22: compare a fourth way too: the Rust code built into the paw binary as an optional Cargo feature (same speed as in-process, no ABI problem, not crash safe, Nix builds paw with or without it). Also say what the data boundary is: which calls go across it on a key, on a frame, and on a save. Owner, 2026-11-22: do not start. This milestone is planned and refined only.

From TASK-77.6 (archived 2026-11-23): the derived-data design (backlog/docs/designs/derived.md, row D6) planned the measure memo, the layout cache and the score of parts of notation on paw.derived, with an edit of one measure that makes one measure again, and a notation frame after a note edit of 1.5 times a frame after a move or less. Keep these goals in the Rust design. paw.derived stays internal until an extension needs it (owner question Q2).

Owner, 2026-11-30: the notation extension becomes an independent tool that paw uses. A user can view and edit a score in the terminal without paw. paw plugs the tool in as an extension for its notation view. Consequences for this design: (1) a separate process (or a library that the tool and a paw host share) is the default way for notation, not one choice of four; (2) the note splits notation into a core (score model, engraving, MusicXML/LilyPond/MIDI reading and writing, a terminal render), the tool's own terminal front end, and a thin paw adapter (keys, commands, the view that paw draws, MIDI stays the truth in lanes); (3) the note says how the paw view gets the tool's layout without breaking 'one view, two frontends' and the key rule (paw draws the tool's layout as a scene, keys go through paw's keymap; not a terminal inside a terminal); (4) the tool's own file is a score file (MusicXML or its own), and the note says how a score made with the tool comes into paw and back. Repository split: TASK-474.

2026-11-30: notation and utau as tool views of TASK-476 (editors in three places).

ADR 0127 part 3 fixes the shapes of views, marks and surfaces, and puts their types in paw-scene: decide only transport, format, lifecycle, limits and model reads.
<!-- SECTION:NOTES:END -->
