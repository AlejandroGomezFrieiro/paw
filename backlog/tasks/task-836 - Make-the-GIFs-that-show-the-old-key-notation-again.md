---
id: TASK-836
title: Make every terminal GIF again; the tour shows grab mode in the piano roll
status: Done
assignee: []
created_date: '2026-12-15T08:24:00Z'
updated_date: '2026-12-15T21:07:00Z'
labels:
  - agent:worker
  - docs
milestone: m-25
dependencies: []
priority: low
ordinal: 1091000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seven scene scripts in docs/images/make/ and docs/images/cast-basics.cast show keys in the old form (Ctrl-w, Enter, Space Space) since the screen moved to Vim notation (ADR 0178).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each GIF and the cast show the key bar and hints in Vim notation
- [x] #2 The tour GIF (README top) shows the piano roll's grab mode: a note grabbed, moved in time and pitch, and dropped
- [x] #3 Each tui-* scene and the cast are made again from main; the arrange scenes show the current ruler, and one frame puts the playhead on a bar number
- [x] #4 Each alt text in README.md and the docs says what its GIF shows now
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
Owner 2026-12-15: regenerate the GIFs now, and the main GIF shows the new piano roll grab. 404 is merged into this ticket. The gui-* scenes stay as they are (the window is paused). Load the skill paw-gifs.

Report in: 27 tui GIFs (14 core, 13 extension) and the cast made again from main; the tour shows grab (b i, >>>>, kk, Esc). Captions in Vim notation. Skipped: tui-sampler (needs the plugin build), tui-utau (826, owner), gui-* (paused). Stills checked by the worker and by the orchestrator (tour sheet). Skill line (paw-gifs Captions, line 177) goes to the owner. In the merge queue.

Merged. Skipped and still open: tui-sampler (needs the plugin build), tui-utau (826). Skill line paw-gifs Captions (line 177) goes to the owner.
<!-- SECTION:NOTES:END -->
