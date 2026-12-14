---
id: TASK-780
title: >-
  The raw sends of the engine handle refuse a handle whose outbox waits, and the
  outbox tick has a test
status: Done
assignee: []
created_date: '2026-12-13T10:25:00Z'
updated_date: '2026-12-14T01:32:00Z'
labels:
  - agent:worker
  - engine
milestone: m-25
dependencies: []
priority: low
ordinal: 1035000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the full engine queue work (12-13). EngineHandle::try_send and send_while (crates/paw-engine/src/engine/handle.rs) push straight into the queue and skip the outbox; no live path mixes them with send today (offline.rs and render.rs use their own handles). Make the misuse impossible or loud (a debug_assert on an empty outbox, or one send path), and add a test that the session asks for the frame tick while messages wait and not when the outbox is empty (session/engine.rs engine_outbox_agenda).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A message from try_send or send_while can never overtake a waiting message
- [ ] #2 A test covers the tick with and without waiting messages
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

Do together with TASK-779 in one worker branch.

12-14: merged (review OK; merge check all passed).
<!-- SECTION:NOTES:END -->
