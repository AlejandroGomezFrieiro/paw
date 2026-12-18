---
id: TASK-856
title: Keep the onsets of a file by its hash
status: To Do
assignee: []
created_date: '2026-12-16T05:08:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 1111000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the onset and tempo measurement: a view that shows the onsets of a sound measures it again each time it opens. Keep the onsets of a file by its source hash (model::SourceHash), as other derived data of a file is kept, so the audio clip view reads them at once.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Lua test: a second measurement of the same file reads the kept onsets and starts no job
- [ ] #2 A change of the file (another hash) measures again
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
