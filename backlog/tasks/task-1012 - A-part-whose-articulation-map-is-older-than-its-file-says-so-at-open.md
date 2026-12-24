---
id: TASK-1012
title: A part whose articulation map is older than its file says so at open
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23T18:23:00Z'
updated_date: '2026-12-24T00:29:00Z'
labels:
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
type: bug
ordinal: 1284000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fourth symph review, section 4, item 7, checked in the code. art.map compiles the map into the attr_map of the part. The binding keeps the hash of the map file (info.hash in extensions/articulations/lua/articulations/init.lua), but nothing compares it with the file. A bass bound before the MODO BASS 2 map was corrected sent the wrong keyswitch for two visits. A user copy that hides a bundled map is named only in :art.maps and :checkhealth.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 At open, one line names each part whose map differs from its file, with the command that binds it again
- [x] #2 :checkhealth articulations and :art.maps name the same parts
- [x] #3 Nothing changes the map of a part without the user, and a keyswitch shift stays when the map is bound again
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
Commit 8fab106643111a, reviewed, in the merge tree wave-10. New module extensions/articulations/lua/articulations/stale.tl. Decision: a map that the user changed in the part gets no line while its file is the same.

Merged on main (2026-12-24). Merge checks, 1893 Rust tests, the complete plugin suite (236 of 236) and nix flake check pass.
<!-- SECTION:NOTES:END -->
