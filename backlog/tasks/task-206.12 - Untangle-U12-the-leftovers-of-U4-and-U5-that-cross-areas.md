---
id: TASK-206.12
title: 'Untangle U12: the leftovers of U4 and U5 that cross areas'
status: Done
assignee: []
created_date: '2026-12-16T16:24:00Z'
updated_date: '2026-12-17T02:59:00Z'
labels:
  - agent:builder
  - untangle
  - size-M
milestone: m-22
dependencies:
  - TASK-206.4
  - TASK-206.5
parent_task_id: TASK-206
priority: high
ordinal: 1137000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Wave 2 part of the untangle run, after U4 (206.4) and U5 (206.5) merge. The reports .orchestrator/reports/TASK-206.4.md and TASK-206.5.md list them. (1) Typed snapshot and paste registers (area-core-session.md F3): paw.restore_* is a Lua contract, so write a proposed ADR. (2) Modifier::pitch_shift in paw-model, so that rows/pitch.rs stops matching the names transpose and velocity. (3) Register the midi and audio clip kinds with their streams, and drop the fallbacks in chain_text/graph.rs and paw-model document/producers.rs. (4) A MouseKind enum instead of a string through InputEvent::Mouse, remote.rs, paw-tui and api/pointer.rs. (5) The F7 copies between session/folder/chain_file/write.rs and chain_text. (6) Project::need_clip moves to paw-model. (7) window.tl (drop on the window) and views/files.lua treat a .json file as a project: they offer the folder or the recover path. (8) The :recover picker shows a folder project by its folder name, not 'project.toml (dir)'. Same rules as the other parts: PART-BRIEF.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each item is done or the report gives a reason
- [x] #2 The full checks of the merge pass; paw-gui is not changed
- [x] #3 Contract changes have accepted ADRs and updated docs; Vale 0 alerts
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
From U2 (206.2): (9) the commands of MidiInputs and MidiOutputs return Result, and paw-core warns on an error (session/midi_in/ports.rs, session/midi_out.rs). (10) EngineHandle::midi_output() returns a queue type that carries the wake of the output thread, so the process-wide OnceLock of the wake goes (ADR 0195).

From U7 (206.7): (11) end_text and its copies in paw-core (H17 of area-crates.md). (12) The three debt lines of chain-syntax that are not casts: match_same_arms, too_many_lines, redundant_clone.

From U6 (206.6): (13) a lint that refuses a new os.getenv('XDG_*') read in runtime/ and extensions/ (the Guard of ADR 0197). (14) area-ext-tests.md F9 second half: no rule both in notation gui.lua and tui.lua.

From U3 (206.3): (15) H4 of area-crates.md: typed keys for the answers of mcp.lua (the silent zeros of f() and s() in paw-mcp format.rs); each answer needs a schema.

Reviewed: items 2-14 done; 1 to 206.13, 15 to 206.14. ADR 0199 accepted (the owner of a seam gives its words a type; 0195 and 0197 amended). Owner question decided: a .json that is a safety copy opens as :recover does, without a question. Full suite 235/235.

Flake check 2026-12-17 failed on an unrelated crash: jit_profile test SIGSEGV (TASK-872). U12 waits for that fix, then merges.

Merged (e7e1d7c). Flake check passed.
<!-- SECTION:NOTES:END -->
