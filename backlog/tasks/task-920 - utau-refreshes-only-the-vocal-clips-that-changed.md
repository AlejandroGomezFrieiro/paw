---
id: TASK-920
title: utau refreshes only the vocal clips that changed
status: Done
assignee: []
created_date: '2026-12-18T16:45:00Z'
updated_date: '2026-12-18T19:57:00Z'
labels:
  - agent:builder
  - utau
milestone: m-25
dependencies: []
priority: medium
ordinal: 1192000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left over from the fixes of the user evaluation of 2026-12-18. problems.refresh reads every vocal clip of every vocal part on each sync. Read only the clips that changed.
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
Merged 2026-12-18.
<!-- SECTION:NOTES:END -->
