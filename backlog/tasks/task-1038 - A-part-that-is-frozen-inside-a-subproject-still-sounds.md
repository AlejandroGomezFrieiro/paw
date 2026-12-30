---
id: TASK-1038
title: A part that is frozen inside a subproject still sounds
status: Done
assignee: []
created_date: '2026-12-25T03:26:00Z'
updated_date: '2026-12-30T20:25:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1310000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen in a run by a builder (2026-12-25) on the branch of the time in a subproject: :freeze of a part inside a subproject makes it silent, peak 0.18 before and 0 after. The rule of a part freeze was not changed there, so main probably has it too: check. A bounce in a subproject had the same fault and is fixed in that branch.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A run on main shows the case
- [ ] #2 A frozen part in a subproject sounds as before the freeze, compared in a render, with an own tempo, an offset, a nested block and two blocks of one subproject
- [ ] #3 Unfreeze and u bring the part back as it was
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
Confirmed on main b84306178ca8d2 by the reviewer (2026-12-25): silent with an own tempo and without.

Stopped at the owner's request (2026-12-25), unfinished and not reviewed. The work is not committed, in the worktree task-1038 (branch task-1038-freeze-in-subproject), with a copy in .orchestrator/wip/TASK-1038.patch (base 47405ee171f7b7). A draft of ADR 0285 is in .orchestrator/pending-arch. The helper said is in two test files, which the commit hook refuses.

On main in merge 9fe24e2cf3e20c (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
