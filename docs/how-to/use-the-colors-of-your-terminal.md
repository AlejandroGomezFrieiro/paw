# How to use the colors of your terminal

You can make paw follow the theme of your terminal, see your desktop
through a transparent terminal, and go back to paw's own colors.

paw uses the colors of your terminal by default. The screen has the
terminal's own text and background colors, and the accents use its 16
colors, so a theme that you set once for the terminal also styles paw.

## Use a transparent terminal

1. Set the background opacity in your terminal, for example
   `background_opacity 0.85` in kitty or `background-opacity = 0.85` in
   Ghostty.
2. Start paw in that terminal.

The lanes and the empty parts of the screen show what is behind the
terminal. The part headers, the ruler, the status line and the key bar
keep a solid tint of the background, so that you can tell them apart from
the lanes. Clips, notes and selections are solid too.

If you want the part headers to be transparent as well, set the
background of their highlight groups to the terminal's own in your
`init.lua`. The switches `M S R I` keep their solid color.

```lua
for _, group in ipairs({ "PartHeader", "PartName", "PartColumn" }) do
  paw.ui.hl(group, { fg = paw.theme.palette.fg, bg = "none" })
end
```

## Change to paw's own colors and back

Type `:set termpalette!` in paw. It changes to paw's own dark palette, and
the same command changes back. Each cell then has a solid color, so a
transparent terminal shows no transparency.

To always use paw's own colors, add this line to your `init.lua`:

```lua
paw.opt.termpalette = false
```

## If the colors look wrong

paw asks the terminal for its colors when it starts. Some terminals do
not answer, for example an old tmux or a terminal behind a pipe. paw then
mixes the shades of parts and the tint of the headers from its own
palette, and it still uses the terminal's background and its 16 colors for
the screen and the accents.

If you change the theme of the terminal while paw runs, start paw again,
so that it asks for the new colors.

See [Options](../reference/options.md#screen) for `termpalette` and
`termcolors`, and [The screen](../reference/screen.md#colors) for the
colors that paw uses.
