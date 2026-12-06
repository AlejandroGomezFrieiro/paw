---
id: TASK-672
title: 'paw protocol: a typed error code when the kernel went away, not a matched text'
status: To Do
assignee: []
created_date: '2026-12-06T16:42:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: low
ordinal: 940000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-667 made paw-mcp tell a kernel that is quitting from its answer 'the kernel went away' (paw-core rpc/server.rs:450), matched as text through one const in paw-proto. A text match is weak: a Lua error with the same text also matches. Give the protocol a typed error code (for example error.code = 'kernel_gone') and match on it. This changes a protocol message: it needs an ADR.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The kernel's answer after its loop ended has a typed code; paw-mcp and paw-proto match the code, not the text
- [ ] #2 An ADR records the error codes of the protocol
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
