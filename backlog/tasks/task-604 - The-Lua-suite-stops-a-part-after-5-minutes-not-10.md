---
id: TASK-604
title: The Lua suite stops a part after 5 minutes, not 10
status: Done
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-02T11:57:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 872000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The worst healthy part takes about 150 s under load; the limit of 10 min gave a runaway 7 more minutes to grow.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The nextest profiles lua and lua-one stop a part after 5 minutes;The full suite passes 3 times under load with the new limit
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
On main in merge c69a341f06291 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
