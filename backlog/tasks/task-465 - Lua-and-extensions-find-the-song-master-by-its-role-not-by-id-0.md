---
id: TASK-465
title: Lua and extensions find the song master by its role, not by id 0
status: Done
assignee: []
created_date: '2026-11-30T04:07:00Z'
updated_date: '2026-11-30T07:09:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-17
dependencies: []
ordinal: 729000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-312.3 (MX-3, ADR 0076). The kernel keeps the song master at id 0 only because these sites read id 0 as the master: cursor.tl:180, objects.tl:1877, mixer.lua:392, arrange.tl:2237, subjects.tl:367, extensions projdiff/diff.lua:406, interop rpp/export.tl:747. Move each to the role of the head (part_get master or the root part), with a test, then drop the refusal of a song master with another id.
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
2026-11-30: a worker takes it on branch task-465-master-by-role.

2026-11-30 report: project_get gives master; paw.songmaster; about 32 runtime and extension sites read the master by that lookup; the kernel drops the id-0 rule (a test opens and composes a song whose master has another id); tests/master_role.lua. Wider than briefed, with a small contract change: an opus review runs.

2026-11-30 review: send back: about 15 readers of id 0 as the master are left (grid motions to the master row, the frontend state and meters, mouse on the master strip, export notes, the send menu, mixdiag, step input, and guards in insert, folds, takes, devices, nest, transport); no test moves the master for them. The worker fixes each with a moved-master test, reruns wide tests with the master at another id, or puts the kernel refusal back if it cannot finish.

2026-11-30 fix round in: every listed site and four more read the master by songmaster; the zeros left are not part ids; tests/master_role.lua has 10 tests (7 fail on the old runtime), one runs the arrange screen, the mixer and the frontend state with the master at id 0 and id 7. Orchestrator grep found no reader left. Merged in the scratch tree; merge checks run.

On main in merge f04f427a01c (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (f04f427a01c); merge checks passed except the known Rust flake; master_role.lua passed through nextest. ADR 0076 and 08-concepts now say a song master can have any id. paw-gui (paused) still needs a check for id-0 readers when it restarts.
<!-- SECTION:NOTES:END -->
