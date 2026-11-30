---
id: TASK-316.3
title: >-
  RD-3: freeze is a render with replace, in the background through the bake
  scheduler
status: Done
assignee: []
created_date: '2026-11-30T09:37:00Z'
updated_date: '2026-11-30T20:17:00Z'
labels:
  - agent:builder
  - render
  - bundle
milestone: m-17
dependencies:
  - TASK-316.2
parent_task_id: TASK-316
ordinal: 734000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Third step of TASK-316 (RD). Freeze keeps meta.frozen today (crates/paw-core/src/freeze.rs, runtime/lua/paw/freeze.lua, freeze_block.tl) and renders in the kernel's turn, so the user waits. This step makes freeze a render with replace (ADR 0025) and covers the scope of TASK-214 (the bake job of freeze and a key with the plugins' versions and state). The bake scheduler is in crates/paw-core/src/bake/. Close TASK-214 as merged into this step when it lands.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A producer of tier bake runs as a job of the bake scheduler: progress, cancel, and the kept result in the bake cache under the key of its job. The bake never starts when a project opens; it starts after the first edit or by :bakes run. Evidence: Rust tests of the job with a stub bake, and a test of the closed gate (ADR 0048)
- [ ] #2 Freeze of a part is a render of its output with replace: a lane of base audio with a source take whose provenance names the instrument, and the instrument is bypassed. meta.frozen and the code that reads it are gone. Undo or the render-undo command brings back the wire and the instrument. Evidence: a null test of renders on the corpus (same bits as a freeze before), a real-key test with u, and git grep frozen shows no use of the old key
- [ ] #3 Freeze of a block of a subproject is the same render with replace. Evidence: a test of a frozen block that plays its file, and of unfreeze
- [ ] #4 The key of a freeze includes the versions and the saved state of the plugins and the audio edits, so a plugin update makes the freeze stale. Evidence: a test that changes a plugin version in a stub plugin and sees stale
- [ ] #5 The user keeps working while a freeze bakes: the part plays live until the file is ready, then plays the file. Evidence: a sealed test with the manual clock: no key waits, and the swap happens in one turn
- [ ] #6 Docs: the freeze pages, the how-to of freeze, the tutor lesson if it names freeze and the GIFs that show it are true. The stale-docs search (freeze, frozen, meta.frozen) is in the report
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
2026-11-30: builder started.

2026-11-30: reported; ADR 0095 proposed; TASK-214 scope in it. In review; merges after TASK-502 (rebase on lanes).

2026-11-30: review: fix first (project replaced while baking lands the freeze in the wrong project; an edit while baking was hidden). Decided: a stale arrival bakes again with the current key and says so; the part-scope key drops the mix stamp. Sent back.

2026-11-30: race fixes reported with tests (project replaced, edit, part removed, second freeze); the part's own fader is out of the key. Sent back once more: find the Freeze lane by its take's provenance, not its name. Merges after G5.

On main in merge 71b414759d5d (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
