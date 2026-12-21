---
id: TASK-988
title: >-
  An attachment whose file changed while paw holds it does not crash a new
  plugin in paw's own process
status: To Do
assignee: []
created_date: '2026-12-21T22:53:00Z'
labels:
  - bug
  - agent:builder
  - plugins
milestone: m-18
dependencies: []
priority: low
ordinal: 1260000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Only with --plugins-in-process: attach::offer calls an attachment (ARA) that is open, and a write in place of its file can crash paw there. TASK-972 refuses the open, not the offer: a plain refusal of the offer could make a save drop the project's file of the attachment. Decide what a save keeps, then fix it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test with a changed attachment gives a message and no crash, and a save keeps the file of the attachment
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
