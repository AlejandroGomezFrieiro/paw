---
id: TASK-571
title: The sampler builds again, and a check builds it
status: Done
assignee: []
created_date: '2026-12-01T17:43:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - bug
milestone: m-21
dependencies: []
priority: high
ordinal: 839000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Since dee0a6e (2026-11-24, the rename of track to part in the extensions), extensions/sampler/native does not build: audio.rs:237, 249, 260 use PartType, default_part, part_id, which are symphonia's TrackType, default_track, track_id. Restore them and add the file to tools/lint/part-allowed.txt with the reason. No check caught it: nix flake check, merge-check.sh and the suite do not build the sampler's native crate. Add one (a flake check or the merge check; say which and why), and see if other extension native crates are unchecked too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 cargo check and the tests of extensions/sampler/native pass
- [ ] #2 A check that runs at merge or in the flake builds each native crate of an extension, and fails on this break
- [ ] #3 The part lint allow-list names symphonia's track API with a reason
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
2026-12-01: review: merge (all 10 sampler parameters keep id, range, default, stepped; sort order kept). Queued.

On main in merge a142756307011 (2026-12-01), set Done by tools/board-sync.sh.

On main in merge a14275630701.
<!-- SECTION:NOTES:END -->
