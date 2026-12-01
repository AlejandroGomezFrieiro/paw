---
id: TASK-519
title: >-
  paw chain apply: a stale guard for a part graph text, and a lock of an open
  project
status: Done
assignee: []
created_date: '2026-11-30T21:08:00Z'
updated_date: '2026-12-01T02:55:00Z'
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30 (TASK-460 review): paw chain apply on a project that a running paw has open is a silent clash (the last save wins). Add a lock: paw holds a lock file in the project folder while it is open; paw chain apply (and any other writer from outside) refuses with a clear message naming the process, and a stale lock of a dead process is taken over. Tests: refusal with the folder bytes unchanged; a stale lock.

2026-12-01: worker started.

2026-12-01: stale guard built (rev hash, --force, :graph.import!). The project lock moved to its own ticket (m-18). Short round: skills, generated types.tl, apidoc/luacheck.

2026-12-01: The lock of an open project moved to its own ticket (TASK-530); this ticket covers the stale guard of the part graph text only. Round 2 done (skills, regen). In review.

2026-12-01: review fixes done (lint passes force, programs.md row). Merge queue, after TASK-308.

On main in merge c2297a5acfc2 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
