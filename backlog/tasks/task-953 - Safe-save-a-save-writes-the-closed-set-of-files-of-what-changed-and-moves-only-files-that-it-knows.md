---
id: TASK-953
title: >-
  Safe save: a save writes the closed set of files of what changed, and moves
  only files that it knows
status: In Progress
assignee: []
created_date: '2026-12-20T07:44:00Z'
updated_date: '2026-12-20T08:12:00Z'
labels:
  - agent:builder
  - project
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1225000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADR 0230 (architecture/decisions/0230-*). Design: backlog/docs/designs/load-and-save.md part 5, steps 2, 3 and 4 (F1 parent_file and files_to_save with the property test and the :w message; F3 and F4 the order of renames and the unused/ message; F2 known paths, orphan lane folders listed at open with an adopt fix). This fixes the data loss of the symphonic review [B6]: :w in one piano roll wrote another part's new files without its part.json. <C-s> does not save (owner).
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
