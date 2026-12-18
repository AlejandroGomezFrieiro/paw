---
id: TASK-931
title: >-
  Touch automation from keys writes no lane, and keys typed while busy run late
  with no sign
status: To Do
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-18T23:09:00Z'
labels:
  - agent:builder
  - automation
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1203000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, session 19. :automation touch on Lead Oct, play, + three times, - five times, stop: the fader moved from -10 to -12 dB, but no volume lane was written (K shows lanes Notes, header keeps T). The how-to says the keyboard writes in touch mode. A pass writes points in a lane, one undo step. Also the stop key ran 20 s late; in session 18 two u and a command typed at 21:15:00 ran at 21:15:52 with nothing on screen to say they waited (ADR 0217 known limits): show that keys wait, and find why they wait 50 s.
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
review-2: on a fast pass the stop key makes a second undo step; one step per pass, including the stop.
<!-- SECTION:NOTES:END -->
