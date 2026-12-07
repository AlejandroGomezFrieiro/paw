# How to route a part in the graph view

You can change where a part plays, add a send or a side-chain, and remove
a wire in the graph view, with the keys of the view. The
[graph view](../reference/graph-view.md) shows every route of the song.

1. Put the cursor on the part in the arrange view, and press `<Space>mg`.
   The graph view shows the project graph with the cursor on the part.
2. To play the part into a bus, press `\w`. Move the cursor to the bus
   with the motions, for example `j` and `l`, and press `Enter`. The
   message says what changed, for example `Vocal: output Master to Drums`.
3. To add a send, press `\s` on the part, move to the bus, and press
   `Enter`. Press `+` or `-` on the label of the send to change its level.
4. To make a device of another part listen to this part, press `\k`, move
   to that part, and press `Enter`. Its first device listens.
5. To remove a wire, press `)w` until the wire is lit, and press `dd`.

A node that refuses the wire shows `×` in the wire mode, and the second
row says why. If you press `Enter` there, nothing changes and the message
gives the reason. Press `Esc` to leave the wire mode. Each change is one
undo step, so `u` takes it back.

To see one part with its lanes, its inserts and its text, press `zn` on
it, or type `:graph Bass`. To keep the routes of a part in a file, type
`:graph.export Bass bass.chain`, and to apply the file again, type
`:graph.import Bass bass.chain`.
