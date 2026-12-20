---
id: TASK-962
title: utau sings what it shows, and touch by keys rides
status: Done
assignee: []
created_date: '2026-12-20T11:31:00Z'
updated_date: '2026-12-20T16:33:00Z'
labels:
  - agent:builder
  - utau
  - automation
milestone: m-25
dependencies: []
priority: high
ordinal: 1234000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of the utau part of the sections-tempo-utau design and ADR 0238. Design: backlog/docs/designs/sections-tempo-utau.md part 5, steps 10 to 18 (engine protocol 1.1, phonemes only when up to date, fallback, the version check; the language clues; the pager of phonemizers; the start noise; utau commands on the selection; render errors with the note, alias and oto line; the probe of English phonemizers; the audio that always arrives) and 19 to 21 (the touch ride, the base value after a pass, the fader shows the lane), with the pages of step 22 for these. Do utau first, touch second.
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
On main in merge acabe9e4297ded (2026-12-20), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
