---
id: TASK-409
title: >-
  Vertical zoom: z+ z- z= are the keys that paw names first; Ctrl-= is only for
  the graphical window
status: Done
assignee: []
created_date: '2026-11-29T07:37:00Z'
updated_date: '2026-11-29T07:47:00Z'
labels:
  - agent:worker
  - ux
milestone: m-15
dependencies: []
priority: high
ordinal: 478000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-11-29: herdr and ghostty keep Ctrl-= and Ctrl-- for their font zoom, so the vertical zoom is hard to reach. Owner choice: the most Vim-like keys. Decision (orchestrator): the z keys, as Vim's z commands change how the view shows (zj/zk are fold motions, not free). z+ z- z= stay as they are and become the main keys in every message, K text, which-key/keybar text and docs page; a count works (3z+ makes rows three steps taller) and . repeats. Ctrl-= Ctrl-- Ctrl-0 stay mapped, described as the graphical window's keys.

Places that name Ctrl-= first: runtime/lua/paw/defaults/sizes.lua (map descs, the notify of view.height), runtime/lua/paw/vzoom.tl header, docs/reference/piano-roll.md, docs/reference/keys.md, docs/reference/arrange-view.md, and the tutor's lessons if any (search 'Ctrl-=' and 'C-=').
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each message, desc and docs page names z+ z- z= first; Ctrl-= only as the window's keys
- [ ] #2 3z+ and 2z- take the count, and . repeats the last z+ or z- (test with real keys)
- [ ] #3 Vale 0 alerts; the stale-docs search is in the report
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
On main in merge 09ed2167 (2026-11-29), set Done by tools/board-sync.sh.

Orchestrator 2026-11-29: the '.' part of AC #2 was dropped as not Vim-like: in Vim '.' repeats changes, never view commands, and 'x z+ .' must repeat the edit. A test checks that '.' after z+ repeats the edit before it. Counts: 2z+ in the piano roll adds two steps; in the arrange view a count picks the first N parts (the documented design). Merged in 09ed2167.
<!-- SECTION:NOTES:END -->
