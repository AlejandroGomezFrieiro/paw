---
id: TASK-835
title: The docs write keys in Vim notation, as the screen does
status: To Do
assignee: []
created_date: '2026-12-15T08:24:00Z'
labels:
  - agent:worker
  - docs
milestone: m-18
dependencies: []
priority: low
ordinal: 1090000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The screen shows keys in Vim notation (ADR 0178), but the docs prose still writes Ctrl-w p, Enter and Space Space. The search found Ctrl- in 70 files, Enter in 129 and Space Space in 8. :help finds both forms.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 docs/, the extension READMEs and the tutor's lessons write keys as the screen shows them, and the guides tests pass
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
