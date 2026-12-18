---
id: TASK-901
title: >-
  Part names with spaces: :send picks another part silently; one quoting rule in
  each command
status: Done
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:builder
  - commands
  - feedback
milestone: m-25
dependencies: []
priority: high
ordinal: 1173000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). ':t36,t41send Vox Plate -10' sent six parts to 'Lead Vox' at -12 dB with no warning. ':chain.link "Pad Warm"' refused the quotes; ':e paw://part/Pad Warm/devices' gave a usage error. One rule for a part name in every command and URI; an ambiguous or unknown name is an error, never a guess.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: :send Vox Plate -10 with parts Lead Vox and Vox Plate sends to Vox Plate at -10 dB, or refuses; the same name form works in :send, :chain.link and paw://part/<name>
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
On main in merge c862f10d3fd569 (2026-12-18), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
