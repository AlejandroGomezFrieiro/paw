---
id: TASK-630
title: >-
  paw uses the terminal's colours and background by default, with a toggle to
  its own palette
status: Done
assignee: []
created_date: '2026-12-05T22:29:00Z'
updated_date: '2026-12-05T23:05:00Z'
labels:
  - agent:builder
milestone: m-6
dependencies: []
priority: high
ordinal: 898000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision (2026-12-06): by default paw uses the colours of the terminal, the background included. A toggle gives paw's own palette back.

Why: users theme their terminal once (for example with the noctalia shell, whose templates write the terminal's colours, under its compositor Umbriel, with a background opacity). paw ignores that theme today, and it paints each cell opaque, so a transparent terminal shows no transparency.

Cause: the theme (runtime/lua/paw/theme.tl) is a fixed palette, `palette.bg = "#101216"`, and `Normal` and most groups copy that colour or `bg_dark`, `bg_alt`, `bg_hl`. The terminal frontend writes each one as an RGB colour (SGR 38;2 and 48;2). Terminals such as kitty and Ghostty make only cells with the default background (SGR 49) transparent.

Facts in the code: `Color::parse` already accepts "none" and "default" (crates/paw-scene/src/cells.rs), and `Color::Default` goes on the wire as "default". The startup probe already asks for the default foreground and background (OSC 10 and 11, crates/paw-raster/src/probe.rs); it does not ask for the 16 colours of the terminal (OSC 4).

The target:
- Default: a terminal theme. The screen text and background are the default colours of the terminal (SGR 39 and 49), so its background and opacity show. Accents (mode, focus, recording, errors) use the 16 colours of the terminal (indexed 0 to 15), so the user's theme gives them.
- Where paw needs RGB (shades of a part from `paw.draw.hue`, mixes for chrome, pictures), it uses the colours that the terminal reports at the start (OSC 10, 11 and 4). Where the terminal does not answer (old tmux, a pipe), it uses paw's palette for the RGB values, and still writes the default colours.
- Chrome (headers, the ruler, wells) must stay distinct from the screen. Decide how in the terminal theme: a tint that is opaque, or the default background with other marks. Give the reason, and look at real screens (UX first).
- Pictures (kitty images) draw nothing where the view has no ink, so the background of the terminal shows under them.
- A toggle gives paw's own palette: an option, for example `paw.opt.colors = "terminal" | "paw"` (`:set colors=paw`), and a way to change it with one command. The builder picks the name, by the conventions of `paw.opt` and Neovim (`termguicolors` is the nearest model), and writes it in the ADR.
- No new Lua work for each frame (the line of Rust draws, Lua describes). The theme is configuration.

Contract: a new option and a change of the default theme. Write a proposed ADR, and update the architecture documentation.

Not in scope: the window (paw-gui is paused). A scene that sends "default" colours needs RGB values in the window; say in the report if the change can stop its build.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 By default the screen cells are written with the default colours of the terminal (SGR 39 and 49), and a test with real keys checks it
- [ ] #2 By default the accents use the 16 colours of the terminal, and the probe reads them (OSC 4) for the colours that need RGB
- [ ] #3 One command toggles to paw's own palette and back, and a test with real keys checks both
- [ ] #4 Shades of parts, chrome and pictures stay readable in a dark and a light terminal theme, with before and after screens in the report
- [ ] #5 Where the terminal does not report its colours, paw still works and uses its palette for RGB values
- [ ] #6 A proposed ADR gives the design; the options reference and a how-to page tell how to use the terminal's theme, a transparent terminal, and the toggle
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
On main in merge 4f8a653de9450 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
