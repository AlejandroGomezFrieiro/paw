---
id: TASK-1003
title: ':utau.export always fails, and no gate runs the tests that show it'
status: Done
assignee: []
created_date: '2026-12-22T08:33:00Z'
updated_date: '2026-12-23T13:19:00Z'
labels:
  - agent:worker
milestone: m-28
dependencies: []
priority: high
ordinal: 1275000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the builder of TASK-981, read and confirmed on 2026-12-22. extensions/utau/lua/utau/export.lua:95 reads desc.parts, but M.describe gives desc.tracks, so each export to .ustx, .ust or .mid raises. The release-tier tests of utau stop there, and two more fail for other reasons ('opening in OpenUtau', 'projects import'), also with an older engine. They run only where an engine is installed, so no gate shows them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 :utau.export writes a .ustx, a .ust and a .mid of a song with two vocal parts, and says so in one line
- [ ] #2 A test in the normal suite, with the fake engine, fails when the table and its reader disagree
- [ ] #3 The two other release-tier tests pass with the engine of nix build .#utau-engine, or the cause of each is named
- [ ] #4 A check that has the engine runs these tests, and a run without it says that it skipped them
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
On main in merge 2f877196a62df6 (2026-12-23), set Done by tools/board-sync.sh.

On main at 8eb50d61fea3e3 (2026-12-23), not pushed. merge-check all passed (Rust 1874/1874, full Lua suite), nix flake check passed (1847/1847), suite plugins freeze sampler interop 8/8.
<!-- SECTION:NOTES:END -->
