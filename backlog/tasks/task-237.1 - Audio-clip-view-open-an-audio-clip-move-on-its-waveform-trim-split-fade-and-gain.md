---
id: TASK-237.1
title: >-
  Audio clip view: open an audio clip, move on its waveform, trim, split, fade
  and gain
status: Done
assignee: []
created_date: '2026-11-23T07:13:00Z'
updated_date: '2026-12-18T10:41:00Z'
labels:
  - parity
  - size-M
  - media
  - views
  - ux
  - agent:builder
milestone: m-27
dependencies:
  - TASK-862
documentation:
  - backlog/docs/designs/daw-feature-comparison.md
parent_task_id: TASK-237
priority: high
ordinal: 562000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**What to build.** `Enter` on an audio clip in the arrange view opens the view (as `Enter` on a MIDI clip opens the piano roll). The view shows the waveform of the clip over its full width (a picture where the terminal shows pictures, cells elsewhere), the fades, the gain parts and a time ruler.
- Motions only move (key rule): `h` `l` by the grid, `w` `b` `e` by the next and previous peak or zero crossing, `0` `$` to the clip edges, zoom with the same keys as the arrange view.
- The operators and keys of the arrange view work at the cursor: split, trim to the cursor, fades (`\fi`, `\fo`), gain of a part (`+` `-` change the main value, the gain), `:clip.normalize`.
- `K` describes the point at the cursor (time, level). `Esc` cancels a pending operator. `q` or `:q` closes the view.
- Each edit is one undo step and says what it did.

**Core or extension.** Core (see the parent ticket).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Test with real keys: Enter on an audio clip opens the view; l moves the cursor one grid step; $ goes to the clip end
- [x] #2 Test: the scene of the view is the same for the terminal and for a scene client (golden screen in the terminal)
- [x] #3 :lua =paw.keyrule.broken() lists nothing new
- [x] #4 bench/ has an entry: the time of a key in the view on a clip of 10 minutes, with the spread (no speed assertion in a test)
- [x] #5 Test with real keys: S at the cursor splits the clip (as in the arrange view), \fi fades in to the cursor, + raises the gain of the part, and u undoes each in one step
- [x] #6 Design first, on the ticket before code: which surface draws the waveform (kernel scene, not a second Lua view), where the peaks come from (the cached summary, never a decode on the kernel thread), and the cost bound of a key. A new contract gets a proposed ADR
- [x] #7 Under ADR 0188 (C11, C12): slices come from the onsets of ADR 0186, kept for each file, with a foot field on Onset; silence from the peak summary; no second detector
- [x] #8 R13: the two-sided waveform (min and max per column about a centre line, linear, reverse-video lower eighths); z+ z- z= zoom the amplitude x1 to x64 and cut peaks show amber; paw.opt.waveform is bipolar or level; a test of the rendered cells
- [x] #9 R11: i holds the clip in the audio clip view, and the hidden sound shows dim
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
PO 2026-11-23 (cleanup for plan V2, architecture-plan.md): The audio clip view is an editor of the clip kind audio (paw.editor.define, bundle B7) and draws the built-in kind through the API (bundle B6). architecture-plan.md V2.10 m-14. ADR 0018. Unblocked by: B6 and B7.

Owner 2026-12-15: before the API lock (m-27).

Start with a design that fits the clip view and the kernel painter.

PO 2026-12-16 (m-27, first in order): core. Step 1 is the design; the builder reports it before the code and plans the rest in one branch. Start after 95.3 merges, or the design alone while 95.3 runs. 237.2 and 237.3 stay out of m-27.

Design step started (no code until 95.3 lands).

Design done (branch task-237.1, design doc in backlog/docs/designs; report .orchestrator/reports/TASK-237.1-design.md). Proposed ADR 0185: a kernel view 'audioclip' by the model of the roll; peaks from Session::playing_peaks; steps 1 open and see, 2 edit, 2b range, 3 hits and cost, 4 pixels. Build waits for 95.3 and for the owner's answers (shared time cursor, ] [, q, the gain parts, pixels in m-27). Ticket text: :clip.gain does not exist (the design adds it); Enter is clip.edit.

Owner decision 2026-12-16: the audio clip view draws a bipolar waveform (positive and negative halves about a centre line, from min and max per column), as other DAWs do, not a one-sided level.

ADR 0188 accepted 2026-12-16 (time grammar). It replaces decisions 2, 3, 6 and 7 of the proposed ADR 0185. The way out is zw, the cursor is a point, the motions are slices, phrases and finds (doc-1, doc-3).

12-18 orchestrator decided the design's owner questions: 1 yes, one point cursor shared with the arrange view (ADR 0188); 2 ]z [z by paw.editor.scope_keys (ADR 0188, 0191), no other ] [ map; 3 q does not close, zw leaves; 4 gain of a range = split + gain of the piece, a curve in a clip is a later ticket; 5 pixels after m-27 (cells now, bipolar as the owner decided 12-16). Build starts on the design branch.

12-18 checkpoint (steps 1, 2, 2b) reviewed: sent back for small fixes (hits row doc, test of no editor for a kind, the hand vs edits, undo group pcall, design doc id to doc-6). Step 3 adds: no decode on the kernel thread at deep zoom (AudioCache::peaks_in), a Rust test of hidden_peaks, :e audioclip://.

12-18: checkpoint merged (8e49abe): steps 1, 2, 2b; the health rule compares the command of a key, not its text. Step 3 started. ADR 0185 is accepted with the last step.

12-18 step 3 review: sent back for the memory of the onsets job (AudioData::load of a whole long file, automatic). Root fix: a block decoder into OnsetFinder.

12-18: step 3 and its send-back merged (25d1605; flake ok). The onsets job decodes in blocks (AudioData::decode_blocks), memory one block for any length. ADR 0185 accepted (claim narrowed: a key does not decode a file with an overview, nor a long file, on the kernel thread); 0186 amended (Onset.foot). Follow-ups: 886 (w b via the kernel), sensitivity keys z{ z}, objects is/as, ]f [f, slices of looped clips; ADR 0188 thresholds still to tune on real recordings. Soft: the probes field doc in sync/audio.rs; measure() could skip data that is not complete.
<!-- SECTION:NOTES:END -->
