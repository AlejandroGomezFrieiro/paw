---
id: TASK-474
title: >-
  Repository split: notation as an independent terminal tool that paw uses as an
  extension
status: To Do
assignee: []
created_date: '2026-11-30T12:50:00Z'
updated_date: '2026-12-13T13:30:00Z'
labels:
  - agent:builder
  - repo-split
milestone: m-26
dependencies:
  - TASK-135
priority: low
ordinal: 741000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner, 2026-11-30: the notation viewer and editor becomes an independent tool in its own repository. A user can view and edit a score in the terminal without paw; paw uses it and plugs it in as an extension for its notation view. Split rule (2026-11-30): the tool's core and its own front end do not depend on paw, so they can start in their own repository before the API lock; only the paw adapter waits for the lock. The owner makes the repository and pushes; agents prepare the move on a branch. Design first: TASK-135 (core, front end, paw adapter).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The tool runs alone: open, view and edit a score in the terminal with no paw installed, with its own tests and CI in its own repository
- [ ] #2 paw takes the tool by a tagged version (flake input or crate version), its notation view is a thin adapter, MIDI in lanes stays the truth, and the full suite passes
- [ ] #3 The git history of the notation code is kept, and docs/reference/source-tree.md, the READMEs and the how-to pages point to the new place
- [ ] #4 A page says how to change paw and the tool together (a local override of the flake input)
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
12-13 owner: m-18 split; far work moves to m-26 (Leaves).
<!-- SECTION:NOTES:END -->
