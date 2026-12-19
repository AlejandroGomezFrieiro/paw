# How to derive a lane and render it

The steps below show you how to let a producer make a lane of a part from
another lane, how to make it again after you change the notes, and how to
turn its result into notes that you can edit. It assumes that an
extension, or your `init.lua`, defines a producer of tier `kernel` with
`paw.producers.define`. The examples use a producer named `drop2` on a
part named Keys, whose lane `Notes` holds a clip.

1. Type `:e paw://part/Keys/devices` to open the part graph of Keys as
   text.
2. At the end of the text, add the producer, the lane that it reads and
   the lane that keeps its result, and type `:w`.

   ```chain
   producer drop2 #p1
   "Notes" -> #p1
   #p1 => "Voicing"
   ```

   The plan lists `producer #p1 drop2` and `new lane Voicing, which
   #p1 drop2 feeds`. Press `y`. paw makes the lane Voicing, and one `u`
   takes the producer and the lane away again.
3. In the arrange view, type `:lane.show` to show the lanes of Keys as
   rows, and press `j` until the cursor is on the row of Voicing. The
   head of the row shows `← Notes` and `!`, because nothing is derived
   yet.
4. Type `:lane.derive`. The producer runs in small steps between your
   keys, and the head shows how far it is. When it ends, each clip of
   Notes has a clip on Voicing with the result, and the head shows `✓`.
5. Change the notes of Notes. The head of Voicing shows `!` again, and
   `K` on the row says that a source changed. Nothing runs by itself, so
   Voicing still plays what the producer made before.
6. Type `:lane.derive` again when you want the new result. Each clip of
   Voicing gets a new derived take, and the old take stays, so `]t` and
   `[t` go back to it. One `u` takes the new takes away.

To edit what the producer made, put the cursor on a clip of Voicing and
type `:lane.render`. The clip gets a source take, which is a copy that
you can edit, and the take keeps a record of the producer that made it.
With the cursor on the row of the lane and not on a clip,
`:lane.render` does the same for each clip of the lane.

If you no longer want the producer to feed the lane, type
`:lane.detach` on the row of Voicing. The store wire goes, and the takes
of the lane become plain source takes. One `u` brings the producer back.

A script can do the same with `paw.render`. For example,
`paw.render({ lane = id })` runs the producer of a lane and makes a
source take of each result, and `paw.render({ clip = id })` renders the
derived take that a clip plays. [Takes](../reference/takes.md#derived-lanes)
lists every form.
