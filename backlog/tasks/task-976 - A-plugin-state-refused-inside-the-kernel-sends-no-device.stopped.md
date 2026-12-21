---
id: TASK-976
title: A plugin state refused inside the kernel sends no device.stopped
status: To Do
assignee: []
created_date: '2026-12-21T04:16:00Z'
labels:
  - bug
  - agent:worker
milestone: m-18
dependencies: []
ordinal: 1248000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When paw runs without the plugin sandbox (--no-plugins in the suite), a device whose state is refused fails in the sync (crates/paw-core/src/sync/devices.rs, about line 243), and note_deferred in crates/paw-core/src/session/loading.rs takes the failure with no event. So the open gives no message and no count in 'loading n/m' for that device. The real program loads plugins apart in the sandbox, so users do not meet it now. Found in wave 4 (big projects).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A device whose state is refused in the kernel sends device.stopped with its cause, as in the sandbox
- [ ] #2 A test without the sandbox checks the message and the count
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
