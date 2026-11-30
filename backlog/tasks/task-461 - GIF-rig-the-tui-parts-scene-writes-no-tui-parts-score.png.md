---
id: TASK-461
title: 'GIF rig: the tui-parts scene writes no tui-parts-score.png'
status: Done
assignee: []
created_date: '2026-11-29T23:37:00Z'
updated_date: '2026-11-30T05:57:00Z'
labels:
  - bug
  - agent:worker
milestone: m-15
dependencies: []
ordinal: 725000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
VHS wrote no tui-parts-score.png when the scene tui-parts.sh runs (nix run .#gifs). It fails the same way on main without the notation change of TASK-441, so the fault is older. Find the cause in the scene or the rig and make the image again.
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
2026-11-30: a worker fixes TASK-461 and TASK-457 on branch task-461-gif-rig-and-export-plan.

2026-11-30 report: fixed on branch task-461-gif-rig-and-export-plan (461: the rig shows a stills-only scene before its first shot, tui-parts-score.png remade; 457: the plan cuts the file path from its start, golden test with a 100-character folder). Orchestrator read the diff; merged in the scratch tree, merge checks run.

On main in merge b852d52a72 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (b852d52a72) with TASK-457; merge checks passed.
<!-- SECTION:NOTES:END -->
