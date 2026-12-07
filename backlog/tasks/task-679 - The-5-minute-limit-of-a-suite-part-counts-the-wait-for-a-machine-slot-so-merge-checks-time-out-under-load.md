---
id: TASK-679
title: >-
  The 5-minute limit of a suite part counts the wait for a machine slot, so
  merge checks time out under load
status: Done
assignee: []
created_date: '2026-12-06T23:52:00Z'
updated_date: '2026-12-07T00:52:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 947000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-07: with several suites running at once (agents and merge checks, load average 24-35 on 24 cores), guides_render, guides_screen and nest time out at 300 s in the full suite, on main's code as well as on branches. Each part takes one of the 4 machine-wide slots (PAW_SUITE_SLOTS, /tmp/paw-suite-locks) inside the test, so the wait for a slot counts inside nextest's slow-timeout (60 s x 5). The same parts pass at 77-250 s when the load is lower. A failing check blocks a merge, so this blocks every merge under load.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The limit of a part counts only the time after its paw has a slot (the wait for a slot is not inside the limit), and a part that waits says how long it waited
- [ ] #2 A test of the harness: a part whose slot is held by another process for longer than the limit does not time out for the wait, and a part that runs past the limit after it has its slot still fails
- [ ] #3 The parts over 60 s in the suite output (guides_render, guides_screen, guides_projects, nest, unsaved, project_folder) are named with their CPU time per part, so the heavy ones can be split in a follow-up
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
On main in merge 38f9a4000ef84 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
