---
id: TASK-481
title: 'Takes: the take commands and keys act on every clip of a visual selection'
status: Done
assignee: []
created_date: '2026-11-30T14:30:00Z'
updated_date: '2026-11-30T15:20:00Z'
labels:
  - agent:worker
  - ux
milestone: m-10
dependencies: []
priority: high
ordinal: 749000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner, 2026-11-30, from a real project: select several clips with takes in visual mode and confirm the choice for all of them at once. Today :take.keep, :take.remove, :take.list, ]t and [t act only on the clip under the cursor (need_clip in runtime/lua/paw/takes.tl), and :take N over a selection comps only on the cursor part (selected_stretch). The user has to run the command clip by clip.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In visual mode (charwise, linewise and blockwise, across parts), :take.keep keeps the playing take of every selected clip with takes; :take.remove, :take N, :take next/prev, ]t and [t act on each of them; clips without takes are skipped. One undo step, and a message that counts the clips (e.g. kept the playing take of 5 clips). Evidence: real-key tests with u
- [ ] #2 :take N over a selection that spans several parts comps take N in each of those parts over the stretch. Evidence: a real-key test
- [ ] #3 A take lane selection (rows of take lanes) works the same. Evidence: a real-key test
- [ ] #4 Docs: keys.md, the takes how-to and the command help say it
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
2026-11-30: a worker takes it on branch task-481-takes-over-selection.

2026-11-30 review: merge (no hard findings). Soft: 'played the previous take of' wording; a test of a pointer-made clips selection then :take 2; u after :take.list over a selection. Merge checks run.

On main in merge 49d6155f1299 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
