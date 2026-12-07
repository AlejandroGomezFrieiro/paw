# How to change the velocity, length and pitch of notes, and quantize them

<!-- tags: edit-notes quantize-notes -->

You can correct the notes of a MIDI clip in the piano roll with a few
keys. All the keys are listed in [The piano roll](../reference/piano-roll.md).

<!-- paw-live: {"project": "demo-song"} -->

1. In the arrange view, put the cursor on the clip and press `Enter`, and
   the piano roll opens with the notes of the clip.
2. Press `w` and `b` to go from note to note, and `j` `k` to change the
   pitch of the cursor.

## Change one note

| To change | Keys |
| --- | --- |
| the velocity | `]` louder, `[` softer, by 10 |
| the length | `<A-l>` longer, `<A-h>` shorter: the end goes to the next line of the grid, or the line before |
| the pitch | `+` up, `-` down, a semitone. `12+` is an octave |
| the start | `L` later, `H` earlier, by one grid step, at the same distance from the grid |

`K` describes the note under the cursor, with its pitch, start, length and
velocity.

## Change many notes

1. Select the notes. Press `v` and move the cursor over them, or type
   `vie` to select every note of the clip.
2. Press the key of the change:
   - `]` or `[` for the velocity.
   - `12<C-a>` to transpose the notes an octave up, `5<C-x>` five
     semitones down.
3. The change ends the selection. To make one more change to
   the same notes, press `gv` to select them again, and then press the key.

## Quantize

1. Choose the grid. Press `z[` for a finer grid or `z]` for a coarser
   grid, and the status line shows the grid, for example `grid 1/16`.
2. Type `:notes.quantize`. paw moves the start of each note to the grid
   and gives the number of notes that it moved.

To quantize only a part, select it first with `v`. To move the notes only
half of the distance to the grid, type `:notes.quantize 50`.

To quantize the starts and the lengths, press `=ie` (all the notes
of the clip). `=` takes any selection or motion, for example `=ib` for the
current bar.

In the graphical window, drag a note to move it, and drag its end to
change its length. The velocity lane under the notes shows the velocities, and `\l` adds a
lane for a controller (see [Lanes](../reference/piano-roll.md#lanes)).

## See also

- [How to undo, and return to an earlier state](undo-and-return-to-an-earlier-state.md)
- [MIDI](../reference/midi.md#edit-controller-moves): the velocities and controllers in the lanes, the event list.
