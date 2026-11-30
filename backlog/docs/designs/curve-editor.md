# The curve editor: pixels, text, selection, transforms, shapes, modifiers

Status: approved by the owner on 2026-11-30, with the recommendations
of part 9. The language of curves (part 4 and part 6) waits for the
design "Animation and automation" (`animation-and-automation.md`),
which makes the text of points one form of a general language.

## 1. Where the editor is today

The editor opens each curve by its address (`gC`, `:e paw://lane/3`).
It draws the grid, the line and the area in a pixel strip
(`runtime/lua/paw/views/curve.lua`, `M.picture`, through `buf:strip`
and `paw.plot.curve`) where the terminal shows pictures. Cells draw the
points, the cursor and the playhead. Without pictures, the curve is in
sextants.

A capture of main at 104 by 30 shows these gaps:

- A visual selection is a stretch of time. The points in it get no
  mark.
- The value axis is the full range of the target. Small moves show as
  a flat line, and no key fits the view to the points.
- The editor has three shapes: straight, held, smooth, with one bend.
- No key transforms a group of points (scale, tilt, compress).
- `g~` writes the points of a wave. To change the rate, the user draws
  the wave again.
- The editor shows one curve at a time.
- In the piano roll, `gC` says "lane added" and shows no lane when the
  roll has no room, and `i` then draws a note.

## 2. Pixels and cells

The strip draws each shape:

- the grid, and value lines at round numbers of the unit;
- the curve and the area under it, in the part's color;
- each point as a dot, and a ring on a selected point;
- the selection as a band, and the handles of a smooth point;
- the other curves of the part, thin and gray;
- the points under a modifier (dim) and the result that plays
  (bright);
- unwritten edits of the text, dashed, and a transform before `Enter`;
- in the piano roll, the notes behind a controller lane.

Cells draw the cursor (a cell block, so a key that moves only the
cursor sends no pixels), the playhead (a glyph at the left edge of its
cell), the labels, the ruler, the title and the status line. Without
pictures (tmux, `paw attach`, `graphics off`), the cells draw all of it
as today.

## 3. Selection

A selection is a set of points. `v` over time selects the points in
it. `m` adds or removes the point under the cursor. `\a` selects all
points. `gv` gives the last set.

The text objects are `is` (a segment
and its two points), `ip` (the points between two pauses) and `ab` (a
bar). `zf` fits the view to the set, `zF` to all points, and `zn` shows
each curve over its own range. The bottom line gives the count and the
range of the set.

## 4. The text of a curve

Each curve has a text buffer of its points, a `paw.textbuf` kind:
`paw://lane/3/points`, `paw://clip/7/control/cc/11/points`,
`paw://tempo/points`. `\T` opens it beside the picture. A line is the
time, the value in its unit, then the shape of the segment after the
point. `:w` shows a plan, and `y` applies it as one undo step.

A line
that paw cannot read stops the write at that line. The picture follows
the text, and draws unwritten edits dashed. `:setlocal curvebind` moves
the cursor of the picture to the point of the text line.

The syntax of the line comes from the language of curves (the
"Animation and automation" design). The point form stays a subset of
that language.

## 5. Transform mode

`\g` grab, `\s` scale, `\t` tilt and `\z` compress start a mode, as
Blender's `G` and `S` do. In the mode, `h` `l` `j` `k` change the
transform, a typed number makes it exact, `Tab` locks the axis, `p`
selects the pivot (center, first, last, cursor, each point), `o` turns
on proportional editing and `[` `]` change its radius. `Enter` keeps
the result as one undo step. `Esc` puts back the points.

## 6. Shapes and modifiers

`~` cycles straight, held and smooth. `\e` opens a picker where each
shape draws itself. `[` `]` set the tension. `\h` sets the handle type
of a smooth point (auto-clamped, auto, vector, aligned, free). The
shapes are linear, hold, smooth, slow start, fast start, and ease in,
out and in-out of sine, quad, cubic, expo, back, bounce and elastic.

A modifier changes what a curve plays and keeps its points: LFO,
noise, stepped, limits, repeat, scale and offset, smooth. `\m` adds a
modifier, `\b` bakes the stack into points as one undo step. The
project keeps the points and the stack.

## 7. Many curves, and writing while the song plays

`\c` shows the list of the curves of the part. `\v` shows a curve
behind the focused one, and `\l` locks a curve. In the piano roll a
controller lane gets at least four rows. When the roll has no room,
`gC` folds rows of notes and tells the user, and the keys go to the
lane.

Trim mode writes an offset into a trim lane, which adds to its lane.
`:lane.fill end|selection|loop` and `\f` fill with one value. With a
selection of time, touch and latch write only inside it.

## 8. Bundles

| Bundle | Content | Waits for |
| --- | --- | --- |
| CE0 | The text of a curve: the kind of text buffer, the plan, units, `\T`, the dashed preview, `curvebind` | the language of the "Animation and automation" design |
| CE1 | The picture and the selection: points, rings, band, value lines in the strip; the set of points, `m`, text objects, `zf` `zF` `zn`, `K`; the controller lane in the roll | nothing |
| CE2 | Transform mode | CE1 |
| CE3 | Every shape and the handles, played exactly by the kernel | TASK-315 (CV) |
| CE4 | Modifiers and bake | TASK-315, the "Animation and automation" design |
| CE5 | Many curves: the list, curves behind, lock, notes behind a controller lane | CE1 |
| CE6 | Trim lanes, fill, punch | TASK-315, an ADR for the trim lane |

## 9. Decisions (owner, 2026-11-30, as recommended)

1. The text of a curve becomes its saved file after CE0 proves the
   format. That change of a file format needs an ADR.
2. Modifiers belong to the curve. A modulator that drives many targets
   is a device of the devices graph.
3. A trim lane is a derived curve lane under its lane.
4. A new point is straight on automation and held on a controller.
5. The transform keys are on the local leader.
