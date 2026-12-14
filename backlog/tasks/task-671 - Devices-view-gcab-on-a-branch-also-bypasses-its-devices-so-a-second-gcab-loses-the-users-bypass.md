---
id: TASK-671
title: >-
  Devices view: gcab on a branch also bypasses its devices, so a second gcab
  loses the user's bypass
status: Done
assignee: []
created_date: '2026-12-06T16:42:00Z'
updated_date: '2026-12-14T00:20:00Z'
labels:
  - bug
  - agent:worker
milestone: m-25
dependencies: []
priority: medium
ordinal: 939000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
docs/reference/devices-view.md:49 and docs/reference/key-rule.md:23 say gcab mutes branches; the comment at runtime/lua/paw/views/devices_keys.tl:1393 says 'A branch mutes'. The code walks into the branch and bypasses its devices too. Repro: bypass saturation inside a branch, gcab, gcab again: the branch plays again, but the user's bypass of saturation is lost. Found by the review of TASK-668; tests/device_graph_keys.lua:146 (row gcab) now asserts the code's behavior and must change with the fix.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 gcab mutes the branch and leaves the bypass of each device inside it as the user set it
- [ ] #2 A test: bypass a device in a branch, gcab twice, the device is still bypassed; one u undoes each gcab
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
12-13 owner: moved into m-25 by the stability audit.

12-14: merged (review round: a mixed region goes one way; merge check all passed).
<!-- SECTION:NOTES:END -->
