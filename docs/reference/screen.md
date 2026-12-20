# The terminal screen

<!-- tags: screen how-it-looks -->

The screen page describes the parts of paw's screen in a terminal. Each view
has a page for its keys, and the views are [the arrange view](arrange-view.md),
[the piano roll](piano-roll.md), [the devices view](devices-view.md),
[the mixer](mixer-view.md) and [the curve editor](curve-editor.md).

## Parts of the screen

From the top:

- The tab line, which shows when there is more than one tab and gives the name of each tab.
- The windows of the tab. Each window shows a buffer: a view, a list, help. See [Windows, buffers and tabs](windows.md).
- The status line. See [The status line](status-line.md).
- The bottom line, which shows the most important keys of the view and the mode, and messages. In insert mode, a message goes to the right end of the line.

A docked panel (the devices view, the mixer, the piano roll, the view of an
extension) has a title bar of one row. The title bar of the focused panel
shows in amber, inverted, and a panel next to a different panel has a rule on
its left side. When the inspector under the devices view has the keys, the
title of the devices view stays amber and the bar of the inspector is lit.

Only the window that has the keys draws a filled cursor. In an arrange view
that doesn't have the keys, the cursor is a line under its cells. An arrange
view that has the keys beside other windows shows its place in amber at the
left end of its ruler, such as `Song`.

While paw records, the mode pill reads `REC` on red in normal and insert
mode, and the playhead is red in the arrange view and the piano roll. The
status line then leaves out its `rec` flag, because the pill says it.

A screen narrower than 80 columns shows the devices view as a float over
the arrange view. A screen smaller than 60 × 16 shows only a message that
the screen is too small. A window narrower than 10 columns, or too short
for one row of its view under its title, shows what it needs, such as
`needs 10×2`.

A project with no parts shows a message about how to start.

## The bottom line

The bottom line shows the keys to know first for the view and the mode, and
a message replaces it for a time (`paw.opt.message_time`). The line ends
with the help topic of the view, such as `:help mixer` in the mixer, and `?` lists
every key. `paw.opt.keybar = false` removes the keys from the line.

The line writes each key as Vim writes it, such as `<Space>mm`, `<C-w>p`,
`<CR>` and `<BS>`, as the messages and hints do. When you map the action of
a key to other keys and remove the old key or give it other work, the line
and the hints show your keys.

After an operator, such as `3d`, the line lists the motions that can
follow it and `<Esc>` to cancel. The status line shows the count and the
operator that wait.

An extension sets the keys of its view with
`paw.ui.keybar.set("myview", "n", { { "<CR>", "open" } })`.
`paw.ui.keybar.check()` lists each key shown that has no mapping.

## Colors

Each part has a color, and a new part gets the next of the twelve colors of
the theme. The graphical window uses the same colors. `:part.color`
sets the color of the part at the cursor to one of `coral`, `orange`, `gold`,
`lime`, `green`, `teal`, `sky`, `blue`, `violet`, `purple`, `pink`, `sand`,
or `#rrggbb`. `grC` chooses the color from a list, in the arrange view and
the mixer.

paw draws what belongs to a part in shades of its color, including
its clips, its notes in the piano roll, and its name plate in the mixer.
The clips of a part that is muted, or that a solo on another part leaves
quiet, are faint.

| Color | Use |
| --- | --- |
| amber | focus, the playhead, keys to press |
| the color of the mode | the mode pill and the cursor |
| red | recording and errors |
| the color of the part | the clips, notes and name plate of the part |

`paw.ui.hl(group, { fg = ..., bg = ... })` changes a highlight group. The
groups are in `runtime/lua/paw/theme.tl`.

By default the screen has the default text and background colors of the
terminal (SGR 39 and 49), so the theme and the opacity of the terminal
show. The accents use the 16 colors of the terminal: index 1 for recording
and errors, 2 for insert mode, 3 for focus and the playhead, 4 for normal
mode, 5 for visual mode, 6 for the monitor, and 11 for solo. The part
headers, the ruler, the status line and the key bar have a solid tint: the
background mixed a little toward the text color. paw asks the terminal
for its colors when it starts (OSC 10, 11 and 4), and it makes the tints
and the shades of parts from them. When the terminal does not answer, paw
uses its own palette for them. `paw.opt.termpalette = false` gives paw's
own palette for each cell.

paw uses 24-bit color, 256 colors, 16 colors or no color
(`paw.opt.termcolors`, and `NO_COLOR` in the environment). With fewer
colors, each color shows as the nearest color by how it looks to the eye.
The twelve colors of parts stay twelve different colors at 256 colors, and
so do the name rows of their clips. At 16 colors and with no color, the
cursor, a selection, the focused title bar, a switch that is on, the mode
and recording also show by their attributes: reverse, bold and underline.
A highlight group gives that form in its `cue` (`paw.ui.hl`).

At 16 colors a gray
shows as one of the grays of the terminal: black, gray, white or bright
white. Text never
takes the color of its own background: when both would get the same
color, the text takes the nearest other one. On the Linux console
(`TERM=linux`), a background at 16 colors uses only the first 8 colors,
because the console can't show the bright ones as a background.

`paw.opt.ascii` draws with ASCII characters only. Each cell of the screen
holds a character from space to `~`. A character with no ASCII form shows as
the nearest ASCII one (`-` for a horizontal line, `|` for a vertical line,
`+` for a corner, `>` for an arrow) and else as `?`. `paw.opt.curve_glyphs`
sets the characters of curves. See [Options](options.md#screen).

## Pictures

In a terminal that shows images, the views that paint show pixels. See
[Pictures in the terminal](pictures.md).

## Parts to draw views

The views and the extensions draw with the same parts, in `paw.draw`.
The pieces include the colors of a part (`part_hue`), meters, sliders, the pan,
the chips, the small pictures in clips, the ruler and grid of a roll, and
curves.
`paw.ui.titlebar(buf, opts)` draws the title bar of a panel. An extension
draws on the timeline of the arrange view through
`paw.ui.views:get("arrange").layers`, and adds a row to its ruler with
`paw.ruler.row` (see [The ruler](ruler.md)). See [the Lua API](api.md).
