---
id: TASK-237.2
title: 'Audio clip view: see and move warp markers'
status: To Do
assignee: []
created_date: '2026-11-23T07:13:00Z'
updated_date: '2026-12-16T13:35:00Z'
labels:
  - parity
  - size-S
  - media
  - views
  - ux
  - blocked-by-plan
milestone: m-14
dependencies:
  - TASK-237.1
documentation:
  - backlog/docs/designs/daw-feature-comparison.md
parent_task_id: TASK-237
priority: low
ordinal: 658000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**What to build.** In the audio clip view: warp markers show on the waveform; `gw` puts one at the cursor, `gW` removes the nearest, `fw` `Fw` `tw` `;` `,` find the next and previous marker (a target kind, ADR 0188 decision 5), `<` and `>` move the marker at the cursor in time (key rule: `< >` are time). With the onset ticket done, the onsets show as faint marks, and `:clip.warp onsets` works in the view.

**Core or extension.** Core.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: after :clip.warp onsets the onsets show in the view (golden screen)
- [ ] #2 R9, R10 of ADR 0188: the hand on a warp marker (i on it, motions move it), fw Fw tw ; , find the next and previous marker (a target kind as fs), ~ in the hand trims or stretches, and = on a range of the audio clip view quantizes its slices with warp markers; one undo step each; tests with real keys
- [ ] #3 Test with real keys: gw puts a marker at the cursor, fw goes to it, the hand (i on it, then l) moves it one grid step later, Esc keeps it, u undoes the move in one step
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
PO 2026-11-23 (cleanup for plan V2, architecture-plan.md): The audio clip view is an editor of the clip kind audio (paw.editor.define, bundle B7) and draws the built-in kind through the API (bundle B6). architecture-plan.md V2.10 m-14. ADR 0018. Unblocked by: B6 and B7.

Owner 2026-12-16: )w is weird. Warp markers are a find target: fw Fw tw ; , (ADR 0188 decision 5).

PO 2026-12-16: the description named ]w and [w as motions to the next and previous marker. ADR 0188 decision 5 and ADR 0191 (lists on ]x [x, second value on } {) make a warp marker a find target, so the description now says fw Fw tw ; , like the criteria.
<!-- SECTION:NOTES:END -->
