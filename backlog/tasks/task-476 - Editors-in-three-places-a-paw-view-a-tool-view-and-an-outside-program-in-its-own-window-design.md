---
id: TASK-476
title: >-
  Editors in three places: a paw view, a tool view, and an outside program in
  its own window (design)
status: Done
assignee: []
created_date: '2026-11-30T13:10:00Z'
updated_date: '2026-11-30T13:30:00Z'
labels:
  - agent:builder
  - design
milestone: m-10
dependencies: []
priority: high
ordinal: 743000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner, 2026-11-30: some subjects open in other editing tools, either in the terminal as a view (notation, utau as independent tools) or as an outside program in its own window (for example Blender for a video or 3D lane). Define this so the concerns stay apart. Builds on B7 (paw.editor.define(clip_kind, view, impl), TASK-177) and ADR 0029 (outside programs in bake jobs: a permit for each program, a scratch HOME, never on open). Design the five concerns and where each lives: (1) the subject: what is edited (clip, lane, take; paw owns it, lanes are the truth); (2) the editor: an entry of paw.editor with a placement: a paw view (a Lua scene), a tool view (an independent tool draws its layout, paw shows it as a scene, keys go through paw's keymap, the same view on both frontends), or an outside program (its own window); (3) the exchange: the format both sides speak (MIDI, MusicXML, WAV, an extension's own file) and the converters of TY; (4) the session: open, watch, come back, cancel; what the user can do in paw while an outside editor is open; one return is one undo step; what came back lands as a new take with provenance (the editor, its version), so nothing is lost; (5) trust: the permit of ADR 0029 for each program, a scratch HOME, no outside program starts when a project opens; a missing program keeps the data and K names it. Give the API (paw.editor.define fields), the contract for an extension that adds an editor, and examples: notation as a tool view, utau as a tool view, an audio clip in an outside wave editor, a video lane in an outside program. A proposed ADR; the owner approves before B7 builds the fields.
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
2026-11-30 (owner agreed): this ticket is the design only (the placement field of paw.editor.define, the exchange, the session, trust, a proposed ADR), in m-10 so that B7 builds the field before the API lock. The build of the two new placements is in m-18.

2026-11-30: a builder writes the design on branch task-476-editors-three-places.

On main in merge 7b7af14942da (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
