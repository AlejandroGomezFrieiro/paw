---
id: TASK-355
title: 'Key layer: each action declares how it joins dot repeat and undo'
status: Done
assignee: []
created_date: '2026-11-24T11:10:00Z'
updated_date: '2026-12-07T04:08:00Z'
labels:
  - agent:builder
  - ux
  - keys
milestone: m-18
dependencies:
  - TASK-513
priority: medium
ordinal: 581000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Idea from modalkit (2026-11-24): its ApplicationAction gives each action a SequenceStatus (Atom, Break, Ignore) for dot repeat, undo grouping and selection memory. In paw, 'one user action is one undo step' and what '.' repeats are conventions in keymap.tl and commands.tl. Make them a declared property of each command and key action (for example repeat = 'atom'|'break'|'ignore', undo = 'own'|'join'|'none'), checked when a command registers, so a test or an agent can list the commands whose undo or repeat is undeclared. Design first (contract change: architecture skill, a proposed ADR), then build. Not a core-model change; it can wait for the foundation tickets.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 DP7: one region module gives the start and the inclusive or exclusive end of a visual selection, for every view and for text buffers (keymap.tl region and textbuf.tl inclusive tables merge). Deepening review candidate 7.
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
2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.

2026-11-30: AC#1 (DP7, one owner of the visual region) is built in SS1 (ADR 0097).

12-06 triage: folded into TASK-641 and TASK-642 (D2b, D2c).

Done through TASK-642: the Joins type (repeats atom|ignore, undo own|inherit) on each binding.
<!-- SECTION:NOTES:END -->
