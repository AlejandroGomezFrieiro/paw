---
id: TASK-684
title: >-
  The second-value keys [ and ] wait or act at once when a longer binding such
  as ]g exists
status: To Do
assignee: []
created_date: '2026-12-07T03:42:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
ordinal: 952000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the Rust operators: in the arrange view ]z ran the eager ] (pan, second value) and then took it back with an undo when z came, which makes an edit and its undo for a key that only changes the view. The Vim rule (] waits timeoutlen when a longer binding exists) was tried, but ]g, ]q and ]l are global, so every [ and ] would wait 800 ms in every view, and [ ] are the second-value keys of the key rule. Owner question: which design? Options: (a) eager ] with a preview that is not an edit until the next key or the timeout ends (no undo step, no change events if dropped); (b) the Vim wait with a short timeout for [ ] only; (c) move ]g ]q ]l to other keys so [ ] never wait; (d) keep today's eager run and take-back, but with no change events.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The owner's choice is recorded in the ticket and an ADR
- [ ] #2 A real-key test: ] alone changes the second value with no wait; ]g (or its new key) still works; ]z with no listener gives 0 change events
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
