---
id: TASK-879
title: ']q from the quickfix window: the second ]q does not go on'
status: Done
assignee: []
created_date: '2026-12-17T10:35:00Z'
updated_date: '2026-12-18T00:08:00Z'
labels:
  - agent:worker
  - bug
  - keys
milestone: m-24
dependencies:
  - TASK-206.9
priority: high
ordinal: 1150000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the GIF scene checks. After the first ]q from the quickfix window, the clip view has the keyboard, and a second ]q does not go to the next item: ] acts as pan on the part and q starts a macro (the status shows q). docs/reference/quickfix.md and keys.md say ]q goes through the list (ADR 0191). Repro headless: :vimgrep /^[CE]$/ clip, :copen, ]q, ]q. The tui-pickers GIF scene uses :cnext as the second step until the fix; restore ]q twice there. Touches keys: start after the untangle part U9 merges.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test with real keys: :vimgrep, :copen, ]q ]q ]q visits three items in order, from the quickfix window and from the clip view
- [x] #2 tui-pickers uses ]q twice again and passes nix run .#gifs -- --check tui-pickers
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
12-18 merged (ac12f25). The fault does not happen on c00ab11 (after the untangle U9 key changes); the new test in tests/qf.lua guards ]q ]q ]q from the list window and from the view; tui-pickers uses ]q twice again (check passes).
<!-- SECTION:NOTES:END -->
