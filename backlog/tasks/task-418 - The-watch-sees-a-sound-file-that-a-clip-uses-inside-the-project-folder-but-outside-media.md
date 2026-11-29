---
id: TASK-418
title: >-
  The watch sees a sound file that a clip uses inside the project folder but
  outside media/
status: To Do
assignee: []
created_date: '2026-11-29T09:49:00Z'
updated_date: '2026-11-29T15:00:00Z'
labels:
  - agent:builder
  - bug
milestone: m-17
dependencies: []
priority: medium
ordinal: 487000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-407 review (2026-11-29). A clip whose sound file is in the project root but not in media/ (for example a relinked stems/kick.wav) is not in the watch's outside set, and files_watch counts() does not take it. An edit of that file by another program is not seen, so the clip plays stale peaks and stretch bakes. Fix: counts() takes each file that a clip of the project uses, wherever it is under the root. Test with keys: relink a clip to a file outside media/, change the file from outside, and paw asks once (or reloads, by the ADR 0045 rules).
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
Merged 2026-11-29. The flake fix also fixed a real bug: read_files_again pushed its warning but sent no changed event, so a frozen part's message waited for an unrelated change. Full suite and merge checks passed.
<!-- SECTION:NOTES:END -->
