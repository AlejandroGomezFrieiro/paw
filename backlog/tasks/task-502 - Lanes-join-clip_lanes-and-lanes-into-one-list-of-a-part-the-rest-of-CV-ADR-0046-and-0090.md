---
id: TASK-502
title: >-
  Lanes: join clip_lanes and lanes into one list of a part (the rest of CV, ADR
  0046 and 0090)
status: Done
assignee: []
created_date: '2026-11-30T16:58:00Z'
updated_date: '2026-11-30T19:20:00Z'
labels:
  - agent:builder
milestone: m-17
dependencies:
  - TASK-315
priority: high
ordinal: 770000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
CV (ADR 0090) made automation lanes of kind curve and state but kept Part.clip_lanes beside Part.lanes. ADR 0046 expects one list, lanes, of every kind: in Rust, the JSON of a part, part.changed and paw.api.part_get. It renames a field of the API, so it lands before the API lock. Also: the part graph text and the :graph buffer print lane wires (devices.chain already keeps them).
<!-- SECTION:DESCRIPTION:END -->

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
2026-11-30: builder started.

2026-11-30: reported; ADR 0093 proposed. Decided: part_get stays small; moving a lane wire through the text waits (m-18). In review.

2026-11-30: review: fix first (new derived clip lanes appended below curve lanes; docs line; rename clash check; state-port test). Sent back.

On main in merge 26e6b4266e36 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
