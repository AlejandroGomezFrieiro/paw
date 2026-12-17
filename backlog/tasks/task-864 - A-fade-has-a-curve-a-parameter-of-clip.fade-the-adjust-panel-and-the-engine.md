---
id: TASK-864
title: >-
  A fade has a curve: a parameter of :clip.fade, the adjust panel, and the
  engine
status: Done
assignee: []
created_date: '2026-12-16T11:19:00Z'
updated_date: '2026-12-17T14:22:00Z'
labels:
  - agent:builder
  - media
  - engine
  - size-M
milestone: m-27
dependencies: []
priority: medium
ordinal: 1120000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design: ADR 0188 and backlog/docs/designs doc-3 (changes R1 to R13). Scope: R8. A fade in or out of an audio clip has a curve from -1 (fast start) to +1 (slow start), 0 straight. :clip.fade takes it, <Space>. opens the adjust panel of the last fade where + - change it by 0.25, and Esc writes one undo step. The engine draws the fade with the curve, and the project file keeps it. No allocation on the audio thread.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Rust test: a fade with curve +1, 0 and -1 gives the gains of its formula at three frames (null render)
- [x] #2 Test: a project with a curved fade saves, loads and saves the same bytes
- [x] #3 Test with real keys: \fi, <Space>., + +, Esc changes the curve in one undo step, and the message gives the curve
- [x] #4 docs/reference pages of fades and of :clip.fade tell it; Vale reports 0 alerts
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
Review 1: decided crossfade default curve -1 (equal power, no 3 dB dip); single fades 0. Sent back to apply it in ADR 0207, a test and the docs. Follow-ups filed (interop shape, arrange draws the curve).

Review 2: crossfade default -1 (CROSSFADE_CURVE in defaults/clips.lua), guarded in tests/core.lua (mutation to 0 fails). ADR 0207 accepted. Full suite, paw-mcp 33/33.

Merged (3666025).
<!-- SECTION:NOTES:END -->
