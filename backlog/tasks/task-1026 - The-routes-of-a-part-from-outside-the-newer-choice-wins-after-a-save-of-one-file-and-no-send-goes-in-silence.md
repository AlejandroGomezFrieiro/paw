---
id: TASK-1026
title: >-
  The routes of a part from outside: the newer choice wins after a save of one
  file, and no send goes in silence
status: To Do
assignee: []
created_date: '2026-12-24T06:37:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
ordinal: 1298000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from the review of the routes of parts from outside (2026-12-24, ADR 0280), none of them a common case.
(1) Choir (outside) plays into Room (outside). The user chooses Bus and writes only the file of Bus. At the open, the entry in project.toml wins: Choir plays into Room, and the next save removes the wire in the file of Bus. No message. The same for a send, after a hand edit or a merge in git (chain_file/read.rs, name_outgoing and put_routes). A part of the project loses the new choice too in one direction of a save of one file: look at both.
(2) When the wire of a send of an outside part is gone from the target file, the send and its level go with no message (put_routes, links.outside.is_none()). Read from the code, not run.
(3) commit.rs files_of_new_names uses text.contains(name): a part with the short name a that gets a new name makes :w of one file write each chain file that has the letter, with their unsaved edits.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 When an entry and a part file name two targets, the open says so, and the rule for the winner is in the docs
- [ ] #2 Each send that an open drops is named
- [ ] #3 A save of one file writes only the files that name the renamed part, tested with a name of one letter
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
