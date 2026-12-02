---
id: TASK-608
title: >-
  A loop shorter than the floor is refused, the engine bounds repeats, and the
  boundary walk tries tiny numbers
status: Done
assignee: []
created_date: '2026-12-02T10:53:00Z'
updated_date: '2026-12-02T11:57:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 876000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the review of TASK-598 (12-02). clip_set accepts any loop_length above 0; the floor 1e-6 is only in check_range (model.rs) when a project is read. sync/clips.rs compile walks repeats() with no bound: a clip of 1e6 beats with a tiny loop gives about 1e12 repeats, on the engine side. tests/api_boundary.lua gives huge and negative numbers, never a tiny positive one, so the walk did not find it. The chord reading bounds its repeats since TASK-598.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 clip_set and clip_add refuse a loop_length under the floor of check_range, with an error that names the field
- [ ] #2 The compile of a clip's events reads a bounded number of repeats
- [ ] #3 The wrong values of the walk in tests/api_boundary.lua include tiny positive numbers (for example 1e-300 and 1e-9)
- [ ] #4 The full suite passes under the memory cap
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
On main in merge c507e2f7c9bbb (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
