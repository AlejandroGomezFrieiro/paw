---
id: TASK-441
title: Vocal editor and notation open in place, as the piano roll
status: Done
assignee: []
created_date: '2026-11-29T15:41:00Z'
updated_date: '2026-11-29T23:41:00Z'
labels:
  - agent:worker
  - ux
milestone: m-15
dependencies:
  - TASK-422
priority: medium
ordinal: 600000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-422: the piano roll opens in place through paw.ui.edit (ADR 0062). The vocal editor of utau and the notation view still open a split. Move them to paw.ui.edit so that every editor of a clip opens the same way, and roll_open=split keeps the split.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The vocal editor of utau opens in place by default, and in a split with roll_open = split
- [x] #2 The notation view (and its score and parts commands) the same
- [x] #3 A real-key test for each: in place, Ctrl-^ back, split, Ctrl-w c back to the arrangement
- [x] #4 Each page that said these views open a split is updated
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
2026-11-30: a worker builds it on branch task-441-editors-open-in-place. Criteria given in the brief: the vocal editor and the notation view open in place by default and in a split with the option, real-key tests, docs updated.

2026-11-30 report: done; both views call paw.ui.edit; roll_open keeps its name and its docs name all four editors; real-key tests in both extensions; options.md, the notation README and reference, the utau README updated. The notation GIFs still show the old split. A review runs.

2026-11-30 review: merge, no hard findings (moving the score and parts commands is right: they show one notation view). Before the merge: one options.md sentence, and the notation and utau GIFs made again. The worker does both.

2026-11-30: the options.md line is fixed; the notation GIFs are made again (tui-notation, tui-score). tui-utau.gif and tui-utau-editor.gif are not: their scenes need the owner's utau singer (owner list). tui-parts already failed before this change: TASK-461. Merge checks run.

On main in merge 9c52500b2e (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (9c52500b2e); only the Rust flake failed.
<!-- SECTION:NOTES:END -->
