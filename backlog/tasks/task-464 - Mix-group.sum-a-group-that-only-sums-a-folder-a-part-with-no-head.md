---
id: TASK-464
title: 'Mix: :group.sum, a group that only sums (a folder, a part with no head)'
status: Done
assignee: []
created_date: '2026-11-30T04:07:00Z'
updated_date: '2026-12-01T02:11:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-17
dependencies:
  - TASK-312.3
ordinal: 728000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-312.3 (MX-3). :group.sum makes a group whose parts play straight to the group's output with no strip of its own. It needs folders: parts with no head node in the part graph (ADR 0051). Design the folder, then the command, with a real-key test that includes u.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design in the report (and a proposed ADR) of the folder: a part with no head node in the part graph, the command :group.sum, and how the mixer and the arrange view show it. Evidence: the ADR
- [ ] #2 :group.sum makes a group of the selected parts whose parts play straight to the output of the group, with no strip of the group. The change is one undo step and says what it did. Evidence: a real-key test with u, and a render test that the sum equals the sum of the parts
- [ ] #3 A file with a part that has no head and no wire is refused or opened without the wire by the rule of ADR 0076, with a message. Evidence: a folder test of the opening
- [ ] #4 Docs: the group page, the keys and the mixer page are true. The stale-docs search is in the report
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
2026-11-30 PO: depends on MX-3 only. It can start in the MX-6 window; it is not on the critical path.

2026-11-30: builder started (slot of TY).

2026-12-01: reported; ADR 0100 proposed. Decided: no default key for now; mute and solo of a folder act on its parts (added before review).

2026-12-01: folder mute/solo done. In review.

2026-12-01: review: fix first (freeze/render of a folder silent; :part.automation all stops at a folder; paste of a folder in a group; arm/monitor lost). Decided: freeze of a folder is refused with a message; a render of a folder renders its parts; no clips on a folder. Sent back.

2026-12-01: round 3 fixed all review findings (full suite 213/213). Merge queue after SS1; check HeadRole/node_set/head_owner against TY at merge.

2026-12-01: merged main (TY, SS1) cleanly, full suite 216/216. Merge queue next.

On main in merge 1958631e5cbf (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
