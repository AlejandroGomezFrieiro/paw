---
id: TASK-477
title: >-
  Editors: the host of a tool view (an independent tool draws its layout, paw
  shows it as a scene)
status: To Do
assignee: []
created_date: '2026-11-30T13:12:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies:
  - TASK-476
priority: low
ordinal: 744000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of the tool view placement of TASK-476. An independent tool (notation, utau) runs as its own process and sends its layout; paw shows it as a scene on both frontends; keys go through paw's keymap and the key rule; the subject stays in paw (lanes are the truth). Acceptance criteria come from the accepted ADR of TASK-476. First user: notation as an independent tool (TASK-474).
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
