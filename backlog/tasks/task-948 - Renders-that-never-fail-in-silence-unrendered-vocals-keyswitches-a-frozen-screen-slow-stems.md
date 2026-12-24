---
id: TASK-948
title: An export never freezes the screen, and stems settle once for each export
status: To Do
assignee: []
created_date: '2026-12-19T13:46:00Z'
updated_date: '2026-12-23T21:39:00Z'
labels:
  - agent:builder
  - render
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1220000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The repro of each item is in the third evaluation, review-3.md section 4 (the problem number in brackets).
1. [P1] An export waits for utau clips that are still rendering (or renders them), and warns when a part with clips is silent in the file, as the mix check does. A new :utau.harmony part stayed 'rendering 4 final' for 15 minutes; :export wrote peak -120 dB with no word.
2. [P2] Keyswitch articulations reach the instrument in a render and in :export clip (K says 'sent as ks=F#0', the Slap and Finger renders differ by -59 dB). Find why the note does not reach the plugin offline while :art.measure works.
3. [P3] The bundled MODO BASS 2 map matches MODO's factory CONTROL keys: Finger C#0, Pick D#0, Slap F#0, Hammer-on C0, Ghost A#-1, Harmonics F0, Muting CC 9, Pluck position CC 3, Legato slide CC 65. A map not checked with its plugin says so when it is bound.
4. [P9] An export never freezes the screen: the picture keeps drawing, progress shows, and Esc does not cancel by accident (ask, or a second key).
5. [P10] Stems render in one pass or pay settle once per export, not once per file (32 minutes for 19 files of 40 s). Stop the 'a handler of render.before ran for more than 2 s' errors of utau in exports.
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
Symphonic review (second reviewer, the symphonic review (review.md of the eval folder symph), section 11 bugs and section 9 messages; [B n] is its bug number):
6. [B1, B2] A soloed part inside a group renders and measures silence (:33,36export with s on Horns 1-2 gives peak -120 dB; <Space>mk gives TP -150). Solo in a group reaches the render and the measure.
7. [B3] mixdiag says 'has 13 clips here but made no sound' for 20 sampler parts that play (string, brass, wind samplers with articulation maps). The per-part check must hear what the render hears.
8. A render or a measure with a device that did not load, or a solo that silences what is asked, refuses or warns before it runs, and names the device or the solo.
9. [B11] paw.api.measure band share is in dB while the README says a share: one of them is wrong.

Design done and accepted 2026-12-19: backlog/docs/designs/silent-renders.md. Build tickets come from part 5 of the page when the owner says go.

After wave 3: item 1 (an export waits for utau clips, warns for silent parts) and item 5 part 2 (render.before errors) are in TASK-965 (merge on main). Item 2 and 3 (keyswitches reach the plugin; the MODO map) are in TASK-967. Left: item 4 (the screen of an export never freezes, Esc asks) and the stems cost of item 5 (settle once per export): check them on main before work; TASK-973 holds repeatable renders and the utau engine.

2026-12-22 board clean-up: only items 4 and 5 (the stems cost) are left here. Items 1 and 5 part 2 are in TASK-965, 2 and 3 in TASK-967 and 982, 7 and 8 in TASK-973, 991 and 992. A scout checks items 4 and 5 on the newest build.

Item 4 is done on main (2026-12-23, TASK-1008): Esc asks before it stops an export or a render.
<!-- SECTION:NOTES:END -->
