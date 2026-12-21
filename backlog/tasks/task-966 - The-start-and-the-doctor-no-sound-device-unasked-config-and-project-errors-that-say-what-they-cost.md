---
id: TASK-966
title: >-
  The start and the doctor: no sound device unasked, config and project errors
  that say what they cost
status: Done
assignee: []
created_date: '2026-12-20T18:45:00Z'
updated_date: '2026-12-21T03:28:00Z'
labels:
  - agent:builder
  - ux
  - cli
milestone: m-25
dependencies: []
priority: high
ordinal: 1238000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes of the fourth review (review-4, section 4; the problem number in brackets). The theme: the start, the doctor and the files of the user never fail in silence, and paw never opens a sound device that the user did not ask for.
1. [R4-1] `paw doctor` without `--record` opens no sound device: no open of /dev/snd at all, of a capture device least of all (the review counted 90 opens of /dev/snd/pcm*, the webcam microphone among them). Find what opens them (a device list, an audio backend that starts) and fix the cause. A test proves that the doctor without --record starts no audio backend. `paw doctor` starts without PAW_HOME: it finds the doctor extension as paw finds its runtime. Check `paw --help`, the doctor README and docs for each claim about sound devices.
2. [R4-6] An error in init.lua says what it cost: one line with the file, the line and the error, and that the settings of init.lua did not run, so paw uses the defaults. The messages that follow from it (eight "`UTAU voice` is not installed") name the cause, or come as one line. Think about running the config so that the lines before the error keep their effect, if Lua allows it in a safe way; say what you chose.
3. [R4-12] A project that does not open (a broken project.toml) shows its reason and `:recover` on the screen, not the "A new project" welcome screen with the reason only in :messages.
4. [R4-11] `paw ctl` with two paw instances lists them after "give one with --socket:".
5. Each other message of the first hour in review-4 section 2 that is still wrong: list them in the report, and fix each that is in this area.
Area: crates/paw-tui (the CLI, the doctor command, paw ctl), extensions/doctor, the config load of the runtime (init.lua), the start screen and the project open path.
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
On main in merge d969559909a2c1 (2026-12-21), set Done by tools/board-sync.sh.

Follow-up: tui-doctor GIF in TASK-975. Owner question open: a plain paw start opens the default input.
<!-- SECTION:NOTES:END -->
