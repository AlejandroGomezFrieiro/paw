---
id: TASK-507
title: >-
  Graph view: drop raw node ids from the header line; keep them on the cards and
  in the text pane
status: To Do
assignee: []
created_date: '2026-11-30T18:50:00Z'
labels:
  - agent:worker
  - ux
milestone: m-18
dependencies: []
priority: low
ordinal: 775000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-505. The view shows node ids (strip #137) in the header, the breadcrumb, the cards and the K float. They are the handles of the graph text, so they stay on the cards and in the text pane; the header line names the part instead.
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
