---
id: TASK-75.4
title: >-
  Modifier stacks 4: the stack panel, :clip.recipe as chain text, lane stacks
  (M4)
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-12-01T10:55:00Z'
labels:
  - nondestructive
  - midi
  - bundle
  - agent:builder
milestone: m-10
dependencies:
  - TASK-75.2
  - TASK-75.3
  - TASK-283
  - TASK-309
references:
  - architecture/decisions/0022-modifier-stack-ux.md
  - architecture/decisions/0012-generic-chain-language.md
parent_task_id: TASK-75
priority: medium
ordinal: 542000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle M4 of backlog/docs/designs/architecture-plan.md V2.11 (phase 4). The stack panel (<Space>cs, the inspector rows of the devices view), <Space>ca and <Space>cA, \a and \t (ADR 0022). :clip.recipe is chain-language text, off disables an entry, :w is one undo step. The lane stack runs after the stack of each clip (ADR 0026, LA gives the field).

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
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
Lane heads: the piece stack (design: backlog/docs/designs/lane-heads.md)

2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.

2026-12-01: moved to m-10. The roadmap puts this bundle before LOCK, and the rework (m-10, m-16, m-17) ends at LOCK; the owner agreed to move the LOCK tickets into a focus milestone.

2026-12-01: agent spawned.

2026-12-01: reported, 12 of 13 criteria met (\t waits for M6); full suite 221; ADR 0110 proposed. Decided: + - double or halve a note value; the lane stack of a one-lane part goes to M5. Merge queue after TASK-388.

On main in merge 3d177851ee904 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
