---
id: TASK-995
title: >-
  A project with a broken part opens without it, on a screen that gives the
  reason
status: Done
assignee: []
created_date: '2026-12-22T00:01:00Z'
updated_date: '2026-12-23T13:19:00Z'
labels:
  - agent:builder
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1267000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, item 12. One broken part.json: paw writes one line and exits. There is no way to open the rest of the song. A design first: what is left out, what a save then does with the broken file (never lose it), and what the screen offers.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A project with one part file that cannot be read opens on a screen with the reason, the file and what is lost, and one key opens it without that part
- [x] #2 A save after that keeps the broken file
- [x] #3 The same from the command line and from :e, with one message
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
On main at 8eb50d61fea3e3 (2026-12-23), not pushed. merge-check all passed (Rust 1874/1874, full Lua suite), nix flake check passed (1847/1847), suite plugins freeze sampler interop 8/8. The page names each broken part and <CR> opens the rest; a save, a reload, a recovery and an undo keep its files (tests of session/project/as_folder.rs, tests/safety.lua with the real keys). ADR 0271. Limits: the sends and side-chains of a left-out part, and a broken group with parts in it.
<!-- SECTION:NOTES:END -->
