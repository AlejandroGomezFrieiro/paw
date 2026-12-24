---
id: TASK-1027
title: >-
  The messages of an export are true with a silent group fader and with a file
  that failed
status: To Do
assignee: []
created_date: '2026-12-24T07:31:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 1299000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from the review of the render messages (2026-12-24), both rare or older. (1) With the fader of a group at minus infinity, :t/Vln/export names the members, and the file is silent (peak -120): muted_on_the_way in runtime/lua/paw/export.tl reads only the mute. (2) When a file of a queue fails, the export lists nothing of what the other files leave out, and gives no advice for a file that clips.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A part whose group fader is at minus infinity is not named
- [ ] #2 A queue with one failed file gives the lines of the other files, each with its file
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
