---
id: TASK-532
title: >-
  Lane heads B6: the heads of curve, tempo and the nest return row through
  paw.heads
status: Done
assignee: []
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T06:18:00Z'
labels:
  - agent:builder
milestone: m-10
dependencies: []
priority: high
ordinal: 800000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The lane heads that lane-heads.md gives to bundle B6 (rows of curve, tempo and the nest return row; see backlog/docs/designs/lane-heads.md, the B6 rows). The header halves of draw_lane_row and draw_tempo_row leave arrange.tl and draw through paw.heads, as the clips now draw through the look of their kind.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The curve lane, the tempo lane and the nest return row draw their heads through paw.heads, the API that extensions use
- [ ] #2 No header drawing of these rows is left in arrange.tl
- [ ] #3 The golden screens pass with no bless
- [ ] #4 A test shows a built-in head and a head of an extension draw by the same path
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
2026-12-01: builder spawned, based on the TASK-313 branch.

2026-12-01: reported, ACs met (full suite 220, new golden of lane heads, extension head test). Sent back: find the cause of a second '120 bpm' that shows at times, and the redraw bench.

2026-12-01: round 2: the second 120 bpm is the status line (not a bug); the test compares head cells with golden screens; a per-frame kernel call found by the bench is kept per part. Bench p50 same as main within noise. Merge queue after 453.

On main in merge 805befaf3d12 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
