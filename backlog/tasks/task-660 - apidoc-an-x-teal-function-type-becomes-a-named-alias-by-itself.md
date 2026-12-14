---
id: TASK-660
title: 'apidoc: an x-teal function type becomes a named alias by itself'
status: Done
assignee: []
created_date: '2026-12-06T12:05:00Z'
updated_date: '2026-12-14T19:11:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
ordinal: 928000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-644 and TASK-656: an x-teal function type in a paw.api signature came out as types.function(types.node: ...) in api.d.tl, so TASK-644 added the named aliases types.FitRows and types.StampOf in runtime/lua/paw/types/base.tl by hand. tools/apidoc.lua makes a valid declaration of an x-teal function type, or refuses it with a clear message that names the alias to add.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An x-teal function type in a signature gives valid Teal in api.d.tl, or apidoc check fails with a message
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
12-14 merged: apidoc refuses an x-teal function type in a signature with a message that names the parameter and the alias to add in types/base.tl; FitRows and StampOf stay as the named aliases. Test in tests/apidoc.lua (mutation shown).
<!-- SECTION:NOTES:END -->
