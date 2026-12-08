---
id: TASK-709
title: A message on screen does not send the next key to Lua
status: Done
assignee: []
created_date: '2026-12-08T01:58:00Z'
updated_date: '2026-12-08T16:17:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 977000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of TASK-650 steps 1-3. After any message, runtime/lua/paw/ui.tl:1962 sends the next key to Lua so that the message clears. So the first key after a message never runs in the kernel, in the arrange view and in the roll (the bench's first j after Enter is the Lua path). The kernel already knows the message of now (the command row): let the kernel clear it on a key that it runs, so that a message costs no Lua key.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After a message, T.input('j') in the arrange view and in the roll gives 0 key calls, and the message clears as today
- [ ] #2 The message rules that stay (a message that waits for a key, a prompt) keep their tests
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
12-08: the roll half is fixed by TASK-650 step 4c: the kernel clears a roll message at the next key (Messages::clear_at_key, Shared::key_came), with no Lua call. messages.show has no arrange branch, so the arrange half is open; clear_at_key is the tool for it.

12-08: the arrange half had no gap: messages.show marks only roll messages, so outside the roll a message stays until paw.opt.message_time ends, and T.input('j') after it already gives 0 key calls. Decision: keep the time rule outside the roll (one rule for each view would change 8 golden and guide tests that read a message across keys, for example the hint after a second Escape). docs/reference/window.md now says so. A message shown again keeps its mark (Messages::show_again).

On main in merge a6c882d68a8ac (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
