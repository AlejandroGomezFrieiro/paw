---
id: TASK-519
title: 'paw chain apply: a stale guard for a text of the part graph (version 2)'
status: To Do
assignee: []
created_date: '2026-11-30T21:08:00Z'
labels:
  - agent:worker
  - bug
milestone: m-16
dependencies: []
priority: high
ordinal: 787000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-460. A text of version 2 has no rev, so paw chain apply of an old text silently overwrites newer edits of the part graph. Give the part graph text a rev (or a hash of the graph it was printed from) in its header; apply refuses a stale text with a clear message that names the part and how to print it again, and --force overrides; the same guard in :graph and paw.graph.import when they take a text from outside. Tests: a stale apply changes no byte; --force applies.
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
