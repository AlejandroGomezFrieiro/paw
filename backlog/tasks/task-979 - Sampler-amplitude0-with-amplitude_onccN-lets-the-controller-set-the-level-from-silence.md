---
id: TASK-979
title: >-
  Sampler: amplitude=0 with amplitude_onccN lets the controller set the level
  from silence
status: Done
assignee: []
created_date: '2026-12-21T17:35:00Z'
updated_date: '2026-12-21T17:47:00Z'
labels:
  - agent:worker
dependencies: []
priority: high
ordinal: 1251000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision 2026-12-21 (was an open question of TASK-968): a region with amplitude=0 and an amplitude_onccN controller is not muted for good; the controller sets the level, from silence to full as the CC rises. sfizz multiplies, so amplitude=0 stays silent there; paw now normalizes the base to the default 1.0 when an Amplitude-target mod exists (formats/sfz.rs build_region), so chunk_gain's multiplier (1-depth/100 + x*depth/100) sweeps silence to full. amplitude=0 with no amplitude controller still mutes and warns at its line. Updates: sfz.rs (build_region, warn_muted loses the scaled_by branch, Muted loses scaled_by), the unit test amplitude_zero_is_a_warning_at_its_line, extensions/sampler/tests.lua, README.md.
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
On main in merge e96b9b26ecac25 (2026-12-21), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
