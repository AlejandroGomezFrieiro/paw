---
id: TASK-1009
title: >-
  The silence check finds one silent note and says why, and art.check and K see
  the same
status: Done
assignee:
  - '@paw-builder'
created_date: '2026-12-23T18:23:00Z'
updated_date: '2026-12-24T00:29:00Z'
labels:
  - agent:builder
  - audio
milestone: m-25
dependencies: []
priority: high
type: bug
ordinal: 1281000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fourth symph review, section 4, item 3, checked in the code. ADR 0268 is the design of today: this work changes it, so it needs a new ADR.
A quiet stretch counts only from 4 s on (QUIET_SECONDS in crates/paw-core/src/session/render/unheard.rs, used by the readings in span.rs). So one silent half note, a silent whole note of 2 s in a line and a silent last note of 2 s give no line. Of two silent last bars, only the second is named. The limit prevents false lines (27 in the third review), so a shorter limit alone is not the answer: a release tail, a slow attack and a soft note must stay without a line.
The line gives no cause. In the song the causes were a round robin of two with no region for the key in its second group, and a key with no region. The sampler knows its regions, but describe.rs gives only one range and the largest seq_length, so art.check says "nothing to fix" and K says nothing. Step input on a drum kit starts on a key with no sound for the same reason.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A silent half note at 120 bpm between notes that sound, a silent whole note and a silent last note are each named with their bar
- [x] #2 The full render of a song with rests, releases, slow attacks and soft notes has no false line; the tests of ADR 0268 pass
- [x] #3 The line gives the cause when the instrument tells it: no region for the key, or a round robin with a gap
- [x] #4 art.check and K name a key with no region and a round robin with a gap, on a drum kit too, and step input starts on a key that sounds
- [x] #5 A new ADR replaces the part of ADR 0268 that changes
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged on main (2026-12-24). Merge checks, 1893 Rust tests, the complete plugin suite (236 of 236) and nix flake check pass.
<!-- SECTION:NOTES:END -->
