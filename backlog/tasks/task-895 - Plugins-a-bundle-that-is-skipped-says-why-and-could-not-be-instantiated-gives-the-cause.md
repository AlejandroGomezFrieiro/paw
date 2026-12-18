---
id: TASK-895
title: >-
  Plugins: a bundle that is skipped says why, and 'could not be instantiated'
  gives the cause
status: Done
assignee: []
created_date: '2026-12-18T13:03:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:worker
  - plugins
  - feedback
milestone: m-25
dependencies: []
priority: medium
ordinal: 1167000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in a user evaluation of 2026-12-18: an agent made a 51-part song with real plugins as a musician. (1) MT-PowerDrumKit (a VST3 in a folder whose layout paw does not read) was missing from the plugin list with no message; the user lost time to find why. (2) Dragonfly Plate Reverb (LV2) gave 'could not be loaded: the plugin could not be instantiated'; only :log showed the cause, a library that needs GLIBC_2.44. A plugin that is skipped at the scan and a plugin that fails to load must give the cause in the message, and :checkhealth or the plugin list must show skipped bundles.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: a bundle with a layout paw does not load is listed as skipped with the reason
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
Evaluation items: MT-PowerDrumKit not found with no message; GxCabinet and Dragonfly say only 'could not be instantiated' where the cause is a missing GLIBC version.

Merged 2026-12-18 with the evaluation fixes (owner: merge without the flake check to start the second evaluation).
<!-- SECTION:NOTES:END -->
