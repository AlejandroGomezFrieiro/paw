# The graph view

The graph view draws the routes of the song as a graph. It has two scopes,
the project graph and the part graph, and it takes the area of all the
windows while it shows.

- The project graph shows one node for each part, a node for each bus and
  the master. A send is a label on its wire (`◇-9.0`). A folded group is
  one node. A VCA is a row in the band under the graph, and `◆` on a node
  says that a VCA moves its gain. A side-chain is a dotted line in the
  left margin.
- The part graph shows one part. Its lanes come in at the left, its head
  is a card with a row for each insert and a row for the fader, and the
  ends in other parts show as `@Name`. An automation lane (`⌇ Volume`)
  is a dotted line into the row of the fader or of the insert that it
  moves. A producer (`⚙ drop2`) sits between the lane that it reads and the
  lane that keeps its result, and that lane plays into the head. A clip
  lane with a strip of its own (`:lane.strip`) plays into that strip,
  `#l1`, and the strip plays into the head. The
  project graph does not show automation lanes or producers. At 120 columns and wider, a pane at
  the right shows the text of the part graph, and the lines of the node
  under the cursor show in the color of the cursor.

A wire that no part keeps, such as the default output into the master, is
dim. The second row of the view gives the path of the cursor: the node,
the part it listens to (`↯`), the VCAs that move it (`◆`) and where it
plays (`→`). The right end of the second row gives the gain of the node,
or the level of a send.

## Open and close

| Key or command | Effect |
| --- | --- |
| `<Space>mg` | Show the project graph over the windows, with the cursor on the part under the cursor. Again, close it. |
| `:graph` | Show the project graph. |
| `:graph {part}` | Show the part graph of the part: `:graph Bass`. |
| `zn` | Go into the part graph of the node under the cursor. |
| `zw` | Go back to the project graph. |
| `:q` | Close the view. The windows show what they showed before. |
| `\g` | In the mixer, show the graph view. |

## Motions

The motions only move.

| Key | Effect |
| --- | --- |
| `h` `l` | Go along the signal: `l` to the node that the cursor node plays into, `h` to a node that plays into it, the nearest row first. On a send or a wire, go to its start and its end. A send and a side-chain are not on the way. |
| `j` `k` | Go to the next node and the node above in the column. |
| `w` `b` | Go to the next node and the node before, column by column from the top. A send is a stop after the node that feeds it. |
| `e` | Go to the last node of the path from the cursor, before the master. |
| `0` `^` `$` | Go to the first column, to the start of the path to the cursor, and to the master. |
| `gg` `G` | Go to the first node and to the master. |
| `Ctrl-d` `Ctrl-u` | Go four nodes down and up the column. |
| `)w` `(w` | Put the cursor on the next wire of the node, and on the wire before. |
| `za` `zo` `zc` | Fold the group of the node, or open it. The fold is the fold of the arrange view and of the mixer. |
| `zR` `zM` | Open every group, and fold every group. |

## Values and actions

Each change is one undo step, and the message line says what it did.

| Key | Effect |
| --- | --- |
| `+` `-` `Ctrl-a` `Ctrl-x` | Raise and lower the gain of a part, a bus, the master or a VCA by 1 dB, or the level of a send. A count gives the dB. |
| `]` `[` | Pan to the right and to the left. A send and a VCA have no pan. |
| `~` | On a send or its wire, take the sound before the fader, or after it. |
| `dd` `x` | On a wire, remove it. On a send, remove the send. The default output has no wire, so it stays, and the message says how to choose another part. |
| `Enter` | In the wire mode, join the wire. On an end in another part (`@Reverb`), show the part graph of that part. |
| `K` | Describe the node or the wire: its role, inserts, output, sends and VCAs, or for a wire its ends, what it carries and the file that keeps it. |
| `Esc` | Leave the wire mode, or the wire. `Esc` does not close the view. |
| `u` `Ctrl-r` | Undo and redo. |

## The keys of the view

| Key | Effect |
| --- | --- |
| `\w` | Start a wire from the node. Move with the motions, then `Enter` joins the wire. Each node that refuses it shows `×`, and the second row says why. |
| `\s` | Start a send from the node, the same way. `Enter` adds the send. |
| `\k` | Start a side-chain from the node. `Enter` on a part makes its first device listen to the node. |
| `\a` | Show all nodes, with the lanes, or only the mix. |
| `\c` | Show the control wires of the VCAs as lines, or only `◆`. In the project graph, the VCA then shows as a node, and its lines go in the left margin to the parts of the first column. |
| `\t` | Show or hide the text pane of the part graph. |
| `\m` | Close the view and show the mixer on the column of the node. |

A refused wire changes nothing. For example, a wire from Reverb into
Bass, when Bass sends to Reverb, says
`Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed`.
A wire between two nodes of different channels gets the converter
`mono` or `stereo`, or paw refuses it with the name of the property (see
[Routing](routing.md#channels-and-converters)).

## Commands

| Command | Effect |
| --- | --- |
| `:graph.connect {from} {to}` | Join two ends with a wire. An end is the name of a part or a path of the chain language: `@"Bass"`, `@"Bass#s1"` for a send, `@"Bass#12.key"` for the key input of device 12, and `@"Kit#12.out2"` for the second output pair of device 12. A wire from an output pair into the head of a part plays that pair there. |
| `:graph.disconnect {from} {to}` | Remove a wire: `:graph.disconnect @"Bass#s1" Reverb`, or `:graph.disconnect @"Kit#12.out2" Reverb` for an output pair. |
| `:graph.export [part] [file]` | Write the text of the part graph into a file, with the side-chain, bypass and offline state of each device. With no file, show it in a buffer. |
| `:graph.import [part] {file}` | Apply the text of a file to the part graph, as `:w` does in its buffer, as one undo step. An error names the file and the line, and a file that is not there changes nothing. A text with a `rev` of an older part graph changes nothing, and `:graph.import!` applies it anyway. |
| `:graph.toggle` | Show the project graph, or close it, as `<Space>mg` does. |

## The Lua API

`paw.graph` gives the same graph to a script. See
[the API reference](api.md) for each function.

| Function | Effect |
| --- | --- |
| `paw.graph.project(opts)` | The project graph: the parts, each node, each wire with its kind, the default outputs and the part that keeps each wire. `{ filter = "mix" }` keeps the parts, buses, sends, VCAs and the master. |
| `paw.graph.of(owner)` | The part graph of a part, given by its id, its object or its name. |
| `paw.graph.connect(from, to, opts)` | Join two ends. Gives `true` and the message, or `false` and why. `{ send = true, level = -6 }` adds a send. |
| `paw.graph.disconnect(from, to)` | Remove a wire. Gives `true` and the message, or `false` and why. |
| `paw.graph.export(owner, path)` | The text of the part graph, also written into `path` when it is given. |
| `paw.graph.import(owner, source, opts)` | Apply a text to the part graph. With `{ file = true }`, `source` is a file. With `{ dry_run = true }`, nothing changes. With `{ force = true }`, a text with an old `rev` applies. |

## The mouse

A click on a card, on the label of a send, on a row of a VCA or on a wire
puts the cursor there. A click on a line of the text pane puts the cursor
on its node.

## How paw draws the view

The view gives paw a surface (see [Views and buffers in Lua](lua-views.md#a-surface-of-boxes)):
each card, send, VCA row and wire is a box, and the signal is the links
between them. paw draws the surface and moves the cursor over its boxes,
so `j k h l w b 0 $ gg G` and a click call no Lua. The view makes its
surface again when the project changes and after its own keys.
