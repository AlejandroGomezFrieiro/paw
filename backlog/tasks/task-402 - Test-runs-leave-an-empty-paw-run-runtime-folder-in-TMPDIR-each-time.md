---
id: TASK-402
title: Test runs leave an empty paw-run-* runtime folder in TMPDIR each time
status: Done
assignee: []
created_date: '2026-11-26T22:10:00Z'
updated_date: '2026-11-26T22:29:00Z'
labels:
  - tests
  - tooling
  - agent:worker
milestone: m-6
dependencies: []
references:
  - tests/tools/env.sh
  - tests/tools/run.sh
  - tests/tools/suite.sh
  - tests/harness
priority: medium
ordinal: 471000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/tools/env.sh:30 makes XDG_RUNTIME_DIR=${TMPDIR:-/tmp}/paw-run-<cksum of $SCRATCH> for the control socket (short, for the 108-byte socket path limit), and nothing removes it. Each suite part and each worktree has its own SCRATCH, so the folders pile up: on 2026-11-27, 2377 in the Claude sandbox's TMPDIR and 190 in pi's /tmp/pi-1000, all empty. Remove the folder when the run that made it ends (each entry point that sources env.sh: run.sh, suite.sh and the nextest parts, live.sh, gui.sh, e2e.sh), or make it under a path that the run already removes, while the socket path stays under 108 bytes. A folder that another run of the same checkout still uses must not go.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 After tests/tools/suite.sh only <words> and after tests/tools/run.sh, no paw-run-* folder of that run is left in TMPDIR
- [x] #2 Two runs of the same checkout side by side do not remove each other's runtime folder while one is running
- [x] #3 The control socket path stays under 108 bytes for a deep TMPDIR such as the Claude scratchpad
- [x] #4 A test or a check in tests/tools/devtools-test.sh guards the clean-up
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [ ] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Started 2026-11-27: branch runtime-dir-leak, base 6f5094ef.

On main in merge 93622d64 (2026-11-27), set Done by tools/board-sync.sh.

Merged 2026-11-27 (93622d64, Sonnet worker 60186c74). env.sh makes $TMPDIR/paw-run.XXXXXX per top-level run; a pipe watcher and an EXIT trap remove it; nested scripts reuse it (PAW_TEST_RUNTIME). run.sh no longer uses exec: in the Claude sandbox each command's namespace dies at its end and kills the watcher, so only the trap cleans there (checked: with exec a folder stayed). nextest kills the process group on a timeout, so paw does not outlive the shell. Checks: devtools 33 of 33; tlcheck and suite only 'loop on' 'every Teal file' leave 0 paw-run.* folders. Process: the worker loaded no skills (WAVE-COMMON), noted; the shell change is small and reviewed by the orchestrator. The old paw-run-<digits> folders are the owner's to remove.
<!-- SECTION:NOTES:END -->
