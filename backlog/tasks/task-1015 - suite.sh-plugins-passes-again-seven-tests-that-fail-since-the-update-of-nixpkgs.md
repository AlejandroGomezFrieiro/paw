---
id: TASK-1015
title: >-
  suite.sh plugins passes again: seven tests that fail since the update of
  nixpkgs
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23T20:08:00Z'
updated_date: '2026-12-24T00:29:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
type: bug
ordinal: 1287000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The complete run of suite.sh plugins (2026-12-23) has 7 failures, the same on main 98e223d2551957. The probable cause is the update of nixpkgs (a1ba610add45e5): the test plugins have other versions.
- plugstate, 4 tests of Neural Amp Modeler and TONE3000: PAW_TEST_NAM_MODELS names a folder models/ of the plugin source where BossLSTM-1x16.nam is not found (0 models, want 6).
- plugstate, the impulse response of the LSP convolver: the sound does not change. Check that this is a change of the plugin and not a fault of paw.
- tests/plugin_properties.lua: the first property is "Impulse file 2", want "Impulse file 1" (the order changed).
- interop, "the messages name a file in the home folder with a tilde": the fixture has an LV2 plugin that is there in this tier only, so the message names a loss.
The merge check runs only a part of this tier, so nobody saw it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 tests/tools/suite.sh plugins has no failure
- [x] #2 The report tells, for the convolver, whether the plugin or paw changed
- [x] #3 A missing models folder skips with a reason or fails with one clear message
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Reviewed, in the merge tree wave-10. Convolver: paw was at fault (LV2 properties listed by memory address), not the plugin. A second fault of paw came up when the amp tests ran again: an LV2 worker message could be read in part (write_message published it byte by byte). That this made a render hang is an inference. After the merge, enter the dev shell again: PAW_TEST_NAM_MODELS changed.

Merged on main (2026-12-24). Merge checks, 1893 Rust tests, the complete plugin suite (236 of 236) and nix flake check pass.
<!-- SECTION:NOTES:END -->
