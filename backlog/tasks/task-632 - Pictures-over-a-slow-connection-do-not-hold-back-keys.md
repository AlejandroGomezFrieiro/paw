---
id: TASK-632
title: Pictures over a slow connection do not hold back keys
status: To Do
assignee: []
created_date: '2026-12-05T22:29:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
references:
  - https://github.com/zenbu-labs/terminal-browser/tree/main/pixel
priority: medium
ordinal: 900000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Over SSH or `paw attach` across a network, pictures go inline (base64 of zlib). A redraw of a full notation page can be megabytes. paw writes it at once, so the playhead, the status line and the answers to keys wait behind it on the connection.

PixelGUI (MIT) limits inline image bytes to about 3 MB/s, and before it writes the next frame it waits until the terminal has read the earlier output (`TIOCOUTQ` is zero). Do the same in the terminal frontend of paw:
- While the output queue of the terminal is not empty, do not write a new frame. Keep only the newest state, so that frames that only move the playhead are dropped, not queued.
- A frame that answers a key goes first. Pieces of pictures can follow over the next frames, and cells show where a piece is not sent yet.
- On the same machine (shared memory or file transfer) nothing changes.

A test with a slow writer (a pipe that the test reads at a fixed byte budget, with no wall time) shows that a key gets its frame while a large picture is still being sent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 While the terminal has not read the earlier output, paw writes no new frame and keeps only the newest state
- [ ] #2 A key gets its frame before the rest of a large picture, in a test without wall time
- [ ] #3 Nothing changes for shared memory or file transfer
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
12-06 triage: moved to m-18 (polish, not a release blocker).
<!-- SECTION:NOTES:END -->
