---
id: TASK-419
title: Missed-wake check races the ring of a render worker under load
status: Done
assignee: []
created_date: '2026-11-29T09:49:00Z'
updated_date: '2026-11-29T11:51:00Z'
labels:
  - agent:worker
  - bug
  - flake
milestone: m-10
dependencies: []
priority: medium
ordinal: 488000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-407 (2026-11-29): under load, render tests fail rarely with '1 missed wakes: a worker did not ring when its work ended' (seen in 'a preset that is a list of exports' and 'guide: export stems'). Cause per review: render.rs Ended::drop sets the ended flag, then rings, with no ordering between; a turn woken by the safety tick reads the flag before the ring, and reactor.rs note_missed_wakes counts a miss. Fix the check, not the test: count a miss only when the flag was set before the previous turn (or the ring has not come within one more turn), or set the flag and ring as one step. A Rust test that interleaves flag, tick and ring deterministically.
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
On main in merge 7f6d79bb (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
