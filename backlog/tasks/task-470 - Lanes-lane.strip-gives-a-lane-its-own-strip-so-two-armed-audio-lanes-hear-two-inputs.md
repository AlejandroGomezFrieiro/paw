---
id: TASK-470
title: >-
  Lanes: :lane.strip gives a lane its own strip, so two armed audio lanes hear
  two inputs
status: Done
assignee: []
created_date: '2026-11-30T10:03:00Z'
updated_date: '2026-12-01T03:36:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-17
dependencies:
  - TASK-312.5
ordinal: 737000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-312.4 (MX-4, AC5 part). :lane.strip makes a strip for one clip lane (lane-to-strip wire in the part graph) and :lane.strip off composes it back, each one undo step. Decision (orchestrator, 2026-11-30): a part with two armed audio lanes on two inputs hears both, through one strip per lane, not a second input on one slot. Until then a part hears one input and says so. Start after MX-5 (chain text of the part graph).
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
2026-11-30: builder started (slot of SS1).

2026-12-01: reported; ADR 0104 proposed. In review; decided the mixer column takes keys and mouse now (not a follow-up).

2026-12-01: review: fix first (send cap unchecked, id clash; freeze key misses lane strips; a gone lane opens silently). Sent back with the mixer keys.

2026-12-01: review findings and the mixer column done (full suite 212). Left: the folder rule in check_folder after TASK-464 lands; then merge.

2026-12-01: merged main (9 conflicts, both sides kept); check_folder refuses a part with lane strips. Merge queue after TASK-519.

On main in merge a48f86318f98 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
