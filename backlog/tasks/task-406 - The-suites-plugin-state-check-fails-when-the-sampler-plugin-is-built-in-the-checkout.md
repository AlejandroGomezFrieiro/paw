---
id: TASK-406
title: >-
  The suite's plugin state check fails when the sampler plugin is built in the
  checkout
status: Done
assignee: []
created_date: '2026-11-26T22:56:00Z'
updated_date: '2026-12-01T07:31:00Z'
labels:
  - tests
  - flaky
  - agent:worker
milestone: m-6
dependencies: []
priority: high
ordinal: 513000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With extensions/sampler/clap/paw-sampler.clap present (a local build, ignored by git), the full suite on main f037d136 fails 3 or 4 parts with 'leaves no state behind / changed: plugins 0 kinds, 1 folders -> 1 kinds, 2 folders' (2026-11-27: extensions/sampler/, tests/attr.lua, tests/scene_parity.lua, once tests/runner.lua; the parts differ between runs). The same commit in a clean worktree (no clap/) passes 185 of 185. Likely cause: the sampler extension adds its plugin folder at load (extensions/sampler/init.lua:11, paw.plugins.add_dir), and the scan registers the kind after the 'plugins' snapshot of tests/suite.lua:1209 is taken, so the check sees the kind and a folder appear during the part. Find the cause, then make the suite wait for the scan (or take the snapshot after it), so the suite passes with and without the built plugin. A test that builds or copies the plugin into a scratch checkout keeps it from coming back.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With the sampler plugin built in the checkout, the full suite passes
- [ ] #2 The suite passes without the plugin, as now
- [ ] #3 A test or a check covers the case with the plugin present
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
2026-12-01: agent spawned.

2026-12-01: reported, ACs met (cause: the check ran before the runner unloaded test-loaded extensions; full suite 220 with the sampler built; a fixture test fails on the old code). Merge queue.

On main in merge 431afecbc613 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
