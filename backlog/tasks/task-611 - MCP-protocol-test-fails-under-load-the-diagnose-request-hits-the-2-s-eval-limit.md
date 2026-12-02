---
id: TASK-611
title: >-
  MCP protocol test fails under load: the diagnose request hits the 2 s eval
  limit
status: Done
assignee: []
created_date: '2026-12-02T13:58:00Z'
updated_date: '2026-12-02T14:36:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 879000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-02 in a merge check under load (the release gate ran beside it): paw-mcp::protocol an_agent_composes_with_json_ids_marks_and_one_step_batches failed at crates/paw-mcp/tests/protocol.rs:684. diagnose: the request eval ran for more than 2 s without returning, and was stopped (diagnose took 4455 ms). The result depends on the load of the machine: a wall-clock limit in the product decides the test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test does not depend on time or load: the limit of a request is given by the test (an option of the server, or a clock that the test drives), or the test does not go through the wall-clock limit
- [ ] #2 Find why diagnose takes seconds: if it does work that a musician would wait for, make it cheaper or say so
- [ ] #3 The test passes 50 times beside a build (cargo nextest run --retries 0 in a loop)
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
Cause: the measure kernel call (diagnose with measure: true) was not in the list of kernel waits that do not count against the Lua limit (runtime/lua/paw/limit.tl); render was. Fix adds measure. Sent back 12-02: its new live test used a 20 ms wall-clock limit.

On main in merge c4bfd65075f74 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
