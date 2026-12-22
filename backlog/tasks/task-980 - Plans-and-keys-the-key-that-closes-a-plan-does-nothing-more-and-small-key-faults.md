---
id: TASK-980
title: >-
  Plans and keys: the key that closes a plan does nothing more, and small key
  faults
status: Done
assignee: []
created_date: '2026-12-21T21:59:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - bug
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: high
ordinal: 1252000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fifth song review, section 4 (the problem number in brackets).
1. [2] A plan says 'another key closes it' and 'nothing changed', and then the key also runs: x on a save plan deleted a clip of 6 notes and two automation lanes. Cause: plan_key in runtime/lua/paw/views/cmdline.tl gives each key that is not in BACK to paw.keymap.normal. The closing key must be consumed, as a prompt of Vim consumes it. Only ':' still opens the command line, and the Enter of a typed command never does the plan. The rule covers each user of paw.ui.plan_key (exports, text buffers). Fix the doc comment, the tests in tests/typed_ahead.lua and the pages that tell the old rule.
2. [8] gc in the inspector does nothing: the key line says 'gc bypass', but gcc and gcw on a device do nothing and say nothing. It bypasses the device and says so.
3. [6] '.' after a start repeats the last step of an earlier session with no word. It must not reach into an earlier session.
4. [12] In the roll, 30| and :33 past the end of the clip stop at its end with no word: say so. :q in the curve editor leaves NORMAL textbuf over the piano roll: go back to the view before it.
5. [7] 'paw ctl version' gives 'attempt to call local call (init.tl:755)': one clear line.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A key that closes a plan changes nothing in the song and runs no command, except ':' which opens the command line; a test with the real keys presses x on a save plan over a clip and the clip stays
- [ ] #2 gc in the inspector bypasses the device under the cursor and says what it did; a test with the real keys shows it
- [ ] #3 '.' in a new session with no change made says that there is nothing to repeat
- [ ] #4 Items 4 and 5 each have a test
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
2026-12-22: on main with waves 6 and 7 (merge checks, the Nix check and the sampler plugin tests passed).
<!-- SECTION:NOTES:END -->
