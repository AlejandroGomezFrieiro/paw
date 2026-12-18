---
id: TASK-871
title: apidoc reads the define! functions from paw.api.api_reference
status: To Do
assignee: []
created_date: '2026-12-16T20:26:00Z'
labels:
  - agent:worker
  - apidoc
milestone: m-18
dependencies: []
priority: low
ordinal: 1139000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0198 gives paw.api.api_reference, which lists each function of functions! and define! with its call and doc. tools/apidoc still parses define! from the Rust source (tools/apidoc/read/rust.tl). Give the reference entries the argument pattern and types, and remove that parse.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tools/apidoc reads the define! entries from the kernel; the parse of define! in tools/apidoc/read/rust.tl is gone; the apidoc check passes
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
