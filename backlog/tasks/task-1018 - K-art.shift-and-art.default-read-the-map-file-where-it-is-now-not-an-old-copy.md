---
id: TASK-1018
title: >-
  K, :art.shift and :art.default read the map file where it is now, not an old
  copy
status: To Do
assignee: []
created_date: '2026-12-23T22:18:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
type: bug
ordinal: 1290000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from TASK-1012 (2026-12-24). articulations.map_of and set_shift read info.file first. A bundled map moves with each version of paw, so while the old folder is on the disk they read the old copy: K describes the old map, and :art.shift and :art.default send the old map again. The reverse also occurs: :art.shift on a part whose file changed takes the new content of the file with no word. Use the lookup of articulations/stale.tl (follow) in one place. Also check that entering a subproject does not repeat the line of the old maps.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 K, :art.shift and :art.default use the same map as a new bind
- [ ] #2 :art.shift on a part with an old map says that it also takes the new file, or keeps the old content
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
