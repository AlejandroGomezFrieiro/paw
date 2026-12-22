---
id: TASK-984
title: >-
  Design: the project keeps the sung audio of a vocal part, and an edit sends
  only what changed
status: Done
assignee: []
created_date: '2026-12-21T22:07:00Z'
updated_date: '2026-12-22T07:25:00Z'
labels:
  - agent:builder
  - design
  - utau
milestone: m-28
dependencies: []
priority: high
ordinal: 1256000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Steps 3 and 4 of the evaluation of utau. Design only: no production code. Both steps ask who owns the record of a phrase, so one design covers them.
The causes, from the code and the engine log of the song review (62 engine starts, 13392 render requests for 346 phrases, 94 % of the final ones answered in less than 200 ms):
- The sung audio is in a cache folder of the process (utau-voices/<pid>) and goes at exit. A project that opens starts the engine and asks for each phrase again. ADR 0029 says that the open of a project never starts an outside program and plays kept results.
- The state of a phrase is in many tables of init.lua (layouts, received, waiting_audio, resent, fresh_after, expected) and again in the engine (States, Cache.Sent, the queue). They can disagree, and then a part waits for ever.
- M.snapshot() describes each vocal part of the song for each edit and compares strings. Note ids are places in the clip, so one new note sends the whole clip again.
- A change of the tempo map drops all the audio that the engine has in memory, also for phrases whose content and tempo did not change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design page and proposed ADRs say where the sung audio of a phrase is kept in the project, what its key is, when it is fresh, stale or absent, and how undo, copy, move, split, freeze, nested projects and unused files treat it
- [ ] #2 The design uses the kept results, provenance and freezes that the kernel has, or says why one does not fit
- [ ] #3 One owner of the state of a phrase is named, and a table shows each state and each change of state
- [ ] #4 A project with kept audio opens, plays and exports with no engine installed, and a stale phrase says so
- [ ] #5 The delta for one clip is designed: stable note ids, and what a tempo change sings again
- [ ] #6 The design gives the size of a project before and after with real numbers, the cost of one key on a large song, and the build steps, each one useful alone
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
2026-12-22: the design is done (backlog/docs/designs/utau-kept-audio.md, proposed ADRs 0261 to 0263). It waits for the owner: three questions at the top of the page. Then 985 is split into A1 to A5 and 986 into B1 and B2.

2026-12-22: the owner left the open choices to the orchestrator, who took the recommended ones: a save removes the old sound of a phrase from the project (not into unused/); an old song is not sung again by itself after an update of a voice or the engine (gR does it); an export stops when a phrase is out of date and no engine is installed, and missing=skip exports. ADRs 0261 to 0263 are accepted with this. TASK-985 and 986 can start after TASK-981.
<!-- SECTION:NOTES:END -->
