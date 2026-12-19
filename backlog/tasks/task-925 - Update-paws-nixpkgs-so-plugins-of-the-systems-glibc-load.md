---
id: TASK-925
title: Update paw's nixpkgs so plugins of the system's glibc load
status: Done
assignee: []
created_date: '2026-12-18T20:58:00Z'
updated_date: '2026-12-19T07:33:00Z'
labels:
  - agent:worker
  - nix
milestone: m-25
dependencies: []
priority: high
ordinal: 1197000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
paw's flake.lock nixpkgs has glibc 2.42; the system (nixos-26.11) has 2.44, so LV2 plugins from the system profile (GxCabinet and other guitarix plugins) fail: version GLIBC_2.44 not found. Update the lock; run the full checks.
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
The flake check failed on the new clippy: chunks_exact with a constant size (paw-proto monitor.rs:57 and :111), and maybe more lints in other crates.

Merged with the owner's approval; the merge check's clippy step ran the old toolchain, the flake check and the new clippy passed.
<!-- SECTION:NOTES:END -->
