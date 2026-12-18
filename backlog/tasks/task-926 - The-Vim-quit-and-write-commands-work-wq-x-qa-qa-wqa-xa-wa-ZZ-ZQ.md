---
id: TASK-926
title: >-
  The Vim quit and write commands work: :wq, :x, :qa, :qa!, :wqa, :xa, :wa, ZZ,
  ZQ
status: Done
assignee: []
created_date: '2026-12-18T21:03:00Z'
updated_date: '2026-12-18T22:16:00Z'
labels:
  - agent:worker
  - commands
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1198000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner report 2026-12-18: ':qa' is not a paw command, and neither are ':wq' or ':wqa' (typical Vim habits). runtime/lua/paw/defaults/modal.tl defines wq and the alias x, and defaults/project.tl aliases wa to wall, but there is no qa, qall, qa!, wqa, wqall, xa, xall, and :wq is reported as not working by the owner. Find why :wq fails where the owner used it (each window and view: arrange, roll, text buffers, help), add the missing commands with Vim's meaning (quit all windows / the program; ! throws unsaved work away; wqa and xa save then quit), and ZQ. One test with real keys for each command, in a table.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of :wq :x :qa :qa! :wqa :xa :wa ZZ ZQ does what Vim does, from the arrange view, the piano roll and a text buffer, with a real-key test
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
