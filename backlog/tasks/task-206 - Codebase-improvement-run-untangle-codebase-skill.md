---
id: TASK-206
title: Codebase improvement run (untangle-codebase skill)
status: To Do
assignee: []
created_date: '2026-11-23T06:04:00Z'
updated_date: '2026-12-22T07:18:00Z'
labels:
  - agent:worker
  - needs-owner
milestone: m-22
dependencies:
  - TASK-670
priority: low
ordinal: 638000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After m-2, m-3, m-10 (its other tickets) and m-12 are finished, run the skill .claude/skills/untangle-codebase over the whole codebase. The skill has disable-model-invocation, so the owner starts it (/untangle-codebase), or the orchestrator follows its steps by hand on the owner's word. Its step 1 asks the owner which additions to do (remove comments that only restate the code; remove tests that would not catch a real bug). Keep to AGENTS.md: paw-gui stays paused, tests stay sealed, at most 6 agents, the orchestrator builds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The owner starts the run (/untangle-codebase) or gives his word for the orchestrator to follow its steps; the answers to its step 1 are in the notes
- [ ] #2 Each part of the run merges with the full Lua suite, the Rust tests and nix flake check passing; paw-gui is not changed
- [ ] #3 The 91 Rust duplicate findings of groma lint (TASK-25) are each fixed or given a reason
- [ ] #4 The notes list what changed in each part, and the docs that name moved files are fixed; Vale reports 0 alerts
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
Board review 2026-11-23: last in m-10. The dependencies are the other m-10 tickets and the epics of m-2 and m-12 that are left; m-3 has no epic, so check that its tickets are Done before the start. Priority low until then.

PO 2026-11-23 (after batch 14): dependencies on TASK-215 and TASK-218 added, so that this run is last in m-10 (owner). TASK-6 is Done.

PO 2026-11-23 (after batch 16): dependencies on TASK-260 (it moved to m-10) and TASK-164 (the last ticket of m-3) added, so that this run stays last.

2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.

2026-12-01: moved to m-10. The roadmap puts this bundle before LOCK, and the rework (m-10, m-16, m-17) ends at LOCK; the owner agreed to move the LOCK tickets into a focus milestone.

Milestone moved from m-10 to m-22: the run removes duplicate code and large files, as m-22 does. The owner must start the run.

12-15 PO: the owner must start this run (see above); it stays out of the sprint.

Owner 2026-12-16: start the run. Step 1 answers: Tests yes (last, after the structure fixes), Comments no (the no-comments rule and its hook already cover it). The orchestrator follows the skill's steps on the owner's word.

12-18: every part U1-U16 is merged (U11 last). Open: AC3 (the 91 Rust duplicate findings of groma lint) needs a recount after a groma rescan; then Done.

2026-12-22 board clean-up: nobody works on it. Every part U1 to U16 is merged. Only criterion 3 is open: count the Rust duplicate findings again after the rescan of TASK-670, then Done.
<!-- SECTION:NOTES:END -->
