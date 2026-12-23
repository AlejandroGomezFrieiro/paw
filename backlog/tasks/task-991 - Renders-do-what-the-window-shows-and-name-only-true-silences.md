---
id: TASK-991
title: Renders do what the window shows, and name only true silences
status: Done
assignee: []
created_date: '2026-12-22T00:01:00Z'
updated_date: '2026-12-23T13:19:00Z'
labels:
  - bug
  - agent:builder
  - render
milestone: m-25
dependencies: []
priority: high
ordinal: 1263000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, items 1, 2, 3, 4, 6, 8, 17 and 18. After TASK-973, which changes the same code.
Causes read in the code: (1) starts_notes in runtime/lua/paw/render.tl takes a quiet stretch as a fault when any note starts in it. The first note after a rest starts just before its sound rises, so each long rest is named (24 of 27 lines in the song, and the other 3 were hits that sound). Compare the sound with the time in which notes play. (2) sound_plan in export.tl gives the group of a narrowed window as the parts of the render, and prepare in session/render.rs then replaces the solos of the user with it.
Not examined: a muted utau part that keys a pre-fader side-chain (scope.rs keeps such a key, so look at the sound of the provider and the engine), and a queue of four exports that stayed at 0% for 6 minutes (seen once, under load; TASK-973 can have repaired it).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A rest before the first note and between notes gives no line; a part whose instrument makes no sound while its notes play gives one, with the bars of those notes; the bars end where the render ends; the mix check has the same rule
- [ ] #2 A solo in a window narrowed to a group is heard alone in the export, or the plan says what it renders
- [ ] #3 A muted part keys a pre-fader side-chain in a render, for a utau part and a sampler part
- [ ] #4 Four short exports typed one after the other all end, with a test
- [ ] #5 A plugin that stops in a render is named by its name and part, and the message says that the file lacks it and how to render again
- [ ] #6 The settle advice is not given again when settle did not help; (clips) is not said of a 32-bit float file, and names bits=32 for the others; the plan names only plugins of the files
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
From the second review of TASK-973: (1) mixdiag calls paw.render.ready without missing (extensions/mixdiag/lua/mixdiag/init.lua:102), so its refusal offers missing=skip, which it does not take. (2) With two plugins the message says 'A, B plays at random': say 'one of A, B'. (3) Add tests: an edit during the render, and another project. (4) A plugin whose state differs at each read while its window is open (MODO BASS 2) is never named. (5) PublishLayout keeps one entry for each phrase hash, so an equal phrase later in the part cannot stop a render: examine it.

On main in merge 8a67b820b42f7e (2026-12-23), set Done by tools/board-sync.sh.

On main at 8eb50d61fea3e3 (2026-12-23), not pushed. merge-check all passed (Rust 1874/1874, full Lua suite), nix flake check passed (1847/1847), suite plugins freeze sampler interop 8/8.
<!-- SECTION:NOTES:END -->
