---
id: TASK-381
title: >-
  Sleeps of the stepped engine: settle_plugins, Settle::wait,
  await_device/await_loads, the io.rs Drop, the MIDI input queue
status: Done
assignee: []
created_date: '2026-11-24T16:08:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - engine
  - agent:builder
milestone: m-6
dependencies: []
priority: medium
ordinal: 588000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rest of the sweep that the stepped-plugins work started (only device_load lost its sleep). Each wait becomes a wait for an event or a state, as in the read back of plugin state.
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
2026-12-01: agent spawned.

2026-12-01: reported. The listed waits block on events (Starting::wait, Settle::look on threads_working and paw.busy, render_wait on the asks channel, pidfd on Linux, MIDI on the kernel channel); 6 Rust tests; full suite twice. ADR 0111 proposed. Decided: an in-process plugin is not waited for 500 ms after a saved state (same rule as ADR 0040). Before merge: suite.sh plugins (real plugins). Follow-ups in m-18.

2026-12-01: plugins suite compared: main fails 24, the branch 21, all 21 also fail on main (none new). Merge after TASK-544; render.rs run_out conflict to resolve (544 report part 1).

2026-12-01: a builder merges main (jobs seam of TASK-544) into the branch: run_out takes the channel wait.

2026-12-01: main merged (efeb008, a4d8c45, 7d92cd4): run_out blocks on the render channel, job_result uses Handle::wait. Full suite green; one plugins flake (parameters follow automation) once, not reproduced in 40 runs. Review of the merges running.

2026-12-01: review of the merges: design ok (no hang, no deadlock); sent back to port onto the render/ modules that TASK-547 made.

2026-12-01: ported onto the render/ modules (cb7e578, 3f120cd); suite 215 green, render-gate identical. Merging.

On main in merge f912d63c937d0 (2026-12-01), set Done by tools/board-sync.sh.

2026-12-01: merged f912d63; ADR 0111 accepted.

On main in merge f912d63c937d.
<!-- SECTION:NOTES:END -->
