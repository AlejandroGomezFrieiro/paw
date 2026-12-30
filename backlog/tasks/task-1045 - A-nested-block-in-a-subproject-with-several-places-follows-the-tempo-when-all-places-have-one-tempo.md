---
id: TASK-1045
title: >-
  A nested block in a subproject with several places follows the tempo when all
  places have one tempo
status: To Do
assignee: []
created_date: '2026-12-25T05:33:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: low
ordinal: 1317000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the review of the time in a subproject (2026-12-25). A block inside a subproject that follows the song and plays in more than one place keeps its beats at each edit of a tempo (Project::fit_blocks, has_one_pace in nest.rs; ADR 0284). So an edit of the own tempo of the nested block does not change its length either, although all places have one tempo and one length would be right. Main does the same. Two rules that tried this made lengths grow in a cycle of edits (the ADR tells them), so a new rule must keep the law of the ADR: the tempos of the start give the lengths of the start. Also look at audio clips: the second place can lose its end, because the first place gives the length.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit of the own tempo of a nested block gives the right length when all places have one tempo
- [ ] #2 The property of the law passes with seeds 1, 2 and 3 and 10000 cases, also with edits of the own tempo of the nested block
- [ ] #3 If no rule keeps the law, the ticket is closed with the reason in the ADR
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
