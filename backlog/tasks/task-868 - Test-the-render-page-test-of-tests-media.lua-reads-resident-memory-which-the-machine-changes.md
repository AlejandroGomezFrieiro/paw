---
id: TASK-868
title: >-
  Test: the render page test of tests/media.lua reads resident memory, which the
  machine changes
status: Done
assignee: []
created_date: '2026-12-16T12:16:00Z'
updated_date: '2026-12-16T13:10:00Z'
labels:
  - agent:worker
  - tests
  - flake
milestone: m-24
dependencies: []
priority: high
ordinal: 1124000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/media.lua:832 'a render gives back no page of a file that plays outside its span' failed once in the full suite on a loaded machine (load about 40, two flake checks running) on 2026-12-16: tests/media.lua:850 'and they stay after a render of the span: got 244, want 840'. It passes alone. The test reads resident pages of the media store maps (store_maps_resident), and the kernel can evict file-backed pages under memory pressure, so the count depends on the machine. The test rules forbid that (lua-testing: nothing of the machine). Find the cause and make the test read what paw does, not what the kernel keeps: for example a count of the pages that the store gave back (an madvise or unmap counter in the store, exposed to tests), so that 'a render of the span gives back no page of the file outside it' is checked by paw's own count. Keep the behavior under test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The test asserts paw's own record of the pages it gave back, not resident memory; it passes under memory pressure (show how, for example with a cgroup limit or stress run, in the report)
- [x] #2 A mutation that makes the render give back the pages of the outside file fails the test
- [x] #3 No other test of tests/media.lua reads resident memory, or each one that does is fixed the same way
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
Merged (851529a). The test reads api.media_releases(file), a count of give-backs in the store, not resident memory. Mutation of span_sounds fails it; passed 3 times with 14 GB of memory touched.
<!-- SECTION:NOTES:END -->
