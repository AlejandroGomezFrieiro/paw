---
id: TASK-436
title: 'Marks and markers become one thing: Neovim-style marks on the song'
status: Done
assignee: []
created_date: '2026-11-29T14:55:00Z'
updated_date: '2026-12-02T14:36:00Z'
labels:
  - agent:builder
  - ux
  - keys
  - design
milestone: m-18
dependencies: []
priority: high
ordinal: 511000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-11-29: there is no need to have both marks (ma, 'a, :delmarks, the jump marks) and markers (g', :marker, g", meta.markers, the ruler row) because they do the same thing. Unify them into Neovim-style marks. Regions stay (a time range), and the paw.marks namespaces of the ruler stay (the drawing layer). Design first: backlog/docs/designs/marks.md and a proposed ADR, then build tickets.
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
Design merged (b6a5bff5, 1f4c5e1f). ADR 0058 accepted. Owner answered all six questions. Build tickets TASK-436.1 to 436.4.

2026-11-29: the design part is done (backlog/docs/designs/marks.md, ADR 0058), but the bundle stays In Progress until its tickets are Done: A (436.1) is Done; B (436.2) and C (436.3) are in progress; D (436.4) is to do.

2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.

On main in merge d8a42f830f71f (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
