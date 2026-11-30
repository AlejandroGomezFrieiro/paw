---
id: TASK-312.4
title: 'MX-4: arm, input, monitor and mute on lanes'
status: Done
assignee: []
created_date: '2026-11-29T14:08:00Z'
updated_date: '2026-11-30T13:03:00Z'
labels:
  - agent:builder
  - mix
  - bundle
milestone: m-17
dependencies:
  - TASK-312.3
parent_task_id: TASK-312
priority: high
ordinal: 507000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-312 (MX). Design: backlog/docs/designs/mix-as-nodes.md, part "Arm, input, monitor and mute on lanes". ADRs 0051 to 0055.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `ClipLane` has `mute` and `arm`, and `lane.json` keeps them. The converter arms lanes by rule 4 of [old projects](#54-old-projects).
- [ ] #2 `r`, `M`, `I` and `s` on a lane row and on a part row work by the table of [keys](#68-keys) and the rules of [arm, input and monitor on lanes](#38-arm-input-and-monitor-on-lanes). An empty part gets a lane on `r`, in one undo step, and the message names it.
- [ ] #3 `R` records a take into each armed lane. Two armed lanes of one part record two takes that start at the same beat. An armed audio lane with no input records nothing, and the message says so. Tests use the null backend and a capture.
- [ ] #4 A lane hears its input through the strip that it feeds, as `inputs()` did.
- [ ] #5 `s` on a lane row solos the strip and mutes the other lanes into it, in one undo step, and `s` again reverses it. `:lane.strip` and `:lane.strip off` work by [one strip for each part by default](#34-one-strip-for-each-part-by-default).
- [ ] #6 A muted lane plays nothing. The render gate passes with no new hash. The pages of recording, `arrange-view.md` and `keys.md` change.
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
2026-11-30: a builder takes MX-4 on branch task-312.4-mx4-lanes-arm (lane_set moved here from MX-3).

2026-11-30 report: lanes keep arm, input, monitor and mute; r M I s on lane rows; R records into each armed lane; muted lane plays nothing; render gate identical. :lane.strip not built: follow-up TASK-470 (two inputs heard through one strip per lane, orchestrator decision). ADR 0081 proposed. Opus review runs; full suite runs at merge.

2026-11-30 review: send back. Two armed lanes of one part: the second is silent with no message; a lane input from a file or project_replace is not checked (a MIDI lane can make the slot hear audio); 'a recording over clips becomes a take only on its own lane' has no test. Plus small points. Sent back to the builder.

2026-11-30: the builder stopped by accident mid send-back; a new builder finishes the review fixes on the same branch.

2026-11-30 send-back done: the arm message names the lane a part does not play, R warns for a MIDI lane that records nothing, arms are checked on read (folder and project_replace), on_lane has a test, plus the soft items. Full suite passed. A short opus re-review checks the fixes, the lane-solo state outside undo, and the lane_rows test run.

2026-11-30 re-review: send back. The lane solo keeps a flag outside the project, so s s u s (or a save and reopen) drops the part's own solo. Fix: keep it in the project in the same undo step. Plus a doc line and ADR 0081 text. Queued for the next free agent slot, first in line.

2026-11-30: a builder takes the solo fix.

2026-11-30 solo fix done: the flag is the key lane_solo_kept of the part's meta, set and cleared in the lane solo's undo step; real-key tests for s s u s and for :w and reopen fail on the old code; full suite passed. Read by me: merge after RD-1.

On main in merge 5a08214e9c53 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
