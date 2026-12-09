---
id: TASK-738
title: >-
  Text buffers: the kernel sends textbuf.changed, so a listener keeps the edit
  keys native
status: Done
assignee: []
created_date: '2026-12-09T05:28:00Z'
updated_date: '2026-12-09T17:59:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 1006000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A listener of textbuf.changed (chainlsp is bundled and listens) now sends x p u dd and the other edit keys to Lua, so in a default session the edits are not native. The kernel sends the event itself after a native edit, as ADR 0155 does for undo.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With chainlsp loaded, x and dd give 0 key calls and chainlsp still hears each change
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
On main in merge 11a4cd5ae9a53d (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
