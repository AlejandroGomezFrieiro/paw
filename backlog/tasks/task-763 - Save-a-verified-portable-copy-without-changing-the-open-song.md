---
id: TASK-763
title: Save a verified portable copy without changing the open song
status: In Progress
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-17T07:46:00Z'
labels:
  - agent:builder
  - terminal-first
  - portability
milestone: m-25
dependencies: []
references:
  - runtime/lua/paw/media.tl
  - docs/reference/project-files.md
  - tests/media.lua
  - tests/guides_projects.lua
priority: medium
ordinal: 800
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Offer :pack with a destination and a picker. Reuse the collection rules on a separate snapshot. Name dependencies that cannot travel. Keep normal linked imports and :collect unchanged.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Before writing, show external parts, chains, clips, audio, missing files, required bytes and plugins. Warn about external files on save without a blocking prompt each time.
- [ ] #2 Include unsaved edits, nested parts and kept results. Handle equal file names and repeated sources. Never copy installed plugins. Report unresolved dependencies and do not claim the copy is complete.
- [ ] #3 Reopen the staged folder offline with the originals unavailable. Verify references and compare the rendered signal of a self contained fixture before publishing.
- [ ] #4 Esc, an existing destination, a full disk or verification failure cannot alter the source, undo history or destination. Show progress and document the keys.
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
