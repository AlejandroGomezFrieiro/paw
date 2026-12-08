---
id: TASK-693
title: harmony_revision costs 164 M instructions on each edit of the large project
status: Done
assignee: []
created_date: '2026-12-07T05:57:00Z'
updated_date: '2026-12-08T08:40:00Z'
labels:
  - agent:builder
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 961000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the change list merge: api:harmony_revision is now the largest area of an edit (:%quantize, u) in the layers bench. Make it incremental (per part revision) or lazy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The revision changes exactly when the chord reading can change: a Rust table of edits (a note in one part, a part muted, a step change, an undo) and of no-ops
- [x] #2 A change of every note costs the harmony update at most 110 M instructions (layers bench, counters_warm): one whole-song reading is the floor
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
12-08: cause: harmony_revision runs the incremental update; :%quantize changes every note, and the cost already runs in the harmony slice job 30 ms after the key, not on the key. Fix: the update reads the song whole when the changes touch at least as many notes as sound. Bench: :%quantize 163.8 -> 92.3 M, u 175.7 -> 109.0 M (3 runs, spread 0.1%). A whole reading costs about 90 M; a cheaper one is a follow-up.

On main in merge 9905a96524d1d (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
