---
id: TASK-623
title: Help scans tags and renders a page when it shows it
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-06T20:57:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
priority: medium
ordinal: 891000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0126 (TASK-615). The help index keeps 68 MB live and runs 7.8 G instructions each session. The index holds tags only (name, source, line) from a scan of lines; a page is parsed and rendered when shown and goes when its window closes. Check TASK-617's view design first: the help page view may move to Rust.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The tags of the scan equal the tags of the old index on the manual and each README
- [ ] #2 The heap after the index grows by under a fixed number of bytes for each tag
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
Built on branch task-623-help-tags: tags {name, source, line, prio}; paw.help.place/page/render; 512 B a tag (8 831 B before). ADR 0126 point 1 deviation accepted: the scan parses one page at a time and drops the blocks. Opus review running.

On main in merge b24838b2fb7f7 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
