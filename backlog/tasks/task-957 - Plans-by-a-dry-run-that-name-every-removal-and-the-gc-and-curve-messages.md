---
id: TASK-957
title: Plans by a dry run that name every removal, and the gc and curve messages
status: To Do
assignee: []
created_date: '2026-12-20T11:04:00Z'
updated_date: '2026-12-22T07:18:00Z'
labels:
  - agent:builder
  - ui
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1229000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rest of the feedback design (backlog/docs/designs/feedback-and-keys.md part 5): step 5 R5, a dry run of Document that makes no events, no dirty mark and no undo label, so a plan of a text buffer names each lane and point that a write removes ([B12] of the symphonic review: a devices plan left out the cutoff lane it deleted); step 6 rest: the gc bypass message in the inspector (it bypassed two devices with no word) and the typed-point message of the curve editor (after A it showed the old value), with tests.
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
After wave 3: TASK-964 gave the region plan its start and end and made the :s plan table. The dry run of Document (R5), the gc bypass message and the typed-point message of the curve editor are not done. Wait for TASK-970 (undo names) before this one: both touch the messages of undo and plans.

2026-12-22: the message of gc in the inspector is done in TASK-980. This ticket keeps the dry run of a plan and the typed-point message of the curve editor.

2026-12-22, from the review of TASK-980: a plan takes keys typed ahead. ':export f<CR><CR>' in one burst does the plan, and so does '<CR>y'. A plan must wait for the typed keys, as paw.ui.ask does with after_typed_ahead.

2026-12-22: the note on typed-ahead keys is done in TASK-997 (a key typed before a plan showed never confirms it). Left: the dry run of a plan that names each removal, and the typed-point message of the curve editor.
<!-- SECTION:NOTES:END -->
