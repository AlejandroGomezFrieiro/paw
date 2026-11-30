---
id: TASK-446
title: >-
  Devices graph taps: a tap has no latency delay, the master chain in :keys, and
  key=@ in chain text
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-11-30T22:10:00Z'
labels:
  - agent:builder
  - keys
milestone: m-16
dependencies:
  - TASK-286
priority: low
ordinal: 710000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups of taps and :keys (G8a). 1. A tap does not delay for latency, and docs limits.md says so. Decide: add the delay, or keep the limit and say why. 2. :keys does not reach the master chain. 3. key=@ in chain text needs devices.chain wired to the key layer.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The tap latency is decided, with a test of the chosen behavior, and limits.md is true
- [ ] #2 The master chain can be given keys with :keys, with a test with real keys
- [ ] #3 key=@ in chain text works once devices.chain is wired, with a test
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
Decision 2026-11-29: keep the limit in limits.md (a tap has no latency delay) until MX-3 (312.3) lands, because the graph plan changes how latency is handled. Then decide again.

2026-11-30 PO: MX-3 has landed (devices.chain holds the whole part graph, ADR 0077), so the decision of 2026-11-29 can be made now. The builder decides the tap latency against the graph plan and says it in the report. MX-4 is in flight and touches the same graph code: start after it merges.

2026-11-30: worker started.

2026-11-30: done (taps delayed by the latency they skip; :keys of master tested; key=@ in the part text). In review.

2026-11-30: review: merge (soft items in m-18). Merges after PR8.

On main in merge 646dacf003fd (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
