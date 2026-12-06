---
id: TASK-657
title: >-
  paw-mcp: the list of manual pages follows the extensions that the kernel
  loads, and resources.listChanged is true
status: To Do
assignee: []
created_date: '2026-12-06T10:20:00Z'
updated_date: '2026-12-06T19:54:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: medium
ordinal: 925000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
mcpscore 1.34.0 gives 163/166. One lost point is capabilities.resources.listChanged = false (crates/paw-mcp/src/server.rs:93-99). It is false on purpose: the server sends no notifications/resources/list_changed, but the pages of the manual change when the kernel loads or unloads an extension, so a client keeps a stale list after :ext.load or :ext.unload. Make paw-mcp learn of extension load and unload from the kernel (an event on its connection, not a poll on a timer), send notifications/resources/list_changed when the list of pages changes, and declare resources.listChanged = true. tools.listChanged stays false until TASK-376 makes the tool list change; serverInfo.icons waits for an icon.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After :ext.load and :ext.unload of an extension with a manual page, a connected client gets one notifications/resources/list_changed each, and resources/list then shows the new list (a protocol test of paw-mcp)
- [ ] #2 No notification when the list of pages does not change
- [ ] #3 capabilities.resources.listChanged is true; tools/mcpscore.sh gives 164 and the gate (MIN_SCORE) is raised to 164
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
Milestone moved from m-6 to m-18: one lost point of the mcpscore, a polish that does not gate the release.
<!-- SECTION:NOTES:END -->
