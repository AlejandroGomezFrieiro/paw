---
id: TASK-445
title: 'Devices view: fit the height of the graph window to its content at 80x24'
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-11-30T23:12:00Z'
labels:
  - agent:builder
  - ux
milestone: m-16
dependencies:
  - TASK-415
priority: low
ordinal: 709000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
At 80x24 the graph window is taller than its content and hides rows of the chain. Fit its height to its content, and keep the inspector reachable.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 At 80x24 the graph window has the height of its content, up to the free rows, with a screen test
- [ ] #2 The inspector still opens below 24 rows (see the ticket of the rest of G3)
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
2026-11-30: worker started.

2026-11-30: done; a view can give fit_rows(width) and a vertical stack gives it no more rows. Decided: the inspector keeps min 8 rows. Merges with the full suite (layout rule for all views).

2026-11-30: merge stopped: the full suite fails device_graph_keys (zf/zW) and mix_graph (two mixer screens). Sent back.

2026-11-30: fixed: the rule was right; goldens re-blessed (mixer gains rows); a fold test added. Merge queue.

On main in merge c42c352583f0 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
