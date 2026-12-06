---
id: TASK-635
title: >-
  Main is red: the screen test of a terminal that does not say its colours fails
  in nix flake check
status: Done
assignee: []
created_date: '2026-12-06T07:56:00Z'
updated_date: '2026-12-06T09:42:00Z'
labels:
  - agent:worker
milestone: m-6
dependencies: []
priority: high
ordinal: 903000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-630 merged without the merge checks. nix flake check on main 5538cb1 fails one test: paw-tui::screen a_terminal_that_does_not_say_its_colours_shows_its_own_background_and_termpalette_flips_to_paws (crates/paw-tui/tests/screen.rs:276, 'the chrome in paw's tint, as the terminal said no colours'). The output shows the OSC 10/11/4 queries but not paw's tint. Find out why it fails in the nix build sandbox (no TERM/COLORTERM? timing of the probe answer? a deadline on the probe?) and fix the cause, product or test. No time in the test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 nix flake check passes on the branch
- [ ] #2 The test passes under suite.sh and in the nix build, 20 times in a row, shuffled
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
On main in merge ba91f444b5b5e (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
