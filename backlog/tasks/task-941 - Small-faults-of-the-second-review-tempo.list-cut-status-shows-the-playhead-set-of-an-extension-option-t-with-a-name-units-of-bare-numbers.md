---
id: TASK-941
title: >-
  Small faults of the second review: :tempo.list cut, status shows the playhead,
  :set of an extension option, :t with a name, units of bare numbers
status: Done
assignee: []
created_date: '2026-12-18T23:09:00Z'
updated_date: '2026-12-22T07:24:00Z'
labels:
  - agent:worker
  - ux
  - bug
milestone: m-25
dependencies: []
priority: medium
ordinal: 1213000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
review-2: (1) :tempo.list is one line cut at the screen edge: list on several lines. (2) The status line shows the playhead '■ 1.1.00' while the arrange header shows 'cur 29.1': show the cursor, or both labelled. (3) :set musicops_arp_step → E518: Unknown option: extension options settable by :set. (4) :t Master → no command t while :t25 works: :t takes a part name. (5) A bare number takes the row's own unit, which differs by row (decay 0.3 → 300 ms, attack 0.03 → 0.05 ms): one rule, shown in the prompt. (6) MT-PowerDrumKit skipped with the reason only in the log: put it in the Problems list as for Guitarcatcher. (7) Surge XT Effects from the arrange view's picker closed with no device and no message. (8) The one-row mixdiag strip shows 'too small'. (9) Replace confirmation differs by format (WAV asks, MIDI needs :export!, RPP replaces silently): one rule.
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
Bundle J did items 1 3 4 5 9. Left: (2) the status line shows the playhead: drawn in Rust bars/status.rs; show the cursor when stopped and the playhead while playing, each labelled; (6) MT-PowerDrumKit in Problems (bundle I has it); (7) Surge XT Effects from the arrange picker: needs the real plugin; (8) the one-row mixdiag strip 'too small': not reproduced without the eval project.

2026-12-22: items 1, 3, 4, 5, 9 are merged; 6 is TASK-967. What is left (2, 7, 8) is in TASK-996.
<!-- SECTION:NOTES:END -->
