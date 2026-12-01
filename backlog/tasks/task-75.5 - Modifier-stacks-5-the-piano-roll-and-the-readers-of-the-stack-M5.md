---
id: TASK-75.5
title: 'Modifier stacks 5: the piano roll and the readers of the stack (M5)'
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-12-01T11:10:00Z'
labels:
  - nondestructive
  - midi
  - ux
  - bundle
  - agent:builder
milestone: m-10
dependencies:
  - TASK-75.4
  - TASK-307
references:
  - architecture/decisions/0022-modifier-stack-ux.md
parent_task_id: TASK-75
priority: medium
ordinal: 543000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle M5 of backlog/docs/designs/architecture-plan.md V2.11 (phase 5). The piano roll shows the source notes as ink and the result as ghosts; \m swaps (ADR 0022). It builds the design of the PR bundle. The other readers (export, the score, the language servers) read the result or the source as the design says.

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On a part with one clip lane, the stack panel reaches the lane stack (for example on the part row when the cursor is on no clip)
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
2026-11-29: TASK-425 (PR5) is the user interface of M5: backlog/docs/designs/piano-roll.md part 10 "Modifier stacks: ink and ghosts".

2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.

2026-12-01: moved to m-10. The roadmap puts this bundle before LOCK, and the rework (m-10, m-16, m-17) ends at LOCK; the owner agreed to move the LOCK tickets into a focus milestone.

2026-12-01: agent spawned.

2026-12-01: reported; AC1 met plus AC2-AC9 of the report (clip_played, exports write the result, chord names and servers read it, server fix refused on a stack that changes notes, bench under budget). ADR 0112 proposed. Decided: refuse server fixes for now; :export defaults to notes=played. Merge after TASK-75.4, full suite.

On main in merge 4d103aa3c80a7 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
