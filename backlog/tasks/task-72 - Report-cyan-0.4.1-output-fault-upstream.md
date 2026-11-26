---
id: TASK-72
title: Report cyan 0.4.1 output fault upstream
status: Done
assignee: []
created_date: '2026-11-22T06:42:00Z'
updated_date: '2026-11-26T21:24:00Z'
labels:
  - teal
  - tooling
  - agent:worker
milestone: m-8
dependencies: []
priority: low
ordinal: 72000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
cyan check stops printing after the first file with an error (exit code still right). paw patches one line in nix/lua-tools.nix. Report upstream (teal-language/cyan) with a minimal repro; drop the patch when fixed. Owner may prefer to file it personally.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An issue with a minimal repro is open upstream (teal-language/cyan), or the owner chose to file it
- [ ] #2 When a fixed cyan is in nixpkgs, the patch in nix/lua-tools.nix goes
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
Owner 2026-11-26: the owner files the issue with teal-language/cyan. Repro verified on the unpatched nixpkgs cyan 0.4.1: cyan check a.tl b.tl, each with a type error, prints only a.tl, exit 1. The fault is still on cyan main (src/cyan/tlcommon.tl:312). Keep the patch in nix/lua-tools.nix until a cyan release with the fix is in nixpkgs.

Owner 2026-11-26: the cyan maintainer accepts no code that an LLM wrote, so paw does not send the fix upstream and does not keep a fork. The one-line patch in nix/lua-tools.nix stays until paw drops cyan: see the follow-up ticket for dev-runtime.sh.
<!-- SECTION:NOTES:END -->
