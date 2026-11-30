---
id: TASK-312.6
title: 'MX-6: the mixer and the heads show the graph'
status: Done
assignee: []
created_date: '2026-11-29T14:08:00Z'
updated_date: '2026-11-30T14:13:00Z'
labels:
  - agent:builder
  - mix
  - bundle
  - ux
milestone: m-17
dependencies:
  - TASK-312.4
parent_task_id: TASK-312
priority: high
ordinal: 509000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-312 (MX). Design: backlog/docs/designs/mix-as-nodes.md, part "The mixer and the heads show the graph". ADRs 0051 to 0055.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The mixer shows strips, buses, VCAs and the master: the title counts them, a bracket shows a group, a folded group shows only its bus and `h` `l` skip its children, the VCAs have their own part before the master, and `›` says that more columns are to the right. Golden screens at 80 by 24 and 120 by 40 equal the after screens of 6.4 and 6.5.
- [ ] #2 The heads of the arrange view show the chips of the kind of the head ([the part graph and the head node](#31-the-part-graph-and-the-head-node)). A part with two or more lanes shows `▸`, and `za` opens its lanes as rows. Golden screens equal the after screens of 6.1 and 6.2.
- [ ] #3 `K` on a part tells the head, what feeds it, where it goes, its sends and its VCAs, and no raw key of `meta` (screen 6.3 after).
- [ ] #4 A lane that feeds no strip shows `∅`, and `K` says that it is silent.
- [ ] #5 `views/mixer.lua` and `mixer_rows.lua` move to Teal.
- [ ] #6 A fader key draws one column of the mixer again (a count of draws).
- [ ] #7 The pages `mixer-view.md`, `arrange-view.md`, `keys.md`, `key-rule.md`, the how-to pages of the mix, the tutor's lesson of the mix and the course made from it change, and the GIFs that show the mixer are made again.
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
2026-11-30: a builder takes it on branch task-312.6-mx6-mixer-graph, based on the MX-4 branch (reviewed, merging).

2026-11-30 report: all 7 ACs; mixer columns are the arrange rows (groups, folds, VCAs, the count in the title); heads show the chips of their kind, za opens lanes; K tells the routing with no meta keys; mixer views in Teal; the mix docs, lesson and GIF changed. ADR 0086 proposed. The full suite did not run again after its last 3 fixes: it runs at the merge. Opus review runs.

2026-11-30 review: send back. A VCA column keeps its old member names after an assign, a rename or an undo from another view (the cache key lacks them). Soft: :set ascii leaves stale glyphs; the first K hides the VCA line; a za case in keys.md; two doc comments. Screens otherwise match the design. Queued for the next free builder slot.

2026-11-30: a builder takes the fix (brief MX6-FIX.md).

2026-11-30 fix report: the VCA column key holds the member names (real-key test: assign, rename, u); an option-change count in the key (:set ascii test); the first K names the VCA; keys.md za on takes; doc comments. Full suite 201/201. Merges after templates cut 1.

On main in merge afe64941595b (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
