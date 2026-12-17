---
id: TASK-873
title: 'paw-mcp: give each tool an outputSchema from the answer types'
status: To Do
assignee: []
created_date: '2026-12-17T02:07:00Z'
labels:
  - agent:builder
  - mcp
milestone: m-18
dependencies: []
priority: low
ordinal: 1144000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0201 gives each answer of mcp.lua a serde type (crates/paw-mcp/src/answer.rs). MCP lets a tool declare an outputSchema, so a client knows the shape of structuredContent. Derive schemars on the answer types and give each tool its outputSchema. Today structuredContent is the raw answer plus at, name, socket and path. Clients see the change: write an ADR.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each tool lists an outputSchema; structuredContent of each tool validates against it in the protocol tests
- [ ] #2 The ADR is accepted; tools/mcpscore.sh does not drop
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
