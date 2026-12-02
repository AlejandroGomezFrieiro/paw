---
id: TASK-578
title: 'Terminal writer thread: 0.9 % of a core while a song plays'
status: Done
assignee: []
created_date: '2026-12-02T05:20:00Z'
updated_date: '2026-12-02T05:57:00Z'
labels:
  - agent:builder
  - bench
  - perf
milestone: m-6
dependencies: []
priority: high
ordinal: 846000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Since the merge of the terminal writer (1afd740), paw in a terminal uses 0.7 to 0.9 % more of a core while it plays (bench/daws/pairs.sh tui-pty arrange and mixer; profile play: thread paw-terminal 0.9 %, kernel and audio level, about 160 us a frame at 57 frames a second). Candidates seen by the orchestrator: Painter::behind_a_resize calls Screen::size, which is crossterm terminal::size(), and that opens and closes /dev/tty on each frame (stdout is the log, so crossterm cannot use it); Writer::send copies the whole grid into the slot on the kernel thread. Measure, fix, and measure again against the base.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cost of the writer thread while playing is measured before and after with the same harness, with spread and load
- [ ] #2 No system call that opens a file on each frame; the size comes from the terminal descriptor or from the resize signal
- [ ] #3 The CPU while playing in the terminal is back to the level of the build before the writer, or the report names what is left and why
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
2026-12-02: builder spawned (owner: fix the regressions of the bench of 2026-12-01).

2026-12-02: fix on branch task-578-terminal-writer-cpu (4eff5d0, e97d137). The size comes from TIOCGWINSZ on the private descriptor of the terminal (no open of /dev/tty at each frame). The painter keeps a written frame by a swap. Writer thread in profile play: 0.68 (0.54 to 0.71) % to 0.45 (0.41 to 0.48) %, 5 pairs, load 21 to 39. System calls per frame of the thread: 5 to 3. Left: the frame diff that moved from the kernel thread (about 37 us a frame), one futex wake and the slot copy (6 us); follow-up for a diff of the changed rows. In review.

On main in merge 54aed457b2248 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
