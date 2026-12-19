---
id: TASK-939
title: >-
  Stems do not add up to the mix, renders are not repeatable, and the stems
  export never says it is done
status: Done
assignee: []
created_date: '2026-12-18T23:09:00Z'
updated_date: '2026-12-19T01:11:00Z'
labels:
  - agent:builder
  - render
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1211000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, session 20 (review-2 section 4, 2, 3, 7). :export stems returns=own dir/ and :export master.wav; the sum of the 20 stems minus the master: -23.5 dB RMS residual against a -15.8 dB master, sum peak +1.9 dBFS, no time offset (cross-correlation peak at lag 0). With the master compressor and limiter deleted, still -24.1 dB against -14.0 dB. No single stem accounts for it. Two :29,44export of the same range differ by -29.5 dB RMS. The docs say stems add up to the mix. Find the cause (per-stem render state, plugin state not reset between passes, randomness, tails, latency, returns) and make the sum equal the mix without master processing; render the same range twice the same, or name the device that is not repeatable. After 56 min the last line was 'exporting 20 of 20 … about 2:44 left': say done with the folder and the count; the status counter repeated 3/20. Test with built-in devices: sum of stems == mix (within float error), and two renders are equal.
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
