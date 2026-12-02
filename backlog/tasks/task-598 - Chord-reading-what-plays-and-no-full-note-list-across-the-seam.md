---
id: TASK-598
title: 'Chord reading: what plays, and no full note list across the seam'
status: Done
assignee: []
created_date: '2026-12-02T08:10:00Z'
updated_date: '2026-12-02T11:31:00Z'
labels:
  - agent:worker
  - m-23
  - perf
milestone: m-23
dependencies: []
ordinal: 866000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of m-23 R2 (2026-12-02). (1) The chord reading, old and new, ignores solo, nested parts, looped clips and takes that do not play; Part::plays(clip) exists and can fix the takes. (2) paw.harmony.notes() sends the full note list across the seam on each call (about 50k tables on the large project; snippet.tl:463,1115): give the callers a range or what they need. (3) HarmonyKey.mode and HarmonyChord.quality are strings: make them Rust enums (ADR 0118 decision 1). (4) The 300-round random-edit test compares the index with a reset of the same code: add stacks, tempo ramps, nests and solo to it.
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
Reported 12-02. Merge held until the test-robustness fixes land (owner gate).

On main in merge 53e43b7439780 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
